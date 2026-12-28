//! #2045 case 12 (#2051): a session at work whose log was never written (the disk too full to create it, or no log
//! named yet) is still found stuck once it's been quiet too long, timed from when its turn began, and says why.

use crate::testing::World;

const MIN: u64 = 60_000;

#[test]
fn a_session_whose_log_was_never_written_is_stuck_once_quiet_and_says_so() {
    let w = World::new();
    let a = w.session("a");
    a.prompt("migrate the db");
    let log = w.hub().session_origin("a").unwrap().transcript_path;
    assert!(!std::path::Path::new(&log).exists(), "nothing wrote its log");
    assert_eq!(w.snapshot().state("a"), "working");
    let stuck = |w: &World| {
        w.tick(false);
        w.hub().session_record("a").unwrap()
    };
    w.advance(4 * MIN);
    assert_eq!(stuck(&w).stuck_ms, 0, "four minutes: not yet");
    w.advance(2 * MIN);
    let r = stuck(&w);
    assert!(r.stuck_ms > 0, "six quiet minutes at work with no log at all");
    assert!(r.stuck_no_log, "it says no log was written");
    assert_eq!(w.snapshot().state("a"), "working", "stuck is still at work");
}

#[test]
fn a_session_whose_log_is_written_is_stuck_without_the_no_log_note() {
    let w = World::new();
    let a = w.session("a");
    a.prompt("migrate the db");
    a.transcript().prompt("migrate the db").assistant("Thinking it through");
    w.advance(6 * MIN);
    w.tick(false);
    let r = w.hub().session_record("a").unwrap();
    assert!(r.stuck_ms > 0);
    assert!(!r.stuck_no_log, "its log is there");
}
