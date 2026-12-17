//! Loops running (docs/cue-loops.md §1.2, §3), first cut: one hosted Claude session is the lead and does the
//! work itself. A round is its turn; when the turn ends Cue runs the loop's check in its folder (loop_check.rs).
//! Green: the run stops there (and commits on your branch when the loop says so). Red with rounds left: the failing
//! output goes back to the lead as the next round. Out of rounds: it stops and waits for you.
//!
//! A run's state is Cue's, kept whole in cue.db (db/loops.rs `Run`) at every step, so a restart carries on from the
//! round it was in (`loops_carry_on`). While any run is active the Mac is kept from idle sleep (loop_awake.rs).
//!
//! After a green check, a fresh reviewer reads the diff (hub/loops/loop_review.rs): a blocking finding is one more round.
//! The stops (§1.3, §3.4) are Cue's: rounds, time (a clock that pauses while it waits on you), spend, no progress
//! (the same tests failing twice, a round that changed nothing, the same blocking finding twice), tests changed (a
//! test file edited, or fewer tests), out of scope, files shared with another loop or a team you drive, and a wrong
//! premise. Each stop waits for you with the choices that fit it (`loop_act`). A loop may split its work between
//! named teammates (L4), each owning its files; the round's check waits for all of them.
//!
//! SHORTCUT: this Mac's folders only (a machine's check would run over SSH). Upgrade path: run the check and the
//! diff through safe_git::on_machine as changes.rs does.

use crate::hub::*;
use super::loop_spend::usd;
use crate::db::{self, Round, Run};

/// How a hosted turn of a session ended, as the runner takes it.
pub(crate) enum LoopTurn {
    /// Its last words.
    Done(String),
    /// On an error (a usage limit is one): its words.
    Failed(String),
    /// Its Claude exited mid-turn: its last words.
    Exited(String),
    /// You stopped the turn.
    Stopped,
}

/// A usage limit that says no reset time is tried again after this long.
pub(super) const LIMIT_RETRY_MS: u64 = 30 * 60_000;

/// How often the tick moves the loops' clocks on and looks at their schedules.
pub(super) const TICK_MS: u64 = 30_000;

impl Hub {
    /// A run of loop `l` started in hosted session `sid` (running, in `cwd`): round 1's message sent to it. With no
    /// session (`sid` ""), Cue runs its checks first and starts one only if they fail (loop_free.rs).
    pub(crate) fn loop_begin(&self, l: &db::Loop, sid: &str, cwd: &str) -> Result<Run, String> {
        if let Some(busy) = db::runs().into_iter().find(|r| !sid.is_empty() && r.session_id == sid && r.live()) {
            return Err(format!("that session already runs a loop ({})", busy.goal));
        }
        // Its check: a command Cue can run, or none by your choice (the reviewer judges from "done when"); else its
        // lead proposes one before any work (round 0), and you decide. Words kept as the check (a loop from before
        // "done when") become its "done when" now, once; they're never run in a shell.
        let mut l = l.clone();
        let runs = !l.check_cmd.trim().is_empty() && crate::loop_check::runnable(&l.check_cmd, cwd).is_ok();
        if !runs && !l.check_cmd.trim().is_empty() && l.more.done_when.trim().is_empty() {
            l.more.done_when = std::mem::take(&mut l.check_cmd).trim().to_string();
            db::save_loop(&l);
        }
        let check_cmd = if runs { l.check_cmd.trim().to_string() } else { String::new() };
        // A loop that only reports never waits on one: with no command it just tests and writes what it found.
        let proposing = !runs && !(l.check_cmd.trim().is_empty() && (l.more.judge || l.more.report));
        let (branch, head) = crate::changes::loops::branch_and_head(cwd);
        let base = crate::changes::base(cwd).and_then(|b| serde_json::to_value(b).ok());
        let now = now_ms();
        let log = self.read(|st| st.sessions.origin(sid)).map(|o| o.transcript_path).unwrap_or_default();
        let run = Run {
            loop_id: l.id.clone(), session_id: sid.to_string(), status: "working".into(), project: l.project.clone(), cwd: cwd.to_string(),
            goal: l.goal.clone(), check_cmd, done_when: l.more.done_when.trim().to_string(), max_rounds: l.max_rounds.max(1), on_green: l.on_green.clone(),
            round: if proposing { 0 } else { 1 },
            rounds: if proposing { vec![] } else { vec![Round { n: 1, started_ms: now, ..Default::default() }] },
            step: if proposing { "proposing a check command" } else { "working on it" }.into(),
            base, branch, head, reviewer_model: l.reviewer_model.clone().unwrap_or_default(),
            time_min: l.more.time_min, spend_usd: l.more.spend_usd, tick_ms: now,
            cost_seen: self.read(|st| st.costs.get(sid).copied()).unwrap_or(0.0),
            log_at: std::fs::metadata(&log).map(|m| m.len()).unwrap_or(0),
            scope: l.more.scope.clone(), signoff: l.more.signoff.clone(), mates: l.more.mates.clone(), decide: l.more.decide.clone(),
            // Its rules in your words and what it carries from earlier runs: round 1 gives them to its lead.
            alone: l.more.alone.clone(), asks: l.more.asks.clone(), notes: db::notes(&l.id),
            // It finds and reports to the Desk lead, never fixes (loop_report.rs).
            report: l.more.report,
            // Its checks page: each problem it finds is reported under one of its checks (loop_checks.rs).
            checks: if l.more.report { l.more.checks.trim().to_string() } else { String::new() },
            // It keeps per-round work time and spend, and its waits on you (db `Run.books`).
            books: 1,
            own_kept: true,
            ..Default::default()
        };
        let run = db::save_run(&run).ok_or("couldn't keep the run in Cue's database")?;
        if sid.is_empty() {
            return Ok(self.loop_checks_first(run));
        }
        let text = if proposing { propose_message(&run, &crate::ipc::checks_in(std::path::Path::new(cwd))) } else { first_message(&run, self.loop_crew_lines(&run)) };
        self.loop_send(&run, &text, crate::sessions::Kind::Brief)?;
        self.loops_changed();
        Ok(run)
    }

