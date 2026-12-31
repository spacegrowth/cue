//! A round's end (runner.rs): its check, the gates its files can hit, the reviewer, green and the commit, and the
//! stops that wait for you.

use crate::hub::*;
use super::loop_spend::usd;
use crate::db::{self, Round, Run};
use super::runner::*;

impl Hub {
    /// The round's work is done: Cue runs the check.
    pub(super) fn loop_to_check(&self, mut run: Run) {
        // The turn that handed the round to its check: what the round keeps as its story stays.
        if let Some(r) = run.rounds.iter_mut().find(|r| r.n == run.round) {
            r.said_wip = false;
        }
        run.status = "checking".into();
        run.step = checking_step(&run);
        self.loop_save(&run);
        let id = run.id.clone();
        self.later(0, move |h| h.loop_check(&id));
    }

    /// The check, run for `id`'s round (off the hub's threads: it can take minutes), and what follows from it: a
    /// stop, the reviewer (green), or the next round (red).
    pub(crate) fn loop_check(self: &std::sync::Arc<Self>, id: &str) {
        let Some(run) = db::run(id).filter(|r| r.status == "checking") else { return };
        // No session yet: its checks run first, before one starts (loop_free.rs, #1408).
        if run.session_id.is_empty() {
            return self.loop_check_first(id);
        }
        // One check per round: a second trigger while it runs does nothing.
        let Some(_checking) = super::loop_decisions::Claim::take(format!("check:{id}:{}", run.round)) else { return };
        // A decision still waits for you (a teammate's, or one that came as its turn ended): nothing is checked past it.
        if run.decisions.iter().any(super::loop_decisions::asking) {
            self.loop_stop_decide(run);
            return self.loops_changed();
        }
        // No check command (you chose the reviewer): nothing runs in a shell; the reviewer is the gate.
        let judged = run.check_cmd.is_empty();
        let checked = if judged { crate::loop_check::Checked { exit: Some(0), ..Default::default() } } else { crate::loop_check::run_for_loop(&run.cwd, &run.check_cmd, run.time_min) };
        // Fail twice (#1406): a report run's failing check is run once more; passing then, it's told as flaky.
        let (checked, flaky) = if run.report && !judged { super::loop_twice::check_again(&run, checked) } else { (checked, None) };
        // Its teammates' own worktrees as git has them now: a shell command's file there left no edit call.
        self.team_rescan(&run.session_id);
        // Read again: Stop may have come while it ran. The result is the round's either way.
        let Some(mut run) = db::run(id) else { return };
        let now = now_ms();
        let base: Option<crate::changes::Base> = run.base.clone().and_then(|b| serde_json::from_value(b).ok());
        run.changes = self.loop_changes(&run);
        let files: Vec<String> = changed_files(&run);
        let diff = base.as_ref().map(crate::changes::loops::diff_hash).unwrap_or_default();
        note_check(&mut run, &checked, judged, &files, diff, now);
        if run.status != "checking" {
            self.loop_save(&run);
            return self.loops_changed();
        }
        if run.report {
            // It only finds and reports: no reviewer, no next round; what it found goes to the Desk lead. A gate its
            // folder's files hit doesn't stop that (#994): it changes nothing itself, so they're often another
            // session's in the same folder; the lead is told of them beside what it found.
            let changed = self.loop_gate(&run, &files).map(|g| g.why);
            self.loop_report(run, &checked, flaky.as_ref(), judged, changed.as_deref());
        } else if let Some(g) = self.loop_gate(&run, &files) {
            self.loop_gate_stop(run, g);
        } else if checked.pass() {
            self.loop_after_green(run);
        } else if run.round >= run.max_rounds {
            let why = format!("Used its {} round{} before the check passed.", run.max_rounds, plural(run.max_rounds));
            self.loop_stop_as(run, "rounds", &why);
        } else if let Some(why) = no_progress(&run) {
            self.loop_stop_as(run, "progress", &why);
        } else {
            self.loop_red(run, &checked, now);
        }
        self.loops_changed();
    }

