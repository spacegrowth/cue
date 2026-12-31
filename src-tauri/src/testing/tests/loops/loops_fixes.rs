//! Five things Loops got wrong, each fixed (hub/loops/runner.rs, loop_spend.rs, loop_sched.rs): Pause stops the lead's turn
//! now; spend is watched while a turn runs; a plain question at a turn's end waits for you; a turn you started isn't a
//! round's end; and a result waiting for review doesn't hold back the next scheduled run.

use super::loops_more::{daily, last_sent, now, repo, runs_of, start, takes, turn_ends};
use crate::db;
use crate::hosted::HostedEvent;
use crate::testing::{Transcript, World};
use serde_json::json;

/// The lead's turn ends saying `text`.
fn turn_ends_saying(w: &World, sid: &str, text: &str) {
    w.hosted_says(sid, HostedEvent::TurnEnded { text: text.into(), failed: false, cost_usd: 0.1, unprompted: false });
    w.settle();
}

/// One reply of the lead's, mid-turn, in its transcript: `output` tokens on claude-opus-5-5 ($20 a million).
fn replies(w: &World, sid: &str, id: &str, output: u64) {
    let log = w.hub().session_origin(sid).unwrap().transcript_path;
    Transcript::at(&log).entry(json!({"type": "assistant", "message": {"id": id, "model": "claude-opus-5-5", "content": [{"type": "text", "text": "Working."}], "usage": {"input_tokens": 0, "output_tokens": output}}}));
}

#[test]
fn pause_stops_the_leads_turn_now_and_resume_carries_on_the_same_round() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |_| {});
    let sid = run.session_id.clone();
    w.hub().loop_act(&run.id, "pause", "").unwrap();
    assert!(w.hosted.interrupted().contains(&sid), "Pause stops its turn where it is");
    assert_eq!(now(&run.id).status, "paused");
    // The stopped turn's end is no round's end.
    w.hosted_says(&sid, HostedEvent::TurnEnded { text: "Stopped.".into(), failed: false, cost_usd: 0.3, unprompted: false });
    w.settle();
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.round, r.rounds[0].pass), ("paused", 1, None));
    assert!((r.spent_usd - 0.3).abs() < 1e-9, "the stopped turn's cost still counts: {}", r.spent_usd);
}

#[test]
fn resume_before_the_stopped_turn_ends_waits_for_that_end_then_carries_on_unchecked() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |_| {});
    let sid = run.session_id.clone();
    w.hub().loop_act(&run.id, "pause", "").unwrap();
    let sent = w.hosted.sent().len();
    // Resume at once: the turn Pause stopped hasn't ended yet.
    assert_eq!(w.hub().loop_act(&run.id, "resume", "").unwrap(), "Resumes once its lead's turn ends");
    assert_eq!(now(&run.id).status, "paused");
    assert_eq!(w.hosted.sent().len(), sent, "nothing sent over the turn still ending");
    // Its end comes: no round's end, no check; it carries on with the same round.
    w.hosted_says(&sid, HostedEvent::TurnEnded { text: "Stopped.".into(), failed: false, cost_usd: 0.2, unprompted: false });
    w.settle();
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.round, r.rounds[0].pass), ("working", 1, None), "{}", r.why);
    assert!(last_sent(&w).starts_with("Carry on with round 1 of 3"), "{}", last_sent(&w));
    takes(&w, &sid);
    turn_ends(&w, &sid);
    assert_eq!(now(&run.id).round, 2, "its own next turn's end is the round's");
}

#[test]
fn resume_while_your_own_turn_runs_waits_for_its_end_and_runs_no_check() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |_| {});
    let sid = run.session_id.clone();
    w.hosted_says(&sid, HostedEvent::Taken { text: "Look at app.txt first, please.".into() });
    w.settle();
    assert_eq!(now(&run.id).status, "paused");
    assert_eq!(w.hub().loop_act(&run.id, "resume", "").unwrap(), "Resumes once its lead's turn ends");
    assert_eq!(now(&run.id).status, "paused", "your turn is still yours");
    turn_ends(&w, &sid);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.round, r.rounds[0].pass), ("working", 1, None), "{}", r.why);
    assert!(last_sent(&w).starts_with("Carry on with round 1 of 3"), "{}", last_sent(&w));
}

