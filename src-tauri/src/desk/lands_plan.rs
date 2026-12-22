//! What a Desk's landing runs, resolved (#1128): each step of its check and of what follows on main, as the exact
//! command run, where it comes from (this Desk's settings, or Cue's usual for its folder), whether it deploys to
//! production, makes a preview or releases, and any script it runs that the repository doesn't have; then how it goes
//! onto main and when it's sent to GitHub. Desk settings show it (`desk_lands_plan`), and a landing is refused before
//! anything reaches main while a step runs a script that isn't there (`missing_on`).
//!
//! A script is a relative path a step runs (`./install.sh`, `bash scripts/x.sh`, `node tools/y.mjs`), or an
//! `npm run <name>` its package.json doesn't have, read from the folder the step runs in (a `cd` before it counts). A
//! path the step itself tests for first (`test -e x || node x`) isn't one: the step already copes without it.

use crate::desk::lands::{self, Check, Lands, Place};
use serde_json::{json, Value};

/// A script step `step` runs that the repository doesn't have: the path as the step says it, and in words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Missing {
    pub step: String,
    pub path: String,
    pub why: String,
}

/// How a command reads a file of the repository: its text, None when it isn't there.
pub type Reader<'a> = &'a dyn Fn(&str) -> Option<String>;

/// Runners whose next word (not a flag) is the script they run.
const RUNNERS: &[&str] = &["bash", "sh", "zsh", "node", "python", "python3", "ruby", "perl", "source", ".", "deno", "bun", "tsx", "ts-node"];

/// `path` made plain against folder `cwd` (both relative to the repository's top, "" the top): None when it leaves it.
fn joined(cwd: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = cwd.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    for p in path.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(p),
        }
    }
    Some(parts.join("/"))
}

/// A word that names a file of the repository by a relative path (never one built from a variable or the home folder).
fn relative(w: &str) -> bool {
    !w.is_empty() && !w.starts_with('/') && !w.starts_with('~') && !w.starts_with('-') && !w.contains('$') && !w.contains('*') && !w.contains('=')
}

/// The words of one command, its quotes taken off.
fn words(cmd: &str) -> Vec<String> {
    cmd.split_whitespace().map(|w| w.trim_matches(|c| c == '"' || c == '\'').to_string()).filter(|w| !w.is_empty()).collect()
}

