//! A Desk's steps after landing gathered into a batch (#1264): with "Together, in a batch" picked (desk/lands.rs
//! `after_when`), an item on main doesn't run them; it waits under Waiting to install ("queued", `Finish::steps_wait`).
//! Half an hour after the first item waited (#1326, `steps_due`), or at once on Install now on that group, Install now
//! on one of its items, or the lead's INSTALL: main, they run once for every item waiting, in the project's main
//! folder: here, or on the machine the Desk lands on (#1020), over Cue's link.
//! Each item is to check once they pass; one that fails stops them all on a question, as a step after landing does.
//! The app's own installer never takes these items (desk/hub/landing/install.rs leaves them out), and Cue's own
//! source keeps its built-in install, which waits for its own.

use crate::desk::hub::landing::finish::Claim;
use crate::desk::hub::prelude::*;
use crate::desk::DeskItem;

/// How long the steps may run on another machine before Cue stops waiting.
const THERE_LIMIT: std::time::Duration = std::time::Duration::from_secs(45 * 60);

/// How long a run of the steps can be said to be under way: past it (Cue restarted mid-run), its items wait again.
const RUN_LOST_MS: u64 = 60 * 60_000;

/// What an item waiting to install says while the project's folder is on another item's own branch.
const FOLDER_BUSY: &str = "runs once the project's folder is back on its main line";

/// What a run of the steps came to.
enum Ran {
    /// Every step passed.
    Passed,
    /// Step `name` (`cmd`) failed: why, and what it said.
    Failed { name: String, cmd: String, why: String, said: String },
}

impl Hub {
    /// Item `id`, on main at `head` in `top` ("" when its Desk lands on another machine), its project `project` and
    /// way `way`: waiting under Waiting to install when its Desk's steps after landing wait for Install now. True when so.
    pub(crate) fn finish_steps_queue(&self, id: &str, project: &str, way: &str, top: &str, head: &str) -> bool {
        if !self.item_landing(id, project, top, way).queues_steps() {
            return false;
        }
        let now = now_ms();
        let (top, head) = (top.to_string(), head.to_string());
        self.finish_set(id, |i| {
            if let Some(f) = i.finish.as_mut() {
                (f.repo, f.commit) = (top, head);
                (f.step, f.at, f.wait, f.wait_from, f.question, f.tag, f.now, f.steps_wait) = ("queued".into(), now, String::new(), 0, String::new(), String::new(), false, true);
            }
        });
        // The batch runs by itself half an hour after its first item waited (#1326); the tick looks too.
        self.later(crate::desk::hub::landing::finish::INSTALL_EVERY_MS, |h| h.desk_finish_tick());
        true
    }

    /// Install now on Desk `desk`'s items waiting for its own steps after landing: they run now, once for all of
    /// them. None: none waits so (the app's own install, if any, is the caller's). Ok says what started, Err why not.
    pub(crate) fn desk_steps_now(&self, desk: &str) -> Option<Result<String, String>> {
        let waiting: Vec<DeskItem> = self.read(|st| {
            st.desk.items.iter().filter(|i| i.project == desk && i.state == "finishing" && i.finish.as_ref().is_some_and(|f| f.steps_wait && matches!(f.step.as_str(), "queued" | "installing"))).cloned().collect()
        });
        if waiting.is_empty() {
            return None;
        }
        if waiting.iter().any(|i| i.finish.as_ref().is_some_and(|f| f.step == "installing")) {
            return Some(Err("Its steps after landing are running now: the Desk shows them.".into()));
        }
        let ready: Vec<String> = waiting.iter().filter(|i| !crate::desk::hub::away::pause::landing_held(i)).map(|i| i.id.clone()).collect();
        if ready.is_empty() {
            return Some(Err("Its Desk is paused: they run once you resume.".into()));
        }
        let now = now_ms();
        for id in &ready {
            self.finish_set(id, |i| {
                if let Some(f) = i.finish.as_mut() {
                    (f.step, f.at, f.now, f.wait) = ("installing".into(), now, true, String::new());
                }
            });
        }
        let ids = ready.iter().map(|id| format!("#{id}")).collect::<Vec<_>>().join(", ");
        let desk_s = desk.to_string();
        self.later(0, move |h| h.steps_run(&desk_s, &ready));
        Some(Ok(format!("Running the steps after landing now for {ids}: the Desk shows them.")))
    }

