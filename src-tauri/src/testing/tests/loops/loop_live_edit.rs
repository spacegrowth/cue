//! A loop's Edit saved while its run is live (ipc/loops.rs save_live, the window's `loop_save_live` and the add-on's
//! callers): with no run live it's the plain save; with one, the loop and that run's own copy change, the
//! round under way goes on (its round, clock and spend kept), and the next round's message tells its lead what
//! changed, once. A rounds limit below the round it's on is refused. The database is the World's sandbox.

use super::loops_more::{last_sent, now, repo, start, takes, turn_ends, CHECK};
use crate::db::{self, Loop};
use crate::ipc::{save_checked, save_live, save_to_run, LiveSaved};
use crate::testing::World;

/// The loop as the form shows it: what `start` saved, with the fields the form requires.
fn form(loop_id: &str, dir: &str) -> Loop {
    let mut l = db::loops().into_iter().find(|k| k.id == loop_id).unwrap();
    l.more.done_when = "every test passes".into();
    l.more.cwd = dir.to_string();
    l
}

#[test]
fn with_no_run_live_it_saves_as_loop_save_does() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let mut l = Loop { project: "proj".into(), goal: "Make the tests pass".into(), check_cmd: CHECK.into(), max_rounds: 3, on_green: "wait".into(), ..Default::default() };
    l.more.done_when = "every test passes".into();
    l.more.cwd = dir.clone();
    // A new loop, then an edit of it: each as save_checked keeps it, said plainly, no round.
    let made = save_live(l).unwrap();
    assert_eq!((made.said.as_str(), made.from_round), ("Saved.", None));
    assert_eq!(db::loops(), vec![made.saved.clone()]);
    let edit = Loop { goal: "Make the parser tests pass".into(), max_rounds: 5, ..made.saved.clone() };
    let live = save_live(edit.clone()).unwrap();
    let plain = save_checked(edit).unwrap();
    assert_eq!(LiveSaved { saved: Loop { updated_ms: plain.updated_ms, ..live.saved.clone() }, ..live.clone() }, LiveSaved { saved: plain, said: "Saved.".into(), from_round: None });
    // What save_checked refuses, it refuses.
    assert_eq!(save_live(Loop { goal: "  ".into(), ..live.saved }).unwrap_err(), "Say what the loop is for.");
}

#[test]
fn a_live_edit_changes_the_loop_and_its_run_from_the_next_round_and_its_lead_is_told_once() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| l.more.done_when = "every test passes".into());
    // Some of its budgets used already.
    db::update_run(&run.id, |r| {
        r.clock_ms = 60_000;
        r.spent_usd = 1.5;
    });
    let before = now(&run.id);
    let stale = before.clone();
    // The plain save still refuses while it runs.
    assert_eq!(save_checked(form(&run.loop_id, &dir)).unwrap_err(), "It's running: stop it or let it finish before editing it.");
    let mut edit = form(&run.loop_id, &dir);
    edit.goal = "Make the parser tests pass".into();
    edit.max_rounds = 5;
    edit.more.time_min = 90;
    edit.more.spend_usd = 20.0;
    edit.more.scope = vec!["src/**".into()];
    edit.more.decide = "every".into();
    let s = save_live(edit).unwrap();
    assert_eq!((s.said.as_str(), s.from_round), ("Saved. Changes apply from round 2.", Some(2)));
    assert_eq!((s.saved.goal.as_str(), s.saved.max_rounds), ("Make the parser tests pass", 5));
    let r = now(&run.id);
    assert_eq!((r.goal.as_str(), r.max_rounds, r.time_min, r.spend_usd, r.scope.clone(), r.decide.as_str()), ("Make the parser tests pass", 5, 90, 20.0, vec!["src/**".to_string()], "every"));
    // The round under way goes on: its round, clock, spend and status as they were.
    assert_eq!((r.status.as_str(), r.round, r.clock_ms, r.spent_usd, r.rounds.len()), (before.status.as_str(), 1, 60_000, 1.5, 1));
    assert_eq!(w.hosted.sent().len(), 1, "nothing sent to the lead mid-round");
    // The runner saving a copy it read before the edit doesn't undo it.
    db::save_run(&stale).unwrap();
    let r = now(&run.id);
    assert_eq!((r.goal.as_str(), r.max_rounds, r.edited.len()), ("Make the parser tests pass", 5, 6));
    // Round 2 (red) carries the change, in one paragraph.
    turn_ends(&w, &run.session_id);
    let second = last_sent(&w);
    assert!(second.starts_with("Round 2 of 5:"), "{second}");
    assert!(second.contains("The user changed this loop: the goal is now: Make the parser tests pass; it has up to 5 rounds; its time budget is 90 minutes;"), "{second}");
    assert!(second.contains("change only files under: src/**") && second.contains("every decision now waits for the user"), "{second}");
    let r = now(&run.id);
    assert!(r.edited.is_empty() && r.rounds[1].notes.contains("The user changed this loop:"), "{r:?}");
    // Told once: a second edit in round 2 (another check, failing on another test) is round 3's news, alone.
    takes(&w, &run.session_id);
    let other = CHECK.replace("app::works", "app::other");
    let s = save_live(Loop { check_cmd: other.clone(), ..form(&run.loop_id, &dir) }).unwrap();
    assert_eq!(s.from_round, Some(3));
    turn_ends(&w, &run.session_id);
    let third = last_sent(&w);
    assert!(third.starts_with("Round 3 of 5:") && third.contains("test app::other ... FAILED"), "{third}");
    assert!(third.ends_with(&format!("The user changed this loop: Cue's check is now `{other}`. Work to this from now on.")), "{third}");
}