#[test]
fn resume_whose_turn_ends_between_its_look_and_its_mark_carries_on_at_once() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |_| {});
    let sid = run.session_id.clone();
    w.hosted_says(&sid, HostedEvent::Taken { text: "Look at app.txt first, please.".into() });
    w.settle();
    assert_eq!(now(&run.id).status, "paused");
    // Resume sees your turn running; that turn ends just before Resume marks its wait.
    let (hub, origin) = (w.hub().clone(), w.hub().hosted_origin(&sid).unwrap());
    crate::hub::loops::BEFORE_RESUME_MARK.with(|h| {
        *h.borrow_mut() = Some(Box::new(move || {
            hub.on_hosted(&origin, 0.0, HostedEvent::TurnEnded { text: "Looked.".into(), failed: false, cost_usd: 0.1, unprompted: false });
        }));
    });
    assert_eq!(w.hub().loop_act(&run.id, "resume", "").unwrap(), "Resumed");
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.round, r.rounds[0].pass), ("working", 1, None), "{}", r.why);
    assert!(last_sent(&w).starts_with("Carry on with round 1 of 3"), "{}", last_sent(&w));
}

#[test]
fn resume_with_a_turn_marked_out_on_an_idle_lead_carries_on_at_once() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |_| {});
    let sid = run.session_id.clone();
    // Its round's turn ends; it's paused with its lead idle.
    turn_ends(&w, &sid);
    assert_eq!(w.hub().loop_act(&run.id, "pause", "").unwrap(), "Paused: its lead stopped where it was. Resume carries on");
    let sent = w.hosted.sent().len();
    // A mark left over with no turn under way (its end came before the mark, the stop never took, its lead exited).
    crate::hub::loops::turn_out(&sid);
    assert_eq!(w.hub().loop_act(&run.id, "resume", "").unwrap(), "Resumed");
    assert_eq!(now(&run.id).status, "working");
    assert_eq!(w.hosted.sent().len(), sent + 1, "told to carry on");
}

#[test]
fn a_turn_too_short_for_the_tick_still_warns_at_80_percent_once() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| l.more.spend_usd = 0.12);
    // Its turn ends having used $0.10 of $0.12, before any tick saw it.
    turn_ends_saying(&w, &run.session_id, "Done with round 1.");
    assert!(now(&run.id).spend_warned, "marked once at 80%");
    assert!(w.notes.shown().is_empty(), "a loop's news posts nothing on the Mac (#1436): {:?}", w.notes.shown());
}

#[test]
fn discard_is_refused_only_while_a_later_run_has_changed_one_of_its_files() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let edit = |sid: &str, id: &str, file: &str| {
        w.hosted_says(sid, HostedEvent::ToolCall { id: id.into(), name: "Edit".into(), input: json!({ "file_path": format!("{dir}/{file}"), "old_string": "broken", "new_string": "fixed" }), agent: None });
    };
    let first = start(&w, &dir, |_| {});
    edit(&first.session_id, "e1", "app.txt");
    std::fs::write(format!("{dir}/app.txt"), "first's\n").unwrap();
    w.hub().loop_act(&first.id, "stop", "").unwrap();
    w.clock().advance(60_000);
    let later = start(&w, &dir, |_| {});
    // The later run at work there, in a file of its own: putting the first's back takes nothing of its.
    edit(&later.session_id, "e2", "notes.txt");
    std::fs::write(format!("{dir}/notes.txt"), "later's\n").unwrap();
    assert!(db::runs().iter().any(|r| r.id == later.id && r.live()));
    // Once it changes the first's file too, discarding the first would undo its work.
    edit(&later.session_id, "e3", "app.txt");
    let err = w.hub().loop_act(&first.id, "discard", "").unwrap_err();
    assert!(err.contains("a later run changed this folder"), "{err}");
    // Ended without keeping that change: nothing of its in the first's files, so the first can go.
    db::update_run(&later.id, |r| {
        r.status = "aside".into();
        r.own.retain(|f| f != "app.txt");
    });
    let said = w.hub().loop_act(&first.id, "discard", "").unwrap();
    assert_eq!(now(&first.id).status, "discarded");
    assert!(said.contains("Left as they are, changed by another session: notes.txt"), "{said}");
    assert_eq!(std::fs::read_to_string(format!("{dir}/app.txt")).unwrap(), "broken\n");
    assert_eq!(std::fs::read_to_string(format!("{dir}/notes.txt")).unwrap(), "later's\n", "the later run's work stays");
}

