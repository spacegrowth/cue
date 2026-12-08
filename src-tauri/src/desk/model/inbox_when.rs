//! A message the Desk lead set to reach your Inbox once an item is done (#1523, desk/hub/lead/inbox.rs).

use serde::{Deserialize, Serialize};

/// One `INBOX: when #<id> lands | <title> | <message>` of the lead's, kept on its item till it's sent.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct InboxWhen {
    /// Its title and message, as the lead wrote them ("" title: Cue says the item is done).
    pub title: String,
    pub body: String,
    /// The lead's session that set it, and when (ms).
    pub lead_sid: String,
    pub at_ms: u64,
}
