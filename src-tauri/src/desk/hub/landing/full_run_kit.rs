//! The full run's parts (docs/faster-checks-plan.md, docs/dev/test-speed.md "Full run"): what runs every test of Cue
//! at one commit (`FullRunner`: the app's is full_run_script.rs, a test's its own), what it's asked and what it
//! answers (scripts/full-run.sh's result file), and what Cue keeps of it between launches. No hub here: the Desk's
//! side is full_run.rs.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// How long a run on this machine waits for a moment when nothing of the project is being built or installed.
/// The default: each Desk's own is in its Limits (#1551, desk/lands_limits.rs `FULL_QUIET`).
pub(crate) const QUIET_WAIT_MS: u64 = crate::desk::lands::limits::FULL_QUIET.default as u64 * 60_000;

/// How long a run on another machine may take in all before Cue stops waiting and runs it here: an hour for the run
/// and its search for the commit that broke it, and 30 minutes more with no answer.
/// The default: each Desk's own is in its Limits (#1551, `FULL_LIMIT`).
pub(crate) const MACHINE_LIMIT_MS: u64 = crate::desk::lands::limits::FULL_LIMIT.default as u64 * 60_000;

/// One run asked for: every test of `repo` (a main checkout on this machine) at commit `at`; `since`: the last commit
/// that passed ("" for none), so a failure is traced to a commit after it. `machine` "": on this machine; else that
/// machine (as Cue names it), reached as `host`, in the project's clone `folder` there.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct FullRunAsk {
    pub repo: String,
    pub at: String,
    pub since: String,
    pub machine: String,
    pub host: String,
    pub folder: String,
    /// Made anew though the script has a result for these commits already (`--again`): the run after one this Mac
    /// slept through (#1652), whose failed result the script would otherwise hand back unrun.
    pub again: bool,
}

/// The commit a failed run was traced to.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Culprit {
    #[serde(default)]
    pub commit: String,
    #[serde(default)]
    pub subject: String,
}

/// A commit a failed run was traced to, with the names of its `failed` that first fail there.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Traced {
    #[serde(default)]
    pub commit: String,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub failed: Vec<String>,
}

impl Traced {
    pub(crate) fn culprit(&self) -> Culprit {
        Culprit { commit: self.commit.clone(), subject: self.subject.clone() }
    }
}

/// What a run found, as its result file says (the fields Cue acts on, and those a session reads in `result_file()`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct FullRunResult {
    /// The commit it ran at ("" when the file doesn't say).
    #[serde(default)]
    pub at: String,
    pub passed: bool,
    #[serde(default)]
    pub failed: Vec<String>,
    /// The newest of `culprits`: the commit that broke main last.
    #[serde(default)]
    pub culprit: Option<Culprit>,
    /// Every commit the run's failures were traced to, oldest first, each with what it broke (#1381): each failing
    /// test is blamed on the first commit where it fails. Empty from a script older than that: `culprit` broke all.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub culprits: Vec<Traced>,
    #[serde(default)]
    pub culprit_note: Option<String>,
    #[serde(default)]
    pub tail: Option<String>,
    #[serde(default)]
    pub steps: Vec<StepResult>,
    /// The names of `failed` that passed when run once more: they fail only sometimes.
    #[serde(default)]
    pub flaky: Vec<String>,
    /// When it began and ended (ms since 1970; 0 when the file doesn't say).
    #[serde(default)]
    pub started: u64,
    #[serde(default)]
    pub ended: u64,
}

/// One step of a run as its result file says: its name, whether it passed, and its log's path where it ran. The desk
/// e2e step (docs/dev/desk-e2e.md) also names what failed in it (`failed`) and why (`note`); `skipped` when it
/// couldn't run there (no Docker), which doesn't fail the run. `advisory` is from runs made while desk e2e never
/// failed the run.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct StepResult {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub ok: bool,
    /// How many seconds it took (0 when the file doesn't say).
    #[serde(default)]
    pub secs: u64,
    #[serde(default)]
    pub log: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub advisory: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub skipped: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failed: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

