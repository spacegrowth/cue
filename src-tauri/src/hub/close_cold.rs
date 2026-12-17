//! Cold sessions close by themselves (#1604, work/session-closing.md). Resting (rest.rs) only frees a session's
//! memory: the session stays open in every list for good. This closes one nobody needs, as Close does: its chat and
//! record are kept under Closed, and Resume brings it back.
//!
//! A session Cue runs (hosted), on this Mac or another machine, closes once it has been idle `CLOSE_AFTER_MS` (3 days),
//! or `CLOSE_BIG_AFTER_MS` (1 day) when it's one the Desk already gives no new work cold (its size at or over the
//! Desk's cold mark, 200k unless its Limits say). Never one starred or pinned, a Desk's lead, asking you something,
//! holding a Desk item that isn't done (one waiting for your check too), or with anything still going (rest.rs
//! nothing_going). Never a session in a terminal: its process is the terminal's, and you may be in it. One on a machine
//! Cue can't reach waits until it can.
//!
//! Nothing closes until you say yes once (config::close_cold, asked in the window with the count that would close);
//! after that on the ~10 s tick, a few at a time, off the main thread (usage.rs). On top of the days, a Desk keeps at
//! most so many idle sessions open (idle_cap.rs, #1715).

use super::*;
use crate::sessions::Session;

const DAY_MS: u64 = 24 * 3600 * 1000;
/// Idle this long, a cold session with no open item closes.
pub(crate) const CLOSE_AFTER_MS: u64 = 3 * DAY_MS;
/// Idle this long, one the Desk gives no new work cold (its size) closes.
pub(crate) const CLOSE_BIG_AFTER_MS: u64 = DAY_MS;
/// At most this many close on one tick: the first run has hundreds, and each close is an "ended" of its own.
const CLOSE_PER_TICK: usize = 20;

/// Whether `s` closes now (see the module's note).
pub(crate) fn can_close(st: &Store, s: &Session, now: u64) -> bool {
    let sid = s.origin.session_id.as_str();
    let idle_for = now.saturating_sub(s.since_ms);
    if !s.origin.hosted || !matches!(s.state.as_str(), "waiting" | "stopped") || s.since_ms == 0 || idle_for < CLOSE_BIG_AFTER_MS {
        return false;
    }
    if s.starred_ms > 0 || s.pinned_ms > 0 || st.desk.lead_of(sid).is_some() {
        return false;
    }
    if !s.origin.machine.is_empty() && st.unreachable.contains(&s.origin.machine) {
        return false;
    }
    let holds = st.desk.items.iter().any(|i| !matches!(i.state.as_str(), "done" | "dropped") && i.holder.as_ref().is_some_and(|h| h.is(sid)));
    // Any card of its but a plain "your turn" is a question waiting on you (as Close itself says, sessions.rs closable).
    let asks = st.items.iter().any(|i| i.origin.session_id == sid && i.kind != "waiting");
    if holds || asks || !nothing_going(st, s) {
        return false;
    }
    idle_for >= CLOSE_AFTER_MS || too_big_to_wake(st, s, now)
}

/// Its cache ran out and it's at or over its Desk's cold mark, the size from which the Desk starts a fresh session
/// rather than wake it (desk/hub/lead/run.rs cold_no_new_work). Unknown size: not big.
fn too_big_to_wake(st: &Store, s: &Session, now: u64) -> bool {
    let Some(v) = st.insight.get(&s.origin.session_id) else { return false };
    let (tokens, until) = (v["tokens"].as_u64().unwrap_or(0), v["until_ms"].as_u64().unwrap_or(0));
    until <= now && tokens >= crate::desk::lands::limits::COLD_MAX.tokens(&s.project)
}

use super::rest::nothing_going;

/// The sessions that would close now, ids.
pub(crate) fn due(st: &Store, now: u64) -> Vec<String> {
    st.sessions.all().iter().filter(|s| can_close(st, s, now)).map(|s| s.origin.session_id.clone()).collect()
}

/// For the window: how many would close now, while you haven't answered whether Cue closes them (0 after).
pub(crate) fn due_view(st: &Store, now: u64, asked: Option<bool>) -> usize {
    if asked.is_some() {
        return 0;
    }
    st.sessions.all().iter().filter(|s| can_close(st, s, now)).count()
}

impl Hub {
    /// Close the cold sessions that are due, once you said yes (see the module's note).
    pub(crate) fn close_cold(&self) {
        if crate::config::close_cold() != Some(true) {
            return;
        }
        let ids = self.read(|st| due(st, now_ms()));
        for sid in ids.into_iter().take(CLOSE_PER_TICK) {
            self.close_one_if(&sid, "cold and idle for days", can_close);
        }
        // On top of the days, at most so many idle sessions a Desk (#1715, idle_cap.rs).
        self.close_over_cap();
    }

    /// Close `sid` as Close does, `still` looked at once more under its typing gate: a message being sent to it right
    /// now means it isn't idle (the next tick looks again). `why` for the log.
    pub(super) fn close_one_if(&self, sid: &str, why: &str, still: impl Fn(&Store, &Session, u64) -> bool) {
        let gate = self.typing_gate(sid);
        let Some(_typing) = super::send::turn_if_free(&gate) else { return };
        let Some(origin) = self.read(|st| st.sessions.get(sid).filter(|s| still(st, s, now_ms())).map(|s| s.origin.clone())) else { return };
        match super::resuming::close_hosted(self, origin) {
            Ok(_) => eprintln!("cue: {sid} was {why}: closed (its chat is kept; Resume brings it back)"),
            Err(e) => eprintln!("cue: {sid} was due to close: {e}"),
        }
    }
}
