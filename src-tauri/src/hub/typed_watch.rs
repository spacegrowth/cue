//! Confirming that what was typed into a session was taken: the first settling look, the watch that keeps
//! looking (its prompt hook, its log, its input box, a dialog it opened), and the launch's recheck.

use super::*;
use super::send::log_here;
use crate::clock::now_mono_ms as mono_ms;

/// How long Cue looks for a typed message to be taken before the bubble says it hasn't seen it taken
/// (a verdict that it wasn't needs the text seen still in its box from here on).
const PENDING_MS: u64 = 30_000;
/// How often it looks after that, and for how long in all before it stops looking with no verdict.
/// SHORTCUT: in WezTerm, kitty and an editor's terminal Cue has no screen read (focus::screen_of), so
/// there a message nobody vouches for ends with no verdict at all; the upgrade is a screen read for
/// each (`wezterm cli get-text`, kitten's `get-text`) so the box check works there too.
const LATE_EVERY_MS: u64 = 10_000;
const LATE_MS: u64 = 10 * 60 * 1000;
/// How many times at most Enter is pressed again for a message seen still in its box.
const ENTER_AGAIN: u32 = 2;

/// A typed message Cue is watching for the agent to take (`Hub::confirm`), and what its looks have seen.
struct Watch {
    sid: String,
    origin: Origin,
    text: String,
    cmd_before: Option<usize>,
    /// When it was typed.
    t0: u64,
    /// When the watch started, by the forward-only clock (as `last_enter`).
    start: u64,
    /// Past PENDING_MS when this look was scheduled: from then on only a verdict or LATE_MS ends the watch.
    late: bool,
    enters: u32,
    last_enter: Option<u64>,
    /// Looks in a row that saw it still in its box.
    seen_in_box: u32,
}

impl Hub {
    /// Typed into its terminal, and the agent hasn't said it took it. A command may have opened a dialog
    /// (it ran: a card with its choices). The text may still sit in its box (the Enter didn't take: the
    /// agent was busy drawing): Enter once more. Then it's pending: a ring on the bubble while Cue keeps
    /// looking (`confirm`), with no verdict until there's something to go on. One look at the box is never
    /// a verdict here: it took one false "still there" to say a message didn't go when it had.
    /// Returns true when it's known to have gone through after all.
    pub(super) fn settle_typed(&self, sid: &str, origin: &Origin, text: &str, cmd_before: Option<usize>, t0: u64) -> bool {
        if text.starts_with('/') {
            if let Some(d) = self.keys().dialog_on(origin) {
                self.write(|st| st.sessions.got_message(sid, text, "it opened a dialog"));
                self.terminal_ask_with(origin.clone(), "Waiting in its terminal: dialog open".into(), false, Some(d), false);
                return true;
            }
        }
        // Not into a dialog: a bare Enter there picks whatever is highlighted.
        if self.keys().text_in_box(origin, text) == Some(true) && self.keys().dialog_on(origin).is_none() {
            let _ = self.keys().press_enter(origin);
            self.write(|st| st.sessions.note_delivery(sid, text, "Enter again: it was still in its box"));
            if self.wait_active(sid, t0, 3000) {
                return true;
            }
        }
        self.write(|st| {
            st.sessions.set_pending(sid, text, true);
            st.sessions.note_delivery(sid, text, "no word from it yet: Cue keeps looking");
        });
        self.confirm_later(sid.to_string(), origin.clone(), text.to_string(), cmd_before, t0);
        false
    }

    /// Keep looking, off this thread, for the pending message to be taken (`confirm`).
    pub(super) fn confirm_later(&self, sid: String, origin: Origin, text: String, cmd_before: Option<usize>, t0: u64) {
        self.look_later(Watch { sid, origin, text, cmd_before, t0, start: mono_ms(), late: false, enters: 0, last_enter: None, seen_in_box: 0 });
    }

    /// The watch's next look (`confirm`): every 2 s at first, every 10 s once it's late.
    fn look_later(&self, mut w: Watch) {
        w.late = mono_ms().saturating_sub(w.start) >= PENDING_MS;
        let after = if w.late { LATE_EVERY_MS } else { 2000 };
        self.later(after, move |h| h.confirm(w));
    }

