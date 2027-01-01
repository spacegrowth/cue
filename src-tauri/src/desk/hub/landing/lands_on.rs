//! Where a Desk's work lands (#1020): its landing machine, "" for this Mac. You pick it in How work lands ("Lands on");
//! not picked, it's the machine of the Desk's folder (this Mac for a Desk made here, the machine for a Desk made for a
//! folder there).
//!
//! Before Cue starts or wakes one of the Desk's sessions on a machine that isn't the landing one, it brings that
//! machine's copy of the project up to the landing machine's main, straight over Cue's own link to each machine, never
//! through GitHub: the landing machine's main is fetched into a copy kept in Cue's folder here, then sent from there
//! to the other machine as `refs/cue/landed/<main>`, and that machine's own main moves up to it when it can do so
//! without touching anyone's work. Item copies there start from it, and the holder is told to.
//!
//! On a Desk that lands on another machine, an item's work is sent there the same way at its DONE and landed there:
//! one commit on that machine's main, its check steps first in a copy of its own there, its steps after landing in
//! the project's folder there. Nothing is installed on this Mac for it.

use crate::desk::hub::core::desk::Effects;
use crate::desk::hub::landing::git::git;
use crate::desk::hub::landing::main_line::main_checkout;
use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, RemoteWork};

/// Where the landing machine's main is kept on every other machine.
pub(crate) fn landed_ref(onto: &str) -> String {
    format!("refs/cue/landed/{onto}")
}

/// Where an item's work is kept on the landing machine while it lands there.
fn item_ref(id: &str) -> String {
    format!("refs/cue/item/{id}")
}

/// How long a landing on another machine (its check steps included) may take.
const LAND_LIMIT: std::time::Duration = std::time::Duration::from_secs(45 * 60);
/// How long sending main to a machine may take.
const SYNC_LIMIT: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// The machine Desk `desk`'s folder is on: the one it was made for ("" for this Mac).
pub(crate) fn default_lands_on(st: &Store, desk: &str) -> String {
    st.desk.spaces.get(desk).map(|d| d.machine.clone()).unwrap_or_default()
}

/// The machine Desk `desk`'s work lands on now: read through the one answer (desk/hub/answer.rs, #1334).
pub(crate) use crate::desk::hub::answer::lands_on;

/// Whether Desk `desk`'s work lands on another machine, not this Mac.
pub(crate) fn lands_elsewhere(st: &Store, desk: &str) -> bool {
    !lands_on(st, desk).is_empty()
}

/// The folder of Desk `desk`'s project on `machine` ("" for this Mac): its own folder there when it was made there,
/// else the folder of its clone there (desk/machine_pref.rs).
pub(crate) fn folder_on(st: &Store, desk: &str, machine: &str) -> Option<String> {
    if let Some(d) = st.desk.spaces.get(desk).filter(|d| d.machine == machine && !d.folder.is_empty()) {
        return Some(d.folder.clone());
    }
    if machine.is_empty() {
        return None;
    }
    crate::desk::hub::landing::remote_item::desk_folder_on(st, desk, machine)
}

/// Where a Desk lands: the machine, the project's folder there and its main line's branch.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Place {
    pub machine: String,
    pub folder: String,
    pub onto: String,
}

/// `script` run on `machine`, or here with "" (in a shell, as a machine runs it), stopped after `limit`.
pub(crate) fn run_at(machine: &str, script: &str, limit: std::time::Duration) -> Result<String, String> {
    let script = script.to_string();
    let host = if machine.is_empty() { None } else { Some(crate::machines::get(machine).ok_or_else(|| format!("Cue doesn't know a machine called {machine}"))?.host) };
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let said = match host {
            Some(h) => crate::machines::run(&h, &script),
            None => std::process::Command::new("/bin/sh").args(["-c", &script]).stdin(std::process::Stdio::null()).output().map_err(|e| e.to_string()).map(|o| String::from_utf8_lossy(&o.stdout).to_string()),
        };
        let _ = tx.send(said);
    });
    rx.recv_timeout(limit).unwrap_or_else(|_| Err("it took too long".into()))
}