impl FullRunResult {
    /// The first failed step's log ("" for none): where the whole of what failed is. A skipped or advisory step's isn't.
    pub(crate) fn failed_log(&self) -> &str {
        self.steps.iter().find(|s| !s.ok && !s.advisory && !s.skipped && !s.log.is_empty()).map_or("", |s| s.log.as_str())
    }

    /// Every commit its failures were traced to, oldest first, each with what it broke: `culprits`, or from a result
    /// without them, `culprit` with all of `failed`.
    pub(crate) fn traced(&self) -> Vec<Traced> {
        if !self.culprits.is_empty() {
            return self.culprits.iter().filter(|t| !t.commit.is_empty()).cloned().collect();
        }
        self.culprit.iter().filter(|c| !c.commit.is_empty()).map(|c| Traced { commit: c.commit.clone(), subject: c.subject.clone(), failed: self.failed.clone() }).collect()
    }

    /// Whether it failed only on what passed when run once more (#1889): each of `failed` is in `flaky`. The script
    /// still says it failed; Cue counts it as passed, naming those tests.
    pub(crate) fn only_flaky(&self) -> bool {
        !self.passed && !self.failed.is_empty() && self.failed.iter().all(|f| self.flaky.contains(f))
    }
}

/// A result file's text read: None when it isn't one.
pub(crate) fn parse(text: &str) -> Option<FullRunResult> {
    serde_json::from_str(text.trim()).ok()
}

/// How a run ended.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum FullRunEnd {
    /// It ran: what it found.
    Result(FullRunResult),
    /// It couldn't be made (the machine didn't answer, the script refused): why.
    NotMade(String),
}

/// What runs every test of a repository at a commit, one run per repository at a time.
pub(crate) trait FullRunner: Send + Sync {
    /// A run begun; it goes on by itself. Err: why it can't begin.
    fn start(&self, ask: &FullRunAsk) -> Result<(), String>;
    /// Whether it knows of a run of `repo`, going or ended and not taken yet. A Cue that quit knows of none, though
    /// the run it left may still be going: asked for the same commits again, the script waits for that one and
    /// answers with its result (scripts/full-run.sh), so `start` with what was kept makes no second run.
    fn going(&self, repo: &str) -> bool;
    /// How `repo`'s run ended, once: None while it's going.
    fn take(&self, repo: &str) -> Option<FullRunEnd>;
    /// `repo`'s run given up on: stopped where it can be, its end never told.
    fn stop(&self, repo: &str);
    /// The step `repo`'s run is at now, as the script names it ("rust tests"), "" when it can't be told (a run on
    /// another machine says nothing till it ends).
    fn step(&self, _repo: &str) -> String {
        String::new()
    }
    /// How long this machine has slept since it started (ms; slept.rs), None when unknown: a run here that
    /// it slept through and failed doesn't count (#1652). A test's runner says its own.
    fn slept_ms(&self) -> Option<u64> {
        crate::slept::slept_ms()
    }
    /// The disk space free where a run on this machine keeps its files (Cue's own folder), in bytes; None when it
    /// can't be told. A run that couldn't be made for want of space is made again once there's `ROOM_TO_RUN` (#1858).
    fn free_bytes(&self) -> Option<u64> {
        free_bytes_at(&crate::server::cue_dir())
    }
}

/// How much free disk space a run that couldn't be made for want of it waits for before it's made again at the same
/// commit (#1858): the clean copy's build is warm, so this is room for its build and tests, not a whole new one.
pub(crate) const ROOM_TO_RUN: u64 = 10 * 1024 * 1024 * 1024;

/// The disk space free to this user on the volume `dir` is on, in bytes; None when it can't be told.
pub(crate) fn free_bytes_at(dir: &std::path::Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(path.as_ptr(), &mut st) } != 0 {
        return None;
    }
    Some((st.f_bavail as u64).saturating_mul(st.f_frsize as u64))
}

/// Whether a run's reason for not being made is the disk being full.
pub(crate) fn no_space(why: &str) -> bool {
    let why = why.to_ascii_lowercase();
    why.contains("no space left") || why.contains("os error 28") || why.contains("disk full")
}

