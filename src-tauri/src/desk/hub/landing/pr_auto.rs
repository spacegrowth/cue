//! A pull request merged when its checks pass (#1893): a Desk's "How does it get onto main?" set to "Pull request,
//! merged when checks pass" (desk/lands.rs `how` = "pr_auto"). An item lands as by pull request (pr.rs: checked here,
//! its branch pushed, a pull request opened onto the Desk's branch for finished work or main), with these differences:
//!
//! - As it opens, it's set to merge by itself once its checks pass: GitHub's auto-merge (`gh pr merge --auto`, squash,
//!   else a merge commit, else rebase, as the repository allows). Where GitHub's auto-merge is off (or the pull request
//!   was ready already), Cue merges it itself at a look once GitHub says it can (`mergeStateStatus` clean: its required
//!   checks passed, no clash) and none of its checks is still running, never another head than the one it pushed.
//! - A failed check keeps it In review, saying which check failed: nothing merges (GitHub's auto-merge waits, and Cue
//!   doesn't merge a red one); a re-run that passes merges it then. A clash still goes back to its holder (pr_checks.rs).
//! - Merged, it lands here as any merged pull request does (pr.rs `pr_merged`: main brought up, steps after landing,
//!   install), and is never sent twice: an already-merged one is only landed, its pull request never merged again.

use crate::desk::hub::landing::git::because;
use crate::desk::hub::landing::pr_checks::{trouble, Trouble};
use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, Finish};

/// What gh is asked of such a pull request besides `PR_FIELDS`: whether GitHub's auto-merge is on, and whether it
/// may merge now.
pub(crate) const AUTO_FIELDS: &str = "autoMergeRequest,mergeStateStatus";

/// The merge ways tried, in order, until the repository takes one.
const WAYS: [&str; 3] = ["--squash", "--merge", "--rebase"];

/// What an item in review says while GitHub's auto-merge waits on its checks.
pub(crate) const AUTO_ON: &str = "Merges by itself once its checks pass (GitHub's auto-merge)";
/// What it says while Cue waits on its checks to merge it.
pub(crate) const CUE_WAITS: &str = "Waiting for its checks to pass; Cue merges it then";

/// How long a pull request with no checks on it yet may wait for some to show before Cue takes it as having none.
const NO_CHECKS_MS: u64 = 2 * 60_000;

/// Where an open pull request (`v`, gh's view with `AUTO_FIELDS`, Cue having pushed `pushed`) stands for merging.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Ready {
    /// GitHub's auto-merge is on: GitHub merges it.
    Auto,
    /// Cue may merge it now: GitHub says it can, and no check is still running.
    Now,
    /// Not yet: checks running, none shown yet, or GitHub not done working it out.
    Waits,
}

/// Whether a check in gh's `statusCheckRollup` is still running.
fn running(c: &Value) -> bool {
    match c["__typename"].as_str() {
        Some("StatusContext") => matches!(c["state"].as_str(), Some("PENDING" | "EXPECTED")),
        _ => c["status"].as_str().is_some_and(|s| s != "COMPLETED"),
    }
}

/// `v` judged (see `Ready`); `open_ms` how long it's been open.
pub(crate) fn ready(v: &Value, pushed: &str, open_ms: u64) -> Ready {
    if v["autoMergeRequest"].is_object() {
        return Ready::Auto;
    }
    let head = v["headRefOid"].as_str().unwrap_or("");
    if pushed.is_empty() || head.is_empty() || !(head.starts_with(pushed) || pushed.starts_with(head)) {
        return Ready::Waits;
    }
    let checks = v["statusCheckRollup"].as_array().map(Vec::as_slice).unwrap_or_default();
    if checks.iter().any(running) || (checks.is_empty() && open_ms < NO_CHECKS_MS) {
        return Ready::Waits;
    }
    if matches!(v["mergeStateStatus"].as_str(), Some("CLEAN" | "HAS_HOOKS")) {
        Ready::Now
    } else {
        Ready::Waits
    }
}

impl Hub {
    /// Whether item `it` (its project's folder `repo` here) lands by a pull request merged when its checks pass, as its
    /// answer at DONE says (one on another machine as its Desk's setting there says).
    pub(crate) fn lands_auto(&self, it: &DeskItem, repo: &str) -> bool {
        if it.remote.is_some() {
            return self.remote_lands(&it.project, it.in_repo.as_ref(), Some(&it.id)).is_some_and(|(_, l)| l.how == "pr_auto");
        }
        self.item_landing(&it.id, crate::desk::hub::landing::other_repo::lands_project(it), repo, &it.way).how == "pr_auto"
    }

