//! What a session's current turn is doing: its changes, being stuck, compacting, a folder to trust,
//! retries, its latest step, and the background work it waits on.

use super::{helpers_words, Sessions};
use crate::model::{now_ms, Origin};

/// How long Cue can't hear a session before it says so.
const UNHEARD_AFTER_MS: u64 = 5_000;

impl Sessions {
    /// Working sessions whose log Cue reads for their latest step: (id, harness, log). Claude Code's
    /// transcript or Codex's rollout log; Pi reports its steps itself.
    pub fn working_transcripts(&self) -> Vec<(String, String, String)> {
        self.0.values()
            .filter(|s| s.state == "working" && matches!(s.origin.harness.as_str(), "claude" | "codex") && !s.origin.transcript_path.is_empty())
            .map(|s| (s.origin.session_id.clone(), s.origin.harness.clone(), s.origin.transcript_path.clone()))
            .collect()
    }

    /// Working Claude Code sessions in a tmux pane on this Mac, whose spinner word Cue reads off the pane: (id, pane).
    /// Never a machine's (a capture over SSH every couple of seconds costs too much) nor a hosted one's.
    pub fn spinner_panes(&self) -> Vec<(String, String)> {
        self.0.values()
            .filter(|s| s.state == "working" && s.origin.harness == "claude" && !s.origin.hosted && s.origin.machine.is_empty() && !s.origin.tmux_pane.is_empty())
            .map(|s| (s.origin.session_id.clone(), s.origin.tmux_pane.clone()))
            .collect()
    }

    /// The spinner word its terminal shows now ("": none). Only while it works. True when it changed.
    pub fn set_spinner(&mut self, session_id: &str, word: &str) -> bool {
        match self.0.get_mut(session_id) {
            Some(s) if s.spinner != word && (word.is_empty() || s.state == "working") => {
                s.spinner = word.to_string();
                true
            }
            _ => false,
        }
    }

    pub fn set_turn_base(&mut self, session_id: &str, base: Option<crate::changes::Base>) {
        if let Some(s) = self.0.get_mut(session_id) {
            if let Some(b) = &base {
                s.turn_from = Some(b.clone());
                if s.session_from.is_none() {
                    s.session_from = Some(b.clone());
                }
            }
            s.turn_base = base;
        }
    }

    /// The turn's starting point, taken (each turn's changes are worked out once).
    pub fn take_turn_base(&mut self, session_id: &str) -> Option<crate::changes::Base> {
        self.0.get_mut(session_id)?.turn_base.take()
    }

    /// The finished turn's changes, if it's still that turn (no new one started meanwhile).
    pub fn set_changes(&mut self, session_id: &str, changes: Option<crate::changes::Changes>) -> bool {
        match self.0.get_mut(session_id) {
            Some(s) if s.state != "working" && s.changes != changes => {
                s.changes = changes;
                true
            }
            _ => false,
        }
    }

    /// Stuck since `at_ms` (0: not, or no longer). True when it changed.
    pub fn set_stuck(&mut self, session_id: &str, at_ms: u64) -> bool {
        match self.0.get_mut(session_id) {
            Some(s) if s.stuck_ms != at_ms && (at_ms == 0 || s.state == "working") => {
                s.stuck_ms = at_ms;
                true
            }
            _ => false,
        }
    }

    /// Whether its log has been written at all (#2051): shown only with `stuck_ms`. True when it changed.
    pub fn set_stuck_no_log(&mut self, session_id: &str, no_log: bool) -> bool {
        match self.0.get_mut(session_id) {
            Some(s) if s.stuck_no_log != no_log => {
                s.stuck_no_log = no_log;
                true
            }
            _ => false,
        }
    }

    /// Compacting since `at_ms` (0: done).
    pub fn set_compacting(&mut self, session_id: &str, at_ms: u64) {
        if let Some(s) = self.0.get_mut(session_id) {
            s.compacting_ms = at_ms;
        }
    }

    /// Its compaction finished at `at_ms`.
    pub fn set_compacted(&mut self, session_id: &str, at_ms: u64) {
        if let Some(s) = self.0.get_mut(session_id) {
            s.compacting_ms = 0;
            s.compacted_ms = at_ms;
            s.context_pct = 0; // its context is a summary now: known again at its next turn's end
            // Mid-turn, it goes on from the summary: what it did before it is over (#2038).
            if !s.doing.is_empty() {
                (s.doing, s.doing_ms) = ("Thinking…".into(), at_ms);
            }
            s.heard_ms = at_ms;
        }
    }

