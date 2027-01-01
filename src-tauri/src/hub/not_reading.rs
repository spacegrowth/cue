//! A hosted Claude that stopped reading its input (#1361, fix 1 of docs/reviews/send-reliability-review-2.md): a
//! message of yours handed to it while it's idle isn't taken, and once Cue has seen it idle (no turn, not compacting,
//! not waiting on you) about IDLE_MS, Cue does what Send again does: starts it again, and what it hadn't read goes in
//! once. Never a stopwatch on a session at work: one busy is looked at again later, never closed.
//!
//! Two things set the look off. Its host saying a line to it isn't going in (`HostedEvent::NotReading`): only ever the
//! first line that sticks, since every line after waits behind it in the host with nothing more said, and that first
//! one is often Cue's own (the Desk's summary after a compaction), not a message of yours. And each message of yours
//! handed to it: an idle Claude takes a message in a second or two, so one still not taken IDLE_MS later, with nothing
//! else going on, is one it isn't reading, whatever the host said (a short line goes all in, read or not).
//!
//! Slow isn't stuck (#1468, docs/reviews/lead-delivered-waiting.md; #2039): a healthy Claude can take many seconds to
//! begin (a busy Mac, a slow line, long prompt hooks). So when a message all in its input isn't taken IDLE_MS on, Cue
//! asks it something harmless on that same input. Claude Code answers such a request at once whatever it's doing
//! (starting a turn, compacting, in a long tool call, waiting on a permission: checked on 2.1.358), except while it
//! connects to an MCP server just turned on (`cut_off`), so:
//! - it answers: it reads its input, and is never started again nor sent anything twice. Still not begun on the message
//!   NOT_STARTED_MS after, the message says so, with Send again there: that's yours to choose.
//! - it says nothing for ANSWER_MS with the connection to its host up: it isn't reading, and is started again.
//! - it can't be asked: looked at once more IDLE_MS on, as before there was a question.
//! A message its host hasn't got all in is no slow reader: started again at the first look, as before. Nothing is started
//! again while the connection to its host is down, nor while its own log has the message. Each question, answer and
//! restart is in sends.log (`send_timing::reading`), with what its process was last seen doing.
//!
//! Nor is one still starting (#2162, still_starting.rs: it answers nothing till its start hooks are done), nor anything
//! while this Mac or its machine dozes (slept.rs), nor a session a second time for the same message.

use super::*;

/// How long a session not reading its input is seen idle before Cue starts it again.
pub(super) const IDLE_MS: u64 = 10_000;
/// Asked whether it reads its input, it has this long to answer, the connection up all the while.
const ANSWER_MS: u64 = 20_000;
/// How often its answer is looked for.
const LOOK_MS: u64 = 1_000;
/// It reads its input but hasn't begun on the message this long after: said on the message.
const NOT_STARTED_MS: u64 = 110_000;
/// How far another machine's clock may be from this Mac's, and this Mac's log lines from Cue's own times.
const CLOCKS_APART_MS: u64 = 60_000;
const SAME_CLOCK_MS: u64 = 2_000;
/// Started again for this within this long, it isn't again: one that won't read even fresh is left as it is, its
/// messages saying so (`say_stuck`), so it's never started over and over.
const AGAIN_AFTER_MS: u64 = 5 * 60_000;

impl Hub {
    /// Session `sid`'s host says a line to its agent's input isn't all in: the oldest message of yours on its way says
    /// it isn't reading, and Cue looks again in IDLE_MS.
    pub(super) fn not_reading(&self, sid: &str) {
        // Still starting, it reads nothing yet, whatever its host says: no more than that.
        if self.still_starting(sid) {
            return self.look_for_not_reading(sid);
        }
        crate::send_timing::step(sid, "stuck");
        let changed = self.write(|st| match st.sessions.first_pending(sid) {
            Some(text) => st.sessions.step_to(sid, &text, "not_reading", "not reading: its host says it isn't reading its input"),
            None => false,
        });
        if changed {
            self.changed();
        }
        self.look_for_not_reading(sid);
    }