#[test]
fn fewer_rounds_than_the_one_its_on_is_refused_and_nothing_changes() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| l.more.done_when = "every test passes".into());
    turn_ends(&w, &run.session_id);
    takes(&w, &run.session_id);
    let before = now(&run.id);
    assert_eq!(before.round, 2);
    let loop_before = form(&run.loop_id, &dir);
    let e = save_live(Loop { max_rounds: 1, goal: "Something else".into(), ..form(&run.loop_id, &dir) }).unwrap_err();
    assert_eq!(e, "It's on round 2 now: give it at least 2 rounds.");
    assert_eq!(now(&run.id), before);
    assert_eq!((form(&run.loop_id, &dir).goal, form(&run.loop_id, &dir).max_rounds), (loop_before.goal, loop_before.max_rounds));
    // The round it's on is fine: its last.
    let s = save_live(Loop { max_rounds: 2, ..form(&run.loop_id, &dir) }).unwrap();
    assert_eq!(s.from_round, Some(3));
    assert_eq!(now(&run.id).max_rounds, 2);
}

#[test]
fn a_run_held_before_its_next_round_hears_of_it_at_resume_with_the_rounds_it_has_now() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| l.more.done_when = "every test passes".into());
    w.hub().loop_act(&run.id, "pause_next", "").unwrap();
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.round, r.held_round.starts_with("Round 2 of 3:")), ("paused", 2, true), "{r:?}");
    let s = save_live(Loop { goal: "Make the parser tests pass".into(), max_rounds: 8, ..form(&run.loop_id, &dir) }).unwrap();
    assert_eq!((s.said.as_str(), s.from_round), ("Saved. Changes apply from round 2.", Some(2)));
    w.hub().loop_act(&run.id, "resume", "").unwrap();
    let second = last_sent(&w);
    assert!(second.starts_with("Round 2 of 8:"), "{second}");
    assert!(second.contains("The user changed this loop: the goal is now: Make the parser tests pass; it has up to 8 rounds."), "{second}");
    assert!(now(&run.id).edited.is_empty());
}

#[test]
fn from_round_paused_mid_round_before_round_one_and_while_a_rounds_end_is_worked_out() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    // Paused mid-round (not before the next): Resume carries on with round 1, so round 2 tells it.
    let run = start(&w, &dir, |l| l.more.done_when = "every test passes".into());
    w.hub().loop_act(&run.id, "pause", "").unwrap();
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.held_round.as_str()), ("paused", ""));
    let s = save_live(Loop { goal: "Another goal".into(), ..form(&run.loop_id, &dir) }).unwrap();
    assert_eq!(s.from_round, Some(2));
    // While its round's end is worked out (its check running), the next round can't be named.
    db::update_run(&run.id, |r| r.status = "checking".into());
    let s = save_live(Loop { goal: "A third goal".into(), ..form(&run.loop_id, &dir) }).unwrap();
    assert_eq!((s.said.as_str(), s.from_round), ("Saved. Changes apply from the next round.", None));
    w.hub().loop_act(&run.id, "stop", "").unwrap();
    drop(w);
    // Before round 1 (its lead proposing a check): round 1's own message carries the loop as it is now.
    let w = World::new();
    let dir = repo(&w, "proj2", "feature");
    let run = start(&w, &dir, |l| {
        l.check_cmd = String::new();
        l.more.done_when = "every test passes".into();
    });
    assert_eq!(now(&run.id).round, 0);
    let s = save_live(Loop { goal: "Another goal".into(), ..form(&run.loop_id, &dir) }).unwrap();
    assert_eq!((s.said.as_str(), s.from_round), ("Saved. Changes apply from round 1.", Some(1)));
    let r = now(&run.id);
    assert_eq!((r.goal.as_str(), r.edited.len()), ("Another goal", 0));
}

