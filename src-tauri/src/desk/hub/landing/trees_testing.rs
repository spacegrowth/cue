//! The copies' states the tests set up directly (trees.rs): another Desk's copies held, an older Cue's saved states.

use crate::desk::hub::landing::trees::TREES;
use crate::desk::hub::landing::tree_files::remove;
use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, ItemTree};

impl Hub {
    /// `repo`'s copies `slots` taken by items of another Desk (a test's), as if they were at work.
    pub(crate) fn desk_hold_copies(&self, repo: &str, slots: &[u32]) {
        self.write(|st| {
            for n in slots {
                let tree = ItemTree { repo: repo.to_string(), path: format!("{repo}/{TREES}/held-{n}"), branch: format!("held/{n}"), base: String::new(), slot: *n, keep: false, addon_of: String::new(), in_place: false, main_line: String::new(), landed: String::new(), landed_work: String::new(), card_tests: false, onto: String::new(), line_changed: false, from_remote: false, start: String::new() };
                st.desk.items.push(DeskItem { id: format!("held{n}"), project: "elsewhere".into(), state: "working".into(), tree: Some(tree), ..Default::default() });
            }
        });
    }

    /// Item `id` as if Cue stopped while its check ran.
    pub(crate) fn desk_cut_check_short(&self, id: &str) {
        self.desk_set_step(id, "checking");
    }

    /// Item `id` at finishing step `step` as saved (an older Cue's, say), its `at` kept.
    pub(crate) fn desk_set_step(&self, id: &str, step: &str) {
        self.finish_fin(id, |f| f.step = step.into());
    }

    /// An item of another Desk queued since long ago for one of `repo`'s copies.
    pub(crate) fn desk_queue_for(&self, repo: &str) {
        self.write(|st| {
            let it = DeskItem { id: "waits-elsewhere".into(), project: "elsewhere".into(), state: "queued".into(), tree_wait: true, tree_wait_repo: repo.to_string(), ..Default::default() };
            st.desk.items.push(it);
        });
    }

    /// Item `id` as an older Cue saved one started now with every copy in use: at work, no copy (any it has now goes),
    /// not in line for one (#566).
    pub(crate) fn desk_out_of_copy_line(&self, id: &str) {
        let had = self.write(|st| {
            let i = st.desk.item_mut(id)?;
            (i.tree_wait, i.no_copy_wait) = (false, true);
            i.tree_wait_repo.clear();
            i.tree.take()
        });
        if let Some(t) = had {
            remove(&t);
        }
    }

    /// Item `id` as a Cue before #653 left one started now with every copy in use: at work where its holder is, no
    /// copy of its own (any it has now goes), in line for the next free one of `repo` (#566).
    pub(crate) fn desk_at_work_without_copy(&self, id: &str, repo: &str) {
        let had = self.write(|st| {
            let i = st.desk.item_mut(id)?;
            (i.tree_wait, i.no_copy_wait, i.tree_wait_repo) = (true, true, repo.to_string());
            i.tree.take()
        });
        if let Some(t) = had {
            remove(&t);
        }
    }

    /// The finishing tick, as on Cue's next start.
    pub(crate) fn desk_tick_now(&self) {
        self.desk_finish_tick();
    }

    /// The copy held as `slot` let go (its item done elsewhere): the next item waiting for one starts.
    /// A copy held by `desk_hold_copies` let go of without handing it to a waiting item (as when Start it now gets there first).
    pub(crate) fn desk_let_go_copy_quietly(&self, slot: u32) {
        self.write(|st| st.desk.items.retain(|i| i.id != format!("held{slot}")));
    }

    pub(crate) fn desk_let_go_copy(&self, repo: &str, slot: u32) {
        self.write(|st| st.desk.items.retain(|i| i.id != format!("held{slot}")));
        let _ = self.desk_trees_free(repo);
    }
}
