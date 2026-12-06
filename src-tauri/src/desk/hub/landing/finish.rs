//! Done means it's in your app: once its holder says DONE, an item is "finishing" (`DeskItem::finish`, saved with it,
//! so across the restart an install makes too). Its files are committed at once (Looks right's commit code: only its
//! files, the word check, a wait while another session at work edits one of them, never pushed); its crew's branch,
//! when its work sits on one, is merged into the main checkout's branch, the merge word-checked too and never forced.
//! Its work must then be on main (the branch, not just the main checkout: "landing" while it isn't, saying where); an
//! item that changed the Cue this app is built from is then in the next install; any other goes to check.
//! Installs run one at a time, once for everything waiting (an item waiting while one runs that has its commit goes
//! with that one): half an hour after the first of it, built from the main
//! line's HEAD, and not while a session that ends with Cue is mid-turn (unless you say Install now). Once the running
//! Cue has an item's commit, the item is to check. A build that fails, or a new Cue that doesn't start, stops on a
//! question for you, and its holder is sent the log. Work its holder committed itself waits for the app all the same,
//! and a later commit on the main line that takes a finished item's work back out sends it back to its holder (#213).

use crate::desk::hub::landing::commit::{commit_each, shas_of, words_checked};
use crate::desk::hub::landing::git::git;
use crate::desk::hub::landing::install::{installing, stopped_install, tail};
use crate::desk::hub::landing::main_line::{main_checkout, merge_ref, merge_to_main, same_dir, Merge};
use crate::desk::hub::theirs::theirs::Part;
use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, Finish};

/// How long an item waits for its work to be on main before you're asked about it.
pub(crate) const WAIT_ASK_MS: u64 = 15 * 60_000;
/// How long the first item waiting for an install waits, so everything done in that time goes in one build.
pub(crate) const INSTALL_EVERY_MS: u64 = 30 * 60_000;

/// The questions a finishing item can stop on.
pub(crate) const BUILD_FAILED: &str = "The build failed";
/// The window's check (scripts/check-window.mjs) refused the commit: its scripts call a name none declares, or
/// declare one twice. Nothing was installed or served.
pub(crate) const WINDOW_BROKEN: &str = "The window doesn't load at this commit, so it wasn't installed or served";
pub(crate) const ROLLED_BACK: &str = "The new Cue didn't start; the old one is back";
/// The installer wouldn't begin (it can't install this Cue, or another install is running), its reason after it.
pub(crate) const NOT_STARTED: &str = "The install didn't start";

/// One run of `key`'s finishing work on a hub (an item's commit, or "tick"), let go as it ends, a panic in it too.
pub(crate) struct Claim<'a> {
    hub: &'a Hub,
    key: String,
}

impl<'a> Claim<'a> {
    /// The claim, unless a run of `key` holds it now.
    pub(crate) fn take(hub: &'a Hub, key: &str) -> Option<Self> {
        let claimed = hub.write(|st| st.desk.run.finish_claims.insert(key.to_string()));
        if claimed && key == "landing" {
            LANDING_HERE.with(|n| n.set(n.get() + 1));
        }
        claimed.then(|| Claim { hub, key: key.to_string() })
    }

