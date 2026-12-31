//! What keeps the lead's chat yours (#1624, docs/reviews/desk-lead-chat-plan.md step 1): which of Cue's answers carry
//! your request on, when you're plainly at the chat whatever Away says, and how a session's answer to a question the
//! lead asked while answering you comes back to your chat. Since #2027 every question a lead asks while answering
//! you (a NOTE or ROUTE to a holder, CREW or CREW TO, TELL DESK) waits, saved, for its answer, however late, and an
//! answer that never comes (its session ended, a day without one) is said once.

use crate::desk::hub::core::desk::Effects;
use crate::desk::hub::prelude::*;

/// How long after you last wrote a Desk's lead you're taken as at the chat, Away or not (#1624).
pub(crate) const HERE_MS: u64 = 5 * 60_000;

/// How long a question the lead asked for you waits for its answer before Cue says none came (#2027): a day.
pub(crate) const NO_ANSWER_MS: u64 = 24 * 3_600_000;

/// One question a lead asked while answering you (#2027): the requests of yours it serves, when, the lead that
/// asked, and who it asked, in words for the lead ("cue-teams on #12", "your crew member look", "Feature B's lead").
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct Asked {
    pub reqs: Vec<u64>,
    pub at: u64,
    pub lead: String,
    pub who: String,
    /// Asked by a ROUTE: work, not a question, so only its holder's TO LEAD answers it; its finishing, landing or
    /// stopping is its own news, Activity's, and it's let go quietly then.
    #[serde(default)]
    pub route: bool,
    /// Asked of a crew member at work: its next report is of the work it was on, not this answer.
    #[serde(default)]
    pub skip: bool,
}

/// The questions a lead asked for you still waiting for their answer (#2027), by who was asked (`item_key`,
/// `crew_key`, `desk_key`); `dirty` once changed since last saved (Hub::asked_save).
#[derive(Default, Debug)]
pub struct AskedFor {
    pub open: HashMap<String, Asked>,
    pub dirty: bool,
}

/// Who was asked: item `id`'s holder (a NOTE, a ROUTE).
pub(crate) fn item_key(id: &str) -> String {
    format!("item:{id}")
}

/// Who was asked: lead `lead`'s crew member `name` (CREW, CREW TO).
pub(crate) fn crew_key(lead: &str, name: &str) -> String {
    format!("crew:{lead}|{}", name.to_lowercase())
}

/// Who was asked: Desk `to`'s lead, by Desk `from`'s (TELL DESK).
pub(crate) fn desk_key(from: &str, to: &str) -> String {
    format!("desk:{from}|{to}")
}

/// Lead `lead` asked `who` (`key`) something while serving your requests `reqs`: its answer, whenever it comes, carries
/// them (`answered`). Asked again before it answered: both questions'.
pub(crate) fn ask(st: &mut Store, key: String, lead: &str, who: &str, reqs: Vec<u64>, now: u64) {
    ask_as(st, key, lead, who, reqs, now, false);
}

/// `ask`; `route`: by a ROUTE (`Asked::route`).
fn ask_as(st: &mut Store, key: String, lead: &str, who: &str, reqs: Vec<u64>, now: u64, route: bool) {
    if reqs.is_empty() {
        return;
    }
    let fresh = !st.desk.asked_for.open.contains_key(&key);
    let a = st.desk.asked_for.open.entry(key).or_default();
    // A question asked as well as work routed: a question.
    a.route = if fresh { route } else { a.route && route };
    a.reqs.extend(reqs);
    a.reqs.sort_unstable();
    a.reqs.dedup();
    (a.at, a.lead, a.who) = (now, lead.to_string(), who.to_string());
    st.desk.asked_for.dirty = true;
}

/// Lead `lsid` ended a turn saying `text` (#2027: one answer per question): with words of its own and nothing new
/// asked (no NOTE, ROUTE, TELL DESK or CREW line), it has answered the questions its reply serves, so whatever else
/// was asked for them is let go, and its later news is Activity's. A reply of only Desk lines, or one that asks on, is
/// still checking: they stay open.
pub(crate) fn lead_answered(st: &mut Store, lsid: &str, text: &str) {
    if st.desk.asked_for.open.is_empty() {
        return;
    }
    let asks_on = crate::desk::parse::lines(text).iter().any(|l| matches!(l, crate::desk::parse::Line::Note { .. } | crate::desk::parse::Line::Route { .. } | crate::desk::parse::Line::Tell { .. }))
        || !crate::hub::team::members::crew_lines(text).is_empty();
    let words = crate::desk::hub::turn::heard::said_words(text);
    if asks_on || words.lines().all(|l| l.trim().is_empty() || l.trim_start().starts_with("CREW")) {
        return;
    }
    let reqs = st.sessions.reply_reqs(lsid);
    if reqs.is_empty() {
        return;
    }
    let before = st.desk.asked_for.open.len();
    st.desk.asked_for.open.retain(|_, a| {
        a.reqs.retain(|r| !reqs.contains(r));
        !a.reqs.is_empty()
    });
    st.desk.asked_for.dirty |= st.desk.asked_for.open.len() != before;
}

