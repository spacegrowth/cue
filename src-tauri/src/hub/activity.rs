//! What each working session is doing, read every second from the end of its transcript (no hook involved,
//! so it costs the agent nothing): stopped mid-turn, gone quiet, waiting on its background agents, a task
//! that failed, compacting, a screen of its own before Claude Code starts.

use super::*;
use super::turn_end::TAKEN_SETTLE_MS;

/// The last background agent reported: Claude Code starts the session's next turn within a moment.
/// Past this with no turn, its last reply is taken as your turn.
const HELPERS_SETTLE_SECS: u64 = 15;

/// No new output for this long while running a command, or while only thinking: stuck.
const STUCK_RUNNING_MS: u64 = 10 * 60_000;
const STUCK_THINKING_MS: u64 = 5 * 60_000;
/// Its whole reply is written and its turn's end hasn't come for this long: its Stop hooks hang, or the end was missed.
const STUCK_CLOSING_MS: u64 = 90_000;
/// A background command silent this long, its session at its prompt as long, no longer counts as running (#1732).
pub(crate) const SCRIPT_QUIET_MS: u64 = 24 * 3600 * 1000;
/// A turn you stopped mid-way, as its card says it.
pub(crate) const INTERRUPTED: &str = "Interrupted: it stopped mid-turn and is waiting for you. Say “continue” to pick up where it left off.";

/// After Cue stops a turn to send your message now, this long before the stop counts as yours: typing the
/// message into a machine's terminal takes a few round trips, and a failed send says so itself.
const STOPPED_TO_SEND_MS: u64 = 30_000;
/// How far a machine's log copy may lag behind its hook: a turn begun this recently isn't read as stopped.
const LOG_LAG_MS: u64 = 10_000;

/// What the transcripts said as a refresh began, put in the store as it ends.
struct Reads {
    /// What each working session is doing now, and since when.
    doing: Vec<(String, (String, u64))>,
    /// What each working session is doing now in its own words (#1350), "" when it hasn't said this turn.
    gist: Vec<(String, String)>,
    /// When each working session last changed a file this turn (#1756), for those that did.
    edited: Vec<(String, u64)>,
    /// Each session's agents, as its chat lists them (its card says the same count).
    agents: Vec<(String, u64)>,
    /// Each working session's queued message: session, harness, log, the message.
    queued: Vec<(String, String, String, Exchange)>,
}

/// A working session that may have gone quiet: its log, when it began working, what it's doing, when it was
/// last said to be stuck (0: it isn't), and its name for the notification.
struct Quiet {
    sid: String,
    machine: String,
    path: String,
    since: u64,
    doing: String,
    was: u64,
    /// When Cue last heard anything of it: its live stream goes on while its log waits for a whole block.
    heard: u64,
    name: String,
}

impl Hub {
    /// Every second: what each working Claude Code session is doing now, read from the end of its
    /// transcript (no hook involved, so it costs the agent nothing).
    pub fn refresh_activity(&self) {
        self.sync_agent_names();
        self.desk_name_old_sessions();
        let reads = self.transcript_reads();
        let now = now_ms();
        self.catch_interrupted(now);
        self.catch_stuck(now);
        self.catch_cut_but_writing(now);
        self.note_holder_logs(now);
        self.watch_helpers();
        self.watch_scripts();
        self.note_task_failures();
        self.watch_compacting(now);
        self.read_spinners(now);
        self.put_reads(reads, now);
        self.note_silence(now);
        self.release_kept(now);
        self.read_about();
    }

    /// Claude Code's spinner word for each working terminal session on this Mac, read off its pane on a thread of its
    /// own (terminal/spinner.rs): what the last read saw goes on the sessions; one whose pane showed none is cleared.
    fn read_spinners(&self, now: u64) {
        let panes = self.read(|st| st.sessions.spinner_panes());
        let Some(seen) = crate::terminal::spinner::look(panes, now) else { return };
        let changed = self.write(|st| seen.iter().fold(false, |ch, (sid, word)| st.sessions.set_spinner(sid, word.as_deref().unwrap_or("")) | ch));
        if changed {
            self.changed();
        }
    }

