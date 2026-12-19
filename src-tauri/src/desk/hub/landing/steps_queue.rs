//! The one runner for what runs after landing in a batch, on every Desk (#1264, #1326; #1337, step 3 of
//! docs/reviews/desk-settings-review.md). An item on main waits in its Desk's batch ("queued") when:
//! - its Desk's own steps after landing are "Together, in a batch" (desk/lands.rs `after_when`; `Finish::steps_wait`);
//! - or its work updates the app you're running: the app's build, install and restart (desk/lands.rs `APP_STEPS`),
//!   after-steps only the app's own source may have, always run in the batch, after any of its own.
//!
//! One timer (`steps_due`): a Desk's batch runs its own wait after its first item waited (Install after in How work
//! lands, desk/lands_wait.rs, #1550; 5 minutes unless changed). One Install now
//! (`Hub::desk_batch_now`): on the Desk's group, on one of its items, or the lead's INSTALL: main, it runs now. One
//! tick (`Hub::steps_tick`) starts what's due. The Desk's own steps run once for every item waiting, in the project's
//! main folder: here, or on the machine the Desk lands on (#1020), over Cue's link; one that fails stops them all on a
//! question, as a step after landing does. Then each item whose work isn't in the running app yet goes on to the
//! app's steps in the same batch (`app_steps_start`): the installer (desk/hub/landing/install.rs) builds the commit
//! picked (install_pick.rs) from a clean copy, puts it in place of the running app and starts it, putting the old one
//! back when the new one doesn't start. The rest go to check.

use crate::desk::hub::landing::finish::Claim;
use crate::desk::hub::landing::install::installing;
use crate::desk::hub::prelude::*;
use crate::desk::DeskItem;

/// What an item you said Install now on says while another install is under way (#641).
pub(crate) const AFTER_THIS_INSTALL: &str = "starts the moment the install under way ends";

/// Whether finishing item `i` waits in its Desk's batch for the app's own steps (not its Desk's own: `steps_wait`).
fn app_waits(i: &DeskItem) -> bool {
    i.state == "finishing" && i.finish.as_ref().is_some_and(|f| f.step == "queued" && !f.steps_wait)
}

/// How long the steps may run on another machine before Cue stops waiting.
const THERE_LIMIT: std::time::Duration = std::time::Duration::from_secs(45 * 60);

/// How long an item marked running may go before a step of it is seen to run (`now_line::live`): its run is about to
/// start then. Past it with none running (Cue restarted mid-run, #1580), its run was lost.
const RUN_START_MS: u64 = 60_000;

