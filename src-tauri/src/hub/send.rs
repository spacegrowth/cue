//! Typing into a session: replies, held and queued messages, interrupts, slash commands, and
//! confirming that what was typed was taken.

use super::*;
use crate::sessions::{Kind, Said};
use super::history::{first_line, push_history};
use crate::clock::now_mono_ms as mono_ms;

/// How long a message waits for the one before it to finish being typed into the same session. Typing one
/// takes seconds (up to ~25 with its checks); longer means that one is stuck, and this fails instead of
/// spinning on "Sending…" for good.
const TURN_WAIT_MS: u64 = 45_000;

/// What ⌘↵ to a hosted session at work says: kept (team::kept reads it so), its turn stopped, and it goes as that ends.
const KEPT_TO_SEND_NOW: &str = "kept in Cue: its turn is stopped, and this goes the moment that turn ends";

/// A reply to a stale card waits for this session: working or compacting, and not one that takes a message
/// mid-turn itself (Pi).
fn reply_busy(st: &Store, sid: &str) -> bool {
    (st.sessions.state(sid).as_deref() == Some("working") || st.sessions.compacting_since(sid) > 0) && !st.subscribers.contains_key(sid)
}

/// A session's typing gate (see Hub::typing): one message at a time, and those waiting go first come, first served.
/// A plain lock let whichever waiter looked first after it was let go have it, so of three quick sends the third could
/// be typed before the second (#1125). Derefs to the lock itself, for a try that never waits (`unhold`).
#[derive(Default)]
pub(crate) struct Gate {
    lock: Mutex<()>,
    /// Tickets of the messages waiting, each with whether it's yours, in the order they go: yours in the order they
    /// came, ahead of Cue's (#1344); the first in line is the one that may take the lock.
    line: Mutex<std::collections::VecDeque<(u64, bool)>>,
    next: std::sync::atomic::AtomicU64,
    /// The one holding it is starting its session again (hosted.rs `wake_hosted`), which may wait its turn among
    /// other starts: those behind it wait on, never failing for the time that takes (#1344).
    starting: std::sync::atomic::AtomicBool,
}

impl std::ops::Deref for Gate {
    type Target = Mutex<()>;
    fn deref(&self) -> &Mutex<()> {
        &self.lock
    }
}

impl Gate {
    /// Its line, changed by `f`, the line's lock let go before this returns (never held while the gate is waited on).
    fn in_line<R>(&self, f: impl FnOnce(&mut std::collections::VecDeque<(u64, bool)>) -> R) -> R {
        let mut line = crate::locking::lock(&self.line, "typing gate line");
        f(&mut line)
    }

    /// Marks it as starting its session again until what this returns is dropped (see `starting`).
    pub(super) fn starting(&self) -> Starting<'_> {
        self.starting.store(true, std::sync::atomic::Ordering::SeqCst);
        Starting(self)
    }
}

/// A gate's holder starting its session again (Gate::starting), until dropped.
pub(super) struct Starting<'a>(&'a Gate);

impl Drop for Starting<'_> {
    fn drop(&mut self) {
        self.0.starting.store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

/// This session's typing turn (see Hub::typing), or an error once the one before has held it for TURN_WAIT. `yours`:
/// a message of yours, which goes in the order yours came and ahead of Cue's (or another session's) waiting (#1344).
pub(super) fn wait_turn(gate: &Gate, yours: bool) -> Result<std::sync::MutexGuard<'_, ()>, String> {
    let ticket = gate.next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    gate.in_line(|l| {
        // Yours goes after the last of yours waiting, ahead of Cue's; Cue's at the end.
        let at = if yours { l.iter().rposition(|(_, y)| *y).map_or(0, |i| i + 1) } else { l.len() };
        l.insert(at, (ticket, yours));
    });
    // A loop of its own rather than clock::within: the lock lint follows the gate out of a plain return.
    let mut until = mono_ms() + TURN_WAIT_MS;
    loop {
        // Only the first in line tries: a later message never slips in ahead of one that waits.
        let first = gate.in_line(|l| l.front().map(|(t, _)| *t) == Some(ticket));
        if first {
            match gate.try_lock() {
                Ok(g) => {
                    gate.in_line(|l| l.pop_front());
                    return Ok(g);
                }
                Err(std::sync::TryLockError::Poisoned(e)) => {
                    gate.in_line(|l| l.pop_front());
                    return Ok(e.into_inner());
                }
                Err(std::sync::TryLockError::WouldBlock) => {}
            }
        }
        // The one before is starting the session again (perhaps waiting its turn among other starts): that's
        // progress, not a stuck message, so the wait goes on.
        if gate.starting.load(std::sync::atomic::Ordering::SeqCst) {
            until = mono_ms() + TURN_WAIT_MS;
        }
        if mono_ms() >= until {
            gate.in_line(|l| l.retain(|(t, _)| *t != ticket));
            return Err("the message before this one is still on its way to it (stuck?): try again in a moment".into());
        }
        crate::clock::sleep_ms(if first { 100 } else { 20 });
    }
}

/// This session's typing turn when nothing is being sent to it right now, nor waiting to be; None when something is
/// (never waited on).
pub(super) fn turn_if_free(gate: &Gate) -> Option<std::sync::MutexGuard<'_, ()>> {
    if gate.in_line(|l| !l.is_empty()) {
        return None;
    }
    match gate.try_lock() {
        Ok(g) => Some(g),
        Err(std::sync::TryLockError::Poisoned(e)) => Some(e.into_inner()),
        Err(std::sync::TryLockError::WouldBlock) => None,
    }
}

impl Hub {
    /// The images where the session can open them: on a machine, copied there first, the window told how
    /// far along the copy is ("upload": session_id, sent, total; `done` once it's over).
    fn images_there(&self, sid: &str, origin: &Origin, saved: &[crate::uploads::Saved]) -> Result<Vec<crate::uploads::Saved>, String> {
        if origin.machine.is_empty() || saved.is_empty() {
            return Ok(saved.to_vec());
        }
        let last = std::cell::Cell::new(0u64);
        let tell = |v: Value| self.ports.window.tell("upload", v);
        let r = crate::uploads::on_machine(&origin.machine, saved, &|sent, total| {
            // A few times a second is enough to see it move.
            let t = now_ms();
            if sent == 0 || sent == total || t.saturating_sub(last.get()) >= 200 {
                last.set(t);
                tell(json!({ "session_id": sid, "sent": sent, "total": total, "count": saved.len(), "machine": origin.machine }));
            }
        });
        tell(json!({ "session_id": sid, "done": true }));
        r
    }

