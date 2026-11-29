//! Loops to the full design (docs/cue-loops.md §1.3, §3.4, §4.4, L3–L5; hub/loops/runner.rs, loop_review.rs,
//! loop_sched.rs): the reviewer forcing a round, every stop and the choices on its card, sign-off paths and a new
//! branch on main, the scheduler (due, missed while closed, never overlapping), History, the templates, a loop drafted
//! from a chat and from a team, and a loop split between two teammates that own separate files. The lead is
//! FakeHosted, the reviewer a stand-in; the checks are real commands in a real git folder.

use crate::db::{self, Loop, Mate, Run, Schedule};
use crate::hosted::HostedEvent;
use crate::hub::loops::loop_review::stand;
use crate::ipc::start_loop;
use crate::testing::{Transcript, World};
use serde_json::json;
use std::process::Command;

/// Passes once `fixed` exists; names its failing test otherwise.
pub(crate) const CHECK: &str = "if test -f fixed; then echo 'test result: ok. 3 passed; 0 failed'; else echo 'test app::works ... FAILED'; echo 'test result: FAILED. 2 passed; 1 failed'; exit 1; fi";

pub(crate) fn git(dir: &str, args: &[&str]) -> String {
    let out = Command::new("git").args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A git repo with one commit (app.txt, and a test file) on `branch`.
pub(crate) fn repo(w: &World, name: &str, branch: &str) -> String {
    let dir = w.home().join(name);
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    let d = dir.to_string_lossy().to_string();
    for args in [vec!["init", "-q", "-b", branch], vec!["config", "user.email", "t@t"], vec!["config", "user.name", "t"]] {
        git(&d, &args);
    }
    std::fs::write(dir.join("app.txt"), "broken\n").unwrap();
    std::fs::write(dir.join("tests/app_test.rs"), "assert_eq!(app(), 1);\nassert_eq!(app(), 2);\n").unwrap();
    git(&d, &["add", "."]);
    git(&d, &["commit", "-qm", "first"]);
    d
}

/// A loop for `dir` (changed by `f`) saved and started; its lead took round 1.
pub(crate) fn start(w: &World, dir: &str, f: impl FnOnce(&mut Loop)) -> Run {
    stand::reset();
    let mut l = Loop { project: "proj".into(), goal: "Make the tests pass".into(), check_cmd: CHECK.into(), max_rounds: 3, on_green: "wait".into(), ..Default::default() };
    l.more.cwd = dir.to_string();
    f(&mut l);
    let l = db::save_loop(&l).unwrap();
    let run = start_loop(w.hub(), &l.id, dir).unwrap();
    takes(w, &run.session_id);
    run
}

pub(crate) fn takes(w: &World, sid: &str) {
    let text = w.hosted.sent().into_iter().rev().find(|(s, _)| s == sid).unwrap().1;
    w.hosted_says(sid, HostedEvent::Taken { text: text.clone() });
    let log = w.hub().session_origin(sid).unwrap().transcript_path;
    if !std::path::Path::new(&log).is_file() {
        Transcript::at(&log).prompt(&text);
    }
}

/// The lead's turn ends, its process having cost `cost` so far.
pub(crate) fn turn_ends_at(w: &World, sid: &str, cost: f64) {
    w.hosted_says(sid, HostedEvent::TurnEnded { text: "Changed app.txt.".into(), failed: false, cost_usd: cost, unprompted: false });
    w.settle();
}

pub(crate) fn turn_ends(w: &World, sid: &str) {
    turn_ends_at(w, sid, 0.1);
}

pub(crate) fn now(id: &str) -> Run {
    db::run(id).unwrap()
}

pub(crate) fn last_sent(w: &World) -> String {
    w.hosted.sent().last().unwrap().1.clone()
}

pub(crate) fn write(dir: &str, file: &str, text: &str) {
    let p = std::path::Path::new(dir).join(file);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

const BLOCKING: &str = r#"{"findings":[{"severity":"blocking","file":"app.txt:1","text":"It only creates the file the check looks for."},{"severity":"should-fix","file":"app.txt:2","text":"A clearer name."}],"premise_ok":true,"premise":"Mostly."}"#;
const CLEAN: &str = r#"{"findings":[{"severity":"note","file":"app.txt:1","text":"Fine."}],"premise_ok":true,"premise":"It does what was meant."}"#;

#[test]
fn the_reviewer_reads_a_green_round_and_its_blocking_finding_forces_another_round() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| l.reviewer_model = Some("opus".into()));
    let asked = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
    let seen = asked.clone();
    stand::stand_in(move |model, prompt| {
        let mut s = crate::locking::lock(&seen, "test: reviews asked");
        s.push((model.map(String::from), prompt.to_string()));
        stand::says(if s.len() == 1 { BLOCKING } else { CLEAN }, 0.5)
    });
    write(&dir, "fixed", "");
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    // Green check, then the reviewer: one blocking finding is round 2, sent with the finding.
    assert_eq!((r.status.as_str(), r.round), ("working", 2));
    let rv = r.rounds[0].review.as_ref().unwrap();
    assert_eq!((rv.model.as_str(), rv.findings.len(), rv.blocking().len()), ("opus", 2, 1));
    let sent = last_sent(&w);
    assert!(sent.starts_with("Round 2 of 3: `") && sent.contains("the reviewer found 1 blocking") && sent.contains("app.txt:1 — It only creates the file"), "{sent}");
    {
        let a = crate::locking::lock(&asked, "test: reviews asked");
        assert_eq!(a[0].0.as_deref(), Some("opus"));
        assert!(a[0].1.contains("Make the tests pass") && a[0].1.contains("+++ b/fixed") || a[0].1.contains("new file: fixed"), "{}", a[0].1);
    }
    takes(&w, &run.session_id);
    write(&dir, "app.txt", "fixed\n");
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.round), ("green", 2));
    assert!(r.rounds[1].review.as_ref().unwrap().blocking().is_empty());
    // What the reviewer cost is the loop's spend too.
    assert!(r.spent_usd >= 1.0, "{}", r.spent_usd);
}