/// The commands of a step, in order: split at `&&`, `||`, `;`, `|` and new lines.
fn commands(run: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let cs: Vec<char> = run.chars().collect();
    let mut k = 0;
    while k < cs.len() {
        let c = cs[k];
        if matches!(c, ';' | '\n' | '|' | '&') {
            out.push(std::mem::take(&mut cur));
            // `&&` and `||` are one break.
            if (c == '&' || c == '|') && cs.get(k + 1) == Some(&c) {
                k += 1;
            }
        } else {
            cur.push(c);
        }
        k += 1;
    }
    out.push(cur);
    out.into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

/// The npm script a command runs (`npm run build`, `npm test`, `yarn run x`, `pnpm run x`, `bun run x`).
fn npm_script(ws: &[String]) -> Option<String> {
    let tool = ws.first()?.as_str();
    if !matches!(tool, "npm" | "yarn" | "pnpm" | "bun") {
        return None;
    }
    let rest: Vec<&String> = ws[1..].iter().filter(|w| !w.starts_with('-')).collect();
    match rest.first().map(|s| s.as_str()) {
        Some("run" | "run-script") => rest.get(1).map(|s| s.to_string()),
        Some("test" | "start") if tool == "npm" => rest.first().map(|s| s.to_string()),
        _ => None,
    }
}

/// The scripts step `step` (a line of a check or of after landing) runs that `read` says aren't there.
pub fn missing_in(step: &str, read: Reader) -> Vec<Missing> {
    let run = lands::step_run(step);
    let name = lands::step_name(step).to_string();
    // Paths the step tests for itself (`test -e x`, `[ -f x ]`): it copes without them.
    let mut guarded: Vec<String> = vec![];
    let mut cwd = Some(String::new());
    let mut out: Vec<Missing> = vec![];
    for cmd in commands(run) {
        let mut ws = words(&cmd);
        // Variables set for the command (`CI=1 npm test`).
        while ws.first().is_some_and(|w| w.contains('=') && !w.starts_with('-')) {
            ws.remove(0);
        }
        let Some(first) = ws.first().cloned() else { continue };
        if first == "test" || first == "[" {
            guarded.extend(ws.iter().skip(1).filter(|w| relative(w) && !w.starts_with('!') && *w != "]").cloned());
            continue;
        }
        if first == "cd" {
            cwd = cd_to(cwd, ws.get(1));
            continue;
        }
        // In a folder Cue can't tell (`cd $HOME/x`, `cd /tmp`): nothing after it is looked at.
        let Some(at) = cwd.clone() else { continue };
        // Code given on the line (`node -e …`, `sh -c …`, `python -m …`): no script file.
        if RUNNERS.contains(&first.as_str()) && ws.iter().any(|w| matches!(w.as_str(), "-e" | "-c" | "-m" | "--eval" | "-p")) {
            continue;
        }
        if let Some(s) = script_file(&first, &ws) {
            if guarded.contains(&s) {
                continue;
            }
            let Some(p) = joined(&at, &s) else { continue };
            if read(&p).is_none() {
                out.push(Missing { step: name.clone(), path: s.clone(), why: format!("runs {s}, which this repository doesn't have") });
            }
            continue;
        }
        if let Some(script) = npm_script(&ws) {
            out.extend(npm_missing(&name, &first, &script, &at, read));
        }
    }
    out
}

/// Where a step is after `cd d` from `cwd` (None: a folder Cue can't tell); `cd` alone goes back to the top.
fn cd_to(cwd: Option<String>, d: Option<&String>) -> Option<String> {
    match (cwd, d) {
        (Some(c), Some(d)) if relative(d) => joined(&c, d),
        (c, None) => c.map(|_| String::new()),
        _ => None,
    }
}

/// The script file command `ws` (its first word `first`) runs: one a runner is given (`node x.js`), or one run by its
/// path (`./x.sh`).
fn script_file(first: &str, ws: &[String]) -> Option<String> {
    if RUNNERS.contains(&first) {
        ws.iter().skip(1).find(|w| !w.starts_with('-') && *w != "run").cloned().filter(|w| relative(w) && (w.contains('/') || w.contains('.')))
    } else if first.contains('/') && relative(first) {
        Some(first.to_string())
    } else {
        None
    }
}

/// Step `name`'s `first script` (an npm script, run in folder `at`) that `read` says its package.json lacks, or the
/// package.json itself.
fn npm_missing(name: &str, first: &str, script: &str, at: &str, read: Reader) -> Option<Missing> {
    let pkg = joined(at, "package.json").unwrap_or_default();
    match read(&pkg).map(|t| serde_json::from_str::<Value>(&t).ok()) {
        None => Some(Missing { step: name.to_string(), path: pkg.clone(), why: format!("runs {first} {script}, but there's no {pkg} here") }),
        Some(Some(v)) if v.pointer(&format!("/scripts/{script}")).is_none() => {
            Some(Missing { step: name.to_string(), path: format!("{pkg} {script}"), why: format!("runs {first} {script}, which {pkg} doesn't have") })
        }
        _ => None,
    }
}

/// What a step does beyond checking: "production" (deploys the live site or service), "preview" (a dev or preview
/// deploy), "release" (tags, releases or publishes a package), else "".
pub fn kind_of(step: &str) -> &'static str {
    let run = lands::step_run(step).to_ascii_lowercase();
    let ws: Vec<&str> = run.split(|c: char| c.is_whitespace() || c == ';' || c == '&' || c == '|').filter(|w| !w.is_empty()).collect();
    let has = |w: &str| ws.iter().any(|x| x.trim_matches(|c| c == '"' || c == '\'') == w);
    let part = |w: &str| ws.iter().any(|x| x.split([':', '-', '/', '.', '_']).any(|p| p == w));
    if has("publish") || part("release") || (has("git") && has("tag")) {
        return "release";
    }
    if has("--prod") || has("--production") || part("prod") || part("production") {
        return "production";
    }
    if part("preview") || part("staging") || part("dev") || ((has("vercel") || has("netlify")) && !has("--prod")) {
        return "preview";
    }
    if part("deploy") || (has("kubectl") && has("apply")) || (has("terraform") && has("apply")) {
        return "production";
    }
    ""
}