    /// Type your reply into a finished session's terminal and confirm it submitted.
    /// Blocking (typing takes ~1-2s): call off the UI thread.
    pub fn reply(&self, id: &str, text: &str, images: &[Upload]) -> Result<String, String> {
        // Nothing to type is a bare Enter, which on a screen that changed meanwhile picks what's highlighted
        // (a notification's reply field sent empty comes here as well as the box).
        if text.trim().is_empty() && images.is_empty() {
            return Err("nothing to send".into());
        }
        let it = self.get(id).filter(|i| i.status == "pending").ok_or("that item is gone")?;
        // Your words on Cue's own Yes / No card in a lead's chat: never a yes; a plain no is its No, a question keeps
        // it open (#651), else it closes with nothing changed (#880). The lead answers you.
        if images.is_empty() && self.desk_card_words(id, text) {
            return Ok("sent to the Desk lead".into());
        }
        let sid = it.origin.session_id.clone();
        // A reply to a finished turn is a message like the box's: a hosted lead's Team switch (and /team) say their piece.
        let worded = if it.kind == "waiting" { self.team_words(&sid, text) } else { text.to_string() };
        let text = worded.as_str();
        if text.trim().is_empty() && images.is_empty() {
            return Err("nothing to send".into());
        }
        // Timed as the box's sends are (#1643: a reply to a lead's finished turn was never in the send log).
        crate::send_timing::begin(&sid, "you");
        let sent = self.reply_gated(it, id, &sid, text, images);
        crate::send_timing::returned(&sid, &sent);
        sent
    }

    /// `reply` once its words are settled: under the session's typing gate, kept in Cue or typed now.
    fn reply_gated(&self, it: Item, id: &str, sid: &str, text: &str, images: &[Upload]) -> Result<String, String> {
        // One message at a time into a session: another being typed into it goes first (see Hub::typing).
        let gate = self.typing_gate(sid);
        let _typing = wait_turn(&gate, true)?;
        crate::send_timing::step(sid, "gate");
        self.set_later(sid, false); // you replied: decided
        let t0 = now_ms();
        let saved = crate::uploads::save(images)?;
        // The card is stale (the session went on to another turn since): typed now, the reply would land
        // mid-turn and could be lost. Kept in Cue instead, as the box does, and sent when the turn ends.
        let busy = self.read(|st| reply_busy(st, &sid));
        // A hosted one only while its Claude runs (paused, the reply starts a turn).
        let busy = busy && (!it.origin.hosted || self.hosted_for(&sid).running(&sid));
        let it = if busy {
            match self.keep_reply(it, id, &sid, text, &saved) {
                Ok(kept) => return Ok(kept),
                Err(it) => it, // its turn ended meanwhile: typed now
            }
        } else {
            it
        };
        self.type_reply(it, id, &sid, text, &saved, t0)
    }

    /// A reply to a stale card, kept in Cue as the box keeps a message: the card is answered now, the
    /// message held for the session and sent when its turn ends.
    /// Kept only if it's still busy, checked under the same lock as the hold (as `keep`): its turn ended since,
    /// the card comes back (Err) to be typed now.
    fn keep_reply(&self, it: Item, id: &str, sid: &str, text: &str, saved: &[crate::uploads::Saved]) -> Result<String, Item> {
        let paths: Vec<String> = saved.iter().map(|s| s.path.clone()).collect();
        let mut h = it.clone();
        h.images = paths.clone();
        h.status = "answered".into();
        h.outcome = format!("replied: “{}” (kept in Cue until its turn ends)", first_line(text, 200));
        h.resolved_ms = Some(now_ms());
        let answered = self.write(|st| {
            if !reply_busy(st, sid) {
                return None;
            }
            st.items.retain(|i| i.id != id);
            st.sessions.hold(sid, text, paths);
            Some(push_history(st, h))
        });
        let Some(answered) = answered else { return Err(it) };
        self.save_answered_with_draw(answered);
        self.changed();
        // A Desk push card replied to in words: no yes, so its held starts go as a no would.
        self.desk_push_card_closed(it.tool_input.get("desk_push").cloned());
        Ok("kept in Cue: it goes when this turn ends".into())
    }

    /// A reply typed into the session's terminal (or handed over directly, or to a hosted one), then the card
    /// answered with whether the agent was seen to take it. The same way in as the box's message (`deliver`).
    fn type_reply(&self, it: Item, id: &str, sid: &str, text: &str, saved: &[crate::uploads::Saved], t0: u64) -> Result<String, String> {
        // Not busy: a stale card's reply was kept already (`reply`), so here it goes now.
        let seen = (Some(it.origin.clone()), false, false);
        match self.deliver(sid, text, saved, false, seen, None, Some(t0))? {
            Went::Done(said) => {
                self.file_reply(it, id, text, saved, "");
                Ok(said)
            }
            Went::In { via, submitted, seen, .. } => {
                self.file_reply(it, id, text, saved, if seen { "" } else { " (typed; didn't see it submit)" });
                Ok(if submitted { format!("sent via {via}") } else { format!("via {via}; Cue is watching for it to take it") })
            }
        }
    }

    /// The card a reply answered, off the board and into History, saying what you replied (`note`: how it went).
    fn file_reply(&self, it: Item, id: &str, text: &str, saved: &[crate::uploads::Saved], note: &str) {
        let pics = if saved.is_empty() { String::new() } else { format!(" + {} image{}", saved.len(), if saved.len() == 1 { "" } else { "s" }) };
        // A Desk push card replied to in words: no yes, so its held starts go as a no would.
        let push = it.tool_input.get("desk_push").cloned();
        let mut h = it;
        h.images = saved.iter().map(|s| s.path.clone()).collect();
        h.status = "answered".into();
        h.outcome = format!("replied: “{}”{pics}{note}", first_line(text, 200));
        h.resolved_ms = Some(now_ms());
        let answered = self.write(|st| {
            st.items.retain(|i| i.id != id);
            push_history(st, h)
        });
        self.save_answered_with_draw(answered);
        self.changed();
        self.desk_push_card_closed(push);
    }

