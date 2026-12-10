//! This Mac's main and the remote's kept the same after a landing (#1581, work/seven-desk-bugs.md part 2).
//!
//! - **Straight to main.** Before an item's work is made a commit on main, main is fetched from its remote. When the
//!   work is there already (its session merged its pull request itself, or pushed a merge of it), main here is moved
//!   to the remote's and the item counts as landed: no second commit of the same work, so no split (`land_already_there`).
//! - **By pull request.** Merged, main here moves to the merge. When main here has commits the remote's lacks but each
//!   of them is on the remote already (`git cherry` finds it there, or merging them in changes nothing), main moves to
//!   the remote's main (`move_onto`). Else the item waits in review, tried each minute, and at the fifth try the Desk's
//!   lead is told why, with the commits main has that the remote doesn't (`main_behind`).
//! - **Through GitHub's merge queue.** Done at the merge as before (pr_queue.rs), but a main that couldn't be brought up
//!   to it is tried again each minute, and the lead told the same way (`queue_behind_tick`).

use crate::desk::hub::landing::git::{because, git};
use crate::desk::hub::landing::main_line::{in_progress, main_checkout};
use crate::desk::hub::landing::remote_item::remote_of;
use crate::desk::hub::landing::tree_files::rev;
use crate::desk::hub::landing::trees::Landed;
use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, ItemTree};

/// Tries in a row (a minute apart) a merged item may fail to come onto main before its lead is told.
pub(crate) const TELL_AFTER: u32 = 5;
/// How often a main left behind by the merge queue is tried again.
const QUEUE_EVERY_MS: u64 = 60_000;

/// Whether commit `a` is in `b`'s history.
pub(crate) fn is_ancestor(repo: &str, a: &str, b: &str) -> bool {
    matches!(crate::safe_git::run("", repo, &[], &["merge-base", "--is-ancestor", a, b]), Ok((_, 0)))
}

/// Whether every commit `local` has beyond `theirs` is on `theirs` already, so moving to `theirs` loses nothing: git
/// cherry finds each there (the same change), or merging `local` into `theirs` changes nothing (a squash of what
/// `theirs` has as several commits or a merge).
pub(crate) fn extras_on(repo: &str, theirs: &str, local: &str) -> bool {
    if let Some(out) = git("", repo, &[], &["cherry", theirs, local]) {
        if out.lines().all(|l| l.starts_with('-')) {
            return true;
        }
    }
    let Some(tree) = rev(repo, &format!("{theirs}^{{tree}}")) else { return false };
    let filters = crate::safe_git::no_repo_filters("", repo);
    matches!(crate::safe_git::run("", repo, &filters, &["merge-tree", "--write-tree", theirs, local]), Ok((out, 0)) if out.lines().next().map(str::trim) == Some(tree.as_str()))
}

/// The commits `local` has that `theirs` doesn't, one line each, the first five.
pub(crate) fn extras(repo: &str, theirs: &str, local: &str) -> Vec<String> {
    git("", repo, &[], &["log", "--oneline", "--no-decorate", "-5", &format!("{theirs}..{local}")]).unwrap_or_default().lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()
}

/// The main checkout's branch in `repo` moved from `main` up to `to` (on `theirs`, the remote's main as fetched),
/// its edits kept (land_keep.rs): a fast-forward when `main` is behind `to`; else, when each commit `main` has beyond
/// `theirs` is on `theirs` already, back to `theirs`. Else git's refusal of the fast-forward.
pub(crate) fn move_onto(repo: &str, main: &str, to: &str, theirs: &str) -> Result<(), String> {
    if !is_ancestor(repo, main, to) && is_ancestor(repo, to, theirs) && extras_on(repo, theirs, main) {
        return crate::desk::hub::landing::land_keep::move_keeping_edits(repo, main, theirs);
    }
    crate::desk::hub::landing::land_keep::fast_forward_keeping_edits(repo, main, to)
}

impl Hub {
    /// Item `id`'s work (the tree `work`, from `base`), about to land straight on main line `onto`: when the remote's
    /// `onto`, fetched now, has it already, main here moved there and the item landed, no commit of its own made.
    /// None: it lands as any item (no remote, the fetch failed, the work isn't all there, or main here has commits
    /// of its own the remote lacks).
    pub(super) fn land_already_there(&self, id: &str, it: &DeskItem, t: &ItemTree, onto: &str, base: &str, work: &str) -> Option<Landed> {
        if t.in_place || it.remote.is_some() || self.lands_by_pr(it, t) || main_checkout(&t.repo).is_none_or(|(_, b)| b != onto) {
            return None;
        }
        let remote = remote_of("", &t.repo, onto)?;
        if let Err(e) = self.fetch_line_said(&t.repo, onto) {
            eprintln!("cue: desk: #{id}: couldn't read {onto} from {remote} before landing: {e}");
            return None;
        }
        let theirs = rev(&t.repo, &format!("refs/remotes/{remote}/{onto}"))?;
        let main = rev(&t.repo, &format!("refs/heads/{onto}"))?;
        if is_ancestor(&t.repo, &theirs, &main) || !work_in(&t.repo, base, work, &theirs) {
            return None;
        }
        if !is_ancestor(&t.repo, &main, &theirs) && !extras_on(&t.repo, &theirs, &main) {
            return None;
        }
        if let Some(what) = in_progress(&t.repo) {
            return Some(self.land_wait(id, &format!("The main checkout is in the middle of {what}")));
        }
        if let Err(why) = move_onto(&t.repo, &main, &theirs, &theirs) {
            return Some(self.land_wait(id, &because(format!("Its work is on {remote}'s {onto} already, but git wouldn't move {onto} in the main checkout to it"), &why)));
        }
        eprintln!("cue: desk: #{id}'s work is on {remote}'s {onto} already: {onto} here moved to it, nothing squashed");
        let short = git("", &t.repo, &[], &["rev-parse", "--short", &theirs]).map(|s| s.trim().to_string()).unwrap_or_default();
        self.finish_landed(id, &ItemTree { landed_work: work.to_string(), ..t.clone() }, &short);
        Some(Landed::Done)
    }

