//! New Desk's rows (#927, desk/look.rs): the four parts' answers (files, GitHub, history, past sessions) turned into
//! the rows the New Desk sheet shows and a full setting for desk/lands.rs `save`. Files win over past sessions when
//! the two disagree.

use crate::desk::lands::{self, Place, STEPS_MAX};
use crate::desk::look::labelled;
use serde_json::{json, Value};

/// What a part with no answer reads as.
static EMPTY: Value = Value::Null;
/// The kinds of step that check a change.
const CHECK_KINDS: [&str; 4] = ["test", "lint", "typecheck", "check"];

/// The four parts' answers, read once for the rows.
struct Found<'a> {
    files: &'a Value,
    github: &'a Value,
    history: &'a Value,
    sessions: &'a Value,
    /// The files' commands, CI workflows, and the past sessions' commands.
    cmds: Vec<&'a Value>,
    ci: Vec<&'a Value>,
    s_cmds: Vec<&'a Value>,
}

impl<'a> Found<'a> {
    fn new(found: &'a Value) -> Self {
        let part = |k: &str| found.get(k).filter(|v| v.is_object()).unwrap_or(&EMPTY);
        let (files, github, history, sessions) = (part("files"), part("github"), part("history"), part("sessions"));
        let all = |v: &'a Value| -> Vec<&'a Value> { v.as_array().map(|a| a.iter().collect()).unwrap_or_default() };
        Found { files, github, history, sessions, cmds: all(&files["commands"]), ci: all(&files["ci"]), s_cmds: all(&sessions["commands"]) }
    }

    /// The command of one of `kinds` the most past sessions ran.
    fn top_session(&self, kinds: &[&str]) -> Option<&'a Value> {
        self.s_cmds.iter().filter(|c| kinds.contains(&c["kind"].as_str().unwrap_or(""))).max_by_key(|c| c["count"].as_u64().unwrap_or(0)).copied()
    }

    /// Why files win, when sessions ran something else for the same thing.
    fn disagree(&self, c: &Value, kinds: &[&str]) -> String {
        let Some(s) = self.top_session(kinds) else { return String::new() };
        let ran = s["cmd"].as_str().unwrap_or("");
        let file_says = c["body"].as_str().or(c["cmd"].as_str()).unwrap_or("");
        if ran.is_empty() || ran == file_says {
            return String::new();
        }
        let what = c["what"].as_str().unwrap_or("").trim_start_matches("its ");
        format!(" Your past sessions ran {ran}; {}'s {what} is {file_says}, so that's used.", c["file"].as_str().unwrap_or(""))
    }
}

fn place_key(p: Place) -> &'static str {
    match p {
        Place::Cue => "cue",
        Place::Repo => "repo",
        Place::NoRepo => "folder",
    }
}

/// A row's source.
fn from_file(f: &str) -> Value {
    json!({ "kind": "file", "file": f })
}

/// A row's source: the past sessions that ran `c`.
fn sessions_src(c: &Value) -> Value {
    json!({ "kind": "sessions", "names": c["names"].clone(), "count": c["count"].as_u64().unwrap_or(0) })
}

fn row(part: &str, tag: &str, choice: Option<&str>, steps: Vec<String>, sources: Vec<Value>, why: String) -> Value {
    let label = match part {
        "build" => "Builds with",
        "check" => "Check first",
        "how" => "Lands on main as",
        "after" => "Then runs",
        _ => "Send to GitHub",
    };
    let mut r = json!({ "part": part, "label": label, "tag": tag, "steps": steps, "sources": sources, "why": why });
    if let Some(c) = choice {
        r["choice"] = json!(c);
    }
    r
}

/// A step can go in: it doesn't push.
fn safe_step(s: &str) -> bool {
    lands::refused_steps(&[s.to_string()]).is_ok()
}

/// `v[k]` as a count, 0 when missing.
fn n(v: &Value, k: &str) -> u64 {
    v[k].as_u64().unwrap_or(0)
}