/// Cue is about to tell the lead `words` from `key` (its answer, or that it stopped): they carry the requests it was
/// asked for, once. False when nothing of yours waited on it.
pub(crate) fn answered(st: &mut Store, key: &str, words: &str) -> bool {
    let Some(a) = st.desk.asked_for.open.remove(key) else { return false };
    st.desk.asked_for.dirty = true;
    st.sessions.tag_words(words, &a.reqs);
    true
}

/// Cue's answer `a` to a lead's line only says the step went ahead as asked: a route queued or started, or no question
/// waiting to answer. Nothing in it calls for more words to you, so it carries no request of yours on.
pub(crate) fn only_went_ahead(a: &str) -> bool {
    ["Queued", "Started", "Taken: ", "No question from "].iter().any(|p| a.starts_with(p))
}

/// You wrote lead `lsid` a message within `HERE_MS` of `now` (not a card's answer: one can be closed for you, as Away
/// does with an open question; nor Cue's words). Its thread keeps only its last few exchanges, so a message of yours
/// it has let go counts too (#1625: Cue's notices pushed it out while you were still typing).
pub(crate) fn wrote_lately(st: &Store, lsid: &str, now: u64) -> bool {
    let Some(s) = st.sessions.get(lsid) else { return false };
    let kept = s.thread.iter().rev().filter(|e| e.role == "you" && !e.cue && !e.decision && !e.pending && !e.unsent).map(|e| e.at_ms).next();
    let at = kept.unwrap_or(0).max(s.yours_dropped_ms);
    at > 0 && now.saturating_sub(at) < HERE_MS && at <= now + 60_000
}

/// Lead `lsid` sent a note on item `id` (or routed it) in the reply it's on: when that reply serves requests of yours,
/// its holder's next words to the lead on it carry them (`answer_back`, `holder_turn_ended`).
pub(crate) fn note_asked(st: &mut Store, lsid: &str, id: &str, now: u64) {
    item_asked(st, lsid, id, now, false);
}

/// `note_asked` for a ROUTE (`Asked::route`).
pub(crate) fn route_asked(st: &mut Store, lsid: &str, id: &str, now: u64) {
    item_asked(st, lsid, id, now, true);
}

fn item_asked(st: &mut Store, lsid: &str, id: &str, now: u64, route: bool) {
    let reqs = st.sessions.reply_reqs(lsid);
    let who = st.desk.item(id).and_then(|i| i.holder.as_ref()).map(|h| format!("{} on #{id}", h.name)).unwrap_or_else(|| format!("#{id}'s session"));
    ask_as(st, item_key(id), lsid, &who, reqs, now, route);
}

/// Item `id`'s holder is sending its lead `words` (TO LEAD): when the lead asked it something while answering you
/// (`note_asked`), they carry your requests, once, so the lead's answer to them is yours.
pub(crate) fn answer_back(st: &mut Store, id: &str, words: &str) {
    answered(st, &item_key(id), words);
}