/// The app's own built-in steps (lands.rs APP_STEPS), as what each really does.
fn app_step_words(run: &str) -> &'static str {
    match run {
        "app:build" => "scripts/self-install.sh: npx tauri build --bundles app, from a clean copy at main (with the add-on when it's there)",
        "app:install" => "scripts/self-install.sh: puts the new Cue.app in ~/Applications in place of this one",
        _ => "scripts/self-install.sh: quits this Cue and starts the new one; the old one comes back if it doesn't start",
    }
}

/// The steps of `l`'s check and after landing that `read` says run a script that isn't there.
pub fn missing_of(l: &Lands, read: Reader) -> Vec<Missing> {
    let mut steps: Vec<&String> = vec![];
    if l.check == "command" {
        steps.extend(l.check_steps.iter());
    }
    if l.after == "command" {
        steps.extend(l.after_steps.iter().filter(|s| !lands::app_step(s)));
    }
    steps.into_iter().flat_map(|s| missing_in(s, read)).collect()
}

/// A file of commit `commit` in `repo`, as `missing_of` reads one: through safe_git (its stderr dropped), so nothing
/// the repository's own config names (a hook, a filter, a text conversion, a pager) runs.
fn read_at(repo: &str, commit: &str, path: &str) -> Option<String> {
    let spec = format!("{commit}:{path}");
    let args = ["show", "--no-textconv", &spec];
    let (out, code) = crate::safe_git::run_bytes(repo, &crate::safe_git::filters_for("", repo, &args), &args).ok()?;
    (code == 0).then(|| String::from_utf8_lossy(&out).into_owned())
}

/// Why item landing `l` in `repo` can't land as commit `commit` (main plus the item): a step runs a script that commit
/// doesn't have. Said before anything reaches main.
pub fn missing_on(l: &Lands, repo: &str, commit: &str) -> Option<String> {
    let m = missing_of(l, &|p| read_at(repo, commit, p));
    let first = m.first()?;
    let more = if m.len() > 1 { format!(" (and {} more)", m.len() - 1) } else { String::new() };
    Some(format!("Not landed: the step \"{}\" {}{more}. Change the step in Desk settings, or add the script, then Run again", first.step, first.why))
}

/// One step as the screen lists it.
fn step_json(phase: &str, step: &str, from: &str, read: Option<Reader>) -> Value {
    let run = lands::step_run(step);
    let app = lands::app_step(step);
    let missing: Vec<Value> = match read {
        Some(r) if !app => missing_in(step, r).into_iter().map(|m| json!({ "path": m.path, "why": m.why })).collect(),
        _ => vec![],
    };
    json!({ "phase": phase, "name": lands::step_name(step), "cmd": if app { app_step_words(run) } else { run }, "from": from, "kind": if app { "install" } else { kind_of(step) }, "missing": missing })
}