/// The name a machine goes by in what you're shown.
fn shown(machine: &str) -> String {
    if machine.is_empty() { "this Mac".to_string() } else { crate::machines::display_name(machine) }
}

/// How git here reaches the folder `folder` on `machine`: the folder itself on this Mac, else over the connection Cue
/// shares with the machine.
fn url_of(machine: &str, folder: &str) -> Result<String, String> {
    if machine.is_empty() {
        return Ok(folder.to_string());
    }
    let host = crate::machines::get(machine).map(|m| m.host).ok_or_else(|| format!("Cue doesn't know a machine called {machine}"))?;
    Ok(format!("{host}:{folder}"))
}

/// The ssh git uses here to reach a machine: Cue's own, on its shared connection, never asking for anything, no
/// terminal (`-T`, as every other call of Cue's goes), and given only the host and the command (`GIT_SSH_VARIANT`
/// simple: git adds no options of its own after ours, so the host is always the word after `-T`).
pub(crate) fn link_env(cmd: &mut std::process::Command) {
    let ssh = std::iter::once(crate::machines::ssh_program().display().to_string()).chain(crate::machines::shared().iter().map(|a| a.to_string())).chain(["-o".into(), "BatchMode=yes".into(), "-T".into()]).collect::<Vec<_>>().join(" ");
    cmd.env("GIT_SSH_COMMAND", ssh).env("GIT_SSH_VARIANT", "simple");
}

