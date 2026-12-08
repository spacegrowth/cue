//! Loops' runs (the loop_runs table, hub/loops/runner.rs drives them): each start of a loop kept whole, its rounds,
//! decisions and reviews, so a run carries on from its round after a restart.

use super::with;
use super::loops::*;
use crate::model::now_ms;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::Value;

// The decisions a run kept, by the name the rest of Cue uses.
pub use Decision as LoopDecision;

/// One start of a loop (the loop_runs table): its definition as it was when started (an edit to the loop leaves a
/// run alone), the hosted session it drives, where it stands, and each round's check. Kept whole as JSON beside the
/// columns a list needs.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Run {
    pub id: String,
    pub loop_id: String,
    pub session_id: String,
    /// The chat whose drafted loop's Start began it ("" for any other start): Loops' Draft row for that chat goes once
    /// its loop runs, though the run has a session of its own (hub/loops/loop_from_chat.rs, ui/loops/list.js lpAskRows).
    pub from: String,
    /// "working" (the lead's turn), "checking" (Cue runs the check), "limited" (paused on a usage limit until
    /// `resume_ms`), "paused" (by you), "committing" (the lead was asked to commit), then where it ended: "green",
    /// "stopped" (a stop: `why`), "committed", "aside" (kept as it is), "discarded", "reported" (a run that only
    /// reports: what it found went to the Desk lead, or nothing failed; `why` says which).
    pub status: String,
    pub project: String,
    pub cwd: String,
    pub goal: String,
    pub check_cmd: String,
    pub max_rounds: u32,
    pub on_green: String,
    /// The round under way (or the last one), from 1.
    pub round: u32,
    pub rounds: Vec<Round>,
    /// What it's doing now, in plain words.
    pub step: String,
    /// Why it stopped or is paused.
    pub why: String,
    /// When a usage-limited run carries on.
    pub resume_ms: Option<u64>,
    /// The folder as it was at the start (changes::Base), what changed since, the branch and HEAD then.
    pub base: Option<Value>,
    pub changes: Option<Value>,
    pub branch: String,
    pub head: String,
    /// The commit made on green, and what the folder held when it was discarded (a `git stash create` commit).
    pub commit: String,
    pub kept: String,
    pub created_ms: u64,
    pub updated_ms: u64,
    pub ended_ms: Option<u64>,
    /// The reviewer's model: "" the lead's, "off" no reviewer.
    pub reviewer_model: String,
    /// Its budgets (minutes, dollars) and what it has used: the clock (paused while it waits on you or a limit,
    /// moved on by the tick), the dollars and tokens its lead's turns and its reviewer cost.
    pub time_min: u32,
    pub spend_usd: f64,
    pub clock_ms: u64,
    pub tick_ms: u64,
    pub spent_usd: f64,
    /// What its lead's turn under way has used so far on top of `spent_usd`, priced from its transcript by the tick
    /// (hub/loops/loop_spend.rs loop_spend_watch), so its spend moves while a round runs; 0 once the turn's cost is
    /// counted into `spent_usd`.
    pub live_usd: f64,
    pub tokens: u64,
    /// The lead's cost as last seen (its process's running total), and how far into its transcript tokens were read.
    pub cost_seen: f64,
    pub log_at: u64,
    pub scope: Vec<String>,
    pub signoff: Vec<String>,
    pub mates: Vec<Mate>,
    /// Files you let it change anyway (out of scope, a test it edited, shared with another loop or team).
    pub allowed: Vec<String>,
    /// Which stop it hit ("rounds", "time", "spend", "progress", "tests", "scope", "outside", "shared", "premise",
    /// "error", "you", "mate": a teammate went quiet twice, "decide": a decision waits for you before it's acted on,
    /// or "check": its lead proposed a check command before round 1, for you to decide), the files that stop is about, and who else is changing them (a "shared" stop).
    pub stop: String,
    pub stop_files: Vec<String>,
    pub stop_with: String,
    /// Who that is, to wait for or pause: its run id, or `team:<lead>:<teammate's call>`; and its round when you chose
    /// to wait (a "held" run goes on once that round is over).
    pub stop_with_id: String,
    pub wait_round: u32,
    /// The sign-off paths it touched (commit-on-green waits for you then).
    pub signoff_hit: Vec<String>,
    /// Started by its schedule (not by you).
    pub scheduled: bool,
    /// Finished more than 7 days ago: it shows under History, not Finished (set as runs are read for the window).
    pub history: bool,
    /// The judgment calls its lead (or a teammate) made on its own, oldest first (hub/loops/loop_decisions.rs). Only
    /// `update_run` writes them: a save of the rest of the run keeps them as they are kept.
    pub decisions: Vec<Decision>,
    /// The loop's "done when" as it was when started.
    pub done_when: String,
    /// The check command its lead proposed before round 1 (a "check" stop shows it); "" when it found none.
    pub proposed: String,
    /// Its teammates whose lead was asked once to wake them when they went quiet (hub/loops/loop_quiet.rs): a second time
    /// stops the run.
    pub quiet_mates: Vec<String>,
    /// Files outside the run's folder its lead or a teammate wrote (an edit tool's path, a shell command's target),
    /// absolute, in the order first seen: Discard never puts these back.
    pub outside: Vec<String>,
    /// Files inside its folder its lead or a teammate wrote (an edit tool's path, a shell command's target), each from
    /// the repository's top as git names it, in the order first seen: the run's own, which Commit and Discard work on;
    /// whatever else changed in the folder since it began is another session's, and they leave it be (#986).
    /// `own_kept`: this run keeps them (false: a run from before, whose Commit and Discard take the folder's whole diff).
    pub own: Vec<String>,
    pub own_kept: bool,
    /// The files changed in its folder since it began that weren't its own, left as they were when it was discarded.
    pub left: Vec<String>,
    /// The loop's decisions setting as it was when started ("oneway", "every", "none"; "" from before it existed:
    /// "oneway").
    pub decide: String,
    /// The loop's rules beyond its goal as they were when started (More `alone`, `asks`), and the notes it carried
    /// into this run: its lead got them with round 1.
    pub alone: String,
    pub asks: String,
    pub notes: Vec<Note>,
    /// The one-way commands you approved on this run and it hasn't run yet, each as hub/loops/loop_oneway.rs names one
    /// (`git push origin work`): Cue's watch on its shell commands lets each through once, and asks for anything else.
    pub approved: Vec<String>,
    /// What this run's record keeps beyond the rest: 0, a run from before these were kept (2026-11-14); 1, its work
    /// time per round, all its spend in parts that add up to `spent_usd`, and its waits on you. The window says what
    /// an older run doesn't know rather than show numbers that don't add up.
    pub books: u32,
    /// Its spend outside its rounds: before round 1 (its lead proposing a check, round 0) and the commit turn after
    /// green. With each round's `usd` and `review_usd` they add up to `spent_usd`.
    pub before_usd: f64,
    pub commit_usd: f64,
    /// Work time before round 1 (the clock while its lead proposed a check): with each round's `work_ms`, `clock_ms`.
    pub before_ms: u64,
    /// Its waits on you: how many times it came to wait for you (a stop that wasn't yours to make, green with nobody to
    /// commit, a question of its lead's; a decision that asks counts as that decision, `Decision.asked`), the time it
    /// waited in all, each wait as [from, to], and the one open now (`wait_from`; `ask_from` for a lead's question).
    pub waits: u32,
    pub waited_ms: u64,
    pub waited: Vec<[u64; 2]>,
    pub wait_from: Option<u64>,
    pub ask_from: Option<u64>,
    /// Its lead's turn under way carries your answers to decisions that asked (its words don't replace the round's).
    pub answering: bool,
    /// When its commit landed; `ended_ms` stays when its work ended (green), so a late commit doesn't move it.
    pub committed_ms: Option<u64>,
    /// You were told it has used 80% of its spend (once a run).
    pub spend_warned: bool,
    /// You let its loop's next scheduled run go while it waits on you (Let tonight's run go): it holds none back.
    pub lets_next: bool,
    /// You asked it to pause before its next round (Up next's Pause before it): the round's end pauses it instead.
    pub pause_next: bool,
    /// That next round's message, kept while it's paused before it: Resume sends it as the round's start.
    pub held_round: String,
    /// When you last saved an edit of its loop while it ran (ipc/loops.rs save_live): the fields that edit sets
    /// (`take_edit`) win over a copy of the run read before it, so the runner saving an older copy never puts them back.
    pub edited_ms: u64,
    /// What those edits changed that its lead hasn't been told yet ("goal", "done_when"…): the next round's message
    /// tells it (hub/loops/loop_decisions.rs loop_with_changes). Only `update_run` writes it, as with its decisions.
    pub edited: Vec<String>,
    /// Those taken for round `edited_round`'s message and not yet known to have reached its lead: sent, they're
    /// dropped; not sent (or Cue ended first), they go back to `edited`. Only `update_run` writes them.
    pub edited_taken: Vec<String>,
    pub edited_round: u32,
    /// How it was made ready before it started, when it came from a loop drafted in a chat (hub/loops/loop_from_chat.rs):
    /// each setup step, run or skipped, and what its check said then. Set once, after it starts: a copy of the run
    /// read before that (the runner's) never takes them off (`save_run`).
    pub setup: Vec<SetupStep>,
    pub ready: String,
    /// The loop's "when something fails" as it was when started (More `report`): true, it finds and reports to the
    /// Desk lead, never fixes, reviews or commits.
    pub report: bool,
    /// Its loop's checks page as it was when started (More `checks`): "" none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub checks: String,
    /// While its lead's turn is under way: the background command it has been waiting on longest, in its own words
    /// ("cargo test"), and when that started; "" and 0 otherwise. Set as runs are read for the window
    /// (hub/loops/runner.rs `loop_runs`), from what Claude Code says it runs (hub/loops/loop_jobs.rs).
    pub waiting_on: String,
    pub waiting_ms: u64,
}

