//! A loop's decisions (hub/loops/loop_decisions.rs): the lead's and its teammates' `DECISION:` lines kept on the run, a
//! change waiting for the round's boundary (never cutting into a turn), a fix round for one that ended, none for a
//! committed one, and the reviewer's risky flag. Then once per trigger: one reviewer per round, one fix round per
//! click, one scheduled run per due time; and Edit refused while a run is under way.

use crate::db::{self, Loop, Mate, Run, Schedule};
use crate::hosted::HostedEvent;
use crate::hub::loops::loop_review::stand;
use crate::ipc::{save_checked, start_loop};
use crate::testing::{Transcript, World};
use serde_json::json;
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

/// Passes once `fixed` exists.
const CHECK: &str = "if test -f fixed; then echo 'test result: ok. 3 passed; 0 failed'; else echo 'test app::works ... FAILED'; echo 'test result: FAILED. 2 passed; 1 failed'; exit 1; fi";
const CLEAN: &str = r#"{"findings":[],"premise_ok":true,"premise":"It does what was meant."}"#;
const UTC: &str = "You decided store dates as UTC in round 1; the user wants local time instead. Redo what depended on it (files: src/date.rs), then continue.";

fn git(dir: &str, args: &[&str]) {
    let out = Command::new("git").args(args).current_dir(dir).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn repo(w: &World) -> String {
    let dir = w.home().join("proj");
    std::fs::create_dir_all(&dir).unwrap();
    let d = dir.to_string_lossy().to_string();
    for args in [vec!["init", "-q", "-b", "feature"], vec!["config", "user.email", "t@t"], vec!["config", "user.name", "t"]] {
        git(&d, &args);
    }
    std::fs::write(dir.join("app.txt"), "broken\n").unwrap();
    git(&d, &["add", "."]);
    git(&d, &["commit", "-qm", "first"]);
    d
}

fn new_loop(dir: &str, f: impl FnOnce(&mut Loop)) -> Loop {
    let mut l = Loop { project: "proj".into(), goal: "Make the tests pass".into(), check_cmd: CHECK.into(), max_rounds: 3, on_green: "wait".into(), ..Default::default() };
    l.more.cwd = dir.to_string();
    f(&mut l);
    db::save_loop(&l).unwrap()
}

fn start(w: &World, dir: &str, f: impl FnOnce(&mut Loop)) -> Run {
    stand::reset();
    let l = new_loop(dir, f);
    let run = start_loop(w.hub(), &l.id, dir).unwrap();
    takes(w, &run.session_id);
    run
}

fn takes(w: &World, sid: &str) {
    let text = w.hosted.sent().into_iter().rev().find(|(s, _)| s == sid).unwrap().1;
    w.hosted_says(sid, HostedEvent::Taken { text: text.clone() });
    let log = w.hub().session_origin(sid).unwrap().transcript_path;
    if !std::path::Path::new(&log).is_file() {
        Transcript::at(&log).prompt(&text);
    }
}

fn turn_ends(w: &World, sid: &str) {
    w.hosted_says(sid, HostedEvent::TurnEnded { text: "Done.".into(), failed: false, cost_usd: 0.1, unprompted: false });
    w.settle();
}

fn says(w: &World, sid: &str, text: &str, agent: Option<&str>) {
    w.hosted_says(sid, HostedEvent::Said { text: text.into(), agent: agent.map(String::from) });
}

/// The lead writes down its call on the dates.
fn decides_utc(w: &World, run: &Run, dir: &str) {
    says(w, &run.session_id, &format!("Looked at it.\nDECISION: store dates as UTC | why: the API sends UTC | files: {dir}/src/date.rs"), None);
}

fn now(id: &str) -> Run {
    db::run(id).unwrap()
}

fn sent(w: &World) -> usize {
    w.hosted.sent().len()
}

fn last_sent(w: &World) -> String {
    w.hosted.sent().last().unwrap().1.clone()
}

/// A reviewer that answers clean and counts how often it was asked (after waiting `ms`, real time).
fn counting_reviewer(ms: u64) -> Arc<AtomicU32> {
    let n = Arc::new(AtomicU32::new(0));
    let c = n.clone();
    stand::stand_in(move |_, _| {
        c.fetch_add(1, Ordering::SeqCst);
        std::thread::sleep(std::time::Duration::from_millis(ms));
        stand::says(CLEAN, 0.1)
    });
    n
}

#[test]
fn the_leads_and_a_teammates_decisions_are_kept_on_the_run_once_each() {
    let w = World::new();
    let dir = repo(&w);
    let run = start(&w, &dir, |l| l.more.mates = vec![Mate { name: "alpha".into(), what: "names".into(), files: vec!["src/**".into()] }]);
    let first = w.hosted.sent()[0].1.clone();
    assert!(first.contains("DECISION: what you chose | why: a short reason | kind: reversible or one-way, and why in a few words | files: the files it affects") && first.contains("DECISION (its name)"), "{first}");
    // A teammate: started by the lead, saying its own call under its Agent call; the lead repeats it.
    w.hosted_says(&run.session_id, HostedEvent::ToolCall { id: "c1".into(), name: "Agent".into(), input: json!({ "name": "alpha", "prompt": "go", "run_in_background": true }), agent: None });
    decides_utc(&w, &run, &dir);
    says(&w, &run.session_id, "- **DECISION: name it slugify | why: matches the old helper**", Some("c1"));
    says(&w, &run.session_id, "DECISION (alpha): Name it `slugify`. | why: matches the old helper", None);
    w.hosted_says(&run.session_id, HostedEvent::Task { what: "task_started".into(), detail: json!({ "task_type": "local_agent", "tool_use_id": "c1", "task_id": "a1" }) });
    w.hosted_says(&run.session_id, HostedEvent::Task { what: "task_notification".into(), detail: json!({ "task_id": "a1", "status": "completed", "summary": "Done." }) });
    let d = now(&run.id).decisions;
    assert_eq!(d.len(), 2, "the repeat isn't a second decision: {d:?}");
    assert_eq!((d[0].id.as_str(), d[0].text.as_str(), d[0].why.as_str(), d[0].by.as_str()), ("d1", "store dates as UTC", "the API sends UTC", ""));
    assert_eq!((d[0].files.clone(), d[0].round, d[0].of, d[0].status.as_str()), (vec!["src/date.rs".to_string()], 1, 3, "open"));
    assert_eq!((d[1].text.as_str(), d[1].by.as_str()), ("name it slugify", "alpha"));
    // The runner's own saves (a red round, round 2) keep them; one made in round 2 says so.
    turn_ends(&w, &run.session_id);
    assert_eq!(now(&run.id).round, 2);
    says(&w, &run.session_id, "DECISION: keep the old date column | why: a migration is out of scope", None);
    let d = now(&run.id).decisions;
    assert_eq!((d.len(), d[2].round), (3, 2));
    // Keep: a note for you, toggled.
    assert_eq!(w.hub().loop_decide(&run.id, "d2", "keep", "").unwrap(), "Kept");
    assert_eq!(now(&run.id).decisions[1].status, "kept");
}

#[test]
fn a_change_on_a_running_loop_waits_for_the_rounds_boundary_and_goes_with_the_next_round() {
    let w = World::new();
    let dir = repo(&w);
    let run = start(&w, &dir, |_| {});
    decides_utc(&w, &run, &dir);
    says(&w, &run.session_id, "DECISION: use chrono | why: already a dependency", None);
    let before = sent(&w);
    assert_eq!(w.hub().loop_decide(&run.id, "d1", "change", "local time").unwrap(), "Will apply next round");
    // A second change while the first waits: both go with that one round.
    assert_eq!(w.hub().loop_decide(&run.id, "d2", "change", "use time").unwrap(), "Will apply next round");
    assert_eq!(sent(&w), before, "nothing cuts into the turn under way");
    let d = now(&run.id).decisions;
    assert_eq!((d[0].status.as_str(), d[0].change.as_str(), d[0].applied_round), ("changed", "local time", 0));
    // The turn ends red: round 2's message carries both changes.
    turn_ends(&w, &run.session_id);
    assert_eq!(sent(&w), before + 1, "one round, not one per change");
    let msg = last_sent(&w);
    assert!(msg.starts_with("Round 2 of 3:") && msg.contains(UTC) && msg.contains("You decided use chrono in round 1; the user wants use time instead."), "{msg}");
    let r = now(&run.id);
    assert_eq!((r.decisions[0].applied_round, r.decisions[1].applied_round), (2, 2));
    assert!(r.rounds[1].notes.contains(UTC), "the round shows what went with it");
    // Sent: the same change again is no new round.
    assert_eq!(w.hub().loop_decide(&run.id, "d1", "change", "local time").unwrap(), "Already sent");
    assert_eq!(sent(&w), before + 1);
}

#[test]
fn a_change_waiting_when_the_check_passes_is_a_round_of_its_own_within_its_budget() {
    let w = World::new();
    let dir = repo(&w);
    let run = start(&w, &dir, |l| l.max_rounds = 2);
    let asked = counting_reviewer(0);
    decides_utc(&w, &run, &dir);
    w.hub().loop_decide(&run.id, "d1", "change", "local time").unwrap();
    std::fs::write(format!("{dir}/fixed"), "").unwrap();
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.round, r.max_rounds, r.step.as_str()), ("working", 2, 2, "redoing a decision you changed"));
    assert_eq!(asked.load(Ordering::SeqCst), 0, "no review of work about to be redone");
    assert!(last_sent(&w).starts_with("Round 2 of 2: `") && last_sent(&w).contains(UTC));
    takes(&w, &run.session_id);
    turn_ends(&w, &run.session_id);
    assert_eq!((now(&run.id).status.as_str(), asked.load(Ordering::SeqCst)), ("green", 1));

    // Out of rounds with a change waiting: it stops, and One more round sends it.
    drop(w);
    let w = World::new();
    let dir = repo(&w);
    let run = start(&w, &dir, |l| l.max_rounds = 1);
    decides_utc(&w, &run, &dir);
    w.hub().loop_decide(&run.id, "d1", "change", "local time").unwrap();
    std::fs::write(format!("{dir}/fixed"), "").unwrap();
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.stop.as_str(), r.why.as_str()), ("stopped", "rounds", "Used its 1 round; your change to a decision waits for one more round."));
    w.hub().loop_act(&run.id, "more", "").unwrap();
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.round), ("working", 2));
    assert!(last_sent(&w).contains(UTC), "{}", last_sent(&w));
}