    /// One look at a typed message, until something says what became of it. "Taken" is a fact: any witness
    /// proves it, whenever it speaks (`witness`): its prompt hook, its log, a dialog it opened. "Not taken"
    /// is a verdict, and needs something seen: the text still in its box after the wait, twice in a row,
    /// or the agent gone from its pane. Meanwhile the text seen in its box gets Enter once more (the
    /// first one landed while the agent was busy), a couple of times at most.
    /// The screen is read in tmux, iTerm and Terminal.app (focus::screen_of). With nothing seen either
    /// way (another terminal, or no box on the screen), there is no verdict: after `PENDING_MS` the
    /// bubble says Cue hasn't seen it taken, and after `LATE_MS` Cue stops looking.
    /// Its log is read only where it is on this Mac (a machine's is mirrored here, or not read at all).
    /// Undecided, the next look is scheduled (`look_later`).
    fn confirm(&self, mut w: Watch) {
        let late = w.late;
        if !self.read(|st| st.sessions.is_pending(&w.sid, &w.text)) {
            return; // a witness settled it (its hook came), or it was sent again
        }
        if let Some(why) = self.witness(&w.sid, &w.origin, &w.text, w.cmd_before, w.t0) {
            self.write(|st| st.sessions.got_message(&w.sid, &w.text, why));
            return self.changed();
        }
        if let Some(why) = self.box_verdict(&mut w, late) {
            self.write(|st| st.sessions.mark_unsent(&w.sid, &w.text, &why));
            return self.changed();
        }
        if late && self.keys().agent_gone(&w.origin) == Some(true) {
            self.write(|st| st.sessions.mark_unsent(&w.sid, &w.text, "its pane shows a shell prompt, not the agent"));
            return self.changed();
        }
        if mono_ms().saturating_sub(w.start) >= LATE_MS {
            self.write(|st| {
                st.sessions.set_pending(&w.sid, &w.text, false);
                st.sessions.note_delivery(&w.sid, &w.text, "no word from it: Cue stopped looking");
            });
            return self.changed();
        }
        self.look_later(w);
    }

    /// What the input box says this look: the text seen still there twice in a row once it's late is a
    /// verdict (why it wasn't taken); seen there before that, Enter once more (not into a dialog: a bare
    /// Enter there picks whatever is highlighted).
    fn box_verdict(&self, w: &mut Watch, late: bool) -> Option<String> {
        match self.keys().text_in_box(&w.origin, &w.text) {
            Some(true) => {
                w.seen_in_box += 1;
                if late && w.seen_in_box >= 2 {
                    return Some(format!("still in its box after {}s", mono_ms().saturating_sub(w.start) / 1000));
                }
                let enter_due = w.last_enter.is_none_or(|t| mono_ms().saturating_sub(t) >= 3000);
                if w.enters < ENTER_AGAIN && enter_due && self.keys().dialog_on(&w.origin).is_none() {
                    let _ = self.keys().press_enter(&w.origin);
                    self.write(|st| st.sessions.note_delivery(&w.sid, &w.text, "Enter again: it was still in its box"));
                    w.enters += 1;
                    w.last_enter = Some(mono_ms());
                }
            }
            Some(false) => w.seen_in_box = 0,
            None => {}
        }
        None
    }

