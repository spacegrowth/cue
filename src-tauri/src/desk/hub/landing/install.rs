//! A finishing item's install (split from desk/hub/landing/finish.rs): the app's installer, the tick that follows installs and
//! starts the next once it's due, Install now, a stopped install sent back to its holder, and Run again.

use crate::desk::hub::landing::finish::*;
use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, Finish, InstallStatus, Installer};

/// How much of an install's log an item keeps (lines, from its end).
const LOG_LINES: usize = 40;

/// Cue's code check as a step of a landing's check, as scripts/full-run.sh runs it.
pub(crate) const CODE_CHECK: &str = "[Code check] cd src-tauri && cargo run -q -p xtask -- check";

/// The app's own installer: self_install.rs.
struct AppInstaller;

impl Installer for AppInstaller {
    fn has(&self, repo: &str, commit: &str) -> bool {
        crate::install::self_install::has(repo, commit)
    }

    fn start(&self, repo: &str, commit: &str, tag: &str) -> Result<(), String> {
        crate::install::self_install::start(repo, commit, tag)
    }

    fn status(&self) -> Option<InstallStatus> {
        crate::install::self_install::status().map(|s| InstallStatus { tag: s.tag, commit: s.commit, step: s.step, log: s.log, at: s.at })
    }

    fn contains(&self, repo: &str, commit: &str, of: &str) -> bool {
        crate::install::self_install::is_ancestor(repo, commit, of)
    }

    fn log(&self) -> String {
        crate::install::self_install::log_end()
    }

    fn has_addon(&self, repo: &str, commit: &str) -> bool {
        crate::install::self_install::has_addon(repo, commit)
    }

    /// Cue's own source: its Rust compiled (`cargo check`, tests too) in a clean copy of the commit, the build folder
    /// shared with the other copies. Others: None (their build steps, if any, run from partial_build.rs).
    fn builds(&self, repo: &str, commit: &str) -> Option<Result<(), String>> {
        let steps = [crate::desk::hub::landing::partial_build::cue_build(repo)];
        (crate::desk::hub::lead::checks::builds_this_cue(repo) && crate::desk::hub::landing::partial_build::cue_buildable(repo)).then(|| crate::desk::hub::landing::tree_files::check_steps_on(repo, commit, &steps, &|_| {}).map_err(|e| format!("{}\n{}", e.why, e.said).trim().to_string()))
    }

    /// Cue's own source (#1380): its Rust built and its code check (the code inventory, the size limits, the rules
    /// scripts/full-run.sh's "code check" step runs), so a landing never leaves main unbuilt or failing that check.
    fn quick(&self, repo: &str) -> Vec<String> {
        if !(crate::desk::hub::lead::checks::builds_this_cue(repo) && crate::desk::hub::landing::partial_build::cue_buildable(repo)) {
            return Vec::new();
        }
        // Named apart from a project step called "Build": a step that passed on this tree isn't run again (#1127).
        vec![crate::desk::hub::landing::partial_build::cue_build(repo).replacen("[Build]", "[Build check]", 1), CODE_CHECK.to_string()]
    }

    /// Cue's own repository is checked before a landing (the step 1 check, docs/desk-landing-design.md part 7): its
    /// window loaded from a clean copy of the commit, failing on a name missing or declared twice. Others have none.
    fn check(&self, repo: &str, commit: &str) -> Option<Result<(), String>> {
        crate::desk::hub::lead::checks::builds_this_cue(repo).then(|| crate::install::live_ui::check(repo, commit))
    }
}

/// Notes which Cue is running, once, as the hub starts (the app's only: a test's hub has its own installer).
pub(crate) fn note_running() {
    #[cfg(not(test))]
    crate::install::self_install::note_running();
}

/// Whether an item at `step` is in an install (begun, not yet seen to have landed).
pub(crate) fn installing(step: &str) -> bool {
    matches!(step, "building" | "installing" | "starting")
}

