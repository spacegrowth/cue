//! A report loop's log watcher (#1407, hub/loops/loop_watch.rs): at the run's end Cue reads the log it names since
//! the last run, and the Desk lead gets one problem per rule with a count and the first and last time; the next run
//! of the same loop flags only lines the log added since.

use super::loops_more::{now, takes};
use super::report_stopped::{report_run, sent_to};
use crate::hosted::HostedEvent;
use crate::ipc::start_loop;
use crate::testing::World;

const DAY1: &str = "2026-12-05 09:01:12.100 a1 total=92ms taken=+62ms\n2026-12-05 18:06:40.500 a2 total=41210ms taken=never\n2026-12-05 18:30:00.000 a3 total=12000ms taken=never\n2026-12-05 19:00:00.000 a4 total=300ms taken=+1ms\n";

#[test]
fn a_watched_logs_lines_reach_the_desk_lead_grouped_by_rule_and_the_next_run_flags_only_new_ones() {
    let w = World::new();
    let log = w.home().join("sends.log");
    std::fs::write(&log, DAY1).unwrap();
    let (lead, run) = report_run(&w, |l| {
        l.more.watch_log = log.display().to_string();
        l.more.watch_rules = "slow-send: total=(\\d+)ms > 10000\nnever-taken: taken=never".into();
    });
    // Its lead's round 1 says Cue reads that log itself.
    let first = w.hosted.sent().into_iter().find(|(s, _)| *s == run.session_id).unwrap().1;
    assert!(first.contains(&format!("Cue also reads the log {} itself", log.display())), "{first}");
    w.hosted_says(&run.session_id, HostedEvent::TurnEnded { text: "Looked around; nothing else.".into(), failed: false, cost_usd: 0.1, unprompted: false });
    w.settle();
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.why.as_str()), ("reported", "Told the Desk lead: 2 problems."), "{r:?}");
    let m = sent_to(&w, &lead).last().unwrap().clone();
    assert!(m.contains("- Log rule slow-send matched 2 lines over 10000 (medium)\n") && m.contains("first: 2026-12-05 18:06:40 · last: 2026-12-05 18:30:00 · highest: 41210"), "{m}");
    assert!(m.contains("- Log rule never-taken matched 2 lines (medium)\n"), "{m}");
    let l = crate::db::loops().into_iter().find(|l| l.id == run.loop_id).unwrap();
    assert_eq!(l.more.watch_at as usize, DAY1.len());

    // The next morning's run: only the line added since is flagged.
    std::fs::write(&log, format!("{DAY1}2026-12-06 07:00:00.000 a5 total=20ms taken=never\n")).unwrap();
    let told = sent_to(&w, &lead).len();
    let again = start_loop(w.hub(), &run.loop_id, &run.cwd).unwrap();
    takes(&w, &again.session_id);
    w.hosted_says(&again.session_id, HostedEvent::TurnEnded { text: "Done.".into(), failed: false, cost_usd: 0.1, unprompted: false });
    w.settle();
    let m = sent_to(&w, &lead);
    assert_eq!(m.len(), told + 1);
    let m = m.last().unwrap();
    assert!(m.contains("It found 1 problem") && m.contains("- Log rule never-taken matched 1 line (medium)\n  where:") && m.contains("first: 2026-12-06 07:00:00") && !m.contains("slow-send"), "{m}");

    // A third run with nothing new: nothing failed, the Desk lead isn't told.
    let third = start_loop(w.hub(), &run.loop_id, &run.cwd).unwrap();
    takes(&w, &third.session_id);
    w.hosted_says(&third.session_id, HostedEvent::TurnEnded { text: "Done.".into(), failed: false, cost_usd: 0.1, unprompted: false });
    w.settle();
    assert_eq!(now(&third.id).why, "Nothing failed.");
    assert_eq!(sent_to(&w, &lead).len(), told + 1);
}