#[test]
fn the_same_blocking_finding_twice_stops_it_and_a_wrong_premise_stops_it_for_you() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |_| {});
    stand::stand_in(|_, _| stand::says(BLOCKING, 0.1));
    write(&dir, "fixed", "");
    turn_ends(&w, &run.session_id);
    takes(&w, &run.session_id);
    write(&dir, "app.txt", "tried\n");
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.stop.as_str(), r.why.as_str()), ("stopped", "progress", "The reviewer returned the same blocking finding twice."));

    let dir2 = repo(&w, "proj2", "feature");
    let run2 = start(&w, &dir2, |_| {});
    stand::stand_in(|_, _| stand::says(r#"{"findings":[],"premise_ok":false,"premise":"It makes the check pass by creating its marker file, not by fixing the app."}"#, 0.1));
    write(&dir2, "fixed", "");
    turn_ends(&w, &run2.session_id);
    let r = now(&run2.id);
    assert_eq!((r.status.as_str(), r.stop.as_str()), ("stopped", "premise"));
    assert!(r.why.contains("not by fixing the app"), "{}", r.why);
}

#[test]
fn the_time_budget_stops_it_mid_round_and_a_question_to_you_pauses_the_clock() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| l.more.time_min = 45);
    // Its lead asks you something: while that card is open the clock stands still.
    w.hosted_says(&run.session_id, HostedEvent::Ask(crate::hosted::Ask { request_id: "r1".into(), kind: crate::hosted::AskKind::Permission, tool_name: "Bash".into(), input: json!({ "command": "curl example.com" }), suggestions: json!([]), agent_id: String::new(), tool_use_id: "t9".into(), server: String::new(), message: String::new(), form: serde_json::Value::Null }));
    w.settle();
    w.clock().advance(50 * 60_000);
    w.hub().loops_tick();
    assert_eq!((now(&run.id).status.as_str(), now(&run.id).clock_ms), ("working", 0), "paused while it asks you");
    let card = w.hub().pending().into_iter().find(|i| i.origin.session_id == run.session_id && i.kind != "waiting").unwrap();
    w.answer(&card.id, json!({ "behavior": "allow" }));
    w.settle();
    w.clock().advance(30 * 60_000);
    w.hub().loops_tick();
    w.settle();
    assert_eq!(now(&run.id).status, "working");
    assert!(now(&run.id).clock_ms >= 30 * 60_000);
    w.clock().advance(16 * 60_000);
    w.hub().loops_tick();
    w.settle();
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.stop.as_str(), r.why.as_str()), ("stopped", "time", "Ran 45 minutes, its time limit."));
    // 15 more minutes: the time raised, and it carries on as another round.
    w.hub().loop_act(&run.id, "more", "").unwrap();
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.time_min, r.round), ("working", 60, 2));
}

#[test]
fn the_spend_budget_stops_it_and_raising_it_carries_on() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| l.more.spend_usd = 5.0);
    turn_ends_at(&w, &run.session_id, 2.0);
    assert_eq!(now(&run.id).round, 2);
    takes(&w, &run.session_id);
    write(&dir, "a.txt", "x");
    turn_ends_at(&w, &run.session_id, 5.5);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.stop.as_str(), r.why.as_str()), ("stopped", "spend", "It used its $5 before the check passed."));
    assert!((r.spent_usd - 5.5).abs() < 1e-9, "{}", r.spent_usd);
    assert_eq!(w.hub().loop_act(&run.id, "more", "$8").unwrap(), "Spend raised to $8");
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.spend_usd), ("working", 8.0));
}

#[test]
fn the_same_tests_failing_twice_is_no_progress() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| l.max_rounds = 4);
    write(&dir, "a.txt", "one");
    turn_ends(&w, &run.session_id);
    assert_eq!(now(&run.id).rounds[0].failing, ["app::works"]);
    takes(&w, &run.session_id);
    write(&dir, "a.txt", "two");
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.stop.as_str(), r.why.as_str()), ("stopped", "progress", "The same test failed in rounds 1 and 2."));
    assert_eq!(w.hosted.sent().len(), 2, "no third round");
}

#[test]
fn a_round_that_changed_nothing_is_no_progress() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| {
        l.max_rounds = 4;
        l.check_cmd = "test -f fixed".into();
    });
    write(&dir, "a.txt", "one");
    turn_ends(&w, &run.session_id);
    takes(&w, &run.session_id);
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.why.as_str()), ("stopped", "Round 2 changed nothing in the folder."));
}

#[test]
fn editing_a_test_to_pass_stops_it_and_fine_continue_goes_on() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |_| {});
    write(&dir, "tests/app_test.rs", "assert_eq!(app(), 1);\n");
    write(&dir, "fixed", "");
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.stop.as_str(), r.stop_files.clone()), ("stopped", "tests", vec!["tests/app_test.rs".to_string()]));
    assert!(r.why.starts_with("It edited the file tests/app_test.rs"), "{}", r.why);
    assert_eq!(w.hub().loop_act(&run.id, "allow", "").unwrap(), "Allowed tests/app_test.rs: it carries on");
    w.settle();
    assert_eq!(now(&run.id).status, "green");
}