/// Session `sid` (not a lead) ended a turn saying `text` with no TO LEAD (#2027): for each item it holds whose lead
/// asked it something for you, and whose question it has taken since, what the lead is told (lead, words), the
/// words carrying your requests: its DONE, or its answer written only in its own chat. Words of nothing but Desk
/// lines, and no DONE: it's still to answer.
pub(crate) fn holder_turn_ended(st: &mut Store, sid: &str, text: &str) -> Vec<(String, String)> {
    let lines = crate::desk::parse::lines(text);
    if st.desk.lead_of(sid).is_some() || st.desk.asked_for.open.is_empty() || lines.iter().any(|l| matches!(l, crate::desk::parse::Line::ToLead { .. })) {
        return Vec::new();
    }
    let done: Vec<String> = lines.iter().filter_map(|l| if let crate::desk::parse::Line::Done { ids } = l { Some(ids.clone()) } else { None }).flatten().map(|i| st.desk.canon(&i)).collect();
    let words = crate::desk::hub::turn::heard::said_words(text);
    let Some(name) = st.sessions.get(sid).map(crate::desk::hub::core::desk::shown_name) else { return Vec::new() };
    let held: Vec<(String, String, String)> = st.desk.items.iter().filter(|i| i.holder.as_ref().is_some_and(|h| h.is(sid))).map(|i| (i.id.clone(), i.title.clone(), i.project.clone())).collect();
    let mut out = Vec::new();
    for (id, title, project) in held {
        let Some(a) = st.desk.asked_for.open.get(&item_key(&id)).cloned() else { continue };
        let is_done = done.contains(&id);
        // Work routed for you: its finishing is its own news (Activity's), and only a TO LEAD answers it.
        if a.route {
            if is_done {
                let_go(st, &item_key(&id));
            }
            continue;
        }
        if (words.is_empty() && !is_done) || !took_since(st, sid, a.at) {
            continue;
        }
        let said = if words.is_empty() { String::new() } else { format!("\n\n{words}") };
        let text = if is_done {
            format!("(Cue) {name} on #{id} ({title}) answered what you asked it for the user with DONE: it's finished.{said}")
        } else {
            format!("(Cue) {name} on #{id} ({title}) answered what you asked it for the user in its own chat, not with TO LEAD:{said}")
        };
        let lead = st.desk.lead_sid(&project).map(str::to_string).unwrap_or(a.lead);
        answered(st, &item_key(&id), &text);
        out.push((lead, text));
    }
    out
}

/// The lead to tell of what was asked of `key` now: its Desk's lead (one may have taken over since), else the one
/// that asked.
fn lead_now(st: &Store, key: &str, a: &Asked) -> String {
    let desk = if let Some(id) = key.strip_prefix("item:") {
        st.desk.item(id).map(|i| i.project.clone())
    } else if let Some(d) = key.strip_prefix("desk:") {
        d.split('|').next().map(str::to_string)
    } else {
        None
    };
    desk.and_then(|d| st.desk.lead_sid(&d).map(str::to_string)).unwrap_or_else(|| a.lead.clone())
}

/// Crew news `words` from `key` (a member's report when `report`, else its stop) going to its lead: `answered`, but a
/// report of the work it was on when it was asked (`Asked::skip`) answers nothing.
pub(crate) fn crew_answered(st: &mut Store, key: &str, words: &str, report: bool) -> bool {
    if let Some(a) = st.desk.asked_for.open.get_mut(key).filter(|a| a.skip && report) {
        a.skip = false;
        st.desk.asked_for.dirty = true;
        return false;
    }
    answered(st, key, words)
}

/// What was asked of `key` let go with nothing told: its answer would be news, not an answer.
pub(crate) fn let_go(st: &mut Store, key: &str) {
    st.desk.asked_for.dirty |= st.desk.asked_for.open.remove(key).is_some();
}

/// Session `sid` took a message of Cue's (a note, a brief) sent at or after `at`: the turn that just ended had the
/// lead's question to answer.
fn took_since(st: &Store, sid: &str, at: u64) -> bool {
    st.sessions.get(sid).is_some_and(|s| s.thread.iter().any(|e| e.role == "you" && e.at_ms + 1000 >= at && !e.pending && !e.unsent))
}

/// Session `sid` ended or exited (#2027): each question a lead asked it for you (an item it holds) answered with
/// that, so you hear it never will be: (lead, words).
/// `exited`: its process only exited mid-turn (the session stays, and a question still kept for it starts it again):
/// only a question it had taken is lost with that turn.
pub(crate) fn session_gone(st: &mut Store, sid: &str, exited: bool) -> Vec<(String, String)> {
    let open = |st: &Store, id: &str| st.desk.asked_for.open.get(&item_key(id)).is_some_and(|a| !exited || took_since(st, sid, a.at));
    let held: Vec<(String, String, String)> = st.desk.items.iter().filter(|i| i.holder.as_ref().is_some_and(|h| h.is(sid)) && open(st, &i.id)).map(|i| (i.id.clone(), i.title.clone(), i.project.clone())).collect();
    let name = st.sessions.get(sid).map(crate::desk::hub::core::desk::shown_name).unwrap_or_else(|| "its session".into());
    let mut out = Vec::new();
    for (id, title, project) in held {
        if st.desk.asked_for.open.get(&item_key(&id)).is_some_and(|a| a.route) {
            let_go(st, &item_key(&id));
            continue;
        }
        let lead = st.desk.lead_sid(&project).map(str::to_string).or_else(|| st.desk.asked_for.open.get(&item_key(&id)).map(|a| a.lead.clone())).unwrap_or_default();
        let text = format!("(Cue) {name}'s session on #{id} ({title}) ended before it answered what you asked it for the user. Tell the user, and ROUTE the item again if it's still needed.");
        answered(st, &item_key(&id), &text);
        out.push((lead, text));
    }
    out
}

