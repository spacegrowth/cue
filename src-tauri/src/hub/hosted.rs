//! Sessions Cue hosts (docs/dev/cue-hosted-sessions.md): Claude Code started by Cue with no terminal. What one
//! reports comes in through the doors a hook's message uses (an ask, a turn started, a turn ended), so cards,
//! turns, Insights and the window treat it as any session; what you send it, answer it and Stop go to it
//! directly through the `Hosted` port instead of being typed.
//!
//! A hosted session records a process only while one runs (`agent_pid`): Cue quitting, or Claude exiting,
//! leaves it paused, with its conversation, and your next message starts it again (`--resume`).

use super::*;
use crate::hosted::{Agent, Answer as Given, Ask, AskKind, HostedEvent, InputAction, Program, Report, Spec, Start};
use std::sync::Weak;

pub(crate) use super::hosted_fork::{fork_entry, fork_source, forget_fork, note_fork};
use super::hosted_fork::written_as;
// What it starts with (hosted_start.rs), where callers have always found it.
pub use super::hosted_start::HostedStart;

impl Hub {
    /// The hosted port, once the sessions an earlier Cue left running are picked up (picking_up.rs).
    pub(crate) fn hosted(&self) -> &dyn crate::hosted::Hosted {
        self.picking_up.wait();
        &*self.ports.hosted
    }

    /// The hosted port for session `sid`, once that session is picked up at launch: not every other one too (#1109).
    pub(crate) fn hosted_for(&self, sid: &str) -> &dyn crate::hosted::Hosted {
        self.picking_up.wait_for(sid);
        &*self.ports.hosted
    }

    /// Whether `e` is part of the turn a hosted Claude reports for Cue's `/rename` (its start, its one line, its end),
    /// which isn't shown: the rename is no work of its own. Anything else (a step, a question) means it isn't.
    fn renaming_turn(&self, sid: &str, e: &HostedEvent) -> bool {
        let Some(until) = self.read(|st| st.hosted_renaming.get(sid).copied()) else { return false };
        let ours = now_ms() < until;
        match e {
            HostedEvent::TurnStarted | HostedEvent::Said { agent: None, .. } if ours => true,
            HostedEvent::TurnEnded { .. } if ours => {
                self.write(|st| st.hosted_renaming.remove(sid));
                true
            }
            HostedEvent::TurnStarted | HostedEvent::Said { agent: None, .. } | HostedEvent::TurnEnded { .. } => {
                self.write(|st| st.hosted_renaming.remove(sid));
                false
            }
            _ => false,
        }
    }

    /// Start (`Start::New`) or resume a hosted session's Claude: `origin` with the process it now runs as.
    pub(crate) fn run_hosted(&self, origin: &Origin, start: Start, with: &HostedStart) -> Result<Origin, String> {
        let agent = Agent::named(&origin.harness).ok_or("Cue can only host Claude Code, Pi and Codex")?;
        // A message it was sending when its last process went (its call never came back): it didn't go.
        self.peer_sends_stopped(&origin.session_id);
        let desk_skills = self.desk_skills_dir(agent, origin);
        let skill = self.hosted_skill(origin, desk_skills.is_some());
        let args = self.hosted_args(agent, origin, with, &skill, desk_skills.as_deref());
        let model = crate::config::load()["codex_models"][&origin.session_id].as_str()
            .filter(|_| agent == Agent::Codex).map(str::to_string).or_else(|| with.model.clone());
        // A resume waits only for that session's pickup at launch (#1109); a new one for the whole pickup, as before.
        let port = match &start {
            Start::Resume(id) => self.hosted_for(id),
            _ => self.hosted(),
        };
        let permissions = super::pi_commands::kept_permissions(agent, &origin.session_id, &with.permissions);
        let spec = Spec { agent, cwd: origin.cwd.clone().into(), start, permissions, model, args, program: Program::Agent, machine: origin.machine.clone() };
        let base = self.session_cost(&origin.session_id).unwrap_or(0.0);
        // A brand-new Codex has no id of its own until its thread/start answers: its hook reads it from a marker
        // (hosted/mod.rs), waiting until then, so its first command isn't taken for a terminal session's (#1713). On
        // a machine too: its hook's events are read here (machines/hooks/events.rs `hosted_there`).
        let new_codex = match &spec.start {
            Start::New(picked) if agent == Agent::Codex => Some(picked.clone()),
            _ => None,
        };
        if let Some(picked) = &new_codex {
            crate::hosted::mark_codex_new(picked, "");
        }
        let started: crate::hosted::Started = match port.start(&spec, self.hosted_report(origin.clone(), base)) {
            Ok(s) => s,
            Err(e) => {
                if let Some(picked) = &new_codex {
                    crate::hosted::unmark_codex_new(picked);
                }
                return Err(e);
            }
        };
        if let Some(picked) = &new_codex {
            crate::hosted::mark_codex_new(picked, &started.session_id);
        }
        // A new Codex is known by the id Codex picked: its mode kept under that one too, for its wakes.
        if started.session_id != origin.session_id && !spec.permissions.is_empty() {
            super::pi_commands::kept_permissions(agent, &started.session_id, &spec.permissions);
        }
        crate::desk::lead_skills::mark(&origin.session_id, desk_skills.is_some());
        crate::desk::lead_skills::mark(&started.session_id, desk_skills.is_some());
        let transcript_path = started_transcript(origin, started.transcript);
        // A hosted Codex renamed while it rested gets the name now its conversation is open (renames.rs).
        if agent == Agent::Codex {
            let sid = started.session_id.clone();
            self.later(0, move |me| me.deliver_codex_name(&sid));
        }
        Ok(Origin { agent_pid: Some(started.pid), hosted: true, session_id: started.session_id, transcript_path, ..origin.clone() })
    }