    /// Since when it's been compacting (0: it isn't).
    pub fn compacting_since(&self, session_id: &str) -> u64 {
        self.0.get(session_id).map_or(0, |s| s.compacting_ms)
    }

    /// The sessions compacting now: (session id, transcript, since when).
    pub fn compacting(&self) -> Vec<(String, String, u64)> {
        self.0.values().filter(|s| s.compacting_ms > 0).map(|s| (s.origin.session_id.clone(), s.origin.transcript_path.clone(), s.compacting_ms)).collect()
    }

    /// Its latest step, if it changed and belongs to this turn. `at_ms` is when the step was written
    /// (0 = now): a step from before it started working is the last turn's, read before the new
    /// prompt reached the log, so it's ignored. True when it changed.
    /// A working session's retry (None: it isn't retrying). True if that changed anything.
    /// While it retries its label is only the retry's line (#2043), timed from its first try; once it gets through, it's
    /// thinking about its reply until its stream or log says more.
    pub fn set_retry(&mut self, session_id: &str, retry: Option<crate::logs::usage::Retry>) -> bool {
        let Some(s) = self.0.get_mut(session_id) else { return false };
        // Waiting for its connection, its log's last line (the failure) says nothing new (#2126).
        if retry.is_none() && s.waits_for_link() {
            return false;
        }
        let was = s.retry.as_ref().map(|r| (r.line(), r.since_ms));
        match retry {
            None if was.is_some() => {
                s.retry = None;
                if was.is_some_and(|(line, _)| s.doing == line) {
                    s.doing = "Thinking…".into();
                    s.doing_ms = now_ms();
                }
                true
            }
            Some(mut r) if s.state == "working" => {
                r.since_ms = was.as_ref().map(|w| w.1).filter(|at| *at > 0).unwrap_or_else(now_ms);
                if s.retry.as_ref() == Some(&r) {
                    return false;
                }
                let line = r.line();
                s.retry = Some(r);
                if s.doing != line {
                    (s.doing, s.doing_ms) = (line.clone(), now_ms());
                    let at = s.doing_ms;
                    // A crew member that's a session of its own: its row in its lead's crew says so too.
                    self.crew_member_doing(session_id, &line, at);
                }
                true
            }
            _ => false,
        }
    }

    pub fn set_doing(&mut self, session_id: &str, doing: &str, at_ms: u64) -> bool {
        match self.0.get_mut(session_id) {
            // Retrying, it's doing nothing but that (#2043): its log's last step ("Thinking…") isn't what it does.
            Some(s) if s.retry.is_some() => false,
            Some(s) if s.state == "working" && s.doing != doing && (at_ms == 0 || at_ms + 1500 >= s.since_ms) => {
                s.doing = doing.to_string();
                s.doing_ms = if at_ms == 0 { now_ms() } else { at_ms };
                let at = s.doing_ms;
                // A crew member that's a session of its own (#1711): its row in its lead's crew says so too.
                self.crew_member_doing(session_id, doing, at);
                true
            }
            _ => false,
        }
    }

    /// `set_doing` from its log's newest line, written at `at_ms`; "": nothing of this turn since your message or a
    /// compaction, so it's thinking about that. Not while its live stream says what it does, which is ahead of the log.
    pub fn read_doing(&mut self, session_id: &str, doing: &str, at_ms: u64) -> bool {
        let Some(s) = self.0.get_mut(session_id).filter(|s| s.state == "working" && at_ms + 1500 >= s.since_ms) else {
            // A line with no time of its own is taken as now.
            let live = self.0.get(session_id).is_some_and(|s| s.doing_live);
            return at_ms == 0 && !live && !doing.is_empty() && self.set_doing(session_id, doing, 0);
        };
        if s.line_ms != at_ms {
            s.line_ms = at_ms;
            // A machine's line by when it got here: its clock isn't this Mac's.
            s.heard_ms = s.heard_ms.max(if s.origin.machine.is_empty() { at_ms } else { now_ms() });
        }
        if s.doing_live || doing.is_empty() && s.doing.is_empty() {
            return false;
        }
        self.set_doing(session_id, if doing.is_empty() { "Thinking…" } else { doing }, at_ms)
    }

    /// What its live stream says it does now (None: more of the same). True when the label changed.
    pub fn live_doing(&mut self, session_id: &str, doing: Option<&str>, now: u64) -> bool {
        let Some(s) = self.0.get_mut(session_id).filter(|s| s.state == "working") else { return false };
        s.heard_ms = now;
        let Some(doing) = doing else { return false };
        s.doing_live = true;
        self.got_through(session_id);
        self.set_doing(session_id, doing, now)
    }

