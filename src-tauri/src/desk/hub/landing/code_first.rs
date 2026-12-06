//! The code check before the landing line (#1427): an item in Cue's own source, said DONE in a copy of its own here,
//! has Cue's code check (the size limits, the code inventory) run on its copy first. A failure goes straight back to
//! its holder, at work again, and the item never joins the line: only its session can fix it, and nobody else is asked.

use crate::desk::hub::landing::trees::CHECK_FAILED;
use crate::desk::hub::prelude::*;
use crate::desk::DeskItem;

/// Its finishing step while its code check runs.
pub(crate) const CODE_CHECK_STEP: &str = "code_check";

/// The name of the quick check this runs (install.rs `CODE_CHECK`).
const CODE_CHECK_NAME: &str = "Code check";

/// Whether item `i`, said DONE, has its code check to run before it joins the landing line: in Cue's own source, in a
/// copy of its own here (not a remote item's, not the project's own folder, not on a branch the lead named).
pub(crate) fn code_first(i: &DeskItem) -> bool {
    let fresh = i.finish.as_ref().is_some_and(|f| f.step == "commit" || f.step == CODE_CHECK_STEP);
    fresh && i.state == "finishing" && i.remote.is_none() && i.tree.as_ref().is_some_and(|t| t.card_tests && !t.in_place && !t.keep)
}

impl Hub {
    /// Item `id`, said DONE in its own copy: its code check first when it has one (`code_first`), then the landing line.
    /// Run off the hub thread with the item's claim held (finish.rs `desk_finish_commit`); no lock is held while it runs.
    pub(crate) fn desk_code_first(&self, id: &str) {
        if self.read(|st| st.desk.item(id).is_some_and(code_first)) && !self.code_first_passed(id) {
            return;
        }
        self.desk_land_line();
    }

    /// Its code check, run in its copy as its session left it: passed (or none to run), it joins the landing line;
    /// failed, it goes back to its holder with the first error lines (false).
    fn code_first_passed(&self, id: &str) -> bool {
        let Some(t) = self.read(|st| st.desk.item(id).and_then(|i| i.tree.clone())) else { return true };
        let steps: Vec<String> = self.installer().quick(&t.repo).into_iter().filter(|s| crate::desk::lands::step_name(s) == CODE_CHECK_NAME).collect();
        if !steps.is_empty() {
            self.finish_fin(id, |f| (f.step, f.wait) = (CODE_CHECK_STEP.into(), String::new()));
            let ran = crate::desk::lands::run_steps(&t.path, &steps);
            // Moved on meanwhile (sent back, closed): nothing more of it here.
            let still = self.read(|st| st.desk.item(id).cloned()).filter(|i| i.state == "finishing" && i.finish.as_ref().is_some_and(|f| f.step == CODE_CHECK_STEP));
            let Some(it) = still else { return false };
            if let Err(e) = ran {
                self.code_first_back(&it, e);
                return false;
            }
        }
        // In the landing line now, as its turn there would have put it.
        self.finish_step(id, "line");
        true
    }

    /// Its code check failed (`e`): kept on its finish, and the item straight back to its holder, at work again.
    fn code_first_back(&self, it: &DeskItem, e: crate::desk::lands::StepFailed) {
        let said = crate::desk::first_error_lines(&e.said, 5);
        let now = now_ms();
        self.finish_fin(&it.id, |f| f.record(crate::desk::Ran { step: "check".into(), name: e.step.clone(), cmd: e.cmd.clone(), ok: false, why: e.why.clone(), said, on: String::new(), at: now }));
        let first = crate::desk::first_error_lines(&e.said, 1);
        let cmd = if e.cmd.is_empty() || e.cmd == e.step { String::new() } else { format!(" ({})", e.cmd) };
        let question = format!("{CHECK_FAILED} at \"{}\"{cmd} in its copy: {}. Fix it there", e.step, if first.is_empty() { e.why.clone() } else { first });
        let log = format!("\"{}\" {}\n{}", e.step, e.why, e.said).trim_end().to_string();
        self.finish_back(it, &question, "check_failed", &log, true);
    }
}
