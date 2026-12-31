//! An item's copy set aside rather than removed: a dropped item's copy with work in it, and a landed item's copy its
//! session went on editing while it landed (#1369), kept as the item's kept copy; and removing a kept copy. Moved out of
//! trees.rs as it was.

use crate::desk::hub::landing::git::{git, git_said};
use crate::desk::hub::landing::trees::{Landed, AT_WORK, FILES_CHANGED, TREES};
use crate::desk::hub::landing::tree_files::*;
use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, ItemTree, KeptTree};

impl Hub {
    /// Item `it`'s copy `t` set aside with its work, committed or not: moved to `kept-<id>` and listed under Kept
    /// copies, the item as it was then (`state`) on it. The kept copy, as listed.
    pub(super) fn desk_keep_copy(&self, it: &DeskItem, t: &ItemTree, state: &str) -> KeptTree {
        let to = format!("{}/{TREES}/kept-{}", t.repo, it.id);
        unlink_shared(&t.path);
        let moved = git_said("", &t.repo, &[], &["worktree", "move", &t.path, &to]);
        let path = if moved.is_ok() { to } else { t.path.clone() };
        if let Err(e) = moved {
            eprintln!("cue: desk: #{}'s copy stays at {}: {e}", it.id, t.path);
        }
        // Its branch let go of (#1989), so the item can have it again: its next copy, or its landing.
        if let Err(e) = detach_kept(&path) {
            eprintln!("cue: desk: #{}'s kept copy at {path} still has {}: {e}", it.id, t.branch);
        }
        // Fetched from another machine: its work is in the kept copy now.
        let _ = git("", &t.repo, &[], &["update-ref", "-d", &format!("refs/cue/remote/{}", it.id)]);
        let k = KeptTree { id: it.id.clone(), title: it.title.clone(), project: it.project.clone(), repo: t.repo.clone(), path, branch: t.branch.clone(), at: now_ms(), base: t.base.clone(), landed: t.landed_work.clone(), item: Some(Box::new(DeskItem { state: state.into(), tree: None, kept_copy: None, ..it.clone() })) };
        crate::db::desk_put_kept(&k);
        let listed = k.clone();
        self.write(|st| {
            st.desk.kept.retain(|x| x.id != k.id);
            st.desk.kept.push(k);
        });
        listed
    }

    /// Whether item `id`'s session is in the middle of a turn (#1369): its copy may be changing under a landing, which
    /// would take half its edits and remove the rest with the copy. Not an item on another machine: its copy here is
    /// Cue's own, fetched.
    pub(crate) fn desk_copy_in_use(&self, id: &str) -> bool {
        self.read(|st| st.desk.item(id).filter(|i| i.remote.is_none()).and_then(|i| i.holder.as_ref()).and_then(|h| st.sessions.get(h.to())).is_some_and(|s| s.state == "working"))
    }

    /// Item `id`'s copy `t`, landed as `work`, gone on from there as it landed (#1369): its session at work in it, or
    /// its files changed since. It waits in the line, and lands again with them once that turn is over.
    pub(super) fn land_went_on(&self, id: &str, t: &ItemTree, work: &str) -> Option<Landed> {
        if let Some(landed) = self.land_remote_moved(id) {
            return Some(landed);
        }
        if self.desk_copy_in_use(id) {
            return Some(self.land_wait(id, AT_WORK));
        }
        (snapshot(&t.path).as_deref() != Some(work)).then(|| self.land_wait(id, FILES_CHANGED))
    }

    /// Item `id`, worked on another machine: its branch there moved past the commit fetched at its DONE (#1877; #1864
    /// landed without the test fix its session committed a minute after its DONE). Never landed from that older
    /// fetch: back to its DONE's step, fetched again (remote_item.rs `desk_remote_done`), so it lands with the branch's
    /// head, once its DONE names that commit; till then its holder is told to say DONE with it. None: not such an
    /// item, or its branch is still at what was fetched.
    pub(super) fn land_remote_moved(&self, id: &str) -> Option<Landed> {
        let r = self.read(|st| st.desk.item(id).and_then(|i| i.remote.clone())).filter(|r| !r.sha.is_empty())?;
        let at = git(&r.machine, &r.folder, &[], &["rev-parse", "-q", "--verify", &format!("refs/heads/{}^{{commit}}", r.branch)]).map(|h| h.trim().to_string());
        let Some(head) = at.filter(|h| !h.is_empty()) else {
            return Some(self.land_wait(id, &format!("{}: Cue can't read {} there to see it's still the commit it fetched", crate::desk::hub::landing::remote_item::NOT_ANSWERING, r.branch)));
        };
        if head == r.sha {
            return None;
        }
        eprintln!("cue: desk: #{id}'s {} moved from {} to {} after it was fetched: fetched again", r.branch, &r.sha[..r.sha.len().min(10)], &head[..head.len().min(10)]);
        self.finish_fin(id, |f| (f.step, f.wait) = ("commit".into(), String::new()));
        self.remote_set(id, |r| (r.wait, r.tried_at) = (String::new(), 0));
        let id = id.to_string();
        self.later(0, move |h| h.desk_finish_commit(&id));
        Some(Landed::Done)
    }