#[test]
fn a_file_outside_its_scope_stops_it_and_no_puts_it_back_as_another_round() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| l.more.scope = vec!["src/**".into(), "fixed".into()]);
    write(&dir, "src/app.rs", "ok");
    write(&dir, "README.md", "changed");
    write(&dir, "fixed", "");
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.stop.as_str(), r.stop_files.clone()), ("stopped", "scope", vec!["README.md".to_string()]));
    assert_eq!(r.why, "It changed the file README.md outside the loop's scope.");
    w.hub().loop_act(&run.id, "leave", "").unwrap();
    assert!(last_sent(&w).contains("Put these back as they were before this loop: README.md"), "{}", last_sent(&w));
    assert_eq!(now(&run.id).status, "working");
}

#[test]
fn files_another_running_loop_is_changing_stop_it() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let a = start(&w, &dir, |l| l.goal = "Lint sweep".into());
    write(&dir, "app.txt", "a\n");
    turn_ends(&w, &a.session_id);
    assert_eq!(now(&a.id).status, "working", "Lint sweep goes round again");
    let b = start(&w, &dir, |l| l.goal = "Step rows".into());
    write(&dir, "app.txt", "b\n");
    write(&dir, "fixed", "");
    turn_ends(&w, &b.session_id);
    let r = now(&b.id);
    assert_eq!((r.status.as_str(), r.stop.as_str()), ("stopped", "shared"));
    assert!(r.stop_files == ["app.txt"] && r.stop_with.starts_with("Lint sweep · loop · round 2"), "{:?} {}", r.stop_files, r.stop_with);
    // Go ahead anyway: those files are its to change too; the round is looked at again.
    w.hub().loop_act(&b.id, "allow", "").unwrap();
    w.settle();
    assert_eq!(now(&b.id).status, "green");
}

#[test]
fn commit_on_green_waits_when_a_sign_off_path_was_touched() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| l.on_green = "commit".into());
    write(&dir, "db/migrations/0003_add.sql", "ALTER TABLE x;");
    write(&dir, "fixed", "");
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.why.as_str()), ("green", "It touched a sign-off path (db/migrations/0003_add.sql): committing waits for you."));
    assert_eq!(w.hosted.sent().len(), 1, "not asked to commit");
}

#[test]
fn on_main_commit_offers_a_new_branch_and_commits_there() {
    let w = World::new();
    let dir = repo(&w, "proj", "main");
    let run = start(&w, &dir, |l| l.on_green = "commit".into());
    write(&dir, "fixed", "");
    turn_ends(&w, &run.session_id);
    assert_eq!(now(&run.id).status, "green");
    assert_eq!(w.hub().loop_act(&run.id, "commit", "loop/fix-tests").unwrap(), "Asked it to commit on loop/fix-tests");
    assert_eq!(git(&dir, &["rev-parse", "--abbrev-ref", "HEAD"]), "loop/fix-tests");
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "Make the tests pass"]);
    takes(&w, &run.session_id);
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.branch.as_str()), ("committed", "loop/fix-tests"));
    assert_eq!(git(&dir, &["rev-parse", "main"]), git(&dir, &["rev-parse", "HEAD~1"]), "main is where it was");
}

/// A daily loop due at the next 03:00 after it was made, in `dir`.
pub(crate) fn daily(dir: &str) -> Loop {
    stand::reset();
    let mut l = Loop { project: "proj".into(), goal: "Keep it green".into(), check_cmd: CHECK.into(), max_rounds: 2, on_green: "wait".into(), ..Default::default() };
    l.more.cwd = dir.to_string();
    l.more.schedule = Some(Schedule { every: "daily".into(), at_min: 3 * 60, ..Default::default() });
    db::save_loop(&l).unwrap()
}

pub(crate) fn runs_of(l: &Loop) -> Vec<Run> {
    db::runs().into_iter().filter(|r| r.loop_id == l.id).collect()
}

#[test]
fn a_scheduled_loop_starts_its_own_session_when_due_and_never_overlaps_its_open_run() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let l = daily(&dir);
    w.hub().loops_tick();
    w.settle();
    assert!(runs_of(&l).is_empty(), "not due yet");
    w.clock().advance(25 * 3_600_000);
    w.hub().loops_tick();
    w.settle();
    let runs = runs_of(&l);
    assert_eq!(runs.len(), 1);
    assert!(runs[0].scheduled);
    assert_eq!(w.hosted.launched().len(), 1, "its own hosted session");
    // A day on, the first is still working at the schedule's look, so the next waits; that tick its time runs out.
    w.clock().advance(24 * 3_600_000);
    w.hub().loops_tick();
    w.settle();
    assert_eq!(runs_of(&l).len(), 1);
    assert_eq!(now(&runs[0].id).stop, "time");
    // A result waiting for your review doesn't hold the next: the next look starts it (each in a new session).
    w.hub().loops_tick();
    w.settle();
    assert_eq!(runs_of(&l).len(), 2);
    assert_eq!(w.hosted.launched().len(), 2);
}

#[test]
fn a_run_missed_while_cue_was_closed_runs_at_the_next_open() {
    let mut w = World::new();
    let dir = repo(&w, "proj", "feature");
    let l = daily(&dir);
    w.relaunch();
    w.clock().advance(30 * 3_600_000);
    assert!(runs_of(&l).is_empty());
    w.hub().loops_carry_on();
    w.settle();
    assert_eq!(runs_of(&l).len(), 1, "the missed one, once");
}