/// A setup step of a drafted loop as Start ran it: the command, and why it was skipped ("" it ran).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SetupStep {
    pub run: String,
    pub skipped: String,
}

/// A question its lead ended a turn on (an "ask" stop), and your answer to it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Asked {
    pub q: String,
    pub answer: String,
    pub at_ms: u64,
}

impl Run {
    /// The FOUND lines kept on each round (written as its lead says them, hub/loops/loop_report.rs), with any this copy
    /// adds: a copy read before one came in never drops it.
    fn take_found(&mut self, kept: &Run) {
        for k in &kept.rounds {
            let Some(r) = self.rounds.iter_mut().find(|r| r.n == k.n) else { continue };
            let mine = std::mem::take(&mut r.found);
            r.found = k.found.clone();
            for f in mine {
                if !r.found.contains(&f) {
                    r.found.push(f);
                }
            }
        }
    }

    /// The fields an edit of its loop while it runs sets (ipc/loops.rs save_live), taken from `kept` when `kept` has
    /// the newer edit; and what its lead is still to be told of it, always as kept. Its setup too, when this copy was
    /// read before it was set.
    fn take_edit(&mut self, kept: &Run) {
        if self.setup.is_empty() && self.ready.is_empty() {
            self.setup = kept.setup.clone();
            self.ready = kept.ready.clone();
        }
        self.edited = kept.edited.clone();
        self.edited_taken = kept.edited_taken.clone();
        self.edited_round = kept.edited_round;
        if kept.edited_ms <= self.edited_ms {
            return;
        }
        self.edited_ms = kept.edited_ms;
        self.goal = kept.goal.clone();
        self.done_when = kept.done_when.clone();
        self.check_cmd = kept.check_cmd.clone();
        // Never below the round this copy reached: a runner that moved on under the old limit keeps its round within it.
        self.max_rounds = kept.max_rounds.max(self.round);
        self.time_min = kept.time_min;
        // A budget the edit raised warns again at its own 80% (ipc/loops.rs take_edit); this copy's mark was the old one's.
        if kept.spend_usd != self.spend_usd {
            self.spend_warned = kept.spend_warned;
        }
        self.spend_usd = kept.spend_usd;
        self.scope = kept.scope.clone();
        self.signoff = kept.signoff.clone();
        self.on_green = kept.on_green.clone();
        self.reviewer_model = kept.reviewer_model.clone();
        self.decide = kept.decide.clone();
    }

