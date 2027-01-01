//! Where an item's finishing is: its commit waiting on files another session is editing, and the steps of its landing
//! and install (desk/hub/landing/finish.rs).

use serde::{Deserialize, Serialize};

/// A commit waiting for files another session is editing: the item's files to commit (its folder, the path there),
/// the machine they're on ("" here), which of them are busy and who has them, and why it couldn't commit once free.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct CommitWait {
    pub files: Vec<(String, String)>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub machine: String,
    #[serde(default)]
    pub busy: Vec<BusyFile>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub error: String,
}

/// Where an item's finishing is (desk/hub/landing/finish.rs).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Finish {
    /// "commit" (being made) | "line" (in its own copy, waiting in the landing line: `wait` says on what) |
    /// "code_check" (Cue's code check runs on its copy before it joins the line, #1427) |
    /// "checking" (its check runs before it lands) | "check_failed" | "review" (its pull request is open: `pr`) |
    /// "try" (#1483: checked, on its own copy, waiting for your Looks right before it lands; not on main yet, the same
    /// kind of wait as "review": desk/hub/landing/try_first.rs) |
    /// "pr_failed" (its branch couldn't be pushed or its pull request opened) | "pr_closed" | "landing" (made,
    /// and not on main yet: `wait` says where it is) | "queued" (for
    /// the next install) | "building" | "installing" | "starting" | "word" (the word check found one) | "conflict"
    /// (the merge of its crew's branch) | "error" (git couldn't commit) | "failed" (the build) | "rolled_back" (the
    /// new Cue didn't start) | "checked" (it went to check: nothing to install, or installed).
    pub step: String,
    /// When this step began (ms). For "queued", when it was queued: the install waits for the latest of those.
    pub at: u64,
    /// When its finishing last moved (ms, #1580): its check began, it landed, a step of its check or after landing
    /// began. The stuck alert's clock (desk/hub/lead/feed.rs), with `at`'s when later; `at` itself is kept, as it's
    /// also its place in the landing line. 0: never.
    #[serde(default, skip_serializing_if = "super::is_zero_u64")]
    pub moved: u64,
    /// The commit on the main line that has its work (full), and the repository it's in: what the install builds
    /// and what the installed Cue is asked to have. Empty while none is made (nothing to commit).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub commit: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub repo: String,
    /// The Desk's branch for finished work it landed on, "" for the main line (#1746): its steps after landing run on
    /// that branch, the app is built from its tip, and a full run's take-back moves it (desk/hub/landing/line_folder.rs).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub line: String,
    /// When the lead moved it up in the landing line (LAND FIRST, #347; ms): it lands before items it wasn't put
    /// ahead of, the latest moved first.
    #[serde(default, skip_serializing_if = "super::is_zero_u64")]
    pub first: u64,
    /// What it waits on in the landing line ("the main checkout is in the middle of a merge"), or where its work
    /// is while it isn't on main ("on fix-header, not main").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub wait: String,
    /// When it began to wait for its work to be on main (ms): past `desk_finish::WAIT_ASK_MS` it's asked of you. In
    /// review, when its pull request was first seen merged but not on main (desk/hub/landing/pr.rs).
    #[serde(default, skip_serializing_if = "super::is_zero_u64")]
    pub wait_from: u64,
    /// Waiting in the landing line on a git lock file a git that's gone left behind (#2055, desk/hub/landing/git_lock.rs):
    /// its path, and when it was made (ms). The window offers Clear it; "" while it waits on nothing of the kind.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lock: String,
    #[serde(default, skip_serializing_if = "super::is_zero_u64")]
    pub lock_at: u64,
    /// What stopped it, in one plain line (git's own words go in `log`): the window shows it as needing you, or as
    /// stopped while its Desk lead has it (`lead`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub question: String,
    /// Its stop went to its Desk's lead (#483): it sends it back or clears the way; not yours unless the lead asks.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lead: bool,
    /// The end of the install's log, when the build failed or the new Cue didn't start.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub log: String,
    /// The install it's in (the tag Cue gave it), once one started.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tag: String,
    /// "Install now": the install starts without waiting for more items or for sessions mid-turn.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub now: bool,
    /// Its "queued" (and "installing") is for its Desk's own steps after landing, gathered till Install now (#1264,
    /// desk/hub/landing/steps_queue.rs), not for an install of the app: the app's installer never takes it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub steps_wait: bool,
    /// Its "checking" is its check in the shared folder before it's committed (#2114,
    /// desk/hub/landing/shared_check.rs): cut short by a quit, the tick runs it again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shared_check: bool,
    /// Files left out of its commit in a shared folder (absolute paths): another session was editing them, or changed
    /// them too in a way that can't be told apart from the item's. They stay in the folder, uncommitted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub without: Vec<String>,
    /// The tree its check last passed on (or ran with none to run): a wait in the landing line doesn't check it again.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub checked: String,
    /// Landed with no check to run (its repository has none): shown as "landed, not checked".
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unchecked: bool,
    /// The way it landed by (desk/ways.rs), by name, when its Desk had more than its own: kept so the item says it
    /// ("Landed · Quick, not checked") whatever the Desk's ways are later.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub way: String,
    /// Its pull request's link, once the Desk opened one (step "review", desk/hub/landing/pr.rs).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pr: String,
    /// The branch its pull request goes into ("main"): once merged, the main checkout is brought up to it only while
    /// that's the branch it's on.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub base: String,
    /// In review and waiting on you (#2013, desk/hub/landing/pr_stand.rs): a person must act on GitHub (merge it,
    /// approve it, mark it ready, look at commits Cue didn't push). `wait` says what; the window lists it as yours.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub you: bool,
    /// Its lead was told this round why its pull request isn't merging (#2013): told once, not each minute.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub told: bool,
    /// The commit Cue asked GitHub to bring up to date with its base (#2013): GitHub's merge of the base onto it is
    /// then taken as Cue's own head, as Cue asked for it; nothing else is.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub updated: String,
    /// Cue turned GitHub's auto-merge off for its pull request, which it had turned on as it opened, as its Desk no
    /// longer merges green ones (#2110, desk/hub/landing/pr_auto.rs `auto_left`): turned on again by a person, it's left.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub auto_off: bool,
    /// Its Desk lands through GitHub's merge queue (#1541, desk/hub/landing/pr_queue.rs), and where its pull request is
    /// there: "testing" (GitHub's checks run; it joins once they pass), "queued" (in the merge queue: `wait` says its
    /// place), "out" (not in the queue: `wait` says why). "" for any other landing.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub queue: String,
    /// Its project pushes main after each landing: "pushed", or why it couldn't ("" when nothing was pushed).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pushed: String,
    /// The merges of its crew's branches into the main line (main checkout, merge commit): with `commit_in`, what its
    /// own work changed, so an item that changed nothing the app runs isn't installed (#408).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub merges: Vec<(String, String)>,
    /// Work on Cue's add-on (#565): the add-on's main checkout and the commit on its main line that has the work.
    /// The install isn't done until the running Cue was built with that commit of the add-on too.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub addon_repo: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub addon: String,
    /// It went to check with nothing to install, its own work outside the app (mocks, notes, plans, #408): its line
    /// says "Mocks · open the canvas", not "In the app" (#436).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mocks: bool,
    /// How the running Cue has its work, set as it goes to check (#2067, desk/hub/landing/in_app.rs): "installed",
    /// "window" (its window's files served in place, no install), "missing" (not yet: `app_why`), or "" when nothing
    /// of it goes into the app.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub in_app: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub app_why: String,
    /// This round (since its DONE) made a commit of its work on a main line (#967): one that made none, nothing merged
    /// either, has nothing new to install.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub made: bool,
    /// How many of its changes on its own branch aren't on main (#448, desk/hub/landing/unlanded.rs): it stays to check,
    /// saying so, and isn't closed till they are.
    #[serde(default, skip_serializing_if = "super::is_zero")]
    pub unlanded: usize,
    /// Stopped on edits in the main folder that are already on its branch (#659, desk/hub/landing/clear_land.rs):
    /// those files (relative to `clear_in`), what Clear and land sets back; `clear_keep` the files in the way that
    /// also hold another session's edits, left alone, with who; `clear_sha` its branch tip they were matched to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clear: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clear_keep: Vec<(String, String)>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub clear_in: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub clear_sha: String,
    /// Its landing's steps as they ran this round (#1127): each one that passed, and the one that failed with the
    /// command it ran and its first error lines. A retry carries on from the failed one: those passed on the same
    /// tree (a check) or already done (its commit, push and steps after landing) aren't run again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ran: Vec<Ran>,
    /// Your Looks right on it while it waited to try (step "try", #1483, desk/hub/landing/try_first.rs): it lands
    /// without waiting again, and once its steps after pass it's done, with no second check.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub approved: bool,
    /// It stopped once already and was tried again by itself (#1731, desk/hub/landing/retry.rs): the next stop goes
    /// to the lead. Kept through that retry; a new DONE starts without it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub retried: bool,
}

