//! A Desk whose finished work goes on another branch, not main (#1190): its "Which branch does finished work go on?"
//! setting (desk/lands.rs `onto_of`). Each item still works in its own copy, cut from that branch (made from main when
//! it's new), and lands as every copy does (checked, brought up to date, one commit), only onto that branch: main is
//! never touched, so nothing runs after landing and nothing is pushed. The item then says "Committed on <branch>".
//! When the main checkout itself is on that branch, it lands there as any item lands on its main checkout's branch.

use crate::desk::hub::landing::git::{git, git_said};
use crate::desk::hub::landing::tree_files::{remove, rev, still_landing};
use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, ItemTree};

/// Branch `onto` of `repo` there to land on: made from `main` (the main line) when it doesn't exist yet.
pub(crate) fn onto_ready(repo: &str, onto: &str, main: &str) -> Result<(), String> {
    if rev(repo, &format!("refs/heads/{onto}")).is_some() {
        return Ok(());
    }
    let tip = rev(repo, &format!("refs/heads/{main}")).or_else(|| rev(repo, main)).ok_or("Cue can't read the main line")?;
    git_said("", repo, &[], &["branch", onto, &tip]).map(|_| ()).map_err(|e| crate::desk::hub::landing::git::because(format!("git couldn't make {onto}"), &e))
}

/// Where branch `b` of `repo` is open in a worktree (its folder), if anywhere.
fn open_in(repo: &str, b: &str) -> Option<String> {
    let list = git("", repo, &[], &["worktree", "list", "--porcelain"])?;
    let mut path = "";
    for line in list.lines() {
        if let Some(p) = line.strip_prefix("worktree ") {
            path = p;
        } else if line.strip_prefix("branch refs/heads/") == Some(b) {
            return Some(path.to_string());
        }
    }
    None
}

impl Hub {
    /// Item `id`'s copy `t` as it lands: on its Desk's branch for finished work as set now (#1221). The setting changed
    /// after its copy was made (main to a branch, a branch to main or another), so it goes where the Desk says now,
    /// brought up to that line from where it started, as any landing is; saved, so a landing tried again goes there too.
    /// A copy on a branch the lead named, in the project's own folder, on another machine, or of the add-on keeps its own.
    pub(super) fn land_follows_desk(&self, id: &str, it: &DeskItem, t: ItemTree) -> ItemTree {
        if t.keep || t.in_place || it.remote.is_some() || !t.addon_of.is_empty() {
            return t;
        }
        let now = crate::desk::lands::onto_of(crate::desk::hub::landing::other_repo::lands_project(it));
        if now == t.onto {
            return t;
        }
        let t = ItemTree { onto: now, line_changed: true, ..t };
        self.write(|st| {
            if let Some(tr) = st.desk.item_mut(id).and_then(|i| i.tree.as_mut()).filter(|tr| tr.path == t.path) {
                tr.onto = t.onto.clone();
                tr.line_changed = true;
            }
        });
        t
    }

    /// Item `id`'s work, checked and made one commit `squash` on top of its Desk's branch at `was`: the branch moved to
    /// it (only if still at `was`), the copy removed, and the item to check, saying where it went.
    pub(super) fn land_on_desk_branch(&self, id: &str, t: &ItemTree, was: &str, squash: &str) -> super::trees::Landed {
        use super::trees::Landed;
        if !self.read(|st| still_landing(st.desk.item(id), &t.path)) {
            return Landed::Done;
        }
        if let Some(at) = open_in(&t.repo, &t.onto) {
            return self.land_wait(id, &format!("{} is open in {at}: it lands once that folder is on another branch", t.onto));
        }
        if let Err(e) = git_said("", &t.repo, &[], &["update-ref", "-m", "desk: item landed", &format!("refs/heads/{}", t.onto), squash, was]) {
            return self.land_wait(id, &crate::desk::hub::landing::git::because(format!("git wouldn't move {}", t.onto), &e));
        }
        let short = git("", &t.repo, &[], &["rev-parse", "--short", squash]).map(|s| s.trim().to_string()).unwrap_or_default();
        remove(t);
        self.write(|st| {
            if let Some(i) = st.desk.item_mut(id) {
                i.tree = None;
                i.committed_on = t.onto.clone();
            }
        });
        let _ = self.desk_trees_free(&t.repo);
        self.save_made(id, &[(t.repo.clone(), short)]);
        // Main untouched: nothing to run after it or install. To check.
        self.finish_after(id, &[]);
        Landed::Done
    }
}
