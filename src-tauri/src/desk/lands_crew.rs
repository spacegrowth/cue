//! A Desk's crew choices (#943), part of how work lands (desk/lands.rs): their ranges, defaults, and reading them.

use super::{of_in, Place};
use serde_json::Value;

/// Crew members at once: the most teammates a session of the Desk runs together.
pub const CREW_AT_ONCE: (u32, u32) = (1, 9);
/// Crew members at once when not set.
pub const CREW_AT_ONCE_DEFAULT: u32 = 3;
/// Rounds of fixes Cue sends a teammate by itself before the next review waits for you.
pub const CREW_ROUNDS: (u32, u32) = (0, 5);
/// Rounds of fixes when not set: as a session with no Desk has (hub/team/review.rs `AUTO_FIX_ROUNDS`).
pub const CREW_ROUNDS_DEFAULT: u32 = 1;

/// A Desk's crew choices (#943), as they hold now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Crew {
    /// "auto", "on" or "off".
    pub split: &'static str,
    /// "auto" (the lead handles a review) or "wait" (ask me).
    pub back: &'static str,
    /// "code", "always", "never" or "commit".
    pub review: &'static str,
    pub at_once: u32,
    pub rounds: u32,
}

impl Default for Crew {
    fn default() -> Self {
        Crew { split: "auto", back: "auto", review: "code", at_once: CREW_AT_ONCE_DEFAULT, rounds: CREW_ROUNDS_DEFAULT }
    }
}

/// The two crew numbers: their key, their words in a refusal, their range.
pub(super) const CREW_NUMBERS: [(&str, &str, (u32, u32)); 2] = [("crew_at_once", "Crew members at once", CREW_AT_ONCE), ("crew_rounds", "Rounds of fixes", CREW_ROUNDS)];

pub(super) fn crew_number(key: &str, v: &Value) -> Option<u32> {
    let (_, _, (lo, hi)) = CREW_NUMBERS.iter().find(|(k, _, _)| *k == key)?;
    v.as_u64().filter(|n| (*lo as u64..=*hi as u64).contains(n)).map(|n| n as u32)
}

/// Desk `project`'s crew choices in config `c`: what you saved, the defaults for the rest.
pub fn crew_in(c: &Value, project: &str) -> Crew {
    of_in(c, project, Place::Repo).crew
}

/// Desk `project`'s crew choices now (config is held in memory: safe under the store's lock).
pub fn crew_of(project: &str) -> Crew {
    crew_in(&crate::config::load(), project)
}