    /// Your latest request to each Claude session the window lists, read again off the tick (`about`: each
    /// transcript on a thread of its own); what came in since this hub's last tick redraws the window. A read
    /// still going when the tick ends lands for the next tick.
    fn read_about(&self) {
        let (_, transcripts, _) = self.snapshot_sources();
        crate::about::read_about(transcripts.into_iter().map(|(_, p)| p).collect(), now_ms());
        let reads = crate::about::reads();
        if self.about_seen.swap(reads, std::sync::atomic::Ordering::SeqCst) != reads {
            self.changed();
        }
    }

    /// The working sessions' logs, read with the store let go. Agents are counted only while something reads a
    /// session's feed (its chat open), so idle ones cost nothing.
    fn transcript_reads(&self) -> Reads {
        let (working, agent_logs, queued) = self.read(|st| {
            let working = st.sessions.working_transcripts();
            let queued = working.iter().filter_map(|(sid, h, path)| st.sessions.queued(sid).map(|q| (sid.clone(), h.clone(), path.clone(), q))).collect();
            (working, st.sessions.agent_transcripts(), queued)
        });
        let gist = working.iter().map(|(sid, harness, path)| (sid.clone(), crate::transcript::gist_of(harness, path).unwrap_or_default())).collect();
        let edited = working.iter().filter(|(_, harness, _)| harness != "codex").filter_map(|(sid, _, path)| crate::transcript::edited_at(path).map(|at| (sid.clone(), at))).collect();
        let doing = working.into_iter().filter_map(|(sid, harness, path)| crate::transcript::activity_of(&harness, &path).map(|a| (sid, a))).collect();
        let agents = agent_logs.into_iter().filter_map(|(sid, path, at_work)| crate::steps::agent_count(&path, at_work).map(|n| (sid, n as u64))).collect();
        Reads { doing, gist, edited, agents, queued }
    }

    /// Interrupted (Esc, on purpose or not) a few seconds ago with nothing since: no Stop comes for
    /// that, so it lands in Waiting as "interrupted", with Continue. A few seconds: ⌘Enter's Esc
    /// is followed at once by your message.
    /// Not when the stop was Cue's own, to send your message now: typing it into a machine's terminal
    /// can take longer than that. Nor when a message reached it since moments ago: a machine's log copy
    /// can lag behind its hook, still ending on the interrupt while the agent works on what came next.
    fn catch_interrupted(&self, now: u64) {
        let candidates: Vec<(Origin, u64)> = self.read(|st| {
            let recent = |m: &HashMap<String, u64>, sid: &str, ms: u64| m.get(sid).is_some_and(|t| now.saturating_sub(*t) < ms);
            // Claude Code's and Codex's: neither runs a Stop hook for an interrupt (transcript::interrupted_at reads each).
            st.sessions.all().into_iter().filter(|s| s.state == "working" && matches!(s.origin.harness.as_str(), "claude" | "codex") && !s.origin.transcript_path.is_empty())
                .filter(|s| !recent(&st.stopped_to_send, &s.origin.session_id, STOPPED_TO_SEND_MS) && !recent(&st.active_at, &s.origin.session_id, LOG_LAG_MS))
                .map(|s| (s.origin, s.since_ms)).collect()
        });
        let stopped = candidates.into_iter()
            .filter(|(o, since)| transcript::interrupted_at(&o.transcript_path).is_some_and(|at| at + 1500 >= *since && now.saturating_sub(at) > 3000))
            .map(|(o, _)| o);
        for o in stopped {
            let sid = o.session_id.clone();
            self.event(o, "stopped", INTERRUPTED.into(), vec![], "");
            self.write(|st| {
                if let Some(it) = st.items.iter_mut().find(|i| i.kind == "waiting" && i.origin.session_id == sid) {
                    it.interrupted = true;
                }
            });
            self.changed();
        }
    }

    /// A hosted session on this Mac that a restart showed as stopped, still running under its host (picked up again),
    /// whose conversation was written in the last minute: it is at work, so it shows so (#291).
    fn catch_cut_but_writing(&self, now: u64) {
        let cut: Vec<crate::model::Origin> = self.read(|st| {
            st.sessions.all().into_iter().filter(|s| s.cut_by_restart && s.state == "stopped" && s.origin.agent_pid.is_some() && s.origin.machine.is_empty() && !s.origin.transcript_path.is_empty()).map(|s| s.origin).collect()
        });
        for o in cut {
            if written_ms(&o.transcript_path).is_some_and(|at| wrote_lately(at, now)) {
                self.hosted_at_work(o);
            }
        }
    }

