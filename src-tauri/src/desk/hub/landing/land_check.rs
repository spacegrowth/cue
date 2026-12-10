//! An item's check in the landing line (trees.rs): its project's check, or the steps of the way it lands by, run on
//! main plus the item, once per state of the main line, each step's outcome kept on its finish (#1127).

use crate::desk::hub::landing::trees::{Landed, CHECK_FAILED};
use crate::desk::hub::landing::tree_files::check_steps_on;
use crate::desk::hub::prelude::*;
use crate::desk::lands::Check;
use crate::desk::{DeskItem, ItemTree};

/// A failed check: the question its holder is asked, the log behind it, and whether it's one only its session can fix
/// (a quick check: its build, its code check), which goes straight back to it, at work again (#1427).
type Failed = (String, String, bool);

/// A step of an item's check (#1127): `step` the step's line as set ("" for the repository's own check), on tree `on`.
fn check_ran(step: &str, ok: bool, why: &str, said: &str, on: &str, at: u64) -> crate::desk::Ran {
    let (name, cmd) = if step.is_empty() { (String::new(), String::new()) } else { (crate::desk::lands::step_name(step).to_string(), crate::desk::lands::step_run(step).to_string()) };
    crate::desk::Ran { step: "check".into(), name, cmd, ok, why: why.into(), said: said.into(), on: on.into(), at }
}

impl Hub {
    /// Its check, once per state of the main line it's checked on (a wait doesn't run it again): Some when its turn
    /// ends here (the check failed and it went back).
    pub(super) fn land_check(&self, id: &str, it: &DeskItem, t: &ItemTree, merged: &str, squash: &str) -> Option<Landed> {
        // Through GitHub's merge queue (#1541, pr_queue.rs): GitHub tests it on top of main before it merges, so the
        // landing line doesn't run the Desk's check again (the one at DONE did, code_first.rs).
        if self.lands_by_queue(it, t) {
            return None;
        }
        if self.land_scripts_missing(id, it, t, squash) {
            return Some(Landed::Done);
        }
        let checked = self.read(|st| st.desk.item(id).and_then(|i| i.finish.as_ref()).map(|f| f.checked.clone())).unwrap_or_default();
        if checked == merged {
            return None;
        }
        // Its `at` kept: cut short, it's back in the line in its place. The stuck alert's clock starts now (#1580).
        let now = now_ms();
        self.finish_fin(id, |f| (f.step, f.wait, f.moved) = ("checking".into(), String::new(), now));
        let unchecked = match self.land_check_run(id, it, t, merged, squash) {
            None => true,
            Some(Ok(())) => false,
            Some(Err((question, log, theirs))) => {
                self.finish_back(it, &question, "check_failed", &log, theirs);
                return Some(Landed::Done);
            }
        };
        let m = merged.to_string();
        self.finish_fin(id, |f| (f.checked, f.unchecked) = (m, unchecked));
        None
    }

    /// A step of its check or of what follows on main runs a script main plus the item doesn't have (#1128): back to
    /// its holder before anything is run or reaches main (true).
    fn land_scripts_missing(&self, id: &str, it: &DeskItem, t: &ItemTree, squash: &str) -> bool {
        let way = self.read(|st| st.desk.item(id).map(|i| i.way.clone())).unwrap_or_default();
        let l = self.item_landing(id, crate::desk::hub::landing::other_repo::lands_project(it), &t.repo, &way);
        let Some(why) = crate::desk::lands_plan::missing_on(&l, &t.repo, squash) else { return false };
        self.desk_land_back(it, &why, "check_failed", &why);
        true
    }