    /// The check failed with rounds left: the next round, its message the failing output (or held, paused before it
    /// as you asked).
    pub(super) fn loop_red(&self, mut run: Run, checked: &crate::loop_check::Checked, now: u64) {
        let msg = round_message(next_round(&mut run, now, checked), checked);
        if run.pause_next {
            // Paused before this round, as you asked: its message waits for Resume (loop_carry_on).
            run.pause_next = false;
            run.held_round = msg;
            run.status = "paused".into();
            run.why = format!("You paused it before round {}.", run.round);
            run.step = String::new();
            return self.loop_save(&run);
        }
        let (msg, changes) = self.loop_with_changes(&run, msg);
        run.step = format!("fixing{}", checked.failed.filter(|n| *n > 0).map(|n| format!(" {n} failing test{}", plural(n))).unwrap_or_default());
        self.loop_save(&run);
        if let Err(e) = self.loop_send_round(&run, &msg, changes) {
            let why = format!("Couldn't send round {} to the lead: {e}", run.round);
            self.loop_stop_as(run, "error", &why);
        }
    }

    /// A round's files hit gate `g`: the run stops on it.
    pub(super) fn loop_gate_stop(&self, mut run: Run, g: Gate) {
        // What its lead called reversible that this stop is about is one-way, Cue's word.
        if matches!(g.kind, "outside" | "tests" | "scope") {
            self.loop_mark_one_way(&run.id, &g.files, match g.kind { "outside" => "it changed files outside the loop's folder", "tests" => "it took tests out", _ => "it changed files outside the loop's scope" });
        }
        run.stop_files = g.files;
        run.stop_with = g.with;
        run.stop_with_id = g.with_id;
        self.loop_stop_as(run, g.kind, &g.why);
    }

    /// The round's `files` (its folder's), and what its lead's teammates changed in worktrees of their own since it
    /// started: their files are the loop's as much as its folder's.
    pub(super) fn loop_and_worktree_files(&self, run: &Run, files: &[String]) -> Vec<String> {
        let mut all: Vec<String> = files.to_vec();
        for t in self.read(|st| st.sessions.team(&run.session_id)).into_iter().filter(|t| !t.worktree.is_empty() && t.in_team() && t.started_ms >= run.created_ms) {
            for f in t.files {
                if !all.contains(&f) {
                    all.push(f);
                }
            }
        }
        all
    }

    /// The stops a round's files can hit, in order: shared with another loop or a team you drive, a teammate in
    /// another's files, out of scope, tests changed. (kind, why, the files, who else) or None.
    pub(super) fn loop_gate(&self, run: &Run, files: &[String]) -> Option<Gate> {
        let mine = |f: &&String| !run.allowed.contains(f);
        // Outside its folder: never the loop's to change, and Discard can't put it back.
        let out: Vec<String> = run.outside.iter().filter(mine).cloned().collect();
        if !out.is_empty() {
            return Some(Gate::of("outside", format!("It changed {} outside the loop's folder {}.", files_words(&out), run.cwd), out));
        }
        if let Some(g) = self.loop_gate_shared(run, files) {
            return Some(g);
        }
        // Its teammates: each in its own files only.
        if !run.mates.is_empty() {
            for t in self.read(|st| st.sessions.team(&run.session_id)) {
                let Some(own) = run.mates.iter().find(|m| m.name == t.name) else { continue };
                for m in run.mates.iter().filter(|m| m.name != t.name) {
                    let theirs: Vec<String> = t.files.iter().filter(|f| !run.allowed.contains(f)).filter(|f| m.files.iter().any(|g| db::glob_match(g, f)) && !own.files.iter().any(|g| db::glob_match(g, f))).cloned().collect();
                    if !theirs.is_empty() {
                        return Some(Gate { kind: "scope", why: format!("Teammate {} changed {} that {} owns.", t.name, files_words(&theirs), m.name), files: theirs, with: m.name.clone(), with_id: String::new() });
                    }
                }
            }
        }
        if !run.scope.is_empty() {
            let all = self.loop_and_worktree_files(run, files);
            let out: Vec<String> = db::outside(all.iter().filter(mine).map(String::as_str), &run.scope);
            if !out.is_empty() {
                return Some(Gate::of("scope", format!("It changed {} outside the loop's scope.", files_words(&out)), out));
            }
        }
        tests_gate(run)
    }

