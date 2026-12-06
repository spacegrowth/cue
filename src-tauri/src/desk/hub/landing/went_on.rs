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
        // Fetched from another machine: its work is in the kept copy now.
        let _ = git("", &t.repo, &[], &["update-ref", "-d", &format!("refs/cue/remote/{}", it.id)]);
        let k = KeptTree { id: it.id.clone(), title: it.title.clone(), project: it.project.clone(), repo: t.repo.clone(), path, branch: t.branch.clone(), at: now_ms(), base: t.base.clone(), item: Some(Box::new(DeskItem { state: state.into(), tree: None, kept_copy: None, ..it.clone() })) };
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
        if self.desk_copy_in_use(id) {
            return Some(self.land_wait(id, AT_WORK));
        }
        (snapshot(&t.path).as_deref() != Some(work)).then(|| self.land_wait(id, FILES_CHANGED))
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
