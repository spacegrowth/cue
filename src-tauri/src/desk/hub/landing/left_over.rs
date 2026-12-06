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

#[cfg(test)]
impl Hub {
    /// `repo`'s copy `slot` held by the record an item done and off every Desk left: its folder never made.
    pub(crate) fn desk_hold_left_over_copy(&self, repo: &str, slot: u32, id: &str) {
        use crate::desk::hub::landing::trees::TREES;
        self.write(|st| {
            let tree = crate::desk::ItemTree { repo: repo.to_string(), path: format!("{repo}/{TREES}/desk-{slot}-gone"), branch: format!("desk/{id}"), slot, ..Default::default() };
            st.desk.items.push(DeskItem { id: id.to_string(), project: "a-desk-gone".into(), state: "done".into(), tree: Some(tree), ..Default::default() });
        });
    }
}
