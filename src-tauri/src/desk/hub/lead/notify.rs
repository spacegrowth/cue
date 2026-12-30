//! "Tell me when it lands" (#1761). Before, the notice existed only when the lead wrote `INBOX: when #<id> lands`, and
//! a lead that only said "sure, I'll tell you" set nothing; its reply to Cue's own landed notice goes to the Desk's
//! Activity, never your chat, so nothing reached you. Now Cue reads your words to the lead itself
//! (desk/notify_ask.rs) and sets the item's notice (`DeskItem::inbox_when`, `by_you`): for the items you named, else
//! the one you wrote from the page of, else the one the lead's reply files or names. Said back in the lead's chat as
//! one line with Undo (a decision, act "notify"). Each item's page and ⋯ also turn it on or off. It goes once, as the
//! lead's do (inbox.rs `due`): landed, ready for your check, or closed.

use crate::desk::hub::core::desk::Effects;
use crate::desk::hub::prelude::*;
use crate::desk::hub::turn::route::decide;
use crate::desk::model::InboxWhen;
use crate::desk::notify_ask::{about, apart, asked, ids_in, many, promised};

/// A decision's `act` when it's Cue setting a notice from your words.
pub(crate) const NOTIFY_ACT: &str = "notify";
/// How long a request naming no item waits for the lead's reply to settle which (ms).
const WAIT_MS: u64 = 60 * 60 * 1000;

/// "#12", "#12 and #14", "#12, #14 and #15".
pub(crate) fn named(ids: &[String]) -> String {
    let refs: Vec<String> = ids.iter().map(|i| format!("#{i}")).collect();
    match refs.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        None => String::new(),
    }
}

/// Whether item `it` is done as far as its notice goes (inbox.rs `is_done`).
fn done(it: &crate::desk::DeskItem) -> bool {
    matches!(it.state.as_str(), "to_check" | "done") || it.finish.as_ref().is_some_and(|f| f.landed())
}

/// Items `ids` of Desk `project` get a notice of yours, from your words `said` to lead `lsid`: one line in the lead's
/// chat says so, with Undo. An item that has one of yours already is left as it is; one done already sends it at once
/// (`desk_inbox_check`, once the change is saved). Whether any was set.
pub(crate) fn set_yours(st: &mut Store, project: &str, lsid: &str, ids: &[String], said: &str, now: u64, fx: &mut Effects) -> bool {
    let fresh: Vec<String> = ids.iter().filter(|id| st.desk.item(id).is_some_and(|it| it.project == project && !it.inbox_when.iter().any(|w| w.by_you))).cloned().collect();
    if fresh.is_empty() {
        return false;
    }
    let (now_done, later): (Vec<String>, Vec<String>) = fresh.iter().cloned().partition(|id| st.desk.item(id).is_some_and(done));
    let mut parts = vec![];
    if !later.is_empty() {
        parts.push(format!("You'll hear in your Inbox when {} {}", named(&later), if later.len() == 1 { "lands" } else { "land" }));
    }
    if !now_done.is_empty() {
        parts.push(format!("{} {} done already: sent to your Inbox now", named(&now_done), if now_done.len() == 1 { "is" } else { "are" }));
    }
    decide(st, project, fresh.first().cloned(), "Cue", "", &parts.join("; "), &format!("you asked: \"{}\"", said.trim()), now, fx);
    let decision = st.desk.decisions.last_mut().map(|d| {
        (d.act, d.change) = (NOTIFY_ACT.into(), fresh.join(" "));
        d.id.clone()
    });
    for id in &fresh {
        if let Some(it) = st.desk.item_mut(id) {
            it.inbox_when.push(InboxWhen { lead_sid: lsid.into(), at_ms: now, by_you: true, decision: decision.clone().unwrap_or_default(), words: said.trim().to_string(), ..Default::default() });
            fx.items.push(id.clone());
        }
    }
    true
}

