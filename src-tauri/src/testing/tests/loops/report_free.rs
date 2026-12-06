//! Free days when nothing fails (#1408, hub/loops/loop_free.rs): a report loop whose checks page lists only checks a
//! command tests runs its check command first, with no session. All green ends the run "Nothing failed" with no
//! session started; a check that fails twice starts the session, told what failed; a page with a check that needs a
//! session starts one at once, as before.

use super::super::desk::{holder, new_lead};
use super::loops_more::{now, repo, takes, write, CHECK};
use super::report_stopped::sent_to;
use crate::db::{Loop, Run};
use crate::hosted::HostedEvent;
use crate::ipc::start_loop;
use crate::testing::World;

const COMMANDS_ONLY: &str = "# Checks\n\n- tests-pass: the fast tests pass | stand-in | command\n- send-day-clean: no message was lost today | real | command\n";

/// A Desk with its lead, and a report loop of its project with checks page `page` and check `check`, started: (the
/// Desk lead's sid, how many sessions were started before the run, the run).
fn free_run(w: &World, page: &str, check: &str) -> (String, usize, Run) {
    let (_, project) = holder(w);
    let lead = new_lead(w, &project);
    let dir = repo(w, "sweep", "feature");
    write(&dir, "checks.md", page);
    let mut l = Loop { project, goal: "Sweep the app for broken screens".into(), check_cmd: check.into(), max_rounds: 1, on_green: "wait".into(), ..Default::default() };
    l.more.cwd = dir.clone();
    l.more.report = true;
    l.more.checks = "checks.md".into();
    let l = crate::db::save_loop(&l).unwrap();
    let before = w.hosted.launched().len();
    (lead, before, start_loop(w.hub(), &l.id, &dir).unwrap())
}

#[test]
fn a_green_day_with_only_command_checks_ends_nothing_failed_and_starts_no_session() {
    let w = World::new();
    let (lead, before, run) = free_run(&w, COMMANDS_ONLY, "echo 'test result: ok. 3 passed; 0 failed'");
    assert!(run.session_id.is_empty(), "{run:?}");
    let told = sent_to(&w, &lead).len();
    w.settle();
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.why.as_str()), ("reported", "Nothing failed."), "{r:?}");
    assert!(r.session_id.is_empty() && w.hosted.launched().len() == before, "no session was started: {r:?}");
    assert_eq!(r.rounds[0].pass, Some(true), "the run keeps its check's result: {r:?}");
    assert_eq!(sent_to(&w, &lead).len(), told, "the Desk lead isn't told of a green day");
}

#[test]
fn a_check_that_fails_twice_starts_the_session_told_what_failed() {
    let w = World::new();
    let (lead, before, run) = free_run(&w, COMMANDS_ONLY, CHECK);
    w.settle();
    let r = now(&run.id);
    assert!(!r.session_id.is_empty() && r.status == "working" && w.hosted.launched().len() == before + 1, "{r:?}");
    let first = sent_to(&w, &r.session_id).pop().unwrap();
    assert!(first.contains(&format!("Before starting you, Cue ran `{CHECK}`")) && first.contains("it failed twice (exit 1; 1 failing test: app::works)"), "{first}");
    takes(&w, &r.session_id);
    w.hosted_says(&r.session_id, HostedEvent::TurnEnded { text: "FOUND: high | app.txt says broken | check: tests-pass".into(), failed: false, cost_usd: 0.1, unprompted: false });
    w.settle();
    assert_eq!(now(&run.id).why, "Told the Desk lead: 1 problem.");
    assert!(sent_to(&w, &lead).last().unwrap().contains("app.txt says broken"));
}

#[test]
fn a_page_with_a_check_that_needs_a_session_starts_one_at_once() {
    let w = World::new();
    let page = format!("{COMMANDS_ONLY}- lead-quick: the lead answers within a minute | real | session\n");
    let (_, before, run) = free_run(&w, &page, "echo 'test result: ok. 3 passed; 0 failed'");
    assert!(!run.session_id.is_empty() && run.status == "working" && w.hosted.launched().len() == before + 1, "{run:?}");
}