/// Whether finishing item `i`, marked running its Desk's own steps after landing, has no run of them going (#1580):
/// Cue restarted mid-run, or before the run began. Such an item waits again, and the lead's RUN AGAIN or CLOSE takes it.
pub(crate) fn run_lost(i: &DeskItem, now: u64) -> bool {
    i.state == "finishing"
        && i.finish.as_ref().is_some_and(|f| f.steps_wait && f.step == "installing" && now.saturating_sub(f.at.max(f.moved)) > RUN_START_MS)
        && !crate::desk::hub::landing::now_line::live(&i.project, &i.id)
}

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
        // Only documents landed (#1395, documents.rs): nothing its steps build, install or publish changed. None wait.
        if !self.item_landing(id, project, top, way).queues_steps() || self.landed_only_documents(id, top) {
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
        // The batch runs by itself its Desk's wait after its first item waited (#1326, #1550); the tick looks too.
        self.batch_nudge(id);
        true
    }

    /// The tick looked again once item `id`'s Desk's batch wait is up (desk/lands_wait.rs, #1550); the minute's tick
    /// looks too.
    pub(crate) fn batch_nudge(&self, id: &str) {
        let desk = self.read(|st| st.desk.item(id).map(|i| i.project.clone())).unwrap_or_default();
        self.later(crate::desk::lands::wait::wait_ms(&desk), |h| h.desk_finish_tick());
    }

    /// Desk `desk`'s batch run now: Install now (`said`), or its wait up (Cue's tick). Its items waiting for its
    /// own steps after landing run them; its items waiting for the app's steps go into an install. None: nothing of
    /// the Desk waits. Ok says what started, Err why not.
    pub(crate) fn desk_batch_now(&self, desk: &str, said: bool) -> Option<Result<String, String>> {
        let own = self.desk_steps_now(desk, said);
        let app = self.desk_app_now(desk, said);
        match (own, app) {
            (None, None) => None,
            (Some(r), None) | (None, Some(r)) => Some(r),
            (Some(Ok(a)), Some(Ok(b))) => Some(Ok(format!("{a} {b}").trim().to_string())),
            (Some(Ok(a)), Some(Err(b))) | (Some(Err(b)), Some(Ok(a))) => Some(Ok(format!("{a} {b}").trim().to_string())),
            (Some(Err(a)), Some(Err(b))) => Some(Err(format!("{a} {b}"))),
        }
    }

    /// Desk `desk`'s items waiting for the app's build, install and restart (`app_waits`) into an install: with
    /// `said` (Install now) at once, at the tip, sessions mid-turn or not; else as `app_steps_start` lets it. None:
    /// none of the Desk's waits so.
    fn desk_app_now(&self, desk: &str, said: bool) -> Option<Result<String, String>> {
        let waiting: Vec<DeskItem> = self.read(|st| st.desk.items.iter().filter(|i| i.project == desk && app_waits(i)).cloned().collect());
        if waiting.is_empty() {
            return None;
        }
        let ready: Vec<String> = waiting.iter().filter(|i| !crate::desk::hub::away::pause::landing_held(i)).map(|i| i.id.clone()).collect();
        if ready.is_empty() {
            return Some(Err("Its Desk is paused: it installs once you resume.".into()));
        }
        let now = now_ms();
        if said {
            return Some(self.lead_install_queued(&ready, now));
        }
        self.app_steps_start(Some(desk), now);
        Some(Ok(String::new()))
    }

    /// Desk `desk`'s items waiting for its own steps after landing: they run now, once for all of them (`said`: you
    /// said Install now). None: none waits so. Ok says what started, Err why not.
    pub(crate) fn desk_steps_now(&self, desk: &str, said: bool) -> Option<Result<String, String>> {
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
        // When the batch began waiting: what an item going on to the app's steps keeps, so it's due at once.
        let since = waiting.iter().filter(|i| ready.contains(&i.id)).filter_map(|i| i.finish.as_ref()).filter(|f| f.step == "queued").map(|f| f.at).min().unwrap_or(now);
        for id in &ready {
            self.finish_set(id, |i| {
                if let Some(f) = i.finish.as_mut() {
                    (f.step, f.at, f.now, f.wait) = ("installing".into(), now, true, String::new());
                }
            });
        }
        let ids = ready.iter().map(|id| format!("#{id}")).collect::<Vec<_>>().join(", ");
        let desk_s = desk.to_string();
        self.later(0, move |h| h.steps_run(&desk_s, &ready, (said, since)));
        Some(Ok(format!("Running the steps after landing now for {ids}: the Desk shows them.")))
    }

    /// Cue's tick: items whose run was lost (Cue quit while it ran) back under Waiting to install, saying so; then each
    /// Desk's batch that's due run: its own steps, and the app's.
    pub(crate) fn steps_tick(&self) {
        let now = now_ms();
        let lost: Vec<String> = self.read(|st| st.desk.items.iter().filter(|i| run_lost(i, now)).map(|i| i.id.clone()).collect());
        for id in lost {
            self.finish_fin(&id, |f| (f.step, f.now, f.wait) = ("queued".into(), false, String::new()));
        }
        // A batch whose wait is up runs now, once for every item waiting on its Desk (#1326), or one you said
        // Install now on while another install was under way. Its own steps: only a run going holds them. One told to
        // try again (its folder busy) is tried here too (#1580): its own retry is in memory only, lost if Cue restarts.
        // The app's: app_steps_start waits for an install under way to end.
        let due: Vec<(String, bool)> = self.read(|st| {
            let busy = |d: &str| st.desk.items.iter().any(|i| i.project == d && i.state == "finishing" && i.finish.as_ref().is_some_and(|f| f.steps_wait && f.step == "installing"));
            let said = |d: &str| st.desk.items.iter().any(|i| i.project == d && app_waits(i) && i.finish.as_ref().is_some_and(|f| f.now) && !crate::desk::hub::away::pause::landing_held(i));
            steps_due(st).into_iter().filter(|(d, at)| at.as_u64().is_some_and(|at| at <= now) || said(d)).map(|(d, _)| (d.clone(), busy(&d))).collect()
        });
        for (desk, busy) in due {
            if !busy {
                drop(self.desk_steps_now(&desk, false));
            }
            drop(self.desk_app_now(&desk, false));
        }
    }

    /// The run itself: items `ids` of Desk `desk` (marked running), grouped by their folder and the steps each item's
    /// answer at its DONE says (#1333; else its way's, as set now), each group's steps run once, here or on the
    /// machine the Desk lands on. `batch`: whether you said Install now, and when the batch began waiting.
    fn steps_run(&self, desk: &str, ids: &[String], batch: (bool, u64)) {
        let items: Vec<DeskItem> = self.read(|st| ids.iter().filter_map(|id| st.desk.item(id)).filter(|i| i.finish.as_ref().is_some_and(|f| f.steps_wait && f.step == "installing")).cloned().collect());
        let mut groups: Vec<((String, String, String, Vec<String>), Vec<String>)> = vec![];
        for it in &items {
            let repo = it.finish.as_ref().map(|f| f.repo.clone()).unwrap_or_default();
            let steps = self.item_landing(&it.id, desk, &repo, &it.way).plain_after();
            // Landed on another machine: the one its answer names (#1334).
            let machine = if repo.is_empty() { self.item_machine(&it.id, desk) } else { String::new() };
            // On its Desk's own branch (#1746): run on that branch.
            let line = it.finish.as_ref().map(|f| f.line.clone()).unwrap_or_default();
            let key = (repo, machine, line, steps);
            match groups.iter_mut().find(|(k, _)| *k == key) {
                Some((_, g)) => g.push(it.id.clone()),
                None => groups.push((key, vec![it.id.clone()])),
            }
        }
        for ((repo, machine, line, steps), group) in groups {
            self.steps_run_group(desk, (&repo, &machine, &line), &steps, &group, batch);
        }
    }

    /// One group's run of `steps`: in `repo` on this Mac, or ("" repo) in the project's folder on `machine`, the one
    /// its items landed on; on `line` (their Desk's own branch, #1746, "" for the main line) in a folder on it.
    fn steps_run_group(&self, desk: &str, (repo, machine, line): (&str, &str, &str), steps: &[String], ids: &[String], batch: (bool, u64)) {
        let first = steps.first().map(String::as_str).unwrap_or("");
        if repo.is_empty() {
            // Seen running while it does (#1580): a run lost in a restart is told apart from one going there.
            let live: Vec<_> = ids.iter().map(|id| crate::desk::hub::landing::now_line::Steps::begin(self, desk, id, "after", first)).collect();
            let ran = match self.landing_place_on(desk, machine) {
                Ok(p) if !p.machine.is_empty() => run_there(&p.machine, &p.folder, line, steps),
                Ok(_) => Err("Cue can't tell which folder its steps run in".to_string()),
                Err(e) => Err(e),
            };
            drop(live);
            return match ran {
                Ok(r) => self.steps_ran(desk, ids, steps, r, ("after", batch)),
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
        let live: Vec<_> = ids.iter().map(|id| crate::desk::hub::landing::now_line::Steps::begin(self, desk, id, "after", first)).collect();
        let caps = crate::desk::lands::caps_for(desk);
        let ran = crate::desk::hub::landing::line_folder::run_steps_on(repo, line, steps, &|s| live.iter().for_each(|l| l.at(s)));
        drop((caps, live));
        let r = match ran {
            Ok(()) => Ran::Passed,
            Err(e) => Ran::Failed { name: e.step, cmd: e.cmd, why: e.why, said: e.said },
        };
        self.steps_ran(desk, ids, steps, r, ("after_failed", batch));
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
        self.later(60_000, move |h| drop(h.desk_steps_now(&desk, false)));
    }

    /// What the run of `steps` came to (`r`) on Desk `desk`'s items `ids`: once all passed, each on to the app's steps
    /// in the same batch when its work isn't in the running app (`batch`: Install now said, and when the batch began
    /// waiting), else to check; else each stopped on the failed step (`failed_step`: "after_failed" here, where Run
    /// again carries on from main; "after" on another machine).
    fn steps_ran(&self, desk: &str, ids: &[String], steps: &[String], r: Ran, (failed_step, batch): (&str, (bool, u64))) {
        let mut to_app = false;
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
                Ran::Passed => to_app |= self.batch_own_passed(id, batch),
                Ran::Failed { name, why, .. } if name.is_empty() => self.finish_ask(id, failed_step, &format!("It's on main, but its steps after landing didn't run: {why}"), ""),
                Ran::Failed { name, cmd, why, said } => {
                    let cmd = if cmd.is_empty() || cmd == name { String::new() } else { format!(" ({cmd})") };
                    let first = crate::desk::first_error_lines(said, 1);
                    let first = if first.is_empty() { String::new() } else { format!(": {first}") };
                    self.after_steps_failed(id, failed_step, &format!("It landed, but after landing \"{name}\"{cmd} {why}{first}"), said);
                }
            }
        }
        // The same batch goes on: the app's build, install and restart.
        if to_app {
            let (desk, said) = (desk.to_string(), batch.0);
            self.later(0, move |h| drop(h.desk_app_now(&desk, said)));
        }
    }

    /// Item `id`'s own steps after landing passed in its Desk's batch (`batch`: Install now said, and when the batch
    /// began waiting): on to the app's build, install and restart in that batch when its work goes into the app and
    /// the running app doesn't have it (true then); else to check, or served in place as any item on main is.
    fn batch_own_passed(&self, id: &str, (said, since): (bool, u64)) -> bool {
        self.finish_fin(id, |f| f.steps_wait = false);
        let Some(it) = self.read(|st| st.desk.item(id).cloned()) else { return false };
        let Some(f) = it.finish.clone() else { return false };
        let project = crate::desk::hub::landing::other_repo::lands_project(&it).to_string();
        let cue = !f.repo.is_empty() && crate::desk::hub::lead::checks::builds_this_cue(&f.repo) && self.item_updates_app(id, &project, &it.way);
        if cue && self.finish_in_place(id, &f.repo, &f.commit, true) {
            return false;
        }
        if !self.app_lacks(id) {
            // Its steps passed: pushed now when its project pushes once they pass (#1457).
            self.push_once_passed(id, &project, &it.way, &f.repo);
            self.finish_checked(id);
            return false;
        }
        let held = crate::desk::hub::landing::install_pick::held_wait(&f.repo, now_ms());
        self.finish_fin(id, |f| (f.step, f.at, f.wait, f.wait_from, f.question, f.tag, f.now) = ("queued".into(), since, held, 0, String::new(), String::new(), said));
        true
    }

    /// The next install of the app, for the items waiting for its build, install and restart (`app_waits`): Desk
    /// `desk`'s batch (any Desk's with None: Install now), started by `desk_batch_now` once it's due. Never while an
    /// install runs (one you said Install now on starts the moment it ends: Cue's tick), nor, unless you said Install
    /// now, while a session that ends with Cue is mid-turn (the tick tries again).
    pub(crate) fn app_steps_start(&self, desk: Option<&str>, now: u64) {
        // Install now and Cue's tick both start installs: one at a time.
        let Some(_claim) = Claim::take(self, "install") else { return };
        let running = self.installer().status().is_some_and(|s| installing(&s.step)) || self.read(|st| st.desk.items.iter().any(|i| i.state == "finishing" && i.finish.as_ref().is_some_and(|f| installing(&f.step) && !f.steps_wait)));
        if running {
            return;
        }
        // A paused Desk's (#969) wait for its Resume.
        let queued: Vec<DeskItem> = self.read(|st| st.desk.items.iter().filter(|i| app_waits(i) && !crate::desk::hub::away::pause::landing_held(i)).cloned().collect());
        // Held on a failed full run no longer: they say so (#1158).
        let held: std::collections::BTreeSet<String> = queued.iter().filter_map(|i| i.finish.as_ref()).filter(|f| f.wait == crate::desk::hub::landing::install_pick::HELD_WAIT).map(|f| f.repo.clone()).collect();
        for repo in held {
            self.held_lifted(&repo, now);
        }
        // What you said Install now on goes first: another repository's items waiting must not hold it back. Else the
        // Desk's whose batch is due.
        let said = queued.iter().filter_map(|i| i.finish.as_ref()).filter(|f| f.now).map(|f| f.repo.clone()).find(|r| !r.is_empty());
        let of_desk = queued.iter().filter(|i| desk.is_none_or(|d| i.project == d)).filter_map(|i| i.finish.as_ref()).map(|f| f.repo.clone()).find(|r| !r.is_empty());
        let Some(repo) = said.or(of_desk) else { return };
        // Every item waiting on that repository goes in it, whichever Desk it's on.
        let batch: Vec<&DeskItem> = queued.iter().filter(|i| i.finish.as_ref().is_some_and(|f| f.repo == repo)).collect();
        let now_said = batch.iter().any(|i| i.finish.as_ref().is_some_and(|f| f.now));
        if !now_said && self.ends_with_cue().iter().any(|e| e.mid_turn) {
            return;
        }
        self.install_start(&repo, &batch, now, now_said);
    }

    /// Install now's start for the app's steps: everything waiting goes into an install under way that has its
    /// commit, or into one started now; when one without it runs, each says it starts the moment that one ends.
    pub(crate) fn install_now_start(&self, now: u64) {
        let inst = self.installer();
        let status = inst.status();
        let ours = self.read(|st| st.desk.items.iter().any(|i| i.state == "finishing" && i.finish.as_ref().is_some_and(|f| installing(&f.step) && !f.steps_wait)));
        let running = status.as_ref().is_some_and(|s| installing(&s.step));
        if !running && !ours {
            self.app_steps_start(None, now);
            return;
        }
        let queued: Vec<DeskItem> = self.read(|st| st.desk.items.iter().filter(|i| app_waits(i)).cloned().collect());
        for it in queued.into_iter().filter(|i| !crate::desk::hub::away::pause::landing_held(i)) {
            let Some(f) = it.finish.as_ref() else { continue };
            if running && self.finish_join(&it.id, f, status.as_ref(), now) {
                continue;
            }
            self.finish_set(&it.id, |i| {
                if let Some(f) = i.finish.as_mut() {
                    f.wait = AFTER_THIS_INSTALL.into();
                }
            });
        }
    }

    /// Install now on item `id`, waiting in its Desk's batch: the batch runs now, for every item waiting with it.
    pub(crate) fn desk_install_now(&self, id: &str) -> Result<DeskItem, String> {
        let it = self.read(|st| st.desk.item(id).cloned()).ok_or("no such item")?;
        if !(it.state == "finishing" && it.finish.as_ref().is_some_and(|f| f.step == "queued")) {
            return Err("It isn't waiting for an install".into());
        }
        if crate::desk::hub::away::pause::landing_held(&it) {
            return Err("Its Desk is paused: it installs once you resume".into());
        }
        let own = it.finish.as_ref().is_some_and(|f| f.steps_wait);
        match self.desk_batch_now(&it.project, true) {
            // Its own steps couldn't start: it says why. The app's install that couldn't start this moment goes with
            // the next, the item showing it (#641).
            Some(Err(e)) if own => return Err(e),
            None => return Err("It isn't waiting for an install".into()),
            _ => {}
        }
        self.item_shown(id).ok_or_else(|| "no such item".into())
    }

    /// The lead's RUN AGAIN: #id (or INSTALL: #id) on Desk `desk`'s item `id`, stuck after landing (#1580): one stopped
    /// on a question runs again from there, as your Run again does; one waiting to install runs now, as Install now
    /// does; one marked running its steps after landing with no run going (Cue restarted) waits again and runs now.
    /// What the lead is told: Ok when it started, Err why not.
    pub(crate) fn desk_run_again(&self, desk: &str, id: &str) -> Result<String, String> {
        let it = self.read(|st| st.desk.item(id).filter(|i| i.project == desk).cloned()).ok_or(format!("This Desk has no item #{id}."))?;
        let Some(f) = it.finish.clone().filter(|_| it.state == "finishing") else {
            return Err(format!("#{id} isn't finishing: nothing of its landing to run again."));
        };
        let what = if f.steps_wait { "steps after landing" } else { "install" };
        if !f.question.is_empty() {
            let again = self.desk_rerun_landing(id)?;
            // Back in its Desk's batch: run now, not after the batch's wait.
            if again.finish.as_ref().is_some_and(|f| f.step == "queued") {
                self.desk_install_now(id)?;
            }
            return Ok(format!("Running #{id} again from where it stopped: the Desk shows it."));
        }
        if f.steps_wait && f.step == "installing" {
            if !run_lost(&it, now_ms()) {
                return Err(format!("#{id}'s steps after landing are running now: the Desk shows them. Nothing else started."));
            }
            self.finish_fin(id, |f| (f.step, f.now, f.wait) = ("queued".into(), false, String::new()));
        } else if f.step != "queued" {
            let busy = self.read(|st| crate::desk::hub::landing::finish::under_way(st, id)).unwrap_or_else(|| "is finishing".into());
            return Err(format!("#{id} {busy}: nothing to run again yet."));
        }
        self.desk_install_now(id).map(|_| format!("Running #{id}'s {what} now: the Desk shows it."))
    }
}