/// A run under way, as kept: the commits, where ("" this machine), when it began (ms), and why it runs on this
/// machine instead of the one picked ("" when it doesn't).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Running {
    pub at: String,
    #[serde(default)]
    pub since: String,
    #[serde(default)]
    pub on: String,
    #[serde(default)]
    pub began: u64,
    #[serde(default)]
    pub instead: String,
    /// How long this machine had slept since it started when the run began here (ms; `FullRunner::slept_ms`), None
    /// on another machine or when unknown (#1652).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slept: Option<u64>,
}

/// What Cue keeps of a repository's full runs between launches.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct FullRunState {
    /// The last commit a run was started on ("" when that run has to be made again).
    #[serde(default)]
    pub started: String,
    /// The last commit that passed.
    #[serde(default)]
    pub passed: String,
    #[serde(default)]
    pub running: Option<Running>,
    /// Since when a run on this machine waits for a quiet moment (ms; 0: none waits).
    #[serde(default)]
    pub wanted_since: u64,
    /// Why the next run goes on this machine instead of the one picked ("": it doesn't).
    #[serde(default)]
    pub instead: String,
    /// The last commit a run finished on, passed or failed ("" for none).
    #[serde(default)]
    pub judged: String,
    /// Since when the main line's head is a commit no run has finished on (ms; 0: one has). The install stops
    /// waiting for a run once this is two hours old (install_pick.rs).
    #[serde(default)]
    pub unrun_since: u64,
    /// The last commit an install may build as if it had passed: one that passed, or one whose run failed on tests
    /// no item of its batch caused ("": see `passed`).
    #[serde(default)]
    pub good: String,
    /// The commit whose run failed with no item to blame, while it is the one in `good` ("": that one passed).
    #[serde(default)]
    pub failing: String,
    /// Since when a failed run traced to an item holds the install on `good` (ms; 0: none does), and that item.
    /// The install stops waiting once this is four hours old (install_pick.rs); a run that passes clears it.
    #[serde(default)]
    pub held_since: u64,
    #[serde(default)]
    pub held_item: String,
    /// The commits a failed run was traced to and an item was told of: none is blamed twice.
    #[serde(default)]
    pub blamed: Vec<String>,
    /// The last failure the lead was told of (what failed, and the commit blamed): the same one isn't told again
    /// (#820). "" once a run passes.
    #[serde(default)]
    pub told_failure: String,
    /// When the run on `passed` ended (ms; 0: not known, kept before this was).
    #[serde(default)]
    pub passed_when: u64,
    /// The last run that finished, as its result file said (None: none has since this was kept). What a session
    /// reads in `result_file()`.
    #[serde(default)]
    pub last: Option<FullRunResult>,
    /// The last run failed while this Mac slept through it (#1652): the next one is made anew (`FullRunAsk::again`),
    /// not answered with that run's result.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub again: bool,
    /// The failed run's commit whose breaking changes were all taken back off main (#1731, take_back.rs): main isn't
    /// closed for it ("": none).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub taken_back: String,
    /// The app to be put back on this commit, the last that passed (#1731), because it runs `back_from`, a change
    /// the full run failed on: started at the next look no install is going ("": nothing to put back).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub back_to: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub back_from: String,
    /// The commit that took `back_from` back off main: an app that has it no longer runs that change, so it isn't put
    /// back ("": it wasn't taken back).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub back_after: String,
    /// The commit a run on this machine couldn't be made on, the lead told once (#1858): it isn't asked for again
    /// till main moves, or, when the disk was full (`not_made_space`), till there's room ("": none).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub not_made: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub not_made_space: bool,
}

impl FullRunState {
    /// The commit an install may build as if it had passed ("" for none).
    pub(crate) fn good(&self) -> &str {
        if self.good.is_empty() { &self.passed } else { &self.good }
    }
}

/// How often the finishing tick looks at a repository nothing is running on.
pub(crate) const LOOK_EVERY_MS: u64 = 60_000;

/// When each Desk folder was last looked at (ms) and whether a run was going then, by Cue's folder and the Desk's.
static LOOKS: std::sync::Mutex<Vec<(String, u64, bool)>> = std::sync::Mutex::new(Vec::new());