    /// Cue's tick: items whose run was lost (Cue quit while it ran) back under Waiting to install, saying so; then each
    /// Desk's batch that's due run.
    pub(crate) fn steps_tick(&self) {
        let now = now_ms();
        let lost: Vec<String> = self.read(|st| {
            st.desk.items.iter().filter(|i| i.state == "finishing" && i.finish.as_ref().is_some_and(|f| f.steps_wait && f.step == "installing" && now.saturating_sub(f.at) > RUN_LOST_MS)).map(|i| i.id.clone()).collect()
        });
        for id in lost {
            self.finish_fin(&id, |f| (f.step, f.now, f.wait) = ("queued".into(), false, String::new()));
        }
        // A batch whose half hour is up runs now, once for every item waiting on its Desk (#1326). One already told
        // to try again (its folder busy) keeps its own retry.
        let due: Vec<String> = self.read(|st| {
            let busy = |d: &str| st.desk.items.iter().any(|i| i.project == d && i.state == "finishing" && i.finish.as_ref().is_some_and(|f| f.steps_wait && (f.step == "installing" || !f.wait.is_empty())));
            steps_due(st).into_iter().filter(|(d, at)| at.as_u64().is_some_and(|at| at <= now) && !busy(d)).map(|(d, _)| d).collect()
        });
        for desk in due {
            drop(self.desk_steps_now(&desk));
        }
    }

    /// The run itself: items `ids` of Desk `desk` (marked running), grouped by their folder and the steps each item's
    /// answer at its DONE says (#1333; else its way's, as set now), each group's steps run once, here or on the
    /// machine the Desk lands on.
    fn steps_run(&self, desk: &str, ids: &[String]) {
        let items: Vec<DeskItem> = self.read(|st| ids.iter().filter_map(|id| st.desk.item(id)).filter(|i| i.finish.as_ref().is_some_and(|f| f.steps_wait && f.step == "installing")).cloned().collect());
        let mut groups: Vec<((String, String, Vec<String>), Vec<String>)> = vec![];
        for it in &items {
            let repo = it.finish.as_ref().map(|f| f.repo.clone()).unwrap_or_default();
            let steps = self.item_landing(&it.id, desk, &repo, &it.way).plain_after();
            // Landed on another machine: the one its answer names (#1334).
            let machine = if repo.is_empty() { self.item_machine(&it.id, desk) } else { String::new() };
            let key = (repo, machine, steps);
            match groups.iter_mut().find(|(k, _)| *k == key) {
                Some((_, g)) => g.push(it.id.clone()),
                None => groups.push((key, vec![it.id.clone()])),
            }
        }
        for ((repo, machine, steps), group) in groups {
            self.steps_run_group(desk, (&repo, &machine), &steps, &group);
        }
    }

