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
    /// "checking" (its check runs before it lands) | "check_failed" | "review" (its pull request is open: `pr`) |
    /// "pr_failed" (its branch couldn't be pushed or its pull request opened) | "pr_closed" | "landing" (made,
    /// and not on main yet: `wait` says where it is) | "queued" (for
    /// the next install) | "building" | "installing" | "starting" | "word" (the word check found one) | "conflict"
    /// (the merge of its crew's branch) | "error" (git couldn't commit) | "failed" (the build) | "rolled_back" (the
    /// new Cue didn't start) | "checked" (it went to check: nothing to install, or installed).
    pub step: String,
    /// When this step began (ms). For "queued", when it was queued: the install waits for the latest of those.
    pub at: u64,
    /// The commit on the main line that has its work (full), and the repository it's in: what the install builds
    /// and what the installed Cue is asked to have. Empty while none is made (nothing to commit).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub commit: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub repo: String,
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
}

/// A file another session at work is editing, and that session's name.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct BusyFile {
    pub path: String,
    pub by: String,
}