    /// Item `id`'s pull request open, in review: GitHub's auto-merge turned on for it, or, when the repository won't,
    /// its row says Cue merges it once its checks pass.
    pub(crate) fn auto_opened(&self, id: &str) {
        let Some(f) = self.read(|st| st.desk.item(id).and_then(|i| i.finish.clone())) else { return };
        let mut said = String::new();
        for way in WAYS {
            match self.gh(&f.repo, &["pr", "merge", &f.pr, "--auto", way]) {
                Ok(_) => return self.pr_wait(id, AUTO_ON),
                Err(e) => said = e,
            }
        }
        self.pr_wait(id, &because(format!("{CUE_WAITS} (GitHub's auto-merge didn't take it)"), &said));
    }

    /// Item `it`, in review (`f`), its pull request open and read as `v` (with `AUTO_FIELDS`): a failed check said on
    /// it, In review, nothing merged; else merged by Cue when it may be, or waiting saying on what. False only for a
    /// clash, which goes back to its holder as any pull request's does.
    pub(crate) fn auto_look(&self, it: &DeskItem, f: &Finish, v: &Value) -> bool {
        match trouble(v, &f.commit) {
            Some(Trouble::Clash) => return false,
            Some(Trouble::Failed { names, .. }) => {
                let named = names.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(", ");
                self.pr_wait(&it.id, &format!("Its check {named} failed on GitHub ({}), so nothing merges. Re-run it there and it merges once it passes, or send the item back to fix it", f.pr));
                return true;
            }
            None => {}
        }
        match ready(v, &f.commit, now_ms().saturating_sub(f.at)) {
            Ready::Auto => self.pr_wait(&it.id, AUTO_ON),
            Ready::Waits => self.pr_wait(&it.id, CUE_WAITS),
            Ready::Now => self.auto_merge_now(&it.id, f),
        }
        true
    }

    /// Item `id`'s pull request (`f`) merged by Cue now, its checks passed: only at the head Cue pushed. Looked at again
    /// at the next tick, which lands it; not merged, why, tried again at the next look.
    fn auto_merge_now(&self, id: &str, f: &Finish) {
        let mut said = String::new();
        for way in WAYS {
            match self.gh(&f.repo, &["pr", "merge", &f.pr, way, "--match-head-commit", &f.commit]) {
                Ok(_) => {
                    self.write(|st| st.desk.run.pr_looked.remove(id));
                    return self.pr_wait(id, "Its checks passed; Cue merged it");
                }
                Err(e) => said = e,
            }
        }
        self.pr_wait(id, &because("Its checks passed, but Cue couldn't merge it (it tries again each minute)".into(), &said));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn pr(auto: bool, state: &str, checks: Value) -> Value {
        json!({ "headRefOid": "abc123", "mergeable": "MERGEABLE", "mergeStateStatus": state, "autoMergeRequest": if auto { json!({ "enabledAt": "x" }) } else { Value::Null }, "statusCheckRollup": checks })
    }

    #[test]
    fn auto_merge_on_is_githubs_to_merge() {
        assert_eq!(ready(&pr(true, "BLOCKED", json!([])), "abc123", 0), Ready::Auto);
    }

    #[test]
    fn green_and_clean_at_the_pushed_head_merges_now() {
        let done = json!([{ "__typename": "CheckRun", "name": "Tests", "status": "COMPLETED", "conclusion": "SUCCESS" }, { "__typename": "StatusContext", "context": "ci", "state": "SUCCESS" }]);
        assert_eq!(ready(&pr(false, "CLEAN", done.clone()), "abc123", 0), Ready::Now);
        assert_eq!(ready(&pr(false, "CLEAN", done.clone()), "def456", 0), Ready::Waits, "another head than Cue pushed");
        assert_eq!(ready(&pr(false, "BLOCKED", done), "abc123", 0), Ready::Waits, "a required check or review still missing");
    }

    #[test]
    fn a_running_check_or_none_shown_yet_waits() {
        let running = json!([{ "__typename": "CheckRun", "name": "Tests", "status": "IN_PROGRESS", "conclusion": "" }]);
        assert_eq!(ready(&pr(false, "CLEAN", running), "abc123", 10 * 60_000), Ready::Waits);
        let pending = json!([{ "__typename": "StatusContext", "context": "ci", "state": "PENDING" }]);
        assert_eq!(ready(&pr(false, "CLEAN", pending), "abc123", 10 * 60_000), Ready::Waits);
        assert_eq!(ready(&pr(false, "CLEAN", json!([])), "abc123", 30_000), Ready::Waits, "its checks may not show yet");
        assert_eq!(ready(&pr(false, "CLEAN", json!([])), "abc123", NO_CHECKS_MS), Ready::Now, "a repository with no checks");
    }
}
