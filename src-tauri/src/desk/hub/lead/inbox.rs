//! The Desk lead's messages to your Inbox that wait on an item (#1523): `INBOX: when #<id> lands | <title> | <message>`
//! is kept on item #<id> (`DeskItem::inbox_when`) and sent once that item is done: its work landed on the main line,
//! it's ready for your check, or it's closed. Read with the lead's other lines (turn/said.rs `lead_said`); its plain
//! `INBOX:` lines are sent at once by the Inbox itself (hub/inbox.rs `inbox_said`). Each is an Inbox "msg" whose id,
//! `desk:<Desk>:…`, says it's from the Desk lead.

use crate::db::InboxMsg;
use crate::desk::hub::core::desk::Effects;
use crate::desk::model::InboxWhen;
use crate::desk::DeskItem;
use crate::hub::inbox::{cut, inbox_lines, when_item, BODY_MAX, TITLE_MAX};
use crate::hub::{Hub, Store};

/// The most messages one item keeps waiting: more are refused.
const PER_ITEM: usize = 3;

/// Lead `lsid` of Desk `project` wrote `text`: each `INBOX: when #<id> …` line in it kept on its item, once from a
/// turn read again. What the lead is told of one Cue couldn't keep (no such item, another Desk's, too many), and of
/// each `INBOX:` line of the turn that was only news (hub/inbox.rs `inbox_judged`, read just before); one kept or sent
/// isn't answered. An item done already sends it at once (`desk_inbox_check` after the change is saved).
pub(crate) fn when_said(st: &mut Store, project: &str, lsid: &str, text: &str, now: u64, fx: &mut Effects) -> Vec<String> {
    if !text.contains("INBOX:") {
        return vec![];
    }
    let refused = st.desk.run.inbox_refused.remove(lsid).unwrap_or_default();
    let mut answers: Vec<String> = refused.iter().map(|r| r.2.clone()).collect();
    let yours = crate::desk::hub::stall::unstick::yours_answered(st, lsid).unwrap_or_default();
    let lines: Vec<(String, crate::hub::inbox::Said)> = inbox_lines(text).into_iter().filter(|s| !refused.iter().any(|(t, b, _)| *t == s.title && *b == s.body)).filter_map(|s| Some((st.desk.canon(&when_item(&s.title)?), s))).collect();
    // A line each for items you asked about together (#2084): one message for all of them, never one each.
    let together = super::notify::lines_together(st, project, lsid, &lines.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>(), fx);
    for (id, s) in lines {
        if together || (s.asked.is_empty() && super::desk_done::in_a_set(project, &id)) {
            continue;
        }
        // What follows the "when" part: its title, then its message.
        let (title, body) = s.body.split_once('|').unwrap_or((&s.body, ""));
        let (title, body) = (cut(title, TITLE_MAX), cut(body, BODY_MAX));
        if !crate::desk::hub::turn::once::sent_once(st, lsid, &format!("inbox|{id}|{title}|{body}")) {
            continue;
        }
        let Some(it) = st.desk.item_mut(&id).filter(|it| it.project == project) else {
            answers.push(format!("Refused: INBOX: when #{id}: there's no #{id} on this Desk, so nothing waits on it. Send it now with INBOX: <title> | <message>, or name an item of this Desk."));
            continue;
        };
        if it.inbox_when.len() >= PER_ITEM {
            answers.push(format!("Refused: INBOX: when #{id}: #{id} has {PER_ITEM} messages waiting on it already."));
            continue;
        }
        let words = if s.asked.is_empty() { yours.clone() } else { s.asked };
        it.inbox_when.push(InboxWhen { title, body, lead_sid: lsid.to_string(), at_ms: now, words, ..Default::default() });
        fx.items.push(id);
    }
    answers
}

/// Whether item `it` is done as far as a message waiting on it goes: its work landed, it's to check, or closed.
fn is_done(it: &DeskItem) -> bool {
    matches!(it.state.as_str(), "to_check" | "done") || it.finish.as_ref().is_some_and(|f| f.landed())
}

