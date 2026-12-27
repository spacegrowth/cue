//! Edit and Cancel on your message queued in a Claude Code session Cue runs (#2023). Each message to one goes under
//! an id of its own (hub/hosted.rs `send_to_hosted_held`); taking it back asks Claude Code itself to drop it from its
//! queue by that id (its `cancel_async_message`). Only its yes takes the message out of the chat: one it has already
//! read (it took it in between two steps, or its turn started for it) is never shown as cancelled, and the window says
//! it's too late. The window puts the words back in the box for Edit, and drops them for Cancel; the add-on calls the
//! same command. Sessions in a terminal, Codex and Pi have no id on their messages, so this isn't offered there.

use super::*;

/// What taking back a message that was already read says.
pub(crate) const TOO_LATE: &str = "too late: it has already read it";

/// Your message, taken back: its words and the pictures and files that went with it (their paths in uploads/).
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct TakenBack {
    pub text: String,
    pub images: Vec<String>,
}

impl Hub {
    /// Take back your message `id`, queued in Claude Code session `sid`: its agent drops it, and it leaves the chat.
    /// Err(TOO_LATE) when it was read already; Err too when the session can't be asked (it stays as it was).
    pub fn take_back_queued(&self, sid: &str, id: &str) -> Result<TakenBack, String> {
        let e = self.read(|st| st.sessions.on_way_by_id(sid, id)).ok_or(TOO_LATE)?;
        let said = self.hosted_for(sid).control(sid, crate::hosted::cancel_queued(id))?;
        if said.get("cancelled").and_then(serde_json::Value::as_bool) != Some(true) {
            return Err(TOO_LATE.into());
        }
        // The first still waiting: its host's inbox (kept for a restart) lets it go, so a restart never sends it again.
        let first = self.write(|st| {
            let first = !st.sessions.pending_before_id(sid, id);
            st.sessions.drop_by_id(sid, id);
            first
        });
        if first {
            self.hosted_for(sid).took(sid, Some(&e.text));
        }
        crate::send_timing::ended_one(sid, "you took it back");
        self.changed();
        Ok(TakenBack { text: e.text, images: e.images })
    }
}
