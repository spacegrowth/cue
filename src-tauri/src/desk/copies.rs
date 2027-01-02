//! An item's copies of its repository (desk/hub/landing): its own copy here, its work on another machine, the copy
//! the lead asked for, and a dropped item's kept copy.

use super::DeskItem;
use serde::{Deserialize, Serialize};

/// An item's own copy of its repository (desk/hub/landing/trees.rs): the main checkout it's from, the copy's folder, its
/// branch ("desk/<item>"), the main line's commit it started from, and which of the repository's copies it is (1..).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct ItemTree {
    pub repo: String,
    pub path: String,
    pub branch: String,
    #[serde(default)]
    pub base: String,
    #[serde(default)]
    pub slot: u32,
    /// A branch the lead named for it (COPY, #557), in a repository of its choosing (the add-on's, say): its work is
    /// committed on that branch and stays there. Never landed on a main line, and the branch is never removed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub keep: bool,
    /// A copy of Cue's add-on (#565): the main checkout of the Cue it's built into. At its DONE its branch is merged
    /// into the add-on's main line and that Cue installed with it, as Cue's own items land.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub addon_of: String,
    /// On a branch of its own in the project's own folder ("A branch", desk/hub/landing/in_place.rs): `path` is the
    /// main checkout itself, never removed or moved; at the end it's switched back onto the main line.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub in_place: bool,
    /// In place: the main line the folder was switched from, as its holder is told it (`tree_line`), so the words
    /// never ask git while the Desk is held. Saved; empty in a tree saved before it was kept.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub main_line: String,
    /// In place: the commit its work landed as on the main line while the folder couldn't go back onto it yet, and the
    /// folder's files as landed (a tree). It finishes once the folder is back (desk/hub/landing/trees.rs).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub landed: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub landed_work: String,
    /// A copy of this Cue's own source, noted as the copy is made (desk/hub/landing/trees.rs `desk_tree_ready`): its
    /// holder is told to run the tests for what it changed. Saved, so the words never read a file while the Desk is held.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub card_tests: bool,
    /// The branch its Desk's finished work goes on instead of main (#1190, desk/lands.rs `onto_of`), as the copy was
    /// made: cut from that branch (made from main when new), its work landed there. "" for main.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub onto: String,
    /// Its Desk's branch for finished work changed after this copy was made (#1221): `onto` is the new one, and its work
    /// lands there from where it started (`base`), never measured from where it meets the new line.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub line_changed: bool,
    /// Cut from its Desk's branch as its remote has it (#1222, item_branch.rs `line_start`), not the branch here (behind
    /// it, or holding another session's unpushed work): its work lands from where it started (`base`), never measured
    /// from where it meets the branch here.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub from_remote: bool,
    /// As it's made only: the commit to cut it from instead of its line's tip here (a Desk landing by pull request
    /// starts from its line as the remote has it, #1540, desk/hub/landing/pr_line.rs). Never saved.
    #[serde(skip)]
    pub start: String,
}

impl ItemTree {
    /// What its holder is told of testing, after the words on its copy, as its Desk's Tests setting says (#780,
    /// desk/lands.rs): in this Cue's own source, how to run the tests for what it changed (tests/run.sh card) or every
    /// test; nothing in any other project. Whatever the Tests setting, the code check too (#1427): every landing runs
    /// it, so work that fails it comes back.
    pub(crate) fn card_tests_line(&self, tests: &str) -> String {
        if !self.card_tests {
            return String::new();
        }
        let tests = match tests {
            "changed" => " Before you say done, run tests/run.sh card: it runs the tests for what you changed. Don't run the full suite: it runs after landing.",
            "none" => "",
            "changed_full" => " While you work, run tests/run.sh card: it runs the tests for what you changed. Just before you say done, run the full suite once: CUE_FULL_RUN=1 tests/run.sh.",
            _ => " Before you say done, run the full suite: CUE_FULL_RUN=1 tests/run.sh.",
        };
        format!("{tests}{CODE_CHECK_LINE}")
    }
}

