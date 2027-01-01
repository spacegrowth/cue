//! Desk items worked on another machine (#500, docs/desk-remote-items-plan.md). The lead can start a new session for
//! an item on a machine (`ROUTE: #id -> new | on: <machine> | in: <folder there>`), or route it to a session already
//! there. As such a holder starts on it, Cue tells it to work on a branch of its own (`desk/<id>`) in its clone there,
//! made from the shared remote's main line, and never to push. At its DONE Cue, from this Mac:
//!
//! 1. looks at the machine: one that doesn't answer waits ("Machine not answering"), tried again each minute;
//! 2. finds the branch there with every change committed on it, else hands the item back saying what's missing;
//! 3. word-checks each of its own commits (past the main it started from), messages too, against this Desk's
//!    never-commit words, before anything leaves the machine;
//! 4. pushes the branch from there to the shared remote (never main), fetches it here and checks it's the same commit;
//! 5. puts it in a copy of its own here and in the landing line (desk/hub/landing/trees.rs), like any item: brought up
//!    to main, word-checked, checked, landed as one commit, then installed or to check.
//!
//! A clash or a failed check goes back to the session on the machine, which fixes its branch there and says DONE
//! again. A machine quiet for half an hour with an item on it is the lead's to ask you about.

use crate::desk::hub::core::desk::Effects;
use crate::desk::hub::landing::git::{because, git, git_said};
use crate::desk::hub::landing::main_line::main_checkout;
use crate::desk::hub::landing::tree_files::{exclude_trees, names_item, remove, rev, take_away};
use crate::desk::hub::landing::trees::TREES;
use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, ItemTree, RemoteWork};
pub(crate) use crate::desk::hub::landing::remote_place::*;

/// Why a remote item's DONE waits, as its row says.
pub(crate) const NOT_ANSWERING: &str = "Machine not answering";
pub(crate) const NO_BRANCH: &str = "Waiting for its branch";
/// How often a waiting DONE is tried again.
const RETRY_MS: u64 = 60_000;
/// Tries in a row a DONE that won't mend by itself gets before it asks you.
const STUCK_AFTER: u32 = 3;
/// How long a machine with an item on it may be quiet before the lead asks you: wait, or move the item.
pub(crate) const QUIET_ASK_MS: u64 = 30 * 60_000;

/// Where fetched branches are kept here, by item, until they land.
pub(super) fn fetched_ref(id: &str) -> String {
    format!("refs/cue/remote/{id}")
}


/// What a holder on another machine is told of its item's branch. `from`: the work last pushed from the machine its
/// last holder was on (#598), which it starts from.
pub(crate) fn remote_line(r: &RemoteWork, id: &str, from: Option<&RemoteWork>) -> String {
    if !r.base.is_empty() {
        return direct_line(r, id, from);
    }
    if is_own_copy_there(&r.folder, id) {
        return own_copy_line(r, id, from);
    }
    let line = format!(
        "You work on another machine: in {folder}, fetch {onto} from {remote} and make the branch {branch} from it \
         (git fetch {remote} && git switch -c {branch} {remote}/{onto}; if it's there already, switch to it and merge \
         {remote}/{onto}). Commit all your work on {branch}. Don't push, and don't change {onto}: at your DONE, Cue \
         checks it for words that must not go public, pushes {branch} from there, and lands it on {onto} like any item. \
         Say in your DONE which checks you ran and which you couldn't run there, and name your branch and its last \
         commit in it: {done}. Your fixes for #{id} go on {branch} too.",
        done = done_form(r, id),
        folder = r.folder,
        onto = r.onto,
        remote = r.remote,
        branch = r.branch,
    );
    let Some(f) = from else { return line };
    format!(
        "{line}\nIt moved here from {shown}: its work there was last pushed {when}, as {fb} (commit {sha}). Start from \
         it, not from {onto}: git fetch {remote} && git switch -c {branch} {remote}/{fb}, then merge {remote}/{onto}. \
         Anything not pushed stays on {shown}.",
        shown = crate::machines::display_name(&f.machine),
        when = pushed_when(f.pushed_at),
        fb = f.branch,
        sha = short(&f.sha),
        onto = r.onto,
        remote = r.remote,
        branch = r.branch,
    )
}

/// `remote_line` for a Desk that sends its main to each machine itself (#1020): the holder starts from `r.base` and
/// merges it to catch up; nothing is fetched from or pushed to GitHub.
fn direct_line(r: &RemoteWork, id: &str, from: Option<&RemoteWork>) -> String {
    let (folder, branch, base) = (&r.folder, &r.branch, &r.base);
    let start = if is_own_copy_there(folder, id) {
        format!("in {folder}: a copy of its own for #{id}, on the branch {branch}, made from {base}. Other items' sessions work in other copies, so keep all your work in this folder and on {branch}; don't switch branches.")
    } else {
        format!("in {folder}: make the branch {branch} from {base} (git switch -c {branch} {base}; if it's there already, switch to it and git merge {base}).")
    };
    let moved = match from {
        Some(f) => format!(
            " It moved here from {shown}: its work there was last saved {when} (commit {sha}), sent here as refs/cue/moved/{id}. Start from it: git merge refs/cue/moved/{id}. Anything newer stays on {shown}.",
            shown = crate::machines::display_name(&f.machine),
            when = pushed_when(f.pushed_at),
            sha = short(&f.sha),
        ),
        None => String::new(),
    };
    format!(
        "You work {start}{moved} {base} is this Desk's latest main, which Cue brings up to date before it sends you work; \
         to catch up, git merge {base}. Commit all your work on {branch}. Don't push, and don't change {onto}: at your \
         DONE, Cue checks it for words that must not go public, takes {branch} from there itself, and lands it on {onto} \
         like any item. Say in your DONE which checks you ran and which you couldn't run there, and name your branch and \
         its last commit in it: {done}. Your fixes for #{id} go on {branch} too.",
        onto = r.onto,
        done = done_form(r, id),
    )
}

/// Whether `folder` on a machine is item `id`'s own copy there (#679, remote_setup.rs `own_copy`), not a clone that
/// other sessions work in too.
pub(super) fn is_own_copy_there(folder: &str, id: &str) -> bool {
    folder.trim_end_matches('/').ends_with(&format!("/{TREES}/desk-{id}"))
}

/// `remote_line` for a holder in its item's own copy on the machine (#679): the branch is made there already.
fn own_copy_line(r: &RemoteWork, id: &str, from: Option<&RemoteWork>) -> String {
    let start = match from {
        Some(f) => format!(
            "It moved here from {shown}: its work there was last pushed {when}, as {fb} (commit {sha}). Start from it: \
             git fetch {remote} && git merge {remote}/{fb} && git merge {remote}/{onto}. Anything not pushed stays on {shown}.",
            shown = crate::machines::display_name(&f.machine),
            when = pushed_when(f.pushed_at),
            fb = f.branch,
            sha = short(&f.sha),
            remote = r.remote,
            onto = r.onto,
        ),
        None => format!("Bring it up to date first: git fetch {remote} && git merge {remote}/{onto}.", remote = r.remote, onto = r.onto),
    };
    format!(
        "You work on another machine, in {folder}: a copy of its own for #{id}, on the branch {branch}, made from \
         {remote}/{onto}. Other items' sessions work in other copies on that machine, so keep all your work in this \
         folder and on {branch}; don't switch branches. {start} Commit all your work on {branch}. Don't push, and don't \
         change {onto}: at your DONE, Cue checks it for words that must not go public, pushes {branch} from there, and \
         lands it on {onto} like any item. Say in your DONE which checks you ran and which you couldn't run there, and \
         name your branch and its last commit in it: {done}. Your fixes for #{id} go on {branch} too.",
        folder = r.folder,
        branch = r.branch,
        remote = r.remote,
        onto = r.onto,
        done = done_form(r, id),
    )
}