    /// Quiet since `at_ms` (0: it isn't). True when it changed.
    pub fn set_quiet(&mut self, session_id: &str, at_ms: u64) -> bool {
        match self.0.get_mut(session_id) {
            Some(s) if s.quiet_ms != at_ms => {
                s.quiet_ms = at_ms;
                true
            }
            _ => false,
        }
    }

    /// What Cue can't hear it through now ("": it hears it), said once it's been so for UNHEARD_AFTER_MS. True when
    /// what's said changed.
    pub fn set_unheard(&mut self, session_id: &str, what: &str, now: u64) -> bool {
        let Some(s) = self.0.get_mut(session_id) else { return false };
        if what.is_empty() {
            s.unheard_seen_ms = 0;
        } else if s.unheard_seen_ms == 0 {
            s.unheard_seen_ms = now;
        }
        let say = !what.is_empty() && now.saturating_sub(s.unheard_seen_ms) >= UNHEARD_AFTER_MS;
        let (what, since) = if say { (what, s.unheard_seen_ms) } else { ("", 0) };
        if s.unheard == what && s.unheard_ms == since {
            return false;
        }
        (s.unheard, s.unheard_ms) = (what.to_string(), since);
        true
    }

    /// Session `session_id` changed a file at `at_ms` (#1756); true when that's later than the last one known.
    pub fn set_edited(&mut self, session_id: &str, at_ms: u64) -> bool {
        match self.0.get_mut(session_id) {
            Some(s) if at_ms > s.edited_ms => {
                s.edited_ms = at_ms;
                true
            }
            _ => false,
        }
    }

    /// What working session `session_id` is doing now in its own words (#1350); true when that changed.
    pub fn set_gist(&mut self, session_id: &str, gist: &str) -> bool {
        match self.0.get_mut(session_id) {
            Some(s) if s.state == "working" && s.gist != gist => {
                s.gist = gist.to_string();
                true
            }
            _ => false,
        }
    }

    pub fn set_limit(&mut self, session_id: &str, limit: Option<crate::logs::usage::Limit>) {
        if let Some(s) = self.0.get_mut(session_id) {
            s.limit = limit;
        }
    }

    pub fn set_driven_by(&mut self, session_id: &str, by: &str) {
        if let Some(s) = self.0.get_mut(session_id) {
            s.driven_by = by.to_string();
        }
    }

    /// How many background agents it waits on (see `helpers`); as "agent" state's driver when some.
    pub fn set_helpers(&mut self, session_id: &str, n: u64) -> bool {
        match self.0.get_mut(session_id) {
            Some(s) if s.helpers != n => {
                s.helpers = n;
                s.driven_by = helpers_words(n);
                if n == 0 {
                    s.helpers_stuck_ms = 0;
                }
                true
            }
            _ => false,
        }
    }

    /// Its background agents all quiet with nothing open since `at_ms` (0: one is at work, #2049). Whether it changed.
    pub fn set_helpers_stuck(&mut self, session_id: &str, at_ms: u64) -> bool {
        match self.0.get_mut(session_id) {
            Some(s) if s.helpers_stuck_ms != at_ms && (at_ms == 0 || s.state == "agent") => {
                s.helpers_stuck_ms = at_ms;
                true
            }
            _ => false,
        }
    }

    /// The quiet agents it was last told about (#2125); empty for one unknown.
    pub fn quiet_told(&self, session_id: &str) -> super::quiet::Told {
        self.0.get(session_id).map(|s| s.quiet_told.clone()).unwrap_or_default()
    }

    /// It was just told its agents `ids`, last heard of at `heard_ms`, look stuck: once more than before, not answered.
    pub fn told_quiet(&mut self, session_id: &str, heard_ms: u64, ids: Vec<String>) {
        if let Some(s) = self.0.get_mut(session_id) {
            s.quiet_told = super::quiet::Told { heard_ms, times: s.quiet_told.times + 1, ids, answered: false };
        }
    }

    /// Sessions at their prompt while their background agents work: (id, origin).
    /// How many background tasks it runs (agents and shell commands). True when it changed.
    pub fn set_background(&mut self, session_id: &str, n: u64) -> bool {
        match self.0.get_mut(session_id) {
            Some(s) if s.background != n => {
                s.background = n;
                true
            }
            _ => false,
        }
    }

