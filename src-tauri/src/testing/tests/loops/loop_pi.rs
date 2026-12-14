//! A loop on Pi (#1683): one set to run on Pi starts a Pi for its run, a loop on a hosted Pi session runs there, and
//! a loop drafted from a Pi chat runs on Pi.

use crate::db::{self, Loop};
use crate::hosted::Agent;
use crate::ipc::{start_loop, start_session_with, StartOpts};
use crate::testing::World;

fn new_loop(dir: &str, f: impl FnOnce(&mut Loop)) -> Loop {
    let mut l = Loop { project: "proj".into(), goal: "Make the tests pass".into(), check_cmd: "false".into(), max_rounds: 3, on_green: "wait".into(), ..Default::default() };
    l.more.cwd = dir.to_string();
    l.more.done_when = "the tests pass".into();
    f(&mut l);
    db::save_loop(&l).unwrap()
}

fn folder(w: &World) -> String {
    let dir = w.home().join("proj");
    std::fs::create_dir_all(&dir).unwrap();
    dir.to_string_lossy().to_string()
}

#[test]
fn a_loop_set_to_run_on_pi_starts_a_pi_that_asks_only_as_its_gate_says() {
    let w = World::new();
    let dir = folder(&w);
    let l = new_loop(&dir, |l| l.more.agent = "pi".into());
    let run = start_loop(w.hub(), &l.id, &dir).unwrap();
    assert!(db::run(&run.id).unwrap().live());
    let launched = w.hosted.launched().pop().unwrap();
    assert_eq!(launched.agent, Agent::Pi);
    assert_ne!(launched.permissions, "auto", "Pi has no auto mode: its gate decides");

    // Unset: Claude Code, in auto mode.
    let other = new_loop(&dir, |_| {});
    start_loop(w.hub(), &other.id, &dir).unwrap();
    assert_eq!(w.hosted.launched().pop().unwrap().agent, Agent::Claude);
}

#[test]
fn a_loop_runs_in_a_pi_session_and_one_drafted_from_a_pi_chat_runs_on_pi() {
    let w = World::new();
    let dir = folder(&w);
    let opts = StartOpts { hosted: true, ..Default::default() };
    let sid = start_session_with(w.hub(), "pi", &dir, "", "pi-chat", &opts).unwrap()["session_id"].as_str().unwrap().to_string();
    let l = new_loop(&dir, |l| l.session_id = Some(sid.clone()));
    let run = start_loop(w.hub(), &l.id, &dir).unwrap();
    assert_eq!(db::run(&run.id).unwrap().session_id, sid, "its own session leads it");

    let draft = w.hub().loop_draft(&sid).unwrap();
    assert_eq!(draft.more.agent, "pi");
}
