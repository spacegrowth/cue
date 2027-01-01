//! Taking back a message of yours a Claude Code session Cue runs hasn't read: Edit and Cancel on a queued one (#2023),
//! and Cancel on one on its way (cancel_send.rs, #2040). Each message to one goes under an id of its own (hub/hosted.rs
//! `send_to_hosted_held`); taking it back asks Claude Code itself to drop it by that id (its `cancel_async_message`).
//! Only its yes takes the message out of the chat, and out of its host's inbox by the same id, so no later start is
//! handed it: one it has already read is never shown as cancelled, and the window says it's too late. The window puts
//! the words back in the box for Edit, and drops them for Cancel on a queued one; the add-on calls the same command.
//! Sessions in a terminal, Codex and Pi have no id on their messages, so nothing of theirs is taken back.
//!
//! No answer in time isn't a no (#2040): Claude Code may have dropped it and said so late. Cue looks again every
//! `IDLE_MS` until it's known: read (it's settled as any read message), or dropped (it says it didn't go, its words
//! kept with Send again), so it never stays Queued for good. A process that ends meanwhile ended before reading it.

use super::not_reading::IDLE_MS;
use super::*;
use crate::hosted::Dropped;

/// What taking back a message that was already read says.
pub(crate) const TOO_LATE: &str = "too late: it has already read it";
/// The same for a message Cue can't take back from where it is.
pub(crate) const HAS_IT: &str = "too late: it already has it";
/// Asked, and not answered yet.
pub(crate) const NOT_SAID: &str = "Claude Code hasn't answered yet, so Cue keeps checking";
/// What a message taken back after a wait says on its bubble.
const LATE: &str = "you took it back before it was read";

/// Your message, taken back: your own words (own_words.rs) and the pictures and files that went with it (their paths in
/// uploads/).
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct TakenBack {
    pub text: String,
    pub images: Vec<String>,
}

impl TakenBack {
    pub(super) fn of(e: &Exchange) -> TakenBack {
        TakenBack { text: e.own_words(), images: e.images.clone() }
    }
}

/// Messages being taken back, in the store.
#[derive(Default)]
pub(crate) struct TakeBacks {
    /// Asked of Claude Code and not known yet: (session, the message's id).
    asked: HashSet<(String, String)>,
    /// Sessions whose host still keeps a message taken back (it's from before it could drop one by its id): Cue hands
    /// over what's unread itself at its next start, instead of the host.
    host_keeps: HashSet<String>,
}

impl Hub {
    /// Take back your message `id`, queued in Claude Code session `sid`: its agent drops it, and it leaves the chat.
    /// Err(TOO_LATE) when it was read already; Err too when the session can't be asked, or hasn't answered (it stays as
    /// it was, and Cue looks again).
    pub fn take_back_queued(&self, sid: &str, id: &str) -> Result<TakenBack, String> {
        let e = self.read(|st| st.sessions.on_way_by_id(sid, id)).ok_or(TOO_LATE)?;
        self.ask_to_drop(sid, &e)
    }

    /// Ask session `sid`'s Claude Code to drop your message `e` (it has an id), and take it out everywhere on its yes.
    pub(super) fn ask_to_drop(&self, sid: &str, e: &Exchange) -> Result<TakenBack, String> {
        let key = (sid.to_string(), e.msg_id.clone());
        // Noted before it's asked: its process ending while it's asked settles it as taken back (`settle_take_backs`).
        let first = self.write(|st| st.take_backs.asked.insert(key.clone()));
        match self.hosted_for(sid).control(sid, crate::hosted::cancel_queued(&e.msg_id)) {
            Ok(said) if cancelled(&said) => {
                self.let_go(sid, &e.msg_id);
                self.taken_out(sid, e);
                Ok(TakenBack::of(e))
            }
            // Not in its queue: read. Unless it was asked before and never said (another press): Cue is still checking.
            Ok(_) if first => {
                self.write(|st| st.take_backs.asked.remove(&key));
                Err(TOO_LATE.into())
            }
            Err(why) if !crate::hosted::unanswered(&why) => {
                if first {
                    self.write(|st| st.take_backs.asked.remove(&key));
                }
                Err(why)
            }
            _ => {
                if first {
                    self.look_at_take_back(key, false, false);
                }
                Err(NOT_SAID.into())
            }
        }
    }

    /// Message `e`, taken back, out of session `sid`'s chat.
    pub(super) fn taken_out(&self, sid: &str, e: &Exchange) {
        self.write(|st| st.sessions.drop_by_id(sid, &e.msg_id));
        crate::send_timing::ended_one(sid, &e.text, "you took it back");
        self.changed();
    }

    /// Whether session `sid` was asked to drop a message and hasn't said (not_reading.rs waits for it).
    pub(super) fn taking_back(&self, sid: &str) -> bool {
        self.read(|st| st.take_backs.asked.iter().any(|(s, _)| s == sid))
    }

    /// In IDLE_MS, whether the message `key` asked to be dropped was: `idle`, its session was idle at the last look;
    /// `gone`, Claude Code said then that it wasn't in its queue.
    fn look_at_take_back(&self, key: (String, String), idle: bool, gone: bool) {
        self.later(IDLE_MS, move |h| h.check_take_back(key, idle, gone));
    }

