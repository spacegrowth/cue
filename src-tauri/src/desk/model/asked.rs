//! Your message an item was filed from (#1634): what you asked, words and pictures, kept on the item so its page and
//! its holder's chat start with it, and its brief carries it.

use serde::{Deserialize, Serialize};

/// Your message to the Desk's lead that its turn was answering as its ITEM line filed the item: your words as you
/// wrote them, your pictures (kept in uploads/kept, as an item's own are), and when you sent it (ms).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Asked {
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<String>,
    #[serde(default)]
    pub at: u64,
}