    /// Shared: another run in the same folder, or a teammate of a lead there you drive, has these files open.
    pub(super) fn loop_gate_shared(&self, run: &Run, files: &[String]) -> Option<Gate> {
        let mine = |f: &&String| !run.allowed.contains(f);
        for other in db::runs().into_iter().filter(|r| r.id != run.id && r.cwd == run.cwd && (r.active() || r.status == "paused")) {
            let both: Vec<String> = files.iter().filter(mine).filter(|f| changed_files(&other).contains(f)).cloned().collect();
            if !both.is_empty() {
                let who = format!("{} · loop · round {}", other.goal, other.round);
                return Some(Gate { kind: "shared", why: format!("It changed {} that {} is changing too.", files_words(&both), other.goal), files: both, with: who, with_id: other.id.clone() });
            }
        }
        let leads: Vec<_> = self.read(|st| st.sessions.all()).into_iter().filter(|s| s.origin.session_id != run.session_id && s.origin.cwd == run.cwd).collect();
        for s in leads {
            for t in s.team.iter().filter(|t| t.worktree.is_empty() && !matches!(t.state.as_str(), "committed" | "aside")) {
                let both: Vec<String> = files.iter().filter(mine).filter(|f| t.files.contains(f)).cloned().collect();
                if !both.is_empty() {
                    let lead = self.session_name(&s.origin.session_id);
                    let who = format!("{} · {lead}'s crew", t.name);
                    return Some(Gate { kind: "shared", why: format!("It changed {} that {who} is changing too.", files_words(&both)), files: both, with: who, with_id: format!("team:{}:{}", s.origin.session_id, t.call) });
                }
            }
        }
        None
    }

    /// The check passed: the reviewer reads it (when the loop has one), else it's green.
    pub(super) fn loop_after_green(&self, mut run: Run) {
        if self.loop_change_waits(&run.id) {
            // A change of yours to one of its decisions waits: that's the next round, before any review.
            return self.loop_change_round(run);
        }
        if run.reviewer_model == "off" && !run.check_cmd.is_empty() {
            return self.loop_green(run);
        }
        run.status = "reviewing".into();
        run.step = "the reviewer is reading the diff".into();
        self.loop_save(&run);
        let id = run.id.clone();
        self.later(0, move |h| h.loop_review(&id));
    }

    /// The reviewer's pass over the run (off the hub's threads), and what follows: green, another round for its
    /// blocking findings, or a stop (a wrong premise; the same blocking finding twice; out of rounds).
    pub(crate) fn loop_review(&self, id: &str) {
        let Some(run) = db::run(id).filter(|r| r.status == "reviewing") else { return };
        // One reviewer per round: a second trigger while it reads (Retry review twice, Cue's restart) does nothing.
        let Some(_reviewing) = super::loop_decisions::Claim::take(format!("review:{id}:{}", run.round)) else { return };
        let log = self.read(|st| st.sessions.origin(&run.session_id)).map(|o| o.transcript_path).unwrap_or_default();
        let review = super::loop_review::review(&run, &log);
        let Some(mut run) = db::run(id) else { return };
        super::loop_spend::add_review_spend(&mut run, review.usd);
        run.tokens += review.tokens;
        let blocking: Vec<String> = review.blocking().iter().map(|f| finding_key(f)).collect();
        let premise_ok = review.premise_ok;
        let premise = review.premise.clone();
        let failed = review.error.clone();
        self.loop_flag_risky(id, &review.risky);
        if let Some(r) = run.rounds.iter_mut().find(|r| r.n == run.round) {
            r.review = Some(review.clone());
            // With no check command, the reviewer's verdict is the round's pass.
            if run.check_cmd.is_empty() && failed.is_empty() {
                r.pass = Some(blocking.is_empty() && premise_ok);
            }
        }
        if run.status != "reviewing" {
            self.loop_save(&run);
            return self.loops_changed();
        }
        let before: Vec<String> = run.rounds.iter().filter(|r| r.n < run.round).filter_map(|r| r.review.as_ref()).last().map(|r| r.blocking().iter().map(|f| finding_key(f)).collect()).unwrap_or_default();
        if !failed.is_empty() {
            // A reviewer that couldn't run is never a pass: it waits for you (Retry review, Commit anyway, Stop).
            self.loop_stop_as(run, "reviewer", &format!("The reviewer couldn't run: {}", first_line(&failed)));
        } else if !premise_ok {
            let why = format!("The reviewer says the premise is wrong: {}", if premise.is_empty() { "it does what the goal says, not what it meant." } else { premise.as_str() });
            self.loop_stop_as(run, "premise", &why);
        } else if blocking.is_empty() {
            self.loop_green(run);
        } else if blocking.iter().any(|b| before.contains(b)) {
            self.loop_stop_as(run, "progress", "The reviewer returned the same blocking finding twice.");
        } else if run.spent_usd >= run.spend_usd && run.spend_usd > 0.0 {
            let why = format!("It used its {} before the reviewer was satisfied.", usd(run.spend_usd));
            self.loop_stop_as(run, "spend", &why);
        } else if run.round >= run.max_rounds {
            let why = format!("Used its {} round{}; the reviewer still has {} blocking finding{}.", run.max_rounds, plural(run.max_rounds), blocking.len(), plural(blocking.len() as u32));
            self.loop_stop_as(run, "rounds", &why);
        } else {
            self.loop_review_round(run, &review, blocking.len());
        }
        self.loops_changed();
    }

