//! Reversible or one-way (hub/loops/loop_decisions.rs, hub/loops/loop_oneway.rs; docs/cue-loops.md §8.13): a reversible call goes
//! ahead and is logged; a one-way one stops the run for you before it's acted on (Approve carries on in the same round,
//! Change sends what to do instead, Stop ends the run); the loop's setting asks about every call or none; and whatever
//! its lead calls a decision, Cue's own stops (a sign-off path, a command that can't be undone) make it ask. Nothing is
//! ever answered for you.

use crate::db::{self, Loop, Run};
use crate::ipc::start_loop;
use crate::hosted::HostedEvent;
use crate::hub::loops::loop_review::stand;
use crate::testing::{Transcript, World};
use serde_json::json;
use std::process::Command;

/// Passes once `fixed` exists.
const CHECK: &str = "if test -f fixed; then echo 'test result: ok. 3 passed; 0 failed'; else echo 'test app::works ... FAILED'; echo 'test result: FAILED. 2 passed; 1 failed'; exit 1; fi";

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

/// A run of a new loop with decisions setting `decide` ("" leaves the loop's default), no reviewer, 3 rounds.
fn start(w: &World, dir: &str, decide: &str) -> Run {
    stand::reset();
    let mut l = Loop { project: "proj".into(), goal: "Make the tests pass".into(), check_cmd: CHECK.into(), max_rounds: 3, on_green: "wait".into(), reviewer_model: Some("off".into()), ..Default::default() };
    l.more.cwd = dir.to_string();
    if !decide.is_empty() {
        l.more.decide = decide.into();
    }
    let l = db::save_loop(&l).unwrap();
    let run = start_loop(w.hub(), &l.id, dir).unwrap();
    let text = w.hosted.sent().last().unwrap().1.clone();
    w.hosted_says(&run.session_id, HostedEvent::Taken { text: text.clone() });
    let log = w.hub().session_origin(&run.session_id).unwrap().transcript_path;
    if !std::path::Path::new(&log).is_file() {
        Transcript::at(&log).prompt(&text);
    }
    run
}

/// Its lead takes the message Cue just sent it (a new turn begins).
fn takes(w: &World, sid: &str) {
    w.hosted_says(sid, HostedEvent::Taken { text: last_sent(w) });
    w.settle();
}

fn says(w: &World, sid: &str, text: &str) {
    w.hosted_says(sid, HostedEvent::Said { text: text.into(), agent: None });
}

fn runs_bash(w: &World, sid: &str, cmd: &str) {
    w.hosted_says(sid, HostedEvent::ToolCall { id: format!("b{}", cmd.len()), name: "Bash".into(), input: json!({ "command": cmd }), agent: None });
    w.settle();
}

fn turn_ends(w: &World, sid: &str) {
    w.hosted_says(sid, HostedEvent::TurnEnded { text: "Done.".into(), failed: false, cost_usd: 0.1, unprompted: false });
    w.settle();
}

/// The turn Cue stopped ends, as Claude ends a stopped one.
fn stopped_turn_ends(w: &World, sid: &str) {
    w.hosted_says(sid, HostedEvent::TurnEnded { text: "[ede_diagnostic] interrupted".into(), failed: true, cost_usd: 0.1, unprompted: false });
    w.settle();
}

fn now(id: &str) -> Run {
    db::run(id).unwrap()
}

fn last_sent(w: &World) -> String {
    w.hosted.sent().last().unwrap().1.clone()
}

fn decide(w: &World, id: &str, did: &str, act: &str, text: &str) -> Result<String, String> {
    let r = w.hub().loop_decide(id, did, act, text);
    w.settle();
    r
}

#[test]
fn the_lead_is_told_to_sort_each_call_and_what_waits_for_the_user_by_the_setting() {
    {
        let w = World::new();
        let dir = repo(&w);
        let first = start(&w, &dir, "").session_id;
        let said = w.hosted.sent().iter().find(|(s, _)| *s == first).unwrap().1.clone();
        assert!(said.contains("kind: reversible or one-way, and why in a few words") && said.contains("`| does: the exact command`"), "{said}");
        assert!(said.contains("When unsure, it's one-way.") && said.contains("One-way: decide it BEFORE you act"), "{said}");
    }
    // One World at a time (each holds the test world's lock).
    for (mode, words) in [("every", "Every decision waits for the user here."), ("none", "Decide everything yourself and carry on")] {
        let w = World::new();
        let dir = repo(&w);
        start(&w, &dir, mode);
        assert!(w.hosted.sent()[0].1.contains(words), "{mode}");
    }
}

