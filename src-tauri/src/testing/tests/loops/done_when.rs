//! "Done when" in plain words beside an optional check command (hub/loops/runner.rs round 0, ipc/loops.rs save_checked): a
//! sentence is never run in a shell; the lead proposes a command before round 1 and you Use it, edit it, or let the
//! reviewer judge (its verdict is then the gate). And files changed outside the loop's folder (hub/loops/loop_outside.rs):
//! the outside stop, and Discard saying what it can't undo.

use super::loops_more::{last_sent, now, repo, start, takes, turn_ends, write};
use crate::db::{self, Loop};
use crate::ipc::{save_checked, start_loop};
use crate::hosted::HostedEvent;
use crate::hub::loops::loop_review::stand;
use crate::testing::World;
use serde_json::json;
use std::sync::{Arc, Mutex};

const NOT_DONE: &str = r#"{"findings":[],"premise_ok":true,"premise":"Close.","done":false,"missing":"app.txt still says broken"}"#;
const DONE: &str = r#"{"findings":[],"premise_ok":true,"premise":"It does what was meant.","done":true}"#;

/// The lead ends its turn saying `text`.
fn says(w: &World, sid: &str, text: &str) {
    w.hosted_says(sid, HostedEvent::TurnEnded { text: text.into(), failed: false, cost_usd: 0.1, unprompted: false });
    w.settle();
}

fn the_loop(id: &str) -> Loop {
    db::loops().into_iter().find(|l| l.id == id).unwrap()
}

#[test]
fn with_no_command_its_lead_proposes_one_first_and_use_this_starts_round_one_with_it() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| {
        l.check_cmd.clear();
        l.more.done_when = "The app works: app.txt says fixed".into();
    });
    assert_eq!((run.round, run.check_cmd.as_str(), run.step.as_str()), (0, "", "proposing a check command"));
    let asked = last_sent(&w);
    assert!(asked.contains("Done when: The app works: app.txt says fixed") && asked.contains("CHECK: the command") && asked.contains("don't change anything yet"), "{asked}");
    says(&w, &run.session_id, "I looked at the folder.\nCHECK: `grep -q fixed app.txt`");
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.stop.as_str(), r.proposed.as_str()), ("stopped", "check", "grep -q fixed app.txt"));
    assert_eq!(r.why, "Its lead proposes this command to tell when it's done. Use it, edit it, or let the reviewer judge.");
    assert!(r.rounds.is_empty(), "nothing was checked, nothing ran");
    // Words are never taken as the command.
    assert!(w.hub().loop_act(&run.id, "usecheck", "The app works").unwrap_err().starts_with("Cue can't run that"));
    assert_eq!(now(&run.id).stop, "check");
    // Use this (as proposed, or edited): round 1, and kept on the loop, so its next Start doesn't ask.
    assert_eq!(w.hub().loop_act(&run.id, "usecheck", "grep -q fixed app.txt").unwrap(), "Started: Cue runs grep -q fixed app.txt after each round");
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.round, r.check_cmd.as_str(), r.stop.as_str()), ("working", 1, "grep -q fixed app.txt", ""));
    assert!(last_sent(&w).contains("Cue runs `grep -q fixed app.txt`") && last_sent(&w).contains("(it proves this: The app works: app.txt says fixed)"), "{}", last_sent(&w));
    // A change the goal wants outside the folder is left undone and said as a decision, never made quietly.
    assert!(last_sent(&w).contains("If the goal asks for a change outside it, make it only when the goal says plainly that the user wants it there (the loop then stops for them); otherwise leave it undone and say so on a DECISION line"), "{}", last_sent(&w));
    let l = the_loop(&run.loop_id);
    assert_eq!((l.check_cmd.as_str(), l.more.judge), ("grep -q fixed app.txt", false));
    takes(&w, &run.session_id);
    write(&dir, "app.txt", "fixed\n");
    turn_ends(&w, &run.session_id);
    assert_eq!(now(&run.id).status, "green");
}

#[test]
fn let_the_reviewer_judge_runs_no_command_and_its_verdict_is_the_gate() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    // Its reviewer off: with no command the reviewer is the check, so it reads every round anyway.
    let run = start(&w, &dir, |l| {
        l.check_cmd.clear();
        l.more.done_when = "app.txt says fixed".into();
        l.reviewer_model = Some("off".into());
    });
    says(&w, &run.session_id, "Nothing here can prove it.\nCHECK: none");
    let r = now(&run.id);
    assert_eq!((r.stop.as_str(), r.proposed.as_str()), ("check", ""));
    assert!(r.why.contains("found no command"), "{}", r.why);
    assert_eq!(w.hub().loop_act(&run.id, "judge", "").unwrap(), "Started: the reviewer judges when it's done");
    let l = the_loop(&run.loop_id);
    assert!(l.more.judge && l.check_cmd.is_empty());
    assert!(last_sent(&w).contains("Cue's reviewer reads what you changed and judges whether it's done: app.txt says fixed"), "{}", last_sent(&w));
    takes(&w, &run.session_id);
    // Not done: what's missing is the next round, and nothing ran in a shell.
    let asked = Arc::new(Mutex::new(vec![]));
    let seen = asked.clone();
    stand::stand_in(move |_, prompt| {
        seen.lock().unwrap().push(prompt.to_string());
        stand::says(NOT_DONE, 0.1)
    });
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.round), ("working", 2));
    assert_eq!((r.rounds[0].pass, r.rounds[0].exit), (Some(false), None), "judged, not run");
    assert!(last_sent(&w).contains("Not done yet: app.txt still says broken"), "{}", last_sent(&w));
    assert!(asked.lock().unwrap()[0].contains("There is no check command: you are the check. It's done when: app.txt says fixed"));
    // No verdict at all is never a pass: it waits for you.
    takes(&w, &run.session_id);
    stand::stand_in(|_, _| stand::says(r#"{"findings":[],"premise_ok":true,"premise":"Fine."}"#, 0.1));
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.stop.as_str()), ("stopped", "reviewer"));
    assert!(r.why.contains("didn't say whether it's done"), "{}", r.why);
    // Retry review: done, so green.
    stand::stand_in(|_, _| stand::says(DONE, 0.1));
    w.hub().loop_act(&run.id, "rereview", "").unwrap();
    w.settle();
    let r = now(&run.id);
    assert_eq!(r.status, "green");
    assert_eq!(r.rounds.last().unwrap().pass, Some(true));
    // Its next Start goes straight to round 1, judged.
    w.hub().loop_act(&run.id, "aside", "").unwrap();
    let again = start_loop(w.hub(), &run.loop_id, &dir).unwrap();
    assert_eq!((again.round, again.check_cmd.as_str()), (1, ""));
}