/// A finishing step stopped on its install: the build failed, or the new Cue didn't start.
pub(crate) fn stopped_install(step: &str) -> bool {
    matches!(step, "failed" | "rolled_back")
}

/// The last `LOG_LINES` lines of `log`.
pub(crate) fn tail(log: &str) -> String {
    let lines: Vec<&str> = log.trim_end().lines().collect();
    lines[lines.len().saturating_sub(LOG_LINES)..].join("\n")
}


impl Hub {
    /// Run the landing again on item `id`, stopped on a question while finishing: a plain retry, offered only when
    /// Cue can name nothing in its way (#250; what it can name has its own offer, desk/hub/core/waits.rs): an install that
    /// failed is queued again; anything else is committed again, what an earlier round made kept.
    pub(crate) fn desk_rerun_landing(&self, id: &str) -> Result<DeskItem, String> {
        let at = self.read(|st| st.desk.item(id).map(|i| i.finish.clone().filter(|_| i.state == "finishing"))).ok_or("no such item")?;
        // In review: its pull request is open, so nothing is pushed or opened again; it lands once that's merged.
        if at.as_ref().is_some_and(|f| f.step == "review") {
            return Err("Its pull request is open for review: it lands once that's merged".into());
        }
        let at = at.filter(|f| !f.question.is_empty());
        let Some(fin) = at else { return Err("It isn't stopped on a question".into()) };
        let now = now_ms();
        let install = stopped_install(&fin.step) && !fin.repo.is_empty();
        // How it lands, worked out again (#1333): a retry is often after you changed the step that stopped it.
        self.landing_work_out(id);
        // Landed already and stopped after (its push or a step after landing, #1127): it carries on from there, its
        // commit not made again and the steps that passed not run again.
        if !install && !fin.repo.is_empty() && fin.step == "after_failed" {
            let repo = fin.repo.clone();
            self.finish_set(id, |i| {
                i.updated = crate::desk::hub::core::desk::secs(now);
                if let Some(f) = i.finish.as_mut() {
                    (f.step, f.at, f.question, f.log, f.lead, f.wait) = ("landing".into(), now, String::new(), String::new(), false, String::new());
                }
            });
            if let Some(_claim) = Claim::take(self, id) {
                self.finish_after(id, &[repo]);
            }
            return self.item_shown(id).ok_or_else(|| "no such item".into());
        }
        let ran = fin.ran.clone();
        self.finish_set(id, |i| {
            i.updated = crate::desk::hub::core::desk::secs(now);
            i.finish = Some(match install {
                true => Finish { step: "queued".into(), at: now, ..begun(now, Some(&fin)) },
                // A failed check retried: back in the landing line in its place.
                false if i.tree.is_some() && fin.step == "check_failed" => Finish { step: "line".into(), at: fin.at, ..begun(now, Some(&fin)) },
                // Its branch not pushed or its pull request not opened: back in the line, its check kept; a pull
                // request closed unmerged: opened again from its copy as it is.
                false if i.tree.is_some() && fin.step == "pr_failed" => Finish { step: "line".into(), at: fin.at, checked: fin.checked.clone(), unchecked: fin.unchecked, ..begun(now, Some(&fin)) },
                false if i.tree.is_some() && fin.step == "pr_closed" => Finish { step: "line".into(), at: fin.at, ..begun(now, Some(&fin)) },
                false => begun(now, Some(&fin)),
            });
            // What ran this round is kept (#1127): what passed isn't run again.
            if let Some(f) = i.finish.as_mut() {
                f.ran = ran;
            }
        });
        if install {
            self.desk_finish_tick();
        } else {
            self.desk_finish_commit(id);
        }
        let it = self.item_shown(id);
        it.ok_or_else(|| "no such item".into())
    }
}