/// The copy of Desk `desk`'s project kept in Cue's folder here, that work goes through between machines (made bare the
/// first time), given to `f` while it's held: one start or landing at a time passes refs through it, so sessions
/// starting at once and an item landing queue up instead of failing on `refs/cue/landed/<main>` moving under them
/// (#1356). Each holds it only to fetch and send refs, never while a landing's steps run. Held as a name in a busy
/// list, not a lock: sending over the network can take longer than any lock in Cue may be held, so a turn waited for
/// is looked for again every little while instead.
fn with_relay<T>(desk: &str, f: impl FnOnce(&str) -> Result<T, String>) -> Result<T, String> {
    static BUSY: std::sync::Mutex<std::collections::BTreeSet<String>> = std::sync::Mutex::new(std::collections::BTreeSet::new());
    /// Its turn, given back however `f` ends.
    struct Turn(String);
    impl Drop for Turn {
        fn drop(&mut self) {
            crate::locking::lock(&BUSY, "relay copies in use").remove(&self.0);
        }
    }
    let name: String = desk.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    let dir = crate::server::cue_dir().join("relay").join(format!("{name}.git"));
    let path = dir.to_string_lossy().to_string();
    while !crate::locking::lock(&BUSY, "relay copies in use").insert(path.clone()) {
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    let _turn = Turn(path.clone());
    if !dir.join("HEAD").exists() {
        std::fs::create_dir_all(&dir).map_err(|e| format!("Cue couldn't make its copy for sending work between machines: {e}"))?;
        crate::desk::hub::landing::git::git_said("", &path, &[], &["init", "-q", "--bare"])?;
    }
    f(&path)
}

impl Hub {
    /// Where Desk `desk` lands: its landing machine, the project's folder there and its main line. Err: why Cue can't
    /// tell, in plain words. Reads the landing machine when it's another one.
    pub(crate) fn landing_place(&self, desk: &str) -> Result<Place, String> {
        let machine = self.read(|st| lands_on(st, desk));
        self.landing_place_on(desk, &machine)
    }

    /// `landing_place` on `machine` ("" for this Mac): an item's answer names the machine it lands on (#1334).
    pub(crate) fn landing_place_on(&self, desk: &str, machine: &str) -> Result<Place, String> {
        let machine = machine.to_string();
        let folder = self.read(|st| folder_on(st, desk, &machine));
        if machine.is_empty() {
            let local = folder.or_else(|| self.desk_folder(desk)).ok_or("Cue can't find this Desk's folder here")?;
            let (repo, onto) = main_checkout(&local).filter(|(_, b)| !b.is_empty()).ok_or("this Desk's folder here isn't on a branch")?;
            return Ok(Place { machine, folder: repo, onto });
        }
        let folder = folder.ok_or_else(|| format!("Cue doesn't know the folder of this project on {}", shown(&machine)))?;
        // Its main line: as named here when the project is here too, else the one its clone there came from, else the
        // branch that folder is on (an item's branch may be checked out there, so that comes last).
        let here = self.desk_folder(desk).and_then(|l| main_checkout(&l)).map(|(_, b)| b).filter(|b| !b.is_empty());
        let origin = || git(&machine, &folder, &[], &["symbolic-ref", "--short", "-q", "refs/remotes/origin/HEAD"]).and_then(|s| s.trim().split_once('/').map(|(_, b)| b.to_string())).filter(|b| !b.is_empty());
        let head = || git(&machine, &folder, &[], &["symbolic-ref", "--short", "-q", "HEAD"]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && !s.starts_with("desk/"));
        let main = here.or_else(origin).or_else(head).ok_or_else(|| format!("{} didn't say which branch is the project's main line there", shown(&machine)))?;
        // A Desk that sends finished work to a branch of its own (#1746) lands there on that branch, its holders start
        // from it and its steps after landing run on it: made there from the main line the first time, as a copy here
        // makes it (item_branch.rs `onto_ready`).
        let line = crate::desk::hub::answer::desk_onto(desk);
        if line.is_empty() || line == main {
            return Ok(Place { machine, folder, onto: main });
        }
        if git(&machine, &folder, &[], &["rev-parse", "-q", "--verify", &format!("refs/heads/{line}")]).is_none() {
            crate::desk::hub::landing::git::git_said(&machine, &folder, &[], &["branch", &line, &format!("refs/heads/{main}")]).map_err(|e| crate::desk::hub::landing::git::because(format!("Cue couldn't make {line} on {}", shown(&machine)), &e))?;
        }
        Ok(Place { machine, folder, onto: line })
    }

    /// git `args` in `dir` here, reaching machines over Cue's own link, capped as every network call is.
    fn link_git(&self, dir: &str, args: &[&str]) -> Result<(), String> {
        let w = crate::safe_git::words(dir, &[], args);
        let mut cmd = std::process::Command::new(crate::safe_git::git_bin());
        cmd.args(&w[1..]);
        link_env(&mut cmd);
        let out = self.net_run(&mut cmd)?;
        if out.status.success() { Ok(()) } else { Err(crate::safe_git::last_words(&String::from_utf8_lossy(&out.stderr))) }
    }

    /// Desk `desk`'s copy in `folder` on `machine` brought up to its landing machine's main (#1020), straight over
    /// Cue's link, before one of its sessions starts or wakes there. Ok(Some(ref)): the ref there holding that main,
    /// which work there starts from; Ok(None): it's the landing machine, nothing to send. Err: why it couldn't, in
    /// plain words (the session still starts, told so). The app calls `sync_to` with the item's repository (#1454).
    #[cfg(test)]
    pub(crate) fn desk_sync_to(&self, desk: &str, machine: &str, folder: &str) -> Result<Option<String>, String> {
        self.sync_to(desk, None, machine, folder)
    }

    /// Where item work of Desk `desk` lands: routed to another repository on this Mac (`repo`, #635), that repository's
    /// main checkout here (#1182); else the Desk's landing place.
    pub(crate) fn landing_place_for(&self, desk: &str, repo: Option<&crate::desk::InRepo>) -> Result<Place, String> {
        let Some(r) = repo else { return self.landing_place(desk) };
        let (folder, onto) = main_checkout(&r.repo).filter(|(_, b)| !b.is_empty()).ok_or_else(|| format!("{} here isn't on a branch", r.repo))?;
        Ok(Place { machine: String::new(), folder, onto })
    }

    /// `desk_sync_to`, for an item routed to another repository (`repo`, #1182): that repository's main here goes to
    /// its clone `folder` on `machine`, through a relay copy of its own.
    pub(crate) fn sync_to(&self, desk: &str, repo: Option<&crate::desk::InRepo>, machine: &str, folder: &str) -> Result<Option<String>, String> {
        let p = self.landing_place_for(desk, repo)?;
        if p.machine == machine {
            return Ok(None);
        }
        let landed = landed_ref(&p.onto);
        let from = url_of(&p.machine, &p.folder)?;
        let to = url_of(machine, folder)?;
        with_relay(repo.map_or(desk, |r| r.project.as_str()), |relay| {
            self.link_git(relay, &["fetch", "-q", "--no-tags", &from, &format!("+refs/heads/{}:{landed}", p.onto)]).map_err(|e| format!("Cue couldn't read main on {}: {e}", shown(&p.machine)))?;
            self.link_git(relay, &["push", "-q", "--no-verify", &to, &format!("+{landed}:{landed}")]).map_err(|e| format!("Cue couldn't send main to {}: {e}", shown(machine)))
        })?;
        // Its own main moves up too, only when that's a plain step forward that touches nobody's work: not checked out
        // (the ref alone), or checked out with nothing changed in the folder.
        let d = if machine.is_empty() { crate::safe_git::sh_quote(folder) } else { crate::machines::remote_dir(folder) };
        let (q, onto) = (crate::safe_git::sh_quote, &p.onto);
        let script = format!(
            r#"{g}cd {d} 2>/dev/null || exit 0
l={l}; b={b}
git merge-base --is-ancestor "refs/heads/$b" "$l" 2>/dev/null || exit 0
if [ "$(git symbolic-ref -q --short HEAD)" = "$b" ]; then
  [ -z "$(git status --porcelain --untracked-files=no 2>/dev/null)" ] && git merge -q --ff-only "$l" >/dev/null 2>&1 </dev/null
elif ! git worktree list --porcelain 2>/dev/null | grep -qxF "branch refs/heads/$b"; then
  git update-ref "refs/heads/$b" "$l" >/dev/null 2>&1
fi
exit 0"#,
            g = crate::safe_git::SH_GIT,
            l = q(&landed),
            b = q(onto),
        );
        let _ = run_at(machine, &script, SYNC_LIMIT);
        Ok(Some(landed))
    }

    /// Item `id`'s work last fetched here from the machine it left (#598) sent to `folder` on `machine`, for its new
    /// holder there to start from: the ref there, or None when there's none to send.
    pub(crate) fn desk_send_moved(&self, desk: &str, id: &str, machine: &str, folder: &str) -> Option<String> {
        let repo = self.read(|st| st.desk.item(id).and_then(|i| i.in_repo.as_ref().map(|r| r.repo.clone())));
        let local = repo.or_else(|| self.desk_folder(desk)).and_then(|l| main_checkout(&l)).map(|(r, _)| r)?;
        let fetched = format!("refs/cue/remote/{id}");
        crate::desk::hub::landing::tree_files::rev(&local, &fetched)?;
        let to = url_of(machine, folder).ok()?;
        let there = format!("refs/cue/moved/{id}");
        self.link_git(&local, &["push", "-q", "--no-verify", &to, &format!("+{fetched}:{there}")]).ok()?;
        Some(there)
    }

    /// Items in `fx` that just went to work on a machine of a Desk that lands elsewhere, or on another machine at all:
    /// that machine's copy brought up to the landing machine's main first, off this thread, then its holder's message
    /// goes (with a note when it couldn't be). `held`: (item, desk, machine, folder, holder, text).
    pub(crate) fn desk_sync_then_send(&self, held: (String, String, String, String, String, String)) {
        let (id, desk, machine, folder, to, text) = held;
        let repo = self.read(|st| st.desk.item(&id).and_then(|i| i.in_repo.clone()));
        // By pull request (#1542): it starts from the remote's main, fetched there; nothing is sent from here.
        let synced = if self.remote_by_pr(&desk, repo.as_ref(), None) { Ok(None) } else { self.sync_to(&desk, repo.as_ref(), &machine, &folder) };
        let text = match synced {
            Ok(_) => text,
            Err(e) => format!("{text}\nNote: this item may start from older work. {e}, so Cue tries again before it lands."),
        };
        let still = self.read(|st| st.desk.item(&id).is_some_and(|i| i.state == "working" && i.holder.as_ref().is_some_and(|x| x.to() == to)));
        if !still {
            return;
        }
        if let Err(e) = self.tell(&to, &text, crate::sessions::Kind::Route) {
            eprintln!("cue: desk: couldn't send #{id}'s start to its holder: {e}");
        }
    }

    /// Item `it`'s work (`r`, word-checked already) landed on its Desk's landing machine, another machine (#1020):
    /// sent there over Cue's link, put on that machine's main as one commit after its check steps ran in a copy of
    /// its own there, then its steps after landing run in the project's folder there. True: handled (landed, back to
    /// its holder, or waiting); false: its Desk lands here.
    pub(crate) fn desk_land_there(&self, it: &DeskItem, r: &RemoteWork) -> bool {
        // Routed to another repository on this Mac (#1182): it lands here, in that repository.
        if it.in_repo.is_some() {
            return false;
        }
        // The machine its answer at DONE names (#1334).
        let Ok(p) = self.item_landing_place(&it.id, &it.project) else {
            if self.item_machine(&it.id, &it.project).is_empty() {
                return false;
            }
            self.land_there_stuck(&it.id, "Cue can't read the project on the machine it lands on");
            return true;
        };
        if p.machine.is_empty() {
            return false;
        }
        let id = it.id.as_str();
        // One at a time on a machine, as here.
        if !self.write(|st| st.desk.run.landing_there.insert(p.machine.clone())) {
            self.land_there_wait(id, &format!("Waiting for another item landing on {}", shown(&p.machine)));
            return true;
        }
        let out = self.land_there_run(it, r, &p);
        self.write(|st| st.desk.run.landing_there.remove(&p.machine));
        match out {
            Ok(Landed::On(sha)) => {
                self.finish_set(id, |i| {
                    if let Some(rw) = i.remote.as_mut() {
                        (rw.wait, rw.fails, rw.sha) = (String::new(), 0, r.said_commit.clone());
                    }
                    if let Some(f) = i.finish.as_mut() {
                        (f.repo, f.commit) = (String::new(), sha.clone());
                        // On its Desk's own branch there (#1746): its steps after landing run on it.
                        f.line = if p.onto == crate::desk::hub::answer::desk_onto(&it.project) { p.onto.clone() } else { String::new() };
                    }
                });
                // Its build folders in its copy there cleared, as a landed copy's here are (#1487).
                self.desk_disk_landed_there(id);
                // Its steps after landing wait for Install now (#1264): run there then, for every item waiting.
                if !self.finish_steps_queue(id, &it.project, &it.way, "", &sha) {
                    self.finish_checked(id);
                }
            }
            Ok(Landed::Nothing) => self.finish_checked(id),
            Ok(Landed::Back(question)) => self.finish_back(it, &question, "remote", "", true),
            Ok(Landed::After(question)) => self.finish_ask(id, "after", &question, ""),
            Err(e) => self.land_there_stuck(id, &e),
        }
        true
    }

    fn land_there_wait(&self, id: &str, why: &str) {
        let why = why.to_string();
        let w = why.clone();
        self.finish_set(id, |i| {
            if let Some(r) = i.remote.as_mut() {
                r.wait = w;
            }
        });
        self.finish_fin(id, |f| f.wait = why);
        self.later(60_000, |h| h.desk_finish_tick());
    }

    fn land_there_stuck(&self, id: &str, why: &str) {
        if crate::reach::no_connection(why) {
            return self.land_there_wait(id, crate::desk::hub::landing::no_link::WAITS);
        }
        self.finish_ask(id, "remote", &format!("Not landed: {why}"), "");
    }

    /// The landing itself: the work sent to the landing machine, then the script there.
    fn land_there_run(&self, it: &DeskItem, r: &RemoteWork, p: &Place) -> Result<Landed, String> {
        let id = it.id.as_str();
        let from = url_of(&r.machine, &r.folder)?;
        let kept = format!("refs/cue/item/{id}");
        let to = url_of(&p.machine, &p.folder)?;
        with_relay(&it.project, |relay| {
            self.link_git(relay, &["fetch", "-q", "--no-tags", &from, &format!("+refs/heads/{}:{kept}", r.branch)]).map_err(|e| format!("Cue couldn't read {} on {}: {e}", r.branch, shown(&r.machine)))?;
            self.link_git(relay, &["push", "-q", "--no-verify", &to, &format!("+{kept}:{}", item_ref(id))]).map_err(|e| format!("Cue couldn't send its work to {}: {e}", shown(&p.machine)))
        })?;
        // As its answer at DONE says (#1333).
        let l = self.item_landing(id, &it.project, "", &it.way);
        let plain = |on: bool, steps: &[String]| -> Vec<String> { if on { steps.iter().filter(|s| !crate::desk::lands::app_step(s)).cloned().collect() } else { vec![] } };
        let check = plain(l.check == "command", &l.check_steps);
        // Gathered for Install now (#1264): none run as it lands.
        let after = plain(l.after == "command" && !l.queues_steps(), &l.after_steps);
        // On its Desk's own branch (#1746): its steps after landing run on it there.
        let line = if p.onto == crate::desk::hub::answer::desk_onto(&it.project) { p.onto.as_str() } else { "" };
        let script = land_script((&p.folder, line), &p.onto, id, &format!("{} (#{id})", it.title), &check, &after);
        let said = run_at(&p.machine, &script, LAND_LIMIT).map_err(|e| format!("{} didn't answer ({e})", shown(&p.machine)))?;
        Ok(read_landed(&said, &p.machine, &p.onto))
    }
}

/// What a landing on another machine came to.
#[derive(Debug, PartialEq)]
pub(crate) enum Landed {
    /// On its main: the commit.
    On(String),
    /// Nothing of it was new there.
    Nothing,
    /// Back to its holder: why, as it's told.
    Back(String),
    /// On main, but a step after landing failed: why, as you're asked.
    After(String),
}

/// The script run on the landing machine in `folder`: the item's work (at its ref) put on `onto` as one commit named
/// `message`, in a copy of its own there; `check` run in that copy first, each step in order, the first that fails
/// stopping it; main moved up only when nobody moved it meanwhile; then `after` in the folder. Says what happened on
/// its first line, then the commit or the words that go with it. `line`: `onto` when it's the Desk's own branch (#1746),
/// whose steps after landing run in a folder on it (line_folder.rs `there_cd`), else "".
pub(crate) fn land_script((folder, line): (&str, &str), onto: &str, id: &str, message: &str, check: &[String], after: &[String]) -> String {
    let q = crate::safe_git::sh_quote;
    let d = crate::machines::remote_dir(folder);
    let steps = |list: &[String], fail: &str| -> String {
        list.iter()
            // A named step ("[Install] ./install.sh") runs its command, as here (steps_queue.rs `there_script`).
            .map(|s| format!("if ! (sh -c {c}) >\"$log\" 2>&1 </dev/null; then {fail}; echo {s}; tail -n 15 \"$log\"; exit 0; fi\n", c = q(crate::desk::lands::step_run(s)), s = q(s)))
            .collect()
    };
    format!(
        r#"{g}cd {d} 2>/dev/null || {{ echo error; echo "the project's folder isn't there"; exit 0; }}
top=$(pwd); b={b}; w={w}; log=$(mktemp)
x=$(git rev-parse --git-common-dir 2>/dev/null) || {{ echo error; echo "it isn't a copy of the project"; exit 0; }}
case "$x" in /*) ;; *) x="$top/$x";; esac
t="$x/cue-land-{id}"
gone() {{ cd "$top"; git worktree remove --force "$t" >/dev/null 2>&1; rm -rf "$t"; git worktree prune >/dev/null 2>&1; }}
gone
base=$(git rev-parse -q --verify "refs/heads/$b") || {{ echo error; echo "it has no branch $b"; exit 0; }}
git worktree add -q --detach "$t" "$base" >/dev/null 2>&1 </dev/null || {{ echo error; echo "Cue couldn't make a copy to land it in"; exit 0; }}
cd "$t"
if ! git merge -q --squash "$w" >/dev/null 2>&1 </dev/null; then f=$(git diff --name-only --diff-filter=U | head -n 8); gone; echo clash; printf '%s\n' "$f"; exit 0; fi
if git diff --cached --quiet; then gone; echo nothing; exit 0; fi
git commit -q --no-verify -m {m} >/dev/null 2>&1 </dev/null || {{ gone; echo error; echo "git wouldn't commit it there (set user.name and user.email there)"; exit 0; }}
new=$(git rev-parse HEAD)
{check}cd "$top"
if [ "$(git symbolic-ref -q --short HEAD)" = "$b" ]; then
  git merge -q --ff-only "$new" >/dev/null 2>&1 </dev/null || {{ gone; echo moved; exit 0; }}
elif git worktree list --porcelain 2>/dev/null | grep -v "^worktree $t\$" | grep -qxF "branch refs/heads/$b"; then
  gone; echo error; echo "$b is checked out in another folder there, so Cue won't move it"; exit 0
else
  git update-ref "refs/heads/$b" "$new" "$base" >/dev/null 2>&1 || {{ gone; echo moved; exit 0; }}
fi
gone
git update-ref -d "$w" >/dev/null 2>&1
echo landed; echo "$new"
cd "$top"
{on}{after}echo done
exit 0"#,
        g = crate::safe_git::SH_GIT,
        b = q(onto),
        w = q(&item_ref(id)),
        m = q(message),
        check = steps(check, "gone; echo check"),
        after = steps(after, "echo after"),
        on = if after.is_empty() { String::new() } else { crate::desk::hub::landing::line_folder::there_cd(line) },
    )
}

/// What `land_script` said, as the item takes it.
pub(crate) fn read_landed(said: &str, machine: &str, onto: &str) -> Landed {
    let mut lines = said.lines().map(str::trim_end);
    let first = lines.next().unwrap_or("").trim();
    let rest: Vec<&str> = lines.collect();
    let on = shown(machine);
    let words = |from: usize| crate::safe_git::last_words(&rest.iter().skip(from).cloned().collect::<Vec<_>>().join("\n"));
    match first {
        "landed" => {
            let sha = rest.first().map(|s| s.trim().to_string()).unwrap_or_default();
            // A step after landing that failed is said after the commit.
            match rest.iter().position(|l| l.trim() == "after") {
                Some(at) => Landed::After(format!("It's on {onto} on {on}, but a step after landing failed there ({}): {}", rest.get(at + 1).unwrap_or(&""), words(at + 2))),
                None => Landed::On(sha),
            }
        }
        "nothing" => Landed::Nothing,
        "clash" => Landed::Back(format!("Not landed: it clashes with {onto} on {on} ({}). Merge {} into your branch, fix the clash, commit and say DONE again", rest.join(", "), landed_ref(onto))),
        "check" => Landed::Back(format!("Not landed: its check failed on {on} ({}): {}. Fix it on your branch and say DONE again", rest.first().unwrap_or(&""), words(1))),
        "moved" => Landed::Back(format!("Not landed: {onto} on {on} moved while it was checked. Merge {} into your branch and say DONE again", landed_ref(onto))),
        _ => Landed::Back(format!("Not landed on {on}: {}", if rest.is_empty() { "it said nothing".to_string() } else { words(0) })),
    }
}

/// The holders among `fx`'s items on this Mac in a Desk that lands on another machine (#1020): they work on a branch
/// of their own too, sent there at DONE like a machine's. (item, desk, folder, holder).
pub(crate) fn here_starts_of(st: &Store, fx: &Effects) -> Vec<(String, String, String, String)> {
    fx.items
        .iter()
        .filter_map(|id| {
            let it = st.desk.item(id).filter(|i| i.state == "working" && i.tree.is_none() && i.remote.is_none() && i.copy_on.is_none() && i.in_repo.is_none())?;
            if !lands_elsewhere(st, &it.project) || crate::desk::hub::landing::no_code::rules_out(it) {
                return None;
            }
            let h = it.holder.as_ref()?;
            let s = st.sessions.get(h.to()).filter(|s| s.origin.machine.is_empty() && !s.origin.cwd.is_empty())?;
            Some((id.clone(), it.project.clone(), s.origin.cwd.clone(), h.to().to_string()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_landing_there_said_is_read_into_what_the_item_does() {
        assert_eq!(read_landed("landed\nabc123\ndone\n", "", "main"), Landed::On("abc123".into()));
        assert_eq!(read_landed("nothing\n", "", "main"), Landed::Nothing);
        assert!(matches!(read_landed("clash\na.rs\nb.rs\n", "", "main"), Landed::Back(q) if q.contains("a.rs, b.rs") && q.contains("refs/cue/landed/main")));
        assert!(matches!(read_landed("check\nnpm test\n1 failing\n", "", "main"), Landed::Back(q) if q.contains("npm test") && q.contains("1 failing")));
        assert!(matches!(read_landed("landed\nabc\nafter\n./deploy.sh\nno route\n", "", "main"), Landed::After(q) if q.contains("./deploy.sh") && q.contains("no route")));
        assert!(matches!(read_landed("", "", "main"), Landed::Back(_)));
    }

    #[test]
    fn the_landing_script_lands_one_commit_after_its_checks_and_runs_after_steps_in_the_folder() {
        let dir = std::env::temp_dir().join(format!("cue-lands-on-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let g = |args: &[&str]| {
            let o = std::process::Command::new("git").arg("-C").arg(&dir).args(args).env("GIT_CONFIG_GLOBAL", "/dev/null").output().unwrap();
            assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
            String::from_utf8_lossy(&o.stdout).trim().to_string()
        };
        g(&["init", "-q", "-b", "main"]);
        g(&["config", "user.email", "t@example.com"]);
        g(&["config", "user.name", "T"]);
        std::fs::write(dir.join("a.txt"), "one\n").unwrap();
        g(&["add", "a.txt"]);
        g(&["commit", "-q", "-m", "first"]);
        g(&["switch", "-q", "-c", "work"]);
        std::fs::write(dir.join("b.txt"), "two\n").unwrap();
        g(&["add", "b.txt"]);
        g(&["commit", "-q", "-m", "work"]);
        g(&["update-ref", &item_ref("7"), "work"]);
        g(&["switch", "-q", "main"]);
        let folder = dir.to_string_lossy().to_string();
        // Hooks planted in the project there, each refusing and leaving a file: none runs.
        for h in ["pre-commit", "commit-msg", "post-checkout", "post-merge", "reference-transaction"] {
            let f = dir.join(".git/hooks").join(h);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(&f, format!("#!/bin/sh\ntouch '{}/hook-{h}'\nexit 1\n", dir.display())).unwrap();
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        // A failing check lands nothing.
        let said = run_at("", &land_script((&folder, ""), "main", "7", "Thing (#7)", &["test -f nope".into()], &[]), SYNC_LIMIT).unwrap();
        assert!(matches!(read_landed(&said, "", "main"), Landed::Back(q) if q.contains("check failed")), "{said}");
        assert_eq!(g(&["log", "-1", "--format=%s", "main"]), "first");
        // Checks pass: one commit on main, the after step run in the folder.
        let said = run_at("", &land_script((&folder, ""), "main", "7", "Thing (#7)", &["test -f b.txt".into()], &["touch after-ran".into()]), SYNC_LIMIT).unwrap();
        assert!(matches!(read_landed(&said, "", "main"), Landed::On(_)), "{said}");
        assert_eq!(g(&["log", "-1", "--format=%s", "main"]), "Thing (#7)");
        assert!(dir.join("b.txt").exists() && dir.join("after-ran").exists());
        let ran: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.starts_with("hook-")).collect();
        assert!(ran.is_empty(), "these ran: {ran:?}");
        // On the Desk's own branch (#1746): one commit there, main and the folder untouched, the after step run in a
        // folder on that branch.
        g(&["-c", "core.hooksPath=/dev/null", "branch", "ship", "main~1"]);
        g(&["-c", "core.hooksPath=/dev/null", "update-ref", &item_ref("7"), "work"]);
        let said = run_at("", &land_script((&folder, "ship"), "ship", "7", "Thing (#7)", &[], &["test -f b.txt && touch after-on-ship".into()]), SYNC_LIMIT).unwrap();
        assert!(matches!(read_landed(&said, "", "ship"), Landed::On(_)), "{said}");
        assert_eq!(g(&["log", "-1", "--format=%s", "ship"]), "Thing (#7)");
        assert_eq!(g(&["branch", "--show-current"]), "main", "the folder stays on main");
        assert!(dir.join(".git/cue-line-ship/after-on-ship").exists(), "ran on ship: {said}");
        assert!(!dir.join("after-on-ship").exists(), "not in the folder");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
