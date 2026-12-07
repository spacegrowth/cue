//! The way an item lands by (desk/ways.rs), picked on the item: by you on its page (ipc `desk_item_way`) or by the
//! Desk's lead (`WAY: #<id> -> <name>`, or `| way: <name>` on its ITEM: line). Any time before it's on main; after
//! that the item says the way it landed by, and it can't change.

use crate::desk::hub::prelude::*;
use crate::desk::DeskItem;
use crate::desk::hub::core::desk::secs;

/// Why item `it`'s way can't change any more, in a sentence: its work is on main (or on its way there past its
/// check), with you to check, or done.
fn too_late(it: &DeskItem) -> Option<String> {
    let said = |what: &str| Some(format!("#{} {what}, so the way it lands can't change now", it.id));
    match it.state.as_str() {
        "done" => said("is done"),
        "to_check" => said("has landed and is with you to check"),
        // Its check runs by the way it had when the check began: not changed under it.
        "finishing" if it.finish.as_ref().is_some_and(|f| f.step == "checking") => said("is being checked right now; try again once its check is over"),
        // Waiting for you to try it before it lands (#1483): its check ran by this way; Send back, then pick another.
        "finishing" if it.finish.as_ref().is_some_and(|f| f.step == "try") => said("is waiting for you to try it (Send back first to pick another way)"),
        // Finishing: still its to change while its commit is made, it waits in the landing line, or it stopped before main.
        "finishing" if it.finish.as_ref().is_some_and(|f| !matches!(f.step.as_str(), "commit" | "line" | "check_failed" | "word" | "conflict" | "error" | "pr_failed")) => said("is already landing"),
        _ => None,
    }
}

/// Item `id` (of Desk `project`, when said) set to land by `way`: one of its Desk's ways by name, in any case; "" or
/// "default" puts it back on the Desk's default. Ok: the way as it's kept. Err, in a sentence: no such item, it's
/// too late, or the name is none of the Desk's ways. Config is read from memory: fine under the store's lock.
pub(crate) fn set_way(st: &mut Store, project: Option<&str>, id: &str, way: &str, now: u64) -> Result<String, String> {
    let it = st.desk.item(id).filter(|i| project.is_none_or(|p| i.project == p)).ok_or(format!("there's no item #{id} on this Desk"))?;
    if let Some(no) = too_late(it) {
        return Err(no);
    }
    let lands = crate::desk::hub::landing::other_repo::lands_project(it).to_string();
    let way = way.trim();
    let kept = if way.is_empty() {
        String::new()
    } else {
        match crate::desk::ways::named(&crate::config::load(), &lands, way) {
            Ok(name) => name,
            // "default" when no way is named so: the Desk's default.
            Err(_) if way.eq_ignore_ascii_case("default") => String::new(),
            Err(no) => return Err(no),
        }
    };
    if let Some(it) = st.desk.item_mut(id).filter(|i| i.way != kept) {
        it.way = kept.clone();
        it.updated = secs(now);
        // A check it passed (or skipped) by the way it had doesn't count for the new one: it runs again.
        if let Some(f) = it.finish.as_mut() {
            f.checked.clear();
        }
    }
    Ok(kept)
}

impl Hub {
    /// You picked the way item `id` lands by (its page): `way` one of its Desk's ways, "" for the Desk's default.
    /// Returns the item as it is now; Err says why not, in a sentence.
    pub(crate) fn desk_item_way(&self, id: &str, way: &str) -> Result<DeskItem, String> {
        let now = now_ms();
        let it = self.desk_saving(|| {
            let it: Result<DeskItem, String> = self.write(|st| {
                let id = st.desk.canon(id);
                set_way(st, None, &id, way, now)?;
                st.desk.item(&id).cloned().ok_or_else(|| "no such item".to_string())
            });
            if let Ok(i) = &it {
                crate::db::desk_put_item(i);
            }
            it
        })?;
        self.changed();
        Ok(self.read(|st| crate::desk::hub::core::view::with_pieces(st, &it)))
    }

    /// The way item `id` lands by kept on its finish record, by name, when its Desk has more than its own: what the
    /// item says once it's landed. Called as its check runs and again once it's on main.
    pub(crate) fn finish_way(&self, id: &str) {
        let Some((project, way)) = self.read(|st| st.desk.item(id).map(|i| (crate::desk::hub::landing::other_repo::lands_project(i).to_string(), i.way.clone()))) else { return };
        let by = crate::desk::ways::landed_by(&crate::config::load(), &project, &way).unwrap_or_default();
        if self.read(|st| st.desk.item(id).and_then(|i| i.finish.as_ref()).is_some_and(|f| f.way != by)) {
            self.finish_fin(id, |f| f.way = by);
        }
    }
}