    /// When each Desk holder's conversation was last written, read here with the store let go (the Desk's view reads
    /// it under the lock, desk/hub/core/view.rs wrote_just_now). Redrawn when one starts or stops counting as at work.
    fn note_holder_logs(&self, now: u64) {
        if self.look_at_holder_logs(now) {
            self.changed();
        }
    }

    /// When each open item's holder last wrote its conversation, looked at with the store let go and kept in
    /// `Store::holder_logs` for the Desk's view. Whether the sessions that wrote lately differ from the last look.
    pub(crate) fn look_at_holder_logs(&self, now: u64) -> bool {
        let logs = self.read(crate::desk::hub::core::view::holder_logs);
        let seen: HashMap<String, u64> = logs.into_iter().filter_map(|(sid, path)| written_ms(&path).map(|at| (sid, at))).collect();
        let lately = |m: &HashMap<String, u64>, at_ms: u64| m.iter().filter(|(_, &at)| wrote_lately(at, at_ms)).map(|(sid, _)| sid.clone()).collect::<HashSet<_>>();
        self.write(|st| {
            let flipped = lately(&st.holder_logs, st.holder_logs_at) != lately(&seen, now);
            (st.holder_logs, st.holder_logs_at) = (seen, now);
            flipped
        })
    }

    /// Stuck: working, but nothing new in its transcript for 10 minutes while it runs a command (a long
    /// build is fine; one waiting for input in its terminal isn't), or 5 while it's only thinking. Not
    /// while a helper agent works (that writes to its own log). Said once per quiet spell. Pi too, now Cue knows its
    /// conversation file (#1678, #1683): it writes each message and tool result as it ends, as Claude Code does.
    pub(crate) fn catch_stuck(&self, now: u64) {
        let working: Vec<Quiet> = self.read(|st| {
            // One Cue can't hear just now isn't silent: its line says that instead (doing.rs).
            st.sessions.all().into_iter().filter(|s| s.state == "working" && s.unheard.is_empty() && !s.no_way_through())
                .map(|s| Quiet { heard: s.heard_ms, sid: s.origin.session_id, machine: s.origin.machine, path: s.origin.transcript_path, since: s.since_ms, doing: s.doing, was: s.stuck_ms, name: if s.name.is_empty() { crate::model::folder_of(&s.origin.cwd) } else { s.name } })
                .collect()
        });
        // When each log was last written: looked at with the store let go (a stat can be slow).
        // No log at all (none named yet, or the disk too full to create it, #2051): quiet since its turn began, and
        // its line says no log was written.
        for q in working {
            let written = if q.path.is_empty() { None } else { written_ms(&q.path) };
            let no_log = written.is_none();
            self.write(|st| st.sessions.set_stuck_no_log(&q.sid, no_log));
            let at = written.unwrap_or(0).max(q.since).max(q.heard);
            // Handed to an agent it waits on: judged by that agent's own log (#2049).
            let (at, delegated) = if q.doing.starts_with("Delegating") && !no_log { super::helpers_gone::delegate_quiet(&q.path, at, now) } else { (at, None) };
            self.quiet_since(&q, at, delegated, now);
        }
    }

