//! A message set to reach your Inbox once an item is done (#1523, desk/hub/lead/inbox.rs): the Desk lead's, or Cue's
//! own from your words to the lead or the item's Tell me when it lands (#1761, desk/hub/lead/notify.rs).

use serde::{Deserialize, Serialize};

/// One `INBOX: when #<id> lands | <title> | <message>` of the lead's, or one Cue set for you, kept on its item till
/// it's sent.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct InboxWhen {
    /// Its title and message, as the lead wrote them ("" title: Cue says the item is done).
    pub title: String,
    pub body: String,
    /// The lead's session that set it, and when (ms).
    pub lead_sid: String,
    pub at_ms: u64,
    /// Set by Cue (#1761): from your words to the lead ("tell me when #12 lands"), or the item's Tell me when it lands.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub by_you: bool,
    /// The decision that said so in the lead's chat, with Undo (from your words only; "" for the toggle and the lead's).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub decision: String,
    /// Your words that asked for it (#2007): a message the lead sent for the same words meanwhile stands for it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub words: String,
}