#[test]
fn a_reversible_call_goes_ahead_and_a_one_way_one_waits_then_approve_carries_on_in_the_same_round() {
    let w = World::new();
    let dir = repo(&w);
    let run = start(&w, &dir, "");
    let sid = run.session_id.clone();
    says(&w, &sid, "DECISION: name it slugify | why: matches the old helper | kind: reversible (a rename) | files: src/slug.rs");
    let d = now(&run.id).decisions;
    assert_eq!((d[0].kind.as_str(), d[0].kind_why.as_str(), d[0].status.as_str(), d[0].asked), ("reversible", "a rename", "open", false));
    says(&w, &sid, "DECISION: push the branch so CI runs | why: CI is the real check | kind: one-way — the remote can't be unpushed | does: git push origin feature");
    let d = now(&run.id).decisions;
    assert_eq!((d[1].kind.as_str(), d[1].status.as_str(), d[1].does.as_str(), d[1].cue.as_str()), ("one-way", "asking", "git push origin feature", "pushing can't be taken back from here"));
    assert!(w.hosted.interrupted().is_empty(), "its lead stops by itself for a one-way call it named");
    turn_ends(&w, &sid);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.stop.as_str(), r.round), ("stopped", "decide", 1));
    assert_eq!(r.why, "A one-way decision waits for you: push the branch so CI runs");
    assert!(r.rounds[0].checked_ms.is_none(), "nothing is checked past a decision that waits");
    assert_eq!(decide(&w, &run.id, "d2", "keep", ""), Err("Approve it, change it, or stop the run first".into()));
    // Approve: the same round goes on, with your answer; its push is let through from now on.
    assert_eq!(decide(&w, &run.id, "d2", "approve", "").unwrap(), "Approved: it carries on with round 1");
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.round, r.stop.as_str(), r.approved.clone()), ("working", 1, "", vec!["git push origin feature".to_string()]));
    let msg = last_sent(&w);
    assert!(msg.contains("- Approved: push the branch so CI runs (`git push origin feature`). Go ahead with it.") && msg.contains("Carry on with round 1 of 3"), "{msg}");
    assert!(r.decisions[1].told && r.decisions[1].status == "approved");
    assert_eq!(decide(&w, &run.id, "d2", "approve", "").unwrap(), "Already approved", "a second press does nothing");
    takes(&w, &sid);
    runs_bash(&w, &sid, "git push -u origin feature");
    let r = now(&run.id);
    assert_eq!((r.decisions.len(), r.approved.len()), (2, 0), "the push you approved goes through, once, and its approval is used up");
    // Its turn ends: the round's check runs as ever (red: round 2).
    turn_ends(&w, &sid);
    let r = now(&run.id);
    assert_eq!((r.round, r.rounds[0].pass), (2, Some(false)));
}

#[test]
fn every_decision_waits_when_the_loop_says_so_and_change_sends_what_to_do_instead() {
    let w = World::new();
    let dir = repo(&w);
    let run = start(&w, &dir, "every");
    let sid = run.session_id.clone();
    says(&w, &sid, "DECISION: keep dates in UTC | why: the API sends UTC | kind: reversible | files: src/date.rs\nDECISION: drop the old parser | why: unused | kind: reversible | files: src/old.rs");
    assert!(w.hosted.interrupted().is_empty(), "told to stop for every call, its lead stops by itself");
    turn_ends(&w, &sid);
    let r = now(&run.id);
    assert_eq!((r.stop.as_str(), r.why.as_str()), ("decide", "2 decisions wait for you before it acts on them."));
    assert_eq!(decide(&w, &run.id, "d1", "change", ""), Err("Say what you want instead".into()));
    assert_eq!(decide(&w, &run.id, "d1", "change", "local time").unwrap(), "Sent your change; 1 more waits for you");
    assert_eq!(now(&run.id).status, "stopped", "it waits until every one is answered");
    let before = w.hosted.sent().len();
    assert_eq!(decide(&w, &run.id, "d2", "approve", "").unwrap(), "Approved: it carries on with round 1");
    assert_eq!(w.hosted.sent().len(), before + 1, "one message with both answers");
    let msg = last_sent(&w);
    assert!(msg.contains("The user answered your decisions:") && msg.contains("- Not that: keep dates in UTC. Do this instead: local time") && msg.contains("- Approved: drop the old parser. Go ahead with it."), "{msg}");
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.round), ("working", 1));
    assert_eq!((r.decisions[0].status.as_str(), r.decisions[0].applied_round), ("changed", 1), "not waiting for a round: it went now");
    assert!(r.rounds[0].notes.contains("Do this instead: local time"));
}