#[test]
fn spend_is_watched_while_a_turn_runs_warned_at_80_percent_and_stopped_past_its_limit() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| l.more.spend_usd = 5.0);
    let sid = run.session_id.clone();
    replies(&w, &sid, "m1", 210_000); // $4.20
    w.clock().advance(10_000);
    w.hub().loops_tick();
    w.settle();
    let r = now(&run.id);
    assert_eq!(r.status, "working", "under its limit it carries on");
    assert!(r.spend_warned, "marked at 80%");
    assert!(w.notes.shown().is_empty(), "a loop's news posts nothing on the Mac (#1436): {:?}", w.notes.shown());
    assert!(!w.hosted.interrupted().contains(&sid));
    replies(&w, &sid, "m2", 50_000); // $5.20 in all
    w.clock().advance(10_000);
    w.hub().loops_tick();
    w.settle();
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.stop.as_str()), ("stopped", "spend"), "{}", r.why);
    assert!(w.hosted.interrupted().contains(&sid), "its turn is stopped");
    assert!(r.why.contains("$5"), "{}", r.why);
}

#[test]
fn a_plain_question_at_the_end_of_its_turn_waits_for_you_and_your_answer_carries_on_the_round() {
    let w = World::new();
    crate::config::set("notify.needs_sound", serde_json::json!(true)).unwrap();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |_| {});
    let sent = w.hosted.sent().len();
    turn_ends_saying(&w, &run.session_id, "I found two configs.\n\n**Which one should I use, `a.toml` or `b.toml`?**");
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.stop.as_str(), r.round), ("stopped", "ask", 1));
    assert_eq!(w.notes.rang(), [[format!("loop:{}", run.id)]], "the needs-you sound, once (#2010)");
    assert!(r.why.contains("Which one should I use"), "{}", r.why);
    assert_eq!(r.rounds[0].pass, None, "no check ran");
    assert_eq!(w.hosted.sent().len(), sent, "no next round was sent");
    assert_eq!(w.hub().loop_act(&run.id, "answer", "Use a.toml").unwrap(), "Sent your answer");
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.round, r.rounds.len()), ("working", 1, 1));
    // The question and your answer stay on round 1, for the Loops page's Steps.
    let a = &r.rounds[0].asked;
    assert_eq!((a.len(), a[0].answer.as_str()), (1, "Use a.toml"));
    assert!(a[0].q.contains("Which one should I use"), "{}", a[0].q);
    let said = last_sent(&w);
    assert!(said.contains("Use a.toml") && said.contains("Carry on with round 1 of 3"), "{said}");
    // Every carry-on says when to end on a question.
    assert!(said.contains("end your turn with the question as your last line"), "{said}");
    // A question closed after its "?" is one too; "Check it now" is no answer.
    takes(&w, &run.session_id);
    turn_ends_saying(&w, &run.session_id, "Done.\n\n(Should I also update `b.toml`?)");
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.stop.as_str()), ("stopped", "ask"), "{}", r.why);
    assert!(w.hub().loop_act(&run.id, "check", "").is_err());
}

#[test]
fn a_turn_you_started_is_no_rounds_end_and_resume_carries_on_without_a_check() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |_| {});
    let sid = run.session_id.clone();
    // You write to its lead mid-run: that turn is yours.
    w.hosted_says(&sid, HostedEvent::Taken { text: "Look at app.txt first, please.".into() });
    turn_ends(&w, &sid);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.round, r.rounds[0].pass), ("paused", 1, None), "{}", r.why);
    // Resume with its lead idle: the same round carries on; no check is run for a turn that wasn't the round's.
    assert_eq!(w.hub().loop_act(&run.id, "resume", "").unwrap(), "Resumed");
    w.settle();
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.round, r.rounds[0].pass), ("working", 1, None));
    assert!(last_sent(&w).starts_with("Carry on with round 1 of 3"), "{}", last_sent(&w));
    // Its own next turn's end is the round's end, as ever.
    takes(&w, &sid);
    turn_ends(&w, &sid);
    assert_eq!(now(&run.id).round, 2);
}

