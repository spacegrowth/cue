//! A loop drafted in a chat (hub/loops/loop_from_chat.rs, docs/cue-loops.md §8.14): Start loop runs the draft's setup in
//! order, then saves the loop and starts it (a new hosted session in its folder, as "chat" here is no session Cue
//! hosts: tests/loops_ways_in.rs has a real chat). A failing step starts nothing and
//! says why; a one-way step runs only when Start is approved; a draft without "done when" is refused; a check that
//! can't run once setup is done stops Start and says what's missing.

use crate::db;
use crate::testing::World;
use serde_json::{json, Value};
use std::process::Command;

fn git(dir: &str, args: &[&str]) -> String {
    let out = Command::new("git").args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A folder of this test's own in the home folder (setup runs only there), fresh: its path.
fn base(name: &str) -> String {
    let b = format!("{}/draft-{name}", std::env::var("HOME").unwrap());
    let _ = std::fs::remove_dir_all(&b);
    std::fs::create_dir_all(&b).unwrap();
    b
}

/// A git repo `proj` in `base` with one commit on main (and an executable check.sh), hosted sessions on: its path.
fn repo(base: &str) -> String {
    let d = format!("{base}/proj");
    std::fs::create_dir_all(&d).unwrap();
    for args in [vec!["init", "-q", "-b", "main"], vec!["config", "user.email", "t@t"], vec!["config", "user.name", "t"]] {
        git(&d, &args);
    }
    std::fs::write(format!("{d}/app.txt"), "hi\n").unwrap();
    std::fs::write(format!("{d}/check.sh"), "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(format!("{d}/check.sh"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    git(&d, &["add", "."]);
    git(&d, &["commit", "-qm", "first"]);
    d
}

/// What a lead writes in its ```cue-loop block: a loop in a new worktree `wt/line` beside the repo, made by its one
/// setup step.
fn draft(base: &str) -> Value {
    json!({
        "name": "line fixes", "summary": "Fix the lines the finder misses.", "plan": ["Pick the top cause", " ", "Ask to ship"], "goal": "Fix the lines", "done_when": "every line is right", "project": "proj",
        "folder": format!("{base}/wt/line"), "check": "", "decisions": "every", "rounds": 4, "time_min": 30, "spend_usd": 6,
        "setup": [{ "run": "git worktree add ../wt/line -b line", "in": format!("{base}/proj"), "why": "makes its folder" }]
    })
}

#[test]
fn a_draft_starts_a_loop_in_its_folder_after_its_setup_made_it() {
    let w = World::new();
    let b = base("starts");
    repo(&b);
    let d = draft(&b);
    let folder = d["folder"].as_str().unwrap().to_string();
    let run = w.hub().loop_start_draft("chat", &d, false).unwrap().run;
    // The setup made the worktree; the loop runs there, in a new hosted session, with the draft's fields.
    assert_eq!(git(&folder, &["branch", "--show-current"]), "line");
    assert_eq!(run.cwd, folder);
    let l = w.hosted.launched();
    assert_eq!((l.len(), l[0].cwd.as_str()), (1, folder.as_str()));
    let saved = db::loops().into_iter().find(|l| l.id == run.loop_id).unwrap();
    assert_eq!((saved.project.as_str(), saved.goal.as_str(), saved.more.done_when.as_str(), saved.session_id.as_deref()), ("proj", "Fix the lines", "every line is right", None));
    assert_eq!((saved.max_rounds, saved.more.time_min, saved.more.spend_usd, saved.more.decide.as_str()), (4, 30, 6.0, "every"));
    // What a person reads: its name, one line, its plan (a blank step left out); the goal stays the AI's instructions.
    assert_eq!((saved.more.name.as_str(), saved.more.summary.as_str(), saved.more.plan.clone()), ("line fixes", "Fix the lines the finder misses.", vec!["Pick the top cause".to_string(), "Ask to ship".to_string()]));
    // No check given: its lead proposes one first.
    assert_eq!((run.round, run.status.as_str()), (0, "working"));
    // How it was made ready stays on its run, for the Loops page's Steps: the step it ran, what its check said.
    let kept = db::run(&run.id).unwrap();
    assert_eq!(kept.setup, [db::SetupStep { run: "git worktree add ../wt/line -b line".into(), skipped: String::new() }]);
    assert_eq!(kept.ready, "no check yet: its lead proposes one when it starts.");
    // A copy of the run read before that (the runner's), saved, doesn't take it off.
    let mut stale = kept.clone();
    stale.setup.clear();
    stale.ready.clear();
    stale.step = "later".into();
    db::save_run(&stale).unwrap();
    assert_eq!((db::run(&run.id).unwrap().setup.len(), db::run(&run.id).unwrap().step.as_str()), (1, "later"));
}

// #1524: Start on a draft whose check counts lines of a file its own rounds write ("Inbox hi test") started nothing:
// the shell said the file wasn't there and that was taken as a check that can't run. It starts, and its run names
// the chat it came from, so Loops' Draft row for that chat goes.
#[test]
fn a_draft_whose_check_reads_a_file_its_rounds_write_starts() {
    let w = World::new();
    let b = base("count");
    repo(&b);
    let mut d = draft(&b);
    d["check"] = json!("n=$(wc -l < work/hi.count 2>/dev/null | tr -d ' '); n=${n:-0}; echo \"$n of 5 sent\"; [ \"$n\" -ge 5 ]");
    let run = w.hub().loop_start_draft("chat", &d, false).unwrap().run;
    assert_eq!(run.from, "chat");
    assert!(db::run(&run.id).unwrap().ready.starts_with("its check runs and fails now (exit 1"), "{}", db::run(&run.id).unwrap().ready);
}

#[test]
fn a_failing_setup_step_starts_nothing_and_says_why() {
    let w = World::new();
    let b = base("fails");
    let dir = repo(&b);
    let mut d = draft(&b);
    d["setup"] = json!([
        { "run": "echo first line; echo no such branch here; exit 3", "in": dir, "why": "fails" },
        { "run": "touch made", "in": dir, "why": "never runs" }
    ]);
    let err = w.hub().loop_start_draft("chat", &d, false).unwrap_err();
    assert!(err.starts_with("Step 1 (") && err.contains("exit 3") && err.contains("no such branch here"), "{err}");
    assert!(!std::path::Path::new(&dir).join("made").exists(), "the steps after it don't run");
    assert!(db::loops().is_empty() && db::runs().is_empty() && w.hosted.launched().is_empty());
}

#[test]
fn a_one_way_setup_step_is_refused_without_approve_and_runs_with_it() {
    let w = World::new();
    let b = base("oneway");
    let dir = repo(&b);
    let remote = format!("{b}/remote.git");
    git(&dir, &["init", "-q", "--bare", &remote]);
    git(&dir, &["remote", "add", "origin", &remote]);
    let mut d = draft(&b);
    let folder = d["folder"].as_str().unwrap().to_string();
    d["setup"].as_array_mut().unwrap().push(json!({ "run": "git push -u origin line", "in": folder, "why": "shares its branch" }));
    // Refused before anything runs: which step, and why it can't be undone.
    let err = w.hub().loop_start_draft("chat", &d, false).unwrap_err();
    assert!(err.starts_with("Step 2 (git push -u origin line) can't be undone: pushing can't be taken back"), "{err}");
    assert!(!std::path::Path::new(&folder).exists(), "step 1 didn't run either");
    assert!(db::loops().is_empty() && w.hosted.launched().is_empty());
    // Approved: both run, the branch is on the remote, and the loop starts.
    let run = w.hub().loop_start_draft("chat", &d, true).unwrap().run;
    assert_eq!(git(&remote, &["branch", "--list", "line"]).trim_start_matches(['*', ' ']), "line");
    assert_eq!((run.cwd.as_str(), w.hosted.launched().len()), (folder.as_str(), 1));
}

#[test]
fn a_draft_without_done_when_is_refused() {
    let w = World::new();
    let b = base("nodone");
    repo(&b);
    let mut d = draft(&b);
    d["done_when"] = json!("  ");
    let err = w.hub().loop_start_draft("chat", &d, false).unwrap_err();
    assert_eq!(err, "Say when it's done, in plain words.");
    assert!(!std::path::Path::new(&format!("{b}/wt/line")).exists(), "its setup didn't run");
    assert!(db::loops().is_empty() && w.hosted.launched().is_empty());
}

#[test]
fn the_cards_steps_mark_a_push_one_way_and_a_worktree_reversible() {
    let w = World::new();
    let d = json!({ "setup": [
        { "run": "git worktree add ../wt/line -b line", "in": "~/proj", "why": "makes its folder" },
        { "run": "git push origin line", "in": "~/wt/line", "why": "shares it" }
    ]});
    let steps = w.hub().loop_draft_steps(&d);
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0]["one_way"], json!([]));
    assert_eq!(steps[0]["why"], "makes its folder");
    assert!(!steps[0]["in"].as_str().unwrap().starts_with('~'), "~ is expanded: {}", steps[0]["in"]);
    assert_eq!(steps[1]["one_way"].as_array().unwrap().len(), 1, "{}", steps[1]);
}

