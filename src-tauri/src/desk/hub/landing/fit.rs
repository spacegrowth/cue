//! Which machines can do an item (#1021). Before a Desk's new session starts, Cue asks each place its items may start
//! on (the machines ticked in its settings, this Mac among them, and its landing machine, #1020) what it has for this
//! Desk: git, whether the project's folder there is a clone of it, and the programs its steps run (to build it and to
//! run its tests, the steps before landing; and, on the landing machine, the steps after landing). A machine Cue
//! checks in Settings → Machines is asked again then. What's learned is kept while Cue runs (`DeskRun::machine_fit`,
//! asked again after `FRESH`).
//!
//! A new item then starts only where it can be done: a machine lacking what the item needs is skipped (one whose
//! folder isn't there yet is fine: Cue downloads the project into it first). When none of them can, it starts on the
//! Desk's landing machine, which may itself be another machine. The lead hears why (`route_words`, `start_note`).
//! Your own choice of a machine for an item, and the lead's `on:`, stay as they are; a place Cue hasn't asked yet, or
//! couldn't reach, is taken as able, as before.

use crate::desk::hub::landing::{health, no_pi};
use crate::desk::hub::landing::lands_on::{folder_on, lands_on, run_at};
use crate::desk::hub::prelude::*;
use crate::desk::DeskItem;
use std::collections::BTreeSet;

/// How long what a machine has is trusted before it's asked again.
pub(crate) const FRESH: u64 = 10 * 60 * 1000;
/// How long asking one machine may take.
pub(crate) const ASK_LIMIT: std::time::Duration = std::time::Duration::from_secs(20);

/// What a machine has for one Desk, as Cue last asked it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fit {
    /// When it was asked (ms).
    pub at: u64,
    pub git: bool,
    /// The project's folder there is there, and is a git checkout.
    pub folder: bool,
    pub repo: bool,
    /// Of the programs asked about (`asked`), those it has.
    pub has: BTreeSet<String>,
    pub asked: BTreeSet<String>,
    /// Its folder isn't a checkout: why, in git's own words there ("" when git said nothing).
    pub why: String,
    /// The addresses of its folder's remotes (#1234).
    pub urls: Vec<String>,
    /// Whether its folder is a clone of the Desk's own repository, by their remotes in whatever form each is written
    /// (`same_repo`). None: not known (either side has no remote, or it isn't a checkout).
    pub same: Option<bool>,
    /// Free space where its folder is (or its home, before the folder is there), in KB (#1398). None: not said.
    pub free_kb: Option<u64>,
}

/// The key of Desk `desk`'s fit on `machine` ("" for this Mac).
fn key(desk: &str, machine: &str) -> String {
    format!("{desk}\n{machine}")
}

/// Fit `f`, as Cue learned it of Desk `desk` on `machine`.
pub(crate) fn learn(st: &mut Store, desk: &str, machine: &str, f: Fit) {
    st.desk.run.machine_fit.insert(key(desk, machine), f);
}

/// What item work on Desk `project` runs by way `way`: (to build it, to test it, after landing), as commands. Only
/// the steps of your own (a command), not the app's built-in ones.
fn steps(project: &str, way: &str) -> (Vec<String>, Vec<String>, Vec<String>) {
    let l = crate::desk::hub::answer::desk_lands_way(project, "", way);
    let own = |on: bool, list: &[String]| -> Vec<String> { if on { list.iter().filter(|s| !crate::desk::lands::app_step(s)).map(|s| crate::desk::lands::step_run(s).to_string()).collect() } else { vec![] } };
    let check = own(l.check == "command", &l.check_steps);
    let (tests, build): (Vec<String>, Vec<String>) = check.into_iter().partition(|c| crate::desk::test_runs::looks_like_tests(c));
    let tests = if l.tests == "none" { vec![] } else { tests };
    (build, tests, own(l.after == "command", &l.after_steps))
}

