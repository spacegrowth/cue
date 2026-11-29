//! Whose turn a loop's lead is in (hub/loops/runner.rs): Cue's (a round, a carry-on, your answer passed on) or yours (you
//! wrote to its lead in its chat mid-run). A turn you started is no round's end: the run pauses as it starts, so its
//! end runs no check and uses no round, and Resume carries on with the round it was in.
//!
//! What Cue sent each run's lead is kept here, in memory: a message its lead takes that Cue didn't send is yours.
//! After a restart nothing is kept until Cue sends again, and until then every message is taken as Cue's.
//!
//! So is each lead whose turn isn't the round's and hasn't ended yet (one you started, or one Pause stopped): Resume
//! before it ends waits for that end, then carries on, so the end is never taken for a round's.

use crate::hub::*;
use crate::db;
use std::collections::HashMap;
use std::sync::Mutex;

/// Per run: the messages Cue sent its lead that it hasn't taken yet (the last few).
static SENT: Mutex<Option<HashMap<String, Vec<String>>>> = Mutex::new(None);

/// How many of a run's sent messages are kept waiting to be taken.
const KEEP: usize = 6;

/// Per lead: a turn that isn't the round's is under way, and whether Resume waits for its end.
static OUT: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);

/// Lead `sid` is in a turn that isn't the round's (yours, or one Pause stopped whose end is still to come).
pub(crate) fn turn_out(sid: &str) {
    let mut out = crate::locking::lock(&OUT, "loop turns out");
    out.get_or_insert_with(HashMap::new).entry(sid.to_string()).or_insert(false);
}

/// Whether lead `sid` is in such a turn.
pub(super) fn turn_still_out(sid: &str) -> bool {
    let out = crate::locking::lock(&OUT, "loop turns out");
    out.as_ref().is_some_and(|m| m.contains_key(sid))
}

/// Resume came while lead `sid`'s turn runs: its run carries on once that turn ends.
pub(super) fn resume_after(sid: &str) {
    #[cfg(test)]
    BEFORE_RESUME_MARK.with(|h| h.borrow_mut().take()).map(|f| f());
    let mut out = crate::locking::lock(&OUT, "loop turns out");
    out.get_or_insert_with(HashMap::new).insert(sid.to_string(), true);
}

#[cfg(test)]
thread_local! {
    /// Runs once, just before Resume marks its wait: a test ends the lead's turn there.
    pub(crate) static BEFORE_RESUME_MARK: std::cell::RefCell<Option<Box<dyn FnOnce()>>> = std::cell::RefCell::new(None);
}

/// Lead `sid`'s turn ended: whether Resume waits on it (the run carries on now).
pub(super) fn turn_over(sid: &str) -> bool {
    let mut out = crate::locking::lock(&OUT, "loop turns out");
    out.as_mut().and_then(|m| m.remove(sid)).unwrap_or(false)
}

/// Cue sent run `id`'s lead `text`.
pub(super) fn cue_sent(id: &str, text: &str) {
    let mut sent = crate::locking::lock(&SENT, "loop messages sent");
    let list = sent.get_or_insert_with(HashMap::new).entry(id.to_string()).or_default();
    list.push(plain(text));
    if list.len() > KEEP {
        list.remove(0);
    }
}

/// Whether `text`, taken by run `id`'s lead, is Cue's (it's then no longer waiting). Nothing kept for the run (Cue
/// restarted since it last sent): Cue's.
fn from_cue(id: &str, text: &str) -> bool {
    let taken = plain(text);
    let mut sent = crate::locking::lock(&SENT, "loop messages sent");
    let Some(list) = sent.as_mut().and_then(|m| m.get_mut(id)) else { return true };
    let at = list.iter().position(|s| same(s, &taken));
    match at {
        Some(i) => {
            list.remove(i);
            true
        }
        None => false,
    }
}

/// A message with its spacing evened out (Claude Code may echo it back trimmed or rewrapped).
fn plain(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// How much of a message's start must match for a longer echo of it to count as the same: a short message of yours
/// ("Carry on", "stop") is never matched inside one of Cue's.
const SAME_START: usize = 40;

/// Whether two messages are the same one: equal, or one starts with the other's start (a message echoed back with
/// what went with it), the shorter at least SAME_START characters.
fn same(a: &str, b: &str) -> bool {
    let (short, long) = if a.chars().count() <= b.chars().count() { (a, b) } else { (b, a) };
    let start: String = short.chars().take(120).collect();
    a == b || (start.chars().count() >= SAME_START && long.starts_with(&start))
}

impl Hub {
    /// Lead `sid` took a message (`text`): one Cue didn't send is yours, and the turn it's in is yours too. Its run,
    /// at work on a round, pauses now (Resume carries on with that round); one already paused waits for that turn's
    /// end before Resume carries on.
    pub(super) fn loop_taken(&self, sid: &str, text: &str) {
        let at_work = |r: &db::Run| r.status == "working" && r.round > 0;
        let Some(mut run) = db::runs().into_iter().find(|r| r.session_id == sid && (at_work(r) || r.status == "paused")) else { return };
        if from_cue(&run.id, text) {
            return;
        }
        turn_out(sid);
        if run.status == "paused" {
            return;
        }
        run.status = "paused".into();
        run.why = format!("You wrote to its lead, so this turn is yours. Resume and it carries on with round {}.", run.round);
        run.step = String::new();
        self.loop_save(&run);
        self.loops_changed();
    }
}

#[cfg(test)]
mod owner_tests {
    use super::{cue_sent, from_cue};

    #[test]
    fn a_message_cue_sent_is_cues_once_and_anything_else_is_yours() {
        assert!(from_cue("r-owner-none", "anything"), "nothing kept: Cue's");
        cue_sent("r-owner-1", "Round 2 of 3: `cargo test` failed.\n\nFix it.");
        assert!(!from_cue("r-owner-1", "Look at app.txt first"));
        assert!(from_cue("r-owner-1", "Round 2 of 3: `cargo test` failed. Fix it."), "spacing aside, the same message");
        assert!(!from_cue("r-owner-1", "Round 2 of 3: `cargo test` failed. Fix it."), "taken once");
    }

    #[test]
    fn a_short_message_of_yours_inside_one_of_cues_is_still_yours() {
        cue_sent("r-owner-2", "Carry on with round 2 of 3: Make the date tests pass\n\nEnd your turn when you think cargo test passes.");
        assert!(!from_cue("r-owner-2", "Carry on"), "a start too short to be Cue's message");
        assert!(!from_cue("r-owner-2", "stop"));
        assert!(!from_cue("r-owner-2", "round 2 of 3"), "inside it, not its start");
        assert!(from_cue("r-owner-2", "Carry on with round 2 of 3: Make the date tests pass End your turn when you think cargo test passes. [image]"), "echoed with what went with it");
    }
}
