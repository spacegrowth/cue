//! Closing a loop (#1508, hub/loops/loop_close.rs): its run under way stops first, it's marked closed and nothing of
//! it is deleted; a closed loop runs no more, by Start or its schedule, until it's opened again.

use crate::db::{self, Loop, Schedule};
use crate::ipc::start_loop;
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

fn closed_ms(id: &str) -> u64 {
    db::loops().into_iter().find(|l| l.id == id).unwrap().more.closed_ms
}

#[test]
fn close_stops_its_run_keeps_everything_and_start_waits_for_open_again() {
    let w = World::new();
    let dir = folder(&w);
    let l = new_loop(&dir, |_| {});
    let run = start_loop(w.hub(), &l.id, &dir).unwrap();
    assert!(db::run(&run.id).unwrap().live());

    assert_eq!(w.hub().loop_close(&l.id).unwrap(), "Stopped it and closed it");
    let r = db::run(&run.id).unwrap();
    assert!(!r.live(), "its run stopped: {}", r.status);
    assert!(closed_ms(&l.id) > 0);
    // Nothing deleted: the loop and its run are both still there.
    assert!(db::runs().iter().any(|x| x.id == run.id));
    // Closed twice is still closed; Start refuses it.
    assert_eq!(w.hub().loop_close(&l.id).unwrap(), "It's closed");
    assert!(start_loop(w.hub(), &l.id, &dir).unwrap_err().contains("closed"));
    // An edit never opens it again.
    crate::ipc::save_checked(db::loops().into_iter().find(|x| x.id == l.id).map(|mut x| { x.more.closed_ms = 0; x }).unwrap()).unwrap();
    assert!(closed_ms(&l.id) > 0);

    assert_eq!(w.hub().loop_reopen(&l.id).unwrap(), "Opened it again");
    assert_eq!(closed_ms(&l.id), 0);
    assert!(start_loop(w.hub(), &l.id, &dir).is_ok());
}

#[test]
fn a_closed_loop_misses_its_schedule() {
    let w = World::new();
    let dir = folder(&w);
    let l = new_loop(&dir, |l| l.more.schedule = Some(Schedule { every: "daily".into(), at_min: 9 * 60, ..Default::default() }));
    assert_eq!(w.hub().loop_close(&l.id).unwrap(), "Closed it");
    w.clock().advance(25 * 3_600_000);
    assert!(!w.hub().loops_schedule(crate::clock::now_ms()));
    w.settle();
    assert!(db::runs().iter().all(|r| r.loop_id != l.id));
}

#[test]
fn delete_stops_its_run_and_keeps_its_past_runs() {
    let w = World::new();
    let dir = folder(&w);
    let l = new_loop(&dir, |_| {});
    let run = start_loop(w.hub(), &l.id, &dir).unwrap();
    assert_eq!(w.hub().loop_delete(&l.id).unwrap(), "Stopped it and deleted it");
    assert!(db::loops().iter().all(|x| x.id != l.id), "the loop is gone");
    let r = db::run(&run.id).unwrap();
    assert!(!r.live(), "its run stopped: {}", r.status);

    let quiet = new_loop(&dir, |_| {});
    assert_eq!(w.hub().loop_delete(&quiet.id).unwrap(), "Deleted it");
    assert!(db::loops().iter().all(|x| x.id != quiet.id));
}
