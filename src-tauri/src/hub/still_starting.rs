//! A hosted session's process that isn't up yet (#2162, hosted/up.rs, docs/reviews/session-not-reading.md): Claude Code
//! answers nothing until its start hooks are done, minutes for a slow one. Started again for that silence, it ran them
//! all over. So it's waited for, however long, and your messages say so: "starting", then past SAY_MS what it waits for
//! ("start_hook", "still_starting"), with Start it again there for you to choose; "delivered" once it's up.
//!
//! And the one restart a message gets by itself (not_reading.rs, or its agent ending before it read it, hosted.rs): a
//! second never helped, so it says "stuck" instead, with the same choice.

use super::*;
use crate::hosted::Up;

/// Up this long and no answer: its messages say what it's waiting for, not only that it's starting.
const SAY_MS: u64 = 30_000;

impl Hub {
    /// Whether session `sid`'s process is still starting: what it says, or doesn't, tells nothing about its input.
    pub(super) fn still_starting(&self, sid: &str) -> bool {
        matches!(self.hosted_for(sid).up(sid), Up::Starting { .. })
    }

    /// Looked at while its process is still starting, with a message of yours on its way: the message says what it
    /// waits for, once that has taken a while (the time this Mac slept apart).
    pub(super) fn say_still_starting(&self, sid: &str) {
        let Up::Starting { hook } = self.hosted_for(sid).up(sid) else { return };
        let since = self.read(|st| st.mcp.started.get(sid).copied().unwrap_or(0));
        if crate::slept::awake_ms("", since, now_ms()) < SAY_MS {
            return;
        }
        let (step, what) = if hook { ("start_hook", "still starting: a start hook of it is running, and it reads nothing until that's done") } else { ("still_starting", "still starting: it hasn't answered yet") };
        if self.write(|st| st.sessions.step_starting(sid, step, what)) {
            crate::send_timing::reading(sid, &format!("{what}; left to it. {}", self.hosted_for(sid).doing_was(sid)));
            self.changed();
        }
    }

    /// Session `sid`'s process is up: what's on its way to it is delivered, or received while some of it still goes in.
    pub(super) fn came_up(&self, sid: &str) {
        if self.write(|st| st.sessions.step_up(sid)) {
            self.changed();
        }
    }

    /// Session `sid` still doesn't take a message, and was started again for it already, or only just for another:
    /// each says so, with Start it again there. `why`: what Cue saw, for the log.
    pub(super) fn say_stuck(&self, sid: &str, why: &str) {
        crate::send_timing::reading(sid, &format!("{why}, but it was started again for it once already: said on the message, nothing started again"));
        if self.write(|st| st.sessions.step_stuck(sid)) {
            self.changed();
        }
    }
}

impl Store {
    /// Session `sid` is being started again by itself for the messages on their way to it: the one time each gets.
    pub(super) fn note_started_again_for(&mut self, sid: &str) {
        let waiting = self.sessions.all_pending_at(sid);
        self.started_again_for.insert(sid.to_string(), waiting);
    }

    /// Whether session `sid`, ended with messages on their way to it, is started again for them: noted, so only once.
    pub(super) fn start_again_once(&mut self, sid: &str) -> bool {
        let again = self.sessions.first_pending(sid).is_some() && !self.started_again_for(sid);
        if again {
            self.note_started_again_for(sid);
        }
        again
    }

    /// Whether Cue started session `sid` again by itself already for a message still on its way to it.
    pub(super) fn started_again_for(&self, sid: &str) -> bool {
        let waiting = self.sessions.all_pending_at(sid);
        self.started_again_for.get(sid).is_some_and(|m| waiting.iter().any(|w| m.contains(w)))
    }
}