    /// Its spend in the parts it was kept in: before round 1, each round's lead and reviewer, the commit turn.
    pub fn spend_parts(&self) -> f64 {
        self.before_usd + self.commit_usd + self.rounds.iter().map(|r| r.usd + r.review_usd).sum::<f64>()
    }

    /// How many times it needed you (each decision that asked, each other wait), or None for a run from before its
    /// waits were kept: nobody can say then. Some(0) is the only case the window says "didn't need you".
    pub fn asked_you(&self) -> Option<u32> {
        let asked = self.decisions.iter().filter(|d| d.asked).count() as u32;
        (self.books >= 1).then_some(asked + self.waits)
    }

    /// Its waits on you kept as it's saved at `now`: one opens when it comes to need you (a stop, not one you made: that
    /// was yours; green only when it was to commit and that waits for your approval, on main or a sign-off path: green
    /// on a loop that waits for you on green has simply ended, however long it sits), and closes when it goes on or
    /// you close it; a lead's question closes once it isn't working. Only on runs that keep them (`books`): an older
    /// run's waits were never seen begin.
    pub fn note_waits(&mut self, now: u64) {
        if self.books < 1 {
            return;
        }
        let ended_green = self.status == "green" && self.on_green != "commit";
        let waits = self.needs_you() && self.stop != "you" && !ended_green;
        if waits && self.wait_from.is_none() {
            self.wait_from = Some(now);
            if self.stop != "decide" {
                self.waits += 1;
            }
        } else if !waits {
            if let Some(from) = self.wait_from.take() {
                self.waited_ms += now.saturating_sub(from);
                self.waited.push([from, now]);
            }
        }
        if !matches!(self.status.as_str(), "working" | "checking" | "reviewing") {
            self.ask_closed(now);
        }
    }

