//! A session at its prompt waiting on its background agents, when they can't report (#2049, from #2045's report):
//! - all of them quiet with nothing open (sessions/quiet.rs): it says "Its agent looks stuck", its Desk item stalls, and
//!   a session Cue runs is told once a quiet spell;
//! - its process gone: they ran inside it and went with it, so it stops, saying so.
//!
//! An agent with a long tool call open, or with lines still coming, is at work: never called stuck.

use super::*;
use crate::sessions::Kind;

/// What a session whose agents ended with its process says (its card, its Desk item's last words).
pub(crate) const AGENTS_ENDED: &str = "Stopped: its agents ended with Claude";

/// A session whose log was last written `at`, mid-turn handing its work to an agent it waits on: when it was last
/// heard of counting that agent's own lines, and how long it may then be quiet before it's stuck. An agent that died,
/// or keeps retrying a request that won't go through, writes nothing: quiet past the threshold (sessions/quiet.rs)
/// with no tool call open, it's stuck. One with a call open (a long test run) is left to it, as is one with no log.
pub(super) fn delegate_quiet(path: &str, at: u64, now: u64) -> (u64, Option<u64>) {
    match crate::steps::delegate_last(path, now) {
        Some((heard, crate::sessions::quiet::Last::Call)) => (at.max(heard), None),
        Some((heard, _)) => (at.max(heard), Some(crate::sessions::quiet::quiet_ms())),
        None => (at, None),
    }
}

impl Hub {
    /// Session `o`, waiting on its background agents: whether all of them look stuck as of `now`, kept on it; told once
    /// a quiet spell (a session Cue runs: Cue never types into a terminal unasked).
    pub(super) fn helpers_quiet(&self, o: &Origin, now: u64) {
        let sid = o.session_id.as_str();
        let stuck = crate::steps::helpers_stuck(&o.transcript_path, now);
        let at = stuck.as_ref().map_or(0, |(at, _)| *at);
        if !self.write(|st| st.sessions.set_helpers_stuck(sid, at)) {
            return;
        }
        self.changed();
        let Some((at, what)) = stuck.filter(|_| o.hosted) else { return };
        let mins = crate::slept::awake_ms(&o.machine, at, now) / 60_000;
        let text = format!("(Cue) Your background agent \"{what}\" has been quiet for {mins} min with nothing running: it looks stuck. Check on it, or stop it and carry on without it.");
        if let Err(e) = self.tell_now(sid, &text, true, Kind::Nudge) {
            eprintln!("cue: couldn't tell {sid} its agent looks stuck: {e}");
        }
    }

    /// Session `o`'s process ended while it waited on its background agents: they went with it, so its turn is over,
    /// stopped, and its card says why.
    pub(super) fn agents_ended_with(&self, o: Origin) {
        self.event(o, "stopped", AGENTS_ENDED.into(), vec![], "");
        self.changed();
    }
}
