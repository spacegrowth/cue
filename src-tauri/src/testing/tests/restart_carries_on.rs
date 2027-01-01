//! After Cue restarts, what was going on carries on as if it never had (#2174, from the long test's faults 1, 2 and 8):
//! a session waiting on its helper still shows as waiting on it, the lead's open question to you is still there to
//! answer with the lead still the Desk's, and the lead isn't told again about a stuck item it already knows of. Each
//! for a session on this Mac and on another machine (picked up once it answers, #2122), and for Codex and Pi leads.
//! Builds on #2073 (lines carried out once), #2125 (helpers told of once) and #2126 (the connection).

use super::desk::{desk, ends, holder, item, new_lead, sent_to};
use super::desk_unstick::you_write;
use super::helper_gone::{agent_lines, at_work, pass, row, MIN};
use super::helper_told::waits_on;
use super::hosted::takes;
use crate::hosted::{Agent, HostedEvent};
use crate::ipc::{start_session_with, StartOpts};
use crate::testing::{FakeSsh, Transcript, World, RUNS_IT};
use serde_json::Value;

/// `n` minutes go by, Cue's tick each minute (and a machine that answers again is heard from).
fn minutes(w: &World, n: u64) {
    for _ in 0..n {
        w.hub().out_of_reach_tick();
        pass(w, MIN);
    }
}

const FOOTER: &str = "Serif or sans for the footer?";

/// The lead's open question cards asking about the footer.
fn questions(w: &World, l: &str) -> Vec<Value> {
    w.snapshot().cards_of(l).into_iter().filter(|c| c["kind"] == "question" && c["tool_input"]["questions"][0]["question"] == FOOTER).cloned().collect()
}

/// Fault 1: file, helper, restart, wait 6. Both the session and its helper are still going.
#[test]
fn a_session_waiting_on_its_helper_still_waits_on_it_after_a_restart() {
    let mut w = World::new();
    let (h, project, _) = waits_on(&w, &[("a1", "Find the header", true)]);
    w.hosted.under_host(&h);
    let before = item(&desk(&w, &project), "Header").clone();
    w.relaunch();
    minutes(&w, 6);
    let s = row(&w, &h);
    assert_eq!(s["state"], "agent", "still waiting on its helper, not stopped: {s}");
    assert_eq!(s["helpers"].as_u64(), Some(1), "{s}");
    let it = item(&desk(&w, &project), "Header").clone();
    assert_eq!((it["state"].clone(), it["stopped"].as_bool().unwrap_or(false)), (before["state"].clone(), false), "its item as before: {it}");
}

/// A session whose Claude ended with Cue (not under cue-host): its helpers ended too, so it shows as stopped.
#[test]
fn a_session_whose_helper_ended_with_cue_shows_as_stopped() {
    let mut w = World::new();
    let (h, _, _) = waits_on(&w, &[("a1", "Find the header", true)]);
    w.relaunch();
    minutes(&w, 6);
    assert_eq!(w.snapshot().state(&h), "stopped");
}

/// A hosted Claude on machine "box", at its prompt waiting on a background agent that's at work, kept by cue-host.
fn waits_on_box(w: &World) -> (FakeSsh, String) {
    let ssh = FakeSsh::new();
    ssh.host("box", RUNS_IT);
    crate::machines::add("box", "").unwrap();
    let opts = StartOpts { hosted: true, perm: "auto".into(), machine: "box".into(), trust: true, ..Default::default() };
    let r = start_session_with(w.hub(), "claude", &w.home().to_string_lossy(), "go", "", &opts).unwrap();
    let sid = r["session_id"].as_str().unwrap().to_string();
    takes(w, &sid, "go");
    let log = w.hub().session_origin(&sid).unwrap().transcript_path;
    let t = Transcript::at(&log);
    t.prompt("go");
    t.background_agent("a1", "Find the header");
    agent_lines(&log, "a1", true);
    w.advance(1000);
    t.final_reply("An agent is on it.");
    ends(w, &sid, "An agent is on it.");
    assert_eq!(w.snapshot().state(&sid), "agent", "{}", row(w, &sid));
    w.hosted.under_host(&sid);
    (ssh, sid)
}

#[test]
fn on_another_machine_a_session_waiting_on_its_helper_still_waits_on_it_after_a_restart() {
    let mut w = World::new();
    let (_ssh, sid) = waits_on_box(&w);
    w.relaunch();
    minutes(&w, 6);
    assert_eq!(w.snapshot().state(&sid), "agent", "{}", row(&w, &sid));
}

#[test]
fn on_a_machine_away_over_the_restart_it_waits_on_its_helper_again_once_its_back() {
    let mut w = World::new();
    let (_ssh, sid) = waits_on_box(&w);
    w.hosted.machine_away("box", true);
    w.relaunch();
    minutes(&w, 3);
    let s = row(&w, &sid);
    assert_eq!((s["state"].as_str(), s["unheard"].as_str()), (Some("agent"), Some("connection")), "as it was, not heard from yet (fault 7): {s}");
    w.hosted.machine_away("box", false);
    minutes(&w, 6);
    assert_eq!(w.snapshot().state(&sid), "agent", "{}", row(&w, &sid));
}