    /// A working session whose log was last written `at`: stuck once it's been quiet too long (`limit`, else by what
    /// it's doing; said once per quiet spell), and no longer once it writes again.
    fn quiet_since(&self, q: &Quiet, at: u64, limit: Option<u64>, now: u64) {
        let limit = limit.unwrap_or(if q.doing == transcript::REPLY_WRITTEN { STUCK_CLOSING_MS } else if q.doing.starts_with("Delegating") { u64::MAX } else if q.doing.starts_with("Running") || q.doing.starts_with("Using") { STUCK_RUNNING_MS } else { STUCK_THINKING_MS });
        // Only time its machine was awake is silence (slept.rs, #1984): what's shown as when it went quiet leaves out its sleep.
        let quiet = crate::slept::awake_ms(&q.machine, at, now);
        let stuck = quiet >= limit;
        let sid = &q.sid;
        // Its reply is written and its turn's end was missed: ended now (kept_tick.rs), not said to be stuck.
        if stuck && q.doing == transcript::REPLY_WRITTEN && self.end_missed_turn(sid, now) {
            return;
        }
        if stuck && (q.was == 0 || at > q.was) {
            // This Mac (or its machine) is known to have no way through (#2126): that's why, and its line comes to say so.
            if self.read(|st| st.ways.down_for(&q.machine)) {
                return;
            }
            self.write(|st| st.sessions.set_stuck(sid, now.saturating_sub(quiet)));
            self.changed();
            // A Pi or Codex loop's teammate, stuck: the loop's to see to (hub/loops/loop_crew.rs).
            self.loops_member_stuck(sid);
            if crate::config::flag("/notify/cold") {   // a heads-up, not a decision

                let what = if q.doing.is_empty() { "Thinking".to_string() } else { q.doing.trim_end_matches('…').to_string() };
                self.notify_about_session(&format!("stuck-{sid}"), sid, &format!("{} · no new output for {}m", q.name, quiet / 60_000), &format!("{what}. If it's waiting for input, it's in its terminal."));
            }
        } else if !stuck && q.was != 0 {
            self.write(|st| st.sessions.set_stuck(sid, 0));
            self.ports.notes.take_back(vec![format!("stuck-{sid}")]);
            self.changed();
        }
    }

    /// At its prompt while its background agents work: how many are left. Once none is, Claude Code
    /// wakes it with their reports (a new turn); if that doesn't come, its last reply is your turn.
    fn watch_helpers(&self) {
        let with_helpers = self.read(|st| st.sessions.with_helpers());
        for o in with_helpers {
            let sid = o.session_id.clone();
            // Its process gone (one Cue runs), or agents an earlier process of its started: they ran inside it and
            // went with it, notice or not (#2049).
            let gone = o.hosted && !self.hosted_for(&sid).running(&sid);
            let (ended, told) = self.read(|st| (st.sessions.agent_ended_ms(&sid), st.sessions.quiet_told(&sid)));
            let left = if gone { 0 } else { crate::steps::running_helpers_since(&o.transcript_path, ended, &told).len() as u64 };
            let (background, scripts) = self.background_left(&o);
            let changed = self.write(|st| st.sessions.set_helpers(&sid, left) | st.sessions.set_background(&sid, background) | st.sessions.set_running(&sid, &scripts));
            if changed || left == 0 {
                self.changed();
            }
            if left > 0 {
                self.helpers_quiet(&o, now_ms());
                continue;
            }
            if gone {
                self.agents_ended_with(o);
                continue;
            }
            self.later(HELPERS_SETTLE_SECS * 1000, move |me: &Arc<Hub>| {
                let still = me.read(|st| st.sessions.state(&sid).as_deref() == Some("agent"));
                if still {
                    if let Some((at, reply, parts)) = transcript::turn_ended_parts(&o.transcript_path) {
                        me.your_turn_since(o, reply, parts, at);
                        me.changed();
                    }
                }
                me.desk_helpers_done(&sid);
            });
        }
    }

    /// At its prompt with background tasks it left running (tests, a build): how many still run, followed till they
    /// end, so its card and its Desk item say so and its feed reads a failure as it comes.
    fn watch_scripts(&self) {
        let with = self.read(|st| st.sessions.with_scripts());
        for o in with {
            let (background, scripts) = self.background_left(&o);
            let sid = o.session_id.clone();
            if self.write(|st| st.sessions.set_background(&sid, background) | st.sessions.set_running(&sid, &scripts)) {
                self.changed();
            }
        }
    }