impl Hub {
    /// To review without landing again (#1127): item `id`, stopped after its work landed on main (a step after
    /// landing, its push or its install failed), goes to you to check as it is; nothing is committed or run again.
    pub(crate) fn desk_to_review(&self, id: &str) -> Result<DeskItem, String> {
        let fin = self.read(|st| st.desk.item(id).map(|i| i.finish.clone().filter(|_| i.state == "finishing"))).ok_or("no such item")?;
        let Some(fin) = fin.filter(|f| !f.question.is_empty()) else { return Err("It isn't stopped on a question".into()) };
        // On main: its commit step passed, or it stopped after it (a step after landing, its install).
        if !(fin.landed() || fin.step == "after_failed" || (stopped_install(&fin.step) && !fin.commit.is_empty())) {
            return Err("Its work isn't on main yet: run the landing again or send it back".into());
        }
        // Your word: to check as it is, though its install failed.
        self.finish_to_check(id);
        self.item_shown(id).ok_or_else(|| "no such item".into())
    }
}

/// When the next install is due (ms), the soonest of `install_due`'s; 0 when none waits.
pub(crate) fn install_at(st: &Store) -> u64 {
    install_due(st).values().filter_map(|v| v.as_u64()).min().unwrap_or(0)
}

/// When each repository's next install is due (ms), as finish_install_due batches them (#999): the first item waiting
/// in it that a paused Desk doesn't hold, plus half an hour. A repository with nothing waiting isn't in it.
/// It's when the half hour is up: tests, a session mid-turn or another install can still hold it past then.
pub(crate) fn install_due(st: &Store) -> serde_json::Map<String, serde_json::Value> {
    let mut due = serde_json::Map::new();
    let queued = st.desk.items.iter().filter(|i| i.state == "finishing" && i.finish.as_ref().is_some_and(|f| f.step == "queued" && !f.steps_wait));
    for it in queued.filter(|i| !crate::desk::hub::away::pause::landing_held(i)) {
        let Some(f) = it.finish.as_ref() else { continue };
        let at = f.at + INSTALL_EVERY_MS;
        if due.get(&f.repo).and_then(|v| v.as_u64()).is_none_or(|d| at < d) {
            due.insert(f.repo.clone(), at.into());
        }
    }
    due
}

#[cfg(test)]
mod tests {
    use super::tail;

    #[test]
    fn a_logs_tail_keeps_its_last_lines() {
        let log: String = (1..=100).map(|n| format!("line {n}\n")).collect();
        let t = tail(&log);
        assert_eq!((t.lines().count(), t.lines().next(), t.lines().last()), (40, Some("line 61"), Some("line 100")));
        assert_eq!(tail("one\ntwo\n"), "one\ntwo");
    }
}

impl Hub {
    /// The installer this hub's Desk uses.
    pub(crate) fn installer(&self) -> std::sync::Arc<dyn Installer> {
        self.read(|st| st.desk.installer.0.clone()).unwrap_or_else(|| std::sync::Arc::new(AppInstaller))
    }

    /// Another installer in place of the app's own (a test's).
    #[cfg(test)]
    pub(crate) fn desk_set_installer(&self, i: std::sync::Arc<dyn Installer>) {
        self.write(|st| st.desk.installer.0 = Some(i));
    }

    /// The finishing items' tick: each taken a step on, from its commit to its install.
    pub(crate) fn finish_tick(&self) {
        // An older Cue's commit wait (gone): committed as any item said DONE.
        let old: Vec<String> = self.read(|st| st.desk.items.iter().filter(|i| i.state == "finishing" && i.finish.as_ref().is_some_and(|f| f.step == "commit_wait")).map(|i| i.id.clone()).collect());
        for id in old {
            self.finish_fin(&id, |f| (f.step, f.wait) = ("commit".into(), String::new()));
        }
        self.desk_remote_quiet();
        // A run of a Desk's own steps after landing lost to a restart (#1264): waiting again.
        self.steps_tick();
        let items: Vec<DeskItem> = self.read(|st| st.desk.items.iter().filter(|i| i.state == "finishing" && i.finish.is_some()).cloned().collect());
        if items.is_empty() {
            return;
        }
        self.finish_tick_steps(&items);
        self.finish_release_on_main();
        self.finish_tick_installs(&items);
    }