    /// The reviewer found `blocking` findings with rounds left: the next round, to fix them.
    pub(super) fn loop_review_round(&self, mut run: Run, review: &db::Review, blocking: usize) {
        let found = review_message(review);
        let now = now_ms();
        run.round += 1;
        run.rounds.push(Round { n: run.round, started_ms: now, ..Default::default() });
        run.status = "working".into();
        run.step = format!("fixing {} finding{}", blocking, plural(blocking as u32));
        let msg = if run.check_cmd.is_empty() {
            format!("Round {} of {}: the reviewer found {} blocking (it judges whether it's done: {}):\n\n{found}\n\nFix them, then end your turn; the reviewer looks again.", run.round, run.max_rounds, blocking, run.done_when)
        } else {
            format!("Round {} of {}: `{}` passes, but the reviewer found {} blocking:\n\n{found}\n\nFix them, then end your turn; Cue runs the check and the reviewer again.", run.round, run.max_rounds, run.check_cmd, blocking)
        };
        let (msg, changes) = self.loop_with_changes(&run, msg);
        self.loop_save(&run);
        if let Err(e) = self.loop_send_round(&run, &msg, changes) {
            let why = format!("Couldn't send round {} to the lead: {e}", run.round);
            self.loop_stop_as(run, "error", &why);
        }
    }

    /// Green: it waits for you, or (the loop says so, no sign-off path was touched, and it's not on main or master)
    /// the lead is asked to commit on the branch.
    pub(super) fn loop_green(&self, mut run: Run) {
        if self.loop_change_waits(&run.id) {
            return self.loop_change_round(run);
        }
        run.changes = self.loop_changes(&run);
        run.step = String::new();
        run.signoff_hit = changed_files(&run).into_iter().filter(|f| run.signoff.iter().any(|g| db::glob_match(g, f))).collect();
        self.loop_mark_one_way(&run.id, &run.signoff_hit, "it touches a sign-off path");
        let (branch, _) = crate::changes::loops::branch_and_head(&run.cwd);
        let on_main = branch.is_empty() || branch == "main" || branch == "master";
        // Its work ended here, green: a commit that lands later is its own time (`committed_ms`).
        run.ended_ms = Some(now_ms());
        if run.on_green == "commit" && !on_main && run.signoff_hit.is_empty() {
            self.loop_ask_commit(run, &branch);
            return;
        }
        run.status = "green".into();
        run.why = if run.on_green != "commit" {
            String::new()
        } else if !run.signoff_hit.is_empty() {
            format!("It touched a sign-off path ({}): committing waits for you.", run.signoff_hit.join(", "))
        } else {
            format!("It's on {}: committing there waits for you.", if branch.is_empty() { "no branch".to_string() } else { branch })
        };
        // Green only if no change of yours to a decision came in since the look above (decided under the run's hold,
        // as loop_change writes one): else that change is the next round.
        match db::save_run_unless(&run, |kept| kept.decisions.iter().any(super::loop_decisions::waiting)) {
            Err(kept) => return self.loop_change_round(Run { decisions: kept.decisions, status: "working".into(), ended_ms: None, why: String::new(), ..run }),
            Ok(None) => eprintln!("cue: couldn't save loop run {}", run.id),
            Ok(Some(_)) => {}
        }
        self.inbox_run_ended(&run);
        self.notify_about(&format!("loop:{}", run.id), "Loop done: the check passes", &run.goal);
    }