    /// A question of its lead's that waited on you, over at `at`.
    pub fn ask_closed(&mut self, at: u64) {
        if let Some(from) = self.ask_from.take() {
            self.waited_ms += at.saturating_sub(from);
            self.waited.push([from, at]);
        }
    }
}

/// A judgment call a loop's lead made that its goal didn't settle (a `DECISION:` line it wrote), and what you did
/// with it: still "open", "kept" (you looked and it stands), or "changed" (your correction, sent with round
/// `applied_round`; 0: waiting for the next round). One that waits for you before it's acted on (one-way, or every
/// decision by the loop's setting) is "asking" until you answer: "approved", "changed" (do this instead), or
/// "declined" (you stopped the run there).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Decision {
    /// "d1", "d2"… in the order they were made.
    pub id: String,
    pub text: String,
    pub why: String,
    pub files: Vec<String>,
    /// The teammate that made it; "": the lead.
    pub by: String,
    /// The round it was made in, of how many then ("round 2 of 5").
    pub round: u32,
    pub of: u32,
    pub at_ms: u64,
    pub status: String,
    pub change: String,
    pub applied_round: u32,
    /// The reviewer's flag on it: why it's risky ("" none).
    pub risky: String,
    /// "reversible" or "one-way" (as its lead said, or as Cue made it: `cue`), "" when its lead didn't say; and why,
    /// in a few words.
    pub kind: String,
    pub kind_why: String,
    /// What a one-way decision would do (the command), as its lead wrote it.
    pub does: String,
    /// Why Cue counts it one-way whatever its lead said ("" Cue doesn't): a sign-off path, a file outside its folder,
    /// tests taken out, a command that can't be undone.
    pub cue: String,
    /// It stopped the run for you (asked before acting), and the lead has been told your answer.
    pub asked: bool,
    pub told: bool,
}

/// A finding of the reviewer's: how much it matters ("blocking", "should-fix", "note"), where (file:line), what.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Finding {
    pub severity: String,
    pub file: String,
    pub text: String,
}

/// The reviewer's pass over a round: its model, its findings, its answer to the premise question (does this do
/// what was meant, not only what was said), what it cost, or why it couldn't run.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Review {
    pub model: String,
    pub findings: Vec<Finding>,
    /// The lead's decisions the reviewer flags as risky: (decision id, why).
    pub risky: Vec<(String, String)>,
    pub premise_ok: bool,
    pub premise: String,
    pub error: String,
    pub usd: f64,
    pub tokens: u64,
}

impl Review {
    pub fn blocking(&self) -> Vec<&Finding> {
        self.findings.iter().filter(|f| f.severity == "blocking").collect()
    }
}