    /// The landing line's claim for work that mustn't run beside a landing (an item's folder switched onto its branch
    /// or back, desk/hub/landing/in_place.rs): Ok(None) when this thread holds it already (a landing that goes on to
    /// start the next item), Err when another run holds it after a short wait (tried again later).
    pub(crate) fn landing(hub: &'a Hub) -> Result<Option<Self>, ()> {
        if LANDING_HERE.with(|n| n.get() > 0) {
            return Ok(None);
        }
        for _ in 0..10 {
            if let Some(c) = Claim::take(hub, "landing") {
                return Ok(Some(c));
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        Err(())
    }
}

thread_local! {
    /// How many landing claims this thread holds.
    static LANDING_HERE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

impl Drop for Claim<'_> {
    fn drop(&mut self) {
        if self.key == "landing" {
            LANDING_HERE.with(|n| n.set(n.get().saturating_sub(1)));
        }
        let key = std::mem::take(&mut self.key);
        self.hub.write(|st| st.desk.run.finish_claims.remove(&key));
    }
}

/// Why finishing item `id` can't be taken off its finish now, as the lead is told (#248): its commit is being made,
/// it waits on files or on main, or it waits for or is in an install. None when it stopped on a question: nothing of
/// its finish is under way then (a merge that clashed was aborted; commits it made stay, as Send back leaves them), so
/// it can go back to work. A commit that waited long enough to ask is still tried each tick: under way while it runs.
pub(crate) fn under_way(st: &Store, id: &str) -> Option<String> {
    let it = st.desk.item(id).filter(|i| i.state == "finishing")?;
    let f = it.finish.as_ref()?;
    if st.desk.run.finish_claims.contains(id) {
        return Some("is being committed now".to_string());
    }
    if !f.question.is_empty() {
        return None;
    }
    Some(match f.step.as_str() {
        "commit" => "is being committed now".to_string(),
        "commit_wait" => format!("is waiting to be committed ({})", f.wait),
        "landing" => format!("is committed and waiting to be on main ({})", f.wait),
        "queued" if f.wait == crate::desk::hub::landing::install_pick::FULL_RUN_WAIT => "is committed and waiting for the full run".to_string(),
        "queued" if f.wait == crate::desk::hub::landing::install_pick::HELD_WAIT => "is committed and its install is held: a check fails on main".to_string(),
        "queued" => "is committed and waiting for the next install".to_string(),
        s if installing(s) => "is being installed now".to_string(),
        _ => "is finishing".to_string(),
    })
}

impl Hub {
    /// Session `sid` as one on `machine` (a test's).
    #[cfg(test)]
    pub(crate) fn desk_session_on(&self, sid: &str, machine: &str) {
        self.write(|st| {
            if let Some(s) = st.sessions.get_mut(sid) {
                s.origin.machine = machine.to_string();
            }
        });
    }

    /// `f` done to item `id` while it's still finishing, saved; the item as it is then.
    pub(crate) fn finish_set(&self, id: &str, f: impl FnOnce(&mut DeskItem)) -> Option<DeskItem> {
        let it = self.desk_saving(|| {
            let it = self.write(|st| {
                let i = st.desk.item_mut(id).filter(|i| i.state == "finishing" && i.finish.is_some())?;
                f(i);
                Some(i.clone())
            });
            it.inspect(crate::db::desk_put_item)
        });
        if it.is_some() {
            self.changed();
        }
        it
    }

    /// Item `id` to check: nothing (more) to install for it. Closed then when the lead said DONE on it for you.
    /// The one rule (#1158): never while the running app lacks its work (`app_lacks`): it waits for an install instead,
    /// whichever way it got here, saying what holds that install.
    pub(crate) fn finish_checked(&self, id: &str) {
        if self.app_lacks(id) {
            return self.finish_wait_install(id);
        }
        self.finish_to_check(id);
    }

    /// Whether item `id`'s work goes into this app (its main line is the app's source, and the way it lands by updates
    /// the app) and the running app doesn't have its commit (#1158): not installed, not served in place, and not the
    /// same app either (what goes into the app is no different at its commit). Mocks, an item with no commit, one in
    /// another repository or on another machine: false, nothing of it is installed.
    pub(crate) fn app_lacks(&self, id: &str) -> bool {
        let Some(it) = self.read(|st| st.desk.item(id).cloned()) else { return false };
        let Some(f) = it.finish.as_ref() else { return false };
        if f.mocks || it.mocks_only || f.repo.is_empty() || f.commit.is_empty() {
            return false;
        }
        let project = crate::desk::hub::landing::other_repo::lands_project(&it).to_string();
        if !(crate::desk::hub::lead::checks::builds_this_cue(&f.repo) && self.item_updates_app(id, &project, &it.way)) {
            return false;
        }
        let inst = self.installer();
        if inst.has(&f.repo, &f.commit) && (f.addon.is_empty() || inst.has_addon(&f.addon_repo, &f.addon)) {
            return false;
        }
        if !f.addon.is_empty() {
            return true;
        }
        let Some(running) = crate::install::live_ui::running() else { return true };
        let served = crate::install::live_ui::current().filter(|c| c.base == running).map(|c| c.commit);
        use crate::install::live_ui::{plan, Plan};
        if plan(&f.repo, &running, served.as_deref(), &f.commit) == Plan::Nothing {
            return false;
        }
        // Its window's files served in place from a later commit that has it, and nothing else of the app changed.
        !served.as_deref().is_some_and(|s| inst.contains(&f.repo, &f.commit, s) && plan(&f.repo, &running, None, &f.commit) != Plan::Install)
    }

    /// Item `id`, its work not in the running app (`app_lacks`): queued for the next install, as an item on main is,
    /// saying what holds that install when a full run failed (install_pick.rs). Already waiting or in one: as it is.
    fn finish_wait_install(&self, id: &str) {
        let now = now_ms();
        let repo = self.read(|st| st.desk.item(id).and_then(|i| i.finish.as_ref()).map(|f| f.repo.clone())).unwrap_or_default();
        let held = crate::desk::hub::landing::install_pick::held_wait(&repo, now);
        let queued = self.finish_set(id, |i| {
            if let Some(f) = i.finish.as_mut().filter(|f| f.step != "queued" && !installing(&f.step)) {
                (f.step, f.at, f.wait, f.wait_from, f.question, f.tag, f.now) = ("queued".into(), now, held, 0, String::new(), String::new(), false);
            }
        });
        if queued.is_some() {
            self.later(INSTALL_EVERY_MS, |h| h.desk_finish_tick());
        }
    }

    /// Item `id` to check as it is: `finish_checked` past its rule, or To review without landing again, your word.
    pub(crate) fn finish_to_check(&self, id: &str) {
        let now = now_ms();
        let checked = self.finish_set(id, |i| {
            i.state = "to_check".into();
            i.updated = crate::desk::hub::core::desk::secs(now);
            if let Some(f) = i.finish.as_mut() {
                // Installed on the way (#1127): its install step passed; then it's yours to review.
                if !f.tag.is_empty() && !f.passed("install", "", "") {
                    f.record(crate::desk::Ran { step: "install".into(), ok: true, on: f.tag.clone(), at: now, ..Default::default() });
                }
                f.record(crate::desk::Ran { step: "review".into(), ok: true, at: now, ..Default::default() });
                (f.step, f.at, f.question, f.wait) = ("checked".into(), now, String::new(), String::new());
            }
        });
        if checked.is_some() {
            self.desk_finished(id, "check");
            // Landed: what waits on it starts now where its Desk starts it then (#808).
            let fx = self.write(|st| {
                let mut fx = crate::desk::hub::core::desk::Effects::default();
                crate::desk::hub::turn::route::release_landed(st, id, now, &mut fx);
                fx
            });
            self.desk_done(fx);
        }
        self.desk_close_on_check(id);
    }

    /// Item `id`, to check, closed as Looks right would when the Desk lead said DONE on it for you (#337,
    /// `DeskItem::close_on_check`); one still finishing waits for `finish_checked`.
    pub(crate) fn desk_close_on_check(&self, id: &str) {
        // Stopped on a failed install: its landing run again on the main line as it is now (#343), closed once that's in.
        let stopped = self.read(|st| st.desk.item(id).is_some_and(|i| i.close_on_check && i.state == "finishing" && i.finish.as_ref().is_some_and(|f| stopped_install(&f.step) && !f.repo.is_empty())));
        // A stop the lead has (#483): its DONE says the way is clear. Landed again, it comes to your check.
        let cleared = self.read(|st| st.desk.item(id).is_some_and(|i| i.close_on_check && i.state == "finishing" && i.finish.as_ref().is_some_and(|f| f.lead && !f.question.is_empty())));
        // Its work landed already, by you or a session (#1223), on main or its Desk's branch for finished work: closed,
        // not the same failing landing tried again. A failed install is left alone: its work is landed, and the DONE
        // builds and installs it again (#1228).
        let stuck = self.read(|st| st.desk.item(id).is_some_and(|i| i.close_on_check && i.state == "finishing" && i.finish.as_ref().is_some_and(|f| !f.question.is_empty())));
        if !stopped && (cleared || stuck) && self.desk_done_landed(id) {
            return;
        }
        if cleared && !stopped {
            self.finish_set(id, |i| i.close_on_check = false);
            if let Err(e) = self.desk_rerun_landing(id) {
                eprintln!("cue: desk: #{id}: the lead's DONE couldn't run its landing again: {e}");
            }
            return;
        }
        if stopped {
            if let Err(e) = self.desk_rerun_landing(id) {
                eprintln!("cue: desk: #{id}: the lead's DONE couldn't run its landing again: {e}");
            }
            return;
        }
        if !self.read(|st| st.desk.item(id).is_some_and(|i| i.close_on_check && i.state == "to_check")) {
            return;
        }
        if let Err(e) = self.desk_looks_right(id) {
            eprintln!("cue: desk: #{id}: the lead's DONE couldn't close it: {e}");
        }
    }

    /// `f` done to item `id`'s `finish` while it's still finishing, saved.
    pub(crate) fn finish_fin(&self, id: &str, f: impl FnOnce(&mut Finish)) {
        self.finish_set(id, |i| {
            if let Some(fin) = i.finish.as_mut() {
                f(fin);
            }
        });
    }

    /// Item `id` at finishing step `step` from now.
    pub(crate) fn finish_step(&self, id: &str, step: &str) {
        let now = now_ms();
        self.finish_fin(id, |f| (f.step, f.at, f.wait) = (step.to_string(), now, String::new()));
    }

    /// Item `id` stopped on `question` at `step`: its Desk lead's to settle when it has a live one, else yours
    /// (desk/hub/lead/stop_lead.rs, #483).
    pub(crate) fn finish_ask(&self, id: &str, step: &str, question: &str, log: &str) {
        let said = self.finish_question(id, step, question, log);
        self.finish_to_lead(id, &said);
    }

    /// Item `id` stopped on `question` at `step`, its first line kept as what's wrong and git's words after it with
    /// its log; returns git's words.
    pub(crate) fn finish_question(&self, id: &str, step: &str, question: &str, log: &str) -> String {
        let now = now_ms();
        let (plain, said) = crate::desk::hub::lead::stop_lead::plain_and_said(question);
        let log = [said.as_str(), log].iter().filter(|l| !l.trim().is_empty()).copied().collect::<Vec<_>>().join("\n");
        self.finish_set(id, |i| {
            i.updated = crate::desk::hub::core::desk::secs(now);
            if let Some(f) = i.finish.as_mut() {
                // The part it stopped in (#1127), unless that part already said how it failed.
                let part = ran_part(step);
                if !part.is_empty() && !f.ran.iter().any(|r| r.step == part && !r.ok) {
                    f.record(crate::desk::Ran { step: part.into(), ok: false, why: plain.clone(), said: crate::desk::first_error_lines(&log, 5), at: now, ..Default::default() });
                }
                (f.step, f.at, f.question, f.log, f.now, f.lead) = (step.into(), now, plain, tail(&log), false, false);
            }
        });
        said
    }

    /// Item `id` just said DONE: in its own copy, it joins the landing line (desk/hub/landing/trees.rs); else its commit made (with its crew's branch merged), then queued
    /// for an install when it changed this Cue, else to check. One run per item at a time.
    pub(crate) fn desk_finish_commit(&self, id: &str) {
        let Some(_claim) = Claim::take(self, id) else { return };
        self.finish_commit(id);
    }

    fn finish_commit(&self, id: &str) {
        // Its Desk is paused (#969): nothing new lands till Resume, which ticks it on.
        if self.read(|st| st.desk.item(id).is_some_and(crate::desk::hub::away::pause::landing_held)) {
            return;
        }
        // Worked on another machine: its branch pushed from there and fetched here first.
        self.remote_adopt(id);
        if self.desk_remote_done(id) {
            return;
        }
        // In its own copy: it lands through the landing line, one item at a time, its code check first (#1427).
        if self.read(|st| st.desk.item(id).is_some_and(|i| i.tree.is_some())) {
            return self.desk_code_first(id);
        }
        self.desk_finish_shared(id);
    }

    /// Item `id`, worked on in its holder's own folder (no copy of its own): its files there committed (those
    /// another session is editing or changed too left out, in the folder for that session), its crew's branch merged.
    pub(crate) fn desk_finish_shared(&self, id: &str) {
        let Ok((it, machine, sources)) = self.desk_change_sources(id) else { return };
        let Some(_fin) = it.finish.clone().filter(|f| it.state == "finishing" && f.step == "commit") else { return };
        // A session on another machine: nothing to install here, and its work never closes uncommitted: to check with
        // no `finish`, so Looks right commits it there and Undo takes that back, as before. A project whose work you
        // commit yourself (desk/lands.rs) goes the same way, and Looks right then commits nothing.
        if !machine.is_empty() || self.item_lands(&it).how == "owner" {
            let now = now_ms();
            // Nothing of it to commit (a check, mocks, a plan; on another machine, nothing past its main line): it will
            // never land, so it counts as landed now and what waits on it starts by its Desk's setting (#1242).
            // In a folder that isn't a repository, any file it edited counts.
            let nothing = sources.iter().all(|(f, p)| crate::desk::hub::landing::commit::changed_of(&machine, f, p).map_or(p.is_empty(), |c| c.is_empty()));
            if self.finish_set(id, |i| (i.state, i.finish, i.updated, i.mocks_only) = ("to_check".into(), None, crate::desk::hub::core::desk::secs(now), nothing)).is_some() {
                self.desk_finished(id, "check");
                let fx = self.write(|st| {
                    let mut fx = crate::desk::hub::core::desk::Effects::default();
                    crate::desk::hub::turn::route::release_landed(st, id, now, &mut fx);
                    fx
                });
                self.desk_done(fx);
            }
            self.desk_close_on_check(id);
            return;
        }
        let (todo, parts, left) = self.to_commit(&it, &sources);
        // Files of it left out: what's committed is built first, and goes back to its holder when it doesn't (#1254).
        if self.partial_unbuilt(&it, &todo, &parts, &left) {
            return;
        }
        if !left.is_empty() {
            self.finish_fin(id, |f| {
                for p in left {
                    if !f.without.contains(&p) {
                        f.without.push(p);
                    }
                }
            });
        }
        let Some(tops) = self.finish_land(&it, &todo, &parts, &sources) else { return };
        // Its helpers' copies whose work is on the main line now (#376).
        for top in &tops {
            self.desk_clear_helpers(id, top, None);
        }
        // Its files left uncommitted, or nothing of it on main: back to its holder, never to check (#830).
        if self.sent_back_uncommitted(id, &tops, !todo.is_empty()) {
            return;
        }
        self.finish_after(id, &tops);
    }

    /// Item `it`'s folders on this Mac: its crew's (desk/hub/core/desk.rs `item_sources`), then each folder of `sources`.
    pub(crate) fn item_folders(&self, it: &DeskItem, sources: &[(String, Vec<String>)]) -> Vec<String> {
        let mut out: Vec<String> = self.read(|st| crate::desk::hub::core::desk::item_sources(st, it).1.into_iter().map(|(f, _)| f).collect());
        for (f, _) in sources {
            if !out.contains(f) {
                out.push(f.clone());
            }
        }
        // A worktree its holder made itself on the item's own branch (started without a copy of its own: #417's
        // rounds 2 and 3, #448), merged as its crew's is.
        let holder = self.read(|st| it.holder.as_ref().and_then(|h| st.sessions.get(h.to())).filter(|s| s.origin.machine.is_empty()).map(|s| s.origin.cwd.clone()));
        let mut repos: Vec<String> = Vec::new();
        for f in out.iter().cloned().chain(holder) {
            if let Some((m, _)) = main_checkout(&f).filter(|(m, _)| !repos.iter().any(|r| same_dir(r, m))) {
                repos.push(m);
            }
        }
        let skip = it.tree.as_ref().map(|t| t.path.clone());
        for r in repos {
            for t in crate::desk::hub::landing::unlanded::branch_trees(&r, &it.id, skip.as_deref()) {
                if !out.iter().any(|o| same_dir(o, &t)) {
                    out.push(t);
                }
            }
        }
        // Any other worktree its holder worked in or committed in, whatever its branch is called (#481).
        for t in self.holder_work(it).folders {
            if !out.iter().any(|o| same_dir(o, &t)) {
                out.push(t);
            }
        }
        // Never another item's copy, wherever its holder looked: that work lands with that item (#551).
        let others = self.read(|st| crate::desk::hub::landing::own_work::other_copies(st, it));
        out.retain(|f| !crate::desk::hub::landing::own_work::in_copies(f, &others));
        // Nor a worktree on another item's branch (desk/<n>), its item done and its copy not yet handed on (#578).
        out.retain(|f| !crate::desk::hub::landing::own_work::on_others_branch(f, &it.id));
        out
    }

    /// Item `id`'s work git says isn't committed (each path in the folder it was changed in), asked as its holder's
    /// turn ends on it (#213). None on another machine: its folders aren't looked at here.
    pub(crate) fn desk_uncommitted(&self, id: &str) -> Vec<String> {
        let Ok((_, machine, sources)) = self.desk_change_sources(id) else { return Vec::new() };
        if !machine.is_empty() {
            return Vec::new();
        }
        sources.iter().flat_map(|(folder, paths)| crate::desk::hub::landing::commit::changed_of("", folder, paths).unwrap_or_default()).collect()
    }

    /// Item `it`'s files git says changed, by folder (one not in a repository left out), with only its own part of a
    /// file another session changed too (desk/hub/theirs/theirs.rs), and the files left out (absolute): a session at work is
    /// editing it now, or another's changes in it can't be told apart from the item's. They stay in the folder,
    /// uncommitted, for that session: an item's commit never waits on another's.
    fn to_commit(&self, it: &DeskItem, sources: &[(String, Vec<String>)]) -> (Vec<(String, Vec<String>)>, Vec<Part>, Vec<String>) {
        let busy = self.busy_by(it);
        let mut todo: Vec<(String, Vec<String>)> = Vec::new();
        let mut left: Vec<String> = Vec::new();
        for (folder, paths) in sources {
            let Some(changed) = crate::desk::hub::landing::commit::changed_of("", folder, paths) else { continue };
            let abs = |p: &str| format!("{}/{p}", folder.trim_end_matches('/'));
            let (editing, changed): (Vec<String>, Vec<String>) = changed.into_iter().partition(|p| busy.iter().any(|(f, _, _)| *f == abs(p)));
            left.extend(editing.iter().map(|p| abs(p)));
            if !changed.is_empty() {
                todo.push((folder.clone(), changed));
            }
        }
        let folders: Vec<(String, String)> = todo.iter().flat_map(|(f, ps)| ps.iter().map(|p| (p.clone(), f.clone())).collect::<Vec<_>>()).collect();
        let (todo, parts, mixed) = self.own_of(it, todo);
        for (p, _) in mixed {
            let folder = folders.iter().find(|(q, _)| *q == p).map(|(_, f)| f.clone()).unwrap_or_default();
            left.push(format!("{}/{p}", folder.trim_end_matches('/')));
        }
        (todo, parts, left)
    }

    /// Item `it`'s `todo` committed, and its work on a branch of its own (its crew's, or its holder's own worktree:
    /// each folder of `sources`) merged into the main checkout's branch: each main checkout its work is on, those of
    /// work its holder committed itself too (#213). None when it stopped on a question (a word, a conflict).
    fn finish_land(&self, it: &DeskItem, todo: &[(String, Vec<String>)], parts: &[Part], sources: &[(String, Vec<String>)]) -> Option<Vec<String>> {
        let project = self.read(|st| st.desk.project_of(&it.project).to_string());
        let crew = self.item_folders(it, sources);
        if !todo.is_empty() {
            if let Err(e) = words_checked(&project, "", todo, parts, &it.title) {
                self.finish_ask(&it.id, if e.contains("\" is in ") { "word" } else { "error" }, &e, "");
                return None;
            }
        }
        // Each commit made is kept, a later one failing or not (its card, diff and Undo have it).
        let (made, failed) = commit_each("", todo, parts, &it.title);
        self.save_made(&it.id, &made);
        if let Some(e) = failed {
            self.finish_ask(&it.id, "error", &e, "");
            return None;
        }
        let mut merged: Vec<String> = Vec::new();
        // Branches holding its holder's commits that no worktree has (#481), merged as a worktree's are.
        let refs: Vec<Merge> = self.holder_work(it).refs.into_iter().map(|(main, branch, sha)| Merge::Ref { main, branch, sha }).collect();
        for m in crew.iter().map(|f| Merge::Folder(f.clone())).chain(refs) {
            let tried = match &m {
                Merge::Folder(folder) => merge_to_main(&project, folder, &it.title),
                Merge::Ref { main, branch, sha } => merge_ref(&project, main, branch, sha, &it.title),
            };
            match tried {
                Ok(Some(main)) => {
                    // Its main line's tip, not the folder's HEAD (on another item's branch there, in_place.rs).
                    if let Some(sha) = crate::desk::hub::landing::in_place::main_head(&main) {
                        let m = main.clone();
                        self.finish_fin(&it.id, |f| f.merges.push((m, sha)));
                    }
                    merged.push(main)
                }
                Ok(None) => {}
                // A clash in its work: back to the session that did it (#371); git refusing or a word: waits on you.
                Err(("clash", question)) => {
                    self.finish_clash(it, &question);
                    return None;
                }
                Err((step, question)) => {
                    self.finish_merge_failed(it, &m, step, &question);
                    return None;
                }
            }
        }
        let mut tops: Vec<String> = Vec::new();
        // Its own folders last: work its holder committed there itself is on their main line all the same.
        for folder in made.iter().map(|(f, _)| f.clone()).chain(merged).chain(crew) {
            if let Some((main, _)) = main_checkout(&folder).filter(|(m, _)| !tops.contains(m)) {
                tops.push(main);
            }
        }
        Some(tops)
    }

    /// Item `it`'s merge `m` refused at `step` (git refusing, or a word): it waits on you with `question`, and when
    /// edits on its main line are in the way, Clear and land is offered (#659).
    fn finish_merge_failed(&self, it: &DeskItem, m: &Merge, step: &str, question: &str) {
        let main = match m {
            Merge::Folder(folder) => main_checkout(folder).map(|(main, _)| main).unwrap_or_default(),
            Merge::Ref { main, .. } => main.clone(),
        };
        let question = self.main_edits_named(it, &main, question);
        self.finish_ask(&it.id, step, &question, "");
        // Edits in its way already on its branch: Clear and land offered (#659).
        let (plain, _) = crate::desk::hub::lead::stop_lead::plain_and_said(&question);
        if let Some(files) = crate::desk::hub::lead::stop_lead::edits_of(&plain) {
            let sha = match m {
                Merge::Folder(folder) => crate::desk::hub::landing::git::git("", folder, &[], &["rev-parse", "HEAD"]).map(|s| s.trim().to_string()).unwrap_or_default(),
                Merge::Ref { sha, .. } => sha.clone(),
            };
            self.finish_clearable(it, &main, &sha, &files);
        }
    }

    /// Item `id`, its work on the main line in `tops`: queued for an install when one of them is this Cue's source,
    /// else to check.
    /// Its work left on the add-on's branches (#582's) is merged into the add-on's main line first, Cue installed with it.
    pub(crate) fn finish_after(&self, id: &str, tops: &[String]) {
        if self.land_addon_left(id) {
            return;
        }
        let now = now_ms();
        // Nothing new this round (its fix after a failed install was already committed): the main line it went to
        // before, so it's installed all the same.
        let before = self.read(|st| st.desk.item(id).and_then(|i| i.finish.as_ref()).map(|f| f.repo.clone())).unwrap_or_default();
        let tops: Vec<String> = if tops.is_empty() && !before.is_empty() { vec![before] } else { tops.to_vec() };
        // Its project (another repository's when routed there, #635) set to nothing after landing (desk/lands.rs): Cue's own work isn't installed or served.
        // The way it lands by (desk/ways.rs) says what runs after landing: on a way with none of the app's built-in
        // steps it isn't queued for an install, and goes to check as an item with nothing to install does.
        let (project, way) = self.read(|st| st.desk.item(id).map(|i| (crate::desk::hub::landing::other_repo::lands_project(i).to_string(), i.way.clone()))).unwrap_or_default();
        self.finish_way(id);
        // After landing updates the running app (its built-in steps, desk/lands.rs APP_STEPS) from a main line that's its source.
        let cue = tops.iter().find(|t| crate::desk::hub::lead::checks::builds_this_cue(t)).filter(|_| self.item_updates_app(id, &project, &way));
        let top = cue.or(tops.first()).cloned().unwrap_or_default();
        // The main line's tip: the folder's HEAD, or, while another item works on its own branch there, the main line it
        // came from (desk/hub/landing/in_place.rs).
        let head = if top.is_empty() { String::new() } else { crate::desk::hub::landing::in_place::main_head(&top).unwrap_or_default() };
        // Not on main yet (the main checkout is on another branch, or a worktree's work wasn't merged): it waits
        // there, saying where, and goes on once it is (the tick looks again). Never to check, nor served, before.
        if !top.is_empty() {
            if let Some(at) = self.not_on_main(id, &top, &head) {
                return self.finish_landing(id, &top, &head, at);
            }
        }
        // Landed, but not all of its work (#448, #481): back to its session, never to check.
        if self.sent_back_off_main(id) {
            return;
        }
        if cue.is_some() && self.finish_nothing_new(id, &top) {
            return;
        }
        if self.finish_folder_taken(id, (&project, &way), &top, &head, cue.is_some()) {
            return;
        }
        if self.finish_on_main(id, (&project, &way), &top, &head) {
            return;
        }
        // Landed in the add-on of the Cue it's built into (another repository the app builds from, #1063): waits for
        // an install of that Cue as its own items do.
        if cue.is_none() && !top.is_empty() && self.finish_addon_landed(id, &top) {
            return;
        }
        if self.finish_in_place(id, &top, &head, cue.is_some()) {
            return;
        }
        self.finish_queue_or_check(id, top, head, cue.is_some(), now);
    }

    /// Item `id` on main at `top` (`head`): pushed when its project pushes after each landing, then its Desk's own
    /// steps after landing, waiting in its Desk's batch (#1264) or run now. True when it stops there (waiting, or a
    /// step failed).
    fn finish_on_main(&self, id: &str, (project, way): (&str, &str), top: &str, head: &str) -> bool {
        if top.is_empty() {
            return false;
        }
        // Pushed now when its project pushes after each landing (desk/hub/landing/pr.rs).
        self.desk_push_after(id, project, top);
        // Its Desk's steps after landing wait in its batch (#1264), on the app's own source too, the app's after (#1337).
        if self.finish_steps_queue(id, project, way, top, head) {
            return true;
        }
        // Else in order in the project's main folder, each stopped past its cap; the first that fails stops the rest,
        // and the item waits for you, saying which. No lock is held here. The app's built-in steps after them go with
        // the next update. None when only documents landed (documents.rs; the batch above takes none of those either).
        !self.landed_only_documents(id, top) && self.finish_after_steps(id, project, top, head)
    }

    /// Nothing new landed this round for item `id` on `top` and the running Cue has all its earlier work (#967): no
    /// build, install or restart, whatever else on the main line waits for one. To check (at its newest commit, which the app has), closed at once
    /// when you said it's done; true when so. Mocks, notes and plans keep their own way to check (finish_in_place).
    fn finish_nothing_new(&self, id: &str, top: &str) -> bool {
        if self.runs_nothing(id, top) || !self.nothing_new_to_install(id, top) {
            return false;
        }
        // Its commit is the newest of its own the app has, not the main line's tip: that may hold others' work, not
        // in the app yet (#1158).
        let own = self.newest_installed(id, top).unwrap_or_default();
        self.finish_set(id, |i| {
            if let Some(f) = i.finish.as_mut() {
                (f.repo, f.commit) = (top.to_string(), own);
            }
        });
        self.finish_checked(id);
        true
    }

    /// Item `id`'s steps after landing, and the window's files, run in the project's folder `top`: never on another
    /// item's half-done files while that item works on its own branch there. True when it waits, saying so, till the
    /// folder is back. `cue`: `top` is this Cue's source; `way`: the way it lands by, whose steps may run a command.
    fn finish_folder_taken(&self, id: &str, (project, way): (&str, &str), top: &str, head: &str, cue: bool) -> bool {
        if top.is_empty() || !(cue || self.item_landing(id, project, top, way).after == "command") {
            return false;
        }
        let Some((b, line)) = crate::desk::hub::landing::in_place::on_item_branch(top) else { return false };
        let why = format!("it's on {line}; its steps after landing wait till the project's folder is back on {line} (it's on {b}, another item's own branch, now)");
        self.finish_wait_folder(id, top, head, why);
        true
    }

    /// Item `id`, landed on main line `top` at `head`: `queued` for an install (`now`) when it's this Cue's source,
    /// else to check.
    fn finish_queue_or_check(&self, id: &str, top: String, head: String, queued: bool, now: u64) {
        // Nothing of it was ever on a main line (no commit, nothing merged: a plan, a doc, a decision): to check with
        // nothing to install, as an item whose work changed nothing the app runs (#543).
        // A failed full run holds the install: it says so from the start (#1158).
        let held = if queued { crate::desk::hub::landing::install_pick::held_wait(&top, now) } else { String::new() };
        let nothing = top.is_empty() && self.read(|st| st.desk.item(id).is_some_and(|i| i.commit_in.is_empty() && i.finish.as_ref().is_none_or(|f| f.merges.is_empty())));
        self.finish_set(id, |i| {
            if nothing {
                i.mocks_only = true;
            }
            if let Some(f) = i.finish.as_mut() {
                f.mocks |= nothing;
                (f.repo, f.commit) = (top, head);
                if queued {
                    (f.step, f.at, f.wait, f.wait_from, f.question) = ("queued".into(), now, held.clone(), 0, String::new());
                }
            }
        });
        if queued {
            // Due once the first waiting item's half hour is over; the tick looks too.
            self.later(INSTALL_EVERY_MS, |h| h.desk_finish_tick());
        } else {
            self.finish_checked(id);
        }
    }

    /// After landing, item `id`'s project's own steps in `top`: true when one failed (it waits for you, saying which).
    /// Never while an item's branch is put in that folder ("A branch", in_place.rs): placing one waits while they run.
    fn finish_after_steps(&self, id: &str, project: &str, top: &str, head: &str) -> bool {
        // Those of the way it lands by (desk/ways.rs).
        let way = self.read(|st| st.desk.item(id).map(|i| i.way.clone())).unwrap_or_default();
        let steps = self.item_landing(id, project, top, &way).plain_after();
        if !steps.is_empty() {
            // Beside no placement: checked holding the landing line's claim, and marked running before it's let go.
            let Ok(guard) = Claim::landing(self) else {
                self.finish_wait_folder(id, top, head, "it's on main; its steps after landing wait for a landing under way in the project's folder".into());
                return true;
            };
            if let Some((b, line)) = crate::desk::hub::landing::in_place::on_item_branch(top) {
                let why = format!("it's on {line}; its steps after landing wait till the project's folder is back on {line} (it's on {b}, another item's own branch, now)");
                self.finish_wait_folder(id, top, head, why);
                return true;
            }
            let running = Claim::take(self, &crate::desk::hub::landing::in_place::steps_key(top));
            drop(guard);
            // Those that passed before this retry (#1127) aren't run again: it carries on from the one that failed.
            let fin = self.read(|st| st.desk.item(id).and_then(|i| i.finish.clone())).unwrap_or_default();
            let steps: Vec<String> = steps.into_iter().filter(|s| !fin.passed("after", crate::desk::lands::step_name(s), "")).collect();
            let live = crate::desk::hub::landing::now_line::Steps::begin(self, &self.read(|st| st.desk.item(id).map(|i| i.project.clone())).unwrap_or_default(), id, "after", steps.first().map(String::as_str).unwrap_or(""));
            let ran = crate::desk::lands::run_steps_seen(top, &steps, &|s| live.at(s));
            drop(live);
            let now = now_ms();
            let upto = ran.as_ref().err().map_or(steps.len(), |e| e.at.min(steps.len()));
            let ran_failed = ran.is_err();
            let failed = ran.as_ref().err().map(|e| crate::desk::Ran { step: "after".into(), name: e.step.clone(), cmd: e.cmd.clone(), ok: false, why: e.why.clone(), said: crate::desk::first_error_lines(&e.said, 5), on: String::new(), at: now });
            let (top_s, head_s) = (top.to_string(), head.to_string());
            self.finish_fin(id, |f| {
                // Where it landed, so a retry carries on there (#1127).
                if ran_failed {
                    (f.repo, f.commit) = (top_s, head_s);
                }
                for s in &steps[..upto] {
                    f.record(crate::desk::Ran { step: "after".into(), name: crate::desk::lands::step_name(s).into(), cmd: crate::desk::lands::step_run(s).into(), ok: true, at: now, ..Default::default() });
                }
                if let Some(r) = failed {
                    f.record(r);
                }
            });
            if running.is_some() {
                drop(running);
                // An item waiting for the folder may take it now.
                let _ = self.desk_trees_free(top);
            }
            if let Err(e) = ran {
                let cmd = if e.cmd.is_empty() || e.cmd == e.step { String::new() } else { format!(" ({})", e.cmd) };
                let first = crate::desk::first_error_lines(&e.said, 1);
                let first = if first.is_empty() { String::new() } else { format!(": {first}") };
                self.finish_ask(id, "after_failed", &format!("It landed, but after landing \"{}\"{cmd} {}{first}", e.step, e.why), &e.said);
                return true;
            }
        }
        false
    }

    /// Item `id` on main at `top` (`head`), its work changing nothing the app runs, or only the window's files (`cue`:
    /// this Cue's source): to check with no install, or back to its holder when its window doesn't load. True when so.
    pub(crate) fn finish_in_place(&self, id: &str, top: &str, head: &str, cue: bool) -> bool {
        // Its own work changed nothing the app runs (mocks, notes, plans, tests): to check now, no install, whatever
        // else on the main line waits for one (#408).
        if cue && (self.runs_nothing(id, top) || self.landed_only_documents(id, top)) {
            self.finish_set(id, |i| {
                if let Some(f) = i.finish.as_mut() {
                    (f.repo, f.commit, f.mocks) = (top.to_string(), head.to_string(), true);
                }
                // Kept past a reopen, so its next DONE isn't held for something new on main (#549).
                i.mocks_only = true;
            });
            self.finish_checked(id);
            return true;
        }
        // Only the window's files changed since the running Cue's build: they're served in place, no install.
        let in_place = if cue { self.ui_in_place(top, head) } else { Ok(false) };
        if !matches!(in_place, Ok(false)) {
            self.finish_set(id, |i| {
                if let Some(f) = i.finish.as_mut() {
                    (f.repo, f.commit) = (top.to_string(), head.to_string());
                }
            });
            // Its window doesn't load: back to its holder with what's wrong, as a failed install is.
            if let Err(said) = in_place {
                if let Some(it) = self.read(|st| st.desk.item(id).cloned()) {
                    self.finish_failed(&it, WINDOW_BROKEN, "failed", &said);
                }
                return true;
            }
            self.finish_checked(id);
            return true;
        }
        false
    }

    /// Whether item `id`'s round landed nothing new on `top` (no commit made, nothing merged) and the running Cue
    /// already has every commit of it there: those Cue made for it, any on the main line that names it, and the latest
    /// that changed its files (#967).
    /// False when one of them isn't in the app yet (an earlier round's install failed): that's still installed.
    fn nothing_new_to_install(&self, id: &str, top: &str) -> bool {
        let Some(it) = self.read(|st| st.desk.item(id).cloned()) else { return false };
        let Some(f) = it.finish.as_ref() else { return false };
        if f.made || !f.merges.is_empty() {
            return false;
        }
        self.own_shas(id, top).is_some()
    }

    /// The newest of item `id`'s commits on `top` (own_shas), "" when it has none there; None when one isn't in the app.
    fn newest_installed(&self, id: &str, top: &str) -> Option<String> {
        let shas = self.own_shas(id, top)?;
        if shas.is_empty() {
            return Some(String::new());
        }
        // The first of them the main line's history meets, newest first.
        let main = crate::desk::hub::landing::main_line::main_ref(top).unwrap_or_else(|| "HEAD".into());
        let order = git("", top, &[], &["rev-list", "--topo-order", main.as_str()]).unwrap_or_default();
        order.lines().map(str::trim).find(|c| shas.iter().any(|s| s == c)).map(str::to_string).or_else(|| shas.first().cloned())
    }

    /// Item `id`'s commits on `top`, as full shas, each in the running app: those Cue made for it, any on the main line
    /// that names it, and the latest that changed its files (#967). None when one of them isn't in the app yet.
    fn own_shas(&self, id: &str, top: &str) -> Option<Vec<String>> {
        let it = self.read(|st| st.desk.item(id).cloned())?;
        let here = |folder: &str| main_checkout(folder).is_some_and(|(m, _)| same_dir(&m, top));
        let mut shas: Vec<String> = it.commit_in.iter().filter(|(folder, _)| here(folder)).map(|(_, sha)| sha.clone()).collect();
        if let Some(main) = crate::desk::hub::landing::main_line::main_ref(top) {
            let grep = format!("--grep=#{id}([^0-9]|$)");
            let named = git("", top, &[], &["log", "-E", "--format=%H", &grep, &main, "--"]).unwrap_or_default();
            shas.extend(named.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()));
            // Its files committed by its holder itself, its number unsaid: the latest commits on main that changed them.
            if let Ok((_, machine, sources)) = self.desk_change_sources(id) {
                for (folder, paths) in sources.iter().filter(|(folder, p)| machine.is_empty() && here(folder) && !p.is_empty()) {
                    let mut args = vec!["log", "-n", "20", "--format=%H", main.as_str(), "--"];
                    args.extend(paths.iter().map(String::as_str));
                    let touched = git("", folder, &[], &args).unwrap_or_default();
                    shas.extend(touched.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()));
                }
            }
        }
        let inst = self.installer();
        let full: Vec<Option<String>> = shas.iter().map(|sha| git("", top, &[], &["rev-parse", "--verify", "-q", &format!("{sha}^{{commit}}")]).map(|s| s.trim().to_string())).collect();
        full.into_iter().map(|f| f.filter(|f| inst.has(top, f))).collect()
    }