    /// The lead asked to commit what the loop changed, on `branch`.
    pub(super) fn loop_ask_commit(&self, mut run: Run, branch: &str) {
        run.status = "committing".into();
        run.step = format!("committing on {branch}");
        run.branch = branch.to_string();
        run.head = crate::changes::loops::branch_and_head(&run.cwd).1;
        self.loop_save(&run);
        let text = commit_message(&run, branch);
        if let Err(e) = self.loop_send(&run, &text, crate::sessions::Kind::Nudge) {
            run.status = "green".into();
            run.why = format!("Couldn't ask it to commit: {e}");
            self.loop_save(&run);
            self.inbox_run_ended(&run);
        }
    }

    /// The commit turn ended: committed when HEAD moved, else back to waiting for you.
    pub(super) fn loop_commit_done(&self, mut run: Run) {
        let (_, head) = crate::changes::loops::branch_and_head(&run.cwd);
        commit_landed(&mut run, &head, now_ms());
        self.loop_save(&run);
        self.inbox_run_ended(&run);
        self.notify_about(&format!("loop:{}", run.id), if run.status == "committed" { "Loop done: committed" } else { "Loop done: the check passes" }, &run.goal);
        self.loops_changed();
    }

    /// The run stops (a stop of kind `kind`, for `why`) and waits for you.
    pub(super) fn loop_stop_as(&self, mut run: Run, kind: &str, why: &str) {
        // A run that only reports, cut off by its time or spend (#1013): the FOUND lines its turn wrote so far are kept
        // now, from where its turn began (`log_at`: a turn's end moves it on); the Desk lead is told them after
        // (loop_report.rs `loop_report_stopped`).
        let early = run.report && super::loop_report::stops_early(kind);
        if early {
            let at = run.log_at;
            super::loop_report::keep_cut_off(self, &mut run, at);
        }
        run.status = "stopped".into();
        run.stop = kind.to_string();
        run.why = why.to_string();
        run.step = String::new();
        run.ended_ms = Some(now_ms());
        run.changes = self.loop_changes(&run);
        self.loop_save(&run);
        // A turn Pause stopped, or yours, no longer holds a Resume back.
        super::loop_owner::turn_over(&run.session_id);
        self.inbox_run_ended(&run);
        self.notify_about(&format!("loop:{}", run.id), "Loop stopped", why);
        if matches!(kind, "ask" | "decide") {
            self.sound_loop_asks(&run.id, &run.session_id);
        }
        if early {
            let id = run.id.clone();
            self.later(0, move |h| h.loop_report_stopped(&id));
        }
    }

    /// A usage-limited run carries on at its reset time.
    pub(super) fn loop_wait_out(&self, run: &Run) {
        let id = run.id.clone();
        let wait = run.resume_ms.unwrap_or(0).saturating_sub(now_ms());
        self.later(wait, move |h| h.loop_limit_over(&id));
    }

