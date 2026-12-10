//! The landing check before the landing line (#1427, #1434): an item in Cue's own source, said DONE in a copy of its
//! own here, has its Desk's landing check run on its copy first: its project's check (the window loads, no value
//! unescaped in the window's HTML, or the steps you set) and Cue's code check (the size limits, the code inventory),
//! on a clean copy of its work as it would land. A failure goes straight back to its holder, at work again, and the
//! item never joins the line: only its session can fix it, and nobody else is asked. The build check stays at landing
//! (main plus the item), where its Rust is built anyway.

use crate::desk::hub::landing::trees::CHECK_FAILED;
use crate::desk::hub::prelude::*;
use crate::desk::lands::{Check, StepFailed};
use crate::desk::{DeskItem, ItemTree};

/// Its finishing step while its check runs.
pub(crate) const CODE_CHECK_STEP: &str = "code_check";

/// The quick check left to landing (install.rs `quick`): its Rust built on main plus the item.
const BUILD_CHECK_NAME: &str = "Build check";

/// Whether item `i`, said DONE, has its check to run before it joins the landing line: in Cue's own source, in a
/// copy of its own here (not the project's own folder, not on a branch the lead named). An item worked on another
/// machine has it too, on the copy here of the work fetched from there (remote_item.rs `remote_to_line`, #1434): its
/// copy from an earlier round, while its DONE is still to be fetched, never counts (the tick fetches first).
pub(crate) fn code_first(i: &DeskItem) -> bool {
    let fresh = i.finish.as_ref().is_some_and(|f| f.step == "commit" || f.step == CODE_CHECK_STEP);
    fresh && i.state == "finishing" && i.tree.as_ref().is_some_and(|t| t.card_tests && !t.in_place && !t.keep)
}

/// Whether item `i`, worked on another machine, was having its check run on its fetched copy here when that was cut
/// short (a quit): run again there, not fetched again.
pub(crate) fn remote_check_left(i: &DeskItem) -> bool {
    i.remote.is_some() && code_first(i) && i.finish.as_ref().is_some_and(|f| f.step == CODE_CHECK_STEP)
}

/// What a check at DONE runs: the repository's own check (Cue's window, `repo_check`), then `steps`: the project's
/// check steps and the quick checks but the build.
struct DoneCheck {
    repo_check: bool,
    steps: Vec<String>,
}

impl Hub {
    /// Item `id`, said DONE in its own copy: its check first when it has one (`code_first`), then the landing line.
    /// Run off the hub thread with the item's claim held (finish.rs `desk_finish_commit`); no lock is held while it runs.
    pub(crate) fn desk_code_first(&self, id: &str) {
        if self.read(|st| st.desk.item(id).is_some_and(code_first)) && !self.code_first_passed(id) {
            return;
        }
        self.desk_land_line();
    }

    /// Its check, run on its copy as its session left it: passed (or none to run), it joins the landing line;
    /// failed, it goes back to its holder with the first error lines (false).
    fn code_first_passed(&self, id: &str) -> bool {
        let Some((it, t)) = self.read(|st| st.desk.item(id).and_then(|i| Some((i.clone(), i.tree.clone()?)))) else { return true };
        let check = self.done_check(id, &it, &t);
        if check.repo_check || !check.steps.is_empty() {
            self.finish_fin(id, |f| (f.step, f.wait) = (CODE_CHECK_STEP.into(), String::new()));
            // Its Desk's step caps (One step may run, All its steps may run, #1580), as before landing (#1585).
            let caps = crate::desk::lands::caps_for(&it.project);
            let ran = self.done_check_run(&t, &check);
            drop(caps);
            // Moved on meanwhile (sent back, closed): nothing more of it here.
            let still = self.read(|st| st.desk.item(id).cloned()).filter(|i| i.state == "finishing" && i.finish.as_ref().is_some_and(|f| f.step == CODE_CHECK_STEP));
            let Some(it) = still else { return false };
            match ran {
                Err(e) => {
                    self.code_first_back(&it, e);
                    return false;
                }
                Ok(Some(tree)) => self.code_first_passes(id, &check.steps, &tree),
                Ok(None) => {}
            }
        }
        // In the landing line now, as its turn there would have put it.
        self.finish_step(id, "line");
        true
    }

    /// The landing's check as item `id` has it (land_check.rs `land_check_run`), but the build: none when checks are off.
    fn done_check(&self, id: &str, it: &DeskItem, t: &ItemTree) -> DoneCheck {
        let kind = self.item_check(id, crate::desk::hub::landing::other_repo::lands_project(it), &t.repo, &it.way);
        let (repo_check, mut steps) = match kind {
            Check::Off => return DoneCheck { repo_check: false, steps: Vec::new() },
            Check::Steps(steps) => (false, steps),
            Check::Repo => (crate::desk::hub::lead::checks::builds_this_cue(&t.repo), Vec::new()),
        };
        steps.extend(self.installer().quick(&t.repo).into_iter().filter(|s| crate::desk::lands::step_name(s) != BUILD_CHECK_NAME));
        DoneCheck { repo_check, steps }
    }

    /// `check` on a clean copy of copy `t`'s work as it would land (everything in it, committed or not, its code
    /// inventory made fresh as landing makes it): the tree it passed on. A copy Cue can't read is left to the landing
    /// line, which says so (None).
    fn done_check_run(&self, t: &ItemTree, check: &DoneCheck) -> Result<Option<String>, StepFailed> {
        let made = (|| {
            let work = crate::desk::hub::landing::tree_files::snapshot(&t.path)?;
            let work = crate::desk::hub::landing::inventory::fresh_tree(&t.repo, &work).unwrap_or(work);
            let head = crate::desk::hub::landing::tree_files::rev(&t.path, "HEAD")?;
            crate::desk::hub::landing::merge_land::land_commit(&t.repo, &work, &head, None, "Its work, checked at DONE").map(|c| (work, c))
        })();
        let Some((tree, commit)) = made else { return Ok(None) };
        if check.repo_check {
            if let Some(Err(log)) = self.installer().check(&t.repo, &commit) {
                let cmd = crate::desk::lands::step_run(crate::desk::lands::APP_CHECK).to_string();
                return Err(StepFailed { step: crate::desk::lands::step_name(crate::desk::lands::APP_CHECK).into(), why: "failed".into(), said: log, cmd, at: 0 });
            }
        }
        crate::desk::hub::landing::tree_files::check_steps_on(&t.repo, &commit, &check.steps, &|_| {}).map(|()| Some(tree))
    }

    /// Its `steps` passed on `tree`, kept on its finish: landing on main as its copy started from, the same tree, doesn't
    /// run them again (land_check.rs `land_check_steps`, #1127).
    fn code_first_passes(&self, id: &str, steps: &[String], tree: &str) {
        let now = now_ms();
        let ran: Vec<crate::desk::Ran> = steps
            .iter()
            .map(|s| crate::desk::Ran { step: "check".into(), name: crate::desk::lands::step_name(s).into(), cmd: crate::desk::lands::step_run(s).into(), ok: true, on: tree.into(), at: now, ..Default::default() })
            .collect();
        self.finish_fin(id, |f| ran.into_iter().for_each(|r| f.record(r)));
    }

    /// Its check failed (`e`): kept on its finish, and the item straight back to its holder, at work again.
    fn code_first_back(&self, it: &DeskItem, e: StepFailed) {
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
