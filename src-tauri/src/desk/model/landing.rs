//! How an item lands, worked out once as it says DONE and saved on it (#1333, step 1 of
//! docs/reviews/desk-settings-review.md): desk/hub/landing/answer.rs works it out, and its landing's steps read it,
//! not the Desk's setting as it is by then. A change to the Desk's settings applies to items that finish afterwards.

use serde::{Deserialize, Serialize};

/// Everything about how one item lands, as its Desk's settings said when it said DONE.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Landing {
    /// Whose settings apply: its Desk's, or the project of the repository it was routed to (#635).
    pub desk: String,
    /// Its work is the running app's own source.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub app: bool,
    /// What its folder is, which decides what can apply: "cue", "repo" or "folder" (desk/lands.rs `Place`).
    pub place: String,
    /// Where it works ("copy", "branch", "shared") and how it lands ("squash", "merge", "pr", "owner").
    #[serde(rename = "where")]
    pub at: String,
    pub how: String,
    /// The line it lands on: "" for main, else the Desk's branch for finished work (#1190).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub onto: String,
    /// The machine it lands on: "" for this Mac (#1020).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub machine: String,
    /// The way it lands by (desk/ways.rs), by name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub way: String,
    /// Its check: "steps" (`check_steps`, in order), "repo" (the repository's own, Cue's; any other has none) or "off".
    pub check: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub check_steps: Vec<String>,
    /// Its steps after landing, the app's own build, install and restart among them on the app's source.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub after_steps: Vec<String>,
    /// When its own steps after landing run: "each" (as it lands) or "queue" (in a batch, #1264).
    pub after_when: String,
    /// Whether, landed in the app's own source, its steps after landing update the app (its build, install and
    /// restart among them), as the Desk's settings for the app's source said: work in an add-on is built into the app
    /// though its folder is another repository (#1334). None: worked out before this was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updates_app: Option<bool>,
    /// When you check, as its way says (#1483): true, before it lands (it waits on its own copy for your Looks right);
    /// false, once it's finished.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub check_first: bool,
    /// Sent to GitHub: "after" (right away), "ask" or "never".
    pub push: String,
    /// What its page says of it, in plain words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub words: String,
    /// When it was worked out (ms).
    #[serde(default)]
    pub at_ms: u64,
}
