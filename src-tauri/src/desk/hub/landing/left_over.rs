//! Copy records left over from items that are gone (#1414). A pick, Looks right or Skip install closed an item without
//! landing it and left its copy record on the done item; done items stay in the store for two days, off every Desk
//! after their day, so the record held one of the repository's copies (#760's and #763's held two of a Mac's three),
//! and queued items waited on copies nobody used.
//!
//! Those closes let the copy go now (`let_go_closed`), and a record of a done item whose folder is gone is cleared
//! (`desk_left_over_copies`) before any copy is handed out and on the finishing tick. Only the record goes: nothing on
//! disk is touched. Folders are looked at off the store's lock.

use crate::desk::hub::core::desk::Effects;
use crate::desk::hub::prelude::*;
use crate::desk::DeskItem;

/// Item `it` closed without landing (your pick, Looks right, Skip install), maybe while its holder was still in its
/// copy: the copy goes as CLOSE lets one go (kept, with its branch, when it has work in it) and the item waits for none.
pub(crate) fn let_go_closed(it: &mut DeskItem, fx: &mut Effects) {
    if it.tree.is_some() {
        fx.trees_gone.push(it.clone());
        it.tree = None;
    }
    (it.tree_wait, it.no_copy_wait) = (false, false);
    it.tree_wait_repo.clear();
}

impl Hub {
    /// Copy records of items done whose own folder is gone, cleared and saved so: they hold no copy, and a restart
    /// doesn't bring them back. A done item's record whose folder is there (work may be in it) stays as it is.
    pub(crate) fn desk_left_over_copies(&self) {
        let records: Vec<(String, String)> = self.read(|st| {
            st.desk.items.iter().filter(|i| i.state == "done").filter_map(|i| i.tree.as_ref().filter(|t| !t.in_place && !t.path.is_empty()).map(|t| (i.id.clone(), t.path.clone()))).collect()
        });
        // Looked at off the store's lock.
        let gone: Vec<(String, String)> = records.into_iter().filter(|(_, path)| !std::path::Path::new(path).exists()).collect();
        if gone.is_empty() {
            return;
        }
        let items: Vec<String> = self.write(|st| {
            let mut ids = Vec::new();
            for (id, path) in &gone {
                // Still the same record of a done item: nothing changed it since it was looked at.
                if let Some(i) = st.desk.item_mut(id).filter(|i| i.state == "done" && i.tree.as_ref().is_some_and(|t| &t.path == path)) {
                    eprintln!("cue: desk: #{id}'s copy record cleared: the item is done and {path} is gone");
                    i.tree = None;
                    ids.push(id.clone());
                }
            }
            ids
        });
        if !items.is_empty() {
            self.desk_done(Effects { items, ..Default::default() });
        }
    }
}

impl Hub {
    /// Items waiting to start (queued: after another item, or for a session or room) that still have a copy (#1414:
    /// #763, queued after #760 by a ROUTE with `after:`, kept its copy, one of the Mac's three, while it waited, and
    /// an item at work on another Desk waited for one). Putting an item back in the queue left its copy on it; nothing
    /// let it go until it started and landed. Its copy is set aside now, moved to `kept-<item>` with
    /// everything in it as it is, its branch let go of (#1989), and moves back in, on its branch, when the item starts (`desk_tree_made`, from its kept copy). Not
    /// one a session is at work in: that one waits for the session to stop.
    pub(crate) fn desk_waiting_copies(&self) {
        let waiting: Vec<(DeskItem, crate::desk::ItemTree)> = self.read(|st| {
            let busy: Vec<String> = st.sessions.iter().filter(|s| s.origin.machine.is_empty() && s.state == "working").map(|s| s.origin.cwd.trim_end_matches('/').to_string()).collect();
            st.desk.items.iter()
                .filter(|i| i.state == "queued" && i.remote.is_none() && i.kept_copy.is_none())
                .filter_map(|i| i.tree.clone().filter(|t| !t.in_place && !t.path.is_empty()).map(|t| (i.clone(), t)))
                .filter(|(_, t)| { let p = t.path.trim_end_matches('/'); !busy.iter().any(|c| c == p || c.starts_with(&format!("{p}/"))) })
                .collect()
        });
        let mut repos = Vec::new();
        for (it, t) in waiting {
            // Its folder gone: only the record goes, nothing to set aside.
            let kept = std::path::Path::new(&t.path).exists().then(|| self.desk_keep_copy(&it, &t, "queued"));
            // Not listed on the Desk's Kept copies: it's the item's own, back in its next copy.
            if kept.is_some() {
                crate::db::desk_drop_kept(&it.id);
            }
            // Couldn't be moved (git said no): it stays where it is, its record with it, rather than a slot's folder
            // taken by nothing the Desk knows of. On its branch again (#1990): it's still the item's working copy.
            if kept.as_ref().is_some_and(|k| k.path == t.path) {
                if let Err(e) = crate::desk::hub::landing::went_on::reattach_kept(&t.repo, &t.path, &t.branch) {
                    eprintln!("cue: desk: #{}'s copy at {} isn't on {}: {e}", it.id, t.path, t.branch);
                }
                self.write(|st| st.desk.kept.retain(|x| x.id != it.id));
                continue;
            }
            let id = it.id.clone();
            let moved = self.write(|st| {
                st.desk.kept.retain(|x| x.id != id);
                let i = st.desk.item_mut(&id).filter(|i| i.state == "queued" && i.tree.as_ref().is_some_and(|x| x.path == t.path))?;
                i.tree = None;
                if let Some(k) = kept {
                    i.kept_copy = Some(crate::desk::KeptTree { item: None, ..k });
                }
                Some(())
            });
            if moved.is_some() {
                eprintln!("cue: desk: #{id} waits to start: its copy at {} set aside, its slot free", t.path);
                self.desk_done(Effects { items: vec![id], ..Default::default() });
                repos.push(t.repo.clone());
            }
        }
        repos.dedup();
        for repo in repos {
            let _ = self.desk_trees_free(&repo);
        }
    }
}

#[cfg(test)]
impl Hub {
    /// Item `id` of Desk `project` in `state` (after item `after`, when given) with its copy of `repo` at slot `slot`
    /// on `branch` (`keep`: a branch the lead named), as a Desk saved one. The folder is whatever is there.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn desk_hold_item_copy(&self, repo: &str, project: &str, id: &str, state: &str, after: Option<&str>, slot: u32, branch: &str, keep: bool) {
        use crate::desk::hub::landing::trees::TREES;
        self.write(|st| {
            let tree = crate::desk::ItemTree { repo: repo.to_string(), path: format!("{repo}/{TREES}/desk-{slot}"), branch: branch.to_string(), slot, keep, ..Default::default() };
            st.desk.items.push(DeskItem { id: id.to_string(), project: project.into(), title: format!("Item {id}"), state: state.into(), after: after.map(str::to_string), tree: Some(tree), ..Default::default() });
        });
    }

    /// `repo`'s copy `slot` held by the record an item done and off every Desk left: its folder never made.
    pub(crate) fn desk_hold_left_over_copy(&self, repo: &str, slot: u32, id: &str) {
        use crate::desk::hub::landing::trees::TREES;
        self.write(|st| {
            let tree = crate::desk::ItemTree { repo: repo.to_string(), path: format!("{repo}/{TREES}/desk-{slot}-gone"), branch: format!("desk/{id}"), slot, ..Default::default() };
            st.desk.items.push(DeskItem { id: id.to_string(), project: "a-desk-gone".into(), state: "done".into(), tree: Some(tree), ..Default::default() });
        });
    }
}
