//! Cue starting while a machine is away (#2122): the sessions it kept running there are picked up once it answers, each
//! once, and what they said meanwhile comes in order, with nothing sent to them again. Desks: desk_setups/machines.rs.

use super::hosted::takes;
use crate::hosted::{Ask, AskKind, HostedEvent};
use crate::ipc::{start_session_with, StartOpts};
use crate::testing::{FakeSsh, World, RUNS_IT};
use serde_json::json;

const MINUTE: u64 = 60_000;

/// Machines `names`, answering, and a session at work on each, kept by its cue-host.
fn at_work_on(names: &[&str]) -> (World, FakeSsh, Vec<String>) {
    let (w, ssh) = (World::new(), FakeSsh::new());
    for m in names {
        ssh.host(m, RUNS_IT);
        if crate::machines::get(m).is_none() {
            crate::machines::add(m, "").unwrap();
        }
    }
    let sids = names.iter().map(|m| at_work(&w, m)).collect();
    (w, ssh, sids)
}

fn at_work(w: &World, machine: &str) -> String {
    let opts = StartOpts { hosted: true, perm: "auto".into(), machine: machine.into(), trust: true, ..Default::default() };
    let r = start_session_with(w.hub(), "claude", &w.home().to_string_lossy(), "go", "", &opts).unwrap();
    let sid = r["session_id"].as_str().unwrap().to_string();
    takes(w, &sid, "go");
    w.hosted.under_host(&sid);
    w.hosted.mid_turn(&sid, true);
    sid
}

fn away(w: &World, machine: &str) {
    w.hosted.machine_away(machine, true);
}

fn back(w: &World, machine: &str) {
    w.hosted.machine_away(machine, false);
}

fn done(text: &str) -> Vec<HostedEvent> {
    vec![HostedEvent::TurnEnded { text: text.into(), failed: false, cost_usd: 0.0, unprompted: false }]
}

/// `ms` go by, with Cue's tick each second of them.
fn goes_by(w: &World, ms: u64) {
    for _ in 0..ms / 1000 {
        w.advance(1000);
        w.hub().out_of_reach_tick();
        w.settle();
    }
}

fn said(w: &World, sid: &str, text: &str) -> usize {
    w.snapshot().session(sid)["thread"].as_array().unwrap().iter().filter(|e| e["role"] == "agent" && e["text"] == text).count()
}

fn pickups(w: &World, sid: &str) -> usize {
    w.hosted.reattached().iter().filter(|s| *s == sid).count()
}

#[test]
fn what_a_session_said_while_its_machine_was_away_is_heard_once_when_its_back() {
    let (mut w, _ssh, sids) = at_work_on(&["box"]);
    let sid = &sids[0];
    away(&w, "box");
    w.relaunch();
    let sent = w.hosted.sent().len();
    w.hosted.says_unheard(sid, done("All fixed."), false);
    w.hosted.mid_turn(sid, true);
    goes_by(&w, 3 * MINUTE);
    assert_eq!(said(&w, sid, "All fixed."), 0, "nobody knows yet");
    back(&w, "box");
    goes_by(&w, 6 * MINUTE);
    assert_eq!((w.snapshot().state(sid).to_string(), said(&w, sid, "All fixed.")), ("waiting".to_string(), 1));
    assert_eq!(w.snapshot().cards_of(sid).len(), 1, "its turn is yours");
    goes_by(&w, 20 * MINUTE);
    assert_eq!((pickups(&w, sid), said(&w, sid, "All fixed."), w.hosted.sent().len()), (1, 1, sent), "once, and nothing sent to it");
    assert_eq!(w.hosted.launched().len(), 1, "never a second one beside it");
}

/// Still at work when its machine is back: it shows so, and goes on.
#[test]
fn a_session_still_at_work_shows_at_work_again() {
    let (mut w, _ssh, sids) = at_work_on(&["box"]);
    away(&w, "box");
    w.relaunch();
    goes_by(&w, MINUTE);
    back(&w, "box");
    goes_by(&w, 2 * MINUTE);
    assert_eq!(w.snapshot().state(&sids[0]), "working");
    w.hosted_says(&sids[0], done("All fixed.").remove(0));
    w.settle();
    assert_eq!(w.snapshot().state(&sids[0]), "waiting");
}

