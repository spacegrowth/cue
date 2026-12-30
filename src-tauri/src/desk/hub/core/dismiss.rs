//! Dismiss on a row of the lead chat's "Needs you" strip ("ask") and on an item's "Ready to check" box ("check"),
//! #2072. It only hides: the item's state, its question and its place in Items stay as they were, its holder is told
//! nothing, and it can still be opened and answered. Kept on the item (`DeskItem::dismissed`, saved with it), so it
//! holds over a reload, a restart, a switch of Desk and for a window on another machine. Each dismissal names what it
//! hid by a key that stays the same while it's the same thing (an ask's id, when its question was asked, the DONE that
//! began its finish), never by its words, so a refresh that rewords it doesn't bring it back; something new (another
//! question, a new DONE after a Send back) has another key, and the dismissal is dropped as the item is shown.
//! The lead's line for the item says what you dismissed (item_lines.rs), so it doesn't raise it again.

use crate::desk::hub::core::desk::Effects;
use crate::desk::hub::prelude::*;
use crate::desk::DeskItem;
use serde::{Deserialize, Serialize};

/// One dismissal: the key of what it hid, and when (ms).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Dismissed {
    pub key: String,
    pub at: u64,
}

/// What item `it` waits on you for now, as shown (`out`), as a key that stays while it's the same thing; "" when
/// there's nothing it could. Every kind of row the strip draws has one, whatever the item's state: the hub's own ask
/// and its holder's question; a stopped landing or a pull request (its finish); a finish with options to pick, or
/// anything else to check (the DONE it came from); what its holder's last turn left you (that turn); a crew member's
/// request the window shows on it is keyed by its id as you dismiss it (`desk_dismiss`).
pub(crate) fn ask_key(st: &Store, it: &DeskItem, out: &DeskItem) -> String {
    if matches!(it.state.as_str(), "done" | "dropped") {
        return String::new();
    }
    let done = it.checks.last().map(|c| c.at).unwrap_or(0);
    if let Some(id) = out.ask.as_ref().and_then(|a| a["item_id"].as_str()) {
        return format!("ask:{id}");
    }
    if let Some((_, at)) = out.asks.as_ref() {
        return format!("asks:{at}");
    }
    if it.state == "finishing" && it.finish.as_ref().is_some_and(|f| !f.question.is_empty() || !f.wait.is_empty()) {
        return format!("finish:{done}");
    }
    if it.state == "to_check" || (!it.next.is_empty() && it.picked.is_empty()) {
        return format!("pick:{done}");
    }
    // What its holder's last turn left you (a question it ended on, a release that's yours): that turn, by when it ended.
    let turn = it.holder.as_ref().and_then(|h| st.sessions.get(&h.sid)).and_then(|s| s.thread.iter().rev().find(|e| e.role == "agent")).map(|e| e.at_ms);
    match turn {
        Some(at) => format!("turn:{at}"),
        None if out.state == "needs_you" => format!("state:{}:{}", it.checks.len(), it.backs.len()),
        None => String::new(),
    }
}

/// Request `id` is still open (a crew member's ask the window shows on an item).
fn open_request(st: &Store, id: &str) -> bool {
    !id.is_empty() && st.items.iter().any(|i| i.id == id && i.status == "pending")
}

/// The Ready to check box item `it` shows now, as a key: the DONE it came from; "" with none.
fn check_key(it: &DeskItem) -> String {
    match it.checks.last().filter(|_| it.state != "done") {
        Some(c) => format!("check:{}", c.at),
        None => String::new(),
    }
}

fn key_of(st: &Store, it: &DeskItem, out: &DeskItem, what: &str) -> String {
    if what == "check" { check_key(it) } else { ask_key(st, it, out) }
}

/// Item `it` as shown (`out`): only the dismissals of what it still shows, so something new comes back.
pub(crate) fn keep_current(st: &Store, it: &DeskItem, out: &mut DeskItem) {
    if it.dismissed.is_empty() {
        return;
    }
    let keys: Vec<(String, String)> = it.dismissed.keys().map(|w| (w.clone(), key_of(st, it, out, w))).collect();
    // A request dismissed by its id stands while that request is open.
    out.dismissed.retain(|w, d| keys.iter().any(|(k, now)| k == w && !now.is_empty() && *now == d.key) || d.key.strip_prefix("ask:").is_some_and(|id| open_request(st, id)));
}

/// What the lead is told of item `it`'s dismissals (as shown, so only those still standing).
pub(crate) fn lead_words(it: &DeskItem) -> String {
    let mut out = String::new();
    if it.dismissed.contains_key("ask") {
        out.push_str(" | the user dismissed what it asks from Needs you: don't raise it again unless something new comes up");
    }
    if it.dismissed.contains_key("check") {
        out.push_str(" | the user dismissed its Ready to check box: don't remind them to check it");
    }
    out
}

impl Hub {
    /// Dismiss on item `id`'s Needs you row (`what` "ask") or its Ready to check box ("check"): hidden till something
    /// new; nothing else on it changes and nobody is told. `request`: the open request the row shows for it, when the
    /// window drew it from one (a crew member's ask), which keys it. The item as shown.
    pub(crate) fn desk_dismiss(&self, id: &str, what: &str, request: &str) -> Result<DeskItem, String> {
        let now = now_ms();
        let fx = self.write(|st| -> Result<Effects, String> {
            let it = st.desk.item(id).ok_or("no such item")?;
            let out = crate::desk::hub::core::view::shown(st, it);
            let key = if what == "ask" && open_request(st, request) { format!("ask:{request}") } else { key_of(st, it, &out, what) };
            if key.is_empty() {
                return Err(if what == "check" { "Nothing to check on it now".into() } else { "It doesn't wait on you now".into() });
            }
            st.desk.item_mut(id).ok_or("no such item")?.dismissed.insert(what.to_string(), Dismissed { key, at: now });
            Ok(Effects { items: vec![id.to_string()], ..Default::default() })
        })?;
        self.desk_done(fx);
        self.item_shown(id).ok_or_else(|| "no such item".into())
    }
}
