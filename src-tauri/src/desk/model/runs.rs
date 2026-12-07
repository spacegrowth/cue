//! What an open item's loop runs found (#1404, #1406): a check of it failed again, or all of a fixed item's passed.

use serde::{Deserialize, Serialize};

/// A check of an open item's failed again in a later loop run (#1404, `DeskItem::failed_again`).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct FailedAgain {
    /// When Cue saw it (ms).
    pub at: u64,
    /// The run it failed in, and the check.
    pub run: String,
    pub check: String,
}

/// A loop run in which all of a fixed item's checks passed (#1406, `DeskItem::good_runs`).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct GoodRun {
    /// When Cue saw it (ms), and the run.
    pub at: u64,
    pub run: String,
}