fn look_key(folder: &str) -> String {
    format!("{}\n{folder}", crate::server::cue_dir().display())
}

/// Whether `folder` was looked at under a minute ago with nothing running: the tick leaves it till the minute is up.
pub(crate) fn looked_lately(folder: &str, now: u64) -> bool {
    let key = look_key(folder);
    let looks = crate::locking::lock(&LOOKS, "full run looks");
    looks.iter().any(|(k, at, running)| *k == key && !running && now.saturating_sub(*at) < LOOK_EVERY_MS)
}

/// `folder` looked at `now`, a run going on it or not.
pub(crate) fn looked(folder: &str, now: u64, running: bool) {
    let key = look_key(folder);
    let mut looks = crate::locking::lock(&LOOKS, "full run looks");
    looks.retain(|(k, _, _)| *k != key);
    looks.push((key, now, running));
}

/// Where the state is kept: one file in Cue's own folder, repository → its state.
fn state_file() -> std::path::PathBuf {
    crate::server::cue_dir().join("full-run.json")
}

/// States that couldn't be written (the disk full, #1858), by Cue's folder and repository: what the next look goes
/// by till a write goes through. Without it each look read the file's older state (a run still going), asked for
/// that run again, and told the lead it couldn't be made again, every minute.
static UNSAVED: std::sync::Mutex<Vec<(String, FullRunState)>> = std::sync::Mutex::new(Vec::new());