    /// `origin`'s conversation resumed hosted: on the model its log says it last used, with its MCP selection.
    /// The origin it now runs as. One whose conversation was never written (Claude writes it with the first message
    /// it takes) starts new under the same id: Claude can't resume what isn't there ("No conversation found").
    pub(crate) fn resume_hosted_as(&self, origin: &Origin) -> Result<Origin, String> {
        let sid = origin.session_id.as_str();
        // Pi and Codex pick their conversation up by its id (Pi starts it under that id if it was never written),
        // each on the model it last used. A Pi is told that model (one that never wrote a reply would otherwise get
        // whatever Pi picks, which can be a Claude model: #1680), else the one a new Pi starts on (`start_model`).
        if origin.harness != "claude" {
            let model = (origin.harness == "pi").then(|| crate::hosted::pi_models::from_log(&origin.transcript_path).or_else(|| crate::hosted::pi_models::start_model(&origin.machine).ok())).flatten();
            return self.run_hosted(origin, Start::Resume(sid.to_string()), &HostedStart { model, ..HostedStart::default() });
        }
        let log = if origin.transcript_path.is_empty() { crate::live::claude_transcript_path(&origin.cwd, sid) } else { origin.transcript_path.clone().into() };
        let written = if origin.machine.is_empty() { log.is_file() } else { written_on_machine(origin) };
        let start = if written { Start::Resume(sid.to_string()) } else { Start::New(sid.to_string()) };
        // A Desk's session on its Desk's model (#1226), else on the one its log says: never Claude Code's own default
        // on the machine it runs on. A log on a machine is read only from Cue's copy of it here.
        let mut args = match self.desk_session_model(sid) {
            Some(m) => vec!["--model".to_string(), m],
            None => crate::terminal::focus::model_args(&origin.transcript_path, &origin.machine),
        };
        args.extend(crate::logs::mcp::selection_flags(sid));
        // A fork whose own conversation isn't written yet starts as that fork again, named again, so it isn't empty.
        // On a machine that can't be asked, it counts as not written: forked again, its entry kept.
        let fork = fork_entry(sid);
        let fork_written = fork.is_some() && (origin.machine.is_empty() && written || !origin.machine.is_empty() && written_on_machine_known(origin) == Some(true));
        let start = if fork.is_some() && !fork_written { Start::New(sid.to_string()) } else { start };
        match fork {
            Some(f) if !fork_written => args.extend(["--resume".to_string(), fork_source(origin, f.from), "--fork-session".to_string(), "-n".to_string(), f.name]),
            Some(_) => forget_fork(sid),
            None => {}
        }
        // SHORTCUT: resumed in Claude's own default permission mode, not the one + New picked (it isn't kept), so a
        // session started on Auto asks more after a resume, never less. Keep the mode with the session (its record
        // or Origin) and pass it here when the trial says it matters.
        self.run_hosted(origin, start, &HostedStart { args, ..HostedStart::default() })
    }

    /// Your message to a hosted session. Noted in its chat as on its way before it goes (Claude can take it within
    /// milliseconds), handed over (the session started again first if it's paused), then settled by Claude itself:
    /// taken (`Taken`), or not sent if it couldn't be handed over or Claude exits first. Never waits on Claude.
    /// `busy`: it's mid-turn, so it's queued until Claude reads it at its next step.
    /// Under the session's typing gate, as `send_saved`: a message sent to it meanwhile (a reply, the box) waits
    /// until this one is handed over. Never called with the gate held (the gate's callers go by
    /// `send_to_hosted_held`).
    pub(crate) fn send_to_hosted(&self, sid: &str, typed: &str, saved: &[crate::uploads::Saved], busy: bool) -> Result<String, String> {
        // One message at a time into a session: another being sent to it goes first (see Hub::typing).
        let gate = self.typing_gate(sid);
        let _typing = super::send::wait_turn(&gate, true)?;
        self.send_to_hosted_held(sid, typed, saved, busy, None)
    }

    /// Cue's own words of kind `kind` to a hosted session, handed over as `send_to_hosted` does (queued to the agent
    /// when `busy`, never kept in Cue): known as Cue's first, so its chat never shows them as yours (#837).
    pub(crate) fn tell_hosted(&self, sid: &str, text: &str, busy: bool, kind: crate::sessions::Kind) -> Result<String, String> {
        self.cue_says(text, kind);
        self.send_to_hosted(sid, text, &[], busy)
    }

    /// Your message `text` to hosted session `sid` in its chat, on its way (queued when `busy`; the kept message `held`'s
    /// copy taking its place in the same write, #422). To Claude Code it goes under an id of its own, returned: queued
    /// mid-turn, Edit and Cancel take it back by it (#2023).
    fn note_handing(&self, sid: &str, text: &str, saved: &[crate::uploads::Saved], busy: bool, held: Option<&crate::model::Exchange>) -> Option<String> {
        let paths: Vec<String> = saved.iter().map(|s| s.path.clone()).collect();
        let mark = self.hosted_origin(sid).filter(|o| o.harness == "claude").map(|_| crate::focus::new_session_id());
        self.write(|st| {
            let t0 = now_ms();
            st.sessions.note_yours_sent(sid, text, &paths, t0, crate::config::context_keep());
            if let Some(h) = held {
                st.sessions.kept_went(sid, t0, h);
                // A Desk lead's changes in it: heard by the turn it starts (desk/hub/lead/feed.rs).
                crate::desk::hub::lead::feed::kept_went(st, sid, &h.text);
            }
            st.sessions.set_pending(sid, text, true);
            if busy {
                super::send::queue_typed(st, sid, text, paths);
            }
            if let Some(id) = &mark {
                st.sessions.mark_id(sid, text, id);
            }
        });
        self.changed();
        mark
    }

    /// The same, for the kept message `held` (send_held): its copy takes its place in the same write (#422).
    pub(crate) fn send_to_hosted_held(&self, sid: &str, typed: &str, saved: &[crate::uploads::Saved], busy: bool, held: Option<&crate::model::Exchange>) -> Result<String, String> {
        let text = typed.trim();
        // One of its agent's own commands (/config, /login): a terminal opens it, or it's refused; the session never
        // gets it (terminal_only.rs).
        if let Some(done) = self.run_own_command(sid, text) {
            return done;
        }
        let mark = self.note_handing(sid, text, saved, busy, held);
        // A wake that failed (its agent wouldn't start again) is the session not waking, not the message refused.
        let mut wake_failed = false;
        let (mut woke, mut mid_turn) = (None, false);
        let handed = self.hosted_origin(sid).ok_or_else(|| "that session is gone".to_string()).and_then(|o| {
            // Resting: its bubble says Cue is starting it.
            if !self.hosted_for(sid).running(sid) && self.write(|st| st.sessions.step_to(sid, text, "starting", "starting it: it was resting")) {
                crate::send_timing::step(sid, "starting");
                self.changed();
            }
            woke = self.wake_hosted(&o).inspect_err(|_| wake_failed = true)?;
            // Its agent says it's mid-turn (a turn Cue's message started may show nothing yet): read at its next step.
            mid_turn = woke.is_none() && self.hosted_for(sid).in_turn(sid);
            // On a machine, its images copied there first, so the paths in the message open there.
            let there = crate::uploads::on_machine(&o.machine, saved, &|_, _| {})?;
            // Cancelled while it started its session or copied its pictures (#1790): never handed over.
            self.not_cancelled(sid, text)?;
            self.hand_hosted(&o, &crate::uploads::with_paths(typed, &there), saved, mark.as_deref())
        });
        if handed.is_ok() {
            crate::send_timing::step(sid, "handed");
        }
        if self.dropped_if_cancelled(sid, text, &handed) {
            return Err(super::cancel_send::CANCELLED.into());
        }
        self.handed_over(sid, text, &handed, woke, wake_failed);
        // Handed to it mid-turn: queued (#1345).
        if handed.is_ok() && (busy || mid_turn) && self.write(|st| st.sessions.step_to(sid, text, "queued", "queued: it's mid-turn, and reads this at its next step")) {
            crate::send_timing::step(sid, "queued");
            self.changed();
        }
        // Cue's notices held while it rested go after this one, read once it has read this (#1344).
        if handed.is_ok() {
            self.notices_after(sid);
            // Not taken while it's idle, it isn't reading: started again by itself (#1361, not_reading.rs).
            self.look_for_not_reading(sid);
        }
        handed.map(|()| if busy { "queued: it reads this at its next step".into() } else { "sent".into() })
    }