    /// Its project's check (desk/lands.rs), on the same tree: main plus the item (`squash`). Your own steps run in a
    /// clean copy of it; set to none, it lands "not checked" (None); else the repository's own (Cue's).
    fn land_check_run(&self, id: &str, it: &DeskItem, t: &ItemTree, merged: &str, squash: &str) -> Option<Result<(), Failed>> {
        // The check of the way it lands by (desk/ways.rs), kept on its finish so the item says which.
        self.finish_way(id);
        let way = self.read(|st| st.desk.item(id).map(|i| i.way.clone())).unwrap_or_default();
        let kind = self.item_check(id, crate::desk::hub::landing::other_repo::lands_project(it), &t.repo, &way);
        let first = match &kind {
            Check::Steps(steps) => steps.first().cloned().unwrap_or_default(),
            _ => String::new(),
        };
        // Only a check that runs: your steps, or Cue's own on its own source (any other repository has none).
        let runs = match &kind {
            Check::Steps(_) => true,
            Check::Repo => crate::desk::hub::lead::checks::builds_this_cue(&t.repo),
            Check::Off => false,
        };
        // The quick checks every landing runs on the commit main moves to (#1380), unless you turned checks off.
        let quick = if matches!(kind, Check::Off) { Vec::new() } else { self.installer().quick(&t.repo) };
        let first = if first.is_empty() && !runs { quick.first().cloned().unwrap_or_default() } else { first };
        // The item's row says which step runs (now_line.rs).
        let live = (runs || !quick.is_empty()).then(|| crate::desk::hub::landing::now_line::Steps::begin(self, &it.project, id, "check", &first));
        let seen = |s: &str| if let Some(l) = &live { l.at(s) };
        // Its Desk's step caps (One step may run, All its steps may run, #1580).
        let _caps = crate::desk::lands::caps_for(&it.project);
        let check = match kind {
            Check::Steps(steps) => Some(self.land_check_steps(id, t, merged, squash, steps, &seen)),
            Check::Off => None,
            Check::Repo => self.land_check_repo(id, t, merged, squash),
        };
        let check = match check {
            Some(Err(e)) => Some(Err(e)),
            own if quick.is_empty() => own,
            own => match self.land_check_steps(id, t, merged, squash, quick, &seen) {
                Err((question, log, _)) => Some(Err((question, log, true))),
                Ok(()) => Some(own.unwrap_or(Ok(()))),
            },
        };
        drop(live);
        check
    }

    /// The steps set for its check, run on `squash`: steps that passed on this same tree before (a retry with nothing
    /// changed, #1127) aren't run again; each one's outcome kept on its finish.
    fn land_check_steps(&self, id: &str, t: &ItemTree, merged: &str, squash: &str, steps: Vec<String>, seen: &dyn Fn(&str)) -> Result<(), Failed> {
        let fin = self.read(|st| st.desk.item(id).and_then(|i| i.finish.clone())).unwrap_or_default();
        let todo: Vec<String> = steps.into_iter().filter(|s| !fin.passed("check", crate::desk::lands::step_name(s), merged)).collect();
        let ran = check_steps_on(&t.repo, squash, &todo, seen);
        let now = now_ms();
        let upto = ran.as_ref().err().map_or(todo.len(), |e| e.at.min(todo.len()));
        let m = merged.to_string();
        let passed: Vec<String> = todo[..upto].to_vec();
        self.finish_fin(id, |f| {
            for s in &passed {
                f.record(check_ran(s, true, "", "", &m, now));
            }
        });
        ran.map_err(|e| {
            let said = crate::desk::first_error_lines(&e.said, 5);
            self.finish_fin(id, |f| f.record(crate::desk::Ran { step: "check".into(), name: e.step.clone(), cmd: e.cmd.clone(), ok: false, why: e.why.clone(), said, on: m.clone(), at: now }));
            let first = crate::desk::first_error_lines(&e.said, 1);
            let cmd = if e.cmd.is_empty() || e.cmd == e.step { String::new() } else { format!(" ({})", e.cmd) };
            let head = format!("{CHECK_FAILED} at \"{}\"{cmd}: {}", e.step, if first.is_empty() { e.why.clone() } else { first });
            (head, format!("\"{}\" {}\n{}", e.step, e.why, e.said).trim_end().to_string(), false)
        })
    }

    /// The repository's own check (Cue's) on `squash`, its outcome kept on its finish. None: it has none.
    fn land_check_repo(&self, id: &str, t: &ItemTree, merged: &str, squash: &str) -> Option<Result<(), Failed>> {
        self.installer().check(&t.repo, squash).map(|r| {
            let now = now_ms();
            let m = merged.to_string();
            match &r {
                Ok(()) => self.finish_fin(id, |f| f.record(check_ran("", true, "", "", &m, now))),
                Err(log) => self.finish_fin(id, |f| f.record(check_ran("", false, "failed", &crate::desk::first_error_lines(log, 5), &m, now))),
            }
            r.map_err(|log| {
                let first = crate::desk::first_error_lines(&log, 1);
                (if first.is_empty() { CHECK_FAILED.to_string() } else { format!("{CHECK_FAILED}: {first}") }, log, false)
            })
        })
    }
}