    /// The limit's reset came: the lead is told to carry on with the round it was in.
    pub(crate) fn loop_limit_over(&self, id: &str) {
        let Some(mut run) = db::run(id).filter(|r| r.status == "limited") else { return };
        if run.resume_ms.is_some_and(|t| t > now_ms()) {
            // Woken early (a timer from before the run was limited again): wait on.
            return self.loop_wait_out(&run);
        }
        run.status = "working".into();
        run.resume_ms = None;
        run.why = String::new();
        run.step = "working on it".into();
        run.tick_ms = now_ms();
        self.loop_save(&run);
        let text = format!("The usage limit has reset. Carry on with round {} of {}: {}\n\n{} {ASK_RULE}", run.round, run.max_rounds, run.goal, end_turn(&run));
        if let Err(e) = self.loop_send(&run, &text, crate::sessions::Kind::Nudge) {
            self.loop_stop_as(run, "error", &format!("Couldn't carry on after the usage limit: {e}"));
        }
        self.loops_changed();
    }

}

/// A stop the round's files hit: its kind, why, the files, and who else is changing them (named, and its run id or
/// `team:<lead>:<teammate's call>`).
pub(super) struct Gate {
    kind: &'static str,
    why: String,
    files: Vec<String>,
    with: String,
    with_id: String,
}

impl Gate {
    pub(super) fn of(kind: &'static str, why: String, files: Vec<String>) -> Self {
        Gate { kind, why, files, with: String::new(), with_id: String::new() }
    }
}

/// The check's result kept on the run's round `run.round` (`judged`: no command, the reviewer decides its pass).
pub(super) fn note_check(run: &mut Run, checked: &crate::loop_check::Checked, judged: bool, files: &[String], diff: String, now: u64) {
    if let Some(r) = run.rounds.iter_mut().find(|r| r.n == run.round) {
        *r = Round { checked_ms: Some(now), pass: (!judged).then(|| checked.pass()), exit: checked.exit.filter(|_| !judged), passed: checked.passed, failed: checked.failed, tail: checked.tail.clone(), check_ms: checked.ms, failing: checked.failing.clone(), files: files.to_vec(), diff, review: None, ..r.clone() };
    }
}

/// Tests: an existing test file edited (lines taken out), or fewer tests than a round before had.
pub(super) fn tests_gate(run: &Run) -> Option<Gate> {
    let edited: Vec<String> = run.changes.as_ref().and_then(|c| c["files"].as_array().cloned()).unwrap_or_default().iter()
        .filter(|f| f["del"].as_u64().unwrap_or(0) > 0)
        .filter_map(|f| f["path"].as_str().map(String::from))
        .filter(|p| crate::changes::loops::is_test_file(p) && !run.allowed.contains(p))
        .collect();
    if !edited.is_empty() {
        return Some(Gate::of("tests", format!("It edited {}: what a test asserts may have changed to make it pass.", files_words(&edited)), edited));
    }
    let total = |r: &Round| r.passed.zip(r.failed).map(|(p, f)| p + f);
    let now_total = run.rounds.iter().find(|r| r.n == run.round).and_then(total);
    let most = run.rounds.iter().filter(|r| r.n < run.round).filter_map(total).max();
    if let (Some(n), Some(m)) = (now_total, most) {
        if n < m && !run.allowed.iter().any(|a| a == "@count") {
            return Some(Gate::of("tests", format!("The check ran {n} tests; round before it ran {m}. A test was skipped or deleted."), vec!["@count".into()]));
        }
    }
    None
}