    /// Send a message to any live session — a working one included (the "say something" box).
    /// Direct when the session listens (Pi); otherwise typed into its terminal, where the agent
    /// queues it if it's mid-turn. Blocking: call off the UI thread.
    /// Stop a session mid-turn (Esc in its terminal; Pi aborts directly). It's left at its prompt.
    /// "Send now" on a queued message: the same Esc as Stop (the agent then reads the queued message
    /// straight away), but nobody stopped anything, so no "⏹ stopped it" line and no stopped state.
    pub fn send_queued_now(&self, session_id: &str) -> Result<String, String> {
        // Cue's own stop, to send yours (as stop_to_send): the interrupt its log shows isn't a turn you stopped, so no
        // "Interrupted" card (activity.rs catch_interrupted). A hosted session's stop goes in interrupt_direct (#787).
        self.write(|st| st.stopped_to_send.insert(session_id.to_string(), now_ms()));
        let (origin, direct) = self.interrupt_direct(session_id);
        if !direct {
            let origin = origin.ok_or("that session is gone")?;
            // Claude Code may already have taken it into the running turn (between two steps): Esc
            // now would interrupt the turn that's working on it ("Interrupted · What should Claude
            // do instead?") and leave it idle. Esc only while it's still waiting in the queue.
            // Codex steers a message into its turn the same way: its own log says so.
            let queued = self.read(|st| st.sessions.queued(session_id));
            let (text, at) = queued.map(|q| (q.text, q.at_ms)).unwrap_or_default();
            // (Codex's on this Mac only: a machine's own path is never read from here.)
            let log = if origin.harness == "claude" { log_here(&origin).map(str::to_string) } else { (origin.machine.is_empty() && !origin.transcript_path.is_empty()).then(|| origin.transcript_path.clone()) };
            let state = log.and_then(|log| transcript::read_state(&origin.harness, &log, &text, at));
            if matches!(state, Some(transcript::Queued::Absorbed | transcript::Queued::Taken(_))) {
                self.write(|st| st.sessions.set_queued(session_id, None));
                self.changed();
                return Ok("it already has your message: it took it in between steps".into());
            }
            self.keys().press_escape(&origin)?;
        }
        self.write(|st| st.sessions.set_queued(session_id, None)); // it's reading it now
        self.changed();
        Ok("sent now".into())
    }

    pub fn interrupt(&self, session_id: &str) -> Result<String, String> {
        let (origin, direct) = self.interrupt_direct(session_id);
        let via = if direct { "the session directly".to_string() } else { self.keys().press_escape(&origin.clone().ok_or("that session is gone")?)? };
        self.write(|st| {
            if let Some(o) = origin {
                st.sessions.mark(&o, "stopped", None);
            }
            if let Some(yours) = st.hosted_stopped.get_mut(session_id) {
                *yours = true;
            }
            if !direct {
                st.escaped.insert(session_id.to_string(), mono_ms());
            }
            st.sessions.set_queued(session_id, None);
            st.sessions.note(session_id, "you", "⏹ stopped it", crate::config::context_keep());
        });
        self.changed();
        // A message you kept for it goes now, as Claude Code sends its queue once you stop it.
        if self.read(|st| st.sessions.held(session_id).is_some()) {
            self.send_held_soon(session_id, 700);
        }
        Ok(format!("stopped via {via}"))
    }

    /// Stop or send-now, told to a session that listens directly (Pi) or that Cue hosts: whether it was, and
    /// where the session's terminal is otherwise. A hosted one is never pressed Esc for (it has no terminal);
    /// paused, it has nothing to stop.
    fn interrupt_direct(&self, session_id: &str) -> (Option<Origin>, bool) {
        let (origin, direct) = self.read(|st| {
            let direct = st.subscribers.get(session_id).map(|(_, tx)| tx.send(json!({ "type": "interrupt" })).is_ok()).unwrap_or(false);
            (st.sessions.origin(session_id), direct)
        });
        if origin.as_ref().is_some_and(|o| o.hosted) {
            // Only a turn under way is stopped. Claude starting up (a paused session woken by your message) has
            // your message next in its input: an interrupt now would end the turn it starts before it begins.
            let mid_turn = self.read(|st| st.sessions.state(session_id).as_deref() == Some("working"));
            if mid_turn && self.hosted_for(session_id).running(session_id) {
                self.write(|st| st.hosted_stopped.insert(session_id.to_string(), false));
                if let Err(e) = self.hosted_for(session_id).interrupt(session_id) {
                    self.write(|st| st.hosted_stopped.remove(session_id));
                    eprintln!("cue: couldn't stop hosted session {session_id}: {e}");
                }
            }
            return (origin, true);
        }
        (origin, direct)
    }

    /// Your words to a session, and only yours: Cue's go by `tell` (#837).
    /// `now`: if it's mid-turn, interrupt it first so this is handled right away (Ctrl+Enter).
    pub fn send_to_session(&self, session_id: &str, text: &str, images: &[Upload], now: bool) -> Result<String, String> {
        if text.trim().is_empty() && images.is_empty() {
            return Err("nothing to send".into());
        }
        let saved = crate::uploads::save(images)?;
        self.send_saved(session_id, text, saved, now, Said::You)
    }

    /// Cue's own words to a session, of kind `kind`: no images, not interrupting (kept if it's mid-turn). Known as
    /// Cue's, so its chat never shows them as yours (#836), and of that kind (#837).
    pub fn tell(&self, session_id: &str, text: &str, kind: Kind) -> Result<String, String> {
        self.tell_now(session_id, text, false, kind)
    }

    /// `tell`; `now`: at once, its turn stopped first if it's at work (a turn that waits on what this asks).
    pub fn tell_now(&self, session_id: &str, text: &str, now: bool, kind: Kind) -> Result<String, String> {
        if text.trim().is_empty() {
            return Err("nothing to send".into());
        }
        self.send_saved(session_id, text, vec![], now, Said::Cue(kind))
    }

    /// `text` is about to go to a session as Cue's own words of kind `kind`, however it's sent (a new session's first
    /// message, a lead resumed with it…): its copy in the chat is Cue's, not yours (#836, sessions/cue_said.rs).
    pub fn cue_says(&self, text: &str, kind: Kind) {
        self.write(|st| st.sessions.cue_says(text, kind));
    }

    /// Words `text` of Cue's about to go to a session serve your requests `reqs` (#1534, sessions/cue_said.rs): said
    /// before they're sent, so the message that carries them carries the tags.
    pub fn tag_words(&self, text: &str, reqs: &[u64]) {
        if !reqs.is_empty() {
            self.write(|st| st.sessions.tag_words(text, reqs));
        }
    }

    /// Your answer `text` (to an ASK, held steps, a Yes / No card…) that Cue passes to a session in its own words:
    /// a request of yours, opened now (#1534), so its reply answers you. It goes to session `sid` straight from you, so
    /// the request is a direct one: `yours` (your own words in it) is what the lead acts on (desk/hub/stall/unstick.rs
    /// `yours_answered`).
    pub fn your_answer(&self, sid: &str, text: &str, yours: &str) {
        let tag = crate::sessions::new_request();
        self.write(|st| {
            st.sessions.tag_words(text, &[tag]);
            crate::desk::hub::stall::unstick::open_direct(st, sid, tag, yours);
        });
    }