/// Fault 2: lead asks, restart, wait 6. The lead kept running under cue-host, its question open; it's still there,
/// the lead shows as it did and is still the Desk's, and the question can be answered.
fn question_outlives_a_restart(mut w: World, project: &str, l: &str) {
    you_write(&w, project, l, "what's open?");
    ends(&w, l, "ASK: Serif or sans for the footer? | choices: Serif / Sans");
    assert_eq!(questions(&w, l).len(), 1, "asked");
    let state = w.snapshot().state(l);
    let lead = desk(&w, project)["lead"].clone();
    w.hosted.under_host(l);
    w.relaunch();
    minutes(&w, 6);
    let q = questions(&w, l);
    assert_eq!(q.len(), 1, "its question is still open: {:?}", w.snapshot().cards_of(l));
    assert_eq!(w.snapshot().state(l), state, "the lead shows as it did");
    assert_eq!(desk(&w, project)["lead"], lead, "still the Desk's lead");
    let id = q[0]["id"].as_str().unwrap().to_string();
    you_write(&w, project, l, "Sans");
    assert!(questions(&w, l).is_empty(), "answered: {:?}", questions(&w, l));
    assert_eq!(w.snapshot().history(&id)["outcome"], "answered in chat");
    assert!(sent_to(&w, l).iter().any(|t| t.contains("Sans")), "{:?}", sent_to(&w, l));
}

#[test]
fn the_leads_open_question_is_still_there_to_answer_after_a_restart() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    question_outlives_a_restart(w, &project, &l);
}

#[test]
fn a_codex_or_pi_leads_open_question_is_still_there_after_a_restart() {
    for agent in [Agent::Codex, Agent::Pi] {
        let w = World::new();
        let (project, l) = super::desk_pi::desk_of(&w, agent);
        question_outlives_a_restart(w, &project, &l);
    }
}

#[test]
fn a_lead_on_another_machine_still_has_its_question_open_after_a_restart() {
    let w = World::new();
    let ((_, _, project, l), _ssh) = super::desk_remote_lead::desk_led_from_box(&w);
    question_outlives_a_restart(w, &project, &l);
}

/// A question answered while Cue was down can't be: answered after it's back, it closes once.
#[test]
fn a_question_answered_once_is_gone_after_a_restart() {
    let mut w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    you_write(&w, &project, &l, "what's open?");
    ends(&w, &l, "ASK: Serif or sans for the footer? | choices: Serif / Sans");
    you_write(&w, &project, &l, "Sans");
    assert!(questions(&w, &l).is_empty());
    w.hosted.under_host(&l);
    w.relaunch();
    assert!(questions(&w, &l).is_empty(), "not back: {:?}", questions(&w, &l));
}

/// Fault 8: file, wait 25, restart, wait 25. The lead was told once the item looks stuck, and nothing new came since.
fn stuck_told_once(mut w: World, l: &str, h: &str) {
    let stuck = |w: &World| sent_to(w, l).into_iter().filter(|t| t.contains("looks stuck")).count();
    minutes(&w, 25);
    assert_eq!(stuck(&w), 1, "told once: {:?}", sent_to(&w, l));
    w.hosted.under_host(h);
    w.hosted.under_host(l);
    w.hosted.mid_turn(h, true);
    w.relaunch();
    assert_eq!(w.snapshot().state(h), "working", "picked up mid-turn: still at work");
    minutes(&w, 25);
    assert_eq!(stuck(&w), 1, "not told again after the restart: {:?}", sent_to(&w, l));
    // It moves, then goes quiet anew: that's new, and told.
    Transcript::at(w.hub().session_origin(h).unwrap().transcript_path).assistant("Still on the header.");
    pass(&w, 1000);
    minutes(&w, 25);
    assert_eq!(stuck(&w), 2, "a new quiet spell is told: {:?}", sent_to(&w, l));
}

#[test]
fn the_lead_isnt_told_again_of_a_stuck_item_after_a_restart() {
    let w = World::new();
    let (h, project, _) = at_work(&w);
    let l = w.hub().read(|st| st.desk.lead_sid(&project).map(str::to_string)).unwrap();
    stuck_told_once(w, &l, &h);
}

#[test]
fn nor_of_a_stuck_pi_or_codex_holder() {
    for agent in ["pi", "codex"] {
        let w = World::new();
        let (project, l) = super::desk_pi::desk_of(&w, Agent::Claude);
        ends(&w, &l, &format!("ITEM: Header\nROUTE: #new -> new | agent: {agent} | why: asked for"));
        let it = item(&desk(&w, &project), "Header").clone();
        let h = it["holder"]["sid"].as_str().unwrap_or_else(|| panic!("routed: {it}")).to_string();
        w.advance(1000);
        let first = sent_to(&w, &h).pop().unwrap_or_default();
        w.hosted_says(&h, HostedEvent::Taken { text: first });
        w.settle();
        Transcript::at(w.hub().session_origin(&h).unwrap().transcript_path).prompt("Header");
        stuck_told_once(w, &l, &h);
    }
}