    /// Items queued after one whose commit is on main start now where its Desk starts them once it lands (#1215):
    /// not after its install, which can be half an hour or more away.
    fn finish_release_on_main(&self) {
        let now = now_ms();
        let fx = self.write(|st| {
            let mut fx = crate::desk::hub::core::desk::Effects::default();
            let ready: Vec<String> = st.desk.items.iter().filter(|i| crate::desk::hub::turn::route::on_main(i)).map(|i| i.id.clone()).collect();
            for id in ready {
                if st.desk.items.iter().any(|w| w.after.as_deref() == Some(id.as_str()) && w.state == "queued") {
                    crate::desk::hub::turn::route::release_landed(st, &id, now, &mut fx);
                }
            }
            fx
        });
        // Each item let go is among `items`, with what started it.
        if !fx.items.is_empty() {
            self.desk_done(fx);
        }
    }

    /// The tick's finishing `items` before an install: committed (fetched first when on another machine), put on the
    /// landing line, or on their way once on main.
    fn finish_tick_steps(&self, items: &[DeskItem]) {
        let step = |i: &DeskItem| i.finish.as_ref().map(|f| f.step.clone()).unwrap_or_default();
        for it in items {
            match step(it).as_str() {
                // On another machine: fetched from there first (desk/hub/landing/remote_item.rs).
                "commit" if it.tree.is_none() || it.remote.is_some() => self.desk_finish_commit(&it.id),
                // In its own copy: the landing line takes it (below).
                "commit" | "line" | "checking" => {}
                // Waiting to be on main: on its way once it is (its main line as it is now).
                "landing" => drop(Claim::take(self, &it.id).map(|_claim| self.finish_after(&it.id, &[]))),
                _ => {}
            }
        }
        if items.iter().any(|i| i.tree.is_some() && (matches!(step(i).as_str(), "line" | "checking") || (step(i) == "commit" && i.remote.is_none()))) {
            self.desk_land_line();
        }
    }

    /// The tick's finishing `items` in an install: checked once the running Cue has their work, joined to one under
    /// way, followed while it builds; then main lines just installed are offered for a push, and the next is started
    /// when nothing builds.
    fn finish_tick_installs(&self, items: &[DeskItem]) {
        let inst = self.installer();
        let status = inst.status();
        let now = now_ms();
        let mut running = status.as_ref().is_some_and(|s| installing(&s.step));
        // Main lines an install just brought into the running Cue: offered for a push once (desk/hub/landing/push_main.rs).
        let mut installed: Vec<(String, String)> = vec![];
        for it in items {
            // Stopped on a failed install too: a later install (main fixed, another item's) brought its work into the
            // running Cue, so nothing of its is left to install (#343).
            // Waiting for its Desk's own steps after landing (#1264, steps_queue.rs): not the app's to install.
            let Some(f) = it.finish.as_ref().filter(|f| !f.steps_wait && (f.step == "queued" || installing(&f.step) || stopped_install(&f.step))) else { continue };
            if !f.commit.is_empty() && inst.has(&f.repo, &f.commit) && (f.addon.is_empty() || inst.has_addon(&f.addon_repo, &f.addon)) {
                self.finish_checked(&it.id);
                if !f.repo.is_empty() && !installed.iter().any(|(_, r)| *r == f.repo) {
                    installed.push((it.project.clone(), f.repo.clone()));
                }
                continue;
            }
            if stopped_install(&f.step) {
                continue;
            }
            if running && f.step == "queued" && self.finish_join(&it.id, f, status.as_ref(), now) {
                continue;
            }
            if !installing(&f.step) {
                continue;
            }
            self.finish_follow(it, f, status.as_ref(), running, now);
        }
        // Off this thread: the offer fetches (capped, up to a minute) before it counts.
        for (desk, repo) in installed {
            self.later(0, move |h| h.desk_push_offer(&desk, &repo));
        }
        // Still building one of ours (or anything): the next waits for it.
        running = running || self.read(|st| st.desk.items.iter().any(|i| i.state == "finishing" && i.finish.as_ref().is_some_and(|f| installing(&f.step) && !f.steps_wait)));
        if !running {
            self.finish_install_due(now);
        }
    }