    /// One group's run of `steps`: in `repo` on this Mac, or ("" repo) in the project's folder on `machine`, the one
    /// its items landed on.
    fn steps_run_group(&self, desk: &str, (repo, machine): (&str, &str), steps: &[String], ids: &[String]) {
        if repo.is_empty() {
            let ran = match self.landing_place_on(desk, machine) {
                Ok(p) if !p.machine.is_empty() => run_there(&p.machine, &p.folder, steps),
                Ok(_) => Err("Cue can't tell which folder its steps run in".to_string()),
                Err(e) => Err(e),
            };
            return match ran {
                Ok(r) => self.steps_ran(ids, steps, r, "after"),
                Err(e) => {
                    for id in ids {
                        self.finish_ask(id, "after", &format!("It's on main, but its steps after landing didn't run: {e}"), "");
                    }
                }
            };
        }
        // Never on another item's half-done files while it works on its own branch in that folder (in_place.rs).
        let Ok(guard) = Claim::landing(self) else { return self.steps_later(desk, ids, "runs once a landing under way in the project's folder is done") };
        if crate::desk::hub::landing::in_place::on_item_branch(repo).is_some() {
            drop(guard);
            return self.steps_later(desk, ids, FOLDER_BUSY);
        }
        let running = Claim::take(self, &crate::desk::hub::landing::in_place::steps_key(repo));
        drop(guard);
        let live: Vec<_> = ids.iter().map(|id| crate::desk::hub::landing::now_line::Steps::begin(self, desk, id, "after", steps.first().map(String::as_str).unwrap_or(""))).collect();
        let ran = crate::desk::lands::run_steps_seen(repo, steps, &|s| live.iter().for_each(|l| l.at(s)));
        drop(live);
        let r = match ran {
            Ok(()) => Ran::Passed,
            Err(e) => Ran::Failed { name: e.step, cmd: e.cmd, why: e.why, said: e.said },
        };
        self.steps_ran(ids, steps, r, "after_failed");
        if running.is_some() {
            drop(running);
            let _ = self.desk_trees_free(repo);
        }
    }

    /// Items `ids` back to waiting to install, saying `why`, tried again in a minute.
    fn steps_later(&self, desk: &str, ids: &[String], why: &str) {
        for id in ids {
            self.finish_fin(id, |f| (f.step, f.wait) = ("queued".into(), why.to_string()));
        }
        let desk = desk.to_string();
        self.later(60_000, move |h| drop(h.desk_steps_now(&desk)));
    }

    /// What the run of `steps` came to (`r`) on items `ids`: each to check once all passed; else each stopped on the
    /// failed step (`failed_step`: "after_failed" here, where Run again carries on from main; "after" on another
    /// machine).
    fn steps_ran(&self, ids: &[String], steps: &[String], r: Ran, failed_step: &str) {
        let now = now_ms();
        let upto = match &r {
            Ran::Passed => steps.len(),
            Ran::Failed { name, .. } => steps.iter().position(|s| crate::desk::lands::step_name(s) == name).unwrap_or(0),
        };
        for id in ids {
            self.finish_fin(id, |f| {
                for s in &steps[..upto] {
                    f.record(crate::desk::Ran { step: "after".into(), name: crate::desk::lands::step_name(s).into(), cmd: crate::desk::lands::step_run(s).into(), ok: true, at: now, ..Default::default() });
                }
                if let Ran::Failed { name, cmd, why, said } = &r {
                    f.record(crate::desk::Ran { step: "after".into(), name: name.clone(), cmd: cmd.clone(), ok: false, why: why.clone(), said: crate::desk::first_error_lines(said, 5), on: String::new(), at: now });
                }
                (f.now, f.wait) = (false, String::new());
            });
            match &r {
                Ran::Passed => self.finish_checked(id),
                Ran::Failed { name, why, .. } if name.is_empty() => self.finish_ask(id, failed_step, &format!("It's on main, but its steps after landing didn't run: {why}"), ""),
                Ran::Failed { name, cmd, why, said } => {
                    let cmd = if cmd.is_empty() || cmd == name { String::new() } else { format!(" ({cmd})") };
                    let first = crate::desk::first_error_lines(said, 1);
                    let first = if first.is_empty() { String::new() } else { format!(": {first}") };
                    self.finish_ask(id, failed_step, &format!("It landed, but after landing \"{name}\"{cmd} {why}{first}"), said);
                }
            }
        }
    }
}

