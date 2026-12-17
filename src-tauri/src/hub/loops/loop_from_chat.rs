//! A loop drafted in a chat (docs/cue-loops.md §8.14): asked for a loop, a hosted lead writes one ```cue-loop block
//! (the team skill's rule, hub/loops/mod.rs `team_rules!`); the window draws it as a card after the reply. Start loop runs
//! its setup steps in order, then saves the loop and starts it, as New loop and Start do. It runs in that same chat,
//! the chat its lead, as "Make this a loop" does (loop_sched.rs `loop_draft`), so the loop keeps what the chat knows;
//! a new hosted session in its folder only where the chat can't be used (`lead_here`). A step Cue counts one-way
//! (loop_oneway.rs) runs only when Start carries your approval.

use super::loop_oneway::one_way;
use super::loop_progress;
use super::loop_ready::{self, Ready};
use crate::db::{self, Loop, More, Run, Schedule, SetupStep};
use crate::hub::Hub;
use serde_json::{json, Value};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

/// The most lines of a failing setup step's output said as the error.
const ERR_LINES: usize = 10;

/// One "Before it starts" step: what it runs, in which folder (`~` expanded), and why.
struct Step {
    run: String,
    dir: String,
    why: String,
}

fn home() -> String {
    std::env::var("HOME").unwrap_or_default()
}

/// `p` with a leading `~` as the home folder.
fn expand(p: &str) -> String {
    let p = p.trim();
    match p.strip_prefix('~') {
        Some("") => home(),
        Some(rest) if rest.starts_with('/') => format!("{}{rest}", home()),
        _ => p.to_string(),
    }
}

/// Absolute path `p` with its `.` and `..` worked out (by its words: it may not exist yet).
fn tidy(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            c => out.push(c),
        }
    }
    out
}

/// `dir` is the home folder or inside it.
fn in_home(dir: &str) -> bool {
    let home = home();
    !home.is_empty() && tidy(Path::new(dir)).starts_with(tidy(Path::new(&home)))
}

fn text(draft: &Value, key: &str) -> String {
    draft.get(key).and_then(Value::as_str).unwrap_or("").trim().to_string()
}

/// The loop's folder as the draft says it (`~` expanded).
fn folder_of(draft: &Value) -> String {
    expand(&text(draft, "folder"))
}

/// The draft's setup steps, in order (one with nothing to run is left out). A step with no `in` runs in the folder
/// that holds the loop's.
fn steps(draft: &Value) -> Vec<Step> {
    let folder = folder_of(draft);
    let beside = Path::new(&folder).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
    let list = draft.get("setup").and_then(Value::as_array).cloned().unwrap_or_default();
    list.iter()
        .map(|s| Step { run: text(s, "run"), dir: expand(&text(s, "in")), why: text(s, "why") })
        .filter(|s| !s.run.is_empty())
        .map(|s| Step { dir: if s.dir.is_empty() { beside.clone() } else { s.dir }, ..s })
        .collect()
}

/// The project's main line in git folder `dir`: its local `main` (or `master`, or the branch origin's HEAD names),
/// when that branch is there.
fn local_main(dir: &str) -> Option<String> {
    let git = |args: &[&str]| std::process::Command::new("git").args(args).current_dir(dir).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    let has = |b: &str| git(&["rev-parse", "--verify", "-q", &format!("refs/heads/{b}")]).is_some();
    let named = git(&["symbolic-ref", "-q", "--short", "refs/remotes/origin/HEAD"]).and_then(|r| r.strip_prefix("origin/").map(str::to_string));
    ["main", "master"].into_iter().map(String::from).chain(named).find(|b| has(b))
}

