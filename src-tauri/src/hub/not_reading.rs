//! A hosted session that stopped reading its input (#1361, fix 1 of docs/reviews/send-reliability-review-2.md): its
//! host says a line to it isn't going in, and once Cue has seen it idle (no turn, not compacting) about IDLE_MS more,
//! Cue does what Send again does: starts it again, and what it hadn't read goes in once. Set off by the host's fact and
//! the session being idle, never by a stopwatch on a session at work: one busy is looked at again later, never closed.

use super::*;

/// How long a session that isn't reading its input is seen idle before Cue starts it again.
pub(super) const IDLE_MS: u64 = 10_000;
/// Started again for this within this long, it isn't again: one that won't read even fresh is left as it is (its
/// bubble says it isn't reading), so it's never started over and over.
const AGAIN_AFTER_MS: u64 = 5 * 60_000;

impl Hub {
    /// Session `sid`'s host says a line to its agent's input isn't all in: the oldest message of yours on its way says
    /// it isn't reading, and Cue looks again in IDLE_MS.
    pub(super) fn not_reading(&self, sid: &str) {
        crate::send_timing::step(sid, "stuck");
        let changed = self.write(|st| match st.sessions.first_pending(sid) {
            Some(text) => st.sessions.step_to(sid, &text, "not_reading", "not reading: its host says it isn't reading its input"),
            None => false,
        });
        if changed {
            self.changed();
        }
        let sid = sid.to_string();
        self.later(IDLE_MS, move |h| h.restart_if_not_reading(&sid, false));
    }

    /// IDLE_MS after its host said it isn't reading (or after Cue last looked): its message still not in and the
    /// session idle at this look and the one before, Cue starts it again with what it hadn't read. At work, compacting
    /// or just back from either: looked at again later. Gone in, read, or ended: nothing to do.
    fn restart_if_not_reading(&self, sid: &str, busy_before: bool) {
        if !self.read(|st| st.sessions.pending_at(sid, "not_reading")) || !self.hosted_for(sid).running(sid) {
            return;
        }
        if self.at_work(sid) || busy_before {
            let busy = self.at_work(sid);
            let sid = sid.to_string();
            self.later(IDLE_MS, move |h| h.restart_if_not_reading(&sid, busy));
            return;
        }
        let now = crate::clock::now_ms();
        if self.read(|st| st.not_reading_restarted.get(sid).is_some_and(|at| now.saturating_sub(*at) < AGAIN_AFTER_MS)) {
            eprintln!("cue: hosted session {sid}: still isn't reading its input, but was started again for that just now: left as it is");
            return;
        }
        let gate = self.typing_gate(sid);
        let Ok(_typing) = super::send::wait_turn(&gate, true) else { return };
        // Looked at again under its gate: it may have read it, or started a turn, meanwhile.
        if !self.read(|st| st.sessions.pending_at(sid, "not_reading")) || self.at_work(sid) {
            return;
        }
        let Some(origin) = self.hosted_origin(sid) else { return };
        eprintln!("cue: hosted session {sid}: it isn't reading its input and has been idle {IDLE_MS} ms: starting it again");
        crate::send_timing::step(sid, "restarted");
        self.write(|st| st.not_reading_restarted.insert(sid.to_string(), now));
        if let Err(e) = self.start_again_with_unread(sid, origin, "Cue started it again: it wasn't reading its input") {
            eprintln!("cue: hosted session {sid}: couldn't be started again: {e}");
        }
    }

    /// Whether session `sid` is doing something: a turn (as Cue shows it, or as its agent says), or compacting.
    fn at_work(&self, sid: &str) -> bool {
        self.read(|st| st.sessions.state(sid).as_deref() == Some("working") || st.sessions.compacting_since(sid) > 0) || self.hosted_for(sid).in_turn(sid)
    }
}
