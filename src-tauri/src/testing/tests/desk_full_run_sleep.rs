//! A full run this Mac slept through (#1652, desk/hub/landing/full_run_sleep.rs): a failure in it counts as not run.
//! No item is reopened, main isn't closed, it runs again at once and Activity says so. A failure with no sleep (or
//! under a minute of it) is blamed as always. The runs are a fake's, its sleep counter set by the test.

use super::desk_commit::item;
use super::desk_full_run::{failed, in_cue_passed, lands, looks, told};
use super::desk_spec_copies::sent_to;
use crate::desk::hub::landing::full_run_kit::Culprit;
use crate::desk::hub::landing::main_closed::closed;
use crate::testing::World;

const MIN: u64 = 60_000;

#[test]
fn a_failed_run_the_mac_slept_through_reopens_nothing_keeps_main_open_and_runs_again() {
    let w = World::new();
    let (runner, dir, project, id, h, _) = in_cue_passed(&w);
    *crate::locking::lock(&runner.slept, "fake runner slept") = Some(3 * MIN);
    let at = lands(&w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    let (asks, before, n) = (runner.asks(), item(&w, &project, "Header jumps")["state"].clone(), sent_to(&w, &h).len());
    assert_eq!(asks.len(), 1, "{asks:?}");
    let repo = asks[0].repo.clone();
    // The Mac sleeps for five minutes mid-run; the run's tests time out on it and it fails, traced to the item.
    *crate::locking::lock(&runner.slept, "fake runner slept") = Some(8 * MIN);
    runner.ends_with(failed(Some(Culprit { commit: at.clone(), subject: format!("Header jumps (#{id})") }), None));
    looks(&w);
    assert_eq!(item(&w, &project, "Header jumps")["state"], before, "not reopened");
    assert!(!sent_to(&w, &h)[n..].iter().any(|t| t.contains("open again")), "{:?}", sent_to(&w, &h));
    assert!(closed(&repo).is_none(), "main stays open");
    let line = told(&w, &project);
    assert!(line.contains(&format!("Full run on main at {} doesn't count: this Mac slept for 5 minutes during it", &at[..7])), "{line}");
    assert!(line.contains("No item was reopened and main wasn't closed for it; it runs again now that the Mac is awake."), "{line}");
    assert!(!line.contains("Full run failed"), "{line}");
    let again = runner.asks();
    assert_eq!(again.len(), 2, "made again at once: {again:?}");
    assert_eq!((again[1].at.as_str(), again[1].since.as_str()), (at.as_str(), asks[0].since.as_str()), "the same commits");
    assert!(again[1].again && !asks[0].again, "made anew, not answered with the slept run's result");
    // The run made again with no sleep: nothing is blamed on the slept run's result; its own end is what counts.
    looks(&w);
    assert_eq!(item(&w, &project, "Header jumps")["state"], before, "still not reopened");
    assert!(!told(&w, &project).contains("Full run failed"), "{}", told(&w, &project));
    runner.ends_with(super::desk_full_run::passed());
    looks(&w);
    assert!(told(&w, &project).contains("Full run passed on main"), "{}", told(&w, &project));
    assert_eq!(runner.asks().len(), 2, "no third run");
}


#[test]
fn a_failed_run_with_no_sleep_or_under_a_minute_of_it_still_blames_and_closes_main() {
    let w = World::new();
    let (runner, dir, project, id, h, _) = in_cue_passed(&w);
    *crate::locking::lock(&runner.slept, "fake runner slept") = Some(MIN);
    let at = lands(&w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    let repo = runner.asks()[0].repo.clone();
    *crate::locking::lock(&runner.slept, "fake runner slept") = Some(MIN + 30_000);
    runner.ends_with(failed(Some(Culprit { commit: at.clone(), subject: format!("Header jumps (#{id})") }), None));
    looks(&w);
    assert_eq!(item(&w, &project, "Header jumps")["state"], "working", "back with its holder: {}", item(&w, &project, "Header jumps"));
    assert!(closed(&repo).is_some(), "main is closed while it fails");
    let line = told(&w, &project);
    assert!(line.contains("Full run failed on main") && !line.contains("doesn't count"), "{line}");
    assert_eq!(runner.asks().len(), 1, "not run again on the same commit");
}