fn load_all() -> HashMap<String, FullRunState> {
    let mut all: HashMap<String, FullRunState> = std::fs::read_to_string(state_file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let mine = look_key("");
    for (key, s) in crate::locking::lock(&UNSAVED, "full run unsaved").iter() {
        if let Some(repo) = key.strip_prefix(&mine) {
            all.insert(repo.to_string(), s.clone());
        }
    }
    all
}

/// `repo`'s state as kept (never with the hub's store held: it reads a file).
pub(crate) fn load(repo: &str) -> FullRunState {
    load_all().remove(repo).unwrap_or_default()
}

/// What's kept of the repository in folder `repo`, however that folder is spelled: None when nothing is.
pub(crate) fn load_known(repo: &str) -> Option<FullRunState> {
    let all = load_all();
    let key = all.keys().find(|k| crate::desk::hub::landing::main_line::same_dir(k, repo)).cloned()?;
    all.get(&key).filter(|s| **s != FullRunState::default()).cloned()
}

/// `text` written whole beside `file`, then moved over it, so a quit mid-write loses nothing.
fn write_whole(file: &std::path::Path, text: &str) -> Result<(), String> {
    let tmp = file.with_extension("json.tmp");
    std::fs::write(&tmp, text).and_then(|()| std::fs::rename(&tmp, file)).map_err(|e| e.to_string())
}

/// `repo`'s state kept, and the result file sessions read written from it.
pub(crate) fn save(repo: &str, state: &FullRunState) {
    let mut all = load_all();
    all.insert(repo.to_string(), state.clone());
    let written = serde_json::to_string_pretty(&all).map_err(|e| e.to_string()).and_then(|t| write_whole(&state_file(), &t));
    let key = look_key(repo);
    let mut unsaved = crate::locking::lock(&UNSAVED, "full run unsaved");
    unsaved.retain(|(k, _)| *k != key);
    if let Err(e) = written {
        eprintln!("cue: desk: couldn't keep the full run's state: {e}");
        unsaved.push((key, state.clone()));
    }
    drop(unsaved);
    write_result_file(repo, state);
}

/// The file any session can read for the last full run of Cue's own project (docs/loops-getting-value.md §8.3):
/// the last commit that passed, the latest run's result (what failed, the commit that broke it, what's flaky),
/// a run going now, and when. Cue writes it each time it keeps the state; nothing reads it back.
pub(crate) fn result_file() -> std::path::PathBuf {
    crate::server::cue_dir().join("full-run-result.json")
}

/// `ms` since 1970 as a UTC time ("2026-11-29T07:33:00Z"); "" for 0.
fn utc(ms: u64) -> String {
    if ms == 0 { String::new() } else { crate::clock::utc(ms) }
}

/// A step as `result_file()` shows it: its name and whether it passed; one that names what failed in it or has a note
/// (desk e2e) also those, and whether it was skipped (or advisory, in an older run).
fn step_summary(st: &StepResult) -> serde_json::Value {
    use serde_json::json;
    // How long it took (#1422): the window tests run beside the Rust and node tests, so a step's time is no longer
    // the gap between the step lines of the run's output.
    if !(st.advisory || st.skipped || !st.failed.is_empty() || !st.note.is_empty()) {
        return json!({ "name": st.name, "ok": st.ok, "secs": st.secs });
    }
    let mut v = json!({ "name": st.name, "ok": st.ok, "secs": st.secs, "failed": st.failed, "note": st.note });
    if st.skipped {
        v["skipped"] = json!(true);
    }
    if st.advisory {
        v["advisory"] = json!(true);
    }
    v
}

/// What `result_file()` holds for `repo` in state `s`, written at `now`.
pub(crate) fn result_summary(repo: &str, s: &FullRunState, now: u64) -> serde_json::Value {
    use serde_json::json;
    let when = |ms: u64| if ms == 0 { serde_json::Value::Null } else { json!(utc(ms)) };
    let last_passed = (!s.passed.is_empty()).then(|| json!({ "commit": s.passed, "when": when(s.passed_when) }));
    let latest = s.last.as_ref().map(|r| {
        let at = if r.at.is_empty() { s.judged.as_str() } else { r.at.as_str() };
        json!({
            "commit": at,
            "passed": r.passed,
            "started": when(r.started),
            "ended": when(r.ended),
            "failed": r.failed,
            "flaky": r.flaky,
            "culprit": r.culprit.as_ref().filter(|c| !c.commit.is_empty()),
            "culprits": r.culprits,
            "culprit_note": r.culprit_note,
            "steps": r.steps.iter().map(step_summary).collect::<Vec<_>>(),
            "tail": r.tail,
        })
    });
    let running = s.running.as_ref().map(|r| json!({ "commit": r.at, "since": if r.since.is_empty() { None } else { Some(&r.since) }, "began": when(r.began) }));
    json!({
        "about": "Cue's last full run of every test of this project, in a clean copy, after each landing on the main line. Read-only: Cue rewrites it. `latest` is the last run that finished; `failed` names Rust tests, node test files, window spec files or a step; `flaky` are those that passed when run once more; each of `steps` says how many seconds it took (`secs`; the window tests run beside the Rust and node tests); `culprit` is the newest commit that broke something (null with `culprit_note` saying why), and `culprits` each commit that did, with what of `failed` it broke: every failing test is blamed on the first commit where it fails. The desk e2e step fails the run as any step does (its checks in `failed` as \"#<bug> <test>\"); its own `failed` and `note` say what it found, and `skipped` means it couldn't run (no Docker), which doesn't fail the run. Compare `latest.commit` and `running.commit` with the main line's head: a newer head hasn't finished a run yet.",
        "repo": repo,
        "written": utc(now),
        "last_passed": last_passed,
        "latest": latest,
        "running": running,
    })
}

/// `result_file()` written for `repo` from `s`.
pub(crate) fn write_result_file(repo: &str, s: &FullRunState) {
    let text = serde_json::to_string_pretty(&result_summary(repo, s, crate::clock::now_ms())).unwrap_or_default();
    if let Err(e) = write_whole(&result_file(), &text) {
        eprintln!("cue: desk: couldn't write the full run's result file: {e}");
    }
}

/// The main checkout of the git folder `cwd` is in, from its `.git` alone (no git run: it's called with the hub's
/// store held): the folder holding a `.git` folder, or for a worktree the folder its `.git` file points into.
fn checkout_of(cwd: &str) -> Option<std::path::PathBuf> {
    let mut dir = std::path::Path::new(cwd);
    loop {
        let dot = dir.join(".git");
        if dot.is_dir() {
            return Some(dir.to_path_buf());
        }
        if let Some(gitdir) = std::fs::read_to_string(&dot).ok().and_then(|t| t.lines().find_map(|l| l.strip_prefix("gitdir:").map(|g| g.trim().to_string()))) {
            let gitdir = std::path::Path::new(&gitdir);
            let gitdir = if gitdir.is_absolute() { gitdir.to_path_buf() } else { dir.join(gitdir) };
            // <main>/.git/worktrees/<name>
            return gitdir.ancestors().find(|a| a.file_name().is_some_and(|n| n == ".git")).and_then(|g| g.parent()).map(|p| p.to_path_buf());
        }
        dir = dir.parent()?;
    }
}

/// The result file's path when it holds a finished or running full run of the project folder `cwd` is in (a main
/// checkout or one of its worktrees, on this Mac); None for any other folder, or before Cue has written one.
pub(crate) fn result_file_for(cwd: &str) -> Option<std::path::PathBuf> {
    let file = result_file();
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).ok()?).ok()?;
    let repo = v.get("repo")?.as_str()?;
    if v.get("latest").is_none_or(|l| l.is_null()) && v.get("running").is_none_or(|r| r.is_null()) && v.get("last_passed").is_none_or(|p| p.is_null()) {
        return None;
    }
    let top = checkout_of(cwd)?;
    crate::desk::hub::landing::main_line::same_dir(&top.to_string_lossy(), repo).then_some(file)
}

