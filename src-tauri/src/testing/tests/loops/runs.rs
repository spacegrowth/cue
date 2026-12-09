//! Loops running (docs/cue-loops.md §1.2, §3; hub/loops/runner.rs): Start drives a hosted Claude session round by
//! round. The lead is FakeHosted, its turns ended by the test; the check is a real command Cue runs in a real git
//! folder (`test -f fixed`: red until the test makes the file the lead "fixed").

use crate::db::{self, Loop, Run};
use crate::hosted::{HostedEvent, Start};
use crate::ipc::start_loop;
use crate::testing::{Transcript, World};
use std::process::Command;

/// A git repo in the World's home with one commit on `branch`: its path.
fn repo(w: &World, branch: &str) -> String {
    let dir = w.home().join("proj");
    std::fs::create_dir_all(&dir).unwrap();
    let d = dir.to_string_lossy().to_string();
    for args in [vec!["init", "-q", "-b", branch], vec!["config", "user.email", "t@t"], vec!["config", "user.name", "t"]] {
        git(&d, &args);
    }
    std::fs::write(dir.join("app.txt"), "broken\n").unwrap();
    git(&d, &["add", "."]);
    git(&d, &["commit", "-qm", "first"]);
    d
}

fn git(dir: &str, args: &[&str]) -> String {
    let out = Command::new("git").args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A loop saved for `dir` whose check passes once `fixed` exists (it says a test count either way), and started.
fn started(w: &World, dir: &str, rounds: u32, on_green: &str) -> Run {
    crate::hub::loops::loop_review::stand::reset();
    let l = db::save_loop(&Loop { project: "proj".into(), goal: "Make the tests pass".into(), check_cmd: "if test -f fixed; then echo 'test result: ok. 3 passed; 0 failed'; else echo 'boom: app_works failed'; echo 'test result: FAILED. 2 passed; 1 failed'; exit 1; fi".into(), max_rounds: rounds, on_green: on_green.into(), ..Default::default() }).unwrap();
    let run = start_loop(w.hub(), &l.id, dir).unwrap();
    takes(w, &run.session_id);
    run
}

/// Claude takes the last message Cue handed it (and has written its conversation, as it does from its first
/// message on: a resume finds it).
fn takes(w: &World, sid: &str) {
    let text = w.hosted.sent().into_iter().rev().find(|(s, _)| s == sid).unwrap().1;
    w.hosted_says(sid, HostedEvent::Taken { text: text.clone() });
    let log = w.hub().session_origin(sid).unwrap().transcript_path;
    if !std::path::Path::new(&log).is_file() {
        Transcript::at(&log).prompt(&text);
    }
}

/// The lead's turn ends (and Cue's check, run off the hub's threads, has run).
fn turn_ends(w: &World, sid: &str) {
    w.hosted_says(sid, HostedEvent::TurnEnded { text: "Done.".into(), failed: false, cost_usd: 0.1, unprompted: false });
    w.settle();
}

fn now(id: &str) -> Run {
    db::run(id).unwrap()
}

fn last_sent(w: &World) -> String {
    w.hosted.sent().last().unwrap().1.clone()
}

#[test]
fn start_begins_a_hosted_session_with_the_goal_and_green_on_round_one_stops_there() {
    let w = World::new();
    let dir = repo(&w, "feature");
    let run = started(&w, &dir, 3, "wait");
    // A hosted Claude in the loop's folder, in auto mode, handed the goal and how the loop goes.
    let l = w.hosted.launched();
    assert_eq!((l.len(), l[0].cwd.as_str(), l[0].permissions.as_str()), (1, dir.as_str(), "auto"));
    let first = last_sent(&w);
    assert!(first.starts_with("Make the tests pass") && first.contains("up to 3 rounds") && first.contains("Cue runs"), "{first}");
    assert_eq!((now(&run.id).status.as_str(), now(&run.id).round), ("working", 1));
    std::fs::write(format!("{dir}/fixed"), "").unwrap();
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!(r.status, "green");
    assert_eq!((r.rounds.len(), r.rounds[0].pass, r.rounds[0].passed, r.rounds[0].failed), (1, Some(true), Some(3), Some(0)));
    assert_eq!(w.hosted.sent().len(), 1, "nothing more sent: green waits for you");
    // What it changed is on the result; the finished-turn card is the loop's to show, not the board's.
    assert_eq!(r.changes.as_ref().unwrap()["files"][0]["path"], "fixed");
    assert!(!w.hub().pending().iter().any(|i| i.kind == "waiting" && i.origin.session_id == run.session_id));
}

#[test]
fn red_on_round_one_sends_the_failing_output_back_and_green_on_round_two_ends_it() {
    let w = World::new();
    let dir = repo(&w, "feature");
    let run = started(&w, &dir, 3, "wait");
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.round, r.rounds[0].pass, r.rounds[0].failed), ("working", 2, Some(false), Some(1)));
    let second = last_sent(&w);
    assert!(second.starts_with("Round 2 of 3:") && second.contains("exit 1, 1 failing, 2 passing") && second.contains("boom: app_works failed"), "{second}");
    takes(&w, &run.session_id);
    std::fs::write(format!("{dir}/fixed"), "").unwrap();
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.round, r.rounds[1].pass), ("green", 2, Some(true)));
}

