//! Cue's own messages never crowd out yours (#1344, docs/reviews/send-reliability-review.md step 2):
//! - a notice to a resting hosted session doesn't start it: it goes after the next message that reaches it;
//! - only a few resting sessions are started at once for messages; the rest wait their turn, their bubbles saying so.
//!
//! (Your messages going ahead of Cue's in a session's line is the typing gate's, send.rs `wait_turn`.)

use super::*;
use crate::sessions::Kind;

/// At most this many resting sessions are being started again for messages at once.
pub(crate) const MOST_STARTS: usize = 3;

/// A start holds its place this long at most: one that hasn't taken its message by then no longer holds up others.
const START_SLOT_MS: u64 = 50_000;

/// From starting a session to handing it its message, before it's marked as waking for one (`hosted_waking`).
const HAND_GRACE_MS: u64 = 10_000;

/// Whether Cue's message of kind `kind` to session `sid` only informs it: nothing to act on, so a resting session
/// reads it when it next starts. A Desk's news is its lead's work; to any other session it's a notice.
fn only_informs(st: &Store, sid: &str, kind: Kind) -> bool {
    match kind {
        Kind::Notice | Kind::Saved => true,
        Kind::Desk => st.desk.lead_of(sid).is_none(),
        _ => false,
    }
}

/// Take a place to start session `sid` at `now` (forward-only clock), if fewer than MOST_STARTS others are starting.
/// A place is held from the start until the session takes its message (or ends), for START_SLOT_MS at most.
fn take_start_slot(st: &mut Store, sid: &str, now: u64) -> bool {
    let waking = &st.hosted_waking;
    st.start_slots.retain(|s, at| {
        let age = now.saturating_sub(*at);
        s != sid && age < START_SLOT_MS && (age < HAND_GRACE_MS || waking.contains_key(s))
    });
    if st.start_slots.len() >= MOST_STARTS {
        return false;
    }
    st.start_slots.insert(sid.to_string(), now);
    true
}

impl Hub {
    /// Cue's message `text` of kind `kind` to session `sid`, held for when it next starts, if it's a hosted session at
    /// rest and the message only informs it: Some(what the sender is told). Under the session's typing gate, as the
    /// hand-over that sends what's held (`notices_after`), so none is held just after that went.
    pub(super) fn hold_notice(&self, sid: &str, text: &str, kind: Kind) -> Option<String> {
        let resting = self.hosted_origin(sid).is_some() && !self.hosted_for(sid).running(sid);
        if !resting {
            return None;
        }
        let held = self.write(|st| {
            if !only_informs(st, sid, kind) {
                return false;
            }
            st.notices_later.entry(sid.to_string()).or_default().push((text.trim().to_string(), kind));
            true
        });
        held.then(|| "held: it reads this when it next starts".to_string())
    }

    /// Cue's notices held for session `sid` (`hold_notice`), handed over after the message that just reached it, in
    /// order: each queued behind that one, so yours is read first. Under its typing gate.
    pub(super) fn notices_after(&self, sid: &str) {
        let Some(held) = self.write(|st| st.notices_later.remove(sid)) else { return };
        for (text, kind) in held {
            // Known as Cue's again: what it sent long ago may no longer be (cue_said.rs KEEP_MS).
            self.cue_says(&text, kind);
            if let Err(e) = self.send_to_hosted_held(sid, &text, &[], true, None) {
                eprintln!("cue: a notice held for {sid} didn't go: {e}");
            }
        }
    }

    /// Wait for a place to start resting session `sid` again (`take_start_slot`): while others fill them, the messages
    /// on their way to it say it's waiting to start.
    pub(super) fn start_slot(&self, sid: &str) {
        let mut waited = false;
        while !self.write(|st| take_start_slot(st, sid, crate::clock::now_mono_ms())) {
            if !waited {
                waited = true;
                crate::send_timing::step(sid, "waiting");
                if self.write(|st| st.sessions.step_all(sid, "waiting", "waiting to start: Cue starts a few sessions at a time")) {
                    self.changed();
                }
            }
            crate::clock::sleep_ms(250);
        }
        if waited {
            crate::send_timing::step(sid, "starting");
        }
        if waited && self.write(|st| st.sessions.step_all(sid, "starting", "its turn to start")) {
            self.changed();
        }
    }

    /// Session `sid` wasn't started after all: its place goes to the next.
    pub(super) fn start_slot_free(&self, sid: &str) {
        self.write(|st| st.start_slots.remove(sid));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_few_start_at_once_and_a_place_frees_once_taken_or_late() {
        let mut st = Store::default();
        for (i, sid) in ["a", "b", "c"].into_iter().enumerate() {
            assert!(take_start_slot(&mut st, sid, 1_000 + i as u64), "{sid} gets a place");
        }
        assert!(!take_start_slot(&mut st, "d", 2_000), "a fourth waits");
        // Each was handed its message and is waking; "a" took it (no longer waking).
        st.hosted_waking.insert("b".into(), 2);
        st.hosted_waking.insert("c".into(), 3);
        assert!(!take_start_slot(&mut st, "d", 5_000), "still within the hand-over grace");
        assert!(take_start_slot(&mut st, "d", 1_000 + HAND_GRACE_MS + 1), "a's place is free once it took its message");
        assert!(!take_start_slot(&mut st, "e", 1_000 + HAND_GRACE_MS + 2));
        assert!(take_start_slot(&mut st, "e", 1_000 + START_SLOT_MS + 5), "a start that hangs holds its place only so long");
    }
}
