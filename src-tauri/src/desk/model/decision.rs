//! A call someone made about the Desk's work, and the message that went with it.

use super::{call_words, dispatch_call};
use serde::{Deserialize, Serialize};

/// A call someone made about the Desk's work: the lead's (a route, a DECIDED line), a holder's DECIDED line, or
/// yours (giving an item to a session).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct DeskDecision {
    pub id: String,
    pub project: String,
    #[serde(default)]
    pub item_id: Option<String>,
    /// "You", the lead's name, or the holder's name.
    pub by: String,
    /// Who made it, and is asked to undo it ("" for yours).
    pub sid: String,
    pub text: String,
    #[serde(default)]
    pub why: String,
    pub at: u64,
    /// "none" | "can" | "asked" | "one_way"
    pub undo: String,
    /// A call made while you were away that you've closed (#863): Keep, Got it, Keep all, or left open when you next
    /// wrote to the lead. Undone ones (`undo` "asked") are closed without it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub kept: bool,
    /// A judgment call (a DECIDED line, the lead's or a holder's): the only kind the Decisions list shows. The rest
    /// (routes, gives, sessions started, contexts kept, Cue's hand-off asks) are steps, shown on their item.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub call: bool,
    /// A housekeeping call (`DECIDED (minor): …`: a folder, a route, an order, a copy): kept, but the Decisions list
    /// shows it only under "Show all". The rest are key product calls.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub minor: bool,
    /// The message associated with this step, for showing its existing session delivery state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivery: Option<DeskDelivery>,
    /// What the lead did on its own (#360), shown in its chat as it happens and, for a while, in the Dispatcher's
    /// panel, and kept in its "What the lead moved" list (#374): "close" | "take_copy" | "land_first" | "land" (#1882) | "copy_first" | "start" |
    /// "send_back" | "answer" | "call" (one of its DECIDED lines that's dispatch work, not a product choice: #420) | "loop" (a loop it drafted, #583); "" for
    /// any other step.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub act: String,
    /// The lead's ASK this call was made in place of (#471): while you're away, Cue sends a lead's ASK back to it to
    /// decide itself; the call it writes next is shown with the question it answers. "" for any other.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub asked: String,
    /// A loop the lead drafted (#583, act "loop"): the draft as a loop card reads it (name, project, folder, goal,
    /// done_when, check, limits). Nothing is started: you start it from the card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft: Option<serde_json::Value>,
    /// A setting the lead saved at once (#1641), by its change id (desk/hub/lead/lands.rs): Undo puts it back itself.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub change: String,
}

impl DeskDecision {
    /// A call that's dispatch work (`dispatch_call`; one noted as yours, like a Send back note, always is) goes behind
    /// "Show all", off the Decisions list (#403). `lead`: whether the Desk lead made it.
    /// A lead's dispatch call is one of its moves too, listed in Dispatcher Actions (#420).
    pub fn sort_call(&mut self, lead: bool) {
        if self.call && (self.sid.is_empty() || dispatch_call(&self.text, lead)) {
            self.minor = true;
        }
        if self.call && self.minor && lead && !self.sid.is_empty() && self.act.is_empty() {
            self.act = "call".into();
        }
    }

    /// Whether this only records what one Desk's lead told another (desk/tell.rs `send`): no call, whatever its words
    /// speak of (#2007).
    pub fn told_a_lead(&self) -> bool {
        self.call && self.minor && ((self.text.starts_with("Told ") && self.text.contains("'s lead: ")) || self.text.contains("'s lead told this Desk: "))
    }

    /// Whether this is call `c` said again: the same words by the same session on the same item and Desk.
    pub fn same_call(&self, project: &str, item: Option<&str>, sid: &str, text: &str) -> bool {
        self.call && self.project == project && self.item_id.as_deref() == item && self.sid == sid && call_words(&self.text) == call_words(text)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct DeskDelivery {
    pub session_id: String,
    pub text: String,
    #[serde(default)]
    pub at_ms: u64,
    /// How its send went, as Cue saw it (#437): "sending" till Cue has handed it over, then "sent", "kept" (Cue keeps
    /// it for when that session's turn ends, or till the item has a copy to work in) or "failed: <why>". "" on steps
    /// saved before Cue tracked it. "sending" that stays so (Cue stopped first) is shown as not sent, with Retry.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub went: String,
    /// On a step of yours: the message is Cue's words about what you did (Skip, Reopen with no words), not words of
    /// yours, so it goes as Cue's (#2108, desk/hub/turn/whose.rs).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cue: bool,
}