    /// Another session's message to hosted session `sid`, which was resting when that session's SendMessage looked
    /// for it (peer_sends.rs): started again and handed `body` the way Claude Code hands one over, from `from_name`
    /// (the name the sender's Claude goes by, so a SendMessage back reaches it). Its chat shows it from `sender`, never
    /// as yours. Under its typing gate, as any message to it: the process it is waking as (started again for this, or
    /// for an earlier one it hasn't taken yet), if it is. Err says why it didn't go, and whether it was the wake.
    pub(crate) fn hand_peer_to_hosted(&self, sid: &str, sender: &crate::sessions::peers::Sender, from_name: &str, send_id: &str, body: &str) -> Result<Option<i32>, (bool, String)> {
        let gate = self.typing_gate(sid);
        // Another session's message waits behind yours (#1344).
        let _typing = super::send::wait_turn(&gate, false).map_err(|e| (false, e))?;
        let o = self.hosted_origin(sid).ok_or((false, "that session is gone".to_string()))?;
        let woke = self.wake_hosted(&o).map_err(|e| (true, e))?;
        // Started again for this, or still waking from a start for another message: until it takes one, it isn't put
        // back to rest (rest.rs), and it ending first means this didn't go (`hosted_exited`); a slow one is waited for. Each message noted, before it's sent, so a quick take or exit finds it.
        let w = super::peer_sends::PeerWake { pid: 0, from: sender.sid.clone(), id: send_id.to_string(), text: body.trim().to_string() };
        let waking = self.write(|st| {
            if let Some(pid) = woke {
                st.hosted_waking.insert(sid.to_string(), pid);
            }
            let pid = woke.or_else(|| st.hosted_waking.get(sid).copied())?;
            st.peer_waking.entry(sid.to_string()).or_default().push(super::peer_sends::PeerWake { pid, ..w.clone() });
            Some(pid)
        });
        let message = peer_words(from_name, body);
        let handed = self.hosted_for(sid).send(sid, &message);
        if handed.is_ok() {
            self.notices_after(sid);
        }
        let keep = crate::config::context_keep();
        self.write(|st| match &handed {
            Ok(()) => st.sessions.note_peer_from(sid, sender, body, keep),
            Err(_) => {
                // Only this message's record goes; the wake's mark stays while another message still waits on it.
                let left = st.peer_waking.get_mut(sid).map(|list| {
                    list.retain(|p| !(p.from == w.from && p.id == w.id));
                    list.len()
                });
                if left == Some(0) {
                    st.peer_waking.remove(sid);
                }
                let others = waking.is_some_and(|pid| st.peer_waking.get(sid).is_some_and(|l| l.iter().any(|p| p.pid == pid)));
                if !others && woke.is_some_and(|pid| st.hosted_waking.get(sid) == Some(&pid)) {
                    st.hosted_waking.remove(sid);
                }
            }
        });
        self.changed();
        handed.map(|()| waking).map_err(|e| (false, e))
    }

    /// How the hand-over of `text` to session `sid` went, in its chat: received (`woke`: started again for it, as
    /// that process; its agent then says delivered and read as each happens, #1345), not woken for (`wake_failed`: its
    /// agent wouldn't start again, #857), or not sent. No stopwatch: however long it takes, Cue waits and closes nothing.
    fn handed_over(&self, sid: &str, text: &str, handed: &Result<(), String>, woke: Option<i32>, wake_failed: bool) {
        let (step, what) = self.handed_step(sid, woke);
        match handed {
            Ok(()) => crate::send_timing::step(sid, step),
            Err(e) if wake_failed => crate::send_timing::ended(sid, &format!("didn't wake: {e}")),
            Err(e) => crate::send_timing::ended_one(sid, &format!("not sent: {e}")),
        }
        self.write(|st| match handed {
            Ok(()) => {
                if !st.sessions.step_to(sid, text, step, what) {
                    st.sessions.note_delivery(sid, text, what);
                }
            }
            Err(e) if wake_failed => {
                st.sessions.set_pending(sid, text, true);
                st.sessions.no_wake_pending(sid, &format!("it didn't wake: {e}"));
                st.sessions.set_queued(sid, None);
            }
            Err(e) => {
                st.sessions.mark_unsent(sid, text, e);
                st.sessions.set_queued(sid, None);
            }
        });
        self.changed();
        // Started again for this: marked as waking, so its ending before it reads anything says it didn't wake.
        if let (Ok(()), Some(pid)) = (handed, woke) {
            self.write(|st| st.hosted_waking.insert(sid.to_string(), pid));
        }
        // Its Desk item's lead hears it (feed.rs holder_gone), off this send's typing gate.
        if wake_failed {
            self.later(0, |h| h.desk_feed_watch());
        }
    }

    /// A paused hosted session started again on its conversation, with the model it last used and its MCP
    /// selection, before a message goes to it: the process it now runs as. Nothing to do for one that runs (None).
    /// Only a few start at once (quiet.rs `start_slot`); meanwhile messages behind this one wait on, not failing.
    pub(crate) fn wake_hosted(&self, origin: &Origin) -> Result<Option<i32>, String> {
        let sid = origin.session_id.as_str();
        if self.hosted_for(sid).running(sid) {
            return Ok(None);
        }
        let gate = self.typing_gate(sid);
        let _starting = gate.starting();
        self.start_slot(sid);
        let woken = self.resume_hosted_as(origin).inspect_err(|_| self.start_slot_free(sid))?;
        // A new process: teammates of the one before ended with it, however that one went.
        self.write(|st| {
            st.sessions.set_pid(sid, woken.agent_pid);
            st.sessions.process_ended(sid, crate::clock::now_ms());
        });
        self.changed();
        // A Pi renamed while paused gets its name now it runs, before your message's reply (pi_commands.rs).
        if origin.harness == "pi" {
            self.deliver_deferred_rename(sid);
        }
        Ok(woken.agent_pid)
    }