    /// Item `id` sent back to its session, not to check, when its work isn't all on main: reopened and nothing new of
    /// it landed since (#448); or a commit of its holder's Cue couldn't land, changes left on its own branch (#481).
    /// You said it's done: nothing new is asked of it (#967).
    fn sent_back_off_main(&self, id: &str) -> bool {
        let Some(it) = self.read(|st| st.desk.item(id).cloned()) else { return false };
        if !it.close_on_check && self.desk_nothing_new(id) {
            let words = crate::desk::hub::landing::unlanded::nothing_new_words(id, self.desk_unlanded(id));
            // Once: a DONE with its CHECK line after this goes to check as it is (#811). Set while it's still finishing.
            self.finish_set(id, |i| i.told_nothing_new = true);
            self.finish_back(&it, &words, "nothing_new", "", true);
            return true;
        }
        let left = self.desk_unlanded(id);
        let off = self.holder_work(&it).off;
        if left == 0 && off.is_empty() {
            return false;
        }
        self.finish_back(&it, &crate::desk::hub::landing::own_work::off_main_words(&off, left, id), "unlanded", "", true);
        true
    }

    /// Item `id` waits for its work to be on main (`at` says where it is), with the main line's `top` and `head` kept;
    /// asked of you once it has waited `WAIT_ASK_MS`.
    fn finish_landing(&self, id: &str, top: &str, head: &str, at: String) {
        let now = now_ms();
        let Some(fin) = self.read(|st| st.desk.item(id).and_then(|i| i.finish.clone())) else { return };
        let from = if fin.step == "landing" && fin.wait_from > 0 { fin.wait_from } else { now };
        let ask = now.saturating_sub(from) >= WAIT_ASK_MS;
        let question = if ask { format!("Its work isn't on main after 15 minutes: it's {at}") } else { String::new() };
        if fin.step == "landing" && fin.wait == at && fin.question == question && fin.commit == head {
            return;
        }
        self.finish_set(id, |i| {
            if let Some(f) = i.finish.as_mut() {
                if f.step != "landing" {
                    f.at = now;
                }
                (f.step, f.repo, f.commit, f.wait, f.wait_from) = ("landing".into(), top.into(), head.into(), at, from);
                if f.question != question {
                    (f.question, f.lead) = (question.clone(), false);
                }
            }
        });
        if ask && fin.question.is_empty() {
            self.finish_to_lead(id, "");
        }
    }