    /// A message of yours was just handed to session `sid` (#1361): looked at again in IDLE_MS, to see it was taken.
    /// Busy now, it's looked at once more after that, so a turn just ending gets its moment to read it.
    pub(super) fn look_for_not_reading(&self, sid: &str) {
        if !self.reads_messages_at_once(sid) {
            return;
        }
        let (sid, busy) = (sid.to_string(), self.at_work(sid));
        self.later(IDLE_MS, move |h| h.look_if_reading(&sid, busy));
    }

    /// IDLE_MS after a message was handed to it or its host said it isn't reading (or after Cue last looked): a message
    /// of yours still not taken, the session idle at this look and the one before. At work, compacting, waiting on you,
    /// its connection down, or just back from any: looked at again later. Read, ended, or being started (a wake's own
    /// watch has it): nothing to do.
    fn look_if_reading(&self, sid: &str, busy_before: bool) {
        if !self.unread_by_running(sid) {
            return;
        }
        self.say_still_starting(sid);
        let busy = self.at_work(sid) || self.cut_off(sid);
        // One it was asked to drop and hasn't said (#2040): known first, so a restart never hands it over again.
        if busy || busy_before || self.taking_back(sid) {
            return self.look_again(sid, busy);
        }
        // Known to read it already, by another look.
        if self.read(|st| st.left_to_read.get(sid).is_some_and(|m| st.sessions.all_pending_at(sid).first() == Some(m))) {
            return;
        }
        if self.reads_it_slowly(sid) {
            crate::send_timing::reading(sid, "not begun on a message yet, but its log has it: it reads its input, so it's left to it");
            return self.say_if_not_started(sid);
        }
        if self.read(|st| st.sessions.first_pending_in(sid).is_none()) {
            return self.restart_not_reading(sid, "a message isn't all in its input, and it's idle", None);
        }
        self.ask_if_reading(sid);
    }

    fn look_again(&self, sid: &str, busy: bool) {
        let sid = sid.to_string();
        self.later(IDLE_MS, move |h| h.look_if_reading(&sid, busy));
    }

    /// Ask session `sid` on its input whether it reads it; one question at a time.
    fn ask_if_reading(&self, sid: &str) {
        if !self.write(|st| st.reading_asked.insert(sid.to_string())) {
            return self.look_again(sid, false);
        }
        let asked = self.ports.hosted.ask_reading(sid);
        let sid = sid.to_string();
        match asked {
            Ok(answer) => {
                crate::send_timing::reading(&sid, "a message not taken, not in its log, and it idle: asked whether it reads its input");
                self.later(LOOK_MS, move |h| h.wait_for_answer(&sid, answer, 0));
            }
            Err(why) => {
                self.answer_over(&sid);
                if self.cut_off(&sid) {
                    return self.look_again(&sid, true);
                }
                crate::send_timing::reading(&sid, &format!("can't be asked whether it reads its input ({why}): looked at once more"));
                self.later(IDLE_MS, move |h| {
                    if h.unread_by_running(&sid) {
                        h.restart_not_reading(&sid, &format!("idle at two looks, and it can't be asked ({why})"), None);
                    }
                });
            }
        }
    }

    fn answer_over(&self, sid: &str) {
        self.write(|st| st.reading_asked.remove(sid));
    }

    /// Every LOOK_MS until its answer comes, or `waited` reaches ANSWER_MS. Counted from the start again once its
    /// connection is back from being down: its answer may have waited for it.
    fn wait_for_answer(&self, sid: &str, answer: crate::hosted::Answers, waited: u64) {
        use std::sync::mpsc::TryRecvError;
        match answer.try_recv() {
            Ok(_) => return self.it_answered(sid, waited),
            Err(TryRecvError::Disconnected) => {
                self.answer_over(sid);
                crate::send_timing::reading(sid, "ended before answering");
                return;
            }
            Err(TryRecvError::Empty) => {}
        }
        if !self.unread_by_running(sid) && !self.cut_off(sid) {
            return self.answer_over(sid);
        }
        let waited = if self.cut_off(sid) { 0 } else { waited + LOOK_MS };
        if waited < ANSWER_MS {
            let sid = sid.to_string();
            self.later(LOOK_MS, move |h| h.wait_for_answer(&sid, answer, waited));
            return;
        }
        self.answer_over(sid);
        self.restart_not_reading(sid, &format!("no answer in {} s, its connection up", ANSWER_MS / 1000), Some(answer));
    }