#[test]
fn a_result_waiting_for_review_lets_the_next_scheduled_run_go_but_a_question_holds_it() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let l = daily(&dir);
    w.clock().advance(25 * 3_600_000);
    w.hub().loops_tick();
    w.settle();
    let runs = runs_of(&l);
    assert_eq!(runs.len(), 1);
    let first = runs[0].id.clone();
    // A day on its time ran out: a result for you to review, which doesn't hold the next day's run.
    w.clock().advance(24 * 3_600_000);
    w.hub().loops_tick();
    w.settle();
    assert_eq!(now(&first).stop, "time");
    // Its stop came after that tick's look at the schedule (the run was still working then): the next tick's look.
    w.hub().loops_tick();
    w.settle();
    let runs = runs_of(&l);
    assert_eq!(runs.len(), 2, "the next scheduled run went ahead");
    // A run that asks you something holds the next: its run isn't done.
    let second = runs.iter().find(|r| r.id != first).unwrap().clone();
    db::update_run(&second.id, |r| {
        r.status = "stopped".into();
        r.stop = "ask".into();
    });
    w.clock().advance(24 * 3_600_000);
    w.hub().loops_tick();
    w.settle();
    assert_eq!(runs_of(&l).len(), 2, "held for your answer");
    // No next run to let go: its schedule paused, or none.
    let kept = || db::loops().into_iter().find(|x| x.id == l.id).unwrap();
    let mut paused = kept();
    paused.more.schedule.as_mut().unwrap().paused = true;
    db::save_loop(&paused).unwrap();
    assert!(w.hub().loop_act(&second.id, "let_next", "").unwrap_err().contains("no next run"));
    let mut none = kept();
    none.more.schedule = None;
    db::save_loop(&none).unwrap();
    assert!(w.hub().loop_act(&second.id, "let_next", "").unwrap_err().contains("no next run"));
    let mut back = kept();
    back.more.schedule = l.more.schedule.clone();
    db::save_loop(&back).unwrap();
    // Let tonight's run go: the next goes at once (its time passed while held), the asking run still waits on you.
    assert_eq!(w.hub().loop_act(&second.id, "let_next", "").unwrap(), "Its next run goes at its time");
    w.hub().loops_tick();
    w.settle();
    assert_eq!(runs_of(&l).len(), 3, "the held run went");
    assert_eq!((now(&second.id).status.as_str(), now(&second.id).stop.as_str()), ("stopped", "ask"));
    // Its chat still leads it (its answer goes there): Make this a loop there gets a new session; a chat whose run
    // ended is free.
    assert_eq!(w.hub().lead_here(&second.session_id, &dir, ""), None);
    assert_eq!(w.hub().lead_here(&now(&first).session_id, &dir, ""), Some(now(&first).session_id));
    // Only a run that waits on you has it.
    assert!(w.hub().loop_act(&first, "let_next", "").is_err());
    // Answered, it's at work again and holds the next run back (tonight's ended meanwhile).
    let third = runs_of(&l).into_iter().find(|r| r.id != first && r.id != second.id).unwrap();
    db::update_run(&third.id, |r| {
        r.status = "stopped".into();
        r.stop = "time".into();
    });
    w.hub().loop_act(&second.id, "answer", "Use the first config.").unwrap();
    assert_eq!(now(&second.id).status, "working");
    assert!(now(&second.id).holds_next());
    w.clock().advance(24 * 3_600_000);
    w.hub().loops_tick();
    w.settle();
    assert_eq!(runs_of(&l).len(), 3, "held again while it works");
}

#[test]
fn spend_and_time_move_while_a_round_runs_and_settle_when_its_turn_ends() {
    // #985: Money stayed at its first figure for a whole round; it counted only at a turn's end. Without a limit too.
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| l.more.spend_usd = 0.0);
    let sid = run.session_id.clone();
    replies(&w, &sid, "m1", 50_000); // $1.00 so far, mid-turn
    w.clock().advance(30_000);
    w.hub().loops_tick();
    w.settle();
    let r = now(&run.id);
    assert_eq!(r.status, "working");
    assert!((r.live_usd - 1.0).abs() < 1e-6, "the turn under way, priced as it goes: {}", r.live_usd);
    assert!(r.spent_usd.abs() < 1e-9, "nothing counted yet: {}", r.spent_usd);
    replies(&w, &sid, "m2", 25_000); // $1.50
    w.clock().advance(40_000);
    w.hub().loops_tick();
    w.settle();
    let r = now(&run.id);
    assert!((r.live_usd - 1.5).abs() < 1e-6, "{}", r.live_usd);
    assert!(r.clock_ms >= 60_000, "its work time moved on: {}", r.clock_ms);
    // Its turn ends: what it cost is counted, and the live part goes back to 0 (not counted twice).
    turn_ends_saying(&w, &sid, "Done with round 1.");
    let r = now(&run.id);
    assert!(r.live_usd.abs() < 1e-9, "{}", r.live_usd);
    assert!((r.spent_usd - 0.1).abs() < 1e-9, "{}", r.spent_usd);
}