    /// A hosted session's turn ended (hub/hosted.rs, after the hub's own handling): the run it's the lead of, if one
    /// is waiting on that turn, goes on. The finished-turn card the turn left is the loop's to show, so it goes.
    pub(crate) fn loop_turn_ended(&self, sid: &str, how: LoopTurn) {
        let Some(mut run) = db::runs().into_iter().find(|r| r.session_id == sid && matches!(r.status.as_str(), "working" | "committing")) else {
            return self.loop_stray_turn(sid);
        };
        super::loop_owner::turn_over(sid);
        self.write(|st| st.items.retain(|i| !(i.kind == "waiting" && i.origin.session_id == sid)));
        self.changed();
        let now = now_ms();
        // Where this turn began in its transcript: counting its spend moves the mark past it.
        let turn_at = run.log_at;
        self.loop_count_spend(&mut run);
        // A turn too short for the tick to see it cross 80%: told now, once.
        let spent = run.spent_usd;
        self.loop_spend_warn(&mut run, spent);
        let answer_turn = std::mem::take(&mut run.answering);
        if run.status == "committing" {
            self.loop_commit_done(run);
            return;
        }
        match how {
            // Before round 1: what it proposes as the check, for you to decide.
            LoopTurn::Done(said) if run.round == 0 => self.loop_proposed(run, &said),
            LoopTurn::Done(said) => self.loop_round_said(run, sid, &said, answer_turn),
            LoopTurn::Failed(text) => {
                // A report-only run's turn cut off by an error (a usage limit): what it found so far is kept, for the
                // report at its end (#1013).
                if run.report {
                    super::loop_report::keep_cut_off(self, &mut run, turn_at);
                    super::loop_report::keep_found(&mut run, &text);
                }
                self.loop_turn_failed(run, &text, now)
            }
            LoopTurn::Exited(words) => self.loop_stop_as(run, "error", &format!("Claude Code exited mid-round{}", if words.trim().is_empty() { String::new() } else { format!(": {}", first_line(&words)) })),
            // Cue stopped its turn for a decision that asks (or you answered meanwhile): as a turn that ended.
            LoopTurn::Stopped if self.loop_asks_or_answered(&run) => {}
            LoopTurn::Stopped => {
                run.status = "paused".into();
                run.step = String::new();
                run.why = "You stopped its turn.".into();
                self.loop_save(&run);
            }
        }
        self.loops_changed();
    }

    /// A turn that wasn't the round's (Pause or a stop cut it short, or you wrote to its lead): no round's end, but
    /// what it cost is the run's. Resumed meanwhile: it carries on now.
    pub(super) fn loop_stray_turn(&self, sid: &str) {
        self.loop_count_stray(sid);
        if super::loop_owner::turn_over(sid) {
            if let Some(run) = db::runs().into_iter().find(|r| r.session_id == sid && r.status == "paused") {
                self.loop_carry_on(run);
                self.loops_changed();
            }
        }
    }

    /// A round's turn that ended with its lead's words `said`: a decision or a question waits for you, the spend is
    /// up, its teammates or background jobs still work, or the round goes to its check.
    pub(super) fn loop_round_said(&self, mut run: Run, sid: &str, said: &str, answer_turn: bool) {
        keep_said(&mut run, said, answer_turn);
        if run.report {
            super::loop_report::keep_found(&mut run, said);
        }
        if self.loop_asks_or_answered(&run) {
            // A decision waits for you (the run stops), or your answers go to it (it carries on): handled.
        } else if let Some(q) = asks_you(said) {
            // It ended on a question in plain words: it waits for your answer, in this same round, unchecked.
            self.loop_stop_as(run, "ask", &format!("It asks you: {q}"));
        } else if run.spent_usd >= run.spend_usd && run.spend_usd > 0.0 {
            let why = format!("It used its {} before the check passed.", usd(run.spend_usd));
            self.loop_stop_as(run, "spend", &why);
        } else if let Some(step) = super::loop_jobs::waiting_for(&self.loop_mates_working(&run), &super::loop_jobs::running(sid, run.mates.is_empty())) {
            // Its teammates are still at work, or a job it started in the background still runs ("I'll pick
            // up when it finishes"): the round's check waits for all of them (loop_jobs.rs).
            run.step = step;
            self.loop_save(&run);
        } else {
            self.loop_to_check(run);
        }
    }

    /// A round's turn that ended on an error (`text`): a usage limit pauses the run until it resets, anything else
    /// stops it.
    pub(super) fn loop_turn_failed(&self, mut run: Run, text: &str, now: u64) {
        let Some(limit) = limit_in(text, now) else {
            return self.loop_stop_as(run, "error", &format!("Its turn ended on an error: {}", first_line(text)));
        };
        let resets = limit.resets_ms.or_else(|| self.read(|st| st.rates.as_ref().and_then(|r| r.models.iter().find(|m| m.name == limit.scope)).and_then(|m| m.resets_ms))).filter(|t| *t > now).unwrap_or(now + LIMIT_RETRY_MS);
        run.status = "limited".into();
        run.resume_ms = Some(resets);
        run.step = format!("paused: usage limit, resumes {}", clock_time(resets));
        run.why = limit.text.clone();
        self.loop_save(&run);
        self.loop_wait_out(&run);
    }