/// The one timer: when each Desk's batch runs by itself (ms), keyed by Desk: its first item waiting in it (for its own
/// steps after landing or for the app's) that a paused Desk doesn't hold, plus the Desk's own wait (#1326, #1337;
/// #1550: Install after in How work lands, 5 minutes unless changed). It's when the wait is up: an install under way,
/// or a session mid-turn, can still hold the app's steps past then.
pub(crate) fn steps_due(st: &Store) -> serde_json::Map<String, serde_json::Value> {
    let mut due = serde_json::Map::new();
    let queued = st.desk.items.iter().filter(|i| i.state == "finishing" && i.finish.as_ref().is_some_and(|f| f.step == "queued"));
    for it in queued.filter(|i| !crate::desk::hub::away::pause::landing_held(i)) {
        let Some(f) = it.finish.as_ref() else { continue };
        let at = f.at + crate::desk::lands::wait::wait_ms(&it.project);
        if due.get(&it.project).and_then(|v| v.as_u64()).is_none_or(|d| at < d) {
            due.insert(it.project.clone(), at.into());
        }
    }
    due
}

/// When each repository's next install of the app is due (ms), for the window: the batch time (`steps_due`) of the
/// soonest Desk with an item waiting on it for the app's steps. A repository with nothing waiting isn't in it.
pub(crate) fn install_due(st: &Store) -> serde_json::Map<String, serde_json::Value> {
    let desks = steps_due(st);
    let mut due = serde_json::Map::new();
    for it in st.desk.items.iter().filter(|i| app_waits(i) && !crate::desk::hub::away::pause::landing_held(i)) {
        let (Some(f), Some(at)) = (it.finish.as_ref(), desks.get(&it.project).and_then(|v| v.as_u64())) else { continue };
        if due.get(&f.repo).and_then(|v| v.as_u64()).is_none_or(|d| at < d) {
            due.insert(f.repo.clone(), at.into());
        }
    }
    due
}