/// A machine that stays away is tried less and less often, and once as Cue starts whatever runs there; back after
/// hours, over a second restart, its sessions are heard within minutes.
#[test]
fn a_machine_away_for_hours_isnt_asked_all_the_time_and_is_heard_after_another_restart() {
    let (mut w, _ssh, mut sids) = at_work_on(&["box"]);
    sids.extend([at_work(&w, "box"), at_work(&w, "box")]);
    away(&w, "box");
    w.relaunch();
    assert_eq!(w.hosted.tried_away("box"), 1, "its three sessions don't each wait for it as Cue starts");
    goes_by(&w, 120 * MINUTE);
    let tried = w.hosted.tried_away("box");
    assert!((10..40).contains(&tried), "in two hours: {tried}");
    w.relaunch();
    for s in &sids {
        w.hosted.says_unheard(s, done("All fixed."), false);
    }
    goes_by(&w, 60 * MINUTE);
    back(&w, "box");
    goes_by(&w, 6 * MINUTE);
    for s in &sids {
        assert_eq!((pickups(&w, s), said(&w, s, "All fixed.")), (1, 1));
    }
}

/// Heard from again by the minute's look at it, it isn't waited for any longer.
#[test]
fn its_sessions_are_picked_up_at_once_when_the_machine_is_heard_from() {
    use crate::machines::listing::Reach;
    let (mut w, _ssh, sids) = at_work_on(&["box"]);
    away(&w, "box");
    w.relaunch();
    w.hub().machine_read("box", Reach::Down);
    goes_by(&w, 120 * MINUTE);
    back(&w, "box");
    w.hub().machine_read("box", Reach::Live(Default::default()));
    goes_by(&w, 2000);
    assert_eq!(pickups(&w, &sids[0]), 1);
}

#[test]
fn two_machines_away_each_come_back_in_their_own_time() {
    let (mut w, _ssh, sids) = at_work_on(&["box", "crate"]);
    for m in ["box", "crate"] {
        away(&w, m);
    }
    w.relaunch();
    for s in &sids {
        w.hosted.says_unheard(s, done("All fixed."), false);
    }
    goes_by(&w, 10 * MINUTE);
    back(&w, "crate");
    goes_by(&w, 6 * MINUTE);
    assert_eq!((said(&w, &sids[0], "All fixed."), said(&w, &sids[1], "All fixed.")), (0, 1));
    back(&w, "box");
    goes_by(&w, 6 * MINUTE);
    assert_eq!((said(&w, &sids[0], "All fixed."), said(&w, &sids[1], "All fixed.")), (1, 1));
}

/// It finished and its process ended there: what it said is heard, and it's paused, as it really is.
#[test]
fn a_session_that_ended_meanwhile_is_heard_and_shows_paused() {
    let (mut w, _ssh, sids) = at_work_on(&["box"]);
    let sid = &sids[0];
    away(&w, "box");
    w.relaunch();
    let mut all = done("All fixed.");
    all.push(HostedEvent::Exited { code: Some(0), during_turn: false, last_words: String::new() });
    w.hosted.says_unheard(sid, all, true);
    goes_by(&w, MINUTE);
    back(&w, "box");
    goes_by(&w, 6 * MINUTE);
    assert_eq!((said(&w, sid, "All fixed."), w.snapshot().state(sid).to_string()), (1, "waiting".to_string()));
    assert_eq!(w.hub().session_origin(sid).unwrap().agent_pid, None, "no process of its runs");
    w.send_to(sid, "one more");
    let l = w.hosted.launched();
    assert_eq!((l.len(), l[1].start.session_id()), (2, sid.as_str()), "your message starts it again: {l:?}");
}

#[test]
fn a_question_it_asked_meanwhile_is_one_card() {
    let (mut w, _ssh, sids) = at_work_on(&["box"]);
    let sid = &sids[0];
    away(&w, "box");
    w.relaunch();
    let input = json!({ "questions": [{ "question": "Which?", "options": [{ "label": "A" }, { "label": "B" }] }] });
    let ask = Ask { request_id: "r1".into(), kind: AskKind::Question, tool_name: "AskUserQuestion".into(), input, suggestions: json!([]), agent_id: String::new(), tool_use_id: "t1".into(), server: String::new(), message: String::new(), form: json!({}) };
    w.hosted.says_unheard(sid, vec![HostedEvent::Ask(ask)], false);
    goes_by(&w, MINUTE);
    assert!(w.snapshot().cards_of(sid).is_empty());
    back(&w, "box");
    goes_by(&w, 12 * MINUTE);
    assert_eq!(w.snapshot().cards_of(sid).len(), 1);
    assert_eq!(w.snapshot().state(sid), "deciding");
}

