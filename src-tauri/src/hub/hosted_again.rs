//! A hosted session stopped or started again on what it hadn't read (#1343, #1345, #1361, #1373): Stop, Send again,
//! a restart that sends its unread messages again, and closing its agent. Moved out of hub/hosted.rs as it was.

use super::*;

impl Hub {
    /// Stop on a message session `sid` hasn't read (#1343): its process is closed, by you, and what it hadn't taken
    /// is marked not sent, each with Send again (which starts it afresh). Nothing unread: nothing to do (Err says so).
    pub(crate) fn stop_slow(&self, sid: &str) -> Result<(), String> {
        if !self.read(|st| st.sessions.has_unread(sid)) {
            return Err("it has already read it".into());
        }
        let gate = self.typing_gate(sid);
        let _typing = super::send::wait_turn(&gate, true)?;
        self.close_agent(sid);
        // Nothing of it left waiting in its host's inbox for a later start.
        self.ports.hosted.took(sid, None);
        self.write(|st| {
            st.hosted_waking.remove(sid);
            st.sessions.set_pid(sid, None);
            st.sessions.process_ended(sid, crate::clock::now_ms());
            st.sessions.unsend_pending(sid, "you stopped it before it read this");
            st.sessions.set_queued(sid, None);
        });
        crate::send_timing::ended(sid, "you stopped it before it read this");
        self.changed();
        Ok(())
    }

    /// Session `sid`'s agent closed in its host (its inbox with it). What the host still held that wasn't all in its
    /// input never reached it (#1373): each such message of yours Cue isn't settling itself (one still on its way
    /// here, which the caller sends again or says didn't go) says it didn't go, with Send again. That covers one Cue
    /// took for read too early and one from before Cue last started, which it no longer counts as on its way.
    pub(crate) fn close_agent(&self, sid: &str) {
        self.settle_take_backs(sid);
        let dropped = self.hosted_for(sid).close_dropping(sid);
        self.stop_log_copy(sid);
        let lost: Vec<String> = self.read(|st| dropped.into_iter().filter(|t| !st.sessions.is_pending(sid, t)).collect());
        if lost.is_empty() {
            return;
        }
        let marked = self.write(|st| lost.iter().filter(|t| st.sessions.mark_dropped(sid, t, "it was closed before this went in")).count());
        eprintln!("cue: hosted session {sid}: closed with {} message(s) of yours its host still held, not in yet: {marked} now say they didn't go", lost.len());
        self.changed();
    }

    /// Session `sid`'s agent on a machine closed or gone: its log's copy here (machines/log_mirror.rs) stops, and with
    /// it the ssh connection and `tail` it kept on the machine, which ran on until Cue quit. A terminal session's stops
    /// on its end hook (machines/hooks/events.rs). Started again on the same conversation (a wake, a restart, a resume),
    /// its copy goes on from where it ended (hosted.rs `started_transcript`). Nothing for a session on this Mac.
    pub(crate) fn stop_log_copy(&self, sid: &str) {
        let Some(o) = self.hosted_origin(sid).filter(|o| !o.machine.is_empty()) else { return };
        let Some(m) = crate::machines::get(&o.machine) else { return };
        crate::machines::log_mirror::stop_copy(&m, &o.transcript_path);
    }

    /// Send again on a message session `sid` hasn't read (#1343): its process is closed (its host's inbox with it) and
    /// started again on its conversation, and what it hadn't taken goes to the new one, in order, once each, still on
    /// its way (the same bubbles). Only when you ask. Err: it had read it, or wouldn't start.
    pub(crate) fn send_slow_again(&self, sid: &str) -> Result<(), String> {
        if !self.read(|st| st.sessions.has_unread(sid)) {
            return Err("it has already read it".into());
        }
        let gate = self.typing_gate(sid);
        let _typing = super::send::wait_turn(&gate, true)?;
        let origin = self.hosted_origin(sid).ok_or("that session is gone")?;
        eprintln!("cue: hosted session {sid}: Send again on a message it was slow to take: starting it again");
        self.start_again_with_unread(sid, origin, "Send again: Cue started it again", "You pressed Send again, so Cue is starting it again on the same conversation.")
    }

    /// Messages of yours (`unread`, oldest first) session `sid` hadn't read when Cue ended its agent and started it
    /// again (⋯ → Restart session parks and resumes it, #1361): its host let them go with the agent, so each is handed
    /// to the new one, in order, once, still on its way (the same bubbles). Under its typing gate, so a message sent
    /// meanwhile goes after them. One its host refuses says it didn't go, with Send again.
    pub(crate) fn send_unread_again(&self, sid: &str, unread: &[String]) {
        if unread.is_empty() {
            return;
        }
        let gate = self.typing_gate(sid);
        let Ok(_typing) = super::send::wait_turn(&gate, true) else { return };
        eprintln!("cue: hosted session {sid}: started again with {} message(s) it hadn't read: sent again, in order", unread.len());
        self.write(|st| st.sessions.step_all(sid, "starting", "Cue started it again: what it hadn't read goes again"));
        for t in unread {
            let sent = self.hosted_for(sid).send(sid, t);
            self.write(|st| match &sent {
                Ok(()) => {
                    st.sessions.step_to(sid, t, "received", "received: handed over again, once started again");
                }
                Err(e) => st.sessions.mark_unsent(sid, t, e),
            });
        }
        self.changed();
        self.look_for_not_reading(sid);
    }

