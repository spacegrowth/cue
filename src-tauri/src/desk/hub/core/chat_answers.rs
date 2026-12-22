//! The lead's question answered in chat (#1907): you wrote to the lead after it asked (ASK: …), from any window or the
//! iPhone, so its question card closes, its words taken as the answer; it no longer stays over the box or waits on you.

use crate::desk::hub::prelude::*;

/// Cue's own Yes / No cards in a lead's chat (a push, old copies, how work lands, a disk), a route waiting on your yes,
/// Cue's question for Desks' leads, and a session's choice for you: each needs its own answer, so a message to the
/// lead leaves them open (#651).
const OWN_ANSWER: [&str; 7] = ["desk_push", "desk_old", "desk_lands", "desk_disk", "desk_use", "desk_to_user", "desk_peer"];

impl Hub {
    /// Session `sid` took message `text` (its prompt hook, or a hosted session saying it took it): when it's a lead
    /// and the words are yours, its questions asked before you wrote them close (`desk_asks_answered_in_chat`). When
    /// you wrote them is your message's in its chat (a message kept for its turn's end keeps when you wrote it); not
    /// there (yet), nothing closes.
    pub(crate) fn desk_you_wrote(&self, sid: &str, text: &str) {
        let wrote = self.read(|st| {
            st.desk.lead_of(sid)?;
            let text = crate::sessions::unwrap_pasted(text);
            if st.sessions.cue_kind(&text).is_some() {
                return None;
            }
            let e = st.sessions.get(sid)?.thread.iter().rev().find(|e| e.role == "you" && !e.cue && !e.decision && !e.text.trim().is_empty() && text.contains(e.text.trim()))?;
            Some(if e.written_ms > 0 { e.written_ms } else { e.at_ms })
        });
        if let Some(at) = wrote {
            self.desk_asks_answered_in_chat(sid, at);
        }
    }

    /// Your message reached lead `sid` (its prompt hook), written at `wrote_ms`: the lead's plain ASK cards it asked
    /// before then close as answered in chat. The lead has your words already, so nothing more is sent. One asked after
    /// you wrote (your message waited for its turn to end) stays: you haven't seen it.
    pub(crate) fn desk_asks_answered_in_chat(&self, sid: &str, wrote_ms: u64) {
        let ids: Vec<String> = self.read(|st| {
            st.items.iter().filter(|i| i.desk && i.status == "pending" && i.origin.session_id == sid && i.created_ms <= wrote_ms && answered_by_chat(&i.tool_input)).map(|i| i.id.clone()).collect()
        });
        // Filed as gone (as desk_close_finished_asks does), not answered: the lead is starting its turn on your
        // message, so its state stays, and your message in its chat is the answer, with no second line for it.
        for id in &ids {
            self.write(|st| st.waiters.remove(id));
            self.finish(id, "gone", "answered in chat");
        }
        if !ids.is_empty() {
            self.changed();
        }
    }
}

/// A card a message to the lead answers: the lead's own question, not one of Cue's that needs its own answer.
pub(crate) fn answered_by_chat(input: &serde_json::Value) -> bool {
    OWN_ANSWER.iter().all(|k| input.get(*k).is_none_or(|v| v.is_null()))
}