/// Your words `text` to Desk `project`'s lead `lsid`, read for a request to be told when work lands. The items it's
/// for: those it names that are this Desk's, else the item you wrote from the page of, else any item the message
/// names. None of those: it waits for the lead's reply to it (`reply_said`). Several go as one message, once the last
/// is done (#2084, desk_done.rs), unless you asked about each.
pub(crate) fn yours_said(st: &mut Store, project: &str, lsid: &str, text: &str, now: u64, fx: &mut Effects) {
    let Some(named) = asked(text) else { return };
    let mine = |st: &Store, ids: Vec<String>| -> Vec<String> { ids.into_iter().map(|i| st.desk.canon(&i)).filter(|i| st.desk.item(i).is_some_and(|it| it.project == project)).collect() };
    let mut ids = mine(st, named);
    if ids.is_empty() {
        ids = mine(st, about(text).into_iter().collect());
    }
    if ids.is_empty() {
        ids = mine(st, ids_in(&text.to_lowercase()));
    }
    if ids.is_empty() {
        st.desk.run.notify_wait.insert(lsid.to_string(), (now, text.trim().to_string()));
        return;
    }
    st.desk.run.notify_wait.remove(lsid);
    tell_when(st, project, lsid, &ids, text, now, fx);
}

/// Your words `said` ask to be told when `ids` are done: one item its own notice, several one message for all of them,
/// or one each when that's what you asked.
fn tell_when(st: &mut Store, project: &str, lsid: &str, ids: &[String], said: &str, now: u64, fx: &mut Effects) {
    if ids.len() > 1 && !apart(said) {
        fx.watches.push((project.to_string(), lsid.to_string(), ids.to_vec(), said.trim().to_string()));
    } else {
        set_yours(st, project, lsid, ids, said, now, fx);
    }
}

/// The lead wrote an `INBOX: when #<id> lands` line for each of `ids` in answer to words of yours that named no item: one
/// message for all of them. Whether it was that.
pub(crate) fn lines_together(st: &mut Store, project: &str, lsid: &str, ids: &[String], fx: &mut Effects) -> bool {
    let mut ids: Vec<String> = ids.iter().filter(|i| st.desk.item(i).is_some_and(|it| it.project == project)).cloned().collect();
    ids.sort();
    ids.dedup();
    let Some((_, said)) = st.desk.run.notify_wait.get(lsid).filter(|(_, said)| ids.len() > 1 && !apart(said)).cloned() else { return false };
    st.desk.run.notify_wait.remove(lsid);
    fx.watches.push((project.to_string(), lsid.to_string(), ids, said));
    true
}

/// Lead `lsid` of `project` ended a turn writing `text`, its ITEM lines having filed `filed`: a request of yours that
/// named no item (`yours_said`) is settled by its reply to you, for the items it filed, else the one item it names.
/// What the lead is told when it names none or several: to set it itself.
pub(crate) fn reply_said(st: &mut Store, project: &str, lsid: &str, filed: &[String], text: &str, now: u64, fx: &mut Effects) -> Option<String> {
    let (at, said) = st.desk.run.notify_wait.get(lsid).cloned()?;
    if now.saturating_sub(at) > WAIT_MS {
        st.desk.run.notify_wait.remove(lsid);
        return None;
    }
    // Only its reply to you settles it: a turn on Cue's own messages meanwhile leaves it waiting.
    crate::desk::hub::stall::unstick::yours_answered(st, lsid)?;
    st.desk.run.notify_wait.remove(lsid);
    let mine = |ids: Vec<String>| -> Vec<String> { ids.into_iter().map(|i| st.desk.canon(&i)).filter(|i| st.desk.item(i).is_some_and(|it| it.project == project)).collect() };
    let named = mine(ids_in(&text.to_lowercase()));
    // "These three": those its reply says it's for, or all it names when it's as many as you said.
    let said_for = mine(promised(text));
    let ids = if !filed.is_empty() { filed.to_vec() } else if named.len() == 1 { named } else {
        match many(&said) {
            Some(n) if n == named.len() || (n == 0 && said_for.len() > 1) || (n > 0 && n == said_for.len()) => if n == named.len() { named } else { said_for },
            _ => vec![],
        }
    };
    if ids.is_empty() {
        return Some(format!("The user asked to be told when it lands (\"{}\"), and Cue couldn't tell which item that is. Set it with INBOX: when #<id> lands on its own line (INBOX: when #<id>, #<id> and #<id> land for several: one message, once the last is done).", said));
    }
    tell_when(st, project, lsid, &ids, &said, now, fx);
    None
}