    /// Item `it`, in an install (`f`): its step as the installer says it (`status`), stopping on a question when it
    /// failed; queued again when the installer has no word of it and nothing is `running`.
    fn finish_follow(&self, it: &DeskItem, f: &Finish, status: Option<&InstallStatus>, running: bool, now: u64) {
        match status.filter(|s| s.tag == f.tag) {
            Some(s) if s.step == "failed" && s.log.contains("refused: the window") => self.finish_failed(it, WINDOW_BROKEN, "failed", &s.log),
            Some(s) if s.step == "failed" => self.finish_failed(it, BUILD_FAILED, "failed", &s.log),
            Some(s) if s.step == "rolled_back" => self.finish_failed(it, ROLLED_BACK, "rolled_back", &s.log),
            // Installed, and this Cue doesn't have it yet: the new one is starting.
            Some(s) => {
                let to = if s.step == "installed" { "starting" } else { s.step.as_str() };
                if f.step != to {
                    let to = to.to_string();
                    self.finish_set(&it.id, |i| {
                        if let Some(f) = i.finish.as_mut() {
                            (f.step, f.at) = (to, now);
                        }
                    });
                }
            }
            // The installer has no word of its install (it was lost, or another began since): queued again.
            None if !running => {
                self.finish_set(&it.id, |i| {
                    if let Some(f) = i.finish.as_mut() {
                        (f.step, f.tag) = ("queued".into(), String::new());
                    }
                });
            }
            None => {}
        }
    }

    /// Item `id`, waiting (`f`) while the install `status` runs, goes with that install when its commit has the item's
    /// (the Desk's own, or one a session began): never waiting for it to end to start another. Whether it did.
    fn finish_join(&self, id: &str, f: &Finish, status: Option<&InstallStatus>, now: u64) -> bool {
        // Work on the add-on (#565): an install under way may have been built before it was merged; it waits for the next.
        let Some(s) = status.filter(|s| installing(&s.step) && !f.commit.is_empty() && f.addon.is_empty()) else { return false };
        if !self.installer().contains(&f.repo, &f.commit, &s.commit) {
            return false;
        }
        let tag = s.tag.clone();
        let to = s.step.clone();
        self.finish_set(id, |i| {
            if let Some(f) = i.finish.as_mut() {
                (f.step, f.at, f.tag, f.now, f.wait) = (to, now, tag, false, String::new());
            }
        });
        true
    }

    /// The next install, when items are queued and it's due: half an hour after the first of them, and with no
    /// session that ends with Cue mid-turn; at once when you said Install now.
    fn finish_install_due(&self, now: u64) {
        // Install now and Cue's tick both start installs: one at a time.
        let Some(_claim) = Claim::take(self, "install") else { return };
        // A paused Desk's (#969) wait for its Resume.
        let queued: Vec<DeskItem> = self.read(|st| st.desk.items.iter().filter(|i| i.state == "finishing" && i.finish.as_ref().is_some_and(|f| f.step == "queued" && !f.steps_wait) && !crate::desk::hub::away::pause::landing_held(i)).cloned().collect());
        // Held on a failed full run no longer: they say so (#1158).
        let held: std::collections::BTreeSet<String> = queued.iter().filter_map(|i| i.finish.as_ref()).filter(|f| f.wait == crate::desk::hub::landing::install_pick::HELD_WAIT).map(|f| f.repo.clone()).collect();
        for repo in held {
            self.held_lifted(&repo, now);
        }
        // What you said Install now on goes first: another repository's items waiting must not hold it back.
        let said = queued.iter().filter_map(|i| i.finish.as_ref()).filter(|f| f.now).map(|f| f.repo.clone()).find(|r| !r.is_empty());
        let Some(repo) = said.or_else(|| queued.iter().filter_map(|i| i.finish.as_ref()).map(|f| f.repo.clone()).find(|r| !r.is_empty())) else { return };
        let batch: Vec<&DeskItem> = queued.iter().filter(|i| i.finish.as_ref().is_some_and(|f| f.repo == repo)).collect();
        let fin = |i: &&DeskItem| i.finish.clone().unwrap_or_default();
        let now_said = batch.iter().any(|i| fin(i).now);
        let first = batch.iter().map(|i| fin(i).at).min().unwrap_or(0);
        if !now_said {
            if now.saturating_sub(first) < INSTALL_EVERY_MS {
                return;
            }
            if self.ends_with_cue().iter().any(|e| e.mid_turn) {
                return;
            }
        }
        self.install_start(&repo, &batch, now, now_said);
    }