    /// Hosted sessions an earlier Cue left running under cue-host, picked up (at launch): each gets its process
    /// back and, mid-turn, shows as working again; what it said while Cue was away comes in as it would have, and
    /// an ask it still waits on is a card again.
    pub(crate) fn reattach_hosted(&self) {
        let (mut hosted, leads): (Vec<Origin>, std::collections::HashSet<String>) = self.read(|st| {
            let hosted = st.sessions.all().into_iter().map(|s| s.origin).filter(|o| o.hosted).collect();
            (hosted, st.desk.lead.values().map(|l| l.sid.clone()).collect())
        });
        // The Desk leads first, then this Mac's, then the machines' (a round trip away): a message waits only for its
        // own session's pickup (#1109), and these are the ones written to first after a restart.
        hosted.sort_by_key(|o| (!leads.contains(&o.session_id), !o.machine.is_empty()));
        // Markers of brand-new Codexes an earlier Cue started (#1713): kept only for one still running its first
        // process under cue-host, which its hook still reads; the rest cleared.
        let mut still_running: Vec<String> = vec![];
        // Each one's mode from + New (pi_commands.rs `kept_permissions`): your settings read once for them all.
        let config = crate::config::load();
        for o in hosted {
            // However this one goes, what waits on it goes after (picking_up.rs).
            let _picked = super::picking_up::Picked(&self.picking_up, &o.session_id);
            let Some(agent) = Agent::named(&o.harness) else { continue };
            let permissions = super::pi_commands::kept_permissions_in(&config, agent, &o.session_id);
            let spec = Spec { agent, cwd: o.cwd.clone().into(), start: Start::Resume(o.session_id.clone()), permissions, model: None, args: vec![], program: Program::Agent, machine: o.machine.clone() };
            // Costs aren't kept across restarts: this run's count from zero, as a resumed one's does.
            let Some(back) = self.ports.hosted.reattach(&spec, self.hosted_report(o.clone(), 0.0)) else { continue };
            // Its process noted first: what it reports next (an ask again, what it said meanwhile) finds it.
            if let Some(started) = &back.started {
                still_running.push(o.session_id.clone());
                self.write(|st| st.sessions.set_pid(&o.session_id, Some(started.pid)));
                if started.in_turn {
                    self.mark_state(&Origin { agent_pid: Some(started.pid), ..o.clone() }, "working");
                }
            }
            (back.go)();
        }
        // Only those an earlier Cue left: a Codex started since (this runs on its own thread) keeps its marker.
        crate::hosted::clear_codex_new_markers(&still_running, self.started);
        self.ports.hosted.settled();
        self.changed();
    }

    /// The session's origin when Cue hosts it.
    pub(crate) fn hosted_origin(&self, session_id: &str) -> Option<Origin> {
        self.read(|st| st.sessions.origin(session_id)).filter(|o| o.hosted)
    }

    /// What a session reports, into the hub, for as long as the hub is there. `base`: what the session had
    /// cost before this process (a resumed one counts its cost from zero).
    fn hosted_report(&self, origin: Origin, base: f64) -> Report {
        let hub: Option<Weak<Hub>> = self.shared().map(|h| Arc::downgrade(&h));
        Box::new(move |id, e| {
            if let Some(h) = hub.as_ref().and_then(Weak::upgrade) {
                h.on_hosted(&Origin { session_id: id.to_string(), ..origin.clone() }, base, e);
            }
        })
    }

    /// Its background agents at work (#1675): Claude's whole list each time it changes; none once it has exited.
    fn note_agents_at_work(&self, sid: &str, e: &HostedEvent) {
        match e {
            HostedEvent::Task { what, detail } if what == "background_tasks_changed" => {
                let n = agents_at_work(detail);
                self.write(|st| st.hosted_agents.insert(sid.to_string(), n));
            }
            HostedEvent::Exited { .. } => {
                self.write(|st| st.hosted_agents.remove(sid));
            }
            _ => {}
        }
    }

    /// Session `sid`'s background agents are at work (named crew or not). Send now (⌘↵, a kept message's button) to it
    /// mid-turn then doesn't stop its turn: Claude Code ends a session's background agents with the turn an interrupt
    /// stops (#1675). Handed over into the turn instead (send.rs), it reads it at its next step, its crew going on.
    pub(super) fn crew_at_work(&self, sid: &str) -> bool {
        self.read(|st| st.hosted_agents.get(sid).is_some_and(|n| *n > 0) || st.sessions.team(sid).iter().any(|t| t.working()))
    }

    /// What Cue keeps track of from one thing a hosted session said, before it's handled: its own messages to other
    /// sessions (peer_sends.rs: in its chat as they go out, and how each did), whether its turn wrote words of its own
    /// (#1933), and its background agents at work.
    fn hosted_noted(&self, origin: &Origin, e: &HostedEvent) {
        match e {
            HostedEvent::ToolCall { id, name, input, agent: None } if name == "SendMessage" => self.peer_send_out(origin, id, input),
            HostedEvent::ToolResult { id, output, failed, agent: None } => self.peer_send_back(origin, id, output, *failed),
            HostedEvent::Exited { .. } => self.peer_sends_stopped(&origin.session_id),
            HostedEvent::Said { text, agent: None } if !text.trim().is_empty() => {
                self.write(|st| st.hosted_said.insert(origin.session_id.clone()));
            }
            _ => {}
        }
        self.note_agents_at_work(&origin.session_id, e);
    }

    /// One thing a hosted session said, handled. `o`: its origin as it was started (the store's is used once
    /// there is one: it has the process it runs as).
    pub(crate) fn on_hosted(&self, o: &Origin, base: f64, e: HostedEvent) {
        let origin = self.hosted_origin(&o.session_id).unwrap_or_else(|| o.clone());
        if self.renaming_turn(&origin.session_id, &e) {
            return;
        }
        // Its team (team.rs): a teammate started, at work, finished.
        self.team_sees(&origin, &e);
        // A loop it leads (loops/).
        self.loops_on_hosted(&origin, &e);
        self.hosted_noted(&origin, &e);
        match e {
            HostedEvent::TurnStarted => self.hosted_turn_started(origin),
            HostedEvent::Taken { text } => self.hosted_echoed(origin, text),
            HostedEvent::Received { text } => self.message_step(&origin.session_id, &text, "received"),
            HostedEvent::Delivered { text } => self.hosted_delivered(origin, &text),
            HostedEvent::NotReading => self.not_reading(&origin.session_id),
            HostedEvent::ExternalInput { text } => {
                if !text.trim().is_empty() {
                    self.hosted_at_work(origin.clone());
                    self.write(|st| {
                        st.sessions.note_yours(&origin.session_id, &text, &[], crate::config::context_keep());
                        st.sessions.set_prompt(&origin.session_id, &text);
                    });
                    self.changed();
                }
            }
            HostedEvent::NotTaken { text, why } => self.hosted_not_taken(&origin, &text, &why),
            // Its own lines only: a teammate's (`agent`) and its tasks' news come while its turn has ended too.
            e @ (HostedEvent::Said { agent: None, .. } | HostedEvent::ToolCall { agent: None, .. } | HostedEvent::ToolResult { agent: None, .. }) => self.hosted_own_step(origin, &e),
            HostedEvent::Said { .. } | HostedEvent::ToolCall { .. } | HostedEvent::ToolResult { .. } | HostedEvent::Task { .. } => {}
            HostedEvent::Rates(rl) => self.set_rates(&rl),
            e @ (HostedEvent::Compacting { .. } | HostedEvent::CompactFailed | HostedEvent::CompactStopped) => self.hosted_compacted(&origin.session_id, &e),
            HostedEvent::CommandRan { text } => self.hosted_command_ran(&origin.session_id, &text),
            HostedEvent::Named { name } => self.named_in_agent(&origin.session_id, &name),
            HostedEvent::Suggested { text } => self.hosted_suggested(&origin, &text),
            HostedEvent::Ask(a) => self.hosted_ask(origin, a),
            HostedEvent::ApiError { error, text } => {
                self.write(|st| st.hosted_api_error.insert(origin.session_id.clone(), (error, text)));
            }
            HostedEvent::TurnEnded { text, failed, cost_usd, unprompted } => self.hosted_turn_ended(origin, base + cost_usd, text, failed, unprompted),
            HostedEvent::Exited { code, during_turn, last_words } => {
                let sid = origin.session_id.clone();
                self.cue_restart_gone(&sid);
                self.hosted_exited(origin, code, during_turn, &last_words);
                if during_turn {
                    self.asked_session_gone(&sid, true);
                    self.loops_turn_ended(&sid, super::loops::TurnEnd::Exited(last_words));
                }
            }
            HostedEvent::Refused { subtype, .. } => eprintln!("cue: hosted session {} asked for a “{subtype}”, which Cue can't answer: refused", o.session_id),
            HostedEvent::Started { terminal_only, .. } => self.note_terminal_only(&origin.session_id, terminal_only),
        }
    }

