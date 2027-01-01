//! An item's follow-ups for a pick, the times it went back to be redone, and your yes kept for a step ahead.

use serde::{Deserialize, Serialize};

/// Your yes kept for an item's step not tried yet (#2009, desk/hub/away/yes_by_lead.rs): the kinds it names, when, your words.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct YesAhead {
    pub kinds: Vec<String>,
    pub at: u64,
    pub said: String,
}

/// One follow-up an item names for an option (#543): `IF PICKED: #<id> | <option> | <kind> | <title> | you'll see: …
/// | done when: … | by: <me | new | a session's name>`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct FollowUp {
    /// The option it follows ("B", "M2", "9"), or "any": whichever is picked.
    pub option: String,
    pub kind: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub see: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub done_when: String,
    /// Who takes it: "me" (whoever held the item it follows), "new" (a new session), or a session's name.
    pub by: String,
}

/// One time item went back to be redone (#421, desk/hub/core/steps.rs): the step it was at, why (as its DONE's card keeps
/// it), when, and that round's step stamps.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct StepBack {
    pub from: usize,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
    pub at_ms: u64,
    #[serde(default)]
    pub steps: Vec<u64>,
}