#[test]
fn deciding_everything_logs_one_way_calls_but_cues_own_stop_on_a_push_still_stops_it_and_stop_ends_the_run() {
    let w = World::new();
    let dir = repo(&w);
    let run = start(&w, &dir, "none");
    let sid = run.session_id.clone();
    says(&w, &sid, "DECISION: send a release note | why: users asked | kind: one-way, it's an email");
    let d = now(&run.id).decisions;
    assert_eq!((d[0].kind.as_str(), d[0].status.as_str()), ("one-way", "open"), "logged, not asked");
    runs_bash(&w, &sid, "cargo test && git push --force origin feature");
    let r = now(&run.id);
    let d = &r.decisions[1];
    assert_eq!((d.text.as_str(), d.status.as_str(), d.cue.as_str()), ("Run `cargo test && git push --force origin feature`", "asking", "force-pushing rewrites the remote's history"));
    assert_eq!(w.hosted.interrupted(), vec![sid.clone()], "Cue stops its turn: its lead wouldn't stop by itself");
    stopped_turn_ends(&w, &sid);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.stop.as_str()), ("stopped", "decide"));
    assert_eq!(decide(&w, &run.id, "d2", "stop", "").unwrap(), "Stopped: it won't do that. Its changes stay in the folder");
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.decisions[1].status.as_str()), ("aside", "declined"));
    assert_eq!(decide(&w, &run.id, "d2", "approve", "").unwrap(), "It isn't waiting for you");
}

#[test]
fn a_one_way_call_its_lead_calls_reversible_is_caught_by_cue_and_its_turn_stopped() {
    let w = World::new();
    let dir = repo(&w);
    let run = start(&w, &dir, "");
    let sid = run.session_id.clone();
    // A sign-off path (migrations, by default), called reversible.
    says(&w, &sid, &format!("DECISION: squash the old migrations | why: tidier | kind: reversible | files: {dir}/migrations/001.sql"));
    let d = now(&run.id).decisions;
    assert_eq!((d[0].kind.as_str(), d[0].status.as_str(), d[0].cue.as_str(), d[0].files.clone()), ("one-way", "asking", "it touches a sign-off path (migrations/001.sql)", vec!["migrations/001.sql".to_string()]));
    w.settle();
    assert_eq!(w.hosted.interrupted(), vec![sid.clone()]);
    stopped_turn_ends(&w, &sid);
    assert_eq!(now(&run.id).stop, "decide");
    assert_eq!(decide(&w, &run.id, "d1", "approve", "").unwrap(), "Approved: it carries on with round 1");
    takes(&w, &sid);
    // A command it never named, run as if reversible: Cue's watch on its shell commands asks.
    runs_bash(&w, &sid, "npx prisma migrate deploy");
    let d = now(&run.id).decisions;
    assert_eq!((d.len(), d[1].status.as_str(), d[1].kind_why.as_str()), (2, "asking", "migrating a database changes its data"));
    assert_eq!(w.hosted.interrupted().len(), 2);
    // Its turn ended by itself before Cue's stop came: still a stop for you, never a check.
    turn_ends(&w, &sid);
    let r = now(&run.id);
    assert_eq!((r.stop.as_str(), r.rounds[0].checked_ms), ("decide", None));
    // An everyday command isn't asked about.
    assert_eq!(decide(&w, &run.id, "d2", "approve", "").unwrap(), "Approved: it carries on with round 1");
    takes(&w, &sid);
    runs_bash(&w, &sid, "cargo test && git status");
    assert_eq!(now(&run.id).decisions.len(), 2);
}