    /// A hosted turn is over (`cost`: the session's cost so far): its reply, the stop Cue made, or an API error (a
    /// usage limit leaves it limited, with Cue's carry-on, as a terminal session's StopFailure does).
    fn hosted_turn_ended(&self, origin: Origin, cost: f64, text: String, failed: bool, unprompted: bool) {
        // A message to another session still going out as its turn ends: its call's result never came.
        self.peer_sends_stopped(&origin.session_id);
        self.write(|st| st.turn_start_unsettled.remove(&origin.session_id));
        self.set_cost(&origin.session_id, cost);
        let (stopped, api_error, said) = self.write(|st| (st.hosted_stopped.remove(&origin.session_id), st.hosted_api_error.remove(&origin.session_id), st.hosted_said.remove(&origin.session_id)));
        if let Some((error, said)) = api_error {
            // Its turn ended on an API error (a usage limit, say): handled as a terminal session's StopFailure.
            let said = if said.trim().is_empty() { text } else { said };
            let sid = origin.session_id.clone();
            self.lead_lines_before_error(&origin, &said, unprompted);
            self.failed(origin, &error, &said);
            self.loops_turn_ended(&sid, super::loops::TurnEnd::Failed(said));
            return;
        }
        if let Some(by_you) = stopped.filter(|_| failed || origin.harness != "claude") {
            // The turn Cue stopped, ending as Claude ends one ("[ede_diagnostic] …"; Pi's and Codex's not failed): no error.
            self.hosted_stopped_turn_ended(&origin, by_you);
            return;
        }
        let (sid, ended) = (origin.session_id.clone(), if failed { super::loops::TurnEnd::Failed(text.clone()) } else { super::loops::TurnEnd::Done(text.clone()) });
        if failed {
            // A lead's Away sweep that failed won't be read: the window stops waiting on it.
            if self.desk_away_turn_over(&origin.session_id, true) {
                self.changed();
            }
            self.lead_lines_before_error(&origin, &text, unprompted);
            self.failed(origin, "error", &text);
        } else {
            let turn = turn_parts(&origin.transcript_path, &text);
            let lead_turn = super::team::review::LeadTurn::read(&origin.transcript_path, &turn, &text, unprompted);
            self.team_reply(&origin.session_id, &lead_turn);
            let (lead, all, parts) = (origin.session_id.clone(), lead_turn.all, turn.clone());
            // A turn that wrote nothing (#1933): no reply in its chat. Its log's words "since your last prompt" are the
            // reply before, noted already; noted again, it showed twice once a message of Cue's (its review ask) sat
            // between the two, where the chat's own folding of a repeat doesn't reach.
            let (text, turn) = if text.trim().is_empty() && !said { (String::new(), vec![]) } else { (text, turn) };
            self.event(origin, "stopped", text, turn, "");
            // Its judgment calls (DECIDED: lines) once its reply is in its chat, at the reply's time (crew_log.rs).
            self.crew_calls_noted(&lead, &all);
            // Its Desk lines (desk.rs): a lead's, any session's ITEM lines, a holder's.
            self.desk_turn_ended(&lead, &all, &parts);
        }
        self.loops_turn_ended(&sid, ended);
    }

    /// A turn Cue stopped has ended. Stopped by you (`by_you`), it stays stopped (a step it was on may have brought it
    /// back to work meanwhile). Stopped by Cue to send a message now (⌘↵, send.rs `send_saved_hosted`): kept until this
    /// turn ended, it goes now, the session at its prompt for it (#1125).
    fn hosted_stopped_turn_ended(&self, origin: &Origin, by_you: bool) {
        let sid = origin.session_id.clone();
        if by_you {
            self.write(|st| st.sessions.mark(origin, "stopped", None));
            self.changed();
            self.loops_turn_ended(&sid, super::loops::TurnEnd::Stopped);
            return;
        }
        let send_kept = self.write(|st| {
            let kept = st.sessions.held(&sid).is_some();
            if kept && st.sessions.state(&sid).as_deref() == Some("working") {
                st.sessions.mark(origin, "waiting", None);
            }
            kept
        });
        if send_kept {
            self.changed();
            self.send_held_soon(&sid, 0);
        }
    }

    /// A Desk lead's turn ended on an error (`last`: what the error said): the Desk lines it wrote before it, read off
    /// its transcript, are carried out as a finished turn's are (#1598). Its turn sent again, or carried on, the same
    /// lines do nothing twice (an open item's title files none, a turn's messages go once). A holder's failed turn
    /// isn't read: its item stays at work for the stop to be asked about.
    fn lead_lines_before_error(&self, origin: &Origin, last: &str, unprompted: bool) {
        if !self.read(|st| st.desk.lead_of(&origin.session_id).is_some()) {
            return;
        }
        let turn = turn_parts(&origin.transcript_path, last);
        let all = super::team::review::LeadTurn::read(&origin.transcript_path, &turn, last, unprompted).all;
        self.desk_turn_ended(&origin.session_id, &all, &turn);
    }

    /// It started compacting, or finished, or couldn't (CompactFailed: the Desk then hands it off, cache_tick.rs).
    /// Stopped (CompactStopped): its compacting is over, and nothing was compacted (no hand-off either).
    fn hosted_compacted(&self, sid: &str, e: &HostedEvent) {
        let (done, failed, stopped) = match e {
            HostedEvent::Compacting { done } => (*done, false, false),
            HostedEvent::CompactStopped => (true, false, true),
            _ => (true, true, false),
        };
        if stopped {
            // The stop ended the compaction, no turn of its own: the next turn to end isn't the stopped one.
            self.write(|st| st.hosted_stopped.remove(sid));
        }
        if failed {
            self.write(|st| st.desk.run.compact_failed.insert(sid.to_string(), now_ms()));
        } else if done && !stopped {
            self.write(|st| st.desk.run.compact_failed.remove(sid));
        }
        // A hosted Codex's compaction: `codex_compaction` follows the one Cue asked for (codex_commands.rs).
        self.codex_compaction(sid, e);
        if self.hosted_compacting(sid, done, !stopped) && !failed && !stopped {
            // A Desk's lead compacted between turns: its Desk's summary goes now, while nobody waits (#1362).
            let sid = sid.to_string();
            self.later(0, move |h| h.desk_lead_compacted(&sid));
        }
    }