    /// Item `id`, on main at `top` (`head`), waits for the project's folder (`why`): never asked of you, it goes on by
    /// itself once the folder is back (the tick looks again, as for "landing").
    fn finish_wait_folder(&self, id: &str, top: &str, head: &str, why: String) {
        let now = now_ms();
        let same = self.read(|st| st.desk.item(id).and_then(|i| i.finish.as_ref()).is_some_and(|f| f.step == "landing" && f.wait == why && f.commit == head));
        if same {
            return;
        }
        self.finish_set(id, |i| {
            if let Some(f) = i.finish.as_mut() {
                if f.step != "landing" {
                    (f.at, f.wait_from) = (now, now);
                }
                (f.step, f.repo, f.commit, f.wait) = ("landing".into(), top.into(), head.into(), why);
            }
        });
    }

    /// Whether `head` of `repo` is in the running Cue without an install: what changed since the commit it was built
    /// from is only the window's files (then served from `head`, and the window told to reload: "ui-reload") or
    /// nothing it shows. Not while an install is under way or queued: the main line then has more than the window's
    /// files, or it soon will be in the app anyway. Err: the window at `head` doesn't pass its check
    /// (live_ui::check), what's wrong said; nothing is served.
    fn ui_in_place(&self, repo: &str, head: &str) -> Result<bool, String> {
        let Some(running) = crate::install::live_ui::running() else { return Ok(false) };
        let busy = self.read(|st| st.desk.items.iter().any(|i| i.state == "finishing" && i.finish.as_ref().is_some_and(|f| !f.steps_wait && (f.step == "queued" || installing(&f.step)))));
        if busy {
            return Ok(false);
        }
        // A failed full run holds installs on the last commit that passed: its window's files aren't served either; it
        // waits for the install like any change to the app (#1158).
        if crate::desk::hub::landing::full_run::held(repo, now_ms()) {
            return Ok(false);
        }
        let served = crate::install::live_ui::current().filter(|c| c.base == running).map(|c| c.commit);
        match crate::install::live_ui::plan(repo, &running, served.as_deref(), head) {
            crate::install::live_ui::Plan::Install => Ok(false),
            crate::install::live_ui::Plan::Nothing => Ok(true),
            crate::install::live_ui::Plan::Reload => {
                crate::install::live_ui::check(repo, head)?;
                match crate::install::live_ui::take(repo, head, &running) {
                    Ok(()) => {
                        self.ports.window.tell("ui-reload", serde_json::json!({ "commit": head }));
                        Ok(true)
                    }
                    Err(e) => {
                        eprintln!("cue: desk: the window's files of {head} couldn't be served, installing instead: {e}");
                        Ok(false)
                    }
                }
            }
        }
    }