/// `rows` for a folder in `place`.
pub fn rows_in(place: Place, found: &Value) -> Value {
    let mut l = lands::defaults(place);
    if place == Place::Cue {
        return finish(place, cue_rows(&l), &l);
    }
    let f = Found::new(found);
    let mut out = vec![];
    let (mut build, build_step) = build_row(&f);
    let installs = install_steps(&f, &mut build);
    out.push(build);
    let room = STEPS_MAX - usize::from(build_step.is_some()) - installs.len();
    let (check, check_steps) = check_row(&f, room);
    out.push(check);
    l.check_steps = build_step.iter().cloned().chain(check_steps.iter().map(|(_, c)| c.clone())).collect();
    if !l.check_steps.is_empty() {
        l.check_steps.splice(0..0, installs);
    }
    if !l.check_steps.is_empty() {
        l.check = "command";
    }
    let mut how = None;
    if place == Place::Repo {
        let (r, choice) = how_row(&f, l.how);
        l.how = choice;
        how = Some(choice);
        out.push(r);
    }
    out.push(after_row(&f, &mut l));
    if place == Place::Repo {
        let (r, choice) = push_row(&f, how);
        l.push = choice;
        out.push(r);
    }
    finish(place, out, &l)
}

/// Cue's own source: the usual rows, Cue's own setup, with no words under them (#1190: "Cue's own source keeps Cue's
/// own setup" told you nothing).
fn cue_rows(l: &lands::Lands) -> Vec<Value> {
    let why = String::new();
    vec![
        row("build", "usual", None, vec![], vec![], "Cue's own check builds the app from a clean copy.".into()),
        row("check", "usual", Some(l.check), vec![], vec![], why.clone()),
        row("how", "usual", Some(l.how), vec![], vec![], why.clone()),
        row("after", "usual", Some(l.after), vec![], vec![], why.clone()),
        row("push", "usual", Some(l.push), vec![], vec![], why),
    ]
}

/// The build row: a file's build command, else CI's build step, else what past sessions built with; and that step.
fn build_row(f: &Found) -> (Value, Option<String>) {
    let ci_build = f.ci.iter().find_map(|c| c["steps"].as_array()?.iter().find(|s| s["kind"] == "build").map(|s| (c["file"].as_str().unwrap_or(""), s["cmd"].as_str().unwrap_or(""))));
    if let Some(c) = f.cmds.iter().find(|c| c["kind"] == "build") {
        let run = c["cmd"].as_str().unwrap_or("").to_string();
        let file = c["file"].as_str().unwrap_or("");
        let why = format!("From {file}, {}.{}", c["what"].as_str().unwrap_or(""), f.disagree(c, &["build"]));
        (row("build", "found", None, vec![labelled("build", &run)], vec![from_file(file)], why), Some(run))
    } else if let Some((file, run)) = ci_build {
        (row("build", "found", None, vec![labelled("build", run)], vec![from_file(file)], format!("The build step your CI runs, from {file}.")), Some(run.to_string()))
    } else if let Some(s) = f.top_session(&["build"]) {
        let run = s["cmd"].as_str().unwrap_or("").to_string();
        (row("build", "found", None, vec![labelled("build", &run)], vec![sessions_src(s)], format!("Your past sessions built it with {run}; no file says how.")), Some(run))
    } else {
        (row("build", "usual", None, vec![], vec![], "Nothing says how it builds, so no build step runs first.".into()), None)
    }
}