    /// Merged item `id` (titled `title`, of `project`) not on this Mac's `base` in `repo` yet (`why`): one more try
    /// counted, and its lead told at the fifth what's in the way, with what `base` has that the remote's doesn't.
    pub(crate) fn main_behind(&self, id: &str, repo: &str, base: &str, why: &str) {
        let tries = self.write(|st| {
            let n = st.desk.run.behind.entry(id.to_string()).or_insert(0);
            *n += 1;
            *n
        });
        if tries != TELL_AFTER {
            return;
        }
        let Some((project, title, done)) = self.read(|st| st.desk.item(id).map(|i| (i.project.clone(), i.title.clone(), i.state != "finishing"))) else { return };
        let remote = remote_of("", repo, base).unwrap_or_else(|| "the remote".into());
        let theirs = format!("refs/remotes/{remote}/{base}");
        let ours = extras(repo, &theirs, &format!("refs/heads/{base}"));
        let what = if done { "is merged and done, but this Mac's" } else { "has its pull request merged, but this Mac's" };
        let mut words = format!("#{id} ({title}) {what} {base} can't be brought up to it ({why}).");
        if !ours.is_empty() {
            words.push_str(&format!(" {base} here has commits {remote}'s doesn't: {}. Push them, or move them off {base}, if they belong there.", ours.join("; ")));
        }
        words.push_str(&format!(" Cue tries again each minute; once {base} here can move, it does, and the item goes on by itself."));
        let lead = self.read(|st| st.desk.lead_sid(&project).filter(|_| crate::desk::hub::stall::stall::lead_live(st, &project)).map(str::to_string));
        if let Some(lead) = lead {
            self.desk_done(crate::desk::hub::core::desk::Effects { sends: vec![(lead, words, crate::sessions::Kind::Route)], ..Default::default() });
        }
    }

    /// Item `id`, done through GitHub's merge queue, its merge `oid` on `base` in `repo`: this Mac's main brought up to
    /// it now, or kept to try again each minute (`queue_behind_tick`).
    pub(crate) fn queue_bring_up(&self, id: &str, repo: &str, base: &str, oid: &str) {
        match self.pr_bring_up(repo, base, oid) {
            Ok(()) => self.write(|st| {
                st.desk.run.behind.remove(id);
                st.desk.run.queue_behind.remove(id);
            }),
            Err(why) => {
                let now = now_ms();
                self.write(|st| st.desk.run.queue_behind.insert(id.to_string(), (repo.to_string(), base.to_string(), oid.to_string(), now)));
                self.main_behind(id, repo, base, &why);
            }
        }
    }

    /// Mains left behind by GitHub's merge queue tried again, each once a minute (the finishing tick's).
    pub(crate) fn queue_behind_tick(&self) {
        let now = now_ms();
        let due: Vec<(String, String, String, String)> = self.read(|st| {
            let late = st.desk.run.queue_behind.iter().filter(|(_, v)| now.saturating_sub(v.3) >= QUEUE_EVERY_MS);
            late.map(|(k, v)| (k.clone(), v.0.clone(), v.1.clone(), v.2.clone())).collect()
        });
        for (id, repo, base, oid) in due {
            self.queue_bring_up(&id, &repo, &base, &oid);
        }
    }
}

/// Whether the work `work` (a tree, from `base`) is all in `theirs`: merging it into `theirs` changes nothing.
fn work_in(repo: &str, base: &str, work: &str, theirs: &str) -> bool {
    let Some(tree) = rev(repo, &format!("{theirs}^{{tree}}")) else { return false };
    if tree == work {
        return true;
    }
    let Some(c) = git("", repo, &[], &["commit-tree", work, "-p", base, "-m", "desk work"]).map(|c| c.trim().to_string()) else { return false };
    let filters = crate::safe_git::no_repo_filters("", repo);
    matches!(crate::safe_git::run("", repo, &filters, &["merge-tree", "--write-tree", "--merge-base", base, theirs, &c]), Ok((out, 0)) if out.lines().next().map(str::trim) == Some(tree.as_str()))
}