/// When each Desk's batch of items waiting for its own steps after landing runs by itself (ms), keyed by Desk: its
/// first item waiting that a paused Desk doesn't hold, plus half an hour (#1326). The app's own installs are
/// install.rs `install_due`'s, never these.
pub(crate) fn steps_due(st: &Store) -> serde_json::Map<String, serde_json::Value> {
    let mut due = serde_json::Map::new();
    let queued = st.desk.items.iter().filter(|i| i.state == "finishing" && i.finish.as_ref().is_some_and(|f| f.steps_wait && f.step == "queued"));
    for it in queued.filter(|i| !crate::desk::hub::away::pause::landing_held(i)) {
        let Some(f) = it.finish.as_ref() else { continue };
        let at = f.at + crate::desk::hub::landing::finish::INSTALL_EVERY_MS;
        if due.get(&it.project).and_then(|v| v.as_u64()).is_none_or(|d| at < d) {
            due.insert(it.project.clone(), at.into());
        }
    }
    due
}

/// `steps` run in order in `folder` on `machine`, the first that fails stopping the rest.
fn run_there(machine: &str, folder: &str, steps: &[String]) -> Result<Ran, String> {
    let said = crate::desk::hub::landing::lands_on::run_at(machine, &there_script(folder, steps), THERE_LIMIT).map_err(|e| format!("{} didn't answer ({e})", crate::machines::display_name(machine)))?;
    Ok(read_there(&said, steps))
}

/// The script that runs `steps` in `folder` on a machine: "done" once all passed; "after", the failed step and the
/// end of what it said; "error" and why when the folder isn't there.
pub(crate) fn there_script(folder: &str, steps: &[String]) -> String {
    let q = crate::safe_git::sh_quote;
    let d = crate::machines::remote_dir(folder);
    let run: String = steps
        .iter()
        .map(|s| format!("if ! (sh -c {c}) >\"$log\" 2>&1 </dev/null; then echo after; echo {n}; tail -n 15 \"$log\"; exit 0; fi\n", c = q(crate::desk::lands::step_run(s)), n = q(crate::desk::lands::step_name(s))))
        .collect();
    format!("cd {d} 2>/dev/null || {{ echo error; echo \"the project's folder isn't there\"; exit 0; }}\nlog=$(mktemp)\n{run}echo done\nexit 0")
}

/// What `there_script` said.
fn read_there(said: &str, steps: &[String]) -> Ran {
    let lines: Vec<&str> = said.lines().map(str::trim_end).collect();
    let at = lines.iter().position(|l| matches!(l.trim(), "done" | "after" | "error"));
    match at.map(|k| (lines[k].trim(), k)) {
        Some(("done", _)) => Ran::Passed,
        Some(("after", k)) => {
            let name = lines.get(k + 1).unwrap_or(&"").trim().to_string();
            let cmd = steps.iter().find(|s| crate::desk::lands::step_name(s) == name).map(|s| crate::desk::lands::step_run(s).to_string()).unwrap_or_default();
            let said = lines[(k + 2).min(lines.len())..].join("\n");
            Ran::Failed { name, cmd, why: "failed".into(), said }
        }
        Some((_, k)) => Ran::Failed { name: String::new(), cmd: String::new(), why: lines.get(k + 1).unwrap_or(&"didn't run").trim().to_string(), said: String::new() },
        None => Ran::Failed { name: String::new(), cmd: String::new(), why: "said nothing".into(), said: said.to_string() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_there_says_done_or_which_step_failed() {
        let steps = vec!["[Build] true".to_string(), "[Deploy] echo nope; exit 3".to_string()];
        let s = there_script("/srv/app", &steps);
        assert!(s.contains("echo done") && s.contains("'Deploy'"), "{s}");
        assert!(matches!(read_there("done\n", &steps), Ran::Passed));
        match read_there("after\nDeploy\nnope\n", &steps) {
            Ran::Failed { name, cmd, said, .. } => assert_eq!((name.as_str(), cmd.as_str(), said.as_str()), ("Deploy", "echo nope; exit 3", "nope")),
            Ran::Passed => panic!("failed"),
        }
    }
}