/// The install steps a web project with no packages installed needs first (desk/look.rs `installs`, #2113), at most
/// three, shown at the top of the build row `build`, which says why.
fn install_steps(f: &Found, build: &mut Value) -> Vec<String> {
    let steps: Vec<String> = f.files["install"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|s| safe_step(s)).take(3).map(String::from).collect();
    if steps.is_empty() {
        return steps;
    }
    let had: Vec<Value> = build["steps"].as_array().cloned().unwrap_or_default();
    let before = if had.is_empty() { String::new() } else { build["why"].as_str().unwrap_or("").to_string() };
    build["steps"] = json!(steps.iter().map(|s| json!(labelled("install", s))).chain(had).collect::<Vec<_>>());
    build["tag"] = json!("found");
    let why = format!("{before} Its packages aren't installed in the folder, so the check installs them first.");
    build["why"] = json!(why.trim());
    if build["sources"].as_array().is_none_or(|a| a.is_empty()) {
        build["sources"] = json!([from_file("package.json")]);
    }
    steps
}

/// Adds check step `c` (of kind `k`) while there's `room`, it doesn't push and it isn't in already.
fn push_step(steps: &mut Vec<(String, String)>, room: usize, k: &str, c: &str) {
    if steps.len() < room && safe_step(c) && !steps.iter().any(|(_, x)| x == c) {
        steps.push((k.to_string(), c.to_string()));
    }
}

/// Whether `c` is a step that checks a change.
fn checks(c: &Value) -> bool {
    CHECK_KINDS.contains(&c["kind"].as_str().unwrap_or(""))
}

/// The check row: CI's own steps first, then the files', then past sessions'; and its steps as (kind, command).
fn check_row(f: &Found, room: usize) -> (Value, Vec<(String, String)>) {
    let mut steps: Vec<(String, String)> = vec![];
    let ci_checks: Vec<(String, String, String)> = f
        .ci
        .iter()
        .flat_map(|c| c["steps"].as_array().into_iter().flatten().filter(|s| checks(s)).map(move |s| (c["file"].as_str().unwrap_or("").to_string(), s["kind"].as_str().unwrap_or("").to_string(), s["cmd"].as_str().unwrap_or("").to_string())))
        .collect();
    let r = if !ci_checks.is_empty() {
        check_from_ci(&ci_checks, room, &mut steps)
    } else if f.cmds.iter().any(|c| checks(c)) {
        check_from_files(f, room, &mut steps)
    } else if f.s_cmds.iter().any(|c| checks(c)) {
        check_from_sessions(f, room, &mut steps)
    } else {
        row("check", "unsure", Some("none"), vec![], vec![], "Nothing says how to check a change. Until you pick, nothing is checked.".into())
    };
    (r, steps)
}

/// The check row from CI's own steps, each (file, kind, command).
fn check_from_ci(ci_checks: &[(String, String, String)], room: usize, steps: &mut Vec<(String, String)>) -> Value {
    let mut files_named: Vec<String> = vec![];
    for (f, k, c) in ci_checks {
        push_step(steps, room, k, c);
        if !files_named.contains(f) {
            files_named.push(f.clone());
        }
    }
    let why = format!("The same steps your GitHub checks run, from {}.", files_named.join(" and "));
    row("check", "found", Some("command"), steps.iter().map(|(k, c)| labelled(k, c)).collect(), files_named.iter().map(|f| from_file(f)).collect(), why)
}

/// The check row from the files' commands: one step of each kind, lint and types before tests.
fn check_from_files(f: &Found, room: usize, steps: &mut Vec<(String, String)>) -> Value {
    let mut files_named: Vec<String> = vec![];
    let mut whys = String::new();
    let mut whats: Vec<String> = vec![];
    // Lint and types before tests: the quick ones first.
    for kinds in [&["lint", "typecheck", "check"][..], &["test"][..]] {
        for c in f.cmds.iter().filter(|c| kinds.contains(&c["kind"].as_str().unwrap_or(""))) {
            let k = c["kind"].as_str().unwrap_or("");
            // One step of each kind: the first file that says it.
            if steps.iter().any(|(x, _)| x == k) {
                continue;
            }
            push_step(steps, room, k, c["cmd"].as_str().unwrap_or(""));
            let file = c["file"].as_str().unwrap_or("").to_string();
            if !files_named.contains(&file) {
                files_named.push(file.clone());
            }
            let said = format!("{file}, {}", c["what"].as_str().unwrap_or(""));
            if !whats.contains(&said) {
                whats.push(said);
            }
            whys.push_str(&f.disagree(c, &[k]));
        }
    }
    let why = format!("From {}.{whys}", whats.join("; "));
    row("check", "found", Some("command"), steps.iter().map(|(k, c)| labelled(k, c)).collect(), files_named.iter().map(|f| from_file(f)).collect(), why)
}