/// One step of an item's landing (#1127): `step` is which part ("check", "commit", "push", "after", "install",
/// "review"), `name` the step's own name in it ("Unit tests"; "" for a part with one), `cmd` what it ran.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Ran {
    pub step: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cmd: String,
    pub ok: bool,
    /// Failed: why ("failed", "took over 15 minutes and was stopped") and its first error lines.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub said: String,
    /// The tree or commit it ran on ("" when it doesn't matter): a check passed on another tree is run again.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub on: String,
    pub at: u64,
}

impl Finish {
    /// Step `r` kept: in place of an earlier run of the same step (part and name), else after the others.
    pub fn record(&mut self, r: Ran) {
        self.ran.retain(|x| !(x.step == r.step && x.name == r.name));
        self.ran.push(r);
    }

    /// Whether step `name` of part `step` passed (on `on`, when that's given).
    pub fn passed(&self, step: &str, name: &str, on: &str) -> bool {
        self.ran.iter().any(|r| r.ok && r.step == step && r.name == name && (on.is_empty() || r.on == on))
    }

    /// The part that failed and stopped it, if one did.
    pub fn failed(&self) -> Option<&Ran> {
        self.ran.iter().rev().find(|r| !r.ok)
    }

    /// Whether its work is on its main line already (its commit step passed): a retry or a check needn't land it again.
    pub fn landed(&self) -> bool {
        self.passed("commit", "", "")
    }
}

/// The first lines of a failed step's output that say what went wrong (#1127): those from the first line naming an
/// error or a failure, else its first lines; at most `n`, each cut to 200 characters.
pub fn first_error_lines(said: &str, n: usize) -> String {
    let lines: Vec<&str> = said.lines().filter(|l| !l.trim().is_empty()).collect();
    let bad = |l: &str| {
        let l = l.to_lowercase();
        ["error", "fail", "panic", "fatal", "not found", "no such file", "exception"].iter().any(|w| l.contains(w))
    };
    let from = lines.iter().position(|l| bad(l)).unwrap_or(0);
    lines[from..].iter().take(n).map(|l| l.chars().take(200).collect::<String>()).collect::<Vec<_>>().join("\n")
}

/// A file another session at work is editing, and that session's name.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct BusyFile {
    pub path: String,
    pub by: String,
}