#[test]
fn a_check_cue_cant_run_is_refused_before_setup_and_one_inside_the_folder_waits_for_it() {
    let w = World::new();
    let b = base("check");
    repo(&b);
    let mut d = draft(&b);
    let folder = d["folder"].as_str().unwrap().to_string();
    // Not a program: refused before the worktree is made.
    d["check"] = json!("no-such-program-here --all");
    let err = w.hub().loop_start_draft("chat", &d, false).unwrap_err();
    assert!(err.starts_with("The check command isn't one Cue can run"), "{err}");
    assert!(!std::path::Path::new(&folder).exists() && db::loops().is_empty());
    // A script the worktree doesn't have: checked once setup made the folder, and the error names it and says what
    // setup did.
    d["check"] = json!("./missing.sh");
    let err = w.hub().loop_start_draft("chat", &d, false).unwrap_err();
    assert_eq!(err, "Not ready: missing.sh not found (its check: ./missing.sh); setup ran: git worktree add ../wt/line -b line; nothing was started.");
    assert!(db::loops().is_empty() && w.hosted.launched().is_empty());
    // One it has (from the repo): it starts, the setup's worktree skipped this time.
    d["check"] = json!("./check.sh");
    let started = w.hub().loop_start_draft("chat", &d, false).unwrap();
    assert_eq!((started.run.check_cmd.as_str(), started.skipped.len()), ("./check.sh", 1));
}