#[test]
fn the_round_limit_stops_it_and_it_waits_for_you() {
    let w = World::new();
    let dir = repo(&w, "feature");
    let run = started(&w, &dir, 2, "wait");
    turn_ends(&w, &run.session_id);
    takes(&w, &run.session_id);
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.round, r.why.as_str()), ("stopped", 2, "Used its 2 rounds before the check passed."));
    assert_eq!(w.hosted.sent().len(), 2, "no third round");
    // Send fixes: one more round, with your notes.
    w.hub().loop_act(&run.id, "fixes", "the file must be called fixed").unwrap();
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.round, r.max_rounds), ("working", 3, 3));
    assert!(last_sent(&w).contains("the file must be called fixed"));
}

#[test]
fn a_usage_limit_pauses_it_until_the_reset_and_then_it_carries_on() {
    let w = World::new();
    let dir = repo(&w, "feature");
    let run = started(&w, &dir, 3, "wait");
    let resets_s = crate::clock::now_ms() / 1000 + 3600;
    // SYNTHETIC: the words of a usage-limit turn end as Claude Code has said them; no recorded hosted stream yet.
    w.hosted_says(&run.session_id, HostedEvent::TurnEnded { text: format!("Claude AI usage limit reached|{resets_s}"), failed: true, cost_usd: 0.0, unprompted: false });
    w.settle();
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.resume_ms), ("limited", Some(resets_s * 1000)));
    assert!(r.step.starts_with("paused: usage limit, resumes"), "{}", r.step);
    assert_eq!(w.hosted.sent().len(), 1, "nothing sent into the limit");
    assert!(crate::loop_awake::awake_held(), "still a loop running");
    w.advance(30 * 60_000);
    assert_eq!(now(&run.id).status, "limited");
    w.advance(31 * 60_000);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.round), ("working", 1));
    assert!(last_sent(&w).starts_with("The usage limit has reset. Carry on with round 1 of 3"), "{}", last_sent(&w));
}

#[test]
fn a_restart_mid_round_carries_on_from_the_round_it_was_in() {
    let mut w = World::new();
    let dir = repo(&w, "feature");
    let run = started(&w, &dir, 3, "wait");
    turn_ends(&w, &run.session_id);
    assert_eq!(now(&run.id).round, 2);
    takes(&w, &run.session_id);
    // Cue quits mid-round 2; its hosted Claude ends with it.
    w.relaunch();
    w.hub().loops_carry_on();
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.round), ("working", 2));
    assert_eq!(w.hosted.launched().last().map(|l| l.start.clone()), Some(Start::Resume(run.session_id.clone())), "its conversation resumed");
    assert!(last_sent(&w).starts_with("Cue restarted during round 2 of 3"), "{}", last_sent(&w));
    takes(&w, &run.session_id);
    std::fs::write(format!("{dir}/fixed"), "").unwrap();
    turn_ends(&w, &run.session_id);
    assert_eq!(now(&run.id).status, "green");
}

#[test]
fn a_check_running_when_cue_quit_is_run_again() {
    let mut w = World::new();
    let dir = repo(&w, "feature");
    let run = started(&w, &dir, 3, "wait");
    w.relaunch();
    // As Cue kept it when it quit with the round's check running (the check died with it).
    db::save_run(&Run { status: "checking".into(), ..now(&run.id) }).unwrap();
    std::fs::write(format!("{dir}/fixed"), "").unwrap();
    w.hub().loops_carry_on();
    w.settle();
    assert_eq!(now(&run.id).status, "green");
}

