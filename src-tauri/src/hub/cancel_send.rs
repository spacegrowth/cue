//! Cancel on a message of yours still on its way (#1790): Cue stops trying, the message leaves the chat, and its words
//! go back in the box (the window does that). Wherever it is: waiting its turn at the session's typing gate (it never
//! goes), held for a connection to its machine (taken out of what's held: it's never sent), or handed over and not
//! read yet (Cue stops watching for it and never hands it again: what's already in the agent's input Cue can't take
//! back, so read after all, it shows as yours then).

use super::*;

/// A send of yours under way: its session and words, and whether you cancelled it.
struct Flight {
    id: u64,
    sid: String,
    text: String,
    cancelled: bool,
}

/// The sends under way, for Cancel to find one that hasn't got as far as the thread (still at the typing gate).
#[derive(Default)]
pub(crate) struct Flights {
    list: Mutex<Vec<Flight>>,
    next: std::sync::atomic::AtomicU64,
}

/// One send under way, until dropped.
pub(super) struct InFlight<'a> {
    flights: &'a Flights,
    id: u64,
}

impl Drop for InFlight<'_> {
    fn drop(&mut self) {
        crate::locking::lock(&self.flights.list, "sends under way").retain(|f| f.id != self.id);
    }
}

impl InFlight<'_> {
    /// Whether you cancelled it.
    pub(super) fn cancelled(&self) -> bool {
        crate::locking::lock(&self.flights.list, "sends under way").iter().any(|f| f.id == self.id && f.cancelled)
    }
}

impl Flights {
    /// `text` to `sid` is on its way, until what this returns is dropped.
    pub(super) fn start(&self, sid: &str, text: &str) -> InFlight<'_> {
        let id = self.next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        crate::locking::lock(&self.list, "sends under way").push(Flight { id, sid: sid.to_string(), text: text.trim().to_string(), cancelled: false });
        InFlight { flights: self, id }
    }

    /// The oldest send of `text` to `sid` under way and not cancelled yet, cancelled. True when there was one.
    fn cancel(&self, sid: &str, text: &str) -> bool {
        let mut list = crate::locking::lock(&self.list, "sends under way");
        list.iter_mut().find(|f| f.sid == sid && f.text == text.trim() && !f.cancelled).map(|f| f.cancelled = true).is_some()
    }

    /// Whether a send of `text` to `sid` under way was cancelled (checked again just before it's handed over).
    fn is_cancelled(&self, sid: &str, text: &str) -> bool {
        crate::locking::lock(&self.list, "sends under way").iter().any(|f| f.sid == sid && f.text == text.trim() && f.cancelled)
    }
}

/// What a send you cancelled returns: the window has already put its words back, so it says nothing more.
pub(crate) const CANCELLED: &str = "you cancelled it";

impl Hub {
    /// Cancel your message `text` to session `sid`, still on its way (#1790): Cue stops trying, and it leaves the chat.
    /// Ok whatever stage it was at (nothing left to cancel is Ok too: it was read meanwhile, or it already failed).
    pub fn cancel_send(&self, sid: &str, text: &str) -> Result<String, String> {
        let text = text.trim();
        if text.is_empty() {
            return Err("nothing to cancel".into());
        }
        let waiting = self.flights.cancel(sid, text);
        let held = self.hosted_for(sid).cancel_held(sid, text);
        let dropped = self.write(|st| st.sessions.cancel_pending(sid, text));
        if waiting || held || dropped {
            crate::send_timing::ended_one(sid, "you cancelled it");
        }
        if dropped {
            self.changed();
        }
        Ok(match (dropped, held || waiting) {
            (_, true) => "cancelled: it won't be sent".into(),
            (true, false) => "cancelled: Cue stopped watching for it".into(),
            (false, false) => "nothing was on its way".into(),
        })
    }

    /// Err (CANCELLED) when you cancelled your message `text` to `sid` on its way: checked just before it's handed over.
    pub(super) fn not_cancelled(&self, sid: &str, text: &str) -> Result<(), String> {
        if self.flights.is_cancelled(sid, text) {
            return Err(CANCELLED.into());
        }
        Ok(())
    }

    /// The hand-over of `text` to `sid` stopped because you cancelled it (`handed`): its copy out of the chat, never
    /// said failed (its words are back in your box). True when it was.
    pub(super) fn dropped_if_cancelled(&self, sid: &str, text: &str, handed: &Result<(), String>) -> bool {
        if !handed.as_ref().is_err_and(|e| e == CANCELLED) {
            return false;
        }
        if self.write(|st| st.sessions.cancel_pending(sid, text)) {
            self.changed();
        }
        true
    }
}