#[test]
fn finished_runs_move_to_history_after_seven_days() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |_| {});
    w.hub().loop_act(&run.id, "stop", "").unwrap();
    w.hub().loop_act(&run.id, "aside", "").unwrap();
    let find = |w: &World| w.hub().loop_runs().into_iter().find(|r| r.id == run.id).unwrap();
    w.clock().advance(6 * 24 * 3_600_000);
    assert!(!find(&w).history, "still under Finished");
    w.clock().advance(2 * 24 * 3_600_000);
    assert!(find(&w).history, "8 days on: History");
    // A stopped run waiting on you never moves, however old.
    let other = start(&w, &dir, |_| {});
    w.hub().loop_act(&other.id, "stop", "").unwrap();
    w.clock().advance(9 * 24 * 3_600_000);
    assert!(!w.hub().loop_runs().into_iter().find(|r| r.id == other.id).unwrap().history);
}

#[test]
fn the_four_templates_fill_new_loop_and_save_once_given_what_they_leave_blank() {
    let t = db::templates();
    let names: Vec<&str> = t.iter().map(|l| l.more.template.as_str()).collect();
    assert_eq!(names, ["Fix until green", "Build from a spec", "Bug bash over a list", "Keep a branch green"]);
    assert_eq!(t[3].more.schedule.as_ref().map(|s| s.every.as_str()), Some("daily"));
    assert_eq!(t[3].on_green, "commit");
    for mut l in t {
        l.goal = format!("{} for x", l.goal);
        l.check_cmd = "cargo test".into();
        l.more.cwd = "/tmp".into();
        for (i, m) in l.more.mates.iter_mut().enumerate() {
            m.files = vec![format!("src/part{i}/**")];
        }
        crate::ipc::check_more(&mut l.more).unwrap();
    }
}

/// A hosted lead in `dir` whose transcript shows `lines` (a message of yours, a test it ran, a file it edited).
fn chat(w: &World, dir: &str) -> String {
    let opts = crate::ipc::StartOpts { hosted: true, perm: "auto".into(), ..Default::default() };
    let r = crate::ipc::start_session_with(w.hub(), "claude", dir, "Fix the date parser so the suite passes", "dates", &opts).unwrap();
    let sid = r["session_id"].as_str().unwrap().to_string();
    w.hosted_says(&sid, HostedEvent::Taken { text: "Fix the date parser so the suite passes".into() });
    let log = w.hub().session_origin(&sid).unwrap().transcript_path;
    Transcript::at(&log)
        .prompt("Fix the date parser so the suite passes")
        .tool_use("t1", "Bash", json!({ "command": "cargo test --lib dates" }))
        .tool_use("t2", "Edit", json!({ "file_path": format!("{dir}/src/dates.rs"), "old_string": "a", "new_string": "b" }));
    sid
}

#[test]
fn make_this_a_loop_drafts_the_goal_the_check_and_the_scope_from_the_chat() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let sid = chat(&w, &dir);
    let l = w.hub().loop_draft(&sid).unwrap();
    assert_eq!((l.goal.as_str(), l.check_cmd.as_str(), l.session_id.as_deref()), ("Fix the date parser so the suite passes", "cargo test --lib dates", Some(sid.as_str())));
    assert_eq!(l.more.scope, ["src/dates.rs"]);
    assert!(l.more.sources["goal"].starts_with("your message at") && l.more.sources["check"].starts_with("seen run in this chat at"), "{:?}", l.more.sources);
    assert_eq!(l.more.sources["scope"], "files this chat changed");
    assert!(l.more.mates.is_empty());
}

/// The lead starts teammate `name` (Agent call `call`, agent id `agent`) and it edits `file`.
fn teammate(w: &World, sid: &str, call: &str, agent: &str, name: &str, file: &str) {
    w.hosted_says(sid, HostedEvent::ToolCall { id: call.into(), name: "Agent".into(), input: json!({ "name": name, "description": format!("{name}'s part"), "prompt": "do it", "run_in_background": true }), agent: None });
    w.hosted_says(sid, HostedEvent::Task { what: "task_started".into(), detail: json!({ "task_type": "local_agent", "tool_use_id": call, "task_id": agent }) });
    w.hosted_says(sid, HostedEvent::ToolCall { id: format!("{call}-e"), name: "Write".into(), input: json!({ "file_path": file, "content": "x" }), agent: Some(call.into()) });
    w.hosted_says(sid, HostedEvent::ToolResult { id: format!("{call}-e"), output: json!("File created"), failed: false, agent: Some(call.into()) });
}

fn finishes(w: &World, sid: &str, agent: &str) {
    w.hosted_says(sid, HostedEvent::Task { what: "task_notification".into(), detail: json!({ "task_id": agent, "status": "completed", "summary": "Done." }) });
    w.settle();
}

#[test]
fn make_this_team_a_loop_drafts_each_open_teammate_as_a_step_with_its_files() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let sid = chat(&w, &dir);
    teammate(&w, &sid, "c1", "a1", "hub", &format!("{dir}/src/hub.rs"));
    teammate(&w, &sid, "c2", "a2", "rows", &format!("{dir}/ui/rows.js"));
    let l = w.hub().loop_draft(&sid).unwrap();
    let mates: Vec<(&str, Vec<String>)> = l.more.mates.iter().map(|m| (m.name.as_str(), m.files.clone())).collect();
    assert_eq!(mates, [("hub", vec!["src/hub.rs".to_string()]), ("rows", vec!["ui/rows.js".to_string()])]);
    assert_eq!(l.more.sources["mates"], "the team now");
    assert_eq!(l.more.scope, ["src/dates.rs", "src/hub.rs", "ui/rows.js"]);
    assert_eq!(l.more.sources["scope"], "files the team touched");
}