/// One round: when it started, and its check as Cue ran it (None until it has).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Round {
    pub n: u32,
    pub started_ms: u64,
    pub checked_ms: Option<u64>,
    pub pass: Option<bool>,
    /// The check's exit code (None: it was killed, or couldn't start).
    pub exit: Option<i32>,
    /// Test counts, when its output says them (cargo, pytest, jest, vitest, node's runner).
    pub passed: Option<u32>,
    pub failed: Option<u32>,
    /// The last lines of its output.
    pub tail: String,
    /// How long the check took.
    pub check_ms: u64,
    /// What was sent into this round (your notes, for a Send fixes round).
    pub notes: String,
    /// The failing tests its output names, the files changed by the end of it (since the run began), a hash of the
    /// folder's diff then (the same twice: the round changed nothing), and what the lead said it did.
    pub failing: Vec<String>,
    pub files: Vec<String>,
    pub diff: String,
    pub said: String,
    /// The reviewer's pass, when the check passed and a reviewer is on.
    pub review: Option<Review>,
    /// What its lead's turns in it cost, dollars; what its reviewer's passes in it cost (every pass, a retried one too:
    /// `review` keeps only the last).
    pub usd: f64,
    pub review_usd: f64,
    /// Its work time: the run's clock while this round was under way (not while it waited on you).
    pub work_ms: u64,
    /// `said` is from a turn that didn't hand the round to its check (it asked you, or waited for its teammates): a
    /// later turn's words replace it, unless that turn only carried your answers.
    pub said_wip: bool,
    /// The questions its lead asked you in this round (an "ask" stop), each with your answer, oldest first.
    pub asked: Vec<Asked>,
    /// A run that only reports: the problems its lead found this round, each a `FOUND:` line's words.
    pub found: Vec<String>,
}

impl Run {
    /// Cue is running it: its lead at work, its check running, or waiting out a usage limit.
    pub fn active(&self) -> bool {
        matches!(self.status.as_str(), "working" | "checking" | "reviewing" | "limited" | "committing")
    }

    /// Under way, or waiting to go on (paused, or held): another run of its loop can't start alongside it.
    pub fn live(&self) -> bool {
        self.active() || matches!(self.status.as_str(), "paused" | "held")
    }

    /// It waits on you: green with nobody to commit, or stopped.
    pub fn needs_you(&self) -> bool {
        matches!(self.status.as_str(), "green" | "stopped")
    }

    /// The next run of its loop waits for it: it's live, or stopped mid-way on a question for you (a decision, the
    /// check to use, a question of its lead's) and goes on once you answer. A result waiting for your review doesn't,
    /// nor a question you let the next go past (`lets_next`: only while it waits; answered, it holds again).
    pub fn holds_next(&self) -> bool {
        self.live() || (self.waits_on_you() && !self.lets_next)
    }

    /// Stopped mid-way on a question for you (a decision, the check to use, a question of its lead's).
    pub fn waits_on_you(&self) -> bool {
        self.status == "stopped" && matches!(self.stop.as_str(), "decide" | "check" | "ask")
    }

    /// Done with: it ended and you dealt with it (committed, set aside, discarded).
    pub fn closed(&self) -> bool {
        !self.active() && !self.needs_you() && self.status != "paused" && self.status != "held"
    }
}

/// How long a finished run shows under Finished before it moves to History.
pub const HISTORY_AFTER_MS: u64 = 7 * 24 * 3600 * 1000;

/// The runs with `history` set as of `now`: closed, and ended more than 7 days ago.
pub fn with_history(mut runs: Vec<Run>, now: u64) -> Vec<Run> {
    for r in &mut runs {
        r.history = r.closed() && r.ended_ms.is_some_and(|e| now.saturating_sub(e) > HISTORY_AFTER_MS);
    }
    runs
}

/// Held while a run is read and written back whole, so a save never loses decisions written meanwhile.
static RUN_WRITES: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// A run saved (its id given when new), as kept. Its decisions are the ones kept already (`update_run` owns them):
/// the runner saves a copy it read before a decision came in, or before you changed one. So is a live edit of its
/// loop (`Run::take_edit`).
pub fn save_run(r: &Run) -> Option<Run> {
    let _held = crate::locking::lock(&RUN_WRITES, "loop run writes");
    let mut r = r.clone();
    if let Some(kept) = (!r.id.is_empty()).then(|| run(&r.id)).flatten() {
        r.take_edit(&kept);
        r.take_found(&kept);
        r.decisions = kept.decisions;
    }
    write_run(r)
}

/// A run saved as `save_run` saves one, unless `stop` says no for the run as it's kept now: read, decided and written
/// under the one hold, so nothing written meanwhile (a change of yours to a decision) slips in between. Err(the run as
/// kept) when it wasn't saved; Ok(None) when the database couldn't take it.
pub fn save_run_unless(r: &Run, stop: impl FnOnce(&Run) -> bool) -> Result<Option<Run>, Run> {
    let _held = crate::locking::lock(&RUN_WRITES, "loop run writes");
    let mut r = r.clone();
    if let Some(kept) = (!r.id.is_empty()).then(|| run(&r.id)).flatten() {
        if stop(&kept) {
            return Err(kept);
        }
        r.take_edit(&kept);
        r.take_found(&kept);
        r.decisions = kept.decisions;
    }
    Ok(write_run(r))
}