/// Your message wakes one before Cue's own next try: heard once all the same, and the others there come with it.
#[test]
fn your_message_to_one_as_the_machine_comes_back_picks_each_up_once() {
    let (mut w, _ssh, mut sids) = at_work_on(&["box"]);
    sids.push(at_work(&w, "box"));
    away(&w, "box");
    w.relaunch();
    goes_by(&w, 60 * MINUTE);
    for s in &sids {
        w.hosted.says_unheard(s, done("All fixed."), false);
        w.hosted.mid_turn(s, false);
    }
    back(&w, "box");
    w.send_to(&sids[0], "how is it going");
    goes_by(&w, 3000);
    for s in &sids {
        assert_eq!(said(&w, s, "All fixed."), 1);
    }
    assert_eq!(w.hosted.sent().iter().filter(|(s, t)| *s == sids[0] && t == "how is it going").count(), 1);
}

/// Written to it while the connection was down, before Cue restarted: it goes once the machine is back, once.
#[test]
fn what_you_wrote_to_it_while_its_machine_was_away_goes_after_a_restart() {
    let (mut w, _ssh, sids) = at_work_on(&["box"]);
    let sid = &sids[0];
    w.hosted_says(sid, done("All fixed.").remove(0));
    w.settle();
    w.hosted.mid_turn(sid, false);
    away(&w, "box");
    w.hosted.connection_down(true);
    w.send_to(sid, "one more thing");
    let held = |w: &World| w.snapshot().session(sid)["thread"].as_array().unwrap().iter().find(|e| e["text"] == "one more thing").cloned().unwrap();
    assert_eq!(held(&w)["step"], "connection");
    w.hosted.connection_down(false);
    let marked = w.hosted.marked();
    w.relaunch();
    goes_by(&w, 90 * MINUTE);
    assert_eq!((held(&w)["pending"].as_bool(), held(&w)["step"].as_str()), (Some(true), Some("connection")), "still on its way: {}", held(&w));
    back(&w, "box");
    goes_by(&w, 6 * MINUTE);
    let again: Vec<_> = w.hosted.marked().into_iter().skip(marked.len()).collect();
    assert_eq!(again, marked[marked.len() - 1..], "it, once, under the id its host knows it by");
    assert_eq!(held(&w)["step"], "received", "{}", held(&w));
    w.hosted_says(sid, HostedEvent::Taken { text: "one more thing".into() });
    w.settle();
    assert!(held(&w)["pending"].is_null() || held(&w)["pending"] == false);
}

/// Taken out of Cue while it's away: no longer tried.
#[test]
fn a_machine_removed_while_away_is_let_go() {
    let (mut w, _ssh, _) = at_work_on(&["box"]);
    away(&w, "box");
    w.relaunch();
    crate::machines::remove("box").unwrap();
    goes_by(&w, 30 * MINUTE);
    assert_eq!(w.hosted.tried_away("box"), 1);
}

/// Answered while its machine was out of reach, before Cue restarted: picked up, it asks again and your answer goes, with
/// nothing put to you twice (#2126).
#[test]
fn what_you_answered_while_its_machine_was_away_isnt_asked_again_after_a_restart() {
    let (mut w, _ssh, sids) = at_work_on(&["box"]);
    let sid = &sids[0];
    let input = json!({ "questions": [{ "question": "Which?", "options": [{ "label": "A" }, { "label": "B" }] }] });
    let ask = Ask { request_id: "r1".into(), kind: AskKind::Question, tool_name: "AskUserQuestion".into(), input, suggestions: json!([]), agent_id: String::new(), tool_use_id: "t1".into(), server: String::new(), message: String::new(), form: json!({}) };
    w.hosted_says(sid, HostedEvent::Ask(ask.clone()));
    let card = w.snapshot().card(sid)["id"].as_str().unwrap().to_string();
    away(&w, "box");
    w.hosted.connection_down(true);
    w.answer(&card, json!({ "behavior": "allow", "answers": { "Which?": "B" } }));
    crate::testing::until("the answer is handed over", || !w.hosted.answers().is_empty());
    crate::testing::until("the answer is kept", || crate::db::answer_on_way_kept(sid, "r1"));
    w.hosted.connection_down(false);
    w.relaunch();
    w.hosted.says_unheard(sid, vec![HostedEvent::Ask(ask)], false);
    goes_by(&w, MINUTE);
    back(&w, "box");
    goes_by(&w, 12 * MINUTE);
    assert!(w.snapshot().cards_of(sid).is_empty(), "{:?}", w.snapshot().cards_of(sid));
    let all = w.hosted.answers();
    assert_eq!((all.len(), all[1].1.as_str(), format!("{:?}", all[1].2)), (2, "r1", format!("{:?}", all[0].2)));
}