impl Hub {
    /// Your words `text` sent to `project`'s lead `lsid` (lead/send.rs): a request to be told when work lands sets
    /// the item's notice now (`yours_said`).
    pub(crate) fn desk_notify_yours(&self, project: &str, lsid: &str, text: &str) {
        // About the whole Desk (#2084, desk_done.rs): no item of its own to set, unless it names some too.
        let whole = self.desk_done_yours(project, lsid, text);
        if asked(text).is_none_or(|ids| whole && ids.is_empty()) {
            return;
        }
        let now = now_ms();
        let fx = self.write(|st| {
            let mut fx = Effects::default();
            yours_said(st, project, lsid, text, now, &mut fx);
            fx
        });
        self.desk_done(fx);
    }

    /// Tell me when it lands on item `id`'s page or ⋯ (`on`), or off: on, a notice of yours waits on it (an item done
    /// already sends it at once); off, every notice waiting on it is taken off, the lead's too, and the lines that set
    /// one lose their Undo. The item as it is now.
    pub(crate) fn desk_notify_set(&self, id: &str, on: bool) -> Result<crate::desk::DeskItem, String> {
        let now = now_ms();
        let fx = self.write(|st| -> Result<Effects, String> {
            let lead = st.desk.item(id).and_then(|it| st.desk.lead.get(&it.project)).map(|l| l.sid.clone()).unwrap_or_default();
            let it = st.desk.item_mut(id).ok_or("no such item")?;
            let mut fx = Effects { items: vec![id.to_string()], ..Default::default() };
            if on {
                if !it.inbox_when.iter().any(|w| w.by_you) {
                    it.inbox_when.push(InboxWhen { lead_sid: lead, at_ms: now, by_you: true, ..Default::default() });
                }
                return Ok(fx);
            }
            let gone: Vec<String> = std::mem::take(&mut it.inbox_when).into_iter().map(|w| w.decision).filter(|d| !d.is_empty()).collect();
            for d in st.desk.decisions.iter_mut().filter(|d| gone.contains(&d.id) && d.undo == "can") {
                if !d.change.split(' ').any(|i| i != id && st_has(&st.desk.items, i, &d.id)) {
                    d.undo = "none".into();
                    fx.decisions.push(d.id.clone());
                }
            }
            Ok(fx)
        })?;
        self.desk_done(fx);
        self.item_shown(id).ok_or_else(|| "no such item".into())
    }

    /// Undo on decision `id` when it's a notice Cue set from your words: taken off the items it's still waiting on.
    /// None for any other decision.
    pub(crate) fn desk_undo_notify(&self, id: &str) -> Option<Result<String, String>> {
        if let Some(r) = self.desk_undo_done(id) {
            return Some(r);
        }
        let r = self.write(|st| -> Option<Result<Effects, String>> {
            let d = st.desk.decisions.iter_mut().find(|d| d.id == id && d.act == NOTIFY_ACT)?;
            if d.undo != "can" {
                return Some(Err("already undone or sent".into()));
            }
            d.undo = "undone".into();
            let mut fx = Effects { decisions: vec![id.to_string()], ..Default::default() };
            for it in st.desk.items.iter_mut().filter(|it| it.inbox_when.iter().any(|w| w.decision == id)) {
                it.inbox_when.retain(|w| w.decision != id);
                fx.items.push(it.id.clone());
            }
            Some(Ok(fx))
        })?;
        Some(r.map(|fx| {
            self.desk_done(fx);
            "You won't hear when it lands".to_string()
        }))
    }
}

/// Whether item `item` among `items` still has a notice set by decision `d`.
fn st_has(items: &[crate::desk::DeskItem], item: &str, d: &str) -> bool {
    items.iter().any(|it| it.id == item && it.inbox_when.iter().any(|w| w.decision == d))
}

#[cfg(test)]
mod tests {
    use super::named;

    #[test]
    fn items_are_named_as_a_sentence_says_them() {
        let s = |v: &[&str]| named(&v.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        assert_eq!((s(&["12"]), s(&["12", "14"]), s(&["1", "2", "3"])), ("#12".into(), "#12 and #14".into(), "#1, #2 and #3".into()));
    }
}