/// The questions asked for you that had no answer in NO_ANSWER_MS as of `now` (#2027): each answered with that,
/// once, so you hear it: (lead, words).
pub(crate) fn overdue(st: &mut Store, now: u64) -> Vec<(String, String)> {
    let late: Vec<(String, Asked)> = st.desk.asked_for.open.iter().filter(|(_, a)| now.saturating_sub(a.at) >= NO_ANSWER_MS).map(|(k, a)| (k.clone(), a.clone())).collect();
    let mut out = Vec::new();
    for (key, a) in late {
        if a.route {
            let_go(st, &key);
            continue;
        }
        let text = format!("(Cue) No answer came in a day from {} to what you asked it for the user. Tell the user so.", a.who);
        let lead = lead_now(st, &key, &a);
        answered(st, &key, &text);
        out.push((lead, text));
    }
    out
}

impl Hub {
    /// Cue's words `text` for lead `lead` about what it asked for you, sent: (lead, words) from the functions above.
    pub(crate) fn asked_tell(&self, told: Vec<(String, String)>) {
        for (lead, text) in told.into_iter().filter(|(l, _)| !l.is_empty()) {
            if let Err(e) = self.tell(&lead, &text, crate::sessions::Kind::Question) {
                eprintln!("cue: desk: couldn't tell {lead} of what it asked for the user: {e}");
            }
        }
        self.asked_save();
    }

    /// The questions asked for you, saved when they changed (#2027): a restart keeps them waiting for their answers.
    pub(crate) fn asked_save(&self) {
        // One save at a time, each of what the store holds as it starts: an older one never lands last.
        let _one = crate::locking::lock(&self.saves.asked, "asked saves");
        let open = self.write(|st| std::mem::take(&mut st.desk.asked_for.dirty).then(|| st.desk.asked_for.open.clone()));
        if let Some(open) = open {
            if let Err(e) = crate::db::desk_save_asked(&open) {
                eprintln!("cue: desk: couldn't save what the leads asked for the user: {e}");
            }
        }
    }

    /// Session `sid` ended a turn saying `text`: a holder the lead asked something for you, answering in its own chat
    /// or with DONE (#2027), its lead told (`holder_turn_ended`).
    pub(crate) fn asked_holder_turn_ended(&self, sid: &str, text: &str) {
        if self.read(|st| st.desk.asked_for.open.is_empty()) {
            return;
        }
        // A lead's turn: whether it answered (`lead_answered`).
        if self.read(|st| st.desk.lead_of(sid).is_some()) {
            // Only a reply noted and stamped: words before a failed turn's error aren't an answer.
            let noted = self.read(|st| st.sessions.get(sid).and_then(|s| s.thread.last().cloned()).is_some_and(|e| e.role == "agent" && !e.answers.is_empty() && e.text.trim() == text.trim()));
            if noted {
                self.write(|st| lead_answered(st, sid, text));
            }
            return self.asked_save();
        }
        let told = self.write(|st| holder_turn_ended(st, sid, text));
        if !told.is_empty() {
            self.asked_tell(told);
        }
    }

    /// Desk lead `lead`'s crew line carried out (#2027): CREW or CREW TO to member `name` while serving your requests
    /// `reqs` asks it for you (`busy`: it was at work, so its next report isn't the answer); CREW STOP of `stop` lets
    /// what was asked of it go. Only a Desk lead's: a plain session's crew is no question of yours to the Desk.
    pub(crate) fn crew_asked(&self, lead: &str, name: Option<&str>, stop: Option<&str>, reqs: &[u64], busy: bool) {
        let now = now_ms();
        self.write(|st| {
            if st.desk.lead_of(lead).is_none() {
                return;
            }
            if let Some(n) = stop {
                let_go(st, &crew_key(lead, n));
            }
            if let Some(n) = name {
                let key = crew_key(lead, n);
                ask(st, key.clone(), lead, &format!("your crew member {n}"), reqs.to_vec(), now);
                if let Some(a) = st.desk.asked_for.open.get_mut(&key).filter(|_| busy) {
                    a.skip = true;
                }
            }
        });
    }

