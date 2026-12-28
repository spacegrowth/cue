//! Your messages handed to a Claude Code session Cue runs, each under an id of its own (#2023): queued mid-turn,
//! Edit and Cancel take one back by it (hub/take_back.rs), however many are queued.

use super::Sessions;
use crate::model::Exchange;

impl Sessions {
    /// Your message `text`, just handed over under id `id`: the newest copy of it on its way carries the id, and so
    /// does the queued one when it's that message.
    pub fn mark_id(&mut self, session_id: &str, text: &str, id: &str) {
        let Some(s) = self.0.get_mut(session_id) else { return };
        if let Some(e) = s.thread.iter_mut().rev().find(|e| e.role == "you" && e.pending && e.msg_id.is_empty() && e.text.trim() == text.trim()) {
            e.msg_id = id.to_string();
        }
        if let Some(q) = s.queued.as_mut().filter(|q| q.msg_id.is_empty() && q.text.trim() == text.trim()) {
            q.msg_id = id.to_string();
        }
    }

    /// The id `id` off your message: its agent couldn't carry it, so nothing can take it back by it.
    pub fn unmark_id(&mut self, session_id: &str, id: &str) {
        let Some(s) = self.0.get_mut(session_id) else { return };
        for e in s.thread.iter_mut().chain(s.queued.as_mut()).filter(|e| e.msg_id == id) {
            e.msg_id.clear();
        }
    }

    /// Your message under id `id`, queued in its agent (handed over mid-turn, not read yet): None once it was read or
    /// taken back, and while it's still being handed over (its session starting, its pictures copied): Claude Code
    /// doesn't have it to drop yet.
    pub fn on_way_by_id(&self, session_id: &str, id: &str) -> Option<Exchange> {
        let s = self.0.get(session_id)?;
        s.thread.iter().rev().find(|e| e.role == "you" && e.pending && e.step == "queued" && !id.is_empty() && e.msg_id == id).cloned()
    }

    /// Your message under id `id` is handed over again, under id `new`: a host skips an id it has written.
    pub fn new_id(&mut self, session_id: &str, id: &str, new: &str) {
        for e in self.0.get_mut(session_id).into_iter().flat_map(|s| s.thread.iter_mut()).filter(|e| !id.is_empty() && e.msg_id == id) {
            e.msg_id = new.to_string();
        }
    }

    /// Your message under id `id` still on its way, wherever it is.
    pub fn pending_by_id(&self, session_id: &str, id: &str) -> Option<Exchange> {
        self.0.get(session_id)?.thread.iter().rev().find(|e| e.role == "you" && e.pending && !id.is_empty() && e.msg_id == id).cloned()
    }

    /// Your message under id `id`, still on its way, didn't go (`why`): its bubble says so, with Send again, and it's off
    /// the queued slot. True when it was on its way.
    pub fn unsend_by_id(&mut self, session_id: &str, id: &str, why: &str) -> bool {
        let Some(s) = self.0.get_mut(session_id) else { return false };
        if s.queued.as_ref().is_some_and(|q| q.msg_id == id) {
            s.queued = None;
        }
        let Some(e) = s.thread.iter_mut().rev().find(|e| e.role == "you" && e.pending && e.msg_id == id) else { return false };
        (e.unsent, e.pending) = (true, false);
        e.step.clear();
        super::delivery::record(e, format!("not taken: {why}"));
        true
    }

    /// Your message under id `id`, taken back from its agent: out of the chat, and off the queued slot when it's there.
    /// True when it was in the chat.
    pub fn drop_by_id(&mut self, session_id: &str, id: &str) -> bool {
        let Some(s) = self.0.get_mut(session_id) else { return false };
        if s.queued.as_ref().is_some_and(|q| q.msg_id == id) {
            s.queued = None;
        }
        let Some(i) = s.thread.iter().rposition(|e| e.role == "you" && e.pending && e.msg_id == id) else { return false };
        s.thread.remove(i);
        true
    }
}
