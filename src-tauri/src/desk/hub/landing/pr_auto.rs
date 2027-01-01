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
//! - Held on GitHub for anything else (a review, a draft, an out-of-date branch Cue brings up to date, a head Cue didn't
//!   push, where GitHub's auto-merge is turned off), its row says so and who acts (#2013, pr_stand.rs).
//! - Merged, it lands here as any merged pull request does (pr.rs `pr_merged`: main brought up, steps after landing,
//!   install), and is never sent twice: an already-merged one is only landed, its pull request never merged again.

use crate::desk::hub::landing::git::because;
use crate::desk::hub::landing::pr_checks::{trouble, Trouble};
use crate::desk::hub::landing::pr_stand::{base_of, open_ms, stand, words, By, Stand};
use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, Finish};

/// The merge ways tried, in order, until the repository takes one.
const WAYS: [&str; 3] = ["--squash", "--merge", "--rebase"];

/// What an item in review says while GitHub's auto-merge waits on its checks.
pub(crate) const AUTO_ON: &str = "Merges by itself once its checks pass (GitHub's auto-merge)";
/// What it says while Cue waits on its checks to merge it.
pub(crate) const CUE_WAITS: &str = "Waiting for its checks to pass; Cue merges it then";

impl Hub {
    /// How item `it` (its project's folder `repo` here) lands, as its answer at DONE says (one on another machine as its
    /// Desk's setting there says).
    pub(crate) fn saved_how(&self, it: &DeskItem, repo: &str) -> &'static str {
        if it.remote.is_some() {
            return self.remote_lands(&it.project, it.in_repo.as_ref(), Some(&it.id)).map_or("", |(_, l)| l.how);
        }
        self.item_landing(&it.id, crate::desk::hub::landing::other_repo::lands_project(it), repo, &it.way).how
    }

    /// Whether item `it` (its project's folder `repo` here) lands by a pull request merged when its checks pass: by
    /// pull request as its answer at DONE says, merged by Cue once green as its Desk says now (#2110: a change covers
    /// pull requests already in review).
    pub(crate) fn lands_auto(&self, it: &DeskItem, repo: &str) -> bool {
        self.pr_how_now(&it.id, self.saved_how(it, repo)) == "pr_auto"
    }

    /// Item `it`'s pull request (`f`, read as `v`), no longer merged by Cue as its Desk says now (#2110): GitHub's
    /// auto-merge, which Cue turned on as it opened, turned off once, so nothing merges it; turned on again by a person,
    /// it's theirs. `v` as it stands after.
    pub(crate) fn auto_left(&self, it: &DeskItem, f: &Finish, repo: &str, mut v: Value) -> Value {
        if f.auto_off || !v["autoMergeRequest"].is_object() || self.saved_how(it, repo) != "pr_auto" {
            return v;
        }
        match self.gh(&f.repo, &["pr", "merge", &f.pr, "--disable-auto"]) {
            Ok(_) => {
                self.finish_fin(&it.id, |x| x.auto_off = true);
                v["autoMergeRequest"] = Value::Null;
            }
            // Left on, its row says GitHub's auto-merge merges it; tried again at the next look.
            Err(e) => eprintln!("cue: desk: #{} couldn't turn GitHub's auto-merge off: {e}", it.id),
        }
        v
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
        // GitHub's merge of its base onto the commit Cue pushed, asked for by Cue (#2013): judged as Cue's own head.
        let f = &self.head_taken(&it.id, f, v);
        match trouble(v, &f.commit) {
            Some(Trouble::Clash) => return false,
            Some(Trouble::Failed { names, .. }) => {
                let named = names.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(", ");
                self.pr_wait(&it.id, &format!("Its check {named} failed on GitHub ({}), so nothing merges. Re-run it there and it merges once it passes, or send the item back to fix it", f.pr));
                return true;
            }
            None => {}
        }
        // Each state GitHub holds it in said as it is (#2013, pr_stand.rs); what Cue can settle, it does.
        let auto = v["autoMergeRequest"].is_object();
        match stand(v, &f.commit, open_ms(f)) {
            Stand::Clean if !auto => self.auto_merge_now(&it.id, f),
            Stand::Behind => self.pr_bring_up_to_date(it, f),
            Stand::OtherHead => self.pr_other_head(it, f, auto),
            s => {
                let (why, you) = words(&s, if auto { By::Github } else { By::Cue }, &base_of(f));
                self.pr_stand_wait(it, f, &s, &why, you);
            }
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