#[test]
fn a_change_after_the_loop_ended_starts_a_fix_round_and_a_committed_loop_starts_none() {
    let w = World::new();
    let dir = repo(&w);
    let run = start(&w, &dir, |_| {});
    decides_utc(&w, &run, &dir);
    std::fs::write(format!("{dir}/fixed"), "").unwrap();
    turn_ends(&w, &run.session_id);
    assert_eq!(now(&run.id).status, "green");
    let before = sent(&w);
    assert_eq!(w.hub().loop_decide(&run.id, "d1", "change", "local time").unwrap(), "Sent: a round to redo it");
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.round, sent(&w)), ("working", 2, before + 1));
    assert!(last_sent(&w).starts_with("Round 2 of 3, with these notes from me:") && last_sent(&w).contains(UTC));
    // The second click of a double click: no second round.
    assert_eq!(w.hub().loop_decide(&run.id, "d1", "change", "local time").unwrap(), "Already sent");
    assert_eq!((now(&run.id).round, sent(&w)), (2, before + 1));

    // Committed: history isn't rewritten, and no round starts.
    let mut done = now(&run.id);
    done.status = "committed".into();
    done.commit = "abc1234".into();
    db::save_run(&done).unwrap();
    says(&w, &run.session_id, "DECISION: this one comes after", None);
    let before = sent(&w);
    let said = w.hub().loop_decide(&run.id, "d1", "change", "naive dates").unwrap();
    assert!(said.contains("New loop from this"), "{said}");
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.round, sent(&w)), ("committed", 2, before));
    assert_eq!(r.decisions.len(), 1, "a closed run takes no new decisions");
}