#[test]
fn the_mac_is_held_awake_while_a_loop_runs_and_let_go_after() {
    let w = World::new();
    let dir = repo(&w, "feature");
    crate::loop_awake::hold_awake(crate::loop_awake::Wants::Loops, false);
    crate::loop_awake::hold_awake(crate::loop_awake::Wants::Desk, false);
    let run = started(&w, &dir, 3, "wait");
    assert!(crate::loop_awake::awake_held());
    turn_ends(&w, &run.session_id);
    assert!(crate::loop_awake::awake_held(), "round 2 under way");
    w.hub().loop_act(&run.id, "pause", "").unwrap();
    assert!(!crate::loop_awake::awake_held(), "paused by you: nothing runs");
    w.hub().loop_act(&run.id, "resume", "").unwrap();
    assert!(crate::loop_awake::awake_held());
    std::fs::write(format!("{dir}/fixed"), "").unwrap();
    turn_ends(&w, &run.session_id);
    assert_eq!(now(&run.id).status, "green");
    assert!(!crate::loop_awake::awake_held());
}

#[test]
fn commit_on_green_asks_the_lead_to_commit_on_a_branch_and_waits_for_you_on_main() {
    let w = World::new();
    let dir = repo(&w, "feature");
    let run = started(&w, &dir, 3, "commit");
    std::fs::write(format!("{dir}/fixed"), "").unwrap();
    turn_ends(&w, &run.session_id);
    assert_eq!(now(&run.id).status, "committing");
    assert!(last_sent(&w).contains("Commit the changes this loop made on feature now"), "{}", last_sent(&w));
    takes(&w, &run.session_id);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "Make the tests pass"]);
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.commit.as_str()), ("committed", git(&dir, &["rev-parse", "HEAD"]).as_str()));
}

#[test]
fn on_main_commit_on_green_waits_for_you_and_discard_puts_the_folder_back() {
    let w = World::new();
    let dir = repo(&w, "main");
    let run = started(&w, &dir, 3, "commit");
    // Its lead writes both (its edit calls make them the run's own).
    for (n, f) in ["app.txt", "fixed"].into_iter().enumerate() {
        w.hosted_says(&run.session_id, HostedEvent::ToolCall { id: format!("w{n}"), name: "Write".into(), input: serde_json::json!({ "file_path": format!("{dir}/{f}"), "content": "" }), agent: None });
    }
    std::fs::write(format!("{dir}/app.txt"), "fixed\n").unwrap();
    std::fs::write(format!("{dir}/fixed"), "").unwrap();
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.why.as_str()), ("green", "It's on main: committing there waits for you."));
    assert_eq!(w.hosted.sent().len(), 1, "not asked to commit");
    let said = w.hub().loop_act(&run.id, "discard", "").unwrap();
    assert!(said.starts_with("Discarded: its folder is back as it was; what it changed is kept in git as"), "{said}");
    assert_eq!(std::fs::read_to_string(format!("{dir}/app.txt")).unwrap(), "broken\n");
    assert!(!std::path::Path::new(&format!("{dir}/fixed")).exists());
    assert_eq!(now(&run.id).status, "discarded");
}

#[test]
fn stop_ends_the_run_and_the_turn_it_was_in() {
    let w = World::new();
    let dir = repo(&w, "feature");
    let run = started(&w, &dir, 3, "wait");
    assert_eq!(w.hub().loop_act(&run.id, "stop", "").unwrap(), "Stopped");
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.why.as_str()), ("stopped", "You stopped it in round 1."));
    assert_eq!(w.hosted.interrupted(), vec![run.session_id.clone()]);
    // Its stopped turn's end changes nothing more.
    turn_ends(&w, &run.session_id);
    assert_eq!(now(&run.id).status, "stopped");
    assert!(w.hub().loop_act(&run.id, "pause", "").is_err());
}