/// The items named by commit `subjects`, as a landing writes them ("… (#12)" at the end), in order, each once.
pub(crate) fn ids_in<'a>(subjects: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for s in subjects {
        let Some(id) = s.trim().strip_suffix(')').and_then(|s| s.rsplit_once("(#")).map(|(_, id)| id) else { continue };
        if !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') && !ids.iter().any(|i| i == id) {
            ids.push(id.to_string());
        }
    }
    ids
}

/// The names that failed, for a line: the first eight, and how many more.
pub(crate) fn failed_words(failed: &[String]) -> String {
    if failed.is_empty() {
        return "it didn't say what".into();
    }
    let shown = failed.iter().take(8).cloned().collect::<Vec<_>>().join(", ");
    if failed.len() > 8 { format!("{shown} and {} more", failed.len() - 8) } else { shown }
}

/// " (#1, #2)" for the items a run covered; "" for none.
pub(crate) fn ids_words(ids: &[String]) -> String {
    if ids.is_empty() {
        return String::new();
    }
    format!(" ({})", ids.iter().map(|i| format!("#{i}")).collect::<Vec<_>>().join(", "))
}

#[cfg(test)]
type Fakes = std::sync::Mutex<Vec<(std::path::PathBuf, std::sync::Arc<dyn FullRunner>)>>;

/// The runners tests gave, by the folder their World keeps Cue's data in.
#[cfg(test)]
static FAKES: Fakes = std::sync::Mutex::new(Vec::new());

/// `runner` in place of the app's own for the World whose folder is Cue's now (a test's; it stays across a relaunch).
#[cfg(test)]
pub(crate) fn set_fake(runner: std::sync::Arc<dyn FullRunner>) {
    let home = crate::server::cue_dir();
    let mut all = crate::locking::lock(&FAKES, "full run fakes");
    all.retain(|(h, _)| *h != home);
    all.push((home, runner));
}