/// What its lead is told to commit on `branch`: the files that are its own by name, staged and committed only by
/// name, and the folder's other changes since it began named as another session's, to leave out (#986).
pub(super) fn commit_message(run: &Run, branch: &str) -> String {
    let head = format!("{}. Commit the changes this loop made on {branch} now: one commit, its message from the goal (\"{}\").", upper_first(&passes(run)), run.goal);
    let base: Option<crate::changes::Base> = run.base.clone().and_then(|b| serde_json::from_value(b).ok());
    let changed: Vec<String> = base.as_ref().and_then(crate::changes::since).map(|c| c.files.into_iter().map(|f| f.path).collect()).unwrap_or_default();
    let (own, left) = own_and_left(run, &changed);
    let Some(base) = base.filter(|_| run.own_kept && !(own.is_empty() && left.is_empty())) else {
        return format!("{head} Only the files you changed for it. Don't push.");
    };
    let list = |fs: &[String]| fs.iter().map(|f| format!("- {f}")).collect::<Vec<_>>().join("\n");
    // Quoted only when the shell would read more into it.
    let word = |w: &str| if !w.is_empty() && w.chars().all(|c| c.is_ascii_alphanumeric() || "-_./+@:,=".contains(c)) { w.to_string() } else { crate::safe_git::sh_quote(w) };
    let words = |fs: &[String]| fs.iter().map(|f| word(f)).collect::<Vec<_>>().join(" ");
    let root = word(base.root());
    let mut text = head;
    if !own.is_empty() {
        text.push_str(&format!("\n\nThe files Cue saw this loop change (from the repository's top folder):\n{}\n\nStage and commit them by name only: `git -C {root} add -- {w}` then `git -C {root} commit -m \"…\" -- {w}`. Never `git add -A`, `git add .` or `git commit -a`.", list(&own), w = words(&own)));
    }
    if !left.is_empty() {
        text.push_str(&format!("\n\nThese other files changed in this folder since the loop began, by another session working here: leave them out of the commit, and don't stage, stash, revert or reformat them:\n{}\n\nOnly if you changed one of them yourself for this loop (a formatter or a generator you ran) does it go in too.", list(&left)));
    }
    text.push_str("\n\nDon't push.");
    text
}

/// The files a run has changed since it started (from its last read of the folder).
pub(super) fn changed_files(run: &Run) -> Vec<String> {
    run.changes.as_ref().and_then(|c| c["files"].as_array().cloned()).unwrap_or_default().iter().filter_map(|f| f["path"].as_str().map(String::from)).collect()
}

/// Of `changed` (the files changed in its folder since it began), the run's own and the rest, another session's
/// (#986): its own are the ones its lead or a teammate wrote (`Run.own`). A run from before it kept them: all its own.
/// SHORTCUT: its own are known from its edit tools and the files its shell commands' words name, so a file only a
/// program it ran changed (a formatter, a generator) counts as another's; Commit names those to its lead to judge, and
/// Discard leaves them, which loses nothing. Upgrade: what changed during each of its lead's turns, less what other
/// sessions there wrote then.
pub(super) fn own_and_left(run: &Run, changed: &[String]) -> (Vec<String>, Vec<String>) {
    if !run.own_kept {
        return (changed.to_vec(), vec![]);
    }
    changed.iter().cloned().partition(|f| run.own.contains(f))
}

/// The files run `r` works on, to tell whether another run's work is in them: its own, or (a run from before it kept
/// them) all it saw changed.
pub(super) fn theirs(r: &Run) -> Vec<String> {
    if r.own_kept { r.own.clone() } else { changed_files(r) }
}

/// "the file a.rs", "the files a.rs and b.rs", "the files a.rs, b.rs and 3 more".
pub(super) fn files_words(files: &[String]) -> String {
    match files {
        [] => "no files".into(),
        [a] => format!("the file {a}"),
        [a, b] => format!("the files {a} and {b}"),
        [a, b, rest @ ..] => format!("the files {a}, {b} and {} more", rest.len()),
    }
}

/// No progress, when a red round shows none: the same failing tests as the round before, or a round that changed
/// nothing in the folder.
pub(super) fn no_progress(run: &Run) -> Option<String> {
    let now = run.rounds.iter().find(|r| r.n == run.round)?;
    let before = run.rounds.iter().find(|r| r.n + 1 == run.round && r.pass == Some(false))?;
    if !now.failing.is_empty() && now.failing == before.failing {
        return Some(format!("The same {} failed in rounds {} and {}.", if now.failing.len() == 1 { "test".to_string() } else { format!("{} tests", now.failing.len()) }, before.n, now.n));
    }
    if !now.diff.is_empty() && now.diff == before.diff && now.notes.is_empty() {
        return Some(format!("Round {} changed nothing in the folder.", now.n));
    }
    None
}

/// The next round started on the run (its number moved on), for the failing check `_c`: the run as it now is.
pub(super) fn next_round<'a>(run: &'a mut Run, now: u64, _c: &crate::loop_check::Checked) -> &'a Run {
    run.round += 1;
    run.rounds.push(Round { n: run.round, started_ms: now, ..Default::default() });
    run.status = "working".into();
    run
}

