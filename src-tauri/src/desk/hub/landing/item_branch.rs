//! A Desk whose finished work goes on another branch, not main (#1190): its "Which branch does finished work go on?"
//! setting (desk/lands.rs `onto_of`). Each item still works in its own copy, cut from that branch (made from main when
//! it's new), and lands as every copy does (checked, brought up to date, one commit), only onto that branch: main is
//! never touched. What runs after landing runs on that branch (#1746): the Desk's steps in a folder on it
//! (line_folder.rs), the app built from its tip, its full run and take-back on it too (`Finish::line`). The branch is pushed as the Desk's push setting says (#1457,
//! push_main.rs desk_push_desk_branch), never main and never forced. The item then says "Committed on <branch>".
//! When the main checkout itself is on that branch, it lands there as any item lands on its main checkout's branch.

use crate::desk::hub::landing::git::{git, git_said};
use crate::desk::hub::landing::main_line::main_checkout;
use crate::desk::hub::landing::tree_files::{rev, still_landing};
use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, ItemTree};

/// Branch `onto` of `repo` there to land on: made from `main` (the main line) when it doesn't exist yet, or from its
/// remote's when that has it (#1222). Only behind its remote's (and not open in a folder), it's brought up to it, so
/// work lands on the branch as it is on GitHub, not on an old copy of it.
pub(crate) fn onto_ready(repo: &str, onto: &str, main: &str) -> Result<(), String> {
    let theirs = remote_tip(repo, onto);
    let Some(ours) = rev(repo, &format!("refs/heads/{onto}")) else {
        let tip = theirs.or_else(|| rev(repo, &format!("refs/heads/{main}"))).or_else(|| rev(repo, main)).ok_or("Cue can't read the main line")?;
        return git_said("", repo, &[], &["branch", onto, &tip]).map(|_| ()).map_err(|e| crate::desk::hub::landing::git::because(format!("git couldn't make {onto}"), &e));
    };
    if let Some(theirs) = theirs.filter(|t| *t != ours && is_ancestor(repo, &ours, t)) {
        if open_in(repo, onto).is_none() {
            let _ = git_said("", repo, &[], &["update-ref", "-m", "desk: up to its remote", &format!("refs/heads/{onto}"), &theirs, &ours]);
        }
    }
    Ok(())
}

/// The commit an item's copy on its Desk's branch `onto` starts from (#1222), and whether it's the remote's: the
/// branch here, unless its remote has the branch and the branch here has commits the remote doesn't that aren't this
/// Desk's own landings (another session's unpushed work, a line gone its own way) or is behind it; then the remote's.
/// A branch the main checkout is on stays its own: work lands there, on what that folder has.
pub(crate) fn line_start(repo: &str, onto: &str) -> Option<(String, bool)> {
    let ours = rev(repo, &format!("refs/heads/{onto}"))?;
    let Some(theirs) = remote_tip(repo, onto).filter(|t| *t != ours) else { return Some((ours, false)) };
    if main_checkout(repo).is_some_and(|(_, b)| b == onto) {
        return Some((ours, false));
    }
    if is_ancestor(repo, &theirs, &ours) {
        let landed = desk_landed(repo, onto);
        let only_ours = git("", repo, &[], &["rev-list", &format!("{theirs}..{ours}")]).unwrap_or_default();
        if only_ours.lines().map(str::trim).filter(|c| !c.is_empty()).all(|c| landed.iter().any(|l| l == c)) {
            return Some((ours, false));
        }
    }
    Some((theirs, true))
}

/// Branch `onto` of `repo` as its remote has it, as last read (`Hub::fetch_line`).
pub(crate) fn remote_tip(repo: &str, onto: &str) -> Option<String> {
    let remote = crate::desk::hub::landing::remote_item::remote_of("", repo, onto)?;
    rev(repo, &format!("refs/remotes/{remote}/{onto}"))
}

/// `a` is `b` or in its history.
fn is_ancestor(repo: &str, a: &str, b: &str) -> bool {
    matches!(crate::safe_git::run("", repo, &[], &["merge-base", "--is-ancestor", a, b]), Ok((_, 0)))
}

/// The commits this Desk landed on branch `onto` (`land_on_desk_branch`), from its reflog.
fn desk_landed(repo: &str, onto: &str) -> Vec<String> {
    let log = git("", repo, &[], &["reflog", "show", "--format=%H %gs", &format!("refs/heads/{onto}")]).unwrap_or_default();
    log.lines().filter_map(|l| l.split_once(' ')).filter(|(_, s)| *s == "desk: item landed").map(|(h, _)| h.to_string()).collect()
}