/// What every holder working on Cue's own source is told of the Desk's landing check (#1427, #1434), here or on
/// another machine.
pub(crate) const CODE_CHECK_LINE: &str = " Before you say DONE, run the Desk's landing check and fix what it finds: node scripts/check-window.mjs . (the window loads), node tests/html_escape.test.js (no value unescaped in the window's HTML) and cd src-tauri && cargo run -q -p xtask -- check (file and function sizes, the code inventory). Cue runs the same on your work at DONE: what fails comes straight back to you.";

/// An item's work on another machine (#500, docs/desk-remote-items-plan.md).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct RemoteWork {
    /// The machine (its name in Settings → Machines) and the folder of the clone there.
    pub machine: String,
    pub folder: String,
    /// Its branch there ("desk/<id>"), the remote it's pushed to, and the main line it starts from and lands on.
    pub branch: String,
    pub remote: String,
    pub onto: String,
    /// Its last commit as Cue last pushed it, and when (ms; 0: not yet).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sha: String,
    #[serde(default)]
    pub pushed_at: u64,
    /// Why its DONE waits ("Machine not answering", "Waiting for its branch"), and when Cue last tried (ms).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub wait: String,
    #[serde(default)]
    pub tried_at: u64,
    /// Since when its machine hasn't answered (ms): worked out as it's shown, never saved.
    #[serde(default)]
    pub quiet_since: u64,
    /// Since when its machine has answered without being able to run Cue's check (ms, #1358): busy, not quiet. Worked
    /// out as it's shown, never saved.
    #[serde(default)]
    pub busy_since: u64,
    /// The lead was told its machine is quiet (once per quiet spell). Saved.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub quiet_told: bool,
    /// Tries in a row its DONE stopped on something that won't mend by itself (desk/hub/landing/remote_item.rs).
    #[serde(default)]
    pub fails: u32,
    /// What its holder's last DONE named (#596): the branch and the last commit Cue lands ("": not named).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub said_branch: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub said_commit: String,
    /// What its holder was last told its branch is missing (remote_item.rs `remote_missing`, #2206): told once. Saved.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub asked: String,
    /// What its branch starts from and merges to catch up (#1020): the landing machine's main as Cue sent it there
    /// (`refs/cue/landed/<main>`), or the main line itself on the landing machine. "": the shared remote's main, as
    /// before.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub base: String,
}

/// Where a waiting item's Start now would go past its Desk's limit on items at once (#712), as the window's warning
/// says it: the machine ("" for this Mac), its name as shown, the limit there, and the most it can be raised to.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct StartFull {
    pub machine: String,
    pub on: String,
    pub n: u32,
    pub max: u32,
}

/// Where a new session for an item starts when not on this Mac: the machine and the folder of the clone there.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct OnMachine {
    pub machine: String,
    pub folder: String,
}

/// The copy the lead asked for an item (`COPY: #<id> | in: <repo> | branch: <name>`, #557): the main checkout of the
/// repository it's cut from, and the branch it works on (desk/hub/landing/named_copy.rs).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct CopyOn {
    pub repo: String,
    pub branch: String,
    /// The repository is Cue's add-on (`in: add-on`, #565): the main checkout of the Cue it's built into. Its work
    /// then lands on the add-on's main line and that Cue is installed with it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cue: String,
}

/// The repository the lead routed an item to (`ROUTE: #<id> -> new | repo: <folder or project>`, #635): its main
/// checkout, where a new session for it starts and its copy is made, and the project Cue knows that repository as,
/// whose landing settings and never-commit words its landing there follows (desk/hub/landing/other_repo.rs).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct InRepo {
    pub repo: String,
    pub project: String,
}

/// A dropped item's copy that had work in it, kept (moved aside, its branch kept) and listed on its Desk until you
/// remove it: its item, title and Desk, the copy, and when it was dropped (ms).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct KeptTree {
    pub id: String,
    pub title: String,
    pub project: String,
    pub repo: String,
    pub path: String,
    pub branch: String,
    pub at: u64,
    /// The main line's commit it started from ("" before #608: read from its branch then), so what it changed can be shown.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub base: String,
    /// What of it had landed when it was kept (a tree), its session having gone on in it (#1369): what's past that is a
    /// late change (landing/late.rs).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub landed: String,
    /// The item as it was when dropped (#608): its page opens on it, with its holder's chat, and Pick up again brings
    /// it back. None for one kept before then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<Box<DeskItem>>,
}