    /// What its background shell commands still running do (see `running`), as its turn ends at its prompt.
    /// How many run (`scripts`) too. True when either changed.
    pub fn set_running(&mut self, session_id: &str, scripts: &[String]) -> bool {
        let Some(s) = self.0.get_mut(session_id) else { return false };
        let (words, n) = (running_words(scripts), scripts.len() as u64);
        let changed = s.running != words || s.scripts != n;
        (s.running, s.scripts) = (words, n);
        changed
    }

    /// Its agent's process ended at `now` (closed, put to rest, or a new one started in its place): its teammates in
    /// that process stopped with it, and so did its background commands (`agent_ended_ms`).
    pub fn process_ended(&mut self, session_id: &str, now: u64) {
        if let Some(s) = self.0.get_mut(session_id) {
            s.agent_ended_ms = now;
        }
        self.team_process_ended(session_id, now);
    }

    /// When its agent's process last ended (see `agent_ended_ms`); 0 when never, or no such session.
    pub fn agent_ended_ms(&self, session_id: &str) -> u64 {
        self.0.get(session_id).map_or(0, |s| s.agent_ended_ms)
    }

    /// Sessions at their prompt (not at work, not waiting on their background agents) with background tasks still
    /// running as their turn ended: their counts are followed till those end. One with no log to read them from too
    /// (#1732, an older Pi's saved record): nothing can say it runs anything, so its counts go. And one whose words say
    /// something runs with no count beside them (a record saved before Cue counted them: read back, its count is 0).
    pub fn with_scripts(&self) -> Vec<Origin> {
        self.0.values().filter(|s| s.state != "working" && !(s.state == "agent" && s.helpers > 0) && (s.scripts > 0 || s.background > 0 || !s.running.is_empty())).map(|s| s.origin.clone()).collect()
    }

    /// A background task of its failed after a while (`at_ms`: when): noted on the session. True when new.
    pub fn set_task_failed(&mut self, session_id: &str, at_ms: u64, desc: &str, line: &str) -> bool {
        match self.0.get_mut(session_id) {
            // Only one newer than any told before: the same failure read again (a restart reads the transcript
            // anew; the line above may have been cleared since) isn't news.
            Some(s) if at_ms > s.task_told_ms.max(s.task_failed_ms) => {
                s.task_failed_ms = at_ms;
                s.task_told_ms = at_ms;
                s.task_failed = desc.to_string();
                s.task_failed_line = line.to_string();
                true
            }
            _ => false,
        }
    }

    /// Claude Code sessions with a transcript, for their agent count: (id, transcript, at work: working or waiting on
    /// its agents).
    pub fn agent_transcripts(&self) -> Vec<(String, String, bool)> {
        self.0.values().filter(|s| s.origin.harness == "claude" && !s.origin.transcript_path.is_empty())
            .map(|s| (s.origin.session_id.clone(), s.origin.transcript_path.clone(), s.state == "working" || s.state == "agent")).collect()
    }

    /// Its agent count (see `agents`). True when it changed.
    pub fn set_agents(&mut self, session_id: &str, n: u64) -> bool {
        match self.0.get_mut(session_id) {
            Some(s) if s.agents != n => {
                s.agents = n;
                true
            }
            _ => false,
        }
    }

    /// At its prompt waiting on another agent (its background agents, or the agent driving it), as "agent" state
    /// says; kept while one of them asks you something.
    pub fn waits_on_agents(&self, session_id: &str) -> bool {
        self.0.get(session_id).is_some_and(|s| s.helpers > 0 || !s.driven_by.is_empty())
    }

    pub fn with_helpers(&self) -> Vec<Origin> {
        self.0.values().filter(|s| s.state == "agent" && s.helpers > 0).map(|s| s.origin.clone()).collect()
    }
}

/// Background shell commands as one plain line (#435): "Running tests…", "Building…", "Installing…", "Landing…", else what the
/// first does ("Running in the background: Start the dev server"). "" for none.
pub fn running_words(scripts: &[String]) -> String {
    let Some(first) = scripts.first() else { return String::new() };
    let all = scripts.join(" ").to_lowercase();
    if all.contains("test") || all.contains("spec") {
        "Running tests…".into()
    } else if ["build", "compil", "check"].iter().any(|w| all.contains(w)) {
        "Building…".into()
    } else if all.contains("install") {
        "Installing…".into()
    } else if all.contains("land") || all.contains("merge") {
        "Landing…".into()
    } else {
        format!("Running in the background: {}", first.chars().take(120).collect::<String>())
    }
}