    /// Send `typed` (and images already saved) to a session, as `said` says whose it is. Mid-turn, to an agent Cue
    /// types into: Cue keeps it and sends it when the turn ends (see `held`), unless `now`.
    pub(crate) fn send_saved(&self, session_id: &str, typed: &str, saved: Vec<crate::uploads::Saved>, now: bool, said: Said) -> Result<String, String> {
        crate::send_timing::begin(session_id, if matches!(said, Said::You) { "you" } else { "cue" });
        self.write(|st| match said {
            Said::Cue(kind) => st.sessions.cue_says(typed, kind),
            Said::You => st.sessions.you_say(typed),
        });
        // One message at a time into a session: another being typed into it goes first (see Hub::typing).
        let gate = self.typing_gate(session_id);
        // Yours goes ahead of Cue's waiting (#1344).
        let sent = wait_turn(&gate, matches!(said, Said::You)).and_then(|_typing| {
            crate::send_timing::step(session_id, "gate");
            // Cue's notice to a resting session doesn't start it: it reads it when it next starts (#1344).
            if let Some(held) = match said { Said::Cue(kind) if !now => self.hold_notice(session_id, typed, kind), _ => None } {
                return Ok(held);
            }
            self.send_in_turn(session_id, typed, saved, now, None)
        });
        crate::send_timing::returned(session_id, &sent);
        sent
    }

    /// `send_saved` once it holds the session's typing gate. `held`: the kept message this is (send_held), which
    /// stays kept until its copy is in the thread, so its bubble is never gone in between.
    fn send_in_turn(&self, session_id: &str, typed: &str, saved: Vec<crate::uploads::Saved>, now: bool, held: Option<&Exchange>) -> Result<String, String> {
        self.set_later(session_id, false); // you wrote to it: decided
        let seen = self.read(|st| Self::send_state(st, session_id))?;
        // At a permission prompt, stopping its turn (Esc) would deny the prompt (#1582): kept for its turn's end.
        let now = now && !self.read(|st| st.sessions.state(session_id).as_deref() == Some("deciding"));
        self.send_as_seen(session_id, typed, saved, now, seen, held)
    }

    /// The same, as a test replays it: `meanwhile` runs between reading the session's state and acting on it
    /// (its turn ends there, say), as another thread's event can.
    #[cfg(test)]
    pub(crate) fn send_with_meanwhile(&self, session_id: &str, typed: &str, meanwhile: impl FnOnce()) -> Result<String, String> {
        let gate = self.typing_gate(session_id);
        let _typing = wait_turn(&gate, true)?;
        let seen = self.read(|st| Self::send_state(st, session_id))?;
        meanwhile();
        self.send_as_seen(session_id, typed, vec![], false, seen, None)
    }

    /// `send_saved` once it has read the session's state (`seen`: where it is, busy, listening directly). Under
    /// the typing gate, but its turn can end in between: a message kept for it is kept only if it's still busy
    /// (see `keep`).
    fn send_as_seen(&self, session_id: &str, typed: &str, saved: Vec<crate::uploads::Saved>, now: bool, seen: (Option<Origin>, bool, bool), held: Option<&Exchange>) -> Result<String, String> {
        let (via, submitted, busy) = match self.deliver(session_id, typed, &saved, now, seen, held, None)? {
            Went::Done(said) => return Ok(said),
            Went::In { via, submitted, busy, .. } => (via, submitted, busy),
        };
        self.changed();
        if !submitted {
            return Ok(format!("via {via}; Cue is watching for it to take it"));
        }
        Ok(if busy { format!("queued via {via}: it reads this when it finishes its current step") } else { format!("sent via {via}") })
    }

    /// The way a message goes into a session, for the box (`send_as_seen`) and a card's reply (`type_reply`) alike:
    /// - a hosted session gets it over its connection (`send_saved_hosted`);
    /// - a busy one Cue would type into keeps it until its turn ends (`keep`), unless `now` (⌘↵: its turn stopped
    ///   first);
    /// - otherwise it's handed straight to a session that listens (Pi) or typed into its terminal, with Enter once
    ///   more if it's seen still in its box, then watched until something says it was taken (`settle_typed`).
    ///
    /// `reply`: a card's reply, typed as of then (its t0). It differs from the box's message only where it always
    /// has: its text as you wrote it (not trimmed), no blank line before it, a session listening directly still
    /// reports taking it, and "/compact" isn't noted as compacting.
    #[allow(clippy::too_many_arguments)]
    fn deliver(&self, session_id: &str, typed: &str, saved: &[crate::uploads::Saved], now: bool, seen: (Option<Origin>, bool, bool), held: Option<&Exchange>, reply: Option<u64>) -> Result<Went, String> {
        // " /…" keeps its space in `typed`: a message, not a command (see with_paths).
        let text = if reply.is_some() { typed } else { typed.trim() };
        let (origin, mut busy, direct) = seen;
        if origin.as_ref().is_some_and(|o| o.hosted) {
            return self.send_saved_hosted(session_id, typed, saved, busy, now, held).map(Went::Done);
        }
        // Working, and Cue would type it into its terminal: Cue keeps it instead and sends it when the turn
        // ends, so until then it's yours to take back (Esc, Edit) or send now. (In the terminal's own queue
        // only Claude Code could give it back.) Its turn ended since: it goes now.
        if busy && !now && !direct && origin.is_some() {
            match self.keep(session_id, typed, saved, held.is_some())? {
                Some(kept) => return Ok(Went::Done(kept)),
                None => busy = false,
            }
        }
        // ⌘↵ while it works: its turn stopped first (a direct session's too, #861; Pi reads "now" mid-turn itself).
        let stopped = now && busy && !(direct && origin.as_ref().is_some_and(|o| o.harness == "pi"));
        if stopped {
            self.stop_to_send(session_id, origin.as_ref().ok_or("that session is gone")?)?;
        }
        let busy = busy && !now;
        let origin = origin.ok_or("that session is gone")?;
        let apart = if reply.is_some() { "" } else { self.apart(session_id, &origin, stopped) };
        let cmd_before = command_before(&origin, typed);
        let t0 = reply.unwrap_or_else(now_ms);
        let direct = self.send_direct(session_id, text, saved, now);
        let via = if direct { "the session directly".to_string() } else { self.keys().type_into(&origin, &format!("{apart}{}", crate::uploads::with_paths(typed, &self.images_there(session_id, &origin, saved)?)))? };
        crate::send_timing::step(session_id, "handed");
        // At its prompt it should take this (the agent reports a new turn once it submits: Claude's
        // UserPromptSubmit, Pi's agent_start); if not, Enter once more, then flag it.
        let mut submitted = busy || (direct && reply.is_none()) || self.took(session_id, &origin, typed, cmd_before, t0);
        if !submitted && !direct && !typed.starts_with('/') && self.retry_enter(&origin, typed) {
            submitted = self.wait_active(session_id, t0, 4000);
        }
        let paths: Vec<String> = saved.iter().map(|s| s.path.clone()).collect();
        self.write(|st| {
            st.sessions.note_sent(session_id, text, &paths, t0, crate::config::context_keep());
            // The kept message: its copy says when you wrote it and takes its place, in this one write (#422).
            if let Some(h) = held {
                st.sessions.kept_went(session_id, t0, h);
                // A Desk lead's changes in it: heard by the turn it starts (desk/hub/lead/feed.rs).
                crate::desk::hub::lead::feed::kept_went(st, session_id, &h.text);
            }
            st.sessions.note_delivery(session_id, text, &delivery_step(&via, submitted));
            if busy {
                queue_typed(st, session_id, text, paths);
            }
            // "/compact" from the box: the same "Compacting" line as Compact in the ⋯ menu.
            if submitted && !busy && reply.is_none() && is_command(typed, "compact") {
                st.sessions.set_compacting(session_id, now_ms());
            }
        });
        let seen = submitted;
        if !submitted && !direct && self.settle_typed(session_id, &origin, typed, cmd_before, t0) {
            submitted = true;
        }
        Ok(Went::In { via, submitted, seen, busy })
    }