/// Where branch `b` of `repo` is open in a worktree (its folder), if anywhere.
pub(crate) fn open_in(repo: &str, b: &str) -> Option<String> {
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
    /// Branch `onto` of `repo` read from its remote (#1222), so a copy cut from it or work landed on it starts from the
    /// branch as it is there. No remote, or the remote hasn't it or doesn't answer (capped): the branch here, as before.
    pub(crate) fn fetch_line(&self, repo: &str, onto: &str) {
        if let Err(e) = self.fetch_line_said(repo, onto) {
            eprintln!("cue: desk: couldn't read {onto}: {e}");
        }
    }

    /// `fetch_line`, saying why it failed (the remote not answering, or without the branch) in git's words. No remote:
    /// nothing to read, which isn't a failure.
    pub(crate) fn fetch_line_said(&self, repo: &str, onto: &str) -> Result<(), String> {
        let Some(remote) = crate::desk::hub::landing::remote_item::remote_of("", repo, onto) else { return Ok(()) };
        self.net_git(repo, &["fetch", "-q", "--no-tags", &remote, &format!("+refs/heads/{onto}:refs/remotes/{remote}/{onto}")]).map(|_| ())
    }

    /// Item `id`'s copy `t` as it lands: on its Desk's branch for finished work as its DONE found it (#1221, #1333). The
    /// setting changed after its copy was made (main to a branch, a branch to main or another), so it goes where the
    /// Desk said then,
    /// brought up to that line from where it started, as any landing is; saved, so a landing tried again goes there too.
    /// A copy on a branch the lead named, in the project's own folder, on another machine, or of the add-on keeps its own.
    pub(super) fn land_follows_desk(&self, id: &str, it: &DeskItem, t: ItemTree) -> ItemTree {
        if t.keep || t.in_place || it.remote.is_some() || !t.addon_of.is_empty() {
            return t;
        }
        // Where its answer at DONE says (#1333), else the Desk's branch as set now.
        let now = self.item_onto(id, crate::desk::hub::landing::other_repo::lands_project(it));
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
    pub(super) fn land_on_desk_branch(&self, id: &str, t: &ItemTree, was: &str, squash: &str, work: &str) -> super::trees::Landed {
        use super::trees::Landed;
        if !self.read(|st| still_landing(st.desk.item(id), &t.path)) {
            return Landed::Done;
        }
        // Its session went on in its copy while it was checked (#1369): landed again with that, once its turn ends.
        if let Some(landed) = self.land_went_on(id, t, work) {
            return landed;
        }
        if let Some(at) = open_in(&t.repo, &t.onto) {
            return self.land_wait(id, &format!("{} is open in {at}: it lands once that folder is on another branch", t.onto));
        }
        if let Err(e) = git_said("", &t.repo, &[], &["update-ref", "-m", "desk: item landed", &format!("refs/heads/{}", t.onto), squash, was]) {
            return self.land_wait(id, &crate::desk::hub::landing::git::because(format!("git wouldn't move {}", t.onto), &e));
        }
        let short = git("", &t.repo, &[], &["rev-parse", "--short", squash]).map(|s| s.trim().to_string()).unwrap_or_default();
        // Never removed with edits its session made past what landed (#1369): kept, back in its next copy.
        let kept = self.landed_copy_gone(id, &ItemTree { landed_work: work.to_string(), ..t.clone() });
        self.write(|st| {
            if let Some(i) = st.desk.item_mut(id) {
                i.tree = None;
                if kept.is_some() {
                    i.kept_copy = kept;
                }
                i.committed_on = t.onto.clone();
            }
        });
        let _ = self.desk_trees_free(&t.repo);
        self.save_made(id, &[(t.repo.clone(), short)]);
        // Its branch sent to GitHub as the Desk pushes (#1457), then on as any landed item goes (#1746): its steps
        // after landing run on that branch (line_folder.rs) and the app is built from its tip, main untouched.
        self.desk_push_desk_branch(id, &t.repo, &t.onto);
        let line = t.onto.clone();
        self.finish_fin(id, |f| f.line = line);
        self.finish_after(id, std::slice::from_ref(&t.repo));
        Landed::Done
    }
}