#[test]
fn a_loop_with_two_teammates_owning_separate_files_waits_for_both_before_its_check() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| {
        l.check_cmd = "test -f a.txt && test -f b.txt".into();
        l.more.mates = vec![Mate { name: "alpha".into(), what: "the a side".into(), files: vec!["a.txt".into()] }, Mate { name: "beta".into(), what: "the b side".into(), files: vec!["b.txt".into()] }];
    });
    let first = w.hosted.sent()[0].1.clone();
    assert!(first.contains("alpha: the a side — owns a.txt") && first.contains("beta: the b side — owns b.txt") && first.contains("no two touch the same file"), "{first}");
    // In the loop's own folder, where its check runs: no worktrees (live, worktree teammates' files never reached it).
    assert!(first.contains("This is a loop Cue runs") && first.contains(&format!("no `isolation`: they work here in {dir}")), "{first}");
    let args = w.hosted.launched().last().map(|l| l.args.clone()).unwrap_or_default();
    let skill = args.iter().position(|a| a == "--append-system-prompt").and_then(|i| args.get(i + 1)).cloned().unwrap_or_default();
    assert!(skill.contains("(your task says \"This is a loop Cue runs\"), leave `isolation` out"), "the lead's skill says so too: {skill}");
    teammate(&w, &run.session_id, "c1", "a1", "alpha", &format!("{dir}/a.txt"));
    teammate(&w, &run.session_id, "c2", "a2", "beta", &format!("{dir}/b.txt"));
    write(&dir, "a.txt", "x");
    // The lead's turn ends while both still work: the check waits.
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.step.as_str()), ("working", "waiting for alpha, beta"));
    finishes(&w, &run.session_id, "a1");
    assert_eq!(now(&run.id).step, "waiting for beta");
    write(&dir, "b.txt", "x");
    finishes(&w, &run.session_id, "a2");
    assert_eq!(now(&run.id).status, "working", "the check waits for the lead's turn after its teammates");
    // Claude Code wakes the lead with its teammates' news; that turn's end is the round's.
    w.hosted_says(&run.session_id, HostedEvent::TurnEnded { text: "Both done.".into(), failed: false, cost_usd: 0.2, unprompted: true });
    w.settle();
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.rounds[0].pass), ("green", Some(true)));
}

/// The lead starts a long command in the background (`call`), as Claude Code reports it.
fn background_job(w: &World, sid: &str, call: &str, what: &str) {
    w.hosted_says(sid, HostedEvent::ToolCall { id: call.into(), name: "Bash".into(), input: json!({ "command": "sleep 600 && touch fixed", "description": what, "run_in_background": true }), agent: None });
    w.hosted_says(sid, HostedEvent::Task { what: "background_tasks_changed".into(), detail: json!({ "tasks": [{ "task_id": format!("b-{call}"), "task_type": "local_bash", "description": what }] }) });
}

/// Its background jobs are all done, as Claude Code reports it.
fn jobs_done(w: &World, sid: &str) {
    w.hosted_says(sid, HostedEvent::Task { what: "background_tasks_changed".into(), detail: json!({ "tasks": [] }) });
    w.settle();
}

#[test]
fn a_round_whose_lead_ends_its_turn_with_a_background_job_running_is_checked_after_the_job() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |_| {});
    background_job(&w, &run.session_id, "c1", "Run the sector backtest");
    // "I'll pick up when it finishes": the round isn't over, so no check yet (it would fail: nothing is fixed).
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.step.as_str(), r.rounds[0].pass), ("working", "waiting for its background job “Run the sector backtest”", None));
    write(&dir, "fixed", "x");
    jobs_done(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.round), ("working", 1), "the check waits for the lead's turn after its job: {}", r.step);
    // Claude Code wakes the lead with its job's news; that turn's end is the round's.
    w.hosted_says(&run.session_id, HostedEvent::TurnEnded { text: "The backtest finished; fixed.".into(), failed: false, cost_usd: 0.2, unprompted: true });
    w.settle();
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.round, r.rounds[0].pass), ("green", 1, Some(true)));
}

#[test]
fn a_round_waiting_on_a_background_job_is_checked_even_if_the_lead_is_not_woken() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |_| {});
    background_job(&w, &run.session_id, "c1", "Build it");
    background_job(&w, &run.session_id, "c2", "Run the tests");
    w.hosted_says(&run.session_id, HostedEvent::Task { what: "background_tasks_changed".into(), detail: json!({ "tasks": [{ "task_id": "b-c1", "task_type": "local_bash", "description": "Build it" }, { "task_id": "b-c2", "task_type": "local_bash", "description": "Run the tests" }] }) });
    turn_ends(&w, &run.session_id);
    assert_eq!(now(&run.id).step, "waiting for its 2 background jobs");
    // One of the two ends: still waiting.
    w.hosted_says(&run.session_id, HostedEvent::Task { what: "background_tasks_changed".into(), detail: json!({ "tasks": [{ "task_id": "b-c2", "task_type": "local_bash", "description": "Run the tests" }] }) });
    w.settle();
    assert_eq!(now(&run.id).step, "waiting for its background job “Run the tests”");
    write(&dir, "fixed", "x");
    jobs_done(&w, &run.session_id);
    w.advance(crate::hub::loops::loop_jobs::WAKE_GRACE_MS - 1_000);
    assert_eq!(now(&run.id).status, "working", "a little time for the lead's own turn first");
    w.advance(2_000);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.rounds[0].pass), ("green", Some(true)));
}