    /// A hosted session can take a message mid-turn, but once handed over it can't be taken back: so mid-turn
    /// Cue keeps it, as for a terminal (Esc, Edit). `now` (⌘↵, Send now) keeps it too and stops the turn: it goes the
    /// moment the stopped turn ends, as any kept message does (events.rs), so it's read straight away. Handed over
    /// first and stopped after, Codex threw it away with the turn it was steered into, never answering it, and a turn
    /// that ended in between had the stop land on the turn the message itself started (#1125). Mid-turn only if its
    /// agent runs: a paused one starts a turn with this.
    fn send_saved_hosted(&self, session_id: &str, typed: &str, saved: &[crate::uploads::Saved], busy: bool, now: bool, held: Option<&Exchange>) -> Result<String, String> {
        // One of its agent's own commands opens a terminal (or is refused) now, mid-turn or not: it never waits to go.
        if let Some(done) = self.run_own_command(session_id, typed) {
            return done;
        }
        let busy = busy && self.hosted_for(session_id).running(session_id);
        // Send now beside its working crew goes into its turn, unstopped: a stop would end the crew too (#1675).
        if busy && !(now && self.crew_at_work(session_id)) {
            if let Some(kept) = self.keep(session_id, typed, saved, held.is_some())? {
                if !now {
                    return Ok(kept);
                }
                self.stop_hosted_to_send(session_id);
                return Ok(KEPT_TO_SEND_NOW.into());
            }
        }
        self.send_to_hosted_held(session_id, typed, saved, false, held)
    }

    /// A hosted session's turn stopped for a message sent now: Cue's own stop, not yours (as `send_queued_now`), so
    /// no "stopped it" line. The message kept for it goes when that turn ends.
    fn stop_hosted_to_send(&self, session_id: &str) {
        self.write(|st| st.stopped_to_send.insert(session_id.to_string(), now_ms()));
        self.interrupt_direct(session_id);
    }

    /// A message kept in Cue for a working session, sent when its turn ends. Kept only if it's still busy, checked
    /// under the same lock as the hold: its turn's end (the store marking it at its prompt, then sending what's
    /// kept, events.rs) comes either before the check (None: it goes now) or after the hold (it sends it), never
    /// in between, so nothing kept is left with no turn end to send it.
    /// `again`: it's the kept message itself (send_held), still kept as it was: it stays so, untouched.
    fn keep(&self, session_id: &str, typed: &str, saved: &[crate::uploads::Saved], again: bool) -> Result<Option<String>, String> {
        let paths: Vec<String> = saved.iter().map(|s| s.path.clone()).collect();
        let kept = self.write(|st| {
            let (_, busy, _) = Self::send_state(st, session_id)?;
            if busy && !again {
                st.sessions.hold(session_id, typed, paths);
            }
            Ok::<bool, String>(busy)
        })?;
        if !kept {
            return Ok(None);
        }
        if !again {
            self.changed();
        }
        Ok(Some("kept in Cue: it goes when this turn ends".into()))
    }

