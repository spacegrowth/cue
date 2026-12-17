//! Free days when nothing fails (#1408, docs/reviews/bug-loop-approach.md A7). A loop that only reports, whose checks
//! page lists only checks a command tests, starts with no session: Cue runs its check command itself (twice when it
//! fails, as loop_twice.rs does) and reads its watched log. All green: the run ends "Nothing failed" without a session.
//! Flaky, or only its log's rules flagged lines: the Desk lead is told as at any run's end (loop_report.rs), Cue's own
//! lines being whole already. A check that fails twice starts the session, told what failed, to find out why.
//! A page with a check that needs a session to try starts one as before.

use crate::db::{self, Run};
use crate::hub::*;
use crate::loop_check::Checked;
use super::runner::{first_message, plural};

/// Whether loop `l`, started in a new session in `cwd`, runs its checks first: it only reports, its check command can
/// run here or it watches a log, and its checks page reads, with no check on it that needs a session.
pub(crate) fn checks_first(l: &db::Loop, cwd: &str) -> bool {
    let cmd = !l.check_cmd.trim().is_empty() && crate::loop_check::runnable(&l.check_cmd, cwd).is_ok();
    l.more.report
        && (cmd || !l.more.watch_log.trim().is_empty())
        && !l.more.checks.trim().is_empty()
        && super::loop_checks::needing_a_session(cwd, &l.more.checks).is_ok_and(|s| s.is_empty())
}

/// What the run shows while Cue runs its checks before any session.
fn first_step(run: &Run) -> String {
    if run.check_cmd.is_empty() { "reading its log; no session yet".into() } else { format!("running {}; no session yet", run.check_cmd) }
}

impl Hub {
    /// Run `run` (just kept, with no session) checks first: kept as checking, its check runs off this thread.
    pub(super) fn loop_checks_first(&self, mut run: Run) -> Run {
        run.status = "checking".into();
        run.step = first_step(&run);
        self.loop_save(&run);
        let id = run.id.clone();
        self.later(0, move |h| h.loop_check_first(&id));
        self.loops_changed();
        run
    }

    /// Run `id`'s checks before any session (also after a restart that found it checking): green ends it there,
    /// red starts its session.
    pub(super) fn loop_check_first(self: &std::sync::Arc<Self>, id: &str) {
        let Some(run) = db::run(id).filter(|r| r.status == "checking" && r.session_id.is_empty()) else { return };
        let Some(_checking) = super::loop_decisions::Claim::take(format!("check:{id}:first")) else { return };
        let judged = run.check_cmd.is_empty();
        let (checked, flaky) = if judged {
            (Checked { exit: Some(0), ..Default::default() }, None)
        } else {
            super::loop_twice::check_again(&run, crate::loop_check::run_for_loop(&run.cwd, &run.check_cmd, run.time_min))
        };
        // Read again: Stop may have come while it ran.
        let Some(mut run) = db::run(id).filter(|r| r.status == "checking") else { return self.loops_changed() };
        if checked.pass() {
            super::loop_round::note_check(&mut run, &checked, judged, &[], String::new(), now_ms());
            self.loop_report(run, &checked, flaky.as_ref(), judged, None);
        } else {
            self.loop_lead_for(run, &checked);
        }
        self.loops_changed();
    }

    /// Run `run`'s check failed twice before any session: its session starts now, told what failed.
    fn loop_lead_for(self: &std::sync::Arc<Self>, mut run: Run, checked: &Checked) {
        let Some(l) = db::loops().into_iter().find(|l| l.id == run.loop_id) else {
            return self.loop_stop_as(run, "error", "Its check failed, and its loop is gone, so no session was started to look into it.");
        };
        let sid = match crate::ipc::start_lead(self, &l, &run.cwd) {
            Ok(sid) => sid,
            Err(e) => return self.loop_stop_as(run, "error", &format!("Its check failed, and Cue couldn't start a session to look into it: {e}")),
        };
        let log = self.read(|st| st.sessions.origin(&sid)).map(|o| o.transcript_path).unwrap_or_default();
        run.log_at = std::fs::metadata(&log).map(|m| m.len()).unwrap_or(0);
        run.cost_seen = self.read(|st| st.costs.get(&sid).copied()).unwrap_or(0.0);
        run.session_id = sid;
        run.status = "working".into();
        run.step = "working on it".into();
        self.loop_save(&run);
        let text = format!("{}{}", first_message(&run, self.loop_crew_lines(&run)), failed_words(&run, checked));
        if let Err(e) = self.loop_send(&run, &text, crate::sessions::Kind::Brief) {
            self.loop_stop_as(run, "error", &format!("Couldn't send round 1 to the lead: {e}"));
        }
    }
}

/// What a lead started for a failed check is told of it: Cue ran it twice, what failed, the end of its output.
fn failed_words(run: &Run, c: &Checked) -> String {
    let exit = c.exit.map_or("it was ended".to_string(), |e| format!("exit {e}"));
    let failing = match c.failing.len() {
        0 => String::new(),
        n => format!("; {n} failing test{}: {}", plural(n as u32), c.failing.join(", ")),
    };
    format!(
        "\n\nBefore starting you, Cue ran `{}` in {} and it failed twice ({exit}{failing}). The end of its output:\n\n```\n{}\n```\n\nStart from what failed: find out why, and write a FOUND line for each problem.",
        run.check_cmd, run.cwd, c.tail
    )
}