#[test]
fn a_second_start_skips_the_worktree_its_first_made_and_starts() {
    let w = World::new();
    let b = base("again");
    repo(&b);
    let d = draft(&b);
    let first = w.hub().loop_start_draft("chat", &d, false).unwrap();
    assert!(first.skipped.is_empty());
    let second = w.hub().loop_start_draft("chat", &d, false).unwrap();
    assert_eq!(second.skipped, ["git worktree add ../wt/line -b line (its worktree is there already)"]);
    assert_eq!(db::run(&second.run.id).unwrap().setup[0].skipped, "its worktree is there already");
    assert_eq!((second.run.cwd.as_str(), w.hosted.launched().len()), (d["folder"].as_str().unwrap(), 2));
}

#[test]
fn a_step_outside_the_home_folder_is_refused_and_one_without_in_runs_beside_the_loops_folder() {
    let w = World::new();
    let b = base("outside");
    repo(&b);
    let mut d = draft(&b);
    d["setup"][0]["in"] = json!("/tmp");
    let err = w.hub().loop_start_draft("chat", &d, false).unwrap_err();
    assert!(err.starts_with("Step 1 (git worktree add ../wt/line -b line) runs in /tmp, outside your home folder"), "{err}");
    d["setup"][0]["in"] = json!("~/../..");
    assert!(w.hub().loop_start_draft("chat", &d, false).unwrap_err().contains("outside your home folder"));
    assert!(db::loops().is_empty() && w.hosted.launched().is_empty());
    // No `in`: the folder that holds the loop's.
    d["setup"][0] = json!({ "run": "git worktree add ../wt/line -b line" });
    assert_eq!(w.hub().loop_draft_steps(&d)[0]["in"], format!("{b}/wt"));
}

#[test]
fn a_draft_asked_to_repeat_keeps_its_schedule() {
    let w = World::new();
    let b = base("repeat");
    repo(&b);
    let mut d = draft(&b);
    d["schedule"] = json!({ "every": "daily", "at": "02:00" });
    let run = w.hub().loop_start_draft("chat", &d, false).unwrap().run;
    let saved = db::loops().into_iter().find(|l| l.id == run.loop_id).unwrap();
    let s = saved.more.schedule.expect("its schedule");
    assert_eq!((s.every.as_str(), s.at_min, s.paused), ("daily", 120, false));
}