/// What item `it` being done says, when the lead gave no title or message of its own.
fn done_words(it: &DeskItem) -> (String, String) {
    let kind = if it.kind.is_empty() { "Item".to_string() } else { format!("{}{}", it.kind[..1].to_uppercase(), &it.kind[1..]) };
    let how = match it.state.as_str() {
        "to_check" => "It's ready for your check.",
        "done" => "It's done.",
        _ => "It landed on the main line.",
    };
    (format!("{kind} #{} is done", it.id), format!("{}. {how}", it.title.trim().trim_end_matches('.')))
}

/// The messages waiting on an item, as sent (#1761): Cue's for you go as one, and not at all beside the lead's own
/// words, so you hear once however many times it was asked.
fn once_each(mut ws: Vec<InboxWhen>) -> Vec<InboxWhen> {
    let lead_words = ws.iter().any(|w| !w.by_you);
    let mut yours = false;
    ws.retain(|w| !w.by_you || !(lead_words || std::mem::replace(&mut yours, true)));
    ws
}

/// The messages waiting on items `ids` that are done now, taken off them: the Inbox messages to send, the items
/// changed (to save), and the decisions that set them from your words (#1761), no longer undoable.
/// One the lead sent already for the same words or by the same title (#2007), found in `kept`, isn't sent again.
pub(crate) fn due(st: &mut Store, ids: &[String], kept: &[InboxMsg], now: u64) -> (Vec<InboxMsg>, Vec<String>, Vec<String>) {
    let (mut out, mut changed, mut said) = (vec![], vec![], vec![]);
    for it in st.desk.items.iter_mut().filter(|it| ids.contains(&it.id) && !it.inbox_when.is_empty() && is_done(it)) {
        let (title, body) = done_words(it);
        let all = std::mem::take(&mut it.inbox_when);
        said.extend(all.iter().map(|w| w.decision.clone()).filter(|d| !d.is_empty()));
        for (n, w) in once_each(all).into_iter().enumerate() {
            let (t, b) = if w.title.is_empty() { (title.clone(), body.clone()) } else if w.body.is_empty() { (w.title, body.clone()) } else { (w.title, w.body) };
            if kept.iter().any(|m| told_already(m, &it.project, &t, &w.words, w.at_ms)) {
                continue;
            }
            let id = format!("desk:{}:when:{}:{now}:{n}", it.project, it.id);
            out.push(InboxMsg { id, kind: "msg".into(), session_id: w.lead_sid, title: t, body: b, at_ms: now, told: true, ..Default::default() });
        }
        changed.push(it.id.clone());
    }
    // Sent: its Undo goes once nothing it set waits any more.
    said.sort();
    said.dedup();
    said.retain(|d| !st.desk.items.iter().any(|it| it.inbox_when.iter().any(|w| &w.decision == d)));
    for d in st.desk.decisions.iter_mut().filter(|d| said.contains(&d.id) && d.undo == "can") {
        d.undo = "none".into();
    }
    (out, changed, said)
}

/// Whether message `m` is the news a notice set at `since` would tell: Desk `project`'s lead sent it since, titled the
/// same, or for the same words of yours (`words`).
fn told_already(m: &InboxMsg, project: &str, title: &str, words: &str, since: u64) -> bool {
    let plain = |t: &str| format!(" {} ", crate::desk::unpark_said::words(t).join(" "));
    m.told
        && m.at_ms >= since
        && m.id.strip_prefix("desk:").and_then(|r| r.strip_prefix(project)).is_some_and(|r| r.starts_with(':'))
        && (m.title.eq_ignore_ascii_case(title) || (!m.asked.is_empty() && plain(words).contains(&plain(&m.asked))))
}

impl Hub {
    /// Items `ids` just changed: a message its lead set to wait on one (`when_said`) goes to your Inbox now if it's
    /// done, and the item is saved without it. Calls `calls` just changed: the lead's high-risk ones to your Inbox, or
    /// marked read there once you've dealt with them (risk_inbox.rs, #1610).
    pub(crate) fn desk_inbox_check(&self, ids: &[String], calls: &[String]) {
        self.desk_risk_inbox(calls);
        self.desk_inbox_closed(ids, &[]);
        self.desk_inbox_ready(ids);
        let waits = self.read(|st| ids.iter().any(|id| st.desk.item(id).is_some_and(|it| !it.inbox_when.is_empty())));
        if !waits {
            return;
        }
        let now = crate::clock::now_ms();
        let kept = self.inbox_list();
        let (msgs, changed, decisions) = self.write(|st| due(st, ids, &kept, now));
        if !changed.is_empty() {
            self.desk_done(Effects { items: changed, decisions, ..Default::default() });
        }
        for m in msgs {
            self.inbox_add(m);
        }
    }
}