    /// How many background tasks of a Claude Code session still run, and its shell commands among them, as its log
    /// says, less what can't be running any more though no notice of its end came (#1732): nothing at all of a session
    /// Cue hosts whose process has gone (closed, put to rest, ended with Cue), and no command an earlier process of its
    /// started (Claude Code started again on the same conversation: its log never says those ended). Nothing of one with
    /// no log: nothing says it runs anything. And whatever the session (one in a terminal, or on a machine Cue can't
    /// reach, whose process Cue can't see), no command silent for SCRIPT_QUIET_MS while it sat at its prompt as long:
    /// Claude Code wakes a session when its command ends, so a day without a word from either is an end missed.
    pub(crate) fn background_left(&self, o: &Origin) -> (u64, Vec<String>) {
        let sid = o.session_id.as_str();
        if o.transcript_path.is_empty() || (o.hosted && !self.hosted_for(sid).running(sid)) {
            return (0, Vec::new());
        }
        let now = now_ms();
        let (ended, idle_since) = self.read(|st| (st.sessions.agent_ended_ms(sid), st.sessions.get(sid).filter(|s| s.state != "working").map_or(now, |s| s.since_ms)));
        let quiet_before = if now.saturating_sub(idle_since) >= SCRIPT_QUIET_MS { now - SCRIPT_QUIET_MS } else { 0 };
        let (n, scripts) = crate::steps::background_since(&o.transcript_path, ended, quiet_before);
        (n as u64, scripts)
    }

    /// A background task that failed after running a while (noted by its session's steps feed): on the
    /// session, so the window and the add-on can say so, and a notification like a stuck session's.
    fn note_task_failures(&self) {
        let failures = crate::steps::take_task_failures();
        if failures.is_empty() {
            return;
        }
        let told: Vec<(String, String, String, String)> = self.write(|st| {
            let mut told = vec![];
            for f in failures {
                let Some(s) = st.sessions.all().into_iter().find(|s| s.origin.transcript_path == f.path) else { continue };
                let sid = s.origin.session_id.clone();
                if st.sessions.set_task_failed(&sid, f.at_ms, &f.desc, &f.line) {
                    told.push((sid, s.project.clone(), f.desc, f.line));
                }
            }
            told
        });
        if told.is_empty() {
            return;
        }
        self.changed();
        if crate::config::flag("/notify/cold") {   // a heads-up, not a decision

            for (sid, project, desc, line) in told {
                self.notify_about_session(&format!("task-failed-{sid}"), &sid, &format!("{project}: background task failed"), &(if line.is_empty() { desc } else { line }));
            }
        }
    }

    /// Compacting (from Cue, its terminal, or on its own) until its transcript says it's done; given up after 15 minutes.
    fn watch_compacting(&self, now: u64) {
        let compacting = self.read(|st| st.sessions.compacting());
        // (session, whether it compacted, whether it failed: an error, or no end in 15 minutes)
        let compacted: Vec<(String, bool, bool)> = compacting.into_iter()
            .filter_map(|(sid, path, at)| match transcript::compact_outcome(&path, at) {
                Some(ok) => Some((sid, true, !ok)),
                None => (now.saturating_sub(at) > 15 * 60_000).then_some((sid, false, true)),
            })
            .collect();
        if compacted.is_empty() {
            return;
        }
        // A compact at its prompt (no turn to end): a message kept for it meanwhile goes now it's done.
        let send_kept: Vec<String> = self.write(|st| {
            let mut send_kept = vec![];
            for (sid, done, failed) in &compacted {
                // Failed: a Desk session is handed off instead (cache_tick).
                if *failed {
                    st.desk.run.compact_failed.insert(sid.clone(), now);
                } else {
                    st.desk.run.compact_failed.remove(sid);
                }
                if *done {
                    st.sessions.set_compacted(sid, now);
                    if st.sessions.held(sid).is_some() && st.sessions.state(sid).as_deref() != Some("working") {
                        send_kept.push(sid.clone());
                    }
                } else {
                    st.sessions.set_compacting(sid, 0);
                }
            }
            send_kept
        });
        self.changed();
        for sid in send_kept {
            self.send_held_soon(&sid, 500);
        }
        // A Desk's lead compacted between turns: its Desk's summary goes now, while nobody waits (#1362).
        for (sid, done, failed) in compacted {
            if done && !failed {
                self.later(0, move |h| h.desk_lead_compacted(&sid));
            }
        }
    }