/// What item work `r`'s branch is compared with on its machine: the main Cue sent there (#1020), else `there`'s main.
fn base_there(r: &RemoteWork, there: &str) -> String {
    if r.base.is_empty() { format!("{there}/{}", r.onto) } else { r.base.clone() }
}

/// When work was pushed (ms), as a holder or the lead is told: "4 min ago", "2 h ago".
pub(crate) fn pushed_when(at: u64) -> String {
    let mins = now_ms().saturating_sub(at) / 60_000;
    if mins < 60 { format!("{} min ago", mins.max(1)) } else { format!("{} h ago", mins / 60) }
}

/// The DONE line a holder of item `id` on another machine says (#596): its branch and the last commit on it, which
/// Cue checks is the one it pushes and fetches.
pub(crate) fn done_form(r: &RemoteWork, id: &str) -> String {
    format!("DONE: #{id} | branch: {b} | commit: <its last commit in full, from git rev-parse {b}>", b = r.branch)
}

/// The remote main checkout `repo`'s branch `onto` is pushed to: its own setting, else "origin", else the only one.
pub(crate) fn remote_of(machine: &str, repo: &str, onto: &str) -> Option<String> {
    if let Some(r) = git(machine, repo, &[], &["config", &format!("branch.{onto}.remote")]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && s != ".") {
        return Some(r);
    }
    let all = git(machine, repo, &[], &["remote"])?;
    let all: Vec<&str> = all.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if all.contains(&"origin") {
        return Some("origin".into());
    }
    (all.len() == 1).then(|| all[0].to_string())
}

impl Hub {
    /// You chose where item `id`'s session starts (#597), on its page before it started: `machine` ("" for this Mac),
    /// one the Desk has a folder on. The item as shown.
    pub(crate) fn desk_start_on(&self, id: &str, machine: &str) -> Result<DeskItem, String> {
        let machine = machine.trim();
        let fx = self.write(|st| -> Result<Effects, String> {
            let it = st.desk.item(id).ok_or("no such item")?;
            if it.holder.is_some() || matches!(it.state.as_str(), "done" | "dropped") {
                return Err("it has started already: it stays where it is".into());
            }
            if !machine.is_empty() {
                let shown = crate::machines::get(machine).map(|m| crate::machines::display_name(&m.name)).ok_or_else(|| format!("Cue has no machine called {machine}"))?;
                if desk_folder_on(st, &it.project, machine).is_none() {
                    return Err(format!("set the folder of this repository's clone on {shown} in the Desk's settings first"));
                }
            }
            let it = st.desk.item_mut(id).ok_or("no such item")?;
            it.start_on = Some(machine.to_string());
            it.on_machine = None;
            it.start_failed.clear();
            Ok(Effects { items: vec![id.to_string()], ..Default::default() })
        })?;
        self.desk_done(fx);
        self.item_shown(id).ok_or_else(|| "no such item".into())
    }

    /// Items in `fx` that just went to work with a holder on another machine, in a project whose items land from
    /// copies: each told to work on a branch of its own there, which lands at its DONE. Before its holder's message
    /// goes, that machine's copy is brought up to the landing machine's main straight over Cue's link (#1020,
    /// lands_on.rs), off this thread, so it starts from the latest work without anything sent to GitHub. In a Desk that
    /// lands on another machine, holders on this Mac work the same way. Run as the Desk's changes are saved (with
    /// `desk_trees`), before the holder's message goes.
    pub(crate) fn desk_remote_starts(&self, fx: &mut Effects) {
        // Moved to another holder (here, or on another machine or folder): its old branch there is no longer its work.
        let moved: Vec<String> = self.read(|st| fx.items.iter().filter(|id| st.desk.item(id).is_some_and(|i| i.state == "working" && !holder_has(st, i))).cloned().collect());
        for id in moved {
            self.remote_drop(&id);
        }
        self.read(|st| rebriefed_there(st, fx));
        let mut asked = self.read(|st| remote_starts_of(st, &fx.items));
        let here = self.read(|st| crate::desk::hub::landing::lands_on::here_starts_of(st, fx));
        asked.extend(here.into_iter().map(|(id, project, folder, to)| (id, project, String::new(), folder, to)));
        for (id, project, machine, folder, to) in asked {
            let repo = self.read(|st| st.desk.item(&id).and_then(|i| i.in_repo.clone()));
            let Some((onto, remote, at)) = self.remote_branch_for(&project, repo.as_ref()) else { continue };
            // On the landing machine its main line is right there; anywhere else, the landing machine's main as sent. By
            // pull request (#1542): the remote's main, fetched there; nothing is sent from here.
            let base = if self.remote_by_pr(&project, repo.as_ref(), None) {
                String::new()
            } else if machine == at {
                onto.clone()
            } else {
                crate::desk::hub::landing::lands_on::landed_ref(&onto)
            };
            let r = RemoteWork { machine: machine.clone(), folder: folder.clone(), branch: format!("desk/{id}"), remote: remote.clone(), onto: onto.clone(), base, ..Default::default() };
            // Moved from a machine that pushed its work (#598): it starts from that, taken off the item.
            let set = self.write(|st| {
                let it = st.desk.item_mut(&id).filter(|i| i.remote.is_none())?;
                it.remote = Some(r.clone());
                Some(it.pushed_before.take())
            });
            let Some(from) = set else { continue };
            // Who merges its pull request, on a Desk landing by one (#2013).
            let who = self.remote_lands(&project, repo.as_ref(), None).map_or("", |(_, l)| crate::desk::hub::landing::pr_stand::who_merges(l.how));
            let line = remote_line(&r, &id, from.as_ref()) + &self.remote_tests_line(&project, repo.as_ref()) + who;
            let text = held_start_text(fx, &to, &id, &line);
            let moved = from.is_some();
            let (desk, m, f) = (project.clone(), machine.clone(), folder.clone());
            self.later(0, move |h| {
                if moved && h.desk_send_moved(&desk, &id, &m, &f).is_none() {
                    eprintln!("cue: desk: #{id}'s earlier work wasn't sent to {m}");
                }
                h.desk_sync_then_send((id, desk, m, f, to, text));
            });
        }
        self.desk_reads_main(fx);
    }

    /// What a holder on another machine is told of testing when the item lands in Cue's own source on this Mac
    /// (#1427): the tests for what it changed and the code check, as a holder here is (copies.rs `card_tests_line`).
    /// Its copy there was never told, so four landings in one night failed the code check.
    fn remote_tests_line(&self, project: &str, repo: Option<&crate::desk::InRepo>) -> String {
        let own = self.landing_place_for(project, repo).is_ok_and(|p| p.machine.is_empty() && crate::desk::hub::lead::checks::builds_this_cue(&p.folder));
        if !own {
            return String::new();
        }
        format!(" Before you say done, run tests/run.sh card there: it runs the tests for what you changed.{}", crate::desk::copies::CODE_CHECK_LINE)
    }