    /// It ran one of its own commands between turns (`/compact`, #1389): a "/compact" you sent is taken, and that's
    /// all. No turn started or ended, so no reply: the one read at its end was the reply from before the compaction.
    fn hosted_command_ran(&self, sid: &str, text: &str) {
        if self.read(|st| st.sessions.first_pending(sid)).is_some_and(|p| p.trim() == text.trim()) {
            self.ports.hosted.took(sid, Some(text));
            self.write(|st| st.sessions.got_message(sid, text, "it ran it"));
            self.changed();
        }
    }

    /// Claude didn't take a message: it shows as unsent, and nothing waits queued for it.
    fn hosted_not_taken(&self, origin: &Origin, text: &str, why: &str) {
        self.write(|st| {
            st.sessions.mark_unsent(&origin.session_id, text, why);
            st.sessions.set_queued(&origin.session_id, None);
        });
        crate::send_timing::ended_one(&origin.session_id, &format!("not sent: {why}"));
        self.changed();
    }

    /// Claude's guess at what you'd type next. Only for a session back at its prompt: a turn already under way has
    /// moved past it.
    /// Compacting: not waiting on you meanwhile, and what you send is kept for when it's done. Done: noted, and
    /// a message kept for it goes now (unless a turn has started). True when it was compacting and is done now.
    /// `compacted`: false when it was stopped before its summary: its compacting is over, its context as it was.
    fn hosted_compacting(&self, sid: &str, done: bool, compacted: bool) -> bool {
        if !done {
            self.on_compacting(sid);
            return false;
        }
        let ended = self.write(|st| {
            if st.sessions.compacting_since(sid) == 0 {
                return None;
            }
            if compacted {
                st.sessions.set_compacted(sid, now_ms());
            } else {
                st.sessions.set_compacting(sid, 0);
            }
            Some(st.sessions.held(sid).is_some() && st.sessions.state(sid).as_deref() != Some("working"))
        });
        self.changed();
        if ended == Some(true) {
            self.send_held_soon(sid, 0);
        }
        ended.is_some()
    }

    fn hosted_suggested(&self, origin: &Origin, text: &str) {
        if self.write(|st| st.sessions.set_suggestion(&origin.session_id, text)) {
            self.changed();
        }
    }

    /// Claude repeated a message back, once per message it reads: in the send log, the same words echoed twice went in
    /// twice (#1411). Only here: a turn's start settles the same message too, and isn't a second read (#1535: every
    /// such send was logged "went in a second time").
    fn hosted_echoed(&self, origin: Origin, text: String) {
        crate::send_timing::read(&origin.session_id, &text);
        self.hosted_taken(origin, text)
    }

    /// Claude took a message: at once when it was idle (a turn starts with it), at its next step when it was
    /// at work (the turn goes on with it). Only Cue writes to it, and Cue notes in the thread whatever it sends
    /// (as it's sent, which may be just after this): nothing to note here, only the message to settle.
    fn hosted_taken(&self, origin: Origin, text: String) {
        let sid = origin.session_id.clone();
        // Read: its host lets it go from the session's inbox.
        self.ports.hosted.took(&sid, Some(&text));
        // A fork's first message taken: its own conversation is written now, so it resumes as itself from here on.
        if origin.machine.is_empty() && fork_entry(&sid).is_some() && written_as(&origin, &sid) == Some(true) {
            forget_fork(&sid);
        }
        self.write(|st| {
            st.hosted_waking.remove(&sid);
            st.hosted_started_again.remove(&sid);
            st.peer_waking.remove(&sid);
        });
        // A lead's question you answered by writing to it closes (#1907).
        self.desk_you_wrote(&sid, &text);
        if self.read(|st| st.sessions.state(&sid).as_deref() == Some("working")) {
            // Nothing settled: the message that started this turn, already taken when the turn started.
            if self.write(|st| st.sessions.got_message(&sid, &text, "it took it mid-turn")) {
                // Taken, for the send log too (#1411: a session started for a message shows working as it takes it).
                crate::send_timing::step(&sid, "taken");
                self.write(|st| st.sessions.set_queued(&sid, None));
                self.changed();
            }
            return;
        }
        self.event(origin, "active", text.clone(), vec![], "");
        // Another session's message (one Cue handed it while it rested) is that session's, not the prompt of a turn
        // of yours.
        if crate::logs::transcript::handed_over_peer(&text) {
            return self.changed();
        }
        self.write(|st| st.sessions.set_prompt(&sid, &crate::sessions::unwrap_pasted(&text)));
        self.changed();
    }

    /// A turn began: the oldest message of yours on its way is the one it read (Cue sends
    /// it nothing else), taken now rather than when it repeats it back with its first words, a second or more
    /// later. A turn a background task started finds none, and goes to work with its first step.
    /// Still working to Cue, it's the turn after one Cue stopped for Send now: the message it reads now is the
    /// one Cue sent, and the turn is about it.
    /// Only a message all in its input counts (#1384): one still going in when the turn started (a compaction's own
    /// closing lines, say) is settled once its host says it's in, if this turn is still on then, else at its own turn
    /// or when Claude repeats it back (`Taken`).
    fn hosted_turn_started(&self, origin: Origin) {
        let sid = origin.session_id.clone();
        // An API error from a turn whose end never came is that turn's, not this one's; so is a stop that ended no turn
        // (it landed as the turn finished): this one, ending, isn't the stopped one.
        self.write(|st| {
            st.hosted_api_error.remove(&sid);
            st.hosted_stopped.remove(&sid);
            st.turn_start_unsettled.remove(&sid);
        });
        let (first, any) = self.read(|st| (st.sessions.first_pending_in(&sid), st.sessions.first_pending(&sid).is_some()));
        if first.is_none() && any {
            self.write(|st| st.turn_start_unsettled.insert(sid.clone()));
            return;
        }
        self.turn_start_settles(origin, first);
    }

    /// Session `sid`'s host says message `text` is all in its input: a turn that started before it was settles it
    /// now (#1384).
    fn hosted_delivered(&self, origin: Origin, text: &str) {
        let sid = origin.session_id.clone();
        self.message_step(&sid, text, "delivered");
        if !self.read(|st| st.turn_start_unsettled.contains(&sid)) {
            return;
        }
        let Some(first) = self.read(|st| st.sessions.first_pending_in(&sid)) else { return };
        self.write(|st| st.turn_start_unsettled.remove(&sid));
        self.turn_start_settles(origin, Some(first));
    }