/// Run `id` changed by `f` as it's kept now (read and written back with no other save between): its decisions
/// change only this way. The run as kept, None when it's gone.
pub fn update_run(id: &str, f: impl FnOnce(&mut Run)) -> Option<Run> {
    let _held = crate::locking::lock(&RUN_WRITES, "loop run writes");
    let mut r = run(id)?;
    f(&mut r);
    write_run(r)
}

/// `update_run` when `f` says it changed run `id` (true): written then; else left as kept, unwritten. As
/// `save_run_unless` answers: Ok(Some(the run as kept)) written, Ok(None) the database couldn't take it, Err(it as
/// kept) not changed. None: it's gone.
pub fn update_run_if(id: &str, f: impl FnOnce(&mut Run) -> bool) -> Option<Result<Option<Run>, Run>> {
    let _held = crate::locking::lock(&RUN_WRITES, "loop run writes");
    let kept = run(id)?;
    let mut r = kept.clone();
    if !f(&mut r) {
        return Some(Err(kept));
    }
    Some(Ok(write_run(r)))
}

/// Tests: the database refuses (`on`) or takes again every change to a kept run, as a full disk or a locked file would.
#[cfg(test)]
pub(crate) fn refuse_run_changes(on: bool) {
    let sql = if on {
        "CREATE TRIGGER IF NOT EXISTS refuse_run_changes BEFORE UPDATE ON loop_runs BEGIN SELECT RAISE(ABORT, 'refused'); END"
    } else {
        "DROP TRIGGER IF EXISTS refuse_run_changes"
    };
    with(|c| c.execute(sql, [])).unwrap();
}

fn write_run(mut r: Run) -> Option<Run> {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let now = now_ms();
    if r.id.is_empty() {
        r.id = format!("r{now}-{}", NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        r.created_ms = now;
    }
    r.updated_ms = now;
    r.note_waits(now);
    let data = serde_json::to_string(&r).ok()?;
    with(|c| c.execute(
        "INSERT INTO loop_runs (id, loop_id, session_id, status, created_ms, updated_ms, data) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(id) DO UPDATE SET session_id = ?3, status = ?4, updated_ms = ?6, data = ?7",
        params![r.id, r.loop_id, r.session_id, r.status, r.created_ms as i64, now as i64, data],
    ))?;
    // Whoever watches the runs (`runs_saved`) looks again.
    runs_saved().notify_one();
    Some(r)
}

/// Rung on every save of a run: a watcher that waits on it reads the runs again (one that came to need you, say).
pub fn runs_saved() -> &'static tokio::sync::Notify {
    static N: std::sync::OnceLock<tokio::sync::Notify> = std::sync::OnceLock::new();
    N.get_or_init(tokio::sync::Notify::new)
}

/// Every run, the newest first.
pub fn runs() -> Vec<Run> {
    with(|c| {
        let mut q = c.prepare("SELECT data FROM loop_runs ORDER BY created_ms DESC, id DESC")?;
        let rows = q.query_map([], |r| r.get::<_, String>(0))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
    })
    .unwrap_or_default()
    .iter()
    .filter_map(|d| serde_json::from_str(d).ok())
    .collect()
}

/// One run by its id.
pub fn run(id: &str) -> Option<Run> {
    let data = with(|c| c.query_row("SELECT data FROM loop_runs WHERE id = ?1", params![id], |r| r.get::<_, String>(0)).map(Some).or_else(|e| if e == rusqlite::Error::QueryReturnedNoRows { Ok(None) } else { Err(e) }))??;
    serde_json::from_str(&data).ok()
}

#[cfg(test)]
mod found_tests {
    use super::{Round, Run};

    #[test]
    fn a_copy_read_before_a_found_line_came_in_keeps_it() {
        // Kept: round 1's two lines, written mid-turn. The runner's copy, read before the second, adds its own.
        let round = |found: &[&str]| Round { n: 1, found: found.iter().map(|f| f.to_string()).collect(), ..Default::default() };
        let kept = Run { rounds: vec![round(&["a", "b"])], ..Default::default() };
        let mut older = Run { rounds: vec![round(&["a", "c"])], ..Default::default() };
        older.take_found(&kept);
        assert_eq!(older.rounds[0].found, ["a", "b", "c"]);
    }
}