    /// A lead's teammates finished (hub/team.rs): a run waiting on them says who it still waits for. Its check
    /// comes at the lead's next turn's end (Claude Code wakes the lead when a background teammate finishes), never
    /// from here: the lead may be about to act on what its teammate said.
    pub(crate) fn loop_mates_done(&self, sid: &str) {
        let Some(mut run) = db::runs().into_iter().find(|r| r.session_id == sid && r.status == "working" && !r.mates.is_empty() && r.step.starts_with("waiting for")) else { return };
        let left = self.loop_mates_working(&run);
        let jobs = super::loop_jobs::running(sid, false);
        run.step = super::loop_jobs::waiting_for(&left, &jobs).unwrap_or_else(|| "its teammates are done; the lead is wrapping up".into());
        self.loop_save(&run);
        self.loops_changed();
    }

    /// The names of the run's teammates still at work.
    pub(super) fn loop_mates_working(&self, run: &Run) -> Vec<String> {
        if run.mates.is_empty() {
            return vec![];
        }
        let mut working: Vec<String> = self.read(|st| st.sessions.team(&run.session_id)).into_iter().filter(|t| t.working()).map(|t| t.name).collect();
        // A Pi or Codex lead's CREW lines Cue is still carrying out (a member starting, or told more): at work too.
        for name in crate::hub::team::members::crew_pending(&run.session_id) {
            if !working.iter().any(|w| w.eq_ignore_ascii_case(&name)) {
                working.push(name);
            }
        }
        working
    }

    /// Cue started again: each run that was active carries on from where it was kept. A lead cue-host kept running
    /// goes on by itself (its turn's end comes as it would have); one whose Claude ended with Cue is told to carry on
    /// with its round; a check or a review that was running is run again; a usage limit is waited out. Then the
    /// schedules: a run missed while Cue was closed starts now.
    pub(crate) fn loops_carry_on(&self) {
        let now = now_ms();
        for run in db::runs().into_iter().filter(|r| !r.closed()) {
            self.loop_unsent_changes_back(&run);
        }
        for mut run in db::runs().into_iter().filter(Run::active) {
            // Cue was closed: that time isn't the loop's.
            run.tick_ms = now;
            self.loop_save(&run);
            match run.status.as_str() {
                "checking" => {
                    let id = run.id.clone();
                    self.later(0, move |h| h.loop_check(&id));
                }
                "reviewing" => {
                    let id = run.id.clone();
                    self.later(0, move |h| h.loop_review(&id));
                }
                "limited" => self.loop_wait_out(&run),
                "working" if !self.hosted().running(&run.session_id) => {
                    let text = if run.round == 0 {
                        format!("Cue restarted before round 1.\n\n{}", propose_message(&run, &crate::ipc::checks_in(std::path::Path::new(&run.cwd))))
                    } else if run.report {
                        format!("Cue restarted during round {} of {}. Carry on: {}\n\n{} Cue looks then.", run.round, run.max_rounds, run.goal, end_turn(&run))
                    } else {
                        format!("Cue restarted during round {} of {}. Carry on: {}\n\nEnd your turn when you think {}; Cue looks then.", run.round, run.max_rounds, run.goal, passes(&run))
                    };
                    if let Err(e) = self.loop_send(&run, &text, crate::sessions::Kind::Nudge) {
                        self.loop_stop_as(run, "error", &format!("Couldn't carry on after Cue restarted: {e}"));
                    }
                }
                "committing" if !self.hosted().running(&run.session_id) => self.loop_commit_done(run),
                _ => {}
            }
        }
        self.loops_schedule(now);
        self.loops_changed();
    }

    /// The loops' tick, when TICK_MS has gone by since the last (the watcher calls this every second).
    pub(crate) fn loops_tick_due(&self) {
        static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let now = now_ms();
        let last = LAST.load(std::sync::atomic::Ordering::Relaxed);
        if now >= last && now - last < TICK_MS {
            return;
        }
        LAST.store(now, std::sync::atomic::Ordering::Relaxed);
        self.loops_tick();
    }

    /// The loops' tick (every TICK_MS, from the watcher's): each active run's clock moves on, unless it waits on
    /// you (an ask of its lead's is open) or on a usage limit, and a run past its time stops; then the schedules.
    pub(crate) fn loops_tick(&self) {
        let now = now_ms();
        let mut any = false;
        // A run's work time passed another minute: the window's Time is in minutes, told then (not every tick).
        let mut moved = false;
        for mut run in db::runs().into_iter().filter(|r| matches!(r.status.as_str(), "working" | "checking" | "reviewing")) {
            let asked = self.read(|st| st.items.iter().any(|i| i.origin.session_id == run.session_id && i.kind != "waiting"));
            let was = run.clock_ms / 60_000;
            tick_clock(&mut run, now, asked);
            moved |= run.clock_ms / 60_000 != was;
            let limit = u64::from(run.time_min) * 60_000;
            self.loop_save(&run);
            if limit > 0 && run.clock_ms >= limit {
                // Stopping reads the folder's changes with git: off the tick's thread.
                let id = run.id.clone();
                self.later(0, move |h| h.loop_time_up(&id));
                any = true;
            } else if run.status == "working" {
                // What its turn under way has used so far (read from its transcript), and its limit: off the tick's
                // thread too.
                let id = run.id.clone();
                self.later(0, move |h| h.loop_spend_watch(&id));
            }
        }
        // A run waiting on a background command: its Now tab's minutes move on.
        any |= db::runs().iter().any(|r| r.status == "working" && super::loop_jobs::waited_on(&r.session_id).is_some());
        for run in db::runs().into_iter().filter(|r| r.status == "held") {
            any |= self.loop_held_over(run);
        }
        if self.loops_schedule(now) || any || moved {
            self.loops_changed();
        }
    }