    fn it_answered(&self, sid: &str, waited: u64) {
        self.answer_over(sid);
        crate::send_timing::reading(sid, &format!("answered within {} s: it reads its input, so it's left to it", waited / 1000 + 1));
        self.say_if_not_started(sid);
    }

    /// It has your oldest message on its way and reads its input: still not begun on it NOT_STARTED_MS from now, the
    /// message says so. Cue neither starts it again nor sends it again by itself.
    fn say_if_not_started(&self, sid: &str) {
        let Some(message) = self.read(|st| st.sessions.all_pending_at(sid).first().cloned()) else { return };
        self.write(|st| st.left_to_read.insert(sid.to_string(), message.clone()));
        let sid = sid.to_string();
        self.later(NOT_STARTED_MS, move |h| {
            // Read since, or started again (by you) and handed it anew.
            if !h.unread_by_running(&sid) || !h.read(|st| st.left_to_read.get(&sid) == Some(&message) && st.sessions.all_pending_at(&sid).contains(&message)) {
                return;
            }
            let text = message.0;
            if h.at_work(&sid) || h.cut_off(&sid) {
                h.write(|st| st.left_to_read.remove(&sid));
                return h.look_again(&sid, true);
            }
            if h.write(|st| st.sessions.step_to(&sid, &text, "not_started", "not started: the session has it, and hasn't begun on it")) {
                crate::send_timing::reading(&sid, "still hasn't begun on the message it has: said on the message, nothing started again");
                h.changed();
            }
        });
    }

    /// Session `sid` started again with what it hadn't read, for `why`, unless anything says otherwise under its typing
    /// gate: it read the message or began a turn, its connection went, or `answer` came after all.
    pub(crate) fn restart_not_reading(&self, sid: &str, why: &str, answer: Option<crate::hosted::Answers>) {
        let now = crate::clock::now_ms();
        let gate = self.typing_gate(sid);
        let Ok(_typing) = super::send::wait_turn(&gate, true) else { return };
        if !self.unread_by_running(sid) {
            return;
        }
        if self.at_work(sid) || self.cut_off(sid) || self.taking_back(sid) {
            return self.look_again(sid, true);
        }
        if answer.is_some_and(|a| a.try_recv().is_ok()) {
            return self.it_answered(sid, ANSWER_MS);
        }
        if self.reads_it_slowly(sid) {
            return self.say_if_not_started(sid);
        }
        let Some(origin) = self.hosted_origin(sid) else { return };
        crate::send_timing::reading(sid, &format!("what it was doing: {}", self.hosted_for(sid).doing_was(sid)));
        let just_now = |st: &Store| st.not_reading_restarted.get(sid).is_some_and(|at| now.saturating_sub(*at) < AGAIN_AFTER_MS);
        if self.read(|st| just_now(st) || st.started_again_for(sid)) {
            return self.say_stuck(sid, why);
        }
        crate::send_timing::reading(sid, &format!("started again: {why}"));
        crate::send_timing::step(sid, "stuck");
        crate::send_timing::step(sid, "restarted");
        self.write(|st| {
            st.not_reading_restarted.insert(sid.to_string(), now);
            st.note_started_again_for(sid);
        });
        if let Err(e) = self.start_again_with_unread(sid, origin, "Cue started it again: it wasn't reading its input", "It stopped reading your messages, so Cue is starting it again on the same conversation.") {
            crate::send_timing::reading(sid, &format!("couldn't be started again: {e}"));
        }
    }