#[test]
fn an_edit_whose_round_fails_to_send_waits_and_goes_with_the_next_round() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| l.more.done_when = "every test passes".into());
    save_live(Loop { goal: "Make the parser tests pass".into(), ..form(&run.loop_id, &dir) }).unwrap();
    // Its Claude is gone and can't be started again: round 2 (carrying the edit) can't be sent.
    w.hosted.exits(&run.session_id);
    w.hosted.refuse("claude: not found");
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.stop.as_str(), r.round), ("stopped", "error", 2));
    assert_eq!((r.edited.clone(), r.edited_taken.len()), (vec!["goal".to_string()], 0), "it waits again");
    assert!(!r.rounds[1].notes.contains("The user changed this loop"));
    // Claude starts again: One more round carries it, once.
    w.hosted.accept();
    w.hub().loop_act(&run.id, "more", "").unwrap();
    let third = last_sent(&w);
    assert!(third.starts_with("Round 3 of") && third.contains("The user changed this loop: the goal is now: Make the parser tests pass."), "{third}");
    let r = now(&run.id);
    assert!(r.edited.is_empty() && r.edited_taken.is_empty() && r.rounds[2].notes.contains("The user changed this loop"), "{r:?}");
}

#[test]
fn taking_out_the_check_command_while_it_runs_is_refused() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| l.more.done_when = "every test passes".into());
    let before = now(&run.id);
    let e = save_live(Loop { check_cmd: "  ".into(), ..form(&run.loop_id, &dir) }).unwrap_err();
    assert_eq!(e, "It's running with a check command: keep one, or stop it before taking it out.");
    assert_eq!(now(&run.id), before);
    assert_eq!(form(&run.loop_id, &dir).check_cmd, CHECK);
}

#[test]
fn rounds_cut_to_the_one_its_on_while_its_runner_moves_on_under_the_old_limit_never_leave_a_round_past_its_limit() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| l.more.done_when = "every test passes".into());
    turn_ends(&w, &run.session_id);
    // Its runner read the run in round 2 (limit 3) and is about to move it to round 3.
    let mut runner = now(&run.id);
    assert_eq!((runner.round, runner.max_rounds), (2, 3));
    save_live(Loop { max_rounds: 2, ..form(&run.loop_id, &dir) }).unwrap();
    assert_eq!(now(&run.id).max_rounds, 2);
    runner.round = 3;
    db::save_run(&runner).unwrap();
    let r = now(&run.id);
    assert_eq!((r.round, r.max_rounds), (3, 3), "never round 3 of 2");
}

#[test]
fn a_run_that_ended_between_finding_it_and_the_edit_leaves_the_edit_to_the_next_run_and_says_so() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| l.more.done_when = "every test passes".into());
    let found = now(&run.id);
    w.hub().loop_act(&run.id, "stop", "").unwrap();
    let ended = now(&run.id);
    assert!(!ended.live());
    let s = save_to_run(Loop { goal: "Make the parser tests pass".into(), ..form(&run.loop_id, &dir) }, found).unwrap();
    assert_eq!((s.said.as_str(), s.from_round), ("Saved. Its run has ended: the next run uses it.", None));
    assert_eq!(form(&run.loop_id, &dir).goal, "Make the parser tests pass");
    assert_eq!(now(&run.id), ended, "the ended run is left as it ended");
}

#[test]
fn a_raised_spend_budget_warns_again_at_its_own_80_percent_and_a_lowered_one_doesnt() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| l.more.done_when = "every test passes".into());
    db::update_run(&run.id, |r| r.spend_warned = true);
    let runner = now(&run.id);
    let mut l = form(&run.loop_id, &dir);
    l.more.spend_usd = runner.spend_usd + 10.0;
    save_live(l).unwrap();
    assert!(!now(&run.id).spend_warned);
    // Its runner's older copy (warned on the old budget) saved after: still not warned.
    db::save_run(&runner).unwrap();
    let r = now(&run.id);
    assert_eq!((r.spend_usd, r.spend_warned), (runner.spend_usd + 10.0, false));
    // Lowered after a warning: the warning stands.
    db::update_run(&run.id, |r| r.spend_warned = true);
    let mut l = form(&run.loop_id, &dir);
    l.more.spend_usd = runner.spend_usd;
    save_live(l).unwrap();
    assert!(now(&run.id).spend_warned);
}

#[test]
fn a_run_change_the_database_refuses_is_said_and_the_run_goes_on_as_it_was() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| l.more.done_when = "every test passes".into());
    let before = now(&run.id);
    db::refuse_run_changes(true);
    let e = save_live(Loop { goal: "Make the parser tests pass".into(), ..form(&run.loop_id, &dir) }).unwrap_err();
    db::refuse_run_changes(false);
    assert_eq!(e, "The loop was saved, but Cue couldn't change its run: it goes on as it started. Try Save again.");
    assert_eq!(now(&run.id), before);
    assert!(now(&run.id).live());
    // Save again, the database taking it: the run has the edit.
    let s = save_live(Loop { goal: "Make the parser tests pass".into(), ..form(&run.loop_id, &dir) }).unwrap();
    assert_eq!((s.from_round, now(&run.id).goal.as_str()), (Some(2), "Make the parser tests pass"));
}