#[test]
fn a_drafts_scope_on_green_and_reviewer_go_with_its_loop_and_run() {
    let w = World::new();
    let b = base("kept");
    repo(&b);
    let mut d = draft(&b);
    d["scope"] = json!(["src/", " ", "tests/"]);
    d["on_green"] = json!("commit");
    d["reviewer"] = json!("opus");
    let run = w.hub().loop_start_draft("chat", &d, false).unwrap().run;
    let saved = db::loops().into_iter().find(|l| l.id == run.loop_id).unwrap();
    assert_eq!((saved.more.scope.clone(), saved.on_green.as_str(), saved.reviewer_model.as_deref()), (vec!["src/".to_string(), "tests/".to_string()], "commit", Some("opus")));
    assert_eq!((run.scope.clone(), run.on_green.as_str(), run.reviewer_model.as_str()), (vec!["src/".to_string(), "tests/".to_string()], "commit", "opus"));
    drop(w);
    // The form's way of saying them: scope as comma-separated words; an on_green it doesn't know waits for you.
    let w = World::new();
    let b = base("kept2");
    repo(&b);
    let mut d = draft(&b);
    d["scope"] = json!("src/, docs/");
    d["on_green"] = json!("ship");
    let run = w.hub().loop_start_draft("chat", &d, false).unwrap().run;
    let saved = db::loops().into_iter().find(|l| l.id == run.loop_id).unwrap();
    assert_eq!((saved.more.scope.clone(), saved.on_green.as_str(), saved.reviewer_model), (vec!["src/".to_string(), "docs/".to_string()], "wait", None));
}

/// `repo` with an origin it pushed its first commit to, then a commit on local main that isn't pushed (`unpushed.txt`),
/// and the folder left on a side branch from before it.
fn ahead_of_origin(b: &str, dir: &str) {
    let remote = format!("{b}/remote.git");
    git(dir, &["init", "-q", "--bare", "-b", "main", &remote]);
    git(dir, &["remote", "add", "origin", &remote]);
    git(dir, &["push", "-q", "-u", "origin", "main"]);
    std::fs::write(format!("{dir}/unpushed.txt"), "new\n").unwrap();
    git(dir, &["add", "unpushed.txt"]);
    git(dir, &["commit", "-qm", "not pushed yet"]);
    git(dir, &["checkout", "-q", "-b", "side", "HEAD~1"]);
}

/// The draft's setup step, made `git worktree add ../wt/line` + `rest`.
fn adding(d: &mut Value, rest: &str) {
    d["setup"][0]["run"] = json!(format!("{} {} {} ../wt/line{rest}", "git", "worktree", "add"));
}

#[test]
fn a_loops_worktree_starts_from_local_main_with_its_unpushed_commits() {
    // Named on origin, or with no start point while the project sits on another branch: the loop's copy starts from
    // local main either way, and the unpushed commit is in it (#582).
    for (name, rest) in [("origin", " -b line origin/main"), ("bare", " -b line"), ("nobranch", "")] {
        let w = World::new();
        let b = base(&format!("main-{name}"));
        let dir = repo(&b);
        ahead_of_origin(&b, &dir);
        let mut d = draft(&b);
        adding(&mut d, rest);
        let folder = d["folder"].as_str().unwrap().to_string();
        // The card says what runs.
        let shown = w.hub().loop_draft_steps(&d)[0]["run"].as_str().unwrap().to_string();
        assert!(shown.ends_with(" main") && !shown.contains("origin/"), "{name}: {shown}");
        let run = w.hub().loop_start_draft("chat", &d, false).unwrap().run;
        assert_eq!(run.cwd, folder);
        assert!(std::path::Path::new(&folder).join("unpushed.txt").exists(), "{name}: the unpushed commit is in the loop's copy");
        assert_eq!(git(&folder, &["rev-parse", "HEAD"]), git(&dir, &["rev-parse", "main"]), "{name}");
        assert_eq!(git(&folder, &["branch", "--show-current"]), "line", "{name}");
        assert_eq!(git(&dir, &["branch", "--show-current"]), "side", "{name}: the project's own folder is left as it was");
    }
}