    /// Whether Desk `project`'s items on another machine work on a branch of their own there, landed by the Desk at
    /// their DONE (not by pull request, nor by you): the main line's branch, the remote its main checkout here is
    /// pushed to ("" when none: nothing goes there now, #1020), and the machine it lands on ("" for this Mac). However
    /// its items work on this Mac (#1019): in the shared folder too, else a DONE there went to check with nothing of it.
    pub(crate) fn remote_branch_of(&self, project: &str) -> Option<(String, String, String)> {
        self.remote_branch_for(project, None)
    }

    /// `remote_branch_of`, for an item routed to another repository on this Mac (`repo`, #1182): that repository's main
    /// line here, landed as its own project lands.
    pub(crate) fn remote_branch_for(&self, project: &str, repo: Option<&crate::desk::InRepo>) -> Option<(String, String, String)> {
        self.remote_branch_by(project, repo, None)
    }

    /// `remote_branch_for` for item `id` that said DONE: how it lands and on which machine, as its answer says (#1334).
    /// A Desk that lands by pull request (#1542, remote_pr.rs) gives a branch too, pushed from the machine at DONE: its
    /// remote is the one its main line is pushed to, read where the Desk's folder is.
    fn remote_branch_by(&self, project: &str, repo: Option<&crate::desk::InRepo>, id: Option<&str>) -> Option<(String, String, String)> {
        let (p, l) = self.remote_lands(project, repo, id)?;
        if l.how == "owner" {
            return None;
        }
        // By pull request onto this Mac (#1841): its Desk's branch for finished work, as an item worked here goes there;
        // the holder starts from it as the remote has it, and its pull request goes into it.
        let line = crate::desk::hub::answer::desk_onto(repo.map_or(project, |r| r.project.as_str()));
        let onto = if p.machine.is_empty() && crate::desk::lands::by_pr(l.how) && !line.is_empty() { line } else { p.onto.clone() };
        let remote = if p.machine.is_empty() || crate::desk::lands::by_pr(l.how) { remote_of(&p.machine, &p.folder, &onto).or_else(|| remote_of(&p.machine, &p.folder, &p.onto)).unwrap_or_default() } else { String::new() };
        Some((onto, remote, p.machine))
    }

    /// Where Desk `project`'s items land and how (item `id`'s answer, when it said DONE).
    pub(super) fn remote_lands(&self, project: &str, repo: Option<&crate::desk::InRepo>, id: Option<&str>) -> Option<(crate::desk::hub::landing::lands_on::Place, crate::desk::lands::Lands)> {
        let p = match (id, repo) {
            (Some(id), None) => self.item_landing_place(id, project).ok()?,
            _ => self.landing_place_for(project, repo).ok()?,
        };
        let lands_project = repo.map_or(project, |r| r.project.as_str());
        let folder = if p.machine.is_empty() { p.folder.as_str() } else { "" };
        let l = match id {
            Some(id) => self.item_landing(id, lands_project, folder, ""),
            None => crate::desk::hub::answer::desk_lands(lands_project, folder),
        };
        Some((p, l))
    }

    /// Whether Desk `project`'s items (item `id`'s, when it said DONE) land by pull request (#1542): one on another
    /// machine is pushed from there and its pull request opened from here (remote_pr.rs), never landed here.
    pub(crate) fn remote_by_pr(&self, project: &str, repo: Option<&crate::desk::InRepo>, id: Option<&str>) -> bool {
        self.remote_lands(project, repo, id).is_some_and(|(_, l)| crate::desk::lands::by_pr(l.how))
    }

    /// The folder a new session for item `id` starts in on a machine (#679): a copy of its own in the Desk's clone
    /// `folder` there, on its branch, when the Desk's items work in copies (however they land: from here, by pull
    /// request or by you) or land from here at all (#1019: in the shared folder too); else the clone. Two items on one
    /// machine never share a folder, so one's work can't land under the other's name. Copies there of closed items
    /// whose sessions are gone are cleared as it's made. Err: why it can't start, as the item says.
    pub(crate) fn remote_start_dir(&self, project: &str, id: &str, machine: &str, folder: &str) -> Result<String, String> {
        let code = self.read(|st| st.desk.item(id).is_some_and(|i| !crate::desk::hub::landing::no_code::rules_out(i)));
        if !code {
            return Ok(folder.to_string());
        }
        let keep = self.read(|st| copies_kept_on(st, machine, id));
        let branch = format!("desk/{id}");
        // Routed to another repository (#1182): its clone there, from that repository's main here.
        let repo = self.read(|st| st.desk.item(id).and_then(|i| i.in_repo.clone()));
        // The Desk lands it (#1020): the copy is cut from the landing machine's main, sent there first over Cue's link.
        // By pull request (#1542): from the remote's main, below.
        if let Some((onto, _, at)) = self.remote_branch_for(project, repo.as_ref()).filter(|_| !self.remote_by_pr(project, repo.as_ref(), None)) {
            let there = remote_of(machine, folder, &onto).unwrap_or_default();
            let from = if machine == at {
                onto.clone()
            } else {
                match self.sync_to(project, repo.as_ref(), machine, folder) {
                    Ok(Some(r)) => r,
                    Ok(None) => onto.clone(),
                    Err(e) if there.is_empty() => return Err(format!("Cue couldn't bring {} up to the latest main: {e}", if machine.is_empty() { "this Mac".to_string() } else { crate::machines::display_name(machine) })),
                    Err(e) => {
                        eprintln!("cue: desk: #{id} starts from {there}/{onto}: {e}");
                        format!("{there}/{onto}")
                    }
                }
            };
            return crate::desk::hub::landing::remote_setup::own_copy(machine, folder, id, &branch, &there, &from, &keep);
        }
        // By pull request or by you, in copies: cut from the shared remote's main, as before.
        let Some(local) = repo.as_ref().map(|r| r.repo.clone()).or_else(|| self.desk_folder(project)) else { return Ok(folder.to_string()) };
        let lands_project = repo.as_ref().map_or(project, |r| r.project.as_str());
        let Some((repo, onto)) = main_checkout(&local).filter(|(_, b)| !b.is_empty()) else { return Ok(folder.to_string()) };
        if crate::desk::hub::answer::desk_lands(lands_project, &repo).at != "copy" {
            return Ok(folder.to_string());
        }
        let Some(there) = remote_of(machine, folder, &onto).or_else(|| remote_of("", &repo, &onto)) else { return Ok(folder.to_string()) };
        crate::desk::hub::landing::remote_setup::own_copy(machine, folder, id, &branch, &there, &format!("{there}/{onto}"), &keep)
    }