    /// What goes before a message typed into a Claude Code session just stopped (`stopped`: by Cue, to send this
    /// now; or its Stop button a moment ago): Claude Code hands the message it was on back to its box, and this one
    /// is typed after it, so the two would go as one. A blank line first keeps them apart (an empty box drops it).
    fn apart(&self, session_id: &str, origin: &Origin, stopped: bool) -> &'static str {
        let escaped = self.read(|st| st.escaped.get(session_id).is_some_and(|t| mono_ms().saturating_sub(*t) < 30_000));
        if (stopped || escaped) && origin.harness == "claude" { "\n\n" } else { "" }
    }

    /// Stop a session's turn to send a message now: Esc, noted as Cue's own (not a turn you stopped), and a
    /// moment for its terminal to settle.
    fn stop_to_send(&self, session_id: &str, origin: &Origin) -> Result<(), String> {
        self.write(|st| st.stopped_to_send.insert(session_id.to_string(), now_ms()));
        self.keys().press_escape(origin)?;
        crate::clock::sleep_ms(700);
        Ok(())
    }

    /// Where a session is and whether it's busy (working or compacting: Claude Code holds what you type until
    /// it's done, and that can take a minute; or mid-turn on a permission prompt), and whether it listens directly;
    /// an error while it's asking you a question (typing now would answer it).
    fn send_state(st: &Store, session_id: &str) -> Result<(Option<Origin>, bool, bool), String> {
        let state = st.sessions.state(session_id);
        let deciding = state.as_deref() == Some("deciding");
        // Asking you something it waits on. Not a Desk card in a lead's chat (desk_ask): nobody waits on those, the
        // lead is at its prompt, and your words on one go to it while the card stays open (#651). A permission prompt
        // only (#1582): it's mid-turn, so a message is kept as for a working session and goes when the turn ends.
        let open = || st.items.iter().filter(|i| i.status == "pending" && i.kind != "waiting" && i.origin.session_id == session_id && !i.desk);
        if deciding && open().any(|i| i.kind != "permission") {
            return Err("it's asking you something first: answer that, then send".to_string());
        }
        let busy = state.as_deref() == Some("working") || st.sessions.compacting_since(session_id) > 0 || (deciding && open().next().is_some());
        let origin = st.sessions.origin(session_id);
        let direct = st.subscribers.contains_key(session_id) || origin.as_ref().is_some_and(|o| o.hosted);
        Ok((origin, busy, direct))
    }

    /// Send the message kept for a session: when its turn ends, or now (`now`: stop the turn first). If it
    /// can't be sent it's kept again, so nothing you wrote is lost.
    pub fn send_held(&self, session_id: &str, now: bool) -> Result<String, String> {
        // Under the typing gate, read but not taken: it stays kept (its bubble in place) until its copy is in the
        // thread, and goes from there in that same write (send_as_seen). Cancel meanwhile takes it back.
        // A lead's Desk news that its summary couldn't carry is told after, outside the gate.
        let mut failed = Vec::new();
        let sent = self.send_held_gated(session_id, now, &mut failed);
        self.desk_told(&failed);
        sent
    }

    fn send_held_gated(&self, session_id: &str, now: bool, failed: &mut Vec<(String, String)>) -> Result<String, String> {
        let gate = self.typing_gate(session_id);
        let _typing = wait_turn(&gate, true)?;
        *failed = self.desk_fresh_held(session_id);
        let h = self.write(|st| crate::desk::hub::lead::held_yours_first(st, session_id)).ok_or("nothing kept for it")?;
        let saved = h.images.iter().map(|p| crate::uploads::Saved { path: p.clone(), mime: crate::uploads::mime_of(p).into() }).collect();
        // Timed from here, with how long it was kept (#1643: a kept message's way in was never in the send log).
        // Cue's own kept words are known by what they say, not a mark on the kept copy (#1643: they were logged as yours).
        let cues = h.cue || self.read(|st| st.sessions.cue_kind(&h.text).is_some());
        crate::send_timing::begin_kept(session_id, if cues { "cue" } else { "you" }, h.at_ms);
        crate::send_timing::step(session_id, "gate");
        let sent = self.send_in_turn(session_id, &h.text, saved, now, Some(&h));
        crate::send_timing::returned(session_id, &sent);
        let sent = sent.inspect_err(|e| {
            self.write(|st| st.sessions.held_failed(session_id, e));
            self.changed();
        })?;
        // Gone (not kept again, its session busy once more): a crew member whose fixes it carried is at work now.
        if !super::team::kept(&sent) {
            self.team_kept_left(session_id, &h.text, true);
        }
        Ok(sent)
    }

    /// A message kept for a Desk lead while it worked starts with its Desk's summary as it was when kept (#627): made
    /// fresh as it goes, so the lead reads where items are now, not before its own last turn's routes. One summary,
    /// first, however many messages were kept. Under the session's typing gate, so nothing is kept meanwhile.
    /// What the summary couldn't carry, for `desk_told` once the gate is let go.
    fn desk_fresh_held(&self, session_id: &str) -> Vec<(String, String)> {
        let Some((project, text)) = self.read(|st| Some((st.desk.lead_of(session_id)?, st.sessions.held(session_id)?.text))) else { return Vec::new() };
        if !crate::desk::has_block(&text) {
            return Vec::new();
        }
        let (summary, failed) = self.desk_block(&project, session_id, crate::desk::without_block(&text), false, true);
        self.write(|st| st.sessions.held_text_to(session_id, crate::desk::with_fresh_block(&text, &summary)));
        failed
    }

    /// The kept message goes off this thread (it types into a terminal): after `wait_ms`, for a
    /// terminal that was just stopped to settle.
    pub(super) fn send_held_soon(&self, session_id: &str, wait_ms: u64) {
        let sid = session_id.to_string();
        self.later(wait_ms, move |hub| {
            if let Err(e) = hub.send_held(&sid, false) {
                eprintln!("cue: couldn't send the message kept for {sid}: {e}");
            }
        });
    }

    /// The kept message, back to you (into the box, to change it): Esc, or Edit.
    /// Under the session's typing gate, tried and never waited on (a click shouldn't hang for seconds): busy, a
    /// message is being typed into it, the kept one included (send_held keeps it until its copy is in), so it
    /// may be on its way: None, too late to take back, rather than "won't be sent" for one that goes.
    pub fn unhold(&self, session_id: &str) -> Option<Exchange> {
        let gate = self.typing_gate(session_id);
        let _typing = match gate.try_lock() {
            Ok(g) => g,
            Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner(),
            Err(std::sync::TryLockError::WouldBlock) => return None,
        };
        let h = self.write(|st| crate::desk::hub::lead::take_back_yours(st, session_id));
        if let Some(h) = &h {
            self.team_kept_left(session_id, &h.text, false);
            self.changed();
        }
        h
    }

    /// Hand a message (and saved images) to a session that listens directly (Pi). False if none does. (A hosted
    /// session's messages go by send_to_hosted.)
    fn send_direct(&self, session_id: &str, text: &str, saved: &[crate::uploads::Saved], now: bool) -> bool {
        // now: Pi takes it as a "steer", read mid-turn, instead of a follow-up after the turn.
        let msg = json!({ "type": "reply", "text": text, "images": saved, "now": now });
        self.read(|st| st.subscribers.get(session_id).map(|(_, tx)| tx.send(msg).is_ok()).unwrap_or(false))
    }

    /// What a subscribed session said its commands are (see `session_commands`).
    pub fn set_agent_commands(&self, session_id: &str, list: Vec<crate::commands::Cmd>) {
        self.write(|st| st.agent_commands.insert(session_id.to_string(), list));
    }

    pub fn agent_commands(&self, session_id: &str) -> Option<Vec<crate::commands::Cmd>> {
        self.read(|st| st.agent_commands.get(session_id).cloned())
    }

    /// Refresh: forget what the session reported and ask it again down its connection. False when
    /// it isn't connected (then there's nothing to wait for).
    pub fn ask_agent_commands(&self, session_id: &str) -> bool {
        self.write(|st| {
            st.agent_commands.remove(session_id);
            st.subscribers.get(session_id).map(|(_, tx)| tx.send(json!({ "type": "commands" })).is_ok()).unwrap_or(false)
        })
    }

    /// One of Cue's own slash commands ("/compact", "/rename <name>", "/exit") typed into a session's terminal,
    /// with Enter; where it was typed. The typing gate isn't taken: callers that need it take it themselves.
    pub fn type_command(&self, origin: &Origin, command: &str) -> Result<String, String> {
        debug_assert!(command.starts_with('/'), "not a slash command: {command}");
        // A hosted session has no terminal: the command goes to its Claude as a message, which runs it itself.
        if origin.hosted {
            return self.hosted_for(&origin.session_id).send(&origin.session_id, command).map(|_| "Cue".to_string());
        }
        self.keys().type_into(origin, command)
    }

    /// A Claude Code turn just ended: type the rename it missed while busy (after its Stop hooks settle).
    /// Type one of the agent's own commands into its session (Compact: `/compact`). Not mid-turn: typed
    /// then, it would land in the middle of its work.
    pub fn session_command(&self, session_id: &str, action: &str) -> Result<String, String> {
        let line = match action {
            "compact" => "/compact",
            _ => return Err(format!("Cue doesn't know \"{action}\"")),
        };
        self.session_command_line(session_id, line)
    }

    /// session_command's typing of `line` ("/compact", or the Desk's "/compact Keep: …", cache_tick::COMPACT_ASK),
    /// shown as compacting once it's taken.
    pub(crate) fn session_command_line(&self, session_id: &str, line: &str) -> Result<String, String> {
        let (origin, state) = self.read(|st| st.sessions.all().into_iter().find(|s| s.origin.session_id == session_id).map(|s| (s.origin, s.state))).ok_or("that session is gone")?;
        if state == "working" {
            return Err("It's working: do this when its turn ends".into());
        }
        // A hosted Pi compacts by its own request, and says itself when it's compacting (pi_commands.rs).
        if let Some(done) = self.pi_session_command(session_id, line) { return done; }
        self.type_command(&origin, line)?;
        // Still in its box after a moment (it was busy drawing, or held the text): one more Enter, and if
        // it's still there, say so rather than show "Compacting" for the 15 minutes until Cue gives up,
        // holding every message meanwhile.
        crate::clock::sleep_ms(800);
        if self.keys().text_in_box(&origin, line) == Some(true) {
            let _ = self.keys().press_enter(&origin);
            crate::clock::sleep_ms(600);
            if self.keys().text_in_box(&origin, line) == Some(true) {
                return Err(format!("{line} is typed but it didn't take it: press Enter in its terminal"));
            }
        }
        self.write(|st| st.sessions.set_compacting(session_id, now_ms()));
        self.changed();
        Ok("Compacting: it summarizes the conversation to free up context".into())
    }

    /// A prompt you sent the session (not a background agent's notification): it shows as yours
    /// in the chat and labels what the session is working on.
    pub fn prompt_from_you(&self, session_id: &str, message: &str) {
        // Another session's words, as Claude Code hands them over (or Cue does, to one it woke for them): never yours.
        if message.trim().is_empty() || crate::logs::transcript::handed_over_peer(message) {
            return;
        }
        self.write(|st| {
            let message = crate::sessions::unwrap_pasted(message);
            st.sessions.set_prompt(session_id, &message);
            st.sessions.note(session_id, "you", &message, crate::config::context_keep());
            // The agent has this text: a message of yours Cue was still unsure about is settled by it.
            st.sessions.got_message(session_id, &message, "its prompt hook");
        });
        self.changed();
    }

    /// Your message `message` to it was said by voice (its prompt hook added the line asking for a short spoken
    /// answer): its bubble says so.
    pub fn said_by_voice(&self, session_id: &str, message: &str) {
        self.write(|st| st.sessions.mark_voice(session_id, &crate::sessions::unwrap_pasted(message)));
        self.changed();
    }

    /// A turn ended: the status lists a prompt hook asked for with your recent messages (read from its transcript)
    /// go on those bubbles, as notes.
    pub fn status_asks_from(&self, session_id: &str, transcript_path: &str) {
        let asks = crate::logs::transcript::status_asks(transcript_path);
        let changed = self.write(|st| asks.iter().fold(false, |c, (text, ask)| st.sessions.mark_status_ask(session_id, &crate::sessions::unwrap_pasted(text), ask) || c));
        if changed {
            self.changed();
        }
    }

    /// A message another agent session sent this one: shown in its chat as from that session.
    pub fn prompt_from_peer(&self, session_id: &str, name: &str, pid: Option<i32>, body: &str) {
        if body.trim().is_empty() {
            return;
        }
        self.write(|st| {
            // The name Cue shows for the sender and its project, else Claude's own name for it.
            let sender = st.sessions.sender(pid, name);
            st.sessions.note_peer_from(session_id, &sender, body, crate::config::context_keep());
        });
        self.changed();
    }
}

