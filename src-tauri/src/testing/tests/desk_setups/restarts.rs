//! The long test's restart faults on a Desk whose work is on box (#2174, from #2128). Fault 7 (seed 20): Cue restarts
//! while box is away, and a session there showed as stopped while its item said working, until box was back.

use super::machines::on_box;
use super::rig::{At, Day};

/// box: file 4/0; file 5/0; box-away 0/0; restart 0/0; wait 0/5.
fn away_over_a_restart(at: At) {
    let mut d = Day::start(on_box("Cue restarted while box is away", at));
    let ids = [d.files("Header jumps", None), d.files("Footer is cut off", None)];
    let there: Vec<&String> = ids.iter().filter(|id| d.runs_on(&d.holder(id)) == "box").collect();
    assert!(!there.is_empty(), "at work on box");
    let there: Vec<String> = there.into_iter().cloned().collect();
    d.goes_away();
    d.restart();
    d.minutes(5);
    for id in &there {
        let it = d.it(id);
        let s = d.w.snapshot().session(&d.holder(id)).clone();
        assert_eq!(it["state"], "working", "#{id}: {it}");
        assert_ne!(s["state"], "stopped", "#{id}: its session isn't shown as stopped while its item says working: {s}");
    }
    d.comes_back();
    d.minutes(6);
    for id in &there {
        let s = d.w.snapshot().session(&d.holder(id)).clone();
        assert_ne!(s["state"], "stopped", "#{id}: back, at work as it was: {s}");
    }
}

#[test]
fn a_session_on_box_away_over_a_restart_isnt_shown_as_stopped() {
    away_over_a_restart(At::Sessions);
}

#[test]
fn the_same_with_the_lead_on_box_too() {
    away_over_a_restart(At::Both);
}
