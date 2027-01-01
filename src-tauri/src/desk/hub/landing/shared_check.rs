//! Your own check with items in the shared folder (#2114). An item worked in its holder's own folder is committed
//! straight onto main there (finish.rs `desk_finish_shared`), so its check can't wait for the landing line: it runs
//! first, on just the item's changes on top of main, made as a commit on no branch (commit.rs `trial_commit`: its files
//! and its own part of a file another session changed too, never another session's unfinished edits). Nothing in the
//! folder, its index or its branch changes while it runs. Failed, the item goes back to its session with the step and
//! its first error lines, every edit left exactly as it was; passed, each step's pass is kept and it lands as before.
//! It runs at the "checking" step, so a Cue restart midway runs it again from the tick (install.rs), never lands it
//! unchecked; one run at a time per item.

use crate::desk::hub::landing::commit::trial_commit;
use crate::desk::hub::landing::finish::Claim;
use crate::desk::hub::landing::main_line::{main_checkout, same_dir};
use crate::desk::hub::landing::trees::CHECK_FAILED;
use crate::desk::hub::prelude::*;
use crate::desk::hub::theirs::theirs::Part;
use crate::desk::lands::{Check, StepFailed};
use crate::desk::DeskItem;

/// Its finishing step while its check runs, as the landing line's is.
pub(crate) const SHARED_CHECK_STEP: &str = "checking";

/// Whether item `i`, worked in the shared folder here, was having its check run when that was cut short (a quit): run
/// again by the tick.
pub(crate) fn shared_check_left(i: &DeskItem) -> bool {
    i.state == "finishing" && i.tree.is_none() && i.remote.is_none() && i.finish.as_ref().is_some_and(|f| f.shared_check && f.step == SHARED_CHECK_STEP && f.question.is_empty())
}

impl Hub {
    /// Item `it`'s check on `todo` (with `parts`, its own part of a file another session changed too), before any of
    /// it is committed. True when it stops here: the check failed and it went back, or it moved on meanwhile.
    pub(crate) fn shared_check_stopped(&self, it: &DeskItem, todo: &[(String, Vec<String>)], parts: &[Part]) -> bool {
        let Some(first) = todo.first() else { return false };
        let project = crate::desk::hub::landing::other_repo::lands_project(it).to_string();
        let kind = self.item_check(&it.id, &project, &first.0, &it.way);
        if matches!(kind, Check::Off) {
            return false;
        }
        // Another run of it is checking now (a tick beside its DONE): that one goes on with it.
        let Some(_run) = Claim::take(self, &format!("check:{}", it.id)) else { return true };
        self.finish_fin(&it.id, |f| (f.step, f.wait, f.shared_check) = (SHARED_CHECK_STEP.into(), String::new(), true));
        // Its Desk's step caps (One step may run, All its steps may run, #1580), as at landing.
        let caps = crate::desk::lands::caps_for(&it.project);
        let ran = self.shared_check_run(&kind, todo, parts);
        drop(caps);
        // Moved on meanwhile (sent back, closed): nothing more of it here.
        let still = self.read(|st| st.desk.item(&it.id).is_some_and(|i| i.state == "finishing" && i.finish.as_ref().is_some_and(|f| f.step == SHARED_CHECK_STEP)));
        if !still {
            return true;
        }
        let now = now_ms();
        self.finish_fin(&it.id, |f| f.shared_check = false);
        match ran {
            Ok(passed) => {
                self.finish_fin(&it.id, |f| {
                    for (s, on) in passed {
                        f.record(crate::desk::Ran { step: "check".into(), name: crate::desk::lands::step_name(&s).into(), cmd: crate::desk::lands::step_run(&s).into(), ok: true, on, at: now, ..Default::default() });
                    }
                    f.step = "commit".into();
                });
                false
            }
            Err(e) => {
                self.shared_check_back(it, e, now);
                true
            }
        }
    }

    /// `kind` run on each repository `todo` changes: its commit on no branch, on top of that repository's main.
    /// The steps that passed and the commit each passed on; Err at the first that fails. A commit git couldn't make is
    /// left to the commit itself, which says why, as before.
    fn shared_check_run(&self, kind: &Check, todo: &[(String, Vec<String>)], parts: &[Part]) -> Result<Vec<(String, String)>, StepFailed> {
        let mut tops: Vec<String> = Vec::new();
        let mut passed: Vec<(String, String)> = Vec::new();
        for (folder, paths) in todo {
            let Some((top, _)) = main_checkout(folder) else { continue };
            if tops.iter().any(|t| same_dir(t, &top)) {
                continue;
            }
            tops.push(top.clone());
            let mine: Vec<&Part> = parts.iter().filter(|p| p.folder == *folder && paths.contains(&p.path)).collect();
            let Ok(sha) = trial_commit(folder, paths, &mine) else { continue };
            match kind {
                Check::Steps(steps) => {
                    crate::desk::hub::landing::tree_files::check_steps_on(&top, &sha, steps, &|_| {})?;
                    passed.extend(steps.iter().map(|s| (s.clone(), sha.clone())));
                }
                Check::Repo => {
                    if let Some(Err(log)) = self.installer().check(&top, &sha) {
                        let cmd = crate::desk::lands::step_run(crate::desk::lands::APP_CHECK).to_string();
                        return Err(StepFailed { step: crate::desk::lands::step_name(crate::desk::lands::APP_CHECK).into(), why: "failed".into(), said: log, cmd, at: 0 });
                    }
                }
                Check::Off => {}
            }
        }
        Ok(passed)
    }

    /// Its check failed (`e`): kept on its finish, and the item straight back to its holder, at work again, its edits
    /// in the folder as they were.
    fn shared_check_back(&self, it: &DeskItem, e: StepFailed, now: u64) {
        let said = crate::desk::first_error_lines(&e.said, 5);
        self.finish_fin(&it.id, |f| f.record(crate::desk::Ran { step: "check".into(), name: e.step.clone(), cmd: e.cmd.clone(), ok: false, why: e.why.clone(), said, on: String::new(), at: now }));
        let first = crate::desk::first_error_lines(&e.said, 1);
        let cmd = if e.cmd.is_empty() || e.cmd == e.step { String::new() } else { format!(" ({})", e.cmd) };
        let question = format!("{CHECK_FAILED} at \"{}\"{cmd} on its changes alone, before anything was committed: {}. Its edits are in the folder as they were: fix it there", e.step, if first.is_empty() { e.why.clone() } else { first });
        let log = format!("\"{}\" {}\n{}", e.step, e.why, e.said).trim_end().to_string();
        self.finish_back(it, &question, "check_failed", &log, true);
    }
}