    /// Who, if anyone, says the agent took `text` since `t0`: its prompt hook (`active_at`), its command
    /// logged as run, its log with the text as your turn, its queue log with the text taken in, or a
    /// dialog the command opened. One look; None when nobody has said so yet.
    fn witness(&self, sid: &str, origin: &Origin, text: &str, cmd_before: Option<usize>, t0: u64) -> Option<&'static str> {
        let hooked = self.read(|st| st.active_at.get(sid).is_some_and(|t| *t >= t0));
        if hooked {
            return Some("its prompt hook");
        }
        let name = text.strip_prefix('/').and_then(|t| t.split_whitespace().next()).unwrap_or("");
        let log = log_here(origin);
        if let (Some(before), Some(log)) = (cmd_before, log) {
            if crate::transcript::command_count(log, name) > before {
                return Some("its log has the command run");
            }
        }
        if let Some(log) = log {
            // In its log as your turn, though no hook said so (its hooks report to another Cue, or one
            // got lost on the way from a machine): taken. Cue starts the turn as its prompt hook would,
            // so the session works, and its reply comes in from the log when the turn ends.
            if crate::transcript::prompt_since(log, text, t0) {
                const SAID: &str = "its log has it as your turn";
                // Settled by the log before the turn is started for it: the "active" below settles what's
                // still open as its prompt hook's word, and the record would credit the hook.
                self.write(|st| st.sessions.got_message(sid, text, SAID));
                self.event(origin.clone(), "active", text.to_string(), vec![], "");
                // A quick turn may be over already (it ended before Cue looked): finish it now, as the
                // Stop hook would have. A longer one is caught when it ends (usage_tick).
                if let Some((_, reply, parts)) = crate::transcript::turn_ended_parts(log).filter(|(at, _, _)| *at + 2_000 >= t0) {
                    self.event(origin.clone(), "stopped", reply, parts, "");
                }
                return Some(SAID);
            }
            // Sent while it worked and taken into the turn: its queue log says so, or the log has the
            // message handed over between two steps (a `queued_command` attachment, not a turn of yours).
            if matches!(crate::transcript::queued_state(log, text), Some(crate::transcript::Queued::Absorbed | crate::transcript::Queued::Taken(_))) {
                return Some("its queue log has it taken");
            }
            if crate::transcript::taken_mid_turn(log, text, t0) {
                return Some("its log has it taken mid-turn");
            }
        }
        if !name.is_empty() {
            if let Some(d) = self.keys().dialog_on(origin) {
                self.terminal_ask_with(origin.clone(), "Waiting in its terminal: dialog open".into(), false, Some(d), false);
                return Some("it opened a dialog");
            }
        }
        None
    }

    /// Launch: whatever Cue was still unsure about when it last ran is asked again. Its log may have the
    /// message by now (then it's taken, verdict or no verdict), and what's still open is watched again.
    pub fn recheck_unsettled(&self) {
        let open = self.read(|st| st.sessions.unsettled());
        for (origin, e) in open {
            let sid = origin.session_id.clone();
            let logged = log_here(&origin).is_some_and(|log| crate::transcript::prompt_since(log, &e.text, e.at_ms) || crate::transcript::taken_mid_turn(log, &e.text, e.at_ms));
            if logged {
                self.write(|st| st.sessions.got_message(&sid, &e.text, "its log, read when Cue started"));
            // Held for its machine: it goes once that answers (out_of_reach.rs), however long that is.
            } else if e.pending && e.step != "connection" {
                self.write(|st| st.sessions.note_delivery(&sid, &e.text, "Cue started: looking again"));
                self.confirm_later(sid, origin, e.text, None, e.at_ms);
            }
        }
        self.changed();
    }

    /// Enter once more, for a typed message the agent hasn't reported taking. Not when Cue can see the
    /// box and the text is gone from it (it was taken; a session without Cue's hooks never reports), and
    /// not into a dialog: a bare Enter there picks whatever is highlighted, "Yes" on a permission prompt.
    /// True when it was pressed.
    pub(super) fn retry_enter(&self, origin: &Origin, text: &str) -> bool {
        // Only when the text is seen still in its box: a blind Enter (a screen Cue can't read) could answer a
        // prompt that came up meanwhile.
        if self.keys().text_in_box(origin, text) != Some(true) || self.keys().dialog_on(origin).is_some() {
            return false;
        }
        self.keys().press_enter(origin).is_ok()
    }

    /// Did what you typed go through? A message: the agent started a turn with it. "/name …" in Claude Code:
    /// that, or its transcript logged the command running (an unknown command like "/reomte" leaves no
    /// trace, so it's caught). A command in an agent Cue can't check: assume it ran.
    pub(super) fn took(&self, session_id: &str, origin: &Origin, text: &str, cmd_before: Option<usize>, t0: u64) -> bool {
        if !text.starts_with('/') {
            // A long paste takes a while to land and submit: Enter again too soon would send what's left of
            // it as a second message.
            return self.wait_active(session_id, t0, (5000 + text.len() as u64 / 2).min(15_000));
        }
        let (Some(before), Some(log)) = (cmd_before, log_here(origin)) else { return true };
        let name = text[1..].split_whitespace().next().unwrap_or("");
        (0..16).any(|_| self.wait_active(session_id, t0, 250) || crate::transcript::command_count(log, name) > before)
    }

    pub(super) fn wait_active(&self, session_id: &str, since: u64, timeout_ms: u64) -> bool {
        crate::clock::within(timeout_ms, 150, || self.read(|st| st.active_at.get(session_id).is_some_and(|t| *t >= since)))
    }
}
