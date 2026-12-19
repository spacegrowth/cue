//! Where a parked item was as it was parked (#1727): Park works from any state, and Start / Unpark puts it back there.

use super::Holder;
use serde::{Deserialize, Serialize};

/// An item's place as it was parked: its state and what it waited on or who held it. Its copy, branch, notes and
/// landing (`finish`) stay on the item itself, untouched while it's parked. Saved.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ParkedFrom {
    /// "new" | "queued" | "working" | "finishing" | "to_check".
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holder: Option<Holder>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub after_why: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_for: Option<Holder>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tree_wait: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_copy_wait: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tree_wait_repo: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub crew: String,
    /// Paused as it was parked (#365): paused again as it comes back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused: Option<(u64, String)>,
}