#[test]
fn a_turn_that_ends_with_no_background_job_left_is_checked_at_once() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |_| {});
    background_job(&w, &run.session_id, "c1", "Run the tests");
    jobs_done(&w, &run.session_id);
    write(&dir, "fixed", "x");
    turn_ends(&w, &run.session_id);
    assert_eq!(now(&run.id).status, "green");
}

#[test]
fn a_teammate_changing_a_file_another_owns_stops_the_loop() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| {
        l.check_cmd = "true".into();
        l.more.mates = vec![Mate { name: "alpha".into(), files: vec!["a.txt".into()], ..Default::default() }, Mate { name: "beta".into(), files: vec!["b.txt".into()], ..Default::default() }];
    });
    teammate(&w, &run.session_id, "c1", "a1", "alpha", &format!("{dir}/b.txt"));
    write(&dir, "b.txt", "x");
    finishes(&w, &run.session_id, "a1");
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.stop.as_str(), r.why.as_str()), ("stopped", "scope", "Teammate alpha changed the file b.txt that beta owns."));
}

#[test]
fn teammates_that_would_share_a_file_are_refused_when_saved() {
    let mut m = db::More { mates: vec![Mate { name: "a".into(), files: vec!["src/**".into()], ..Default::default() }, Mate { name: "b".into(), files: vec!["src/x.rs".into()], ..Default::default() }], ..Default::default() };
    assert_eq!(crate::ipc::check_more(&mut m).unwrap_err(), "a and b would share src/x.rs: each file has one owner.");
}

#[test]
fn start_finds_a_loops_folder_from_claude_codes_history_and_keeps_it() {
    let w = World::new();
    stand::reset();
    let dir = w.home().join("gizmo");
    std::fs::create_dir_all(&dir).unwrap();
    let dir = dir.canonicalize().unwrap().to_string_lossy().to_string();
    // Claude Code has a conversation from that folder; Cue has never seen a session there, and the window knows no folder.
    let history = std::path::Path::new(&std::env::var("HOME").unwrap()).join(format!(".claude/projects/-loop-folder-{}", std::process::id()));
    std::fs::create_dir_all(&history).unwrap();
    std::fs::write(history.join("s1.jsonl"), format!("{{\"type\":\"summary\",\"summary\":\"x\"}}\n{}\n", json!({ "type": "user", "cwd": dir }))).unwrap();
    let l = db::save_loop(&Loop { project: "gizmo".into(), goal: "g".into(), check_cmd: "true".into(), max_rounds: 1, on_green: "wait".into(), ..Default::default() }).unwrap();
    let run = start_loop(w.hub(), &l.id, "").unwrap();
    assert_eq!((run.cwd.as_str(), w.hosted.launched()[0].cwd.as_str()), (dir.as_str(), dir.as_str()));
    let kept = db::loops().into_iter().find(|k| k.id == l.id).unwrap();
    assert_eq!(kept.more.cwd, dir, "kept on the loop: the next Start needs no looking");
    let _ = std::fs::remove_dir_all(&history);

    // A project nothing knows: Start says so in a way the window turns into Choose folder…
    let none = db::save_loop(&Loop { project: "nowhere-at-all".into(), goal: "g".into(), check_cmd: "true".into(), max_rounds: 1, on_green: "wait".into(), ..Default::default() }).unwrap();
    let e = start_loop(w.hub(), &none.id, "").unwrap_err();
    assert!(e.starts_with(crate::ipc::NO_FOLDER) && e.ends_with("choose it"), "{e}");
    // The folder you chose: it starts there, and keeps it.
    let chosen = start_loop(w.hub(), &none.id, &dir);
    assert!(chosen.is_ok(), "{chosen:?}");
    assert_eq!(db::loops().into_iter().find(|k| k.id == none.id).unwrap().more.cwd, dir);
}

#[test]
fn editing_a_loop_keeps_its_id_its_runs_and_its_schedule_marks_and_changes_only_what_was_edited() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let first = start(&w, &dir, |l| {
        l.goal = "make the test pass um the parser one".into();
        l.more.scope = vec!["src/**".into()];
        l.more.mates = vec![Mate { name: "alpha".into(), files: vec!["a.txt".into()], ..Default::default() }];
    });
    w.hub().loop_act(&first.id, "stop", "").unwrap();
    let before = db::loops().into_iter().find(|k| k.id == first.loop_id).unwrap();
    // The scheduler had marked it (a scheduled loop's last run): an edit must not lose that.
    let mut marked = before.clone();
    marked.more.fired_ms = 1_794_000_000_000;
    marked.more.seen_head = "abc123".into();
    // Saved through the form, it has its "done when" (required there).
    marked.more.done_when = "The parser tests pass".into();
    db::save_loop(&marked).unwrap();
    // Edit, as the form sends it: every field it shows, the goal and the check changed, no scheduler marks.
    let mut edit = marked.clone();
    edit.goal = "Make the parser tests pass".into();
    edit.check_cmd = "cargo test parser".into();
    edit.more.fired_ms = 0;
    edit.more.seen_head = String::new();
    let saved = crate::ipc::save_checked(edit).unwrap();
    let after = db::loops().into_iter().find(|k| k.id == first.loop_id).unwrap();
    assert_eq!(after, saved);
    assert_eq!((after.id.as_str(), after.created_ms), (before.id.as_str(), before.created_ms));
    assert_eq!((after.goal.as_str(), after.check_cmd.as_str()), ("Make the parser tests pass", "cargo test parser"));
    // Everything else as it was: the same loop with only those two fields told apart.
    assert_eq!(Loop { goal: marked.goal.clone(), check_cmd: marked.check_cmd.clone(), updated_ms: marked.updated_ms, ..after.clone() }, marked);
    // Its runs are still its own, untouched (a run keeps the definition it started with).
    let runs: Vec<Run> = db::runs().into_iter().filter(|r| r.loop_id == after.id).collect();
    assert_eq!((runs.len(), runs[0].goal.as_str()), (1, "make the test pass um the parser one"));
    assert_eq!(db::loops().len(), 1, "no second loop");
    // An edit to a loop that was deleted meanwhile doesn't bring it back.
    db::delete_loop(&after.id);
    assert_eq!(crate::ipc::save_checked(after).unwrap_err(), "that loop is gone");
    assert!(db::loops().is_empty());
}