    /// The connection to what runs it is down, or lines for it wait for one: nothing it says is known. Nor while one of
    /// its MCP servers is being switched: Claude Code answers nothing else until that's done (mcp.rs, #2070). Nor while
    /// its process is still starting, or this Mac or its machine has only just woken, perhaps to sleep again (#2162).
    fn cut_off(&self, sid: &str) -> bool {
        let hosted = self.hosted_for(sid);
        let machine = self.hosted_origin(sid).map(|o| o.machine).unwrap_or_default();
        let now = crate::clock::now_ms();
        !hosted.connected(sid) || hosted.holding(sid) || self.still_starting(sid) || self.read(|st| st.mcp.changing.contains_key(sid)) || crate::slept::dozing("", now) || (!machine.is_empty() && crate::slept::dozing(&machine, now))
    }

    /// Session `sid`, closed: each message of yours on its way that its own log says it read (it began a turn with it,
    /// or took it in mid-turn) is settled as read, so it doesn't go to the next process too (#2039). One only in its
    /// queue went with the process, unread by any turn: that one goes again.
    pub(super) fn settle_what_its_log_read(&self, sid: &str) {
        use crate::transcript::Queued;
        let read: Vec<String> = self.pending_in_log(sid).into_iter().filter(|(_, q)| matches!(q, Queued::Taken(_) | Queued::Absorbed)).map(|(t, _)| t).collect();
        for t in read {
            crate::send_timing::reading(sid, "its log shows it read a message still on its way: not sent again");
            self.write(|st| st.sessions.got_message(sid, &t, "its log shows it read it"));
        }
    }

    /// The messages of yours on their way that session `sid`'s own log (on this Mac, or mirrored here) has, and how far
    /// each got there.
    fn pending_in_log(&self, sid: &str) -> Vec<(String, crate::transcript::Queued)> {
        let Some(origin) = self.hosted_origin(sid) else { return vec![] };
        let Some(log) = super::send::log_here(&origin) else { return vec![] };
        let apart = if origin.machine.is_empty() { SAME_CLOCK_MS } else { CLOCKS_APART_MS };
        self.read(|st| st.sessions.all_pending_at(sid)).into_iter().filter_map(|(t, at)| crate::transcript::queued_since(log, &t, at.saturating_sub(apart)).map(|q| (t, q))).collect()
    }

    /// Whether session `sid` runs and hasn't taken a message of yours. One being started that doesn't say when it's up
    /// isn't looked at (a long chat can take a while to load, #1345); one that says is, from then on (#2162).
    fn unread_by_running(&self, sid: &str) -> bool {
        let hosted = self.hosted_for(sid);
        let says = hosted.up(sid) != crate::hosted::Up::Unknown;
        hosted.running(sid) && self.read(|st| (says || !st.hosted_waking.contains_key(sid)) && st.sessions.has_unread(sid))
    }

    /// Whether session `sid`'s own log (on this Mac, or mirrored here) has a message of yours it hasn't been seen to
    /// take: Claude Code writes `enqueue` as it reads one from its input, before its turn starts (#1468). It is
    /// reading its input, however slowly.
    fn reads_it_slowly(&self, sid: &str) -> bool {
        !self.pending_in_log(sid).is_empty()
    }

    /// Whether `sid` is a Claude its host runs: one that says at once when it reads a message (its turn starts), with
    /// an inbox there (#1345), the one a host's "isn't reading" comes from. Codex and Pi say they read their own ways,
    /// and aren't looked at.
    fn reads_messages_at_once(&self, sid: &str) -> bool {
        self.ports.hosted.keeps_inbox(sid) && self.hosted_origin(sid).is_some_and(|o| o.harness.is_empty() || o.harness == "claude")
    }

    /// Whether session `sid` is doing something: a turn (as Cue shows it, or as its agent says), waiting on your answer,
    /// or compacting. One only waiting for its connection (#2126) has no turn under way, and is looked at as an idle one.
    pub(super) fn at_work(&self, sid: &str) -> bool {
        self.read(|st| st.sessions.mid_turn(sid) || st.sessions.state(sid).as_deref() == Some("deciding") || st.sessions.compacting_since(sid) > 0)
            || self.hosted_for(sid).in_turn(sid)
    }
}