    /// A turn started with message `first` (all in its input), taken now.
    fn turn_start_settles(&self, origin: Origin, first: Option<String>) {
        let sid = origin.session_id.clone();
        crate::send_timing::step(&sid, "taken");
        let working = self.read(|st| st.sessions.state(&sid).as_deref() == Some("working"));
        let Some(text) = first else { return };
        if !working {
            return self.hosted_taken(origin, text);
        }
        self.ports.hosted.took(&sid, Some(&text));
        self.write(|st| {
            st.sessions.got_message(&sid, &text, "it started a turn with it");
            st.sessions.set_queued(&sid, None);
            st.sessions.set_prompt(&sid, &crate::sessions::unwrap_pasted(&text));
        });
        self.changed();
    }

    /// It's doing something: at work, if nothing of yours started that (a background task that finished
    /// can start a turn of its own). Not while it waits on you: an ask's answer puts it back to work. Never for its
    /// background agents' work (#473): they go on after its turn ends, and a session taken for mid-turn by them
    /// keeps your message for a "Send now", whose stop ends them too.
    pub(super) fn hosted_at_work(&self, origin: Origin) {
        let idle = self.read(|st| matches!(st.sessions.state(&origin.session_id).as_deref(), Some("waiting" | "stopped")));
        if idle {
            self.event(origin, "active", String::new(), vec![], "");
        }
    }

    /// A permission, question, network request or MCP form: a card, as a hook's ask is, whose answer goes
    /// back to the session once you give it (or that it's gone, if the card goes unanswered).
    fn hosted_ask(&self, origin: Origin, a: Ask) {
        let input = a.kind == AskKind::Input;
        let sid = origin.session_id.clone();
        // Why it asks (a Codex asking to run outside its sandbox says so), and a network ask: never answered from
        // your allowed commands, which say nothing about leaving the sandbox (#1713).
        let (reason, network) = (a.message.clone(), a.kind == AskKind::Network);
        let (kind, tool_name, tool_input) = match a.kind {
            AskKind::Permission | AskKind::Network => ("permission", a.tool_name, a.input),
            AskKind::Question => ("question", a.tool_name, a.input),
            AskKind::Input => ("input", a.server.clone(), json!({ "server": a.server, "message": a.message, "form": a.form })),
            // Ask me before (guard.rs): a card when its Desk asks first about it, else "pass" at once.
            AskKind::Guard => {
                let card = self.hosted_guard(origin, &a.request_id, a.tool_name, a.input, &a.message);
                let Some(card) = card else {
                    let pass = Given::Decision(Decision { behavior: "pass".into(), ..Default::default() });
                    if let Err(e) = self.ports.hosted.answer(&sid, &a.request_id, &pass) {
                        eprintln!("cue: couldn't answer hosted session {sid}: {e}");
                    }
                    return;
                };
                let Some((card, answer)) = card else { return };
                return self.answer_hosted_when_given(sid, a.request_id, card, false, answer);
            }
        };
        // A Pi's or Codex's command your allowed commands run without asking (#1683, hosted_allow.rs): answered, no
        // card. Not one asking to leave its sandbox: that card shows, with its reason.
        let escalates = network || (origin.harness == "codex" && super::hosted_allow::leaves_sandbox(&tool_input, &reason));
        let mut tool_input = tool_input;
        if escalates && !reason.trim().is_empty() && tool_input.get("reason").is_none() && tool_input.get("description").is_none() {
            if let Some(o) = tool_input.as_object_mut() {
                o.insert("reason".into(), json!(reason));
            }
        }
        if kind == "permission" && !escalates && self.hosted_allowed(&origin, &tool_name, &tool_input) {
            let allow = Given::Decision(Decision { behavior: "allow".into(), ..Default::default() });
            if let Err(e) = self.ports.hosted.answer(&sid, &a.request_id, &allow) {
                eprintln!("cue: couldn't answer hosted session {sid}: {e}");
            }
            return;
        }
        let ask = NewAsk { kind: kind.into(), tool_name, tool_input, suggestions: a.suggestions, context: vec![], agent_id: a.agent_id };
        // Its card is already open: the one waiting answers it.
        let Some((card, answer)) = self.add_keyed_ask(origin, &a.request_id, ask) else { return };
        self.answer_hosted_when_given(sid, a.request_id, card, input, answer);
    }

    /// Hosted session `sid`'s request answered once you answer its card.
    fn answer_hosted_when_given(&self, sid: String, request_id: String, card: String, input: bool, answer: oneshot::Receiver<Reply>) {
        crate::approval_trace::record(&sid, &request_id, &card, "requested");
        let hosted = self.ports.hosted.clone();
        // Waiting for your answer is the card's to do, not the session's: its next lines keep coming meanwhile.
        std::thread::spawn(move || {
            let given = given(input, answer.blocking_recv());
            if let Err(e) = hosted.answer(&sid, &request_id, &given) {
                crate::approval_trace::record(&sid, &request_id, &card, "write_failed");
                eprintln!("cue: couldn't answer hosted session {sid}: {e}");
            } else {
                crate::approval_trace::record(&sid, &request_id, &card, "handed_to_transport");
            }
        });
    }

    /// What ends with a hosted session's process: a Compact asked of it (codex_commands.rs), a brand-new Codex's
    /// marker, its cards, and on a machine its log's copy here (hosted_again.rs `stop_log_copy`), gone.
    fn exited_forget(&self, sid: &str) {
        // Unless it already runs again: that process's copy is in use.
        if !self.hosted_for(sid).running(sid) {
            self.stop_log_copy(sid);
        }
        // A Compact asked of it ends with it.
        self.codex_forget(sid);
        // Its process gone, a brand-new Codex's marker goes too (#1713): woken, it is resumed under its own id.
        crate::hosted::forget_codex_new(sid);
        let asks: Vec<String> = self.read(|st| st.items.iter().filter(|i| i.origin.session_id == sid && i.kind != "waiting").map(|i| i.id.clone()).collect());
        for id in asks {
            self.finish(&id, "gone", "Claude Code exited");
        }
    }