/// The check row from what past sessions ran most: up to three.
fn check_from_sessions(f: &Found, room: usize, steps: &mut Vec<(String, String)>) -> Value {
    let mut by_count: Vec<&Value> = f.s_cmds.iter().filter(|c| checks(c)).copied().collect();
    by_count.sort_by_key(|c| std::cmp::Reverse(c["count"].as_u64().unwrap_or(0)));
    let mut srcs = vec![];
    for c in by_count.iter().take(3) {
        push_step(steps, room, c["kind"].as_str().unwrap_or(""), c["cmd"].as_str().unwrap_or(""));
    }
    if let Some(c) = by_count.first() {
        srcs.push(sessions_src(c));
    }
    let ran: Vec<&str> = steps.iter().map(|(_, c)| c.as_str()).collect();
    row("check", "found", Some("command"), steps.iter().map(|(k, c)| labelled(k, c)).collect(), srcs, format!("Your past sessions ran {}; no file says what to check.", ran.join(", ")))
}

/// How a repository's changes land on main: GitHub's rule, else what main's history shows, else past sessions'
/// pull requests, else `usual`; the row and the choice.
fn how_row(f: &Found, usual: &'static str) -> (Value, &'static str) {
    let (github, history, sessions) = (f.github, f.history, f.sessions);
    let total = n(history, "total");
    let landed_sessions = n(sessions, "pr_create");
    let (tag, choice, srcs, why): (&str, &str, Vec<Value>, String) = if github["reached"] == true && github["needs_pr"] == true {
        let r = n(github, "reviews");
        let with = match r {
            0 => String::new(),
            1 => " with 1 review".into(),
            r => format!(" with {r} reviews"),
        };
        ("found", "pr", vec![json!({ "kind": "github" })], format!("GitHub says {} needs a pull request{with}.", github["branch"].as_str().unwrap_or("main")))
    } else if total > 0 && n(history, "prs") * 2 > total {
        ("found", "pr", vec![json!({ "kind": "history" })], format!("{} of the last {total} changes on main came as pull requests.", n(history, "prs")))
    } else if total > 0 && n(history, "merges") * 2 > total {
        ("found", "merge", vec![json!({ "kind": "history" })], format!("{} of the last {total} changes on main came as merges.", n(history, "merges")))
    } else if total > 0 && n(history, "direct") * 2 > total {
        ("found", "squash", vec![json!({ "kind": "history" })], format!("{} of the last {total} changes on main went straight in, one commit each.", n(history, "direct")))
    } else if landed_sessions > 0 {
        let src = json!({ "kind": "sessions", "names": sessions["pr_names"].clone(), "count": landed_sessions });
        ("found", "pr", vec![src], format!("{landed_sessions} past session{} here opened a pull request.", if landed_sessions == 1 { "" } else { "s" }))
    } else {
        ("unsure", usual, vec![], "Nothing says how changes reach main. Until you pick, each item lands as one commit.".into())
    };
    (row("how", tag, Some(choice), vec![], srcs, why), choice)
}