/// How many messages the lead was sent that carry `text`.
fn sent_with(w: &World, text: &str) -> usize {
    w.hosted.sent().iter().filter(|(_, t)| t.contains(text)).count()
}

#[test]
fn a_change_whose_round_fails_to_send_waits_again_and_goes_with_the_next_round() {
    let w = World::new();
    let dir = repo(&w);
    let run = start(&w, &dir, |_| {});
    decides_utc(&w, &run, &dir);
    w.hub().loop_decide(&run.id, "d1", "change", "local time").unwrap();
    // Its Claude is gone and can't be started again: round 2 (red, carrying the change) can't be sent.
    w.hosted.exits(&run.session_id);
    w.hosted.refuse("claude: not found");
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.stop.as_str(), r.round), ("stopped", "error", 2));
    assert_eq!((r.decisions[0].status.as_str(), r.decisions[0].applied_round), ("changed", 0), "it waits again, not \"sent with round 2\"");
    assert!(!r.rounds[1].notes.contains(UTC), "the round's notes say only what reached the lead");
    assert_eq!(sent_with(&w, UTC), 0);
    // Claude starts again: One more round carries the change, once.
    w.hosted.accept();
    w.hub().loop_act(&run.id, "more", "").unwrap();
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.round, r.decisions[0].applied_round), ("working", 3, 3));
    assert!(r.rounds[2].notes.contains(UTC));
    assert_eq!(sent_with(&w, UTC), 1);
}