    /// Session `sid`'s process closed (its host's inbox with it) and started again on its conversation, what it hadn't
    /// taken going to the new one, in order, once each, still on its way (the same bubbles); `what`: why, for their
    /// records; `why`: the same for you, on its pane's cover and its "Started again" line (cue_restart.rs, #1465).
    /// Under its typing gate (the caller holds it). Send again (#1343) and a session that stopped reading its input
    /// (#1361). Err: it wouldn't start.
    pub(super) fn start_again_with_unread(&self, sid: &str, origin: Origin, what: &str, why: &str) -> Result<(), String> {
        self.cue_restart_begin(sid, why);
        self.close_agent(sid);
        self.restart_step(sid, "start");
        // Cue sends them again itself: none left in its host's inbox to go a second time.
        self.ports.hosted.took(sid, None);
        self.settle_what_its_log_read(sid);
        let pending = self.write(|st| {
            st.hosted_waking.remove(sid);
            st.left_to_read.remove(sid);
            st.sessions.set_pid(sid, None);
            st.sessions.process_ended(sid, crate::clock::now_ms());
            st.sessions.step_all(sid, "starting", what);
            st.sessions.all_pending(sid)
        });
        crate::send_timing::step(sid, "starting");
        self.changed();
        let woke = match self.wake_hosted(&Origin { agent_pid: None, ..origin }) {
            Ok(w) => w,
            Err(e) => {
                self.write(|st| {
                    st.sessions.no_wake_pending(sid, &format!("it didn't wake: {e}"));
                    st.sessions.set_queued(sid, None);
                });
                crate::send_timing::ended(sid, &format!("didn't wake: {e}"));
                self.restart_end(sid, Some(&e));
                self.changed();
                // Its Desk item's lead hears it (feed.rs holder_gone), off this send's typing gate.
                self.later(0, |h| h.desk_feed_watch());
                return Err(e);
            }
        };
        for t in &pending {
            let sent = self.hosted_for(sid).send(sid, t);
            self.write(|st| match &sent {
                // Still Starting it (#1468): its new process reads it once it's up.
                Ok(()) => st.sessions.note_delivery(sid, t, "received: handed over, to read once it's started again"),
                Err(e) => st.sessions.mark_unsent(sid, t, e),
            });
        }
        if let (Some(pid), false) = (woke, pending.is_empty()) {
            self.write(|st| {
                st.hosted_waking.insert(sid.to_string(), pid);
                st.hosted_started_again.insert(sid.to_string(), pid);
            });
        }
        self.cue_restart_loading(sid);
        self.changed();
        Ok(())
    }

    /// Session `sid`'s agent exited before reading what was sent to it, which waits in its host's inbox (#1345): started
    /// again on its conversation, it gets those messages again from the host, in order, once each. Under its typing
    /// gate, so a message of yours sent meanwhile goes after them. Read meanwhile, or started already (a message of
    /// yours did that, and it has them): nothing to do. Its agent ending again before reading them says it didn't wake.
    /// `unread`: what Cue hands it itself, its host's inbox let go (take_back.rs `unread_without_host`).
    pub(crate) fn restart_for_kept(&self, sid: &str, unread: &[Exchange]) {
        let gate = self.typing_gate(sid);
        let Ok(_typing) = super::send::wait_turn(&gate, true) else { return };
        let Some(origin) = self.hosted_origin(sid) else { return };
        if !self.read(|st| st.sessions.has_unread(sid)) {
            return;
        }
        eprintln!("cue: hosted session {sid}: its agent exited before reading what it was sent: started again with it");
        // Already running again (a message of yours started it): nothing to cover.
        if !self.hosted_for(sid).running(sid) {
            self.cue_restart_begin(sid, "Claude Code closed before it read your message, so Cue is starting it again on the same conversation.");
            self.restart_step(sid, "start");
        }
        match self.wake_hosted(&Origin { agent_pid: None, ..origin.clone() }) {
            Ok(woke) => {
                self.hand_unread(&origin, unread);
                if let Some(pid) = woke {
                    self.write(|st| {
                        st.hosted_waking.insert(sid.to_string(), pid);
                        st.hosted_started_again.insert(sid.to_string(), pid);
                    });
                }
                self.cue_restart_loading(sid);
            }
            Err(e) => {
                self.restart_end(sid, Some(&e));
                self.write(|st| {
                    st.sessions.no_wake_pending(sid, &format!("it didn't wake: {e}"));
                    st.sessions.set_queued(sid, None);
                });
                crate::send_timing::ended(sid, &format!("didn't wake: {e}"));
                self.ports.hosted.took(sid, None);
                self.later(0, |h| h.desk_feed_watch());
            }
        }
        self.changed();
    }
}