#[test]
fn a_loop_whose_run_is_under_way_or_paused_isnt_started_again_and_starts_once_that_run_is_over() {
    let w = World::new();
    let dir = repo(&w, "feature");
    let run = started(&w, &dir, 3, "wait");
    let sessions = w.hosted.launched().len();
    let runs_of = || db::runs().into_iter().filter(|r| r.loop_id == run.loop_id).count();
    // Start (or Run now) again while it works: refused, no second session, no second run.
    assert_eq!(start_loop(w.hub(), &run.loop_id, &dir).unwrap_err(), crate::ipc::RUNNING);
    // Paused, it's still that run's.
    w.hub().loop_act(&run.id, "pause", "").unwrap();
    assert_eq!(now(&run.id).status, "paused");
    assert_eq!(start_loop(w.hub(), &run.loop_id, &dir).unwrap_err(), crate::ipc::RUNNING);
    assert_eq!((runs_of(), w.hosted.launched().len()), (1, sessions));
    // Stopped: over, so Start runs it again, as a run of its own.
    w.hub().loop_act(&run.id, "stop", "").unwrap();
    w.settle();
    let again = start_loop(w.hub(), &run.loop_id, &dir).unwrap();
    assert_ne!(again.id, run.id);
    assert_eq!((runs_of(), w.hosted.launched().len()), (2, sessions + 1));
}

#[test]
fn in_a_folder_another_session_works_in_too_commit_and_discard_take_only_the_runs_own_files() {
    let w = World::new();
    let dir = repo(&w, "feature");
    let run = started(&w, &dir, 3, "wait");
    let call = |id: &str, name: &str, input: serde_json::Value| w.hosted_says(&run.session_id, HostedEvent::ToolCall { id: id.into(), name: name.into(), input, agent: None });
    // Its lead edits app.txt and makes `fixed` (a shell command's file is its own too).
    call("e1", "Edit", serde_json::json!({ "file_path": format!("{dir}/app.txt"), "old_string": "broken", "new_string": "fixed" }));
    call("b1", "Bash", serde_json::json!({ "command": "touch fixed" }));
    std::fs::write(format!("{dir}/app.txt"), "fixed\n").unwrap();
    std::fs::write(format!("{dir}/fixed"), "").unwrap();
    // Another session in the same folder meanwhile: a new file, and one it stages.
    std::fs::write(format!("{dir}/notes.md"), "theirs\n").unwrap();
    std::fs::write(format!("{dir}/other.txt"), "theirs too\n").unwrap();
    git(&dir, &["add", "other.txt"]);
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!(r.status, "green");
    assert_eq!(r.own, ["app.txt", "fixed"]);
    // Commit: its lead commits its own files by name, and is told the others are another session's.
    w.hub().loop_act(&run.id, "commit", "").unwrap();
    let asked = last_sent(&w);
    assert!(asked.contains("Commit the changes this loop made on feature now"), "{asked}");
    let (mine, theirs) = asked.split_once("These other files").expect(&asked);
    assert!(mine.contains("- app.txt\n- fixed") && mine.contains("add -- app.txt fixed") && mine.contains("Never `git add -A`"), "{asked}");
    assert!(theirs.contains("- other.txt") && theirs.contains("- notes.md") && theirs.contains("leave them out of the commit"), "{asked}");
    assert!(!mine.contains("notes.md") && !mine.contains("other.txt"), "{asked}");
    // Its commit turn ends with nothing committed: back to waiting for you. Discard puts back only its own.
    takes(&w, &run.session_id);
    turn_ends(&w, &run.session_id);
    assert_eq!(now(&run.id).status, "green");
    let said = w.hub().loop_act(&run.id, "discard", "").unwrap();
    assert!(said.starts_with("Discarded: its files are back as they were; what it changed is kept in git as"), "{said}");
    assert!(said.ends_with("Left as they are, changed by another session: other.txt and notes.md"), "{said}");
    assert_eq!(std::fs::read_to_string(format!("{dir}/app.txt")).unwrap(), "broken\n");
    assert!(!std::path::Path::new(&format!("{dir}/fixed")).exists());
    assert_eq!(std::fs::read_to_string(format!("{dir}/notes.md")).unwrap(), "theirs\n");
    assert_eq!(git(&dir, &["diff", "--cached", "--name-only"]), "other.txt", "what the other session staged stays staged");
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.left.clone()), ("discarded", vec!["other.txt".to_string(), "notes.md".to_string()]));
}
