//! A full run that couldn't be made (#1858): the lead is told once, and it's asked for again only when main moves or,
//! when the disk was full, once there's room. Its state not being written (the disk full) changes none of that.

use super::desk_full_run::{in_cue_passed, lands, looks, one_more, told};
use crate::desk::hub::landing::full_run_kit::{FullRunEnd, ROOM_TO_RUN};
use crate::testing::World;

fn not_made(w: &World, project: &str) -> usize {
    told(w, project).matches("couldn't be made").count()
}

#[test]
fn a_run_the_full_disk_stopped_is_told_once_and_made_again_when_theres_room_or_main_moves() {
    let w = World::new();
    let (runner, dir, project, id, h, _) = in_cue_passed(&w);
    *crate::locking::lock(&runner.free, "fake runner free") = Some(ROOM_TO_RUN / 10);
    let at = lands(&w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    assert_eq!(runner.asks().len(), 1, "{:?}", runner.asks());
    // The disk is full: what's kept of the run can't be written either.
    let blocked = crate::server::cue_dir().join("full-run.json.tmp");
    std::fs::create_dir_all(&blocked).unwrap();
    runner.ends_with(FullRunEnd::NotMade("full-run: couldn't make the clean copy: No space left on device".into()));
    looks(&w);
    let once = not_made(&w, &project);
    assert!(once > 0, "{}", told(&w, &project));
    assert!(told(&w, &project).contains(&format!("Full run couldn't be made on main at {}: full-run: couldn't make the clean copy: No space left on device. Nothing was reopened; it's tried again once main moves or the disk has room again.", &at[..7])), "{}", told(&w, &project));
    for _ in 0..5 {
        w.advance(61_000);
        looks(&w);
    }
    assert_eq!(runner.asks().len(), 1, "main hasn't moved and the disk is still full: {:?}", runner.asks());
    assert_eq!(not_made(&w, &project), once, "told once: {}", told(&w, &project));
    // Room again: made again at the same commit.
    *crate::locking::lock(&runner.free, "fake runner free") = Some(ROOM_TO_RUN * 2);
    looks(&w);
    let asks = runner.asks();
    assert_eq!(asks.len(), 2, "{asks:?}");
    assert_eq!(asks[1].at, at);
    // Still not made: not told again, and it waits for main now, room or not.
    runner.ends_with(FullRunEnd::NotMade("No space left on device".into()));
    looks(&w);
    for _ in 0..3 {
        w.advance(61_000);
        looks(&w);
    }
    assert_eq!(runner.asks().len(), 2, "{:?}", runner.asks());
    assert_eq!(not_made(&w, &project), once, "{}", told(&w, &project));
    // Main moves: a run of its head.
    std::fs::remove_dir(&blocked).unwrap();
    let (_, _, next) = one_more(&w, &dir, &project, "Footer", "b.txt");
    let asks = runner.asks();
    assert_eq!(asks.len(), 3, "{asks:?}");
    assert_eq!(asks[2].at, next);
}

#[test]
fn a_run_not_made_for_another_reason_waits_for_main_whatever_the_disk() {
    let w = World::new();
    let (runner, dir, project, id, h, _) = in_cue_passed(&w);
    *crate::locking::lock(&runner.free, "fake runner free") = Some(ROOM_TO_RUN * 2);
    lands(&w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    runner.ends_with(FullRunEnd::NotMade("full-run: no such commit".into()));
    looks(&w);
    assert!(told(&w, &project).contains("it's tried again once main moves."), "{}", told(&w, &project));
    w.advance(61_000);
    looks(&w);
    assert_eq!(runner.asks().len(), 1, "{:?}", runner.asks());
}