    /// Item `it`'s install failed (`step`): it stops on `question` with the log's end kept, and goes back to its
    /// holder with the log, as Send back does (its next DONE finishes it again).
    pub(crate) fn finish_failed(&self, it: &DeskItem, question: &str, step: &str, log: &str) {
        self.finish_back(it, question, step, log, false);
    }

    /// A clash with the main line in item `it`'s work (#371): handed back to the session that did it, with what
    /// clashed and how to settle it: at work again, nothing waiting on you. Without a holder it waits on you.
    pub(crate) fn finish_clash(&self, it: &DeskItem, question: &str) {
        self.finish_back(it, question, "conflict", "", true);
    }

    /// `finish_failed`, and with `hand_back` the item at work again (as Send back leaves it) instead of waiting on you.
    pub(crate) fn finish_back(&self, it: &DeskItem, question: &str, step: &str, log: &str, hand_back: bool) {
        // Closed while its landing ran (#406's, closed as on main mid-bounce): nothing goes back, it's done (#551).
        if self.read(|st| st.desk.item(&it.id).is_none_or(|i| i.state == "done")) {
            return;
        }
        // Handed back, it's at work again: nothing for the lead to settle.
        if hand_back && it.holder.is_some() {
            self.finish_question(&it.id, step, question, log);
        } else {
            self.finish_ask(&it.id, step, question, log);
        }
        let question = &crate::desk::hub::lead::stop_lead::plain_and_said(question).0;
        let Some(h) = it.holder.clone() else { return };
        let now = now_ms();
        let log = tail(log);
        let id = it.id.clone();
        let fx = self.write(|st| {
            let mut fx = crate::desk::hub::core::desk::Effects::default();
            let Some(i) = st.desk.item_mut(&id) else { return fx };
            if let Some(c) = i.checks.last_mut() {
                (c.back, c.back_by) = (question.to_string(), "Cue".into());
            }
            // Which steps passed and which command failed, with its first error lines (#1127).
            let ran = i.finish.as_ref().map(crate::desk::hub::landing::finish::ran_words).filter(|w| !w.is_empty()).map(|w| format!("\n{w}")).unwrap_or_default();
            if hand_back {
                (i.state, i.done_at, i.finish, i.close_on_check) = ("working".into(), None, None, false);
                i.check = None;
            }
            let crew = if h.kind == "crew" { format!("For your teammate {}: ", h.name) } else { String::new() };
            let log = if log.is_empty() { ran } else { format!("{ran}\nThe end of its log:\n{log}") };
            fx.sends.push(crate::desk::hub::core::desk::kinded((h.to().to_string(), format!("{crew}Desk item #{id} ({}) isn't done: {question}.{log}\nIts fixes stay in #{id}; don't add new items for them. Say DONE: #{id} when it is.\n{}", i.title, crate::desk::check_words(&id))), crate::sessions::Kind::FollowUp));
            let project = i.project.clone();
            crate::desk::hub::core::desk::decide(st, &project, Some(id.clone()), "Cue", "", question, &format!("sent back to {}", h.name), now, &mut fx);
            if let Some(d) = st.desk.decisions.last_mut() {
                d.undo = "none".into();
            }
            fx.items.push(id.clone());
            stuck_twice(st, &project, &id, step, question, now);
            if hand_back && step == "conflict" {
                crate::desk::hub::lead::feed::clash(st, &id, question, now);
            }
            fx
        });
        self.desk_done(fx);
    }