    /// Session `sid` ended: `session_gone`, told.
    pub(crate) fn asked_session_gone(&self, sid: &str, exited: bool) {
        let told = self.write(|st| session_gone(st, sid, exited));
        self.asked_tell(told);
    }

    /// The questions asked for you past NO_ANSWER_MS as of `now`: `overdue`, told. Run with the team's quiet check.
    pub(crate) fn asked_overdue(&self, now: u64) {
        let told = self.write(|st| overdue(st, now));
        self.asked_tell(told);
    }
}

/// What lead `lsid` of `project` is told of the lines of the turn that just ended (#248), in one message: each
/// refused route, each SPLIT, MERGE or CUT not made, and each line Cue couldn't read (once, when said twice). A repeat said again later is answered
/// again: the lead is never left thinking a refused route was made. Not "Asked:" (the user's card is in the lead's
/// name, and it hears the answer). With the lead asking the user something (a card from this turn, or before), a
/// message can't reach it: it's told in its next Desk block instead (`routes_held`).
pub(crate) fn route_answers(st: &mut Store, project: &str, lsid: &str, answers: Vec<String>, added: &[String], fx: &mut Effects) {
    let mut out: Vec<String> = Vec::new();
    for said in answers.into_iter().filter(|s| !s.starts_with("Asked:")) {
        if !out.contains(&said) {
            out.push(said);
        }
    }
    if out.is_empty() || st.sessions.get(lsid).is_none() {
        return;
    }
    let asking = fx.asks.iter().any(|a| a.0 == lsid)
        || fx.lands.iter().any(|p| p.lsid == lsid)
        || st.sessions.state(lsid).as_deref() == Some("deciding");
    // Cue's answers to the lines of a reply that served requests of yours serve them too (#1534), but not answers
    // that only say a step went ahead (#1624: Queued, Started, No question waits): the lead has nothing left to tell
    // you after those, so what it writes to them is Activity's. Except one for an item the reply made new (`added`,
    // #1762): a new item's number first shows in its Queued or Started, and the lead's word to you with it is the
    // chat's. Those go apart, carrying your requests; the echoes of steps on items already on the Desk stay Activity's.
    let reqs = st.sessions.reply_reqs(lsid);
    let parts: Vec<(Vec<String>, Vec<u64>)> = if out.iter().all(|a| only_went_ahead(a)) {
        let (new, old): (Vec<String>, Vec<String>) = out.into_iter().partition(|a| added.iter().any(|id| names_item(a, id)));
        vec![(new, reqs), (old, Vec::new())]
    } else {
        vec![(out, reqs)]
    };
    for (lines, reqs) in parts.into_iter().filter(|(lines, _)| !lines.is_empty()) {
        if asking {
            let held = st.desk.run.routes_held.entry(project.to_string()).or_default();
            for line in lines {
                held.push_str(&line);
                held.push('\n');
            }
            st.desk.run.routes_held_reqs.entry(project.to_string()).or_default().extend(reqs);
        } else {
            let text = lines.join("\n");
            st.sessions.tag_words(&text, &reqs);
            fx.sends.push(crate::desk::hub::core::desk::kinded((lsid.to_string(), text), crate::sessions::Kind::Answer));
        }
    }
}

/// Cue's answer `a` is about item `id`: the first item it names ("Queued: #4 is next for docs…") is "#<id>".
fn names_item(a: &str, id: &str) -> bool {
    a.split_once('#').map(|(_, rest)| rest.split(|c: char| !c.is_ascii_alphanumeric()).next() == Some(id)).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_answers_that_say_a_step_went_ahead_carry_nothing_on() {
        assert!(only_went_ahead("Queued: #4 is next for docs; it goes to a fresh session at 10:00 if docs is busy then."));
        assert!(only_went_ahead("Queued #4, next for docs"));
        assert!(only_went_ahead("Started: #4 goes to a fresh session now, with a hand-off from docs."));
        assert!(only_went_ahead("Taken: #4 to a new session now, as your START said."));
        assert!(only_went_ahead("No question from #4 waits on you: nothing to answer or pass."));
        assert!(!only_went_ahead("Refused: SHOW #4: there's no #4 on this Desk."));
        assert!(!only_went_ahead("#4 in full, as you asked:\nBug #4"));
    }

    #[test]
    fn an_answer_is_about_the_first_item_it_names() {
        assert!(names_item("Queued: #4 is next for docs", "4"));
        assert!(!names_item("Queued: #41 is next for docs", "4"));
        assert!(!names_item("Queued: #5 is next for docs, after #4", "4"));
        assert!(!names_item("Nothing went ahead.", "4"));
    }
}