/// When the next install of the app is due (ms), the soonest of `install_due`'s; 0 when none waits.
pub(crate) fn install_at(st: &Store) -> u64 {
    install_due(st).values().filter_map(|v| v.as_u64()).min().unwrap_or(0)
}

/// `steps` run in order in `folder` on `machine` (on `line`, #1746), the first that fails stopping the rest.
fn run_there(machine: &str, folder: &str, line: &str, steps: &[String]) -> Result<Ran, String> {
    let said = crate::desk::hub::landing::lands_on::run_at(machine, &there_script(folder, line, steps), THERE_LIMIT).map_err(|e| format!("{} didn't answer ({e})", crate::machines::display_name(machine)))?;
    Ok(read_there(&said, steps))
}

/// The script that runs `steps` in `folder` on a machine, on branch `line` when it's one (#1746, line_folder.rs):
/// "done" once all passed; "after", the failed step and the end of what it said; "error" and why when the folder
/// isn't there.
pub(crate) fn there_script(folder: &str, line: &str, steps: &[String]) -> String {
    let q = crate::safe_git::sh_quote;
    let d = crate::machines::remote_dir(folder);
    let run: String = steps
        .iter()
        .map(|s| format!("if ! (sh -c {c}) >\"$log\" 2>&1 </dev/null; then echo after; echo {n}; tail -n 15 \"$log\"; exit 0; fi\n", c = q(crate::desk::lands::step_run(s)), n = q(crate::desk::lands::step_name(s))))
        .collect();
    let on = crate::desk::hub::landing::line_folder::there_cd(line);
    format!("cd {d} 2>/dev/null || {{ echo error; echo \"the project's folder isn't there\"; exit 0; }}\n{on}log=$(mktemp)\n{run}echo done\nexit 0")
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
        let s = there_script("/srv/app", "", &steps);
        assert!(s.contains("echo done") && s.contains("'Deploy'"), "{s}");
        assert!(matches!(read_there("done\n", &steps), Ran::Passed));
        match read_there("after\nDeploy\nnope\n", &steps) {
            Ran::Failed { name, cmd, said, .. } => assert_eq!((name.as_str(), cmd.as_str(), said.as_str()), ("Deploy", "echo nope; exit 3", "nope")),
            Ran::Passed => panic!("failed"),
        }
    }
}