#[test]
fn a_change_taken_for_a_round_cue_never_sent_waits_again_after_a_restart_and_is_sent_once() {
    let mut w = World::new();
    let dir = repo(&w);
    let run = start(&w, &dir, |_| {});
    decides_utc(&w, &run, &dir);
    w.hub().loop_decide(&run.id, "d1", "change", "local time").unwrap();
    // Cue ended after taking the change for round 2 and keeping that round, before sending it.
    db::update_run(&run.id, |r| {
        r.decisions[0].applied_round = 2;
        r.round = 2;
        r.rounds.push(crate::db::Round { n: 2, started_ms: r.created_ms, ..Default::default() });
    })
    .unwrap();
    w.relaunch();
    w.hub().loops_carry_on();
    w.settle();
    let r = now(&run.id);
    assert_eq!(r.decisions[0].applied_round, 0, "it never reached the lead: it waits again");
    assert_eq!(sent_with(&w, UTC), 0);
    // Its next round carries it, once; a second launch leaves a sent change alone.
    takes(&w, &run.session_id);
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!((r.round, r.decisions[0].applied_round, sent_with(&w, UTC)), (3, 3, 1));
    w.relaunch();
    w.hub().loops_carry_on();
    w.settle();
    assert_eq!(now(&run.id).decisions[0].applied_round, 3);
    assert_eq!(sent_with(&w, UTC), 1);
}

#[test]
fn the_reviewer_sees_the_decisions_and_its_risky_flag_is_kept_on_one() {
    let w = World::new();
    let dir = repo(&w);
    let run = start(&w, &dir, |_| {});
    let prompt = Arc::new(std::sync::Mutex::new(String::new()));
    let p = prompt.clone();
    stand::stand_in(move |_, text| {
        *p.lock().unwrap() = text.to_string();
        stand::says(r#"{"findings":[],"premise_ok":true,"premise":"ok","risky":[{"decision":"d1","why":"the UI shows local time"}]}"#, 0.1)
    });
    decides_utc(&w, &run, &dir);
    std::fs::write(format!("{dir}/fixed"), "").unwrap();
    turn_ends(&w, &run.session_id);
    assert!(prompt.lock().unwrap().contains("d1: store dates as UTC (why: the API sends UTC)"));
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.decisions[0].risky.as_str()), ("green", "the UI shows local time"));
}

#[test]
fn one_reviewer_per_round_when_triggered_twice_and_after_a_restart_mid_review() {
    let mut w = World::new();
    let dir = repo(&w);
    let run = start(&w, &dir, |_| {});
    std::fs::write(format!("{dir}/fixed"), "").unwrap();
    let mut r = now(&run.id);
    r.status = "reviewing".into();
    db::save_run(&r).unwrap();
    // Two triggers at once (Retry review clicked twice, say): one reviewer.
    let asked = counting_reviewer(300);
    let (a, b) = (w.hub().clone(), w.hub().clone());
    let (ida, idb) = (run.id.clone(), run.id.clone());
    let t1 = std::thread::spawn(move || a.loop_review(&ida));
    let t2 = std::thread::spawn(move || b.loop_review(&idb));
    t1.join().unwrap();
    t2.join().unwrap();
    assert_eq!((asked.load(Ordering::SeqCst), now(&run.id).status.as_str()), (1, "green"));
    // Cue quit mid-review: the next launch reviews that round once, however often it's set off.
    let mut r = now(&run.id);
    r.status = "reviewing".into();
    r.ended_ms = None;
    db::save_run(&r).unwrap();
    w.relaunch();
    let asked = counting_reviewer(0);
    w.hub().loops_carry_on();
    w.hub().loops_carry_on();
    w.settle();
    w.hub().loop_review(&run.id);
    assert_eq!((asked.load(Ordering::SeqCst), now(&run.id).status.as_str()), (1, "green"));
}

