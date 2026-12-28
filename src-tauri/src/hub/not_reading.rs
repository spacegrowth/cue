//! A hosted Claude that stopped reading its input (#1361, fix 1 of docs/reviews/send-reliability-review-2.md): a
//! message of yours handed to it while it's idle isn't taken, and once Cue has seen it idle (no turn, not compacting,
//! not waiting on you) about IDLE_MS, Cue does what Send again does: starts it again, and what it hadn't read goes in
//! once. Never a stopwatch on a session at work: one busy is looked at again later, never closed.
//!
//! Two things set the look off. Its host saying a line to it isn't going in (`HostedEvent::NotReading`): only ever the
//! first line that sticks, since every line after waits behind it in the host with nothing more said, and that first
//! one is often Cue's own (the Desk's summary after a compaction), not a message of yours. And each message of yours
//! handed to it: an idle Claude takes a message in a second or two, so one still not taken IDLE_MS later, with nothing
//! else going on, is one it isn't reading, whatever the host said (a short line goes all in, read or not).
//!
//! Slow isn't stuck (#1468, docs/reviews/lead-delivered-waiting.md): on a busy Mac a Claude has read its input 12.6 s
//! on. So a message in its input but not taken waits two looks, IDLE_MS apart, before the session is started again
//! (one, as before, when its host hasn't got it all in, or said the line isn't going in), and never while its own log has the message
//! (it read it; its turn is only slow to start).

use super::*;

/// How long a session not reading its input is seen idle before Cue starts it again.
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
        self.look_for_not_reading(sid);
    }

    /// A message of yours was just handed to session `sid` (#1361): looked at again in IDLE_MS, to see it was taken.
    /// Busy now, it's looked at once more after that, so a turn just ending gets its moment to read it.
    pub(super) fn look_for_not_reading(&self, sid: &str) {
        if !self.reads_messages_at_once(sid) {
            return;
        }
        let (sid, busy) = (sid.to_string(), self.at_work(sid));
        self.later(IDLE_MS, move |h| h.restart_if_not_reading(&sid, busy, false));
    }

    /// IDLE_MS after a message was handed to it or its host said it isn't reading (or after Cue last looked): a
    /// message of yours still not taken, the session idle at this look and the two before (`idle_before`: the last
    /// look found it idle too), and its own log without that message, Cue starts it again with what it hadn't read.
    /// At work, compacting, waiting on you, or just back from any: looked at again later. Its log has the message
    /// (#1468: Claude Code's `enqueue` line): it reads its input, only slowly (a busy Mac, a long step before its
    /// turn), and is left to it. Read, ended, or being started (a wake's own watch has it): nothing to do.
    fn restart_if_not_reading(&self, sid: &str, busy_before: bool, idle_before: bool) {
        if !self.unread_by_running(sid) {
            return;
        }
        // One it was asked to drop and hasn't said (#2040): known first, so a restart never hands it over again.
        if self.at_work(sid) || busy_before || self.taking_back(sid) {
            let busy = self.at_work(sid);
            let sid = sid.to_string();
            self.later(IDLE_MS, move |h| h.restart_if_not_reading(&sid, busy, false));
            return;
        }
        if self.reads_it_slowly(sid) {
            eprintln!("cue: hosted session {sid}: a message of yours not taken yet, but its log has it: it's reading its input, only slowly, so it's left to it");
            return;
        }
        // Idle and nothing in its log the first time, the oldest message all in its input: once more before calling it
        // not reading (#1468: a lead on a busy Mac read its input 12.6 s on, after Cue had closed it at 10). One whose
        // host hasn't got it all in (or said the line isn't going in) is no slow reader: started again now.
        if !idle_before && self.read(|st| st.sessions.first_pending_in(sid).is_some()) {
            let sid = sid.to_string();
            self.later(IDLE_MS, move |h| h.restart_if_not_reading(&sid, false, true));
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
        if !self.unread_by_running(sid) || self.at_work(sid) || self.reads_it_slowly(sid) {
            return;
        }
        let Some(origin) = self.hosted_origin(sid) else { return };
        eprintln!("cue: hosted session {sid}: a message of yours not taken, not in its log, and it idle: it isn't reading its input, starting it again");
        crate::send_timing::step(sid, "stuck");
        crate::send_timing::step(sid, "restarted");
        self.write(|st| st.not_reading_restarted.insert(sid.to_string(), now));
        if let Err(e) = self.start_again_with_unread(sid, origin, "Cue started it again: it wasn't reading its input", "It stopped reading your messages, so Cue is starting it again on the same conversation.") {
            eprintln!("cue: hosted session {sid}: couldn't be started again: {e}");
        }
    }

    /// Whether session `sid` runs, isn't being started (a wake has its own watch: a long chat can take a while to load,
    /// #1345), and hasn't taken a message of yours, which is with it (not held for a connection that's down, #1346).
    fn unread_by_running(&self, sid: &str) -> bool {
        self.hosted_for(sid).running(sid) && !self.hosted_for(sid).holding(sid) && self.read(|st| !st.hosted_waking.contains_key(sid) && st.sessions.has_unread(sid))
    }

    /// Whether session `sid`'s own log (on this Mac, or mirrored here) has a message of yours it hasn't been seen to
    /// take: Claude Code writes `enqueue` as it reads one from its input, before its turn starts (#1468). It is
    /// reading its input, however slowly.
    fn reads_it_slowly(&self, sid: &str) -> bool {
        let Some(origin) = self.hosted_origin(sid) else { return false };
        let Some(log) = super::send::log_here(&origin) else { return false };
        self.read(|st| st.sessions.all_pending(sid)).iter().any(|t| crate::transcript::queued_state(log, t).is_some())
    }

    /// Whether `sid` is a Claude its host runs: one that says at once when it reads a message (its turn starts), with
    /// an inbox there (#1345), the one a host's "isn't reading" comes from. Codex and Pi say they read their own ways,
    /// and aren't looked at.
    fn reads_messages_at_once(&self, sid: &str) -> bool {
        self.ports.hosted.keeps_inbox(sid) && self.hosted_origin(sid).is_some_and(|o| o.harness.is_empty() || o.harness == "claude")
    }

    /// Whether session `sid` is doing something: a turn (as Cue shows it, or as its agent says), waiting on your answer,
    /// or compacting.
    pub(super) fn at_work(&self, sid: &str) -> bool {
        self.read(|st| matches!(st.sessions.state(sid).as_deref(), Some("working" | "deciding")) || st.sessions.compacting_since(sid) > 0)
            || self.hosted_for(sid).in_turn(sid)
    }
}