    /// Item `id`, said DONE by a holder on another machine with no branch work set up for it (started before its
    /// Desk landed such work from the shared folder, #1019): set up now, on `desk/<id>` in its holder's folder there,
    /// with the branch and commit its DONE named, so it lands here like any such item instead of going to check with
    /// nothing of it here. Nothing for a plan or doc, or a Desk that doesn't land its items itself.
    pub(crate) fn remote_adopt(&self, id: &str) {
        let found = self.read(|st| {
            let it = st.desk.item(id).filter(|i| i.remote.is_none() && i.tree.is_none() && i.copy_on.is_none() && i.state == "finishing")?;
            if crate::desk::hub::landing::no_code::rules_out(it) {
                return None;
            }
            let s = st.sessions.get(it.holder.as_ref()?.to()).filter(|s| !s.origin.machine.is_empty() && !s.origin.cwd.is_empty())?;
            let said = it.no_code.names.clone().or_else(|| it.said.iter().rev().find_map(|x| crate::desk::parse::done_names(&x.text, id))).unwrap_or_default();
            Some((it.project.clone(), it.in_repo.clone(), s.origin.machine.clone(), s.origin.cwd.clone(), said))
        });
        let Some((project, repo, machine, folder, (said_branch, said_commit))) = found else { return };
        // It said DONE: as its answer says (#1334).
        let Some((onto, remote, _)) = self.remote_branch_by(&project, repo.as_ref(), Some(id)) else { return };
        // From the main Cue sent there (#1020), when its session said its files land after all (no_code.rs).
        let landed = crate::desk::hub::landing::lands_on::landed_ref(&onto);
        let sent = self.read(|st| st.desk.item(id).is_some_and(|i| i.no_code.land)) && !self.remote_by_pr(&project, repo.as_ref(), Some(id));
        let base = if sent && git(&machine, &folder, &[], &["rev-parse", "-q", "--verify", &landed]).is_some() { landed } else { String::new() };
        let r = RemoteWork { machine, folder, branch: format!("desk/{id}"), remote, onto, said_branch, said_commit, base, ..Default::default() };
        let it = self.desk_saving(|| {
            let it = self.write(|st| {
                let i = st.desk.item_mut(id).filter(|i| i.remote.is_none())?;
                i.remote = Some(r);
                Some(i.clone())
            });
            it.inspect(crate::db::desk_put_item)
        });
        if it.is_some() {
            self.changed();
        }
    }