#[test]
fn one_fix_round_per_click_of_send_fixes() {
    let w = World::new();
    let dir = repo(&w);
    let run = start(&w, &dir, |l| l.reviewer_model = Some("off".into()));
    std::fs::write(format!("{dir}/fixed"), "").unwrap();
    turn_ends(&w, &run.session_id);
    assert_eq!(now(&run.id).status, "green");
    let before = sent(&w);
    // A double click: both at once, then the second again once the first is done.
    let (a, b) = (w.hub().clone(), w.hub().clone());
    let (ida, idb) = (run.id.clone(), run.id.clone());
    let t1 = std::thread::spawn(move || a.loop_act(&ida, "fixes", "name it better"));
    let t2 = std::thread::spawn(move || b.loop_act(&idb, "fixes", "name it better"));
    let said = [t1.join().unwrap().unwrap(), t2.join().unwrap().unwrap()];
    assert!(said.contains(&"Sent: another round".to_string()), "{said:?}");
    assert_eq!(w.hub().loop_act(&run.id, "fixes", "name it better").unwrap(), "Already sent: it's working on those");
    let r = now(&run.id);
    assert_eq!((r.round, r.rounds.len(), sent(&w)), (2, 2, before + 1));
}

#[test]
fn one_scheduled_run_per_due_time_however_often_the_tick_fires_or_cue_restarts() {
    let mut w = World::new();
    let dir = repo(&w);
    let l = new_loop(&dir, |l| l.more.schedule = Some(Schedule { every: "daily".into(), at_min: 9 * 60, ..Default::default() }));
    let of = |l: &Loop| db::runs().into_iter().filter(|r| r.loop_id == l.id).collect::<Vec<_>>();
    w.clock().advance(25 * 3_600_000);
    // The tick twice, and two passes at once (the tick meeting Cue's launch).
    let t = crate::clock::now_ms();
    let (a, b) = (w.hub().clone(), w.hub().clone());
    let t1 = std::thread::spawn(move || a.loops_schedule(t));
    let t2 = std::thread::spawn(move || b.loops_schedule(t));
    t1.join().unwrap();
    t2.join().unwrap();
    w.hub().loops_tick();
    w.hub().loops_tick();
    w.settle();
    let runs = of(&l);
    assert_eq!((runs.len(), w.hosted.launched().len()), (1, 1));
    // Stopped and set aside, then Cue restarts within the same due time: no second run for it.
    w.hub().loop_act(&runs[0].id, "stop", "").unwrap();
    w.hub().loop_act(&runs[0].id, "aside", "").unwrap();
    w.relaunch();
    w.hub().loops_carry_on();
    w.hub().loops_tick();
    w.settle();
    assert_eq!(of(&l).len(), 1);
}

#[test]
fn editing_a_running_or_paused_loop_is_refused() {
    let w = World::new();
    let dir = repo(&w);
    let run = start(&w, &dir, |_| {});
    let mut l = db::loops().into_iter().find(|l| l.id == run.loop_id).unwrap();
    // As the form sends it: with its "done when" (required on Save).
    l.more.done_when = "The suite passes".into();
    let edit = || save_checked(Loop { goal: "Something else".into(), ..l.clone() });
    assert!(edit().unwrap_err().contains("running"));
    w.hub().loop_act(&run.id, "pause", "").unwrap();
    assert!(edit().is_err(), "paused is still under way");
    w.hub().loop_act(&run.id, "stop", "").unwrap();
    w.hub().loop_act(&run.id, "aside", "").unwrap();
    assert_eq!(edit().unwrap().goal, "Something else");
}