/// Step `s` as Cue runs it: a `git worktree add` that names no start point, or one on origin (`origin/main`), starts
/// from the project's local main instead, so the loop sees every commit there, pushed or not (#582). A start point
/// it names otherwise, a branch it checks out that's there already, and a step Cue can't read word by word (quotes,
/// `&&`, `;`, `|`) run as written.
fn from_local_main(s: &Step) -> String {
    let words: Vec<&str> = s.run.split_whitespace().collect();
    if words.len() < 4 || words[..3] != ["git", "worktree", "add"] || s.run.contains(['&', ';', '|', '"', '\'', '`', '$', '<', '>']) {
        return s.run.clone();
    }
    let (mut new_branch, mut detach, mut at) = (false, false, vec![]);
    let mut i = 3;
    while i < words.len() {
        match words[i] {
            "-b" | "-B" => {
                new_branch = true;
                i += 1;
            }
            "--reason" => i += 1,
            "--detach" | "-d" => detach = true,
            "--orphan" | "--guess-remote" => return s.run.clone(),
            w if w.starts_with('-') => {}
            _ => at.push(i),
        }
        i += 1;
    }
    let Some(main) = local_main(&s.dir) else { return s.run.clone() };
    let mut out: Vec<String> = words.iter().map(|w| w.to_string()).collect();
    match at.as_slice() {
        // A path only: on a new branch (or detached) it starts from main; with neither, git would check out the
        // path's name as a branch from HEAD, so that new branch starts from main (one that's there is left alone).
        [path] => {
            if !new_branch && !detach {
                let name = Path::new(words[*path].trim_end_matches('/')).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let there = std::process::Command::new("git").args(["rev-parse", "--verify", "-q", &format!("refs/heads/{name}")]).current_dir(&s.dir).output().is_ok_and(|o| o.status.success());
                if name.is_empty() || there {
                    return s.run.clone();
                }
                out.splice(3..3, ["-b".to_string(), name]);
            }
            out.push(main);
        }
        // A start point on origin: the local branch of that name when it has everything origin's has.
        [_, start] => {
            let Some(b) = words[*start].strip_prefix("origin/") else { return s.run.clone() };
            let local = if b == "HEAD" { main.clone() } else { b.to_string() };
            let holds = std::process::Command::new("git").args(["merge-base", "--is-ancestor", words[*start], &local]).current_dir(&s.dir).output().is_ok_and(|o| o.status.success());
            if !holds {
                return s.run.clone();
            }
            out[*start] = local;
        }
        _ => return s.run.clone(),
    }
    out.join(" ")
}

/// A `git worktree add` step whose worktree is there already: `folder` exists, is the top of a git worktree, and is
/// on the branch the step names (`-b`/`-B`), the path it adds being `folder`. A second Start after setup made it.
fn made_already(s: &Step, folder: &str) -> bool {
    let words: Vec<&str> = s.run.split_whitespace().collect();
    if words.len() < 4 || words[..3] != ["git", "worktree", "add"] || s.run.contains(['&', ';', '|']) {
        return false;
    }
    let (mut branch, mut path, mut i) = (None, None, 3);
    while i < words.len() {
        match words[i] {
            "-b" | "-B" => {
                branch = words.get(i + 1).copied();
                i += 1;
            }
            w if w.starts_with('-') => {}
            w if path.is_none() => path = Some(w),
            _ => {}
        }
        i += 1;
    }
    let Some(path) = path else { return false };
    let at = Path::new(&s.dir).join(expand(path.trim_matches(['"', '\''])));
    let same = |a: &Path, b: &Path| matches!((std::fs::canonicalize(a), std::fs::canonicalize(b)), (Ok(x), Ok(y)) if x == y);
    if !Path::new(folder).is_dir() || !same(&at, Path::new(folder)) {
        return false;
    }
    let git = |args: &[&str]| std::process::Command::new("git").args(args).current_dir(folder).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    let top = git(&["rev-parse", "--show-toplevel"]).is_some_and(|t| same(Path::new(&t), Path::new(folder)));
    top && branch.is_none_or(|b| git(&["branch", "--show-current"]).as_deref() == Some(b))
}