    /// A run past its time stops: its lead's turn ended, and the stop's card shows what it got to.
    pub(crate) fn loop_time_up(&self, id: &str) {
        let Some(run) = db::run(id).filter(|r| matches!(r.status.as_str(), "working" | "checking" | "reviewing")) else { return };
        if run.status == "working" && self.read(|st| st.sessions.state(&run.session_id).as_deref() == Some("working")) {
            let _ = self.interrupt(&run.session_id);
        }
        let why = format!("Ran {} minutes, its time limit.", run.time_min);
        self.loop_stop_as(run, "time", &why);
        self.loops_changed();
    }

    /// The run ends as `status` (aside, discarded): finished, nothing waits on you.
    pub(super) fn loop_end_as(&self, mut run: Run, status: &str) {
        run.status = status.into();
        run.step = String::new();
        run.ended_ms.get_or_insert(now_ms());
        self.loop_save(&run);
        super::loop_owner::turn_over(&run.session_id);
        // Its "finished" in the Inbox, if still new, is over with it (hub/inbox.rs).
        self.inbox_run_over(&run.id);
    }

    /// Every run, for the window: those finished over 7 days ago marked for History.
    pub(crate) fn loop_runs(&self) -> Vec<Run> {
        let mut runs = db::with_history(db::runs(), now_ms());
        for r in &mut runs {
            (r.waiting_on, r.waiting_ms) = if r.status == "working" { super::loop_jobs::waited_on(&r.session_id).unwrap_or_default() } else { Default::default() };
        }
        runs
    }

    // ---------- underneath ----------

    pub(super) fn loop_save(&self, run: &Run) {
        if db::save_run(run).is_none() {
            eprintln!("cue: couldn't save loop run {}", run.id);
        }
    }

    /// A message to the run's lead, as one of yours would go (started again first if its Claude isn't running).
    /// `kind`: what kind of Cue's message it is, as its chat shows it.
    pub(super) fn loop_send(&self, run: &Run, text: &str, kind: crate::sessions::Kind) -> Result<(), String> {
        let busy = self.loop_lead_busy(run);
        // Kept first: its lead can take it before the send returns. A message it takes that isn't one of these is yours.
        super::loop_owner::cue_sent(&run.id, text);
        self.tell_hosted(&run.session_id, text, busy, kind).map(|_| ())
    }

    /// What the run changed since it started, as the result shows it.
    pub(super) fn loop_changes(&self, run: &Run) -> Option<Value> {
        let base: crate::changes::Base = serde_json::from_value(run.base.clone()?).ok()?;
        crate::changes::since(&base).and_then(|c| serde_json::to_value(c).ok())
    }

    /// The window told the runs changed (the Loops tab and its count), and the Mac held awake while any is active.
    pub(super) fn loops_changed(&self) {
        let runs = self.loop_runs();
        crate::loop_awake::hold_awake(crate::loop_awake::Wants::Loops, runs.iter().any(Run::active));
        if let Some(app) = &self.app {
            let _ = app.emit("loop-runs", &runs);
        }
    }
}

/// Round `n`'s message `msg` ("Round n of m: …") saying `max` rounds.
pub(super) fn rounds_of(msg: &str, n: u32, max: u32) -> String {
    let head = format!("Round {n} of ");
    match msg.strip_prefix(&head).and_then(|rest| rest.split_once(':')) {
        Some((m, rest)) if m.parse::<u32>().is_ok_and(|m| m != max) => format!("{head}{max}:{rest}"),
        _ => msg.to_string(),
    }
}

/// A blocking finding as compared between rounds: its file (without the line) and its words.
pub(super) fn finding_key(f: &db::Finding) -> String {
    let file = f.file.split(':').next().unwrap_or("");
    format!("{file}|{}", f.text.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" "))
}

/// The reviewer's blocking findings as the lead gets them.
pub(super) fn review_message(r: &db::Review) -> String {
    r.blocking().iter().enumerate().map(|(i, f)| format!("{}. {}{}", i + 1, if f.file.is_empty() { String::new() } else { format!("{} — ", f.file) }, f.text)).collect::<Vec<_>>().join("\n")
}

/// Before round 1, when the loop has no command Cue can run as its check: the lead proposes one that proves "done
/// when" (the folder's own suggestions offered), changing nothing yet.
pub(super) fn propose_message(run: &Run, suggested: &[(String, String)]) -> String {
    let suggest = if suggested.is_empty() {
        String::new()
    } else {
        let list: Vec<String> = suggested.iter().map(|(cmd, from)| format!("`{cmd}` ({from})")).collect();
        format!("This folder suggests: {}. Use one where it proves this, or write your own.\n\n", list.join(", "))
    };
    format!(
        "{}\n\nThis is a loop Cue runs. Before any work, Cue needs a shell command it can run in {} that tells when this is done (exit 0: done). Cue runs it in that folder, so it needs no `cd` and no absolute path to it. Done when: {}\n\n{suggest}Look around as you need to (read files, run commands that change nothing), but don't change anything yet. Then end your turn with the command on a line of its own:\nCHECK: the command\nIf no command could prove it, write CHECK: none. The user decides what's used.",
        run.goal, run.cwd, run.done_when
    )
}