    /// What the logs said as the refresh began, in the store: what each session is doing, its agents, and the
    /// queued messages it has taken since (into the running turn, or as the next prompt): no longer queued,
    /// so no "Queued" bubble pinned below the answer, and no Send now.
    fn put_reads(&self, reads: Reads, now: u64) {
        // Taken as the next turn's prompt only counts once the turn before it has had its say: the
        // queue is read the moment a turn ends, a hair before that turn's Stop, which moves it below the reply.
        let taken: Vec<String> = reads.queued.into_iter()
            .filter(|(_, h, path, q)| match transcript::read_state(h, path, &q.text, q.at_ms) {
                Some(transcript::Queued::Absorbed) => true,
                Some(transcript::Queued::Taken(at)) => at.map_or(true, |at| now.saturating_sub(at) > TAKEN_SETTLE_MS),
                _ => false,
            })
            .map(|(sid, _, _, _)| sid)
            .collect();
        let mut labels: Vec<&(String, (String, u64))> = vec![];
        let changed = self.write(|st| {
            for sid in &taken {
                st.sessions.set_queued(sid, None);
            }
            let any = reads.agents.iter().fold(!taken.is_empty(), |any, (sid, n)| st.sessions.set_agents(sid, *n) || any);
            let any = reads.gist.iter().fold(any, |any, (sid, g)| st.sessions.set_gist(sid, g) || any);
            let any = reads.edited.iter().fold(any, |any, (sid, at)| st.sessions.set_edited(sid, *at) || any);
            labels.extend(reads.doing.iter().filter(|(sid, (a, at))| st.sessions.read_doing(sid, a, *at)));
            any || !labels.is_empty()
        });
        for (sid, (doing, at)) in labels {
            super::doing::log_label(sid, "log", if doing.is_empty() { "Thinking…" } else { doing }, *at, now);
        }
        if changed {
            self.changed();
        }
    }
}

/// Written at `at` within the last minute before `now`: a session that did isn't stopped (#291).
pub(crate) fn wrote_lately(at: u64, now: u64) -> bool {
    now.saturating_sub(at) < 60_000
}

/// When the file at `path` was last written (ms since 1970), if it's there.
pub(crate) fn written_ms(path: &str) -> Option<u64> {
    let at = std::fs::metadata(path).and_then(|m| m.modified()).ok()?;
    at.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::transcript::iso;

    #[test]
    fn a_turn_cue_stopped_to_send_now_isnt_called_interrupted_and_one_you_stopped_is() {
        let dir = std::env::temp_dir().join(format!("cue-int-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _g = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("CUE_HOME", &dir);
        crate::db::reset();
        let hub = Hub::new(None);
        let interrupted = |sid: &str| -> Origin {
            let path = dir.join(format!("{sid}.jsonl"));
            let o = Origin { session_id: sid.into(), harness: "claude".into(), cwd: "/x/proj".into(), transcript_path: path.to_string_lossy().into(), ..Default::default() };
            hub.mark_state(&o, "working");
            // Stopped a second after it began: its log ends on the interrupt, nothing after it.
            let at = now_ms() - 1000;
            std::fs::write(&path, format!("{{\"type\":\"user\",\"timestamp\":\"{}\",\"message\":{{\"content\":\"on the pill\"}}}}\n{{\"type\":\"user\",\"timestamp\":\"{}\",\"message\":{{\"content\":[{{\"type\":\"text\",\"text\":\"[Request interrupted by user]\"}}]}}}}\n", iso(at - 500), iso(at))).unwrap();
            o
        };
        let cue_stopped = interrupted("now1");
        hub.write(|st| st.stopped_to_send.insert("now1".into(), now_ms()));   // ⌘↵: Cue's own Esc, your message on its way
        let lagging = interrupted("lag1");
        let you_stopped = interrupted("esc1");
        std::thread::sleep(std::time::Duration::from_millis(2300));
        hub.write(|st| st.active_at.insert("lag1".into(), now_ms()));   // its next message reached Cue; the log copy hasn't caught up
        hub.refresh_activity();
        let state = |o: &Origin| hub.read(|st| st.sessions.state(&o.session_id));
        assert_eq!(state(&cue_stopped).as_deref(), Some("working"), "Cue stopped it to send yours: still at work, no Interrupted card");
        assert_eq!(state(&lagging).as_deref(), Some("working"), "a message just reached it: the log copy is behind, not stopped");
        assert_eq!(state(&you_stopped).as_deref(), Some("waiting"), "you stopped it: Interrupted, waiting for you");
        assert!(hub.pending().iter().any(|i| i.origin.session_id == "esc1" && i.interrupted));
        assert!(!hub.pending().iter().any(|i| i.origin.session_id != "esc1"));
        std::env::remove_var("CUE_HOME");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