/// What runs after landing: what past sessions ran, else CI's deploy on main; sets `l`'s after steps when found.
fn after_row(f: &Found, l: &mut lands::Lands) -> Value {
    let s_after: Vec<&Value> = f.sessions["after"].as_array().map(|a| a.iter().filter(|c| safe_step(c["cmd"].as_str().unwrap_or(""))).collect()).unwrap_or_default();
    let ci_deploy: Vec<(String, String)> = f
        .ci
        .iter()
        .filter(|c| c["on_main"] == true)
        .flat_map(|c| c["steps"].as_array().into_iter().flatten().filter(|s| s["kind"] == "deploy").map(move |s| (c["file"].as_str().unwrap_or("").to_string(), s["cmd"].as_str().unwrap_or("").to_string())))
        .filter(|(_, c)| safe_step(c))
        .collect();
    let scripts: Vec<&str> = f.files["scripts"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    if !s_after.is_empty() {
        let mut by_count = s_after.clone();
        by_count.sort_by_key(|c| std::cmp::Reverse(c["count"].as_u64().unwrap_or(0)));
        let steps: Vec<String> = by_count.iter().take(STEPS_MAX).map(|c| c["cmd"].as_str().unwrap_or("").to_string()).collect();
        let why = format!("Your past sessions ran {} after their work landed.", steps.join(", "));
        let r = row("after", "found", Some("command"), steps.iter().map(|s| labelled("deploy", s)).collect(), vec![sessions_src(by_count[0])], why);
        l.after = "command";
        l.after_steps = steps;
        r
    } else if !ci_deploy.is_empty() {
        let steps: Vec<String> = ci_deploy.iter().take(STEPS_MAX).map(|(_, c)| c.clone()).collect();
        let file = ci_deploy[0].0.clone();
        let r = row("after", "found", Some("command"), steps.iter().map(|s| labelled("deploy", s)).collect(), vec![from_file(&file)], format!("Your CI runs this on each push to main, from {file}."));
        l.after = "command";
        l.after_steps = steps;
        r
    } else if let Some(s) = scripts.first() {
        row("after", "unsure", Some("nothing"), vec![], vec![from_file(s)], format!("Found {s}, but nothing says it runs after each change. Until you pick, nothing runs."))
    } else {
        row("after", "usual", Some("nothing"), vec![], vec![], "Nothing found runs after a change lands, so landing is the last step.".into())
    }
}

/// When a repository's finished work goes to GitHub, given how it lands; the row and the choice.
fn push_row(f: &Found, how: Option<&str>) -> (Value, &'static str) {
    let sessions = f.sessions;
    let landed = n(sessions, "landed");
    let pushed = n(sessions, "pushed_after_landing");
    let (tag, choice, srcs, why) = if how == Some("pr") {
        ("follows", "after", vec![], "A pull request sends each item's branch to GitHub, so finished work goes right away.".to_string())
    } else if pushed > 0 && pushed * 2 > landed {
        let src = json!({ "kind": "sessions", "names": sessions["pushed_names"].clone(), "count": pushed });
        ("found", "after", vec![src], format!("{pushed} of {landed} past sessions that landed work here pushed it right after."))
    } else if landed > 0 {
        ("unsure", "ask", vec![], "Past sessions here didn't always push what they landed. Until you pick, you're asked first.".to_string())
    } else {
        ("usual", "ask", vec![], "Nothing says when work goes to GitHub, so you're asked first.".to_string())
    };
    (row("push", tag, Some(choice), vec![], srcs, why), choice)
}

fn finish(place: Place, rows: Vec<Value>, l: &lands::Lands) -> Value {
    let count = |t: &[&str]| rows.iter().filter(|r| t.contains(&r["tag"].as_str().unwrap_or(""))).count();
    let (found, pick) = (count(&["found", "follows"]), count(&["unsure"]));
    let summary = match (found, pick) {
        (0, 0) => "The usual settings".to_string(),
        (f, 0) => format!("{f} found"),
        (0, p) => format!("{p} to pick"),
        (f, p) => format!("{f} found · {p} to pick"),
    };
    json!({ "place": place_key(place), "summary": summary, "rows": rows, "lands": l.to_json() })
}