/// Round 1: the goal, and how the loop goes (with its teammates and their files, when it has them, and its scope).
/// `crew_lines`: its lead starts teammates with CREW lines (a Pi or Codex), not Claude Code's Agent tool.
pub(super) fn first_message(run: &Run, crew_lines: bool) -> String {
    if run.report {
        return super::loop_report::first_message(run);
    }
    let check = if run.check_cmd.is_empty() {
        format!("When you end your turn, Cue's reviewer reads what you changed and judges whether it's done: {}. If it isn't, you get what's missing as the next round. Work until you think it's done, then end your turn.", run.done_when)
    } else {
        let done = if run.done_when.is_empty() { String::new() } else { format!(" (it proves this: {})", run.done_when) };
        format!("When you end your turn, Cue runs `{}` in {} itself{done}. If it fails, you get its output as the next round. Work until you think it passes, then end your turn.", run.check_cmd, run.cwd)
    };
    let mut text = format!(
        "{}\n\nThis is a loop Cue runs, up to {} round{}. {check} Don't commit, and don't change what the tests assert to make them pass. Change files only in {}: a file changed outside it stops the loop for the user to look at. If the goal asks for a change outside it, make it only when the goal says plainly that the user wants it there (the loop then stops for them); otherwise leave it undone and say so on a DECISION line (below).",
        run.goal, run.max_rounds, plural(run.max_rounds), run.cwd
    );
    text.push_str(&decide_rules(&run.decide));
    text.push_str("\n\n");
    text.push_str(ASK_RULE);
    text.push_str(INBOX_RULE);
    text.push_str(&super::loop_notes::carried_message(run));
    if !run.scope.is_empty() {
        text.push_str(&format!("\n\nChange only files under: {}. Anything else stops the loop.", run.scope.join(", ")));
    }
    if !run.mates.is_empty() && crew_lines {
        // A Pi or Codex lead has no Agent tool: its teammates are crew members it starts with CREW lines (loop_crew.rs).
        text.push_str(&super::loop_crew::mates_words(run));
    } else if !run.mates.is_empty() {
        let list: Vec<String> = run.mates.iter().map(|m| format!("- {}: {} — owns {}", m.name, if m.what.is_empty() { "its part" } else { m.what.as_str() }, m.files.join(", "))).collect();
        text.push_str(&format!(
            "\n\nSplit the work between these teammates. Start each as a named background agent (the Agent tool with its `name` and run_in_background, and no `isolation`: they work here in {}, where Cue runs the check, since a worktree's files never reach it), each changing only the files it owns; no two touch the same file, and don't do their parts yourself:\n{}\n\nEnd your turn only when all of them have finished. In later rounds, send each failure to the teammate that owns its files (SendMessage), and again wait for them all.",
            run.cwd,
            list.join("\n")
        ));
        text.push_str("\n\nAsk each teammate to write its own judgment calls the same way, and repeat each in your text as DECISION (its name): …. A teammate never acts on one that waits for the user: it tells you, and you write it and end your turn.");
    }
    text
}

/// What it's told about its judgment calls, by the loop's decisions setting (`mode`: "oneway", "every", "none"): the
/// DECISION line, each sorted into reversible or one-way, and which wait for the user before they're acted on.
pub(super) fn decide_rules(mode: &str) -> String {
    let line = "\n\nWhen you make a judgment call the goal doesn't settle (an approach, a name, a format, what to leave out, anything you'd do that can't be undone), write it on a line of its own, once:\nDECISION: what you chose | why: a short reason | kind: reversible or one-way, and why in a few words | files: the files it affects\nAdd `| does: the exact command` to a one-way one.";
    let sort = "\n\nOne-way means it can't be cleanly undone from this folder: pushing or publishing, deploying, deleting or migrating data, sending a message or an email, spending money, changing anything outside this folder, an external API call that can't be taken back, destructive git (force-push, rewriting history, deleting a branch). Everything else is reversible. When unsure, it's one-way.";
    let what = match mode {
        "every" => "\n\nEvery decision waits for the user here. Write its DECISION line before you act on it, don't act on it yet, and end your turn: Cue asks the user, and you get their answer (go ahead, or what to do instead) in this same round. Gather the calls you can see coming, so they're answered together.",
        "none" => "\n\nDecide everything yourself and carry on: the user reads these lines afterwards and may ask you to change one. Cue still stops the loop itself before what can't be undone from this folder (a push, a deploy, deleting data, files outside it), whatever you call it.",
        _ => "\n\nReversible: go ahead; the user sees it and may ask you to change it. One-way: decide it BEFORE you act. Write its DECISION line with its `does:`, don't do it, and end your turn: Cue asks the user, and you get their answer (go ahead, or what to do instead) in this same round. Cue also stops the loop itself if a command that can't be undone runs without that.",
    };
    format!("{line}{sort}{what}")
}

/// A red round's message: what failed, and the end of its output.
pub(super) fn round_message(run: &Run, c: &crate::loop_check::Checked) -> String {
    let exit = c.exit.map_or("it was ended".to_string(), |e| format!("exit {e}"));
    let counts = match (c.passed, c.failed) {
        (Some(p), Some(f)) => format!(", {f} failing, {p} passing"),
        _ => String::new(),
    };
    format!("Round {} of {}: `{}` failed ({exit}{counts}). The end of its output:\n\n```\n{}\n```\n\nFix it, then end your turn; Cue runs it again.", run.round, run.max_rounds, run.check_cmd, c.tail)
}