    /// Install now (the Desk's, or on item `id`, in the next install): the install of everything waiting starts
    /// without waiting for its half hour or for sessions mid-turn.
    pub(crate) fn desk_install_now(&self, id: &str) -> Result<DeskItem, String> {
        let queued = self.read(|st| st.desk.item(id).map(|i| i.state == "finishing" && i.finish.as_ref().is_some_and(|f| f.step == "queued"))).ok_or("no such item")?;
        if !queued {
            return Err("It isn't waiting for an install".into());
        }
        if self.read(|st| st.desk.item(id).is_some_and(crate::desk::hub::away::pause::landing_held)) {
            return Err("Its Desk is paused: it installs once you resume".into());
        }
        // Waiting for its Desk's own steps after landing (#1264): they run now, for every item waiting with it.
        if let Some(desk) = self.read(|st| st.desk.item(id).filter(|i| i.finish.as_ref().is_some_and(|f| f.steps_wait)).map(|i| i.project.clone())) {
            self.desk_steps_now(&desk).unwrap_or_else(|| Err("It isn't waiting for an install".into()))?;
            return self.item_shown(id).ok_or_else(|| "no such item".into());
        }
        self.finish_set(id, |i| {
            if let Some(f) = i.finish.as_mut() {
                f.now = true;
            }
        });
        // Started here, not through Cue's tick (#641): a tick already running (a landing's check, a pull request
        // read) turned that one away, and nothing happened until the next. An install under way: it says so, and
        // starts the moment that one ends.
        self.install_now_start(now_ms());
        let it = self.item_shown(id);
        it.ok_or_else(|| "no such item".into())
    }

    /// Install now's start: everything waiting goes into an install under way that has its commit, or into one
    /// started now; when one without it runs, each says it starts the moment that one ends.
    pub(crate) fn install_now_start(&self, now: u64) {
        let inst = self.installer();
        let status = inst.status();
        let ours = self.read(|st| st.desk.items.iter().any(|i| i.state == "finishing" && i.finish.as_ref().is_some_and(|f| installing(&f.step) && !f.steps_wait)));
        let running = status.as_ref().is_some_and(|s| installing(&s.step));
        if !running && !ours {
            self.finish_install_due(now);
            return;
        }
        let queued: Vec<DeskItem> = self.read(|st| st.desk.items.iter().filter(|i| i.state == "finishing" && i.finish.as_ref().is_some_and(|f| f.step == "queued" && !f.steps_wait)).cloned().collect());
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
}

/// What an item you said Install now on says while another install is under way (#641).
pub(crate) const AFTER_THIS_INSTALL: &str = "starts the moment the install under way ends";

/// Item `id`'s check failed (`step` "check_failed", `question` the reason) for at least the second round: a row for
/// its Desk's lead, once per round (its key the rounds so far), saved with the item by the caller.
fn stuck_twice(st: &mut Store, project: &str, id: &str, step: &str, question: &str, now: u64) {
    let Some(it) = st.desk.item(id).filter(|_| step == "check_failed") else { return };
    let failed = it.checks.iter().filter(|c| c.back == question).count();
    if failed < 2 {
        return;
    }
    let words = format!("#{id} ({}) failed its check {failed} times: {question}. Its holder has it back; see whether it needs another session or a word from the owner.", it.title);
    let key = format!("checks:{}", it.checks.len());
    crate::desk::hub::lead::feed::raise(st, project, id, crate::desk::feed::ChangeKind::StuckLanding, words, &key, now);
}