/// The programs `commands` start, each once.
fn programs(commands: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in commands.iter().flat_map(|c| crate::desk::test_runs::programs(c)) {
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// Every program Desk `desk`'s items may need, by any of its ways: what each place is asked about.
fn all_programs(desk: &str) -> Vec<String> {
    let l = crate::desk::hub::answer::desk_lands_way(desk, "", "");
    let mut ways = vec![String::new()];
    ways.extend(l.ways.iter().map(|w| w.name.clone()));
    let mut all = Vec::new();
    for w in ways {
        let (b, t, a) = steps(desk, &w);
        all.extend(b);
        all.extend(t);
        all.extend(a);
    }
    programs(&all)
}

/// Where Desk `desk`'s new items may start ("" for this Mac), in the order you ticked them.
fn spread(desk: &str) -> Vec<String> {
    crate::desk::hub::answer::desk_machines(desk).spread()
}

/// The folder of Desk `desk`'s project on `machine`, as what it's asked is asked in.
pub(crate) fn folder_asked(st: &Store, desk: &str, machine: &str) -> Option<String> {
    folder_on(st, desk, machine).or_else(|| Some(crate::desk::hub::core::view::desk_folder(st, desk)).filter(|f| machine.is_empty() && !f.is_empty()))
}

/// Whether `machine` was asked for Desk `desk` at `since` or later.
pub(crate) fn asked_since(st: &Store, desk: &str, machine: &str, since: u64) -> bool {
    st.desk.run.machine_fit.get(&key(desk, machine)).is_some_and(|f| f.at >= since)
}

/// Whether Desk `desk` has a choice of places at all: more than one to start on, or a landing machine that isn't
/// the one it starts on. Only then is what each has asked (its free disk always is: health.rs `desk_ask_disk`).
fn has_choice(st: &Store, desk: &str) -> bool {
    let list = spread(desk);
    list.len() > 1 || list.first().is_some_and(|m| *m != lands_on(st, desk))
}

/// What `machine` lacks for item `it`, in a few plain words ("cargo, to build it"), or None: it has all of it, or Cue
/// hasn't learned yet.
pub(crate) fn lacks(st: &Store, it: &DeskItem, machine: &str) -> Option<String> {
    let f = st.desk.run.machine_fit.get(&key(&it.project, machine))?;
    let mut out: Vec<String> = Vec::new();
    if !f.git {
        out.push("git".into());
    } else if let Some(w) = clone_lacks(f) {
        out.push(w);
    }
    let code = !crate::desk::hub::landing::no_code::rules_out(it);
    let (build, tests, after) = steps(&it.project, &it.way);
    let landing = machine == lands_on(st, &it.project);
    let miss = |cmds: &[String]| programs(cmds).into_iter().filter(|p| f.asked.contains(p) && !f.has.contains(p)).collect::<Vec<_>>();
    for (on, cmds, what) in [(code, &build, "to build it"), (code, &tests, "to run its tests"), (landing, &after, "for the steps after landing")] {
        let m = if on { miss(cmds) } else { vec![] };
        if !m.is_empty() {
            out.push(format!("{}, {what}", m.join(", ")));
        }
    }
    (!out.is_empty()).then(|| out.join("; "))
}

/// What a place whose fit is `f` lacks of a clone of the project, in a few plain words, or None: its folder is one
/// (or isn't there yet, and Cue downloads it). Says exactly what failed (#1234): git's own words there, or the
/// repository the folder is a clone of instead.
fn clone_lacks(f: &Fit) -> Option<String> {
    if !f.folder {
        return None;
    }
    if !f.repo {
        let why = f.why.trim();
        let why = why.strip_prefix("fatal:").unwrap_or(why).trim();
        return Some(if why.is_empty() { "a clone of the project (its folder there isn't one)".into() } else { format!("a clone of the project (its folder there isn't one: git there says \"{why}\")") });
    }
    (f.same == Some(false)).then(|| {
        let theirs = f.urls.iter().map(|u| repo_key(u)).collect::<Vec<_>>().join(", ");
        format!("a clone of the project (its folder there is a clone of {theirs}, another repository)")
    })
}

/// Of `list` (where item `it` may start), the places that can do it; with none that can, its Desk's landing machine.
/// A place taking no work now (#1398, health.rs) is left out; with every one of them off, they're kept and the item
/// waits for one to take work again (`remote_place::has_room`). A Pi item leaves out places without Pi too (#1700).
pub(crate) fn able(st: &Store, it: &DeskItem, list: Vec<String>) -> Vec<String> {
    let on: Vec<String> = list.iter().filter(|m| no_pi::off_for(st, it, m).is_none()).cloned().collect();
    if on.is_empty() {
        return list;
    }
    if !has_choice(st, &it.project) {
        return on;
    }
    let ok: Vec<String> = on.iter().filter(|m| lacks(st, it, m).is_none()).cloned().collect();
    if !ok.is_empty() {
        return ok;
    }
    let landing = lands_on(st, &it.project);
    if no_pi::off_for(st, it, &landing).is_some() { on } else { vec![landing] }
}

/// The name a place goes by in what the lead is told.
fn shown(machine: &str) -> String {
    if machine.is_empty() { "this Mac".to_string() } else { crate::machines::display_name(machine) }
}

/// Why item `it` won't start on some of the places its Desk sends items to, and where it starts instead: (the words,
/// a key that changes only when that does). None when it isn't kept off any, or you or the lead named its place.
fn skipped(st: &Store, it: &DeskItem) -> Option<(String, String)> {
    // Nor one going back to its work on a machine (#2194).
    let back = crate::desk::hub::landing::work_there::back_to(it).is_some();
    if back || it.start_on.is_some() || it.on_machine.is_some() || it.in_repo.is_some() || !has_choice(st, &it.project) {
        return None;
    }
    let list = spread(&it.project);
    // Taking no work now (#1398): said as that, not as something it lacks.
    let off: Vec<(String, String)> = list.iter().filter_map(|m| match no_pi::off_for(st, it, m) {
        Some(w) => Some((m.clone(), w)),
        None => lacks(st, it, m).map(|w| (m.clone(), format!("{} lacks {w}", shown(m)))),
    }).collect();
    if off.is_empty() || off.len() == list.len() && list.iter().all(|m| no_pi::off_for(st, it, m).is_some()) {
        // All of them off: the item waits, and its row says why (`room_words`).
        return None;
    }
    let ok = able(st, it, list.clone());
    let landing = lands_on(st, &it.project);
    let whys = off.iter().map(|(_, w)| w.clone()).collect::<Vec<_>>().join("; ");
    let names = off.iter().map(|(m, _)| shown(m)).collect::<Vec<_>>().join(" or ");
    let fell_back = ok == [landing.clone()] && (off.iter().any(|(m, _)| *m == landing) || !list.contains(&landing));
    let to = if fell_back {
        format!("It starts on {}, where this Desk's work lands, instead", shown(&landing))
    } else {
        format!("It starts on {} instead", ok.iter().map(|m| shown(m)).collect::<Vec<_>>().join(" or "))
    };
    let words = format!("Noted: #{} won't start on {names}: {whys}. {to}.", it.id);
    Some((words, format!("fit:{}", off.iter().map(|(m, w)| format!("{m}={w}")).collect::<Vec<_>>().join(","))))
}

/// For the lead's route of item `id` to a new session: why it won't start where its Desk would send it, said with
/// the route's answers (and kept on the item, so its start doesn't say it again). None: nothing to say yet.
pub(crate) fn route_words(st: &mut Store, id: &str) -> Option<String> {
    let (words, k) = skipped(st, st.desk.item(id)?)?;
    let it = st.desk.item_mut(id)?;
    if it.fed.get(crate::desk::feed::ChangeKind::Machine.as_str()).is_some_and(|x| *x == k) {
        return None;
    }
    it.fed.insert(crate::desk::feed::ChangeKind::Machine.as_str().to_string(), k);
    Some(words)
}

/// As item `id`'s new session starts (Cue having just asked the places): the same words to its lead, unless its
/// route said them already.
pub(crate) fn start_note(st: &mut Store, id: &str, now: u64) -> bool {
    let Some(it) = st.desk.item(id) else { return false };
    let project = it.project.clone();
    let Some((words, k)) = skipped(st, it) else { return false };
    crate::desk::hub::lead::feed::note(st, &project, id, crate::desk::feed::ChangeKind::Machine, words, &k, now)
}

/// The lead's `on:` for item `id` named place `o`, and it lacks what the item needs: where it starts instead, the
/// Desk's landing machine, and the words the lead is told. None: it starts there as said (or you chose a place for
/// it, or `o` is where the Desk lands).
pub(crate) fn on_instead(st: &Store, id: &str, o: &crate::desk::OnMachine) -> Option<(crate::desk::OnMachine, String)> {
    let it = st.desk.item(id)?;
    // Routed to another repository (#1182): the Desk's landing machine has no clone of it to start in.
    // Nor moved off its work there (#2194).
    if it.start_on.is_some() || it.in_repo.is_some() || it.remote.as_ref().is_some_and(|r| r.machine == o.machine) {
        return None;
    }
    let landing = lands_on(st, &it.project);
    if landing == o.machine {
        return None;
    }
    let why = lacks(st, it, &o.machine)?;
    let there = if landing.is_empty() { crate::desk::OnMachine::default() } else { crate::desk::OnMachine { folder: folder_on(st, &it.project, &landing)?, machine: landing.clone() } };
    let words = format!("Noted: #{id} won't start on {}: {} lacks {why}. It starts on {}, where this Desk's work lands, instead.", shown(&o.machine), shown(&o.machine), shown(&landing));
    Some((there, words))
}

/// Just before item `id`'s new session starts, with its places just asked: the lead's `on:` a place that turned out
/// to lack what it needs moves to the landing machine, and the lead hears why. Whether it moved.
pub(crate) fn on_moved(st: &mut Store, id: &str, now: u64) -> bool {
    let Some(o) = st.desk.item(id).and_then(|i| i.on_machine.clone()) else { return false };
    let Some((there, words)) = on_instead(st, id, &o) else { return false };
    let Some(it) = st.desk.item_mut(id) else { return false };
    let project = it.project.clone();
    it.on_machine = Some(there.clone());
    let k = format!("fit:on:{}>{}", o.machine, there.machine);
    crate::desk::hub::lead::feed::note(st, &project, id, crate::desk::feed::ChangeKind::Machine, words, &k, now);
    true
}

/// The first lines of what a place is asked (#1198): its PATH as your login shell sets it, as the steps run with
/// (`$SHELL -lc`, desk/lands.rs) and scripts/self-install.sh's `login_path` finds tools, with the usual tool folders
/// after it. Cue started from the Dock, or a machine's non-login shell over its link, has only the system's own
/// PATH, so node from nvm, Homebrew's tools and ~/.cargo/bin's would be taken as missing.
const LOGIN_PATH: &str = "cue_login=\"$(\"${SHELL:-/bin/sh}\" -lc 'printf %s \"$PATH\"' 2>/dev/null </dev/null || true)\"\nPATH=\"${cue_login:+$cue_login:}$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH\"; export PATH\n";

/// What a place is asked: git, the folder, and each program, by markers its shell's own words can't be read as.
pub(crate) fn ask_script(folder: Option<&str>, programs: &[String]) -> String {
    let q = crate::safe_git::sh_quote;
    // Git as in the folder itself (#1234): nothing from the environment pointing it at another repository, and a
    // folder owned by another account there still read; what git said kept when it isn't a checkout, and its remotes'
    // addresses when it is.
    let cd = match folder {
        Some(f) => format!(
            "if cd {} 2>/dev/null; then echo CUEFIT:folder; unset GIT_DIR GIT_WORK_TREE GIT_COMMON_DIR GIT_INDEX_FILE GIT_CEILING_DIRECTORIES\n\
             if cue_out=$(git -c safe.directory='*' rev-parse --is-inside-work-tree 2>&1 </dev/null); then echo CUEFIT:repo; git -c safe.directory='*' remote -v 2>/dev/null </dev/null | while read -r cue_n cue_u cue_r; do echo \"CUEFIT:url:$cue_u\"; done\n\
             else printf 'CUEFIT:why:%s\\n' \"$(printf '%s\\n' \"$cue_out\" | grep . | tail -n 1)\"; fi\nfi\n",
            crate::machines::remote_dir(f)
        ),
        None => String::new(),
    };
    let progs: String = programs.iter().map(|p| format!("command -v {} >/dev/null 2>&1 && echo CUEFIT:has:{}\n", q(p), q(p))).collect();
    // Free space where the folder is (or home), in KB (#1398).
    let free = "df -Pk . 2>/dev/null </dev/null | awk 'NR==2 {print \"CUEFIT:free:\" $4}'\n";
    // In Cue's own tests, the real disk of the Mac they run on is never what's read (#2202).
    #[cfg(test)]
    let free = format!("{}{free}", crate::testing::disk::STAND_IN);
    format!("{LOGIN_PATH}command -v git >/dev/null 2>&1 && echo CUEFIT:git\n{cd}{progs}{free}true\n")
}

/// What a place said to `ask_script`, as its fit. A script by its path (`./build.sh`) is only asked about in the
/// project's folder there: with that folder not there yet, it isn't counted as missing.
pub(crate) fn read_said(said: &str, programs: &[String], now: u64) -> Fit {
    let marks: Vec<&str> = said.lines().filter_map(|l| l.trim().strip_prefix("CUEFIT:")).collect();
    let folder = marks.contains(&"folder");
    let has: BTreeSet<String> = marks.iter().filter_map(|m| m.strip_prefix("has:")).map(str::to_string).collect();
    let asked = programs.iter().filter(|p| folder || !p.contains('/')).cloned().collect();
    let why = marks.iter().filter_map(|m| m.strip_prefix("why:")).last().unwrap_or("").to_string();
    let mut urls: Vec<String> = Vec::new();
    for u in marks.iter().filter_map(|m| m.strip_prefix("url:")).map(str::trim).filter(|u| !u.is_empty()) {
        if !urls.iter().any(|x| x == u) {
            urls.push(u.to_string());
        }
    }
    let free_kb = marks.iter().filter_map(|m| m.strip_prefix("free:")).filter_map(|n| n.trim().parse().ok()).last();
    Fit { at: now, git: marks.contains(&"git"), folder, repo: marks.contains(&"repo"), has, asked, why, urls, same: None, free_kb }
}

/// A repository's address as one key, whatever form it's written in (#1234): `git@github.com:o/r.git`,
/// `ssh://git@github.com/o/r`, `https://github.com/o/r.git` and `https://user@github.com/o/r/` are all
/// `github.com/o/r`. Never with a login or password in it, so it can be shown. A folder's path stays a path.
pub(crate) fn repo_key(url: &str) -> String {
    let u = url.trim();
    let (host, path) = if let Some((scheme, rest)) = u.split_once("://") {
        let rest = if scheme.eq_ignore_ascii_case("file") { return tidy_path(rest) } else { rest };
        let (auth, path) = rest.split_once('/').unwrap_or((rest, ""));
        let host = auth.rsplit_once('@').map_or(auth, |(_, h)| h);
        // A port is how it's reached, not which repository it is.
        let host = host.rsplit_once(':').filter(|(_, p)| p.chars().all(|c| c.is_ascii_digit())).map_or(host, |(h, _)| h);
        (host.to_string(), path.to_string())
    } else if let Some((auth, path)) = u.split_once(':').filter(|(a, _)| !a.contains('/') && !a.is_empty()) {
        // scp form: [user@]host:path.
        (auth.rsplit_once('@').map_or(auth, |(_, h)| h).to_string(), path.to_string())
    } else {
        return tidy_path(u);
    };
    let host = host.to_ascii_lowercase();
    let path = path.trim_start_matches('~').trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path).trim_end_matches('/');
    // GitHub, GitLab and Bitbucket names don't care about case.
    let path = if ["github.com", "gitlab.com", "bitbucket.org"].contains(&host.as_str()) { path.to_ascii_lowercase() } else { path.to_string() };
    format!("{host}/{path}")
}

fn tidy_path(p: &str) -> String {
    let p = p.trim_end_matches('/');
    let p = p.strip_suffix("/.git").or_else(|| p.strip_suffix(".git")).unwrap_or(p);
    p.trim_end_matches('/').to_string()
}

/// Whether a folder whose remotes are `there` is a clone of the repository whose remotes are `home`: any of them the
/// same (`repo_key`). None when either has none, so a folder is never turned away for want of a remote.
pub(crate) fn same_repo(home: &[String], there: &[String]) -> Option<bool> {
    if home.is_empty() || there.is_empty() {
        return None;
    }
    let keys: Vec<String> = home.iter().map(|u| repo_key(u)).collect();
    Some(there.iter().any(|u| keys.contains(&repo_key(u))))
}

/// The addresses of the remotes of the repository in `folder` on this Mac.
fn remotes_here(folder: &str) -> Vec<String> {
    if folder.is_empty() {
        return vec![];
    }
    let out = std::process::Command::new("git").args(["-C", folder, "remote", "-v"]).stdin(std::process::Stdio::null()).output();
    let Ok(o) = out else { return vec![] };
    let mut urls: Vec<String> = Vec::new();
    for u in String::from_utf8_lossy(&o.stdout).lines().filter_map(|l| l.split_whitespace().nth(1)) {
        if !urls.iter().any(|x| x == u) {
            urls.push(u.to_string());
        }
    }
    urls
}

impl Hub {
    /// Ask each place Desk `desk`'s new items may start on, and its landing machine, what it has for it (`extra`
    /// too: the place the lead named for an item): those not asked in the last `FRESH` (all of them with `again`).
    /// Over each machine's link, a shell here for this Mac; one that doesn't answer is left as not known. Takes a
    /// moment: never with the store held.
    pub(crate) fn desk_learn_fit(&self, desk: &str, extra: Option<&str>, again: bool) {
        let now = now_ms();
        let (asks, here): (Vec<(String, Option<String>)>, String) = self.read(|st| {
            let here = crate::desk::hub::core::view::desk_folder(st, desk);
            let landing = lands_on(st, desk);
            // A place taking no work (#1398) is asked again even with no choice of places: so it comes back.
            let any_off = spread(desk).iter().chain([&landing]).any(|m| health::off(st, m).is_some());
            if !has_choice(st, desk) && extra.is_none_or(|m| m == landing) && !any_off {
                return (vec![], here);
            }
            let mut places = spread(desk);
            for m in [Some(landing.as_str()), extra].into_iter().flatten() {
                if !places.iter().any(|p| p == m) {
                    places.push(m.to_string());
                }
            }
            let asks = places
                .into_iter()
                .filter(|m| again || st.desk.run.machine_fit.get(&key(desk, m)).is_none_or(|f| now.saturating_sub(f.at) > FRESH))
                .filter(|m| m.is_empty() || crate::machines::get(m).is_some())
                .map(|m| (m.clone(), folder_asked(st, desk, &m)))
                .collect();
            (asks, here)
        });
        if asks.is_empty() {
            return;
        }
        let progs = all_programs(desk);
        // The Desk's own repository, by its remotes here: a folder there of another repository isn't its clone.
        let home = remotes_here(&here);
        let mut said_any = false;
        for (m, folder) in asks {
            // Not answering takes it off new work (#1398); the finishing tick asks it again a minute on
            // (`desk_health_tick`), and it's back once it answers.
            let said = match run_at(&m, &ask_script(folder.as_deref(), &progs), ASK_LIMIT) {
                Ok(s) => s,
                Err(e) => {
                    self.look_here_now();
                    said_any |= self.write(|st| health::no_answer(st, &m, &e, now));
                    continue;
                }
            };
            let mut f = read_said(&said, &progs, now);
            if f.repo {
                f.same = same_repo(&home, &f.urls);
            }
            let free = f.free_kb;
            said_any |= self.write(|st| {
                learn(st, desk, &m, f);
                health::answered(st, &m, free, now)
            });
        }
        if said_any {
            self.desk_health_said();
        }
    }

    /// Settings → Machines checked `machine`: every Desk that may start items there, or lands there, asks it again.
    /// What each lacks, for the check's answer: [{desk, name, lacks}].
    pub(crate) fn desk_fit_of_machine(&self, machine: &str) -> Vec<Value> {
        // Independent Desks and the older project-keyed ones, known by their lead (as the full run lists them).
        let desks: Vec<(String, String)> = self.read(|st| {
            let mut all: Vec<&String> = st.desk.spaces.keys().chain(st.desk.lead.keys()).collect();
            all.sort();
            all.dedup();
            all.into_iter().filter(|d| spread(d).iter().any(|m| m == machine) || lands_on(st, d) == machine).map(|d| (d.clone(), st.desk.name_of(d).to_string())).collect()
        });
        let mut out = Vec::new();
        for (d, name) in desks {
            self.desk_learn_fit(&d, None, true);
            let lacks = self.read(|st| {
                // As for an item that changes code, landing by the Desk's own way.
                let probe = DeskItem { project: d.clone(), ..Default::default() };
                lacks(st, &probe, machine)
            });
            out.push(json!({ "desk": d, "name": name, "lacks": lacks }));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_place_said_is_read_and_a_script_isnt_missing_where_the_folder_isnt_there_yet() {
        let progs = vec!["cargo".to_string(), "./build.sh".to_string()];
        let f = read_said("Welcome!\nCUEFIT:git\nCUEFIT:folder\nCUEFIT:repo\nCUEFIT:has:cargo\n", &progs, 5);
        assert!(f.git && f.folder && f.repo && f.at == 5);
        assert_eq!(f.has.iter().cloned().collect::<Vec<_>>(), vec!["cargo"]);
        assert!(f.asked.contains("./build.sh"), "asked in the folder: it's missing");
        let f = read_said("CUEFIT:git\n", &progs, 5);
        assert!(!f.folder && !f.asked.contains("./build.sh") && f.asked.contains("cargo"), "{f:?}");
    }

    /// #1234: one repository, whatever form its address is written in.
    #[test]
    fn a_repository_is_the_same_whatever_form_its_address_takes() {
        let forms = [
            "git@github.com:Owner/Repo.git",
            "git@github.com:owner/repo",
            "ssh://git@github.com/owner/repo.git",
            "ssh://git@github.com:22/owner/repo",
            "https://github.com/owner/repo.git",
            "https://github.com/owner/repo/",
            "https://someone:secret@github.com/owner/repo",
            "http://github.com/owner/repo",
            "git://github.com/owner/repo.git",
        ];
        for f in forms {
            assert_eq!(repo_key(f), "github.com/owner/repo", "{f}");
        }
        assert!(!repo_key("https://someone:secret@github.com/owner/repo").contains("secret"), "never shows a password");
        assert_eq!(repo_key("git@example.org:Team/App.git"), "example.org/Team/App", "case kept off the big hosts");
        assert_eq!(repo_key("/srv/git/app.git"), "/srv/git/app");
        assert_eq!(repo_key("file:///srv/git/app.git/"), "/srv/git/app");
        assert_ne!(repo_key("git@github.com:owner/repo"), repo_key("git@github.com:owner/repo-docs"));
        let home = vec!["https://github.com/owner/repo.git".to_string()];
        assert_eq!(same_repo(&home, &["git@github.com:owner/repo.git".into()]), Some(true));
        assert_eq!(same_repo(&home, &["git@github.com:owner/other.git".into(), "ssh://git@github.com/owner/repo".into()]), Some(true), "any remote");
        assert_eq!(same_repo(&home, &["git@github.com:owner/other.git".into()]), Some(false));
        assert_eq!(same_repo(&home, &[]), None, "a folder without a remote isn't turned away");
        assert_eq!(same_repo(&[], &["git@github.com:owner/repo".into()]), None);
    }

    fn git_in(dir: &std::path::Path, args: &[&str]) {
        let ok = std::process::Command::new("git").current_dir(dir).args(args).env("GIT_CONFIG_NOSYSTEM", "1").output().unwrap();
        assert!(ok.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&ok.stderr));
    }

    /// The script, as a machine runs it, with `home` as its home.
    fn ask_with_home(home: &std::path::Path, folder: &str) -> Fit {
        let out = std::process::Command::new("/bin/sh")
            .args(["-c", &ask_script(Some(folder), &[])])
            .env("HOME", home)
            .env("SHELL", "/bin/sh")
            // Set as a stray environment can: the check still looks at the folder itself.
            .env("GIT_DIR", home.join("nowhere"))
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap();
        read_said(&String::from_utf8_lossy(&out.stdout), &[], 1)
    }

    /// #1234: a folder given with ~ that is a clone of the Desk's repository, by any form of its address, is its
    /// clone; one of another repository, or not a checkout at all, says exactly why not.
    #[test]
    fn a_clone_under_home_by_any_address_is_the_projects_clone_and_a_folder_that_isnt_says_why() {
        let home = std::env::temp_dir().join(format!("cue-fit-clone-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let ours = vec!["https://github.com/owner/repo.git".to_string()];
        for (i, url) in ["git@github.com:owner/repo.git", "ssh://git@github.com/owner/repo", "https://github.com/owner/repo"].iter().enumerate() {
            let dir = home.join(format!("code/app {i}"));
            std::fs::create_dir_all(&dir).unwrap();
            git_in(&dir, &["init", "-q"]);
            git_in(&dir, &["remote", "add", "origin", url]);
            let mut f = ask_with_home(&home, &format!("~/code/app {i}"));
            assert!(f.git && f.folder && f.repo, "{url}: {f:?}");
            assert_eq!(f.urls, vec![url.to_string()]);
            f.same = same_repo(&ours, &f.urls);
            assert_eq!(f.same, Some(true), "{url}");
            assert_eq!(clone_lacks(&f), None, "{url}: {f:?}");
        }
        // Another repository's clone.
        let other = home.join("code/other");
        std::fs::create_dir_all(&other).unwrap();
        git_in(&other, &["init", "-q"]);
        git_in(&other, &["remote", "add", "origin", "git@github.com:owner/repo-docs.git"]);
        let mut f = ask_with_home(&home, "~/code/other");
        f.same = same_repo(&ours, &f.urls);
        assert_eq!(clone_lacks(&f).as_deref(), Some("a clone of the project (its folder there is a clone of github.com/owner/repo-docs, another repository)"));
        // Not a checkout: git's own words.
        let notes = home.join("notes");
        std::fs::create_dir_all(&notes).unwrap();
        std::fs::write(notes.join("todo.txt"), "mine\n").unwrap();
        let f = ask_with_home(&home, "~/notes");
        assert!(f.folder && !f.repo, "{f:?}");
        let w = clone_lacks(&f).unwrap();
        assert!(w.starts_with("a clone of the project (its folder there isn't one: git there says \"not a git repository"), "{w}");
        // Not there yet: Cue downloads it, so nothing's lacking.
        assert_eq!(clone_lacks(&ask_with_home(&home, "~/code/new")), None);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn the_script_asks_for_git_the_folder_and_each_program_quoted() {
        let s = ask_script(Some("~/code/my app"), &["cargo".into(), "it's".into()]);
        assert!(s.contains("command -v git") && s.contains("cd \"$HOME\"'/code/my app'") && s.contains("CUEFIT:repo"), "{s}");
        let out = std::process::Command::new("/bin/sh").args(["-c", &ask_script(None, &["sh".into(), "no-such-program-cue".into()])]).output().unwrap();
        let said = String::from_utf8_lossy(&out.stdout).to_string();
        assert!(said.contains("CUEFIT:has:sh") && !said.contains("no-such-program-cue"), "{said}");
    }

    /// #1198: node only on the PATH the login shell sets (as nvm does), cargo only in ~/.cargo/bin, Cue's own PATH
    /// the system's bare one: both are found.
    #[test]
    fn tools_on_the_login_shells_path_and_in_cargo_bin_are_found() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("cue-fit-path-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let exe = |p: &std::path::Path, body: &str| {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, body).unwrap();
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
        };
        let nvm = dir.join(".nvm/versions/node/v22.0.0/bin");
        // A name no system folder has (this Mac may have a real node in Homebrew's, which is added too).
        exe(&nvm.join("cue-nvm-node"), "#!/bin/sh\n");
        exe(&dir.join(".cargo/bin/cargo"), "#!/bin/sh\n");
        // A login shell whose profile puts nvm's node first, as ~/.zprofile's nvm lines do.
        let shell = dir.join("login-shell");
        exe(&shell, &format!("#!/bin/sh\nPATH='{}':\"$PATH\"; export PATH\nshift\nexec /bin/sh -c \"$1\"\n", nvm.display()));
        let ask = |shell: &std::path::Path| {
            let out = std::process::Command::new("/bin/sh")
                .args(["-c", &ask_script(None, &["cue-nvm-node".into(), "cargo".into()])])
                .env_clear()
                .env("PATH", "/usr/bin:/bin")
                .env("HOME", &dir)
                .env("SHELL", shell)
                .stdin(std::process::Stdio::null())
                .output()
                .unwrap();
            String::from_utf8_lossy(&out.stdout).to_string()
        };
        let said = ask(&shell);
        assert!(said.contains("CUEFIT:git") && said.contains("CUEFIT:has:cue-nvm-node") && said.contains("CUEFIT:has:cargo"), "{said}");
        // A login shell that fails: still ~/.cargo/bin, and nothing it would have added.
        let said = ask(&dir.join("no-such-shell"));
        assert!(said.contains("CUEFIT:has:cargo") && !said.contains("CUEFIT:has:cue-nvm-node"), "{said}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