#[test]
fn a_reviewer_that_cant_run_is_never_a_pass_it_waits_for_you_and_nothing_is_committed() {
    let failures: [(&str, fn(Option<&str>, &str) -> Result<crate::btw::Answer, String>); 3] = [
        ("Claude Code isn't there", |_, _| Err("zsh: command not found: claude".into())),
        ("it took too long", |_, _| Err("no answer (it took too long, or Claude Code stopped)".into())),
        ("its answer is unreadable", |_, _| stand::says("I think it looks fine overall!", 0.2)),
    ];
    for (i, (what, reviewer)) in failures.into_iter().enumerate() {
        let w = World::new();
        let dir = repo(&w, &format!("proj{i}"), "feature");
        let run = start(&w, &dir, |l| l.on_green = "commit".into());
        stand::stand_in(reviewer);
        write(&dir, "fixed", "");
        turn_ends(&w, &run.session_id);
        let r = now(&run.id);
        assert_eq!((r.status.as_str(), r.stop.as_str()), ("stopped", "reviewer"), "{what}");
        assert!(r.why.starts_with("The reviewer couldn't run: "), "{what}: {}", r.why);
        assert_eq!(w.hosted.sent().len(), 1, "{what}: never asked to commit");
        assert_eq!(git(&dir, &["rev-list", "--count", "HEAD"]), "1", "{what}: nothing committed");
    }
}

#[test]
fn after_a_failed_review_retry_asks_the_reviewer_again_and_commit_anyway_commits_on_the_branch() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |_| {});
    stand::stand_in(|_, _| Err("zsh: command not found: claude".into()));
    write(&dir, "fixed", "");
    turn_ends(&w, &run.session_id);
    assert_eq!(now(&run.id).stop, "reviewer");
    // Retry review: it reviews again; this time it can, and it's clean.
    stand::reset();
    assert_eq!(w.hub().loop_act(&run.id, "rereview", "").unwrap(), "Asked the reviewer again");
    w.settle();
    assert_eq!(now(&run.id).status, "green");

    let other = repo(&w, "proj2", "feature");
    let run = start(&w, &other, |_| {});
    stand::stand_in(|_, _| Err("no answer (it took too long, or Claude Code stopped)".into()));
    write(&other, "fixed", "");
    turn_ends(&w, &run.session_id);
    assert_eq!(w.hub().loop_act(&run.id, "commit", "").unwrap(), "Asked it to commit on feature");
    assert_eq!(now(&run.id).status, "committing");
    assert!(last_sent(&w).contains("Commit the changes this loop made on feature"));
}

#[test]
fn on_a_shared_files_stop_wait_holds_it_until_the_other_loops_round_ends_and_pause_pauses_the_other() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let a = start(&w, &dir, |l| l.goal = "Lint sweep".into());
    write(&dir, "app.txt", "a\n");
    turn_ends(&w, &a.session_id);
    let b = start(&w, &dir, |l| l.goal = "Step rows".into());
    write(&dir, "app.txt", "b\n");
    write(&dir, "fixed", "");
    turn_ends(&w, &b.session_id);
    assert_eq!((now(&b.id).stop.as_str(), now(&b.id).stop_with_id.as_str()), ("shared", a.id.as_str()));
    // Wait: held, no clock, while Lint sweep's round 2 goes on.
    w.hub().loop_act(&b.id, "wait", "").unwrap();
    w.hub().loops_tick();
    w.settle();
    assert_eq!((now(&b.id).status.as_str(), now(&b.id).step.as_str()), ("held", "waiting for Lint sweep"));
    // Lint sweep's round ends (it goes green and waits for you): Step rows' round is looked at again.
    takes(&w, &a.session_id);
    turn_ends(&w, &a.session_id);
    assert_eq!(now(&a.id).status, "green");
    w.hub().loops_tick();
    w.settle();
    assert_eq!(now(&b.id).status, "green", "nothing else changing its files now");

    // Pause the other: Lint sweep #2 is paused and this one carries on.
    let dir2 = repo(&w, "proj2", "feature");
    let c = start(&w, &dir2, |l| l.goal = "Other sweep".into());
    write(&dir2, "app.txt", "c\n");
    turn_ends(&w, &c.session_id);
    let d = start(&w, &dir2, |l| l.goal = "Rows again".into());
    write(&dir2, "app.txt", "d\n");
    write(&dir2, "fixed", "");
    turn_ends(&w, &d.session_id);
    assert_eq!(now(&d.id).stop, "shared");
    assert_eq!(w.hub().loop_act(&d.id, "pause_other", "").unwrap(), "Paused Other sweep; this one carries on");
    w.settle();
    assert_eq!((now(&c.id).status.as_str(), now(&d.id).status.as_str()), ("paused", "green"));
}