    /// Claude exited by itself (Cue closing it says nothing). The session stays, paused: its cards can't be
    /// answered any more, and your next message starts it again. Mid-turn, that turn is over, and its card
    /// says why.
    fn hosted_exited(&self, origin: Origin, code: Option<i32>, during_turn: bool, last_words: &str) {
        let sid = origin.session_id.clone();
        self.exited_forget(&sid);
        let paused = Origin { agent_pid: None, ..origin };
        // What it hadn't read waits in its host's inbox (#1345): started again with it, unless just started for it.
        let keeps = self.ports.hosted.keeps_inbox(&sid);
        // Started again for a message and gone before taking it: it didn't wake (#857).
        let (waking, again) = self.write(|st| {
            st.turn_start_unsettled.remove(&sid);
            let waking = st.hosted_waking.remove(&sid).is_some() && st.sessions.first_pending(&sid).is_some();
            let again = keeps && !waking && st.sessions.first_pending(&sid).is_some();
            // Started again for other sessions' messages and gone before taking them: none of them went.
            for w in st.peer_waking.remove(&sid).unwrap_or_default() {
                let code = code.map_or("a signal".to_string(), |c| format!("code {c}"));
                super::peer_sends::peer_wake_failed(st, &sid, &w, &format!("It was resting: Cue started it again, but Claude Code exited ({code}) before taking it."));
            }
            st.sessions.set_pid(&sid, None);
            st.sessions.process_ended(&sid, crate::clock::now_ms());
            if again {
                let code = code.map_or("a signal".to_string(), |c| format!("code {c}"));
                st.sessions.step_all(&sid, "starting", &format!("Claude Code exited ({code}) before reading it: Cue starts it again, the message kept"));
            } else if waking {
                let code = code.map_or("a signal".to_string(), |c| format!("code {c}"));
                st.sessions.no_wake_pending(&sid, &format!("it didn't wake: Claude Code exited ({code}) before taking it"));
            } else {
                st.sessions.unsend_pending(&sid, "Claude Code exited first");
            }
            st.sessions.set_queued(&sid, None);
            (waking, again)
        });
        let code_said = code.map_or("a signal".to_string(), |c| format!("code {c}"));
        if again {
            crate::send_timing::step(&sid, "starting");
        } else if waking {
            crate::send_timing::ended(&sid, &format!("didn't wake: Claude Code exited ({code_said}) before taking it"));
        } else {
            crate::send_timing::ended(&sid, &format!("not sent: Claude Code exited ({code_said}) first"));
        }
        if again {
            let sid = sid.clone();
            self.later(0, move |h| h.restart_for_kept(&sid));
        } else {
            // Said not sent: nothing of it waits in its host's inbox to go to a later start as well.
            self.ports.hosted.took(&sid, None);
        }
        if waking {
            self.desk_feed_watch();
        }
        if during_turn {
            let why = last_words.lines().rev().find(|l| !l.trim().is_empty()).map(str::trim).unwrap_or("");
            let code = code.map_or("a signal".to_string(), |c| format!("code {c}"));
            let what = if why.is_empty() { format!("Claude Code exited ({code}); send a message to start it again") } else { format!("Claude Code exited ({code}): {why}. Send a message to start it again") };
            self.failed(paused, "exited", &what);
        } else {
            self.changed();
        }
    }
}

/// Another session's message as Claude Code hands one over, from `from_name`: the receiving Claude knows who sent it
/// and that a SendMessage to that name answers it, and Cue reads it as a peer's, never yours (transcript::handed_over_peer).
pub(crate) fn peer_words(from_name: &str, body: &str) -> String {
    let name = from_name.replace('"', "'");
    format!("Another Claude session sent a message:\n<cross-session-message from-name=\"{name}\">\n{}\n</cross-session-message>", body.trim())
}

/// What it wrote this turn, from its transcript, as a terminal session's Stop hook reports it: so the answer
/// shows, and what a Stop hook of yours sent it back to write (a checklist) folds away under it.
fn turn_parts(transcript: &str, last: &str) -> Vec<crate::model::TurnPart> {
    if transcript.is_empty() {
        return vec![];
    }
    let p = json!({ "transcript_path": transcript, "last_assistant_message": last });
    crate::hook::final_turn(&p).into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect()
}

/// Your answer to a card, as the session takes it. An MCP form: accepted with what you filled in (allow),
/// declined (deny), or dismissed (anything else, or the card gone). Anything else: your decision; a card that
/// went without one is a denial saying why, so Claude never waits on it.
fn given(input: bool, reply: Result<Reply, oneshot::error::RecvError>) -> Given {
    match (input, reply) {
        (true, Ok(Reply::Decision(d))) => {
            let action = match d.behavior.as_str() {
                "allow" | "allow_always" => InputAction::Accept,
                "deny" => InputAction::Decline,
                _ => InputAction::Cancel,
            };
            Given::Input { action, content: d.answers.unwrap_or_else(|| json!({})) }
        }
        (true, _) => Given::Input { action: InputAction::Cancel, content: Value::Null },
        (false, Ok(Reply::Decision(d))) => Given::Decision(d),
        (false, Ok(Reply::Cancel(why))) => Given::Decision(Decision { behavior: "deny".into(), message: Some(format!("Not answered in Cue: {why}")), ..Default::default() }),
        (false, Err(_)) => Given::Decision(Decision { behavior: "deny".into(), message: Some("Cue stopped waiting for an answer".into()), ..Default::default() }),
    }
}

/// How many agents a `background_tasks_changed` lists at work (its shell commands aside).
fn agents_at_work(detail: &Value) -> usize {
    detail.get("tasks").and_then(Value::as_array).map_or(0, |ts| ts.iter().filter(|t| t.get("task_type").and_then(Value::as_str) == Some("local_agent")).count())
}

/// Whether a session on a machine has a conversation there to resume. Its log here is a copy: anything in the copy
/// says so; an empty or missing one is asked of the machine (the copy can lag behind). One the machine can't be asked
/// about is taken to be there (it ran: a terminal session moved in, say), so a resume, not a second conversation.
fn written_on_machine(origin: &Origin) -> bool {
    written_on_machine_known(origin).unwrap_or(true)
}

/// As `written_on_machine`, but `None` when the machine couldn't be asked. A fork's entry is only dropped on a yes:
/// dropped on a guess, a fork not yet written would come back empty.
pub(super) fn written_on_machine_known(origin: &Origin) -> Option<bool> {
    if std::fs::metadata(&origin.transcript_path).is_ok_and(|m| m.len() > 0) {
        return Some(true);
    }
    let m = crate::machines::get(&origin.machine)?;
    if origin.transcript_path.is_empty() {
        return Some(true);
    }
    crate::machines::log_mirror::written_there(&m, &origin.transcript_path)
}

/// The log a hosted session started from `origin` writes, given what its start said (`transcript`).
fn started_transcript(origin: &Origin, transcript: Option<String>) -> String {
    match transcript {
        // On a machine, the agent's own file is there: Cue reads its copy here (machines/log_mirror.rs).
        Some(there) if !origin.machine.is_empty() => crate::machines::get(&origin.machine).map(|m| crate::machines::log_mirror::local_copy(&m, &there)).filter(|c| !c.is_empty()).unwrap_or_else(|| origin.transcript_path.clone()),
        Some(here) => here,
        // A Pi started before Pi said where (its host's log read back without the answer): found by its id.
        None if origin.transcript_path.is_empty() && origin.harness == "pi" && origin.machine.is_empty() => super::log_paths::find_pi_log(&origin.session_id).unwrap_or_default(),
        // On a machine, not named (Claude Code never names it): its copy here going again, stopped when its last
        // process closed (hosted_again.rs `stop_log_copy`).
        None if !origin.machine.is_empty() => {
            if let Some(m) = crate::machines::get(&origin.machine) {
                crate::machines::log_mirror::copy_again(&m, &origin.transcript_path);
            }
            origin.transcript_path.clone()
        }
        None => origin.transcript_path.clone(),
    }
}
