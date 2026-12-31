//! A way that checks before it lands (#1483, `Way::check_first`): its item, checked in the landing line, waits on its
//! own copy for your Looks right (finish step "try", shown in Check as "Ready to try · not on main yet") instead of
//! landing. It's the same wait a pull request item does in review: checked, on its copy, waiting for a yes.
//!
//! Your Looks right (`desk_try_approve`) puts it back in the landing line approved: brought up to main as it is then,
//! checked again unless that same tree passed, and landed; once its steps after pass it's done, with no second check
//! (finish.rs `finish_to_check`). Send back takes it to its session on the same copy (act.rs `send_back`). A clash
//! with main after your yes sends it back too, and its next wait says "changed since you looked".
//! While it waits it holds its copy but not one of its Desk's items at once (trees.rs, remote_place.rs).

use crate::desk::hub::landing::tree_files::still_landing;
use crate::desk::hub::landing::trees::Landed;
use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, ItemTree};

/// What its wait says when main clashed with it after your Looks right and its session settled it.
pub(crate) const CHANGED: &str = "changed since you looked";

/// Whether item `i` waits for you to try it before it lands.
pub(crate) fn waits_to_try(i: &DeskItem) -> bool {
    i.state == "finishing" && i.finish.as_ref().is_some_and(|f| f.step == "try")
}

/// How many copies of repository `repo` are held by items waiting for you to try them: past its Desk's items at once.
pub(crate) fn trying(st: &Store, repo: &str) -> u32 {
    st.desk.items.iter().filter(|i| waits_to_try(i) && i.tree.as_ref().is_some_and(|t| t.repo == repo && !t.in_place)).count() as u32
}

/// The copy slots of repository `repo` an item may take with its Desk's `at_once`: one more for each copy held by an
/// item waiting to try (trees.rs `claim_tree`).
pub(crate) fn copy_slots(st: &Store, repo: &str, at_once: u32) -> u32 {
    at_once + trying(st, repo)
}

/// Item `it` at work again (Send back): what your Looks right before it landed left on it goes.
pub(crate) fn at_work_again(it: &mut DeskItem) {
    it.changed_since_looked = false;
}

/// Item `id`'s state as its Desk's lead is told it while it waits for you to try it.
pub(crate) fn lead_words(it: &DeskItem) -> String {
    let wait = it.finish.as_ref().map(|f| f.wait.as_str()).filter(|w| !w.is_empty()).map(|w| format!(" ({w})")).unwrap_or_default();
    format!("waiting for the user to try it, not on main yet{wait}")
}

/// The lead's LOOKS RIGHT on item `id` waiting to try (under the store's lock): approved as your Looks right is, the
/// landing line run (`fx.land`). False when it isn't waiting to try.
pub(crate) fn approve_in(st: &mut Store, id: &str, fx: &mut crate::desk::hub::core::desk::Effects) -> bool {
    let Some(it) = st.desk.item_mut(id).filter(|i| waits_to_try(i)) else { return false };
    approve(it);
    fx.items.push(id.to_string());
    fx.land = true;
    true
}

/// Item `it`, waiting to try, approved: back in the landing line, where it holds its place (`at` kept).
fn approve(it: &mut DeskItem) {
    it.changed_since_looked = false;
    if let Some(f) = it.finish.as_mut() {
        (f.approved, f.step, f.question) = (true, "line".into(), String::new());
        f.wait.clear();
    }
}

impl Hub {
    /// Item `id` (in copy `t`, its work the tree `work`), checked on main as it is: Some when it waits for your Looks
    /// right instead of landing now. Its way checks first and you haven't said yes this round. Main isn't touched.
    pub(super) fn land_try_first(&self, id: &str, it: &DeskItem, t: &ItemTree, work: &str) -> Option<Landed> {
        // Only an item's own copy waits: on a branch (`in_place`) or in the shared folder the setting can't say so
        // (desk/lands_try.rs, #2109); one answered so before that lands, as its Desk's settings say.
        if t.in_place || self.read(|st| st.desk.item(id).and_then(|i| i.finish.as_ref()).is_none_or(|f| f.approved)) {
            return None;
        }
        let project = crate::desk::hub::landing::other_repo::lands_project(it).to_string();
        if !self.item_check_first(id, &project, &t.repo, &it.way) {
            return None;
        }
        // Dropped or sent back while it was checked: it doesn't wait.
        if !self.read(|st| still_landing(st.desk.item(id), &t.path)) {
            return Some(Landed::Done);
        }
        // Its session went on in its copy while it was checked (#1369): checked again with that first.
        if let Some(landed) = self.land_went_on(id, t, work) {
            return Some(landed);
        }
        self.finish_way(id);
        let now = now_ms();
        self.finish_set(id, |i| {
            let wait = if i.changed_since_looked { CHANGED } else { "" };
            if let Some(f) = i.finish.as_mut() {
                (f.step, f.at, f.wait, f.question) = ("try".into(), now, wait.into(), String::new());
            }
        });
        // Nobody works on it while it waits: an item in line for a copy may start now.
        let _ = self.desk_trees_free(&t.repo);
        Some(Landed::Done)
    }

    /// Your Looks right on item `id` waiting to try: approved, and the landing line takes it at once.
    pub(crate) fn desk_try_approve(&self, id: &str) -> Result<DeskItem, String> {
        let it = self.finish_set(id, |i| {
            if waits_to_try(i) {
                approve(i);
            }
        });
        let it = it.filter(|i| i.finish.as_ref().is_some_and(|f| f.approved && f.step == "line")).ok_or("It isn't waiting for you to try it")?;
        self.later(0, |h| h.desk_land_line());
        Ok(it)
    }

    /// Whether item `id` waits for you to try it.
    pub(crate) fn desk_waits_to_try(&self, id: &str) -> bool {
        self.read(|st| st.desk.item(id).is_some_and(waits_to_try))
    }
}