#[test]
fn a_loop_kept_with_words_as_its_check_gets_them_as_done_when_at_start_and_never_runs_them() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    // Lower case: not caught as words when it's read; Start finds "the" isn't a program.
    let run = start(&w, &dir, |l| l.check_cmd = "the menu bar shows the sync as green".into());
    let l = the_loop(&run.loop_id);
    assert_eq!((l.check_cmd.as_str(), l.more.done_when.as_str()), ("", "the menu bar shows the sync as green"));
    assert_eq!((run.round, run.check_cmd.as_str(), run.done_when.as_str()), (0, "", "the menu bar shows the sync as green"));
    // Nothing waiting on it ends with nothing to undo: said so.
    says(&w, &run.session_id, "CHECK: none");
    assert_eq!(w.hub().loop_act(&run.id, "discard", "").unwrap(), "Ended: nothing in its folder to undo");
}

#[test]
fn save_wants_done_when_in_words_and_a_check_only_when_it_is_a_command() {
    let _w = World::new();
    let mut l = Loop { project: "proj".into(), goal: "Keep the sync working".into(), max_rounds: 3, on_green: "wait".into(), ..Default::default() };
    l.check_cmd = "test -f fixed".into();
    assert_eq!(save_checked(l.clone()).unwrap_err(), "Say when it's done, in plain words.");
    l.more.done_when = "The sync shows green in the menu bar".into();
    for words in ["I want the sync to come up as green on the menu bar", "Make sure it works", "Test that it passes"] {
        l.check_cmd = words.into();
        let e = save_checked(l.clone()).unwrap_err();
        assert!(e.starts_with("The check command isn't one Cue can run:") && e.contains("Done when"), "{words}: {e}");
    }
    l.check_cmd = String::new();
    let saved = save_checked(l.clone()).unwrap();
    assert_eq!((saved.check_cmd.as_str(), saved.more.done_when.as_str()), ("", "The sync shows green in the menu bar"));
    l.check_cmd = "FOO=1 test -f fixed && echo ok".into();
    l.more.judge = true;
    let saved = save_checked(l).unwrap();
    assert!(!saved.more.judge, "a command given: the reviewer isn't the gate");
}

#[test]
fn files_changed_outside_the_folder_stop_it_and_discard_says_it_leaves_them() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| l.more.done_when = "The tests pass".into());
    let elsewhere = w.home().join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let (sync, note) = (elsewhere.join("sync.sh").to_string_lossy().to_string(), elsewhere.join("note.txt").to_string_lossy().to_string());
    let call = |id: &str, name: &str, input: serde_json::Value, agent: Option<&str>| HostedEvent::ToolCall { id: id.into(), name: name.into(), input, agent: agent.map(String::from) };
    // The lead edits a file outside; a teammate writes one there from the shell; one inside the folder isn't listed.
    w.hosted_says(&run.session_id, call("t1", "Edit", json!({ "file_path": sync, "old_string": "a", "new_string": "b" }), None));
    w.hosted_says(&run.session_id, call("t2", "Bash", json!({ "command": format!("printf x > {note}") }), Some("toolu_mate")));
    w.hosted_says(&run.session_id, call("t3", "Write", json!({ "file_path": format!("{dir}/fixed"), "content": "" }), None));
    w.hosted_says(&run.session_id, call("t4", "Edit", json!({ "file_path": sync, "old_string": "b", "new_string": "c" }), None));
    assert_eq!(now(&run.id).outside, vec![sync.clone(), note.clone()], "each once, as first seen");
    write(&dir, "fixed", "");
    turn_ends(&w, &run.session_id);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.stop.as_str()), ("stopped", "outside"));
    assert_eq!(r.stop_files, vec![sync.clone(), note.clone()]);
    assert!(r.why.contains("outside the loop's folder"), "{}", r.why);
    let said = w.hub().loop_act(&run.id, "discard", "").unwrap();
    assert!(said.starts_with("Discarded: its folder is reset") && said.ends_with(&format!("Not undone, outside its folder: {sync}, {note}")), "{said}");
    assert!(!said.contains("back as it was"));
    assert!(!std::path::Path::new(&dir).join("fixed").exists(), "its folder is reset");
}