/// What became of a message on its way in (`Hub::deliver`).
enum Went {
    /// Settled there and then: handed to a hosted session, or kept in Cue while it works. What to tell you.
    Done(String),
    /// Handed over directly or typed into its terminal (`via`). `submitted`: known taken by the time this returned
    /// (else Cue keeps watching for it); `seen`: taken before the watch; `busy`: queued mid-turn.
    In { via: String, submitted: bool, seen: bool, busy: bool },
}

/// A message typed into a session mid-turn, queued: the agent reads it when it finishes its current step. The
/// same message as the thread's copy (same time), so the chat shows it once, as queued.
pub(super) fn queue_typed(st: &mut Store, session_id: &str, text: &str, paths: Vec<String>) {
    // When you wrote it, too (a kept message sent now): its row stands there, where its bubble was (#422).
    let (at, written) = st.sessions.thread(session_id).iter().rev().find(|e| e.role == "you").map(|e| (e.at_ms, e.written_ms)).unwrap_or_else(|| (now_ms(), 0));
    let kind = st.sessions.cue_kind(text);
    let q = crate::model::Exchange { role: "you".into(), text: text.to_string(), at_ms: at, images: paths, from: String::new(), from_sid: String::new(), unsent: false, pending: false, no_wake: false, joined: false, delivery: vec![], voice: false, decision: false, status_ask: None, written_ms: written, cue: kind.is_some(), kind: kind.map(|k| k.as_str().to_string()).unwrap_or_default(), cue_parts: vec![], ..Default::default() };
    st.sessions.set_queued(session_id, Some(q));
}

/// Is `text` the command `/name` (with or without arguments)?
pub(crate) fn is_command(text: &str, name: &str) -> bool {
    text.strip_prefix('/').and_then(|t| t.split_whitespace().next()) == Some(name)
}

/// The first line of a message's delivery record: where it was typed, and whether the agent said it
/// took it before the send returned.
fn delivery_step(via: &str, submitted: bool) -> String {
    if submitted { format!("typed via {via}; taken: it started a turn") } else { format!("typed via {via}") }
}

/// The session's Claude Code log, where Cue can read it: on this Mac, or a machine's copied here
/// (machines::log_mirror). A machine's own path is never read from here (a stat on it can stall).
pub(super) fn log_here(origin: &Origin) -> Option<&str> {
    let path = origin.transcript_path.as_str();
    if origin.harness != "claude" || path.is_empty() {
        return None;
    }
    let mirrored = origin.machine.is_empty() || std::path::Path::new(path).starts_with(crate::server::cue_dir().join("machines"));
    mirrored.then_some(path)
}

