//! Where a message of yours to a hosted session is, as the facts come in (#1345, #1346): handed over (received by its
//! host, or held while the connection to its machine is down), with its host once the connection is back, all in the
//! session's input. Read is it being taken (hosted.rs `hosted_taken`).

use super::*;

impl Hub {
    /// The step a message just handed to session `sid` is at, and the words for its record: held for a connection to
    /// its machine that is down (#1346: it goes once, when that's back), else with its host (`woke`: started again
    /// for it).
    pub(super) fn handed_step(&self, sid: &str, woke: Option<i32>) -> (&'static str, &'static str) {
        if self.hosted_for(sid).holding(sid) {
            return ("connection", "waiting for the connection: it goes once, when the connection to its machine is back");
        }
        // Not up yet, or Cue is starting it again (#1468): it reads this once it is.
        if self.not_up(sid) {
            return ("starting", "with its host, but it's still being started: it reads it once it's up");
        }
        ("received", if woke.is_some() { "received: handed over, once started again" } else { "received: handed over" })
    }

    /// Session `sid`'s host says message `text` got as far as `step`: "received" (held while the connection was down,
    /// and with the host now) or "delivered" (all of it in its input).
    pub(super) fn message_step(&self, sid: &str, text: &str, step: &str) {
        let what = match step {
            "received" => "received: the connection is back, and its host has it",
            _ => "delivered: all of it is in its input",
        };
        crate::send_timing::step_of(sid, step, text);
        // All in while its session is still starting (#1468, #2162): it says Starting it until it's up, not Delivered.
        let starting = step == "delivered" && self.not_up(sid);
        if self.write(|st| if starting { st.sessions.all_in_while_starting(sid, text) } else { st.sessions.step_to(sid, text, step, what) }) {
            self.changed();
        }
    }

    /// Whether session `sid`'s process isn't up yet, as it says itself (#2162); one that doesn't say, as far as Cue
    /// knows from having started it again.
    fn not_up(&self, sid: &str) -> bool {
        match self.hosted_for(sid).up(sid) {
            crate::hosted::Up::Starting { .. } => true,
            crate::hosted::Up::Up => false,
            crate::hosted::Up::Unknown => self.read(|st| started_again(st, sid)),
        }
    }
}

/// Whether Cue is starting session `sid` again by itself (#1468: not reading, Send again, its agent closing before it
/// read) and the process it started hasn't taken a message yet. A wake from rest isn't one.
fn started_again(st: &Store, sid: &str) -> bool {
    st.hosted_waking.get(sid).is_some_and(|pid| st.hosted_started_again.get(sid) == Some(pid))
}
