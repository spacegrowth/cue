//! A loop's teammate gone quiet (docs/cue-loops.md §3.4): no line from it for Cue's quiet threshold and nothing
//! running (sessions/quiet.rs; hub/team/mod.rs sees each quiet stretch once and hands a loop's to it here). The
//! first time, its lead is asked to wake it once with SendMessage; the second time, the loop stops for you.

use crate::db;
use crate::hub::*;
use crate::sessions::team::Teammate;

impl Hub {
    /// Teammate `t` of lead `sid` is quiet and stuck: whether a loop took it (its lead leads a running one).
    pub(super) fn loop_mate_quiet(&self, sid: &str, t: &Teammate) -> bool {
        let Some(run) = db::runs().into_iter().find(|r| r.session_id == sid && r.status == "working") else { return false };
        let mins = now_ms().saturating_sub(t.step_ms) / 60_000;
        if run.quiet_mates.iter().any(|n| *n == t.name) {
            let why = format!("{} in the crew went quiet again with nothing running ({mins} min), after its lead was asked once to wake it.", t.name);
            self.loop_stop_as(run, "mate", &why);
        } else {
            let Some(run) = db::update_run(&run.id, |r| r.quiet_mates.push(t.name.clone())) else { return true };
            let text = format!("Your teammate {name} has been quiet for {mins} min with nothing running. Wake it once with SendMessage (to: \"{name}\"): ask where it is and to finish its part. If it goes quiet again, Cue stops the loop for the user.", name = t.name);
            if let Err(e) = self.loop_send(&run, &text, crate::sessions::Kind::Nudge) {
                let why = format!("Couldn't ask the lead to wake its teammate {}: {e}", t.name);
                self.loop_stop_as(run, "error", &why);
            }
        }
        self.loops_changed();
        true
    }
}