/// For "/name …" typed into Claude Code: how many times it had already logged running that command,
/// so a new entry afterwards proves it ran. None for a plain message, or an agent Cue can't check.
fn command_before(origin: &Origin, text: &str) -> Option<usize> {
    let name = text.strip_prefix('/')?.split_whitespace().next()?;
    log_here(origin).map(|log| crate::transcript::command_count(log, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_waits_its_turn_but_not_for_good() {
        let gate = std::sync::Arc::new(Gate::default());
        assert!(wait_turn(&gate, true).is_ok(), "free: at once");
        // Held 300ms by the one before: it gets its turn, not before that one let go. It asks only once the one
        // before has the turn (#1690: a 50ms head start lost the race under load, and it found the gate free).
        let (g2, (has_it, took)) = (gate.clone(), std::sync::mpsc::channel());
        let held = std::thread::spawn(move || { let _g = wait_turn(&g2, true).unwrap(); has_it.send(std::time::Instant::now()).unwrap(); std::thread::sleep(std::time::Duration::from_millis(300)); });
        let held_since = took.recv().unwrap();
        assert!(wait_turn(&gate, true).is_ok());
        assert!(held_since.elapsed() >= std::time::Duration::from_millis(300), "it waited until the one before let go");
        held.join().unwrap();
    }

    /// #1125: messages waiting for the gate get it in the order they came, never the one that looked first after it
    /// was let go; and while any waits, a try that never waits (turn_if_free) doesn't slip in ahead of them.
    #[test]
    fn messages_waiting_their_turn_go_in_the_order_they_came() {
        let gate = std::sync::Arc::new(Gate::default());
        let order = std::sync::Arc::new(Mutex::new(Vec::new()));
        let first = wait_turn(&gate, true).unwrap();
        let mut waiting = vec![];
        for n in 0..6 {
            let (g, o) = (gate.clone(), order.clone());
            waiting.push(std::thread::spawn(move || {
                let _turn = wait_turn(&g, true).unwrap();
                o.lock().unwrap().push(n);
                std::thread::sleep(std::time::Duration::from_millis(30));
            }));
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        drop(first);
        std::thread::sleep(std::time::Duration::from_millis(20));
        assert!(turn_if_free(&gate).is_none(), "others wait: no slipping in");
        for t in waiting {
            t.join().unwrap();
        }
        assert_eq!(*order.lock().unwrap(), [0, 1, 2, 3, 4, 5]);
        assert!(turn_if_free(&gate).is_some(), "free again once all went");
    }

    /// #1344: a message of yours waiting goes ahead of Cue's waiting, and yours keep their order among themselves.
    #[test]
    fn yours_go_ahead_of_cues_waiting() {
        let gate = std::sync::Arc::new(Gate::default());
        let order = std::sync::Arc::new(Mutex::new(Vec::new()));
        let first = wait_turn(&gate, true).unwrap();
        let mut waiting = vec![];
        for (n, yours) in [("cue1", false), ("cue2", false), ("you1", true), ("cue3", false), ("you2", true)] {
            let (g, o) = (gate.clone(), order.clone());
            waiting.push(std::thread::spawn(move || {
                let _turn = wait_turn(&g, yours).unwrap();
                o.lock().unwrap().push(n);
            }));
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        drop(first);
        for t in waiting {
            t.join().unwrap();
        }
        assert_eq!(*order.lock().unwrap(), ["you1", "you2", "cue1", "cue2", "cue3"]);
    }

    /// #1344: a message behind one that is starting its session again waits on, past TURN_WAIT; behind one that
    /// isn't, it fails as before. Both threads read one frozen fake clock, which the holder moves past TURN_WAIT.
    #[test]
    fn a_message_behind_a_start_waits_on() {
        let held_for = |starting: bool| {
            let gate = std::sync::Arc::new(Gate::default());
            let fake = crate::clock::fake::Fake::frozen(1_000_000);
            let (g2, f2) = (gate.clone(), fake.clone());
            let (held, release) = std::sync::mpsc::channel::<()>();
            let holder = std::thread::spawn(move || {
                let _turn = wait_turn(&g2, true).unwrap();
                let _starting = starting.then(|| g2.starting());
                held.send(()).unwrap();
                std::thread::sleep(std::time::Duration::from_millis(50));
                f2.advance(TURN_WAIT_MS + 15_000);
                std::thread::sleep(std::time::Duration::from_millis(300));
            });
            release.recv().unwrap();
            fake.install();
            let got = wait_turn(&gate, true).is_ok();
            let waited = mono_ms();
            crate::clock::fake::Fake::uninstall();
            holder.join().unwrap();
            assert!(!gate.starting.load(std::sync::atomic::Ordering::SeqCst), "no longer starting once dropped");
            (got, waited)
        };
        let (got, waited) = held_for(true);
        assert!(got && waited > TURN_WAIT_MS, "waited {waited}ms and got its turn");
        assert!(!held_for(false).0, "behind a stuck one (not starting) it still fails");
    }

    #[test]
    fn a_log_is_read_only_where_it_is_on_this_mac() {
        let here = Origin { harness: "claude".into(), transcript_path: "/Users/me/.claude/projects/x/a.jsonl".into(), ..Default::default() };
        assert_eq!(log_here(&here), Some("/Users/me/.claude/projects/x/a.jsonl"));
        let mirrored = crate::server::cue_dir().join("machines").join("box").join("a.jsonl").to_string_lossy().into_owned();
        let on_machine = Origin { machine: "box".into(), transcript_path: mirrored.clone(), ..here.clone() };
        assert_eq!(log_here(&on_machine), Some(mirrored.as_str()), "a machine's log, copied here");
        let remote = Origin { machine: "box".into(), transcript_path: "/home/me/.claude/projects/x/a.jsonl".into(), ..here.clone() };
        assert_eq!(log_here(&remote), None, "the machine's own path: never touched from here");
        assert_eq!(log_here(&Origin { harness: "pi".into(), ..here.clone() }), None);
        assert_eq!(log_here(&Origin { transcript_path: String::new(), ..here }), None);
        assert_eq!(command_before(&remote, "/compact"), None);
    }

    #[test]
    fn the_delivery_record_starts_with_where_it_was_typed() {
        assert_eq!(delivery_step("tmux pane %3", true), "typed via tmux pane %3; taken: it started a turn");
        assert_eq!(delivery_step("iTerm session", false), "typed via iTerm session");
    }

    #[test]
    fn a_message_sent_while_it_works_is_kept_in_cue_until_taken_back() {
        let dir = std::env::temp_dir().join(format!("cue-held-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _g = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("CUE_HOME", &dir);
        crate::db::reset();
        // No terminal to type into: anything typed would fail, so a pass means nothing was typed.
        let origin = Origin { session_id: "s5".into(), harness: "claude".into(), ..Default::default() };
        let hub = Hub::new(None);
        hub.event(origin, "active", "refactor the router".into(), vec![], "");
        assert!(hub.send_to_session("s5", "also keep the old session", &[], false).unwrap().starts_with("kept in Cue"));
        hub.send_to_session("s5", "and run the tests", &[], false).unwrap();
        let held = |h: &Hub| h.read(|st| st.sessions.held("s5"));
        assert_eq!(held(&hub).map(|e| e.text), Some("also keep the old session\n\nand run the tests".into()), "one kept message, the second after the first");
        assert!(hub.read(|st| st.sessions.thread("s5")).iter().all(|e| e.role != "you" || e.text == "refactor the router"), "not in the chat as sent");
        // Esc / Edit: back to you, and nothing kept any more.
        assert_eq!(hub.unhold("s5").map(|e| e.text), Some("also keep the old session\n\nand run the tests".into()));
        assert!(held(&hub).is_none() && hub.unhold("s5").is_none());
        std::env::remove_var("CUE_HOME");
        let _ = std::fs::remove_dir_all(&dir);
    }}
