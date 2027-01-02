//! Cancel on a message of yours still on its way (#1790): out of the chat, its words and pictures back in the box (the
//! window does that), and never sent. Wherever it is: waiting its turn at the session's typing gate, held for a
//! connection to its machine, or waiting in its host's inbox for its session to start. Handed over already, a Claude
//! Code session Cue runs is asked to drop it (take_back.rs). What Cue can't take back stays in the chat and says so
//! (#2040): hidden, the session would still read it, and the words sent again would reach it twice.

use super::take_back::{HAS_IT, TOO_LATE};
use super::*;

/// A send of yours under way: its session and words, and whether you cancelled it.
struct Flight {
    id: u64,
    sid: String,
    text: String,
    cancelled: bool,
    /// It's being handed over (or typed): too late to stop it here.
    going: bool,
}

impl Flight {
    /// Going now, unless it was cancelled (true).
    fn goes(&mut self) -> bool {
        self.going = !self.cancelled;
        self.cancelled
    }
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

    /// It goes now, unless you cancelled it (true): from here on Cancel can't stop it.
    pub(super) fn goes(&self) -> bool {
        crate::locking::lock(&self.flights.list, "sends under way").iter_mut().find(|f| f.id == self.id).is_some_and(Flight::goes)
    }
}

impl Flights {
    /// `text` to `sid` is on its way, until what this returns is dropped.
    pub(super) fn start(&self, sid: &str, text: &str) -> InFlight<'_> {
        let id = self.next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        crate::locking::lock(&self.list, "sends under way").push(Flight { id, sid: sid.to_string(), text: text.trim().to_string(), cancelled: false, going: false });
        InFlight { flights: self, id }
    }

    /// The oldest send of `text` to `sid` under way, not handed over and not cancelled yet, cancelled. True when there was one.
    fn cancel(&self, sid: &str, text: &str) -> bool {
        let mut list = crate::locking::lock(&self.list, "sends under way");
        list.iter_mut().find(|f| f.sid == sid && f.text == text.trim() && !f.cancelled && !f.going).map(|f| f.cancelled = true).is_some()
    }

    /// The send of `text` to `sid` whose turn it is (the oldest under way) goes now, unless you cancelled it (true).
    fn goes(&self, sid: &str, text: &str) -> bool {
        crate::locking::lock(&self.list, "sends under way").iter_mut().find(|f| f.sid == sid && f.text == text.trim() && !f.going).is_some_and(Flight::goes)
    }
}

/// What a send you cancelled returns: the window has already put its words back, so it says nothing more.
pub(crate) const CANCELLED: &str = "you cancelled it";

impl Hub {
    /// Cancel your message to session `sid` still on its way (#1790): the one under id `id`, or, with none, the one
    /// saying `text`. Cancelled, it's never sent and leaves the chat: its own words and pictures. Err("too late: …") when
    /// the session has it already, read or not (#2040): it stays in the chat. Err too when Claude Code hasn't said.
    pub fn cancel_send(&self, sid: &str, text: &str, id: &str) -> Result<TakenBack, String> {
        let text = text.trim();
        let e = self.read(|st| st.sessions.on_its_way(sid, text, id));
        // Not handed over yet: stopped here.
        let waiting = self.flights.cancel(sid, text);
        if self.hosted_for(sid).cancel_held(sid, text, id) || waiting {
            let e = e.unwrap_or_else(|| Exchange { text: text.to_string(), ..Default::default() });
            if self.write(|st| st.sessions.cancel_pending(sid, &e)) {
                self.changed();
            }
            crate::send_timing::ended_one(sid, &e.text, "you cancelled it");
            return Ok(TakenBack::of(&e));
        }
        let e = match e {
            Some(e) => e,
            // It said it didn't go meanwhile: its words back all the same. Else it was read.
            None => {
                let e = self.write(|st| st.sessions.take_unsent(sid, text, id)).ok_or(TOO_LATE)?;
                self.changed();
                return Ok(TakenBack::of(&e));
            }
        };
        if self.cancel_waiting(sid, &e) {
            return Ok(TakenBack::of(&e));
        }
        if e.msg_id.is_empty() {
            return Err(HAS_IT.into());
        }
        if self.hosted_for(sid).running(sid) {
            return self.ask_to_drop(sid, &e);
        }
        // Its session isn't up: it waits in its host's inbox, handed to nothing yet.
        match self.hosted_for(sid).drop_message(sid, &e.msg_id) {
            crate::hosted::Dropped::Out { handed: false } => {
                self.taken_out(sid, &e);
                Ok(TakenBack::of(&e))
            }
            _ => Err(HAS_IT.into()),
        }
    }

    /// Dismiss on your message to `sid` that says it didn't go (#2196): the one under id `id`, or with none the newest
    /// saying `text`. Out of the chat, so its mark is gone; nothing is sent, and its words don't come back to the box.
    pub fn dismiss_unsent(&self, sid: &str, text: &str, id: &str) -> Result<(), String> {
        self.write(|st| st.sessions.take_unsent(sid, text.trim(), id)).ok_or("it no longer says it didn't go")?;
        self.changed();
        Ok(())
    }

    /// Err (CANCELLED) when you cancelled your message `text` to `sid` on its way: checked just before it's handed over.
    pub(super) fn not_cancelled(&self, sid: &str, text: &str) -> Result<(), String> {
        if self.flights.goes(sid, text) {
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
        let e = Exchange { text: text.to_string(), ..Default::default() };
        if self.write(|st| st.sessions.cancel_pending(sid, &e)) {
            self.changed();
        }
        true
    }
}
