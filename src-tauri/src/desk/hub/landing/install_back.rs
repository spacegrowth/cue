//! An item sent back to work while it waits to install (#1420): one only waiting for an install that hasn't started
//! goes back to work at once (your Send back, your question, the lead's route back), its install waiting for its next
//! DONE; one whose install is under way finishes that first, your words kept on it and done once it's over.

use crate::desk::hub::landing::install::installing;
use crate::desk::hub::prelude::*;

/// Whether item `it` only waits for an install that hasn't started (#1420): landed, queued, not stopped on a question.
/// A Send back, your question or the lead's route back puts it to work again; its install waits for its next DONE.
pub(crate) fn waits_to_install(it: &crate::desk::DeskItem) -> bool {
    it.state == "finishing" && it.finish.as_ref().is_some_and(|f| f.step == "queued" && f.question.is_empty())
}

/// Whether item `it`'s install is under way (building, installing, starting): it finishes that first (#1420).
pub(crate) fn install_going(it: &crate::desk::DeskItem) -> bool {
    it.state == "finishing" && it.finish.as_ref().is_some_and(|f| installing(&f.step))
}

impl Hub {
    /// Items you sent back or asked about while their install was under way (#1420), that install over now (to check,
    /// stopped on it, or anything else): your Send back or question done as you said it then.
    pub(crate) fn desk_back_after_install(&self) {
        let due: Vec<(String, String, String)> = self.write(|st| {
            st.desk
                .items
                .iter_mut()
                .filter(|i| i.back_after_install.is_some() && !install_going(i))
                .filter_map(|i| i.back_after_install.take().map(|(act, words)| (i.id.clone(), act, words)))
                .collect()
        });
        for (id, act, words) in due {
            if let Err(e) = self.desk_item_act(&id, &act, &words) {
                eprintln!("cue: desk: #{id}: your {act} after its install couldn't go: {e}");
            }
        }
    }
}
