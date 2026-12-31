//! An item's replies (`DeskItem::said`): what its holder said as each turn on it ended, the newest its answer (#2098:
//! each round's, even when it was sent back as its holder worked). Out of desk/model.rs, which holds the item.

use serde::{Deserialize, Serialize};

/// How many of an item's replies it keeps, and how long each is at most (chars): each reply whole on its page (#276),
/// the bound only so a runaway turn can't bloat the Desk's state.
pub const SAID_KEPT: usize = 20;
pub const SAID_CHARS: usize = 20_000;

/// One reply on an item's Thread: when (ms), who said it, its words (the Desk's own lines left out), whether it said
/// DONE for the item, and the session it said it in (its page links to that turn there, #276). What a Stop hook made
/// it write after its answer (a checklist) is `after`, folded under the reply as the chat folds it (#310).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Said {
    pub at: u64,
    pub by: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub after: String,
    /// The turn's last message alone (#1584), when the turn said more than it: its answer, what the Desk shows of it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub last: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub done: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sid: String,
}
