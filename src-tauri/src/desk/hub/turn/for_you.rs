//! What keeps the lead's chat yours (#1624, docs/reviews/desk-lead-chat-plan.md step 1): which of Cue's answers carry
//! your request on, when you're plainly at the chat whatever Away says, and how a session's answer to a question the
//! lead asked while answering you comes back to your chat.

use crate::desk::hub::core::desk::Effects;
use crate::desk::hub::prelude::*;

/// How long after you last wrote a Desk's lead you're taken as at the chat, Away or not (#1624).
pub(crate) const HERE_MS: u64 = 5 * 60_000;

/// How long a question the lead asked a session for you waits for that session's answer (`asked_for`).
const ASKED_FOR_MS: u64 = 3 * 3_600_000;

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

/// Lead `lsid` sent a note on item `id` in the reply it's on: when that reply serves requests of yours, its holder's
/// next words to the lead on it (`answer_back`) carry them.
pub(crate) fn note_asked(st: &mut Store, lsid: &str, id: &str, now: u64) {
    let reqs = st.sessions.reply_reqs(lsid);
    if reqs.is_empty() {
        return;
    }
    st.desk.run.asked_for.retain(|_, (_, at)| now.saturating_sub(*at) < ASKED_FOR_MS);
    st.desk.run.asked_for.insert(id.to_string(), (reqs, now));
}

/// Item `id`'s holder is sending its lead `words` (TO LEAD): when the lead asked it something while answering you
/// (`note_asked`), they carry your requests, once, so the lead's answer to them is yours.
pub(crate) fn answer_back(st: &mut Store, id: &str, words: &str, now: u64) {
    let Some((reqs, at)) = st.desk.run.asked_for.remove(id) else { return };
    if now.saturating_sub(at) < ASKED_FOR_MS {
        st.sessions.tag_words(words, &reqs);
    }
}

/// What lead `lsid` of `project` is told of the lines of the turn that just ended (#248), in one message: each
/// refused route, each SPLIT, MERGE or CUT not made, and each line Cue couldn't read (once, when said twice). A repeat said again later is answered
/// again: the lead is never left thinking a refused route was made. Not "Asked:" (the user's card is in the lead's
/// name, and it hears the answer). With the lead asking the user something (a card from this turn, or before), a
/// message can't reach it: it's told in its next Desk block instead (`routes_held`).
pub(crate) fn route_answers(st: &mut Store, project: &str, lsid: &str, answers: Vec<String>, fx: &mut Effects) {
    let mut out: Vec<String> = Vec::new();
    for said in answers.into_iter().filter(|s| !s.starts_with("Asked:")) {
        if !out.contains(&said) {
            out.push(said);
        }
    }
    if out.is_empty() || st.sessions.get(lsid).is_none() {
        return;
    }
    let asking = fx.uses.iter().any(|u| u.lead == lsid)
        || fx.asks.iter().any(|a| a.0 == lsid)
        || fx.lands.iter().any(|p| p.lsid == lsid)
        || st.sessions.state(lsid).as_deref() == Some("deciding");
    // Cue's answers to the lines of a reply that served requests of yours serve them too (#1534), but not answers
    // that only say a step went ahead (#1624: Queued, Started, No question waits): the lead has nothing left to tell
    // you after those, so what it writes to them is Activity's.
    let reqs = if out.iter().all(|a| only_went_ahead(a)) { Vec::new() } else { st.sessions.reply_reqs(lsid) };
    if asking {
        let held = st.desk.run.routes_held.entry(project.to_string()).or_default();
        for line in out {
            held.push_str(&line);
            held.push('\n');
        }
        st.desk.run.routes_held_reqs.entry(project.to_string()).or_default().extend(reqs);
    } else {
        let text = out.join("\n");
        st.sessions.tag_words(&text, &reqs);
        fx.sends.push(crate::desk::hub::core::desk::kinded((lsid.to_string(), text), crate::sessions::Kind::Answer));
    }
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
}