#[test]
fn approving_a_push_covers_that_push_once_and_another_push_or_a_force_push_asks_again() {
    let w = World::new();
    let dir = repo(&w);
    let run = start(&w, &dir, "");
    let sid = run.session_id.clone();
    says(&w, &sid, "DECISION: push the branch | why: CI | kind: one-way | does: git push origin feature");
    turn_ends(&w, &sid);
    assert_eq!(decide(&w, &run.id, "d1", "approve", "").unwrap(), "Approved: it carries on with round 1");
    takes(&w, &sid);
    runs_bash(&w, &sid, "git push origin feature");
    assert_eq!(now(&run.id).decisions.len(), 1, "the approved push goes through");
    // A different push: never covered by the one you approved.
    runs_bash(&w, &sid, "git push origin feature:release");
    let d = now(&run.id).decisions;
    assert_eq!((d.len(), d[1].status.as_str(), d[1].does.as_str()), (2, "asking", "git push origin feature:release"));
    stopped_turn_ends(&w, &sid);
    assert_eq!(decide(&w, &run.id, "d2", "approve", "").unwrap(), "Approved: it carries on with round 1");
    takes(&w, &sid);
    runs_bash(&w, &sid, "git push origin feature:release");
    // A force-push after approved pushes, a push to main, and the first push again: each asks.
    for (n, cmd, why) in [(3, "git push --force origin feature", "force-pushing rewrites the remote's history"), (4, "git push origin HEAD:main", "it pushes to main, the default branch"), (5, "git push origin feature", "pushing can't be taken back from here")] {
        runs_bash(&w, &sid, cmd);
        let r = now(&run.id);
        assert_eq!((r.decisions.len(), r.decisions[n - 1].status.as_str(), r.decisions[n - 1].cue.as_str()), (n, "asking", why), "{cmd}");
        assert!(r.approved.is_empty());
        stopped_turn_ends(&w, &sid);
        assert_eq!(now(&run.id).stop, "decide");
        let did = format!("d{n}");
        decide(&w, &run.id, &did, "approve", "").unwrap();
        takes(&w, &sid);
        runs_bash(&w, &sid, cmd);
        assert_eq!(now(&run.id).decisions.len(), n, "{cmd}: once approved, that one goes through");
    }
}

#[test]
fn an_answer_given_before_its_turn_ends_goes_to_it_when_it_does() {
    let w = World::new();
    let dir = repo(&w);
    let run = start(&w, &dir, "");
    let sid = run.session_id.clone();
    says(&w, &sid, "DECISION: deploy the preview | why: to see it | kind: one-way | does: fly deploy");
    // You approve from the card's decision before its lead has ended its turn.
    assert_eq!(decide(&w, &run.id, "d1", "approve", "").unwrap(), "Approved");
    turn_ends(&w, &sid);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.round, r.approved.clone()), ("working", 1, vec!["fly deploy".to_string()]));
    assert!(last_sent(&w).contains("- Approved: deploy the preview (`fly deploy`)."));
}

#[test]
fn a_loop_from_before_the_setting_asks_about_one_way_calls() {
    let w = World::new();
    let dir = repo(&w);
    // A loop saved before: no decide in its data.
    let l: Loop = serde_json::from_value(json!({ "goal": "g", "check_cmd": "true", "project": "proj" })).unwrap();
    assert_eq!(l.more.decide, "oneway");
    let run = start(&w, &dir, "");
    // A run from before: no decide on it either.
    db::update_run(&run.id, |r| r.decide.clear());
    says(&w, &run.session_id, "DECISION: publish it | kind: one-way | does: npm publish");
    assert_eq!(now(&run.id).decisions[0].status, "asking");
    let saved = crate::ipc::save_checked(Loop { goal: "g".into(), check_cmd: "true".into(), project: "proj".into(), more: db::More { done_when: "it works".into(), decide: "bogus".into(), cwd: dir.clone(), ..Default::default() }, max_rounds: 3, on_green: "wait".into(), ..Default::default() }).unwrap();
    assert_eq!(saved.more.decide, "oneway", "a setting Cue doesn't know is the default");
}