    /// The commits made for item `id`, added to those it has (one per repository and round).
    pub(crate) fn save_made(&self, id: &str, made: &[(String, String)]) {
        if made.is_empty() {
            return;
        }
        self.finish_set(id, |i| {
            i.commit_in.extend(made.iter().cloned());
            i.commit = shas_of(&i.commit_in);
            if let Some(f) = i.finish.as_mut() {
                f.made = true;
                let on = made.iter().map(|(_, c)| c.clone()).collect::<Vec<_>>().join(" ");
                f.record(crate::desk::Ran { step: "commit".into(), ok: true, on, at: now_ms(), ..Default::default() });
            }
        });
    }

    /// Cue's tick for finishing items (every ~10 s and as a turn ends; the first after a restart too): commits that
    /// wait tried again, items the running Cue now has to check, installs followed, and the next install started
    /// once it's due.
    pub(crate) fn desk_finish_tick(&self) {
        // The install the Desk shows, whoever started it (desk/hub/landing/install_shown.rs): not held up by a tick.
        self.desk_install_watch();
        let Some(_claim) = Claim::take(self, "tick") else { return };
        // Items to check a follow-up fix landed for since, not in the app yet: back to waiting for the install (#1160).
        self.follow_ups_tick();
        self.finish_tick();
        // Pull requests open for review: read once a minute (desk/hub/landing/pr.rs).
        self.desk_pr_tick();
        // Folders left on an item's branch with nobody at work on it put back first, so one waiting may start there.
        self.desk_in_place_tick();
        self.desk_trees_catch_up();
        self.desk_old_copies_tick();
        self.taken_out_tick();
        // Circles the waits list has now told to their lead, gone ones let go (#250).
        self.circle_check();
        // Desks' leads that can't settle it: a band unanswered 15 minutes, a hold an hour past its till (#540).
        self.desk_to_user_tick();
        // The change feed: what time raises (a finishing stuck, a holder gone), then its backstop: rows past "sent" go
        // once the lead is free (desk/hub/lead/feed.rs).
        self.desk_feed_watch();
        self.desk_feed_tick();
        // Items queued for a session whose wait is up (desk/hub/turn/queue.rs), should its own timer have been lost.
        self.desk_queue_tick();
        // The lead's questions about items that have finished since: closed (#613).
        self.desk_close_finished_asks();
        // Cue's own project: every test run once main has moved since the last full run (desk/hub/landing/full_run.rs).
        self.full_run_tick();
    }
}