/// A usage limit in what a failed turn said, as Claude Code words one ("You've hit your session limit · resets
/// 4:10am", "Claude AI usage limit reached|1794078000").
pub(super) fn limit_in(text: &str, now: u64) -> Option<crate::usage::Limit> {
    let t = text.to_lowercase();
    let about_usage = t.contains("limit") && (t.contains("hit your") || t.contains("reached your") || t.contains("usage limit") || t.contains("rate limit"));
    if !about_usage && !t.contains("out of usage") {
        return None;
    }
    let mut limit = crate::usage::parse("rate_limit", text, now)?;
    if limit.resets_ms.is_none() {
        // The older wording ends with the reset as seconds: "…reached|1794078000".
        limit.resets_ms = text.rsplit('|').next().and_then(|s| s.trim().parse::<u64>().ok()).filter(|s| *s > 1_000_000_000).map(|s| s * 1000);
    }
    Some(limit)
}

/// "4:10am", in this Mac's time ("Sat 8am" past today).
pub(super) fn clock_time(ms: u64) -> String {
    crate::usage::when(ms, now_ms())
}

/// What done is, as a message to the lead says it: its check command passing, or (none) the reviewer finding it done.
pub(super) fn passes(run: &Run) -> String {
    if run.check_cmd.is_empty() { format!("it's done ({})", run.done_when) } else { format!("`{}` passes", run.check_cmd) }
}

/// The step while a round is looked at.
pub(super) fn checking_step(run: &Run) -> String {
    if run.report && run.check_cmd.is_empty() {
        "wrapping up".into()
    } else if run.check_cmd.is_empty() { "the reviewer is judging whether it's done".into() } else { format!("running {}", run.check_cmd) }
}

/// The check command the lead proposed before round 1: its last `CHECK:` line, backticks off. None for "none", or
/// no such line.
pub(super) fn proposed_check(said: &str) -> Option<String> {
    said.lines()
        .rev()
        .map(str::trim)
        .find_map(|l| l.get(..6).filter(|p| p.eq_ignore_ascii_case("check:")).map(|_| l[6..].trim().trim_matches('`').trim().to_string()))
        .filter(|c| !c.is_empty() && !c.eq_ignore_ascii_case("none"))
}

/// How its lead asks you something: a plain question as its turn's last line, only when it can't go on without you.
pub(super) const ASK_RULE: &str = "If you can't go on without the user's answer, end your turn with the question as your last line: Cue stops the loop and asks them. Don't end on a question otherwise.";

/// How its lead sends you a message when the goal asks for one (hub/inbox.rs reads the line at its turn's end).
pub(super) const INBOX_RULE: &str = " When the goal asks you to send the user a message (to tell them when something happens or is found), write a line of its own: `INBOX: a few words | the message`, and under it one `ATTACH: <path>` line per file it should come with (a picture, a chart as .svg or .png, a report, any file; up to 6). It lands in their Inbox, the files with it. Never write one unasked.";

/// The lead told to carry on with the round it's in (after a pause, or your answer).
pub(super) fn carry_on(run: &Run) -> String {
    format!("Carry on with round {} of {}: {}\n\n{} {ASK_RULE}", run.round, run.max_rounds, run.goal, end_turn(run))
}

/// When its lead ends its turn, as a carry-on message says it: once it thinks it's done; for a run that only reports,
/// once it has tested and written what it found, having changed nothing.
pub(super) fn end_turn(run: &Run) -> String {
    if run.report {
        format!("Carry on testing; don't fix or change anything. Write a line of its own for each problem:\n{}\nThen end your turn.", super::loop_report::found_format(run))
    } else {
        format!("End your turn when you think {}.", passes(run))
    }
}

/// Whether `r` is a later run that worked in `run`'s folder: still at it, or it changed files there.
pub(super) fn later_work(run: &Run, r: &Run) -> bool {
    let changed = || r.changes.as_ref().and_then(|c| c.get("files")).and_then(Value::as_array).is_some_and(|f| !f.is_empty());
    r.id != run.id && r.cwd == run.cwd && r.created_ms > run.created_ms && r.status != "discarded" && (r.live() || changed())
}

/// The question a turn's last words end on, if they do: its last line, in plain words, ending in "?" (a DECISION or
/// CHECK line, or the end of a code block, is no question).
pub(super) fn asks_you(said: &str) -> Option<String> {
    let line = said.lines().map(str::trim).filter(|l| !l.is_empty()).last()?;
    let plain = line.trim_matches(|c: char| matches!(c, '*' | '_' | '>' | '#' | '-') || c.is_whitespace());
    // What closes after a final "?": `(…?)`, `"…?"`.
    let closed = plain.trim_end_matches(|c: char| matches!(c, ')' | '"' | '\'' | '`' | '”' | '’') || c.is_whitespace());
    if plain.starts_with("DECISION") || plain.starts_with("CHECK") || plain.starts_with("```") || !closed.ends_with('?') {
        return None;
    }
    Some(plain.chars().take(300).collect())
}

/// A Done turn's words (`said`) as its round keeps them: the round's first turn's, or a later turn's when the kept ones
/// are from a turn that only asked you or waited for its teammates (`said_wip`), unless this turn only carried your
/// answers (`answer_turn`): "what you approved was already made" is not what the round did.
pub(super) fn keep_said(run: &mut Run, said: &str, answer_turn: bool) {
    let words: String = first_line(said).chars().take(300).collect();
    let n = run.round;
    let Some(r) = run.rounds.iter_mut().find(|r| r.n == n) else { return };
    if words.is_empty() || !(r.said.is_empty() || (r.said_wip && !answer_turn)) {
        return;
    }
    r.said = words;
    r.said_wip = true;
}

