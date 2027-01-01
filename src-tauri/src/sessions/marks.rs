//! Your own marks on a session: put off for later, starred, and "tell me" when its turn is done.

use super::Sessions;

impl Sessions {
    /// Put off for later, or back (`on` false). True if that changed anything.
    pub fn set_later(&mut self, session_id: &str, on: bool) -> bool {
        let Some(s) = self.0.get_mut(session_id) else { return false };
        if (s.later_ms > 0) == on {
            return false;
        }
        s.later_ms = if on { crate::model::now_ms() } else { 0 };
        true
    }

    /// Star it, or unstar it (`on` false). True if that changed anything.
    /// A star carried over to a session's new record (Move to Cue), with when it was first starred.
    pub fn restore_star(&mut self, session_id: &str, starred_ms: u64) {
        if let Some(s) = self.0.get_mut(session_id) {
            s.starred_ms = starred_ms;
        }
    }

    pub fn set_starred(&mut self, session_id: &str, on: bool) -> bool {
        let Some(s) = self.0.get_mut(session_id) else { return false };
        if (s.starred_ms > 0) == on {
            return false;
        }
        s.starred_ms = if on { crate::model::now_ms() } else { 0 };
        true
    }

    /// Pin it to the top of a list, or unpin it (`on` false). True if that changed anything.
    pub fn set_pinned(&mut self, session_id: &str, on: bool) -> bool {
        let Some(s) = self.0.get_mut(session_id) else { return false };
        if (s.pinned_ms > 0) == on {
            return false;
        }
        s.pinned_ms = if on { crate::model::now_ms() } else { 0 };
        true
    }

    /// Snooze it until `until_ms`, or wake it (0). True if that changed anything.
    pub fn set_snooze(&mut self, session_id: &str, until_ms: u64) -> bool {
        let Some(s) = self.0.get_mut(session_id) else { return false };
        if s.snooze_ms == until_ms {
            return false;
        }
        s.snooze_ms = until_ms;
        s.snoozed_at_ms = if until_ms > 0 { crate::model::now_ms() } else { 0 };
        true
    }

    /// How full its context is now, 0–100 (0: not known). True if that changed anything.
    pub fn set_context(&mut self, session_id: &str, pct: u8) -> bool {
        let Some(s) = self.0.get_mut(session_id) else { return false };
        if s.context_pct == pct {
            return false;
        }
        s.context_pct = pct;
        true
    }

    /// "Tell me" on this turn, or off (`on` false). True if that changed anything.
    pub fn set_watch(&mut self, session_id: &str, on: bool) -> bool {
        let Some(s) = self.0.get_mut(session_id) else { return false };
        if (s.watch_ms > 0) == on {
            return false;
        }
        s.watch_ms = if on { crate::model::now_ms() } else { 0 };
        // Off: a sound you asked for in words goes with it (#2182).
        if !on {
            s.ring = None;
        }
        true
    }

    /// Its turn ended: whether you asked to be told (and the ask is spent). Not while a crew member of its is still at
    /// work (#1867), nor its own background commands (#2182): the ask stays for the turn their reports wake. A sound
    /// you asked for once its work is over is spent with it, unless every time.
    pub fn take_watch(&mut self, session_id: &str) -> bool {
        if self.crew_at_work(session_id) || self.runs_on(session_id) {
            return false;
        }
        let Some(s) = self.0.get_mut(session_id) else { return false };
        let took = std::mem::take(&mut s.watch_ms) > 0;
        if took && s.ring.as_ref().is_some_and(|r| r.moment.is_empty() && !r.every) {
            s.ring = None;
        }
        took
    }

    /// A crew member of its at work, or in review (#1867): it's at work through them, whatever its own state.
    pub fn crew_at_work(&self, session_id: &str) -> bool {
        self.0.get(session_id).is_some_and(|s| s.team.iter().any(|t| t.working() || t.state == "reviewing"))
    }

    /// The turn you asked about ended, after `took` ms: its chat says so until the next one starts.
    pub fn set_told(&mut self, session_id: &str, took: u64) {
        if let Some(s) = self.0.get_mut(session_id) {
            s.told_ms = took.max(1);
        }
    }

    /// Your yes to its release, given at `at_ms` (0: none, or used up): hub/said_yes.rs.
    pub fn set_release_yes(&mut self, session_id: &str, at_ms: u64) {
        if let Some(s) = self.0.get_mut(session_id) {
            s.release_yes_ms = at_ms;
        }
    }

    /// When you said yes to its release; 0 = you didn't.
    pub fn release_yes(&self, session_id: &str) -> u64 {
        self.0.get(session_id).map_or(0, |s| s.release_yes_ms)
    }

    pub fn is_later(&self, session_id: &str) -> bool {
        self.0.get(session_id).is_some_and(|s| s.later_ms > 0)
    }
}
