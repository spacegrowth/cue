//! A report-only loop stopped by its time or spend limit still reports (#1013, docs/loops-getting-value.md §8.1;
//! hub/loops/loop_report.rs `loop_report_stopped`): the FOUND lines its cut-off turn wrote go to the Desk lead,
//! marked stopped early and naming the run, and with none it says it stopped before finding anything.

use super::super::desk::{holder, new_lead};
use super::loops_more::{now, repo, start};
use crate::db::Run;
use crate::hosted::HostedEvent;
use crate::testing::{Transcript, World};

pub(super) fn sent_to(w: &World, sid: &str) -> Vec<String> {
    w.hosted.sent().into_iter().filter(|(s, _)| s == sid).map(|(_, t)| t).collect()
}

/// A Desk with its lead, and a report-only loop of that Desk's project started in a folder of its own (changed by
/// `f`): (the lead's sid, the run).
pub(super) fn report_run(w: &World, f: impl FnOnce(&mut crate::db::Loop)) -> (String, Run) {
    let (_, project) = holder(w);
    let lead = new_lead(w, &project);
    let dir = repo(w, "sweep", "feature");
    let run = start(w, &dir, |l| {
        l.project = project.clone();
        l.goal = "Sweep the app for broken screens".into();
        l.check_cmd = String::new();
        l.max_rounds = 1;
        l.more.report = true;
        f(l);
    });
    (lead, run)
}

#[test]
fn a_report_loop_cut_off_by_its_time_limit_tells_the_desk_lead_what_it_found_so_far() {
    let w = World::new();
    let (lead, run) = report_run(&w, |l| l.more.time_min = 10);
    // Mid-turn it has written two FOUND lines (one twice) to its transcript; its turn hasn't ended.
    let log = w.hub().session_origin(&run.session_id).unwrap().transcript_path;
    Transcript::at(&log).assistant("Opened the Board.\nFOUND: the Board's filter button does nothing").assistant("FOUND: Read crashes on an empty file\n- **FOUND:** the Board's filter button does nothing");
    let before = sent_to(&w, &lead).len();
    w.clock().advance(11 * 60_000);
    w.hub().loops_tick();
    w.settle();
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.stop.as_str()), ("stopped", "time"), "{r:?}");
    assert_eq!(r.rounds[0].found, ["the Board's filter button does nothing", "Read crashes on an empty file"]);
    assert_eq!(r.why, "Ran 10 minutes, its time limit. Told the Desk lead what it found by then: 2 problems.");
    let told = sent_to(&w, &lead);
    assert_eq!(told.len(), before + 1, "{told:?}");
    let m = told.last().unwrap();
    assert!(m.contains(&format!("[From loop Sweep the app for broken screens, run {}]", run.id)), "{m}");
    assert!(m.contains("It stopped early at its time limit (Ran 10 minutes, its time limit)."), "{m}");
    assert!(m.contains("not a full pass") && m.contains("- the Board's filter button does nothing\n- Read crashes on an empty file"), "{m}");
    // Once: the cut-off turn's end, coming after, tells it nothing more.
    w.hosted_says(&run.session_id, HostedEvent::TurnEnded { text: "FOUND: late".into(), failed: false, cost_usd: 0.1, unprompted: false });
    w.settle();
    assert_eq!(sent_to(&w, &lead).len(), before + 1);
}

#[test]
fn a_report_loop_stopped_before_any_found_line_says_so_and_one_over_its_spend_sends_its_last_turns_lines() {
    // Its time ran out with nothing written: the lead hears it stopped before finding anything, not "all fine".
    let w = World::new();
    let (lead, run) = report_run(&w, |l| l.more.time_min = 10);
    w.clock().advance(11 * 60_000);
    w.hub().loops_tick();
    w.settle();
    let r = now(&run.id);
    assert_eq!(r.why, "Ran 10 minutes, its time limit. Told the Desk lead it stopped before finding anything.");
    let m = sent_to(&w, &lead).last().unwrap().clone();
    assert!(m.contains(&format!("run {}]", run.id)) && m.contains("It stopped early at its time limit") && m.contains("It hadn't written a FOUND line by then, so nothing it was asked to test is known to pass or fail."), "{m}");
    // No list of findings (the Desk's own block over a lead's message has its lines; the loop's words follow it).
    assert!(!crate::desk::without_block(&m).contains("\n- "), "{m}");

    // Its turn ends over its spend: the FOUND lines of that turn go, marked as stopped at its spend limit. (A World at
    // a time: the first is let go before the next.)
    drop(w);
    let w = World::new();
    let (lead, run) = report_run(&w, |l| l.more.spend_usd = 1.0);
    w.hosted_says(&run.session_id, HostedEvent::TurnEnded { text: "Ran the suite.\nFOUND: login 500s on submit".into(), failed: false, cost_usd: 1.5, unprompted: false });
    w.settle();
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.stop.as_str()), ("stopped", "spend"), "{r:?}");
    assert_eq!(r.why, "It used its $1 before the check passed. Told the Desk lead what it found by then: 1 problem.");
    let m = sent_to(&w, &lead).last().unwrap().clone();
    assert!(m.contains("It stopped early at its spend limit") && m.contains("- login 500s on submit"), "{m}");
}
