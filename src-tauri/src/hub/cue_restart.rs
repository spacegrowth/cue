//! A hosted session Cue starts again by itself (#1465): it stopped reading its input (not_reading.rs), Send again, or
//! Claude Code exited before reading a message (hosted_again.rs). Each goes through the same restart as ⋯ → Restart
//! session (sessions.rs restart_begin / restart_step / restart_end), with why, so its pane shows the same cover
//! ("Starting <name> again", the reason, Stop · Start · Load) and its chat a "Started again" line once it's back.

use super::*;

/// How long Cue waits for a session it started again to show up as running before it takes the cover away anyway.
const UP_WITHIN_MS: u64 = 20_000;
/// How often it looks meanwhile.
const UP_EVERY_MS: u64 = 300;

impl Hub {
    /// Cue starts session `sid` again by itself, because `why` (said on its cover and its "Started again" line).
    pub(super) fn cue_restart_begin(&self, sid: &str, why: &str) {
        let held = self.session_record(sid);
        let r = Restart { step: "stop", since_ms: now_ms(), servers: None, mcp: false, held, why: Some(why.to_string()) };
        self.write(|st| st.restarting.insert(sid.to_string(), r));
        self.changed();
    }

    /// Its agent was started again: the cover stays on "Load" until it's up (`up_by`), then the restart ends.
    /// Started on another machine, Claude Code's list here never has it: up once its host runs it.
    pub(super) fn cue_restart_loading(&self, sid: &str) {
        self.restart_step(sid, "load");
        let here = self.hosted_origin(sid).is_some_and(|o| o.machine.is_empty());
        let until = now_ms() + UP_WITHIN_MS;
        let sid = sid.to_string();
        self.later(UP_EVERY_MS, move |h| h.cue_restart_watch(&sid, here, until));
    }

    /// Its agent exited while Cue was starting it again by itself: the cover goes, its line saying it didn't come back.
    pub(super) fn cue_restart_gone(&self, sid: &str) {
        if self.read(|st| st.restarting.get(sid).is_some_and(|r| r.why.is_some())) {
            self.restart_end(sid, Some("Claude Code closed again before it was back"));
        }
    }

    fn cue_restart_watch(&self, sid: &str, here: bool, until: u64) {
        if !self.read(|st| st.restarting.contains_key(sid)) {
            return;
        }
        let up = self.hosted_for(sid).running(sid) && (!here || crate::logs::live::listed_now(sid));
        if up || now_ms() >= until {
            self.restart_end(sid, None);
            return;
        }
        let sid = sid.to_string();
        self.later(UP_EVERY_MS, move |h| h.cue_restart_watch(&sid, here, until));
    }
}