    /// Landed item `id`'s copy `t` let go of: removed, unless its session went on in it after all (#1369), at work in
    /// it now or its files past what landed (`t.landed_work`). Then it's never removed: set aside as the item's kept
    /// copy, its edits as they are, which moves back in when the item gets a copy again. That kept copy.
    pub(crate) fn landed_copy_gone(&self, id: &str, t: &ItemTree) -> Option<KeptTree> {
        let changed = || !t.landed_work.is_empty() && snapshot(&t.path).as_deref() != Some(t.landed_work.as_str());
        let went_on = !t.in_place && !crate::desk::hub::landing::main_line::same_dir(&t.path, &t.repo) && std::path::Path::new(&t.path).exists() && (self.desk_copy_in_use(id) || changed());
        let it = self.read(|st| st.desk.item(id).cloned()).filter(|_| went_on);
        let Some(it) = it else {
            remove(t);
            return None;
        };
        eprintln!("cue: desk: #{id} landed, but its copy at {} went on past it: kept, not removed", t.path);
        Some(KeptTree { item: None, ..self.desk_keep_copy(&it, t, &it.state) })
    }

    /// Removes a dropped item's kept copy and its branch, and takes it off the list.
    pub(crate) fn desk_kept_remove(&self, id: &str) -> Result<(), String> {
        let k = self.read(|st| st.desk.kept.iter().find(|k| k.id == id).cloned()).ok_or("no such kept copy")?;
        let t = ItemTree { repo: k.repo.clone(), path: k.path.clone(), branch: k.branch.clone(), ..Default::default() };
        // Its folder is another item's copy now (#558): only its branch goes (git keeps one checked out there).
        let copies = self.read(|st| other_copies(&st.desk.items, id));
        match not_its_own(&copies, &t) {
            Some(why) => {
                eprintln!("cue: desk: #{id}'s kept copy at {} left as it is: {why}", t.path);
                let _ = git("", &t.repo, &[], &["branch", "-q", "-D", &t.branch]);
            }
            None => remove(&t),
        }
        crate::db::desk_drop_kept(id);
        self.write(|st| st.desk.kept.retain(|x| x.id != id));
        self.changed();
        Ok(())
    }
}

/// Kept copy `path` let go of its branch (#1989): its HEAD detached where it is, nothing in its files changed, so the
/// item's branch can be checked out again (a new copy, or the copy its fetched work lands from). Its commits stay in
/// it, and on the branch, which the kept copy names.
pub(crate) fn detach_kept(path: &str) -> Result<(), String> {
    git_said("", path, &[], &["checkout", "-q", "--detach"]).map(|_| ())
}

/// `branch` let go of by any kept copy (`…/kept-<id>`) that still has it checked out (#1989: one set aside before
/// kept copies were detached held `desk/1947`, and its landing couldn't make its copy). Run before Cue checks the
/// branch out. Another item's copy, or any other folder, keeps it: git's refusal then says where.
pub(crate) fn free_from_kept(repo: &str, branch: &str) {
    let list = git("", repo, &[], &["worktree", "list", "--porcelain"]).unwrap_or_default();
    let want = format!("branch refs/heads/{branch}");
    for entry in list.split("\n\n") {
        let path = entry.lines().find_map(|l| l.strip_prefix("worktree ")).unwrap_or_default();
        let kept = std::path::Path::new(path).file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("kept-"));
        if kept && entry.lines().any(|l| l == want) {
            match detach_kept(path) {
                Ok(()) => eprintln!("cue: desk: the kept copy at {path} let go of {branch}: its work stays in it"),
                Err(e) => eprintln!("cue: desk: the kept copy at {path} still has {branch}: {e}"),
            }
        }
    }
}

/// Kept copy `path`, moved back in as its item's copy, on `branch` again: its branch made or moved to its HEAD when
/// the branch holds nothing the copy doesn't, or the copy moved up to the branch when the copy is clean and behind it.
/// Neither (both went on, or it has uncommitted work behind the branch): Err, nothing changed.
pub(crate) fn reattach_kept(repo: &str, path: &str, branch: &str) -> Result<(), String> {
    if git("", path, &[], &["branch", "--show-current"]).is_some_and(|b| b.trim() == branch) {
        return Ok(());
    }
    free_from_kept(repo, branch);
    let head = git("", path, &[], &["rev-parse", "HEAD"]).map(|s| s.trim().to_string()).ok_or("its kept copy has no commit")?;
    let tip = git("", repo, &[], &["rev-parse", "-q", "--verify", &format!("refs/heads/{branch}^{{commit}}")]).map(|s| s.trim().to_string());
    let ancestor = |a: &str, b: &str| git("", repo, &[], &["merge-base", "--is-ancestor", a, b]).is_some();
    let r = match tip.as_deref() {
        Some(t) if !ancestor(t, &head) => {
            let clean = git("", path, &[], &["status", "--porcelain"]).is_some_and(|s| s.trim().is_empty());
            if !(clean && ancestor(&head, t)) {
                return Err(format!("{branch} went on past its kept copy, and the kept copy has work of its own: both left as they are"));
            }
            // Clean doesn't count ignored files, and git would write over one the branch has now (#1990): it refuses.
            git_said("", path, &[], &["checkout", "-q", "--no-overwrite-ignore", branch])
        }
        _ => git_said("", path, &[], &["branch", "-f", branch, &head]).and_then(|_| git_said("", path, &[], &["symbolic-ref", "HEAD", &format!("refs/heads/{branch}")])),
    };
    r.map(|_| ())
}