/// The commit turn ended with HEAD at `head`: committed when it moved (at `now`, `committed_ms`), else back to green.
/// `ended_ms` stays when its work ended; a run that had none (Cue restarted mid-way) ends now.
pub(super) fn commit_landed(run: &mut Run, head: &str, now: u64) {
    run.step = String::new();
    run.ended_ms.get_or_insert(now);
    if !head.is_empty() && head != run.head {
        run.status = "committed".into();
        run.commit = head.to_string();
        run.committed_ms = Some(now);
        run.why = String::new();
    } else {
        run.status = "green".into();
        run.why = "It was asked to commit but didn't.".into();
    }
}

/// The tick's time since the last one, at `now`: work time (the run's clock, and the round's under way, or before
/// round 1 its `before_ms`) unless a question of its lead's waits on you (`asked`), which is a wait on you instead
/// (counted once when it opens; it opened at the last tick, as the clock stopped there).
pub(super) fn tick_clock(run: &mut Run, now: u64, asked: bool) {
    let last = run.tick_ms;
    let gone = now.saturating_sub(last);
    run.tick_ms = now;
    if asked {
        if run.books >= 1 && run.ask_from.is_none() {
            run.ask_from = Some(last);
            run.waits += 1;
        }
        return;
    }
    run.ask_closed(last);
    run.clock_ms += gone;
    let n = run.round;
    match run.rounds.iter_mut().find(|r| r.n == n) {
        Some(r) => r.work_ms += gone,
        None => run.before_ms += gone,
    }
}

pub(super) fn upper_first(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

pub(super) fn first_line(s: &str) -> &str {
    s.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("")
}

pub(super) fn plural(n: u32) -> &'static str {
    if n == 1 { "" } else { "s" }
}

