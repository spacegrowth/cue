//! A finishing step that stops is tried once more by itself before anyone hears of it (#1731, with Install: Right away,
//! desk/lands.rs `installs_right_away`): an install whose build failed or whose new app didn't start, a step after
//! landing, a push or pull request that failed, git or another machine refusing. Most such stops pass a minute later
//! (a busy build folder, a network blip). It's Run again (install.rs `desk_rerun_landing`), half a minute on; the item
//! keeps `retried`, so a second stop goes to the lead and the holder as before. A stop that is the item's own (a
//! check that failed, a clash, a word that never goes out) is never retried.

use crate::desk::hub::landing::install::stopped_install;
use crate::desk::hub::prelude::*;

/// What an item waits for while its retry is due (its finish's `wait`): it stays finishing, not stopped and not
/// waiting on you (desk/hub/core/view.rs), till that retry runs.
pub(crate) const RETRYING: &str = "trying once more";

/// How long after a stop it's tried again.
pub(crate) const RETRY_AFTER_MS: u64 = 30_000;

/// Whether a stop at `step` is one tried again by itself: not the item's own doing.
pub(crate) fn retries(step: &str) -> bool {
    stopped_install(step) || matches!(step, "after_failed" | "error" | "pr_failed" | "remote")
}

impl Hub {
    /// Item `id`, about to stop on `question` at `step` (its log `log`): stopped quietly and tried once more instead,
    /// when its Desk installs right away and it hasn't been yet. Whether it was; false leaves the stop to its caller.
    pub(crate) fn finish_retry(&self, id: &str, step: &str, question: &str, log: &str) -> bool {
        if !retries(step) {
            return false;
        }
        let due = self.read(|st| st.desk.item(id).filter(|i| i.state == "finishing").and_then(|i| i.finish.as_ref().filter(|f| !f.retried).map(|_| i.project.clone())));
        let Some(project) = due.filter(|p| crate::desk::lands::installs_right_away(p)) else { return false };
        // Stopped as it would be (Run again takes a stopped item), with nobody told, and marked as tried once.
        self.finish_question(id, step, question, log);
        self.finish_fin(id, |f| (f.retried, f.wait) = (true, RETRYING.into()));
        eprintln!("cue: desk: #{id} ({project}) stopped at {step}; trying once more in {}s", RETRY_AFTER_MS / 1000);
        let id = id.to_string();
        self.later(RETRY_AFTER_MS, move |h| {
            if let Err(e) = h.desk_rerun_landing(&id) {
                eprintln!("cue: desk: #{id} couldn't be tried again: {e}");
                return;
            }
            // Its batch was due already: back in it, it runs at once, not after the Desk's wait again.
            if h.read(|st| st.desk.item(&id).and_then(|i| i.finish.as_ref()).is_some_and(|f| f.step == "queued")) {
                let _ = h.desk_item_act(&id, "install_now", "");
            }
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_stops_that_arent_the_items_own_are_tried_again() {
        for s in ["failed", "rolled_back", "after_failed", "error", "pr_failed", "remote"] {
            assert!(retries(s), "{s}");
        }
        for s in ["check_failed", "conflict", "word", "pr_closed", "after", "review"] {
            assert!(!retries(s), "{s}");
        }
    }
}