/// The check command's first word, past `NAME=value` settings, quotes off.
fn check_word(cmd: &str) -> Option<String> {
    let setting = |w: &str| w.split_once('=').is_some_and(|(k, _)| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
    cmd.split_whitespace().find(|w| !setting(w)).map(|w| w.trim_matches(['"', '\'', '(', '{']).to_string())
}

/// The check names a script inside `folder` that isn't there yet: it can only be checked once setup has made it.
fn check_waits_for_setup(cmd: &str, folder: &str) -> bool {
    if cmd.is_empty() || Path::new(folder).is_dir() {
        return false;
    }
    let Some(w) = check_word(cmd).filter(|w| w.contains('/')) else { return false };
    let at = if w.starts_with('/') || w.starts_with('~') { PathBuf::from(expand(&w)) } else { Path::new(folder).join(&w) };
    tidy(&at).starts_with(tidy(Path::new(folder)))
}

/// Why step `run` in `dir` can't be undone, each in a few words (none: reversible).
fn reasons(run: &str, dir: &str) -> Vec<String> {
    one_way(run, dir, &home()).into_iter().map(|o| o.why).collect()
}

/// The draft's `schedule`, when it asks to repeat: `{"every": "daily" | "weekly" | "head", "at": "HH:MM", "day": 0-6}`
/// (a crew task made into a loop from its page's When switch). Anything else: None, a loop that runs once. An "at"
/// that isn't a time is left for the form's check to refuse (24:00 and past).
fn schedule_of(draft: &Value) -> Option<Schedule> {
    let s = draft.get("schedule")?;
    let every = s.get("every").and_then(Value::as_str).unwrap_or("").trim().to_string();
    if !matches!(every.as_str(), "daily" | "weekly" | "head") {
        return None;
    }
    let at = s.get("at").and_then(Value::as_str).unwrap_or("02:00");
    let at_min = at.split_once(':').and_then(|(h, m)| Some(h.trim().parse::<u32>().ok()? * 60 + m.trim().parse::<u32>().ok()?)).unwrap_or(24 * 60);
    let day = s.get("day").and_then(Value::as_u64).unwrap_or(1) as u32;
    Some(Schedule { every, at_min, day, ..Default::default() })
}

/// The draft as the loop New loop would save: the defaults every way in shares (db::DEFAULT_ROUNDS…) where it says
/// nothing.
fn loop_of(draft: &Value, project: String, folder: &str) -> Loop {
    let num = |k: &str| draft.get(k).and_then(Value::as_f64);
    let decide = match text(draft, "decisions").as_str() {
        "every" => "every",
        "none" => "none",
        _ => "oneway",
    };
    let plan = draft.get("plan").and_then(Value::as_array).map(|p| p.iter().filter_map(Value::as_str).map(str::trim).filter(|x| !x.is_empty()).map(String::from).collect()).unwrap_or_default();
    let mut more = More { name: text(draft, "name"), summary: text(draft, "summary"), plan, done_when: text(draft, "done_when"), decide: decide.into(), cwd: folder.to_string(), schedule: schedule_of(draft), ..Default::default() };
    // `"report": true`: it finds and reports to the Desk lead instead of fixing (loop_report.rs).
    more.report = draft.get("report").and_then(Value::as_bool).unwrap_or(false);
    // `"checks": "docs/checks.md"`: its checks page, each problem reported under a check's name (loop_checks.rs).
    more.checks = text(draft, "checks");
    // `"watch_log"` and `"watch_rules"`: a log Cue reads itself each run, flagging lines by its rules (loop_watch.rs).
    more.watch_log = text(draft, "watch_log");
    more.watch_rules = text(draft, "watch_rules");
    // Drafted by a Desk's lead (its LOOP line): what it finds goes back to that Desk (#994).
    more.desk = text(draft, "desk");
    // `"agent": "pi"` or `"codex"`: its new sessions are Pi or Codex (#1683, #1713); anything else Claude Code.
    let agent = text(draft, "agent").to_ascii_lowercase();
    if matches!(agent.as_str(), "pi" | "codex") {
        more.agent = agent;
    }
    if let Some(t) = num("time_min") {
        more.time_min = t.round().max(0.0) as u32;
    }
    if let Some(s) = num("spend_usd") {
        more.spend_usd = s;
    }
    // On Codex: no spend limit, whatever the block says (#1713): Codex reports no cost (ipc::CODEX_NO_SPEND).
    if more.agent == "codex" {
        more.spend_usd = 0.0;
    }
    // Its scope: a list, or the form's comma-separated words.
    more.scope = match draft.get("scope") {
        Some(Value::Array(v)) => v.iter().filter_map(Value::as_str).map(String::from).collect(),
        Some(Value::String(s)) => s.split(',').map(String::from).collect(),
        _ => vec![],
    };
    more.sources.insert("goal".into(), "drafted in a chat".into());
    let reviewer = Some(text(draft, "reviewer")).filter(|r| !r.is_empty()).or_else(|| Some(text(draft, "reviewer_model")).filter(|r| !r.is_empty()));
    Loop {
        project,
        session_id: None,
        goal: text(draft, "goal"),
        check_cmd: text(draft, "check"),
        max_rounds: num("rounds").map(|r| r.round().max(0.0) as u32).unwrap_or(db::DEFAULT_ROUNDS),
        on_green: if text(draft, "on_green") == "commit" { "commit" } else { "wait" }.into(),
        reviewer_model: reviewer,
        more,
        ..Default::default()
    }
}

impl Hub {
    /// The draft's setup steps as its card shows them: `{ run, in, why, one_way: [reasons…] }` each (an empty
    /// `one_way`: reversible).
    pub(crate) fn loop_draft_steps(&self, draft: &Value) -> Vec<Value> {
        steps(draft).into_iter().map(|s| json!({ "run": from_local_main(&s), "in": s.dir, "why": s.why, "one_way": reasons(&s.run, &s.dir) })).collect()
    }

    /// Start loop on a draft from chat `session_id`'s reply: it's made ready first (`ready_pass`: its setup run, its
    /// check run once), unless a "Check again" found it ready a moment ago; then the loop is saved and started in that
    /// chat (`lead_here`), else in a new hosted session in its folder. A draft that isn't whole, a setup step that
    /// fails or a check that can't run saves and starts nothing: Err says which and why.
    pub(crate) fn loop_start_draft(self: &Arc<Self>, session_id: &str, draft: &Value, approve: bool) -> Result<DraftStarted, String> {
        // One start of a draft at a time (a second click while its setup runs).
        let _starting = super::loop_decisions::Claim::take(format!("draft:{session_id}")).ok_or("It's starting already.")?;
        let mut d = self.draft_of(session_id, draft)?;
        let readied = loop_ready::take(&loop_ready::key(session_id, draft)).filter(|_| Path::new(&d.folder).is_dir());
        let skipped_now = readied.is_none();
        let ready = match readied {
            Some(r) => r,
            None => ready_pass(session_id, &d, draft, approve)?,
        };
        // Its lead: this chat when it can be, as Make this a loop's is; else None, a new hosted session in its folder.
        // Its agent is known by now (`draft_of` gave one naming none the chat's): "" is Claude Code, which a Codex chat
        // doesn't lead.
        let agent = if d.l.more.agent.is_empty() { "claude" } else { d.l.more.agent.as_str() };
        d.l.session_id = self.lead_here(session_id, &d.folder, agent);
        let saved = crate::ipc::save_checked(d.l)?;
        let run = crate::ipc::start_loop(self, &saved.id, &d.folder).inspect_err(|_| {
            // Not started: the card's Start can be pressed again without leaving a second loop behind.
            db::delete_loop(&saved.id);
        })?;
        // How it was made ready, kept on its run: the Loops page starts its steps with it.
        let run = db::update_run(&run.id, |r| {
            r.setup = ready.steps.clone();
            r.ready = ready.said.clone();
            r.from = session_id.to_string();
        })
        .unwrap_or(run);
        // Skipped steps are said once, by the Start that skipped them (a Check again before it said its own).
        let skipped = if skipped_now { ready.steps.iter().filter(|s| !s.skipped.is_empty()).map(|s| format!("{} ({})", s.run, s.skipped)).collect() } else { vec![] };
        Ok(DraftStarted { run, skipped })
    }

    /// Check again on a card Start stopped: the draft made ready (`ready_pass`) without starting it. Ok: what to show
    /// as ready, and the card's Start then starts it without running its setup and check again.
    pub(crate) fn loop_ready_draft(&self, session_id: &str, draft: &Value, approve: bool) -> Result<String, String> {
        let _checking = super::loop_decisions::Claim::take(format!("draft:{session_id}")).ok_or("It's starting already.")?;
        let d = self.draft_of(session_id, draft)?;
        let ready = ready_pass(session_id, &d, draft, approve)?;
        let said = ready.said.clone();
        loop_ready::remember(loop_ready::key(session_id, draft), ready);
        Ok(said)
    }

    /// The draft as the loop it would save, refused (before anything runs) when it isn't whole: the setup's side
    /// effects never come for a loop that can't be saved.
    fn draft_of(&self, session_id: &str, draft: &Value) -> Result<Drafted, String> {
        let folder = folder_of(draft);
        if !folder.starts_with('/') {
            return Err("Say the loop's folder as a full path.".into());
        }
        let project = Some(text(draft, "project")).filter(|p| !p.is_empty()).unwrap_or_else(|| {
            self.read(|st| st.sessions.all().into_iter().find(|s| s.origin.session_id == session_id).map(|s| s.project)).unwrap_or_default()
        });
        let mut l = loop_of(draft, project, &folder);
        // A block that names no agent runs on the chat's own, as Make this a loop's does (`loop_draft`, #1713): one
        // written in a Codex chat is a Codex loop (no spend limit, ipc::CODEX_NO_SPEND), in a Pi chat a Pi one.
        if text(draft, "agent").is_empty() {
            self.chat_agent(&mut l, session_id);
        }
        if l.goal.is_empty() {
            return Err("Say what the loop is for.".into());
        }
        if l.more.done_when.is_empty() {
            return Err("Say when it's done, in plain words.".into());
        }
        if !(1..=10).contains(&l.max_rounds) {
            return Err("Rounds: 1 to 10.".into());
        }
        crate::ipc::check_more(&mut l.more)?;
        // The check, now when it can be: only a script inside the folder setup makes waits for it.
        let check_later = check_waits_for_setup(&l.check_cmd, &folder);
        // A script that isn't there yet isn't refused here: Start runs setup and the check, and says "<script> not found".
        let script_missing = crate::loop_check::missing_script(&l.check_cmd, &folder).is_some();
        if !l.check_cmd.is_empty() && !check_later && !script_missing {
            if let Err(why) = crate::loop_check::runnable(&l.check_cmd, &folder) {
                return Err(format!("The check command isn't one Cue can run: {why}. Leave check empty (the lead proposes one at start) or write a command."));
            }
        }
        let steps = steps(draft);
        for (i, s) in steps.iter().enumerate() {
            if !in_home(&s.dir) {
                return Err(format!("Step {} ({}) runs in {}, outside your home folder: Cue runs setup only in your home.", i + 1, s.run, s.dir));
            }
        }
        Ok(Drafted { l, folder, check_later })
    }
}

/// A whole draft, as `draft_of` read it: the loop it saves, its folder, and whether its check waits for setup.
struct Drafted {
    l: Loop,
    folder: String,
    check_later: bool,
}

/// The draft made ready: its setup steps run in order (a one-way one only with `approve`; one whose worktree is there
/// already skipped), its folder there, its check run once there and judged (loop_ready.rs `judge`). Err: what's wrong,
/// and what setup did on the way. What it runs is shown on chat `sid`'s card as it runs (loop_progress.rs).
fn ready_pass(sid: &str, d: &Drafted, draft: &Value, approve: bool) -> Result<Ready, String> {
    let _ending = loop_progress::Ending(sid.to_string());
    // Setup and the check get the loop's own time limit (as its rounds do), so a slow check isn't ended before Start.
    let limit = crate::loop_check::loop_limit_ms(d.l.more.time_min);
    let watched = |what: String, why: &str, dir: &str, cmd: &str| {
        loop_progress::begin(sid, what, why.to_string(), cmd);
        crate::loop_check::run_watched(dir, cmd, limit, &|b| loop_progress::seen(sid, b))
    };
    let steps = steps(draft);
    if !approve {
        for (i, s) in steps.iter().enumerate() {
            if let Some(why) = reasons(&s.run, &s.dir).first() {
                return Err(format!("Step {} ({}) can't be undone: {why}. Approve it to run it.", i + 1, s.run));
            }
        }
    }
    let (mut ran, mut done_steps) = (vec![], vec![]);
    let done = |ran: &[String]| if ran.is_empty() { "nothing was started".to_string() } else { format!("setup ran: {}; nothing was started", ran.join("; ")) };
    for (i, s) in steps.iter().enumerate() {
        if made_already(s, &d.folder) {
            done_steps.push(SetupStep { run: s.run.clone(), skipped: "its worktree is there already".into() });
            continue;
        }
        if !Path::new(&s.dir).is_dir() {
            return Err(format!("Step {} ({}): there's no folder {}; {}.", i + 1, s.run, s.dir, done(&ran)));
        }
        let out = watched(format!("Setup step {} of {}", i + 1, steps.len()), &s.why, &s.dir, &from_local_main(s));
        if !out.pass() {
            let lines: Vec<&str> = out.tail.lines().filter(|l| !l.trim().is_empty()).collect();
            let last = lines[lines.len().saturating_sub(ERR_LINES)..].join("\n");
            let how = out.exit.map(|c| format!("exit {c}")).unwrap_or_else(|| "it didn't finish".into());
            return Err(format!("Step {} ({}) failed ({how}); {}:\n{last}", i + 1, s.run, done(&ran)).trim_end().to_string());
        }
        ran.push(s.run.clone());
        done_steps.push(SetupStep { run: s.run.clone(), skipped: String::new() });
    }
    let folder = &d.folder;
    if !Path::new(folder).is_dir() {
        return Err(format!("There's no folder {folder}: its setup didn't make it."));
    }
    let check = &d.l.check_cmd;
    if check.is_empty() {
        return Ok(Ready { steps: done_steps, said: "no check yet: its lead proposes one when it starts.".into() });
    }
    if let Some(script) = crate::loop_check::missing_script(check, folder) {
        return Err(format!("Not ready: {script} not found (its check: {check}); {}.", done(&ran)));
    }
    if d.check_later {
        if let Err(why) = crate::loop_check::runnable(check, folder) {
            return Err(format!("Setup ran: {}; then its check was refused: {why}", ran.join("; ")));
        }
    }
    let said = loop_ready::judge(&watched("Its check".into(), "", folder, check), folder).map_err(|why| format!("Not ready: {why} (its check: {check}); {}.", done(&ran)))?;
    Ok(Ready { steps: done_steps, said })
}

impl Hub {
    /// Chat `sid` as the lead of a loop in `folder`, when it can be one: what "Make this a loop" needs (a Claude chat
    /// Cue runs on this Mac), working in that same folder (a draft that makes a new worktree works elsewhere), and not
    /// leading a loop already (one running, or stopped on a question for you: its next round goes to this chat too), and
    /// of the agent the draft names (`agent`: "pi" or "codex"; "" names none, and the chat leads as it is, #1713): a
    /// `"agent": "codex"` block written in a Claude chat gets a Codex. None: it can't, and the loop gets a new hosted
    /// session in its folder.
    pub(crate) fn lead_here(&self, sid: &str, folder: &str, agent: &str) -> Option<String> {
        // A session on a machine is never looked up on this Mac: its path is the machine's.
        let o = self.hosted_origin(sid).filter(|o| crate::ipc::LEADS.contains(&o.harness.as_str()) && o.machine.is_empty() && (agent.is_empty() || o.harness == agent))?;
        let same = matches!((std::fs::canonicalize(&o.cwd), std::fs::canonicalize(folder)), (Ok(a), Ok(b)) if a == b);
        // Its own: a question you let the next run go past still comes back to this chat.
        let leads = db::runs().iter().any(|r| r.session_id == sid && (r.live() || r.waits_on_you()));
        (same && !leads).then(|| sid.to_string())
    }

    /// Loop `l` on chat `sid`'s agent: a Pi or Codex chat Cue runs gives it its harness, and on Codex no spend limit
    /// (Codex reports no cost, ipc::CODEX_NO_SPEND); a Claude chat, or one Cue doesn't run, leaves it on Claude Code.
    pub(crate) fn chat_agent(&self, l: &mut Loop, sid: &str) {
        let Some(o) = self.hosted_origin(sid).filter(|o| matches!(o.harness.as_str(), "pi" | "codex")) else { return };
        l.more.agent = o.harness;
        if l.more.agent == "codex" {
            l.more.spend_usd = 0.0;
        }
    }
}

/// What Start loop on a draft did: the run it started, and the setup steps it skipped (each said, with why).
#[derive(Debug)]
pub(crate) struct DraftStarted {
    pub run: Run,
    pub skipped: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::schedule_of;
    use serde_json::json;

    #[test]
    fn a_schedule_reads_daily_weekly_and_head_and_anything_else_is_once() {
        let s = schedule_of(&json!({ "schedule": { "every": "weekly", "at": "7:30", "day": 5 } })).unwrap();
        assert_eq!((s.every.as_str(), s.at_min, s.day), ("weekly", 450, 5));
        assert_eq!(schedule_of(&json!({ "schedule": { "every": "head" } })).unwrap().every, "head");
        assert!(schedule_of(&json!({ "schedule": { "every": "on each pr" } })).is_none());
        assert!(schedule_of(&json!({})).is_none());
        // A time it can't read is past the day's end: the form's check refuses it.
        assert_eq!(schedule_of(&json!({ "schedule": { "every": "daily", "at": "two" } })).unwrap().at_min, 24 * 60);
    }

    #[test]
    fn a_drafted_loop_runs_on_pi_or_codex_when_it_says_so_and_claude_code_otherwise() {
        let agent = |a: &str| super::loop_of(&json!({ "goal": "g", "done_when": "d", "agent": a }), "p".into(), "/x").more.agent;
        assert_eq!(agent("pi"), "pi");
        assert_eq!(agent("Codex"), "codex");
        assert_eq!(agent("gemini"), "", "anything else: Claude Code");
        // A block on Codex gets no spend limit, whatever it says: Codex reports no cost.
        let spend = |a: &str| super::loop_of(&json!({ "goal": "g", "done_when": "d", "agent": a, "spend_usd": 20 }), "p".into(), "/x").more.spend_usd;
        assert_eq!((spend("codex"), spend("pi")), (0.0, 20.0));
    }
}