/// Teammate `call` (agent `agent`) runs `command` through Bash, and it ends.
fn runs_bash(w: &World, sid: &str, call: &str, command: &str) {
    w.hosted_says(sid, HostedEvent::ToolCall { id: format!("{call}-b"), name: "Bash".into(), input: json!({ "command": command }), agent: Some(call.into()) });
    w.hosted_says(sid, HostedEvent::ToolResult { id: format!("{call}-b"), output: json!(""), failed: false, agent: Some(call.into()) });
    w.settle();
}

#[test]
fn a_file_a_teammate_writes_with_a_shell_command_in_its_worktree_outside_the_scope_stops_the_loop() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    // Claude Code's worktrees sit in the folder; this repository keeps them out of its own status.
    write(&dir, ".git/info/exclude", ".claude/\n");
    let run = start(&w, &dir, |l| {
        l.check_cmd = "true".into();
        l.more.scope = vec!["src/**".into()];
    });
    let sid = run.session_id.as_str();
    let wt = format!("{dir}/.claude/worktrees/agent-a1");
    git(&dir, &["worktree", "add", "-q", "-b", "worktree-agent-a1", &wt]);
    w.hosted_says(sid, HostedEvent::ToolCall { id: "c1".into(), name: "Agent".into(), input: json!({ "name": "alpha", "description": "the fix", "prompt": "fix it", "run_in_background": true, "isolation": "worktree" }), agent: None });
    w.hosted_says(sid, HostedEvent::Task { what: "task_started".into(), detail: json!({ "task_type": "local_agent", "tool_use_id": "c1", "task_id": "a1" }) });
    write(&wt, "src/app.rs", "ok");
    write(&wt, "app.txt", "fixed");
    runs_bash(&w, sid, "c1", "printf ok > src/app.rs && printf fixed > app.txt");
    finishes(&w, sid, "a1");
    assert_eq!(git(&dir, &["status", "--porcelain"]), "", "nothing in the lead's own folder");
    turn_ends(&w, sid);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.stop.as_str(), r.stop_files.clone()), ("stopped", "scope", vec!["app.txt".to_string()]));
}

#[test]
fn a_teammate_writing_a_file_another_owns_with_a_shell_command_stops_the_loop() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| {
        l.check_cmd = "true".into();
        l.more.mates = vec![Mate { name: "alpha".into(), files: vec!["a.txt".into()], ..Default::default() }, Mate { name: "beta".into(), files: vec!["b.txt".into()], ..Default::default() }];
    });
    let sid = run.session_id.as_str();
    teammate(&w, sid, "c1", "a1", "alpha", &format!("{dir}/a.txt"));
    write(&dir, "a.txt", "x");
    write(&dir, "b.txt", "x");
    runs_bash(&w, sid, "c1", "cp a.txt b.txt");
    finishes(&w, sid, "a1");
    turn_ends(&w, sid);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.stop.as_str(), r.why.as_str()), ("stopped", "scope", "Teammate alpha changed the file b.txt that beta owns."));
}

#[test]
fn a_loops_teammate_gone_quiet_is_woken_once_through_its_lead_and_quiet_again_stops_the_loop() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| {
        l.check_cmd = "test -f a.txt".into();
        l.more.mates = vec![Mate { name: "alpha".into(), what: "the a side".into(), files: vec!["a.txt".into()] }];
    });
    teammate(&w, &run.session_id, "c1", "a1", "alpha", &format!("{dir}/a.txt"));
    turn_ends(&w, &run.session_id);
    assert_eq!(now(&run.id).step, "waiting for alpha");
    let mate_of = |w: &World| w.snapshot().session(&run.session_id)["team"].as_array().unwrap().iter().find(|t| t["name"] == "alpha").cloned().unwrap();
    let quiet = crate::sessions::quiet::QUIET_MS;
    let wakes = |w: &World| w.hosted.sent().iter().filter(|(_, t)| t.contains("Wake it once with SendMessage (to: \"alpha\")")).count();
    // Its last line a tool's result, then nothing: the loop's to see to (not the team's own nudge).
    let from = mate_of(&w)["step_ms"].as_u64().unwrap();
    w.hub().team_quiet_check(from + quiet);
    assert_eq!(wakes(&w), 1);
    assert!(!w.hosted.sent().iter().any(|(_, t)| t.contains("Ask it where it is with SendMessage")), "one nudge, the loop's");
    assert_eq!(now(&run.id).quiet_mates, vec!["alpha".to_string()]);
    // Woken, it writes again; then quiet again: the loop stops for you, once.
    w.hosted_says(&run.session_id, HostedEvent::ToolResult { id: "c1-x".into(), output: json!("ok"), failed: false, agent: Some("c1".into()) });
    let from = mate_of(&w)["step_ms"].as_u64().unwrap();
    w.hub().team_quiet_check(from + quiet);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.stop.as_str()), ("stopped", "mate"));
    assert!(r.why.starts_with("alpha in the crew went quiet again with nothing running"), "{}", r.why);
    w.hub().team_quiet_check(from + 2 * quiet);
    assert_eq!(wakes(&w), 1, "never woken twice");
}