/// The Inbox's sender and thing (db/inbox_fold.rs `fold_key`) of each item of `ids` that's closed (done or dropped):
/// its Desk's lead's messages naming it have nothing left to say.
pub(crate) fn closed_keys(st: &Store, ids: &[String]) -> Vec<(String, String)> {
    let closed = |it: &&DeskItem| matches!(it.state.as_str(), "done" | "dropped");
    ids.iter().filter_map(|id| st.desk.item(id)).filter(closed).map(|it| (format!("desk:{}", it.project), format!("#{}", it.id))).collect()
}

impl Hub {
    /// Items `ids` just changed: of those with you to check, the Desk lead's messages about what only you could do for
    /// one, sent before it got there, have nothing left to hold up, and are archived (#2007). A question stays till
    /// you answer it or the item is closed.
    fn desk_inbox_ready(&self, ids: &[String]) {
        let now = crate::clock::now_ms();
        // Not stamped yet (the window's state isn't built since): it got there just now.
        let since = |it: &DeskItem| it.steps.get(crate::desk::hub::core::steps::TO_CHECK).copied().filter(|t| *t > 0).unwrap_or(now);
        let ready: Vec<((String, String), u64)> = self.read(|st| {
            ids.iter().filter_map(|id| st.desk.item(id)).filter(|it| it.state == "to_check").map(|it| ((format!("desk:{}", it.project), format!("#{}", it.id)), since(it))).collect()
        });
        if !crate::db::inbox_settle_needs(&ready, now).is_empty() {
            self.inbox_changed();
        }
    }

    /// Items `ids` just changed, and `dropped` were dropped (off the list): the Desk lead's messages still in your Inbox
    /// about one now closed are archived (#1855), all but the one saying it's done (`due`), which is news of its own.
    pub(crate) fn desk_inbox_closed(&self, ids: &[String], dropped: &[String]) {
        let keys = self.read(|st| closed_keys(st, ids));
        if keys.is_empty() && dropped.is_empty() {
            return;
        }
        let now = crate::clock::now_ms();
        let keep = |w: &InboxMsg| w.id.contains(":when:");
        let mut moved = keys.iter().fold(false, |m, k| !crate::db::inbox_settle(k, keep, now).is_empty() || m);
        // A dropped item's Desk is gone with it: its number is the Desk's alone, so any Desk lead's message naming it.
        let gone = |(from, about): &(String, String)| from.starts_with("desk:") && dropped.iter().any(|d| about.strip_prefix('#') == Some(d.as_str()));
        if !dropped.is_empty() {
            moved |= !crate::db::inbox_settle_where(gone, keep, now).is_empty();
        }
        if moved {
            self.inbox_changed();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_with_no_words_of_the_leads_says_it_is_done() {
        let it = DeskItem { id: "12".into(), kind: "bug".into(), title: "Header jumps.".into(), state: "to_check".into(), ..Default::default() };
        assert_eq!(done_words(&it), ("Bug #12 is done".to_string(), "Header jumps. It's ready for your check.".to_string()));
        assert!(is_done(&it) && !is_done(&DeskItem { state: "finishing".into(), ..it }));
    }

    #[test]
    fn only_a_closed_items_messages_have_nothing_left_to_say() {
        let mut st = Store::default();
        for (id, state) in [("1", "done"), ("2", "to_check"), ("3", "working")] {
            st.desk.items.push(DeskItem { id: id.into(), project: "p".into(), state: state.into(), ..Default::default() });
        }
        let ids: Vec<String> = ["1", "2", "3", "9"].map(String::from).to_vec();
        assert_eq!(closed_keys(&st, &ids), [("desk:p".to_string(), "#1".to_string())]);
    }
}