/// What Desk `project`'s landing runs, its folder's top `top` ("" when it isn't on this Mac: nothing is read there),
/// in `place`, as saved in config `c`: its own way first, then each other way. `cue_check`: the repository's own check
/// runs (Cue's source).
pub fn plan_in(c: &Value, project: &str, place: Place, top: &str, cue_check: bool) -> Value {
    let l = lands::of_in(c, project, place);
    let saved = lands::stored(c, project);
    let mine = |key: &str| saved.and_then(|s| s.get(key)).and_then(lands::steps_in).is_some_and(|s| !s.is_empty());
    let usual = match place {
        Place::Cue => "Cue's usual for its own source",
        _ => "Cue's usual for this folder",
    };
    let disk = |p: &str| std::fs::read_to_string(std::path::Path::new(top).join(p)).ok();
    let read: Option<Reader> = (!top.is_empty()).then_some(&disk as Reader);
    let mut ways = vec![];
    // The Desk's own way: its check as a landing takes it (lands.rs check_in).
    let mut steps = vec![];
    let mut check_note = String::new();
    match lands::check_in_way(c, project, place, &l.way_name) {
        Check::Steps(ss) => {
            let from = if mine("check_steps") { "this Desk's settings" } else { usual };
            steps.extend(ss.iter().map(|s| step_json("check", s, from, read)));
        }
        Check::Repo if cue_check => check_note = "Cue's own check: the window loads from a clean copy of main plus the item.".into(),
        _ => check_note = "Nothing runs before it lands: it lands as not checked.".into(),
    }
    if l.after == "command" {
        let from = if mine("after_steps") { "this Desk's settings" } else { usual };
        steps.extend(l.after_steps.iter().map(|s| step_json("after", s, from, read)));
    }
    ways.push(json!({ "name": l.way_name, "own": true, "default": l.way_default == l.way_name, "steps": steps, "check_note": check_note }));
    for w in &l.ways {
        let mut steps: Vec<Value> = w.check_steps.iter().map(|s| step_json("check", s, "this way, in Desk settings", read)).collect();
        steps.extend(w.after_steps.iter().map(|s| step_json("after", s, "this way, in Desk settings", read)));
        let note = if w.check_steps.is_empty() { "Nothing runs before it lands: it lands as not checked." } else { "" };
        ways.push(json!({ "name": w.name, "own": false, "default": l.way_default == w.name, "steps": steps, "check_note": note }));
    }
    let onto = match l.how {
        "merge" => "A merge commit onto main, named after the item, its own commits under it.",
        "pr" => "Its branch is pushed and a pull request opened (gh pr create); it lands once that's merged.",
        "pr_auto" => "Its branch is pushed and a pull request opened (gh pr create), set to merge once its checks pass (gh pr merge --auto --squash, or Cue merges it when GitHub's auto-merge is off); it lands once that's merged.",
        "merge_queue" => "Its branch is pushed, a pull request opened and put in GitHub's merge queue (gh pr merge --auto); it's done once that merges, and nothing runs here after it.",
        "owner" => "Nothing is committed: you look and commit.",
        _ => "One commit onto main, named after the item.",
    };
    // The Desk's branch for finished work is what's pushed when it has one (#1457), never main.
    let branch = saved.and_then(|s| s.get("onto")).and_then(Value::as_str).unwrap_or("").trim().to_string();
    let line = if branch.is_empty() { "main".to_string() } else { branch.clone() };
    let push = match l.push {
        "after" => format!("git push origin {line}, right after each item lands, without asking. Never forced."),
        "passed" if !branch.is_empty() => format!("git push origin {line}, right after each item lands (nothing runs after it there), without asking. Never forced."),
        "passed" => "git push origin main, once each item's steps after landing pass, without asking; a step fails, nothing is sent. Never forced.".to_string(),
        "never" => "Never: nothing is sent; you push it yourself.".to_string(),
        _ => format!("git push origin {line}, once you say yes; you're asked each time."),
    };
    let push_from = if saved.and_then(|s| s.get("push")).is_some() { "this Desk's settings" } else { usual };
    let releases: Vec<String> = ways.iter().flat_map(|w| w["steps"].as_array().cloned().unwrap_or_default()).filter(|s| s["kind"] == "release").map(|s| s["name"].as_str().unwrap_or("").to_string()).collect();
    let release = if releases.is_empty() { "Never: landing doesn't tag, release or publish anything.".to_string() } else { format!("The step {} releases, each time it runs.", releases.join(", ")) };
    let missing = ways.iter().flat_map(|w| w["steps"].as_array().cloned().unwrap_or_default()).filter(|s| s["missing"].as_array().is_some_and(|m| !m.is_empty())).count();
    json!({ "ways": ways, "onto": onto, "push": push, "push_from": push_from, "release": release, "missing": missing, "read": !top.is_empty() })
}