#[test]
fn a_start_point_the_lead_names_off_origin_is_kept() {
    let w = World::new();
    let b = base("main-kept");
    let dir = repo(&b);
    ahead_of_origin(&b, &dir);
    let mut d = draft(&b);
    adding(&mut d, " -b line side");
    let wrote = d["setup"][0]["run"].clone();
    assert_eq!(w.hub().loop_draft_steps(&d)[0]["run"], wrote);
    let folder = d["folder"].as_str().unwrap().to_string();
    w.hub().loop_start_draft("chat", &d, false).unwrap();
    assert!(!std::path::Path::new(&folder).join("unpushed.txt").exists(), "it starts where the lead said");
}

#[test]
fn a_check_that_cant_run_after_setup_stops_start_and_says_whats_missing() {
    // The uptrend card pointed at main before its scripts landed: setup makes the worktree, its check cd's into a
    // folder main doesn't have.
    let w = World::new();
    let b = base("notready");
    repo(&b);
    let mut d = draft(&b);
    d["check"] = json!("cd scripts/uptrend-loop && python3 score.py");
    let err = w.hub().loop_start_draft("chat", &d, false).unwrap_err();
    assert!(err.starts_with("Not ready: scripts/uptrend-loop not found (its check: cd scripts/uptrend-loop && python3 score.py); setup ran: git worktree add ../wt/line -b line; nothing was started."), "{err}");
    assert!(db::loops().is_empty() && w.hosted.launched().is_empty());
    // Check again says the same, and isn't remembered as ready: Start still refuses.
    assert!(w.hub().loop_ready_draft("chat", &d, false).unwrap_err().contains("scripts/uptrend-loop not found"));
    assert!(w.hub().loop_start_draft("chat", &d, false).is_err());
    assert!(db::loops().is_empty());
}

#[test]
fn a_check_that_names_a_script_that_isnt_there_stops_start_with_script_not_found() {
    // In a folder that's there already, and in the worktree setup makes: either way it says the script, not a refusal.
    let w = World::new();
    let b = base("noscript");
    let dir = repo(&b);
    let mut d = draft(&b);
    d["folder"] = json!(dir);
    d["setup"] = json!([]);
    d["check"] = json!("./scripts/score.sh --quick");
    let err = w.hub().loop_start_draft("chat", &d, false).unwrap_err();
    assert!(err.starts_with("Not ready: scripts/score.sh not found (its check: ./scripts/score.sh --quick); nothing was started."), "{err}");
    let mut d = draft(&b);
    d["check"] = json!("scripts/score.sh");
    let err = w.hub().loop_start_draft("chat", &d, false).unwrap_err();
    assert!(err.starts_with("Not ready: scripts/score.sh not found (its check: scripts/score.sh); setup ran: "), "{err}");
    assert!(db::loops().is_empty() && w.hosted.launched().is_empty());
}

#[test]
fn a_check_that_runs_and_fails_is_ready_and_starts() {
    let w = World::new();
    let b = base("red");
    repo(&b);
    let mut d = draft(&b);
    d["check"] = json!("test -f not-built-yet.txt");
    let started = w.hub().loop_start_draft("chat", &d, false).unwrap();
    assert_eq!(started.run.check_cmd, "test -f not-built-yet.txt");
}

#[test]
fn check_again_found_ready_lets_start_go_without_running_setup_twice() {
    let w = World::new();
    let b = base("readied");
    let dir = repo(&b);
    let mut d = draft(&b);
    d["folder"] = json!(dir);
    d["check"] = json!("./check.sh");
    d["setup"] = json!([{ "run": "echo ran >> count.txt", "in": b, "why": "counts its runs" }]);
    let said = w.hub().loop_ready_draft("chat", &d, false).unwrap();
    assert_eq!(said, "its check passes now.");
    let run = w.hub().loop_start_draft("chat", &d, false).unwrap().run;
    assert_eq!(std::fs::read_to_string(format!("{b}/count.txt")).unwrap(), "ran\n");
    // The run keeps what Check again found: the step it ran then, and its check passing.
    let kept = db::run(&run.id).unwrap();
    assert_eq!((kept.setup.len(), kept.setup[0].run.as_str(), kept.ready.as_str()), (1, "echo ran >> count.txt", "its check passes now."));
}