pub(super) fn short(sha: &str) -> &str {
    &sha[..sha.len().min(7)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    pub(super) fn round_one_gives_the_lead_the_notes_the_run_carries() {
        let run = Run { goal: "Keep api green".into(), check_cmd: "npm test".into(), cwd: "/w/api".into(), max_rounds: 3, notes: vec![db::Note { text: "per API key, not per IP".into(), by: "you".into(), ..Default::default() }], asks: "Push".into(), ..Default::default() };
        let m = first_message(&run, false);
        assert!(m.starts_with("Keep api green"), "{m}");
        assert!(m.contains("(follow them):\n- per API key, not per IP"), "{m}");
        assert!(m.contains("before: Push.") && m.contains("NOTE FOR NEXT TIME:"), "{m}");
    }

    #[test]
    pub(super) fn the_proposed_check_is_its_last_check_line_and_none_is_none() {
        assert_eq!(proposed_check("Looked around.\nCHECK: `npm test`").as_deref(), Some("npm test"));
        assert_eq!(proposed_check("check: cargo test\nmore words\nCheck: ./verify.sh --quick").as_deref(), Some("./verify.sh --quick"));
        assert_eq!(proposed_check("CHECK: none"), None);
        assert_eq!(proposed_check("No command here."), None);
        assert_eq!(proposed_check("CHECK:"), None);
    }

    pub(super) fn kept_run(rounds: u32) -> Run {
        Run { books: 1, status: "working".into(), round: 1, max_rounds: rounds, rounds: vec![Round { n: 1, started_ms: 0, ..Default::default() }], ..Default::default() }
    }

    #[test]
    pub(super) fn a_round_keeps_what_it_did_not_the_reply_after_your_approval() {
        // The owner's run: round 1's turn did the work and asked; the turn after the approval said there was nothing left.
        let mut run = kept_run(3);
        keep_said(&mut run, "Copied the notes folder to the build box and wrote the sync check.\nDECISION: …", false);
        keep_said(&mut run, "Round 1 is finished, and the copy you just approved had already been made last turn.", true);
        assert_eq!(run.rounds[0].said, "Copied the notes folder to the build box and wrote the sync check.");
        // A turn that waited for its teammates is replaced by the one that wrapped the round up.
        let mut run = kept_run(3);
        keep_said(&mut run, "Started hub and rows; waiting for them.", false);
        keep_said(&mut run, "Hub keeps its order now; all 12 pass.", false);
        assert_eq!(run.rounds[0].said, "Hub keeps its order now; all 12 pass.");
        // Once handed to its check, a round's words stay.
        run.rounds[0].said_wip = false;
        keep_said(&mut run, "Anything else?", false);
        assert_eq!(run.rounds[0].said, "Hub keeps its order now; all 12 pass.");
        // Each round its own.
        run.round = 2;
        run.rounds.push(Round { n: 2, ..Default::default() });
        keep_said(&mut run, "Fixed the last test.", false);
        assert_eq!((run.rounds[0].said.as_str(), run.rounds[1].said.as_str()), ("Hub keeps its order now; all 12 pass.", "Fixed the last test."));
    }

    #[test]
    pub(super) fn a_late_commit_does_not_move_when_the_work_ended() {
        let mut run = Run { status: "committing".into(), head: "aaa".into(), ended_ms: Some(1_000), ..kept_run(3) };
        commit_landed(&mut run, "bbb", 130_000_000);
        assert_eq!((run.status.as_str(), run.ended_ms, run.committed_ms, run.commit.as_str()), ("committed", Some(1_000), Some(130_000_000), "bbb"));
        // A commit turn that made nothing: green again, nothing committed.
        let mut run = Run { status: "committing".into(), head: "aaa".into(), ..kept_run(3) };
        commit_landed(&mut run, "aaa", 5_000);
        assert_eq!((run.status.as_str(), run.ended_ms, run.committed_ms), ("green", Some(5_000), None));
    }

    #[test]
    pub(super) fn the_spend_parts_add_up_to_the_run_total() {
        use super::super::loop_spend::add_spend;
        // Before round 1 (its lead proposing a check), two rounds with a reviewer each (one retried), the commit turn.
        let mut run = Run { round: 0, rounds: vec![], ..kept_run(3) };
        add_spend(&mut run, 0.31);
        run.round = 1;
        run.rounds = vec![Round { n: 1, ..Default::default() }];
        add_spend(&mut run, 1.25);
        add_spend(&mut run, 0.5); // the turn after your answer, same round
        super::super::loop_spend::add_review_spend(&mut run, 2.29);
        super::super::loop_spend::add_review_spend(&mut run, 0.4); // a retried review
        run.round = 2;
        run.rounds.push(Round { n: 2, ..Default::default() });
        add_spend(&mut run, 0.82);
        run.status = "committing".into();
        add_spend(&mut run, 0.15);
        assert!((run.spend_parts() - run.spent_usd).abs() < 1e-9, "{} vs {}", run.spend_parts(), run.spent_usd);
        assert!((run.before_usd - 0.31).abs() < 1e-9 && (run.commit_usd - 0.15).abs() < 1e-9 && (run.rounds[0].usd - 1.75).abs() < 1e-9);
    }

    #[test]
    pub(super) fn a_review_with_no_round_still_adds_up() {
        use super::super::loop_spend::add_review_spend;
        let mut run = Run { round: 2, ..kept_run(3) }; // round 2 was never kept
        add_review_spend(&mut run, 0.42);
        assert!((run.spend_parts() - run.spent_usd).abs() < 1e-9 && (run.before_usd - 0.42).abs() < 1e-9);
    }

    #[test]
    pub(super) fn work_time_is_kept_per_round_and_a_question_of_its_leads_is_a_wait() {
        let mut run = Run { tick_ms: 0, round: 0, rounds: vec![], ..kept_run(3) };
        tick_clock(&mut run, 60_000, false);
        run.round = 1;
        run.rounds = vec![Round { n: 1, ..Default::default() }];
        tick_clock(&mut run, 120_000, false);
        tick_clock(&mut run, 150_000, true);
        tick_clock(&mut run, 180_000, true);
        tick_clock(&mut run, 210_000, false);
        assert_eq!((run.before_ms, run.rounds[0].work_ms, run.clock_ms), (60_000, 90_000, 150_000));
        assert_eq!((run.waits, run.waited_ms, run.waited.clone()), (1, 60_000, vec![[120_000, 180_000]]));
        assert_eq!(run.clock_ms, run.before_ms + run.rounds.iter().map(|r| r.work_ms).sum::<u64>());
    }

    #[test]
    pub(super) fn needing_you_is_what_it_asked_and_waited_not_a_guess() {
        // Asked three one-way decisions, then waited 36h for the commit you pressed.
        let asked = |id: &str| db::Decision { id: id.into(), asked: true, status: "approved".into(), ..Default::default() };
        let mut run = Run { decisions: vec![asked("d1"), asked("d2"), asked("d3")], ..kept_run(3) };
        run.status = "stopped".into();
        run.stop = "decide".into();
        run.note_waits(1_000);
        run.status = "working".into();
        run.stop.clear();
        run.note_waits(1_000 + 36 * 3_600_000);
        assert_eq!((run.asked_you(), run.waited_ms), (Some(3), 36 * 3_600_000));
        // Green on a loop that commits, its commit waiting for your approval (on main): a wait, counted.
        let mut green = Run { status: "green".into(), on_green: "commit".into(), ..kept_run(3) };
        green.note_waits(10);
        green.status = "committing".into();
        green.note_waits(70);
        assert_eq!((green.asked_you(), green.waited_ms), (Some(1), 60));
        // Green on a loop that waits for you on green has ended: left a day, it waited for nothing.
        let mut ended = Run { status: "green".into(), on_green: "wait".into(), ..kept_run(3) };
        ended.note_waits(10);
        ended.note_waits(10 + 24 * 3_600_000);
        assert_eq!((ended.asked_you(), ended.waited_ms, ended.wait_from), (Some(0), 0, None));
        // You pressing Stop isn't one either.
        let mut yours = Run { status: "stopped".into(), stop: "you".into(), ..kept_run(3) };
        yours.note_waits(10);
        yours.status = "aside".into();
        yours.note_waits(99);
        assert_eq!((yours.asked_you(), yours.waited_ms), (Some(0), 0));
        // A run from before its waits were kept: unknown, never "didn't need you".
        let old = Run { status: "committed".into(), ..Default::default() };
        assert_eq!(old.asked_you(), None);
    }

    #[test]
    pub(super) fn a_usage_limit_is_told_apart_from_other_errors_and_says_when_it_resets() {
        let now = 1_794_000_000_000;
        assert!(limit_in("API Error: 500 Internal server error", now).is_none());
        assert!(limit_in("Couldn't connect", now).is_none());
        let old = limit_in("Claude AI usage limit reached|1794078000", now).unwrap();
        assert_eq!(old.resets_ms, Some(1_794_078_000_000));
        assert!(limit_in("You've hit your session limit · resets 4:10am (America/Los_Angeles)", now).unwrap().resets_ms.is_some());
    }
}