    /// Item `id`'s DONE, when its work is on another machine: pushed from there, fetched here and put in the landing
    /// line, or waiting (said on it, tried again by the tick), or back to its holder. False: not such an item.
    pub(crate) fn desk_remote_done(&self, id: &str) -> bool {
        let Some(it) = self.read(|st| st.desk.item(id).cloned()) else { return false };
        let Some(r) = it.remote.clone() else { return false };
        // Its holder isn't the one on that machine any more (moved): its work is where the holder is now.
        if !self.read(|st| holder_has(st, &it)) {
            self.remote_drop(id);
            return false;
        }
        // Fetched, its check here cut short (a quit): run again on what was fetched (#1434), not fetched again.
        if crate::desk::hub::landing::code_first::remote_check_left(&it) {
            self.desk_code_first(id);
            return true;
        }
        if it.state != "finishing" || !it.finish.as_ref().is_some_and(|f| f.step == "commit") {
            return true;
        }
        let now = now_ms();
        // A tick's retry waits a minute; a DONE said since the last try goes at once.
        let done_at = it.finish.as_ref().map(|f| f.at).unwrap_or(0);
        if !r.wait.is_empty() && done_at <= r.tried_at && now < r.tried_at + RETRY_MS {
            return true;
        }
        self.remote_set(id, |r| r.tried_at = now);
        let Some((there, range)) = self.remote_ready(&it, &r) else { return true };
        if !self.remote_clean(&it, &r, &there, &range) {
            return true;
        }
        // A Desk that lands by pull request (#1542): pushed from there and its pull request opened, never landed here.
        if self.remote_by_pr(&it.project, it.in_repo.as_ref(), Some(id)) {
            self.remote_pr(&it, &r, &there);
            return true;
        }
        // A Desk that lands on another machine (#1020): landed there, not here.
        if self.desk_land_there(&it, &r) {
            return true;
        }
        // Where its branch left the main line there (#691): its own changes are from there, as the word check read them.
        // With main sent there (#1020), the later of where it left that and where it left the remote's main: a holder
        // that made its branch from the remote's main all the same keeps that main's own commits out of its changes.
        let tip = format!("refs/heads/{}", r.branch);
        let met = |b: &str| git(&r.machine, &r.folder, &[], &["merge-base", b, &tip]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let fork = match (met(&base_there(&r, &there)), if r.base.is_empty() { None } else { met(&format!("{there}/{}", r.onto)) }) {
            (Some(a), Some(b)) if a != b && git(&r.machine, &r.folder, &[], &["merge-base", "--is-ancestor", &a, &b]).is_some() => Some(b),
            (a, b) => a.or(b),
        };
        if let Some((repo, onto, sha)) = self.remote_pushed(&it, &r, now) {
            self.remote_to_line(&it, &r, (&repo, &onto, &sha), &there, fork.as_deref());
        }
        true
    }

    /// Steps 1 and 2 of a DONE there: the machine answers, and its branch is there with everything committed on it.
    /// Its remote there and the range of its own commits; None: said on the item (or nothing to push, checked as such).
    fn remote_ready(&self, it: &DeskItem, r: &RemoteWork) -> Option<(String, String)> {
        let (m, dir, branch) = (r.machine.as_str(), r.folder.as_str(), r.branch.as_str());
        if !m.is_empty() && crate::safe_git::on_machine(m, "echo ok").is_err() {
            self.remote_wait(&it.id, NOT_ANSWERING);
            return None;
        }
        let shown = if m.is_empty() { "this Mac".to_string() } else { crate::machines::display_name(m) };
        let Some(head) = git(m, dir, &[], &["rev-parse", "-q", "--verify", &format!("refs/heads/{branch}")]).map(|h| h.trim().to_string()) else {
            self.remote_missing(it, &format!("Cue can't find the branch {branch} in {dir} on {shown}. Make it there from {}/{} as you were told, commit your work on it, and say {}", r.remote, r.onto, done_form(r, &it.id)));
            return None;
        };
        let loose = git(m, dir, &[], &["status", "--porcelain", "--untracked-files=normal"]).unwrap_or_default();
        let on = git(m, dir, &[], &["symbolic-ref", "--short", "-q", "HEAD"]).map(|s| s.trim().to_string()).unwrap_or_default();
        if on == branch && !loose.trim().is_empty() {
            let files: Vec<&str> = loose.lines().filter_map(|l| l.get(3..)).take(5).collect();
            self.remote_back(it, &format!("Not landed: some of its work on {shown} isn't committed ({}). Commit it on {branch} and say DONE again", files.join(", ")));
            return None;
        }
        // The remote there: the branch's own, else the main line's.
        let there = remote_of(m, dir, &r.onto).unwrap_or_else(|| r.remote.clone());
        let from = base_there(r, &there);
        let range = format!("{from}..refs/heads/{branch}");
        let Some(count) = git(m, dir, &[], &["rev-list", "--count", &range]).and_then(|n| n.trim().parse::<u32>().ok()) else {
            self.remote_back(it, &format!("Not landed: Cue can't compare {branch} with {from} in {dir} on {shown}. Merge {from} into it there and say DONE again"));
            return None;
        };
        // Nothing past the main line: nothing in the repo changed, so it's to check as any such item.
        if count == 0 {
            self.remote_set(&it.id, |r| r.wait.clear());
            self.desk_finish_shared(&it.id);
            return None;
        }
        if !self.remote_named(it, r, &head) {
            return None;
        }
        Some((there, range))
    }

    /// Step 3, there, before anything leaves the machine: the word check (push_check.rs: no never-commit word nor your
    /// name in a message, an author or an added line) of its own commits, past the main it started from (#1038: main's
    /// older commits, not pushed yet, are checked before main is pushed, not held against this item), and no email git
    /// made up from the machine. False: handed back to its holder.
    fn remote_clean(&self, it: &DeskItem, r: &RemoteWork, there: &str, range: &str) -> bool {
        let (m, dir, branch) = (r.machine.as_str(), r.folder.as_str(), r.branch.as_str());
        let project = self.read(|st| st.desk.project_of(&it.project).to_string());
        // Routed to another repository (#1182): its words too, as its landing here checks them.
        let words = crate::desk::hub::landing::other_repo::never_words(&project, it);
        // As long as one step of its Desk's checks may run (Limits, #1976).
        let caps = crate::desk::lands::caps_for(&it.project);
        let checked = crate::desk::hub::landing::push_check::own_allowed_words(m, dir, &words, there, &base_there(r, there), &format!("refs/heads/{branch}"));
        drop(caps);
        if let Err(e) = checked {
            self.remote_back(it, &format!("{e}. Every commit of its own on {branch} there lands, so take each out of the branch's history (amend or rebase it, not a new commit on top; set user.name and user.email there for an author) and say DONE again"));
            return false;
        }
        if let Some(e) = guessed_email(m, dir, range) {
            self.remote_back(it, &format!("Not pushed: a commit on {branch} has the email \"{e}\", which git made up from the machine. Set user.email there, redo those commits (git rebase --reset-author), and say DONE again"));
            return false;
        }
        true
    }

    /// Step 4: fetched here straight from the machine and compared (#1019; every Desk since #1020: nothing is pushed
    /// to GitHub). The main checkout here, its branch and the commit; None: said on the item.
    fn remote_pushed(&self, it: &DeskItem, r: &RemoteWork, now: u64) -> Option<(String, String, String)> {
        let (m, dir, branch, id) = (r.machine.as_str(), r.folder.as_str(), r.branch.as_str(), it.id.as_str());
        let Some(sha) = git(m, dir, &[], &["rev-parse", &format!("refs/heads/{branch}")]).map(|s| s.trim().to_string()) else {
            self.remote_wait(id, NOT_ANSWERING);
            return None;
        };
        // Routed to another repository (#1182): fetched into that one.
        let Some(local) = it.in_repo.as_ref().map(|r| r.repo.clone()).or_else(|| self.desk_folder(&it.project)) else {
            self.remote_stuck(id, "Cue can't find this Desk's repository here");
            return None;
        };
        let Some((repo, onto)) = main_checkout(&local).filter(|(_, b)| !b.is_empty()) else {
            self.remote_stuck(id, "The main checkout here isn't on a branch");
            return None;
        };
        let shown = crate::machines::display_name(m);
        // Fetched here straight from the machine (#1019, and for every Desk since #1020): nothing of it goes to GitHub,
        // where a branch made from this Desk's latest main would publish main's unpushed work with it.
        if let Err(e) = self.fetch_from_machine(&repo, m, dir, branch, id) {
            self.remote_stuck(id, &because(format!("{NO_BRANCH}: not fetched here from {shown}"), &e));
            return None;
        }
        self.remote_set(id, |r| (r.sha, r.pushed_at) = (sha.clone(), now));
        if rev(&repo, &fetched_ref(id)).as_deref() != Some(sha.as_str()) || (!r.said_commit.is_empty() && !sha.starts_with(&r.said_commit)) {
            self.remote_stuck(id, &format!("{NO_BRANCH}: the {branch} fetched isn't the commit on {shown}"));
            return None;
        }
        Some((repo, onto, sha))
    }

    /// Item `id`'s `branch` in the clone `dir` on `machine` fetched into `repo` here as its fetched ref, over ssh to
    /// the machine itself (the connection Cue shares with it), nothing sent anywhere else (#1019).
    pub(super) fn fetch_from_machine(&self, repo: &str, machine: &str, dir: &str, branch: &str, id: &str) -> Result<(), String> {
        // This Mac's own folder (#1020: a holder here in a Desk that lands elsewhere, moved back) is read as it is.
        let url = if machine.is_empty() {
            dir.to_string()
        } else {
            let host = crate::machines::get(machine).map(|m| m.host).ok_or_else(|| format!("Cue doesn't know a machine called {machine}"))?;
            format!("{host}:{dir}")
        };
        let mut cmd = std::process::Command::new(crate::safe_git::git_bin());
        cmd.args(["-C", repo, "fetch", "-q", "--no-tags", &url, &format!("+refs/heads/{branch}:{}", fetched_ref(id))]);
        crate::desk::hub::landing::lands_on::link_env(&mut cmd);
        let out = self.net_run(&mut cmd)?;
        if out.status.success() {
            return Ok(());
        }
        Err(crate::safe_git::last_words(&String::from_utf8_lossy(&out.stderr)))
    }

    /// Step 5: a copy of its own here (`repo`, onto `onto`), on the fetched commit `sha`, and into the landing line.
    /// `fork`: where its branch left the main line on the machine.
    fn remote_to_line(&self, it: &DeskItem, r: &RemoteWork, (repo, onto, sha): (&str, &str, &str), there: &str, fork: Option<&str>) {
        let id = it.id.as_str();
        let Some(base) = landing_base(repo, onto, sha, fork) else {
            self.remote_back(it, &format!("Not landed: {} shares no history with {onto} here. Make it from {there}/{} and say DONE again", r.branch, r.onto));
            return;
        };
        // More of it, made after it landed (#2103): only what's past what landed.
        let base = it.late.as_ref().and_then(|l| crate::desk::hub::landing::late::late_base(repo, onto, sha, &l.from)).unwrap_or(base);
        let t = match self.remote_copy(it, repo, sha, &base) {
            Ok(t) => t,
            Err(e) => return self.remote_stuck(id, &format!("Cue couldn't make its copy here: {e}")),
        };
        let landed = self.finish_set(id, |i| {
            i.tree = Some(t);
            if let Some(r) = i.remote.as_mut() {
                (r.wait, r.fails) = (String::new(), 0);
            }
            // Cue's own source: the Desk's landing check on this copy first, as for an item worked here (#1434).
            let first = crate::desk::hub::landing::code_first::code_first(i);
            if let Some(f) = i.finish.as_mut() {
                f.wait = String::new();
                if !first {
                    f.step = "line".into();
                }
            }
        });
        if landed.is_some() {
            self.desk_code_first(id);
        }
    }

    /// Item `it`'s fetched work (`sha`) in a copy of its own in `repo` (`remote-<id>`, made again each round), from `base`.
    fn remote_copy(&self, it: &DeskItem, repo: &str, sha: &str, base: &str) -> Result<ItemTree, String> {
        let branch = format!("desk/{}", it.id);
        if let Some(old) = it.tree.as_ref() {
            remove(old);
        }
        exclude_trees(repo);
        let _ = git("", repo, &[], &["worktree", "prune"]);
        // What was fetched for items no longer open (closed mid-finish, say) goes.
        let open: Vec<String> = self.read(|st| st.desk.items.iter().filter(|i| i.state != "done" && (i.remote.is_some() || i.pushed_before.is_some())).map(|i| i.id.clone()).collect());
        let fetched = git("", repo, &[], &["for-each-ref", "--format=%(refname)", "refs/cue/remote/"]).unwrap_or_default();
        for name in fetched.lines().map(str::trim).filter(|n| n.strip_prefix("refs/cue/remote/").is_some_and(|x| !open.iter().any(|o| o == x))) {
            let _ = git("", repo, &[], &["update-ref", "-d", name]);
        }
        let path = format!("{repo}/{TREES}/remote-{}", it.id);
        if std::path::Path::new(&path).exists() {
            take_away(repo, &path);
        }
        // A kept copy of it set aside here still holding its branch lets go first (#1989): its work stays in it.
        crate::desk::hub::landing::went_on::free_from_kept(repo, &branch);
        git_said("", repo, &[], &["worktree", "add", "-q", "-B", &branch, &path, sha])?;
        // In Cue's own source, its work is checked here before the landing line, as an item worked here is (#1434).
        let card_tests = crate::desk::hub::lead::checks::builds_this_cue(repo);
        Ok(ItemTree { repo: repo.to_string(), path, branch, base: base.to_string(), slot: 0, keep: false, addon_of: String::new(), in_place: false, main_line: String::new(), landed: String::new(), landed_work: String::new(), card_tests, onto: String::new(), line_changed: false, from_remote: false, start: String::new() })
    }

    /// Item `id`'s remote work forgotten (its holder moved): its copy here of that work goes, and what was fetched.
    fn remote_drop(&self, id: &str) {
        let old = self.desk_saving(|| {
            let it = self.write(|st| {
                let i = st.desk.item_mut(id).filter(|i| i.remote.is_some())?;
                // Work pushed from there: its next holder starts from it (#598), its fetched commit kept here for that.
                if let Some(r) = i.remote.take().filter(|r| r.pushed_at > 0 && !r.sha.is_empty()) {
                    i.pushed_before = Some(r);
                }
                let t = i.tree.take_if(|t| is_remote_copy(t, id));
                Some((i.clone(), t))
            });
            if let Some((i, _)) = &it {
                crate::db::desk_put_item(i);
            }
            it
        });
        let Some((_, t)) = old else { return };
        if let Some(t) = t {
            remove(&t);
        }
        self.changed();
    }

    /// `f` done to item `id`'s remote work, saved.
    pub(super) fn remote_set(&self, id: &str, f: impl FnOnce(&mut RemoteWork)) {
        let it = self.desk_saving(|| {
            let it = self.write(|st| {
                let i = st.desk.item_mut(id)?;
                f(i.remote.as_mut()?);
                Some(i.clone())
            });
            it.inspect(crate::db::desk_put_item)
        });
        if it.is_some() {
            self.changed();
        }
    }

    /// Item `id`'s DONE waits on `why` (said on it), tried again by the tick a minute on.
    pub(super) fn remote_wait(&self, id: &str, why: &str) {
        let why = why.to_string();
        let w = why.clone();
        self.remote_set(id, |r| r.wait = w);
        self.finish_fin(id, |f| f.wait = why);
    }

    /// Item `it` back to its holder on the machine with `question`, at work again: its next DONE goes at once. Its
    /// machine is brought up to its Desk's latest main as the message goes (core/desk.rs `desk_send_out`).
    pub(super) fn remote_back(&self, it: &DeskItem, question: &str) {
        self.remote_set(&it.id, |r| (r.wait, r.fails) = (String::new(), 0));
        self.finish_back(it, question, "remote", "", true);
    }

    /// Whether item `it`'s DONE named its branch and last commit, and that commit is `head`, its branch's head there
    /// (#596). A DONE naming none goes back to its holder with the line to say; another branch or commit waits for its
    /// branch, tried again by the tick, and its holder is told once what Cue found.
    fn remote_named(&self, it: &DeskItem, r: &RemoteWork, head: &str) -> bool {
        let shown = crate::machines::display_name(&r.machine);
        if r.said_commit.is_empty() {
            self.remote_back(it, &format!("Not landed: your DONE didn't name the last commit on {}. Say it as {}", r.branch, done_form(r, &it.id)));
            return false;
        }
        let branch_ok = r.said_branch.is_empty() || r.said_branch == r.branch;
        if branch_ok && r.said_commit.len() >= 7 && head.starts_with(&r.said_commit) {
            return true;
        }
        let named = if branch_ok { format!("commit {}", r.said_commit) } else { format!("branch {}", r.said_branch) };
        self.remote_missing(it, &format!("your DONE names {named}, but {} on {shown} is at {}. Commit your work on {}, and say {}", r.branch, short(head), r.branch, done_form(r, &it.id)));
        false
    }

    /// Item `it`'s branch there isn't (yet) the one its DONE names, or isn't there (#596): it waits for its branch,
    /// tried again by the tick (asking you after `STUCK_AFTER` tries), and its holder is told `what` once.
    fn remote_missing(&self, it: &DeskItem, what: &str) {
        let told = it.remote.as_ref().is_some_and(|r| r.fails > 0);
        self.remote_stuck(&it.id, &format!("{NO_BRANCH}: {}", what.split(". ").next().unwrap_or(what)));
        let Some(h) = it.holder.clone().filter(|_| !told) else { return };
        let mut fx = Effects::default();
        fx.sends.push(crate::desk::hub::core::desk::kinded((h.to().to_string(), format!("Desk item #{} ({}) waits for its branch: {what}. Cue tries again each minute.", it.id, it.title)), crate::sessions::Kind::Route));
        self.desk_done(fx);
    }

    /// Item `id`'s DONE stopped on `why`, which a minute won't mend by itself (a push refused, a fetch here failing):
    /// tried again by the tick, and after `STUCK_AFTER` tries in a row it stops and asks you.
    pub(super) fn remote_stuck(&self, id: &str, why: &str) {
        // No connection (#2126): it only waits, however long, and nobody is asked.
        if crate::reach::no_connection(why) {
            return self.remote_wait(id, crate::desk::hub::landing::no_link::WAITS);
        }
        let fails = self.write(|st| st.desk.item_mut(id).and_then(|i| i.remote.as_mut()).map(|r| r.fails + 1)).unwrap_or(0);
        if fails < STUCK_AFTER {
            self.remote_set(id, |r| r.fails = fails);
            return self.remote_wait(id, why);
        }
        self.remote_set(id, |r| (r.wait, r.fails) = (String::new(), 0));
        self.finish_ask(id, "remote", &format!("{why} (Cue tried {STUCK_AFTER} times)"), "");
    }

    /// Session `sid`'s turn ended saying `text` (#598): each item it holds at work on another machine that answers has
    /// its branch pushed from there and fetched here, off this thread, so its work isn't only on that machine and its
    /// next holder can start from it. Not for an item this turn says DONE on: its DONE pushes it.
    pub(crate) fn desk_remote_stops(&self, sid: &str, text: &str) {
        let ids: Vec<String> = self.read(|st| {
            st.desk
                .items
                .iter()
                .filter(|i| i.state == "working" && i.holder.as_ref().is_some_and(|h| h.is(sid)) && holder_has(st, i))
                .filter(|i| i.remote.as_ref().is_some_and(|r| crate::hub::machine_quiet_since(st, &r.machine).is_none()))
                .map(|i| i.id.clone())
                .filter(|id| !text.contains(&format!("DONE: #{id}")))
                .collect()
        });
        for id in ids {
            self.later(0, move |h| h.remote_stop_push(&id));
        }
    }

    /// Item `id`'s branch on its machine pushed at a stop (#598), when it has new commits past the main line: checked
    /// as at DONE first (no never-commit word, no made-up email). Nothing to say when it can't go: it stays on the
    /// machine, and its DONE says why.
    fn remote_stop_push(&self, id: &str) {
        let Some(it) = self.read(|st| st.desk.item(id).filter(|i| i.state == "working" && holder_has(st, i)).cloned()) else { return };
        let Some(r) = it.remote.clone() else { return };
        let (m, dir, branch) = (r.machine.as_str(), r.folder.as_str(), r.branch.as_str());
        let Some(head) = git(m, dir, &[], &["rev-parse", "-q", "--verify", &format!("refs/heads/{branch}")]).map(|h| h.trim().to_string()).filter(|h| !h.is_empty()) else { return };
        if head == r.sha {
            return;
        }
        let there = remote_of(m, dir, &r.onto).unwrap_or_else(|| r.remote.clone());
        let range = format!("{}..refs/heads/{branch}", base_there(&r, &there));
        if git(m, dir, &[], &["rev-list", "--count", &range]).and_then(|n| n.trim().parse::<u32>().ok()).unwrap_or(0) == 0 {
            return;
        }
        let project = self.read(|st| st.desk.project_of(&it.project).to_string());
        let _caps = crate::desk::lands::caps_for(&it.project);
        if let Err(e) = crate::desk::hub::landing::push_check::own_allowed(m, dir, &project, &there, &base_there(&r, &there), &format!("refs/heads/{branch}")) {
            eprintln!("cue: desk: #{id} not fetched at a stop: {e}");
            return;
        }
        if guessed_email(m, dir, &range).is_some() {
            return;
        }
        // Never sent to GitHub (#1019, every Desk since #1020): only fetched here, straight from the machine, so its
        // work isn't only there and its next holder can start from it.
        let Some((repo, _)) = self.desk_folder(&it.project).and_then(|l| main_checkout(&l)).filter(|(_, b)| !b.is_empty()) else { return };
        if let Err(e) = self.fetch_from_machine(&repo, m, dir, branch, id) {
            eprintln!("cue: desk: #{id}'s work not fetched here at a stop: {e}");
            return;
        }
        let now = now_ms();
        self.remote_set(id, |r| (r.sha, r.pushed_at) = (head.clone(), now));
    }

    /// Items on a machine that has been quiet for `QUIET_ASK_MS`: the lead is told once per quiet spell, to ask you
    /// whether to wait or move the item. Run by the finishing tick.
    pub(crate) fn desk_remote_quiet(&self) {
        let now = now_ms();
        let told: Vec<DeskItem> = self.write(|st| {
            let mut told = Vec::new();
            let quiet: Vec<(String, String, String, u64)> = st
                .desk
                .items
                .iter()
                .filter(|i| matches!(i.state.as_str(), "working" | "finishing"))
                // Its pull request open on GitHub (#1542): its machine isn't needed until it comes back.
                .filter(|i| !i.finish.as_ref().is_some_and(|f| f.step == "review"))
                .filter_map(|i| {
                    let r = i.remote.as_ref()?;
                    let since = crate::hub::machine_quiet_since(st, &r.machine);
                    Some((i.id.clone(), i.project.clone(), r.machine.clone(), since.unwrap_or(0)))
                })
                .collect();
            for (id, project, machine, since) in quiet {
                // No internet here (#2126): that's why it doesn't answer, and moving the item wouldn't help.
                if since > 0 && st.ways.offline_here() {
                    continue;
                }
                let Some(r) = st.desk.item_mut(&id).and_then(|i| i.remote.as_mut()) else { continue };
                if since == 0 {
                    if std::mem::take(&mut r.quiet_told) {
                        told.extend(st.desk.item(&id).cloned());
                    }
                    continue;
                }
                if r.quiet_told || now < since + QUIET_ASK_MS {
                    continue;
                }
                r.quiet_told = true;
                let pushed = (r.pushed_at > 0).then(|| (r.branch.clone(), pushed_when(r.pushed_at)));
                let title = st.desk.item(&id).map(|i| i.title.clone()).unwrap_or_default();
                let mins = (now - since) / 60_000;
                let from = match pushed {
                    Some((b, when)) => format!("it starts from {b}, last pushed {when}; what's newer stays there"),
                    None => "nothing of it was pushed yet, so it starts over from main".to_string(),
                };
                let words = format!(
                    "#{id} ({title}) is on {}, which hasn't answered for {mins} minutes. Its work there is safe while the machine is. ASK: #{id} | Wait for {0}, or move #{id} to another session ({from})? | Wait | Move it",
                    crate::machines::display_name(&machine)
                );
                crate::desk::hub::lead::feed::note(st, &project, &id, crate::desk::feed::ChangeKind::Machine, words, &format!("quiet:{since}"), now);
                told.extend(st.desk.item(&id).cloned());
            }
            told
        });
        if !told.is_empty() {
            self.desk_saving(|| told.iter().for_each(crate::db::desk_put_item));
            self.changed();
            self.later(0, |h| h.desk_feed_send());
        }
    }
}

/// Item `id`'s new copy here (`path`, made in `repo` from main at `base`) when it moved from another machine (#598):
/// put on its work last pushed from there (`from`, fetched here as it was pushed), its base then where that work
/// meets main. The base, and the words its holder is told.
pub(crate) fn carry_moved(repo: &str, path: &str, base: &str, from: &RemoteWork, id: &str) -> (String, String) {
    let shown = crate::machines::display_name(&from.machine);
    let fetched = crate::desk::hub::landing::tree_files::rev(repo, &fetched_ref(id)).filter(|s| *s == from.sha);
    let moved = fetched.as_deref().and_then(|sha| {
        git_said("", path, &[], &["reset", "-q", "--hard", sha]).ok()?;
        git("", repo, &[], &["merge-base", sha, base]).map(|b| b.trim().to_string()).filter(|b| !b.is_empty())
    });
    match moved {
        Some(b) => (b, format!("It moved here from {shown}: your copy starts from its work last pushed from there {} (commit {}), not from main. Read it first (git log). Anything not pushed stays on {shown}.", pushed_when(from.pushed_at), short(&from.sha))),
        None => (base.to_string(), format!("It moved here from {shown}, but Cue couldn't bring its pushed work here ({}), so your copy starts from main.", from.branch)),
    }
}

/// An email git made up from machine `m` (user@host, or none) on a commit in `range` of the clone `dir` there: who
/// made each commit goes with it when pushed.
fn guessed_email(m: &str, dir: &str, range: &str) -> Option<String> {
    let who = git(m, dir, &[], &["log", "--format=%an%n%ae%n%cn%n%ce", range]).unwrap_or_default();
    who.lines().skip(1).step_by(2).map(str::trim).find(|e| e.is_empty() || e.split_once('@').is_some_and(|(_, host)| !host.contains('.'))).map(str::to_string)
}

/// Where item work `sha` (fetched into `repo`) is landed from (#691): its changes are what it holds past this, brought
/// up to `onto` here. Where it meets `onto` here, unless the main line it left on the machine (`fork`, fetched with
/// it) is past that: the remote's main and this one with different histories (one rewritten, say), so the remote's
/// own commits would read as the item's, clash with their twins here, and send it back to catch up there.
pub(crate) fn landing_base(repo: &str, onto: &str, sha: &str, fork: Option<&str>) -> Option<String> {
    let here = git("", repo, &[], &["merge-base", sha, onto]).map(|b| b.trim().to_string()).filter(|b| !b.is_empty());
    let is_ancestor = |a: &str, b: &str| crate::safe_git::run("", repo, &[], &["merge-base", "--is-ancestor", a, b]).is_ok_and(|(_, code)| code == 0);
    let fork = fork.filter(|f| is_ancestor(f, sha));
    match (here, fork) {
        (Some(h), Some(f)) if !is_ancestor(&f, &h) => Some(f.to_string()),
        (Some(h), _) => Some(h),
        (None, f) => f.map(str::to_string),
    }
}

/// Commit `sha` as shown: its first 10 characters.
fn short(sha: &str) -> &str {
    sha.get(..10).unwrap_or(sha)
}

/// Whether item `it`'s remote work (if any) is its holder's: the holder is on that machine, in that folder.
/// The Desk, machine and folder of the item session `sid` works on from its Desk's latest main as sent to its machine
/// (#1020): that machine's copy of it is brought up to date again before anything more goes to `sid` (sent back, a
/// clash to settle, a note or a tweak), as at its start, so it never catches up to an old main (#1159). None: it works
/// on no such item. With it, the repository the item is routed to (#1454): that repository's main goes there, never
/// the Desk's.
pub(crate) fn resync_of(st: &Store, sid: &str) -> Option<Resync> {
    st.desk.items.iter().find_map(|it| {
        let r = it.remote.as_ref().filter(|r| r.base.starts_with("refs/cue/landed/"))?;
        let held = it.state == "working" && it.holder.as_ref().is_some_and(|h| h.to() == sid) && holder_has(st, it);
        held.then(|| Resync { desk: it.project.clone(), repo: it.in_repo.clone(), machine: r.machine.clone(), folder: r.folder.clone() })
    })
}

/// What `resync_of` brings up to date: Desk `desk`'s main (or `repo`'s, for an item routed to another repository) in
/// `folder` on `machine`.
pub(crate) struct Resync {
    pub desk: String,
    pub repo: Option<crate::desk::InRepo>,
    pub machine: String,
    pub folder: String,
}

/// Briefs in `fx` for items its holder already works on another machine (sent back or routed to it again, #1429):
/// each one's folder and branch there added, as its first brief had them. Its copy here (`remote-<id>`) holds only
/// what was fetched from there, so the brief names no folder of its own.
fn rebriefed_there(st: &Store, fx: &mut Effects) {
    for it in fx.items.iter().filter_map(|id| st.desk.item(id)).filter(|i| i.state == "working" && holder_has(st, i)) {
        let (Some(r), Some(h)) = (it.remote.as_ref(), it.holder.as_ref()) else { continue };
        let line = remote_line(r, &it.id, None);
        // The item's brief (crate::desk::handed_words), whatever kind it went as: a reopen's goes as a note.
        let marker = crate::desk::brief_marker(&it.id);
        let brief = fx.sends.iter_mut().find(|(to, text, _)| to == h.to() && text.contains(&marker));
        if let Some((_, text, _)) = brief.filter(|(_, text, _)| !text.contains(&line)) {
            text.push('\n');
            text.push_str(&line);
        }
    }
}

fn holder_has(st: &Store, it: &DeskItem) -> bool {
    let Some(r) = it.remote.as_ref() else { return true };
    let s = it.holder.as_ref().and_then(|h| st.sessions.get(h.to()));
    s.is_some_and(|s| s.origin.machine == r.machine && s.origin.cwd == r.folder)
}

/// The items whose own copies on `machine` stay as `id`'s is made (#679): every open item, `id`, and any item a session
/// there still works in (its folder is that item's copy).
fn copies_kept_on(st: &Store, machine: &str, id: &str) -> Vec<String> {
    let open = st.desk.items.iter().filter(|i| !matches!(i.state.as_str(), "done" | "dropped")).map(|i| i.id.clone());
    let marker = format!("/{TREES}/desk-");
    let in_use = st.sessions.iter().filter(|s| s.origin.machine == machine).filter_map(|s| s.origin.cwd.trim_end_matches('/').rsplit_once(marker.as_str()).map(|(_, x)| x.to_string()));
    let mut keep: Vec<String> = open.chain(in_use).chain(std::iter::once(id.to_string())).collect();
    keep.sort();
    keep.dedup();
    keep
}

/// Whether copy `t` is the one Cue made here of item `id`'s fetched work.
pub(crate) fn is_remote_copy(t: &ItemTree, id: &str) -> bool {
    !t.keep && t.path.ends_with(&format!("/remote-{id}"))
}

/// What `it` shows of its machine: the machine its holder is on, and its remote work's quiet time (`since`, ms).
pub(crate) fn shown_machine(st: &Store, it: &mut DeskItem) {
    // Its session as Cue holds it, else (closed since, #1255) the machine saved with its holder.
    let machine = it.holder.as_ref().map(|h| st.sessions.get(h.to()).map_or_else(|| h.machine.clone(), |s| s.origin.machine.clone())).filter(|m| !m.is_empty());
    let machine = machine.or_else(|| it.remote.as_ref().map(|r| r.machine.clone()));
    // Not started yet (#597): the machine its session will start on, only once that's settled (#776): named for it,
    // its start under way, or the one place its Desk has. With several, it's picked as the item starts, by room then.
    let open = !matches!(it.state.as_str(), "done" | "dropped");
    let unstarted = it.holder.is_none() && open;
    let settled = |st: &Store, it: &DeskItem| start_places(st, it).len() == 1;
    let machine = machine.or_else(|| (unstarted && settled(st, it)).then(|| start_place(st, it).ok().flatten().map(|o| o.machine)).flatten());
    it.machine = machine.as_deref().map(crate::machines::display_name).unwrap_or_default();
    // A Desk spreading its items over several computers (#661): one on this Mac says so too, while it's open.
    if it.machine.is_empty() && open && (!unstarted || settled(st, it)) && crate::desk::hub::answer::desk_machines(&it.project).spread().len() > 1 {
        it.machine = "This Mac".into();
    }
    if let Some(r) = it.remote.as_mut() {
        r.quiet_since = crate::hub::machine_quiet_since(st, &r.machine).unwrap_or(0);
        r.busy_since = crate::hub::machine_busy_since(st, &r.machine).unwrap_or(0);
    }
}

/// Items among `ids` that just went to work with a holder on another machine, with no copy or remote work yet and
/// done when allows code: each with its project, that machine, the holder's folder there, and the holder.
fn remote_starts_of(st: &Store, ids: &[String]) -> Vec<(String, String, String, String, String)> {
    ids.iter()
        .filter_map(|id| {
            let it = st.desk.item(id).filter(|i| i.state == "working" && i.tree.is_none() && i.remote.is_none() && i.copy_on.is_none())?;
            if crate::desk::hub::landing::no_code::rules_out(it) {
                return None;
            }
            let h = it.holder.as_ref()?;
            let s = st.sessions.get(h.to()).filter(|s| !s.origin.machine.is_empty() && !s.origin.cwd.is_empty())?;
            Some((id.clone(), it.project.clone(), s.origin.machine.clone(), s.origin.cwd.clone(), h.to().to_string()))
        })
        .collect()
}

/// Holder `to`'s messages naming item `id`, taken out of `fx` to be held, with `line` (where to work) added to the
/// last; just that line when there were none.
fn held_start_text(fx: &mut Effects, to: &str, id: &str, line: &str) -> String {
    let mut texts: Vec<String> = fx.sends.iter().filter(|(s, text, _)| *s == to && names_item(text, id)).map(|(_, t, _)| t.clone()).collect();
    fx.sends.retain(|(s, text, _)| !(*s == to && names_item(text, id)));
    if texts.is_empty() {
        texts.push(format!("Desk item #{id}: {line}"));
    } else {
        let last = texts.len() - 1;
        texts[last].push('\n');
        texts[last].push_str(line);
    }
    texts.join("\n\n")
}