    /// Asked again. Dropped: it says yes now; or it no longer has it and, one look later, hasn't said it read it (it says
    /// so at once); or it has been idle for two looks with the message unread. Read, or ended, meanwhile: nothing left.
    fn check_take_back(&self, key: (String, String), idle_before: bool, gone: bool) {
        let (sid, id) = (key.0.as_str(), key.1.as_str());
        let open = self.write(|st| {
            if st.sessions.pending_by_id(sid, id).is_none() {
                st.take_backs.asked.remove(&key);
            }
            st.take_backs.asked.contains(&key)
        });
        if !open {
            return;
        }
        // Still starting, it can't say, and reads what's in its input once it's up (#2162).
        let idle = !self.at_work(sid) && !self.still_starting(sid);
        let said = if gone { None } else { Some(self.hosted_for(sid).control(sid, crate::hosted::cancel_queued(id))) };
        let yes = matches!(&said, Some(Ok(v)) if cancelled(v));
        if gone || yes || (idle && idle_before) {
            return self.taken_back_late(sid, &[id.to_string()]);
        }
        let gone = matches!(said, Some(Ok(_)));
        self.look_at_take_back(key, idle, gone);
    }

    /// Session `sid`'s process ended, or Cue is closing it: what it was asked to drop is never handed over again.
    pub(super) fn settle_take_backs(&self, sid: &str) {
        let ids: Vec<String> = self.read(|st| st.take_backs.asked.iter().filter(|(s, _)| s == sid).map(|(_, id)| id.clone()).collect());
        if !ids.is_empty() {
            self.taken_back_late(sid, &ids);
        }
    }

    /// Messages `ids` taken back, known only now: each says it didn't go, its words kept in the chat with Send again
    /// (Edit's or Cancel's press is long over). One read after all shows as read when Claude Code says so.
    fn taken_back_late(&self, sid: &str, ids: &[String]) {
        for id in ids {
            self.let_go(sid, id);
        }
        let unsent: Vec<String> = self.write(|st| {
            let texts: Vec<_> = ids.iter().map(|id| (id, st.sessions.pending_by_id(sid, id).map(|e| e.text.clone()))).collect();
            texts.into_iter().filter(|(id, _)| st.sessions.unsend_by_id(sid, id, LATE)).map(|(_, t)| t.unwrap_or_default()).collect()
        });
        for text in &unsent {
            crate::send_timing::ended_one(sid, text, "you took it back");
        }
        if !unsent.is_empty() {
            self.changed();
        }
    }

    /// Message `id` out of session `sid`'s inbox at its host, so no later start is handed it, and no longer asked after.
    fn let_go(&self, sid: &str, id: &str) {
        let cant = self.ports.hosted.keeps_inbox(sid) && !matches!(self.ports.hosted.drop_message(sid, id), Dropped::Out { .. });
        self.write(|st| {
            st.take_backs.asked.remove(&(sid.to_string(), id.to_string()));
            if cant {
                st.take_backs.host_keeps.insert(sid.to_string());
            }
        });
    }

    /// Session `sid`'s process ended with messages unread, waiting in its host's inbox: when that still has one you took
    /// back (`host_keeps`), all of it is let go, and what's still unread is returned for Cue to hand over itself. Empty:
    /// the host does it.
    pub(super) fn unread_without_host(&self, sid: &str) -> Vec<Exchange> {
        if !self.write(|st| st.take_backs.host_keeps.remove(sid)) {
            return vec![];
        }
        self.ports.hosted.took(sid, None);
        self.unread_of(sid)
    }

    /// `unread` handed to session `origin`, started again, in order: those still on their way, each with its pictures. To
    /// Claude Code each goes under a new id (#2053: Cancel and Edit take it back by it, there and at its host, which
    /// skips an id it has written). `what`: its bubble's record once handed; `received`: its step says so too (else it
    /// stays Starting till the new process is up). One that doesn't go says so, with Send again.
    pub(super) fn hand_unread(&self, origin: &Origin, unread: &[Exchange], what: &str, received: bool) {
        let sid = origin.session_id.as_str();
        for e in unread {
            if !self.read(|st| st.sessions.thread(sid).iter().any(|x| x.role == "you" && x.pending && x.at_ms == e.at_ms && x.text == e.text)) {
                continue;
            }
            let saved: Vec<crate::uploads::Saved> = e.images.iter().map(|p| crate::uploads::Saved { path: p.clone(), mime: crate::uploads::upload_mime(p).into() }).collect();
            let mark = Some(crate::focus::new_session_id()).filter(|_| origin.harness == "claude");
            if let Some(new) = &mark {
                self.write(|st| if e.msg_id.is_empty() { st.sessions.mark_id(sid, &e.text, new) } else { st.sessions.new_id(sid, &e.msg_id, new) });
            }
            let sent = crate::uploads::on_machine(&origin.machine, &saved, &|_, _| {}).and_then(|there| self.hand_hosted(origin, &crate::uploads::with_paths(&e.text, &there), &saved, mark.as_deref()));
            self.write(|st| match &sent {
                Ok(()) => {
                    if !(received && st.sessions.step_to(sid, &e.text, "received", what)) {
                        st.sessions.note_delivery(sid, &e.text, what);
                    }
                }
                Err(why) => st.sessions.mark_unsent(sid, &e.text, why),
            });
        }
    }

    /// Your messages to session `sid` still on its way, oldest first, whole (their pictures and ids with them).
    pub(super) fn unread_of(&self, sid: &str) -> Vec<Exchange> {
        self.read(|st| st.sessions.thread(sid)).into_iter().filter(|e| e.role == "you" && e.pending).collect()
    }
}

/// Whether Claude Code said it dropped it.
fn cancelled(said: &Value) -> bool {
    said.get("cancelled").and_then(Value::as_bool) == Some(true)
}
