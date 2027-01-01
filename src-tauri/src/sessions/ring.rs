//! The sound you asked for in a session's chat (#2182), as its record keeps it: what for, whether every time, and
//! whether it said already that it stopped first. What sets and rings it: hub/ring.rs.

use super::{Session, Sessions};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Ring {
    /// The moment you named, as you said it ("the tests pass"); "" for once its work is over (its `watch_ms`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub moment: String,
    /// Every time, not once: you said so.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub every: bool,
    pub at_ms: u64,
    /// It stopped, failed or asked you something before that moment, and said so: once.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub told: bool,
    /// Rang this turn (every time): its end isn't a stop before the moment. Neither kept nor sent: this turn's only.
    #[serde(skip)]
    pub rang_now: bool,
}

/// Back at work: a ring for every time its work is over waits on this turn too.
pub(super) fn again(s: &mut Session) {
    if let Some(r) = s.ring.as_mut() {
        r.rang_now = false;
    }
    if s.ring.as_ref().is_some_and(|r| r.moment.is_empty() && r.every) && s.watch_ms == 0 {
        s.watch_ms = crate::model::now_ms();
    }
}

impl Sessions {
    /// The sound you asked for, or none: whether that changed anything. Once its work is over rides ⌘D's Tell me.
    pub fn set_ring(&mut self, session_id: &str, ring: Option<Ring>) -> bool {
        let Some(s) = self.0.get_mut(session_id) else { return false };
        let watch = match (&ring, &s.ring) {
            (Some(r), _) if r.moment.is_empty() => if s.watch_ms > 0 { s.watch_ms } else { r.at_ms.max(1) },
            // Taken back: the Tell me it rode goes with it.
            (_, Some(old)) if old.moment.is_empty() => 0,
            _ => s.watch_ms,
        };
        let changed = s.ring != ring || s.watch_ms != watch;
        (s.ring, s.watch_ms) = (ring, watch);
        changed
    }

    pub fn ring(&self, session_id: &str) -> Option<Ring> {
        self.0.get(session_id)?.ring.clone()
    }

    /// It rang, or said it stopped first: spent unless every time, else marked told.
    pub fn ring_spent(&mut self, session_id: &str, rang: bool) {
        let Some(s) = self.0.get_mut(session_id) else { return };
        match s.ring.as_mut() {
            Some(r) if rang && r.every => (r.told, r.rang_now) = (false, true),
            Some(_) if rang => s.ring = None,
            Some(r) => r.told = true,
            None => {}
        }
    }

    /// Its work still goes on past its turn's end: its own background commands (tests, a build) still running.
    pub fn runs_on(&self, session_id: &str) -> bool {
        self.0.get(session_id).is_some_and(|s| s.background > 0 || s.scripts > 0)
    }
}