/// The runner a test gave this World, if it gave one: a World with none makes no full run at all.
#[cfg(test)]
pub(crate) fn fake() -> Option<std::sync::Arc<dyn FullRunner>> {
    let home = crate::server::cue_dir();
    let all = crate::locking::lock(&FAKES, "full run fakes");
    all.iter().find(|(h, _)| *h == home).map(|(_, r)| r.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_result_file_is_read_and_anything_else_isnt_one() {
        let r = parse(r#"{"at":"a1","since":null,"passed":false,"started":1,"ended":2,"steps":[{"name":"build","ok":true,"secs":3,"log":"x"}],"failed":["a::b","tests/x.test.js"],"culprit":{"commit":"c3","subject":"Footer (#12)"},"culprit_note":null,"tail":"boom"}"#).unwrap();
        assert_eq!((r.passed, r.failed.len(), r.tail.as_deref()), (false, 2, Some("boom")));
        assert_eq!(r.culprit, Some(Culprit { commit: "c3".into(), subject: "Footer (#12)".into() }));
        let ok = parse(r#"{"passed":true,"failed":[],"culprit":null,"culprit_note":null,"tail":null}"#).unwrap();
        assert!(ok.passed && ok.culprit.is_none());
        assert_eq!(parse("ssh: connection refused"), None);
        assert_eq!(parse(r#"{"failed":[]}"#), None, "no word on whether it passed");
    }

    #[test]
    fn an_advisory_step_is_read_and_shown_but_its_log_isnt_the_failures() {
        let r = parse(r##"{"at":"a1","passed":true,"failed":[],"steps":[{"name":"build","ok":true,"secs":3,"log":"b"},{"name":"desk e2e","ok":false,"advisory":true,"secs":9,"log":"d","failed":["#1240 desk_e2e::bug_1240_x","#1246 no check"],"note":""}]}"##).unwrap();
        assert!(r.passed);
        assert_eq!((r.steps[1].advisory, r.steps[1].failed.len()), (true, 2));
        assert_eq!(r.failed_log(), "", "an advisory step's failure isn't where the run's failure is");
        let state = FullRunState { last: Some(r), ..Default::default() };
        let shown = result_summary("/r", &state, 0);
        assert_eq!(shown["latest"]["steps"][0], serde_json::json!({ "name": "build", "ok": true, "secs": 3 }), "each step says how long it took (#1422)");
        assert_eq!(shown["latest"]["steps"][1], serde_json::json!({ "name": "desk e2e", "ok": false, "secs": 9, "advisory": true, "failed": ["#1240 desk_e2e::bug_1240_x", "#1246 no check"], "note": "" }));
        let skipped = parse(r#"{"passed":true,"steps":[{"name":"desk e2e","ok":false,"advisory":true,"failed":[],"note":"skipped: Docker not running"}]}"#).unwrap();
        assert_eq!(skipped.steps[0].note, "skipped: Docker not running");
    }

    #[test]
    fn a_failing_desk_e2e_is_where_the_run_failed_and_a_skipped_one_isnt() {
        let r = parse(r##"{"at":"a1","passed":false,"failed":["#1240 desk_e2e::bug_1240_x"],"steps":[{"name":"build","ok":true,"log":"b"},{"name":"desk e2e","ok":false,"log":"d","failed":["#1240 desk_e2e::bug_1240_x"],"note":""}]}"##).unwrap();
        assert_eq!(r.failed_log(), "d");
        let state = FullRunState { last: Some(r), ..Default::default() };
        let shown = result_summary("/r", &state, 0);
        assert_eq!(shown["latest"]["steps"][1], serde_json::json!({ "name": "desk e2e", "ok": false, "secs": 0, "failed": ["#1240 desk_e2e::bug_1240_x"], "note": "" }));
        let skipped = parse(r#"{"passed":true,"steps":[{"name":"desk e2e","ok":false,"skipped":true,"log":"d","failed":[],"note":"skipped: Docker not running"}]}"#).unwrap();
        assert_eq!(skipped.failed_log(), "", "a skipped step isn't where a failure is");
        let state = FullRunState { last: Some(skipped), ..Default::default() };
        assert_eq!(result_summary("/r", &state, 0)["latest"]["steps"][0]["skipped"], serde_json::json!(true));
    }

    #[test]
    fn items_are_named_by_the_end_of_a_landings_subject() {
        let subjects = ["Header jumps (#12)", "Tidy the readme", "Footer (see #9) (#14)", "Header again (#12)", "Odd (#)", "Half (#1 2)"];
        assert_eq!(ids_in(subjects), vec!["12".to_string(), "14".to_string()]);
        assert_eq!(ids_words(&ids_in(subjects)), " (#12, #14)");
        assert_eq!(ids_words(&[]), "");
    }

    #[test]
    fn many_failed_names_are_cut_short() {
        let names: Vec<String> = (1..=10).map(|n| format!("t{n}")).collect();
        assert_eq!(failed_words(&names), "t1, t2, t3, t4, t5, t6, t7, t8 and 2 more");
        assert_eq!(failed_words(&names[..2]), "t1, t2");
    }
}