/// Whether `path` (relative to `folder`) was never in its main line: in no commit of it (a scratch or ignored file
/// lands nothing). False when git can't say.
pub(crate) fn never_in(folder: &str, path: &str) -> bool {
    git("", folder, &[], &["log", "-1", "--format=%H", "HEAD", "--", path]).is_some_and(|o| o.trim().is_empty())
}

/// Which part of its landing (#1127) a finishing item that stopped at `step` stopped in: "" for a wait, not a failure.
pub(crate) fn ran_part(step: &str) -> &'static str {
    match step {
        "check_failed" => "check",
        "error" | "word" | "conflict" => "commit",
        "pr_failed" | "pr_closed" => "push",
        "after_failed" => "after",
        "failed" | "rolled_back" => "install",
        _ => "",
    }
}

/// Its landing's steps as they ran (#1127), for a message: "Done: check \"Lint\", commit, push. Failed: …", the failed one
/// with its command and first error lines. "" when none ran.
pub(crate) fn ran_words(f: &Finish) -> String {
    let label = |r: &crate::desk::Ran| if r.name.is_empty() { r.step.clone() } else { format!("{} \"{}\"", r.step, r.name) };
    let ok: Vec<String> = f.ran.iter().filter(|r| r.ok).map(label).collect();
    let mut out = Vec::new();
    if !ok.is_empty() {
        out.push(format!("Done, not run again on a retry: {}.", ok.join(", ")));
    }
    if let Some(r) = f.failed() {
        let cmd = if r.cmd.is_empty() { String::new() } else { format!(", running `{}`", r.cmd) };
        let why = if r.why.is_empty() { "failed".to_string() } else { r.why.clone() };
        out.push(format!("Failed at {}{cmd}: {why}.", label(r)));
        if !r.said.is_empty() {
            out.push(format!("First error lines:\n{}", r.said));
        }
    }
    out.join("\n")
}

/// A finishing item as it's said DONE (or retried): its commit to be made, the main line and commit of an earlier
/// round (`before`) kept, so a round with nothing new still installs them.
pub(crate) fn begun(now: u64, before: Option<&Finish>) -> Finish {
    let (repo, commit) = before.map(|f| (f.repo.clone(), f.commit.clone())).unwrap_or_default();
    Finish { step: "commit".into(), at: now, repo, commit, ..Default::default() }
}
