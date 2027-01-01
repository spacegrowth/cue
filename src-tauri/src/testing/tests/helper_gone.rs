//! A Desk item's holder that handed its work to an agent which died, went quiet or ended with its process (#2049, from
//! #2045's report): its line says so in a few words instead of "Waiting on …" or "Delegating …" for good, its item
//! stalls or stops as it should, and it's told. An agent that is really at work (a long tool call open, lines still
//! coming) is never called stuck.

use super::desk::{desk, ends, holder, item, new_lead, sent_to};
use crate::hosted::HostedEvent;
use crate::testing::{Transcript, World};
use serde_json::{json, Value};

pub(super) const MIN: u64 = 60_000;

/// A holder at work on item "Header", its prompt taken: (holder, project, its log).
pub(super) fn at_work(w: &World) -> (String, String, String) {
    let (h, project) = holder(w);
    let l = new_lead(w, &project);
    ends(w, &l, "ITEM: Header\nROUTE: #new -> cue-teams | why: it knows");
    let id = item(&desk(w, &project), "Header")["id"].as_str().unwrap().to_string();
    w.advance(1000);
    w.hosted_says(&h, HostedEvent::Taken { text: format!("Desk item #{id}: Header") });
    w.settle();
    let log = w.hub().session_origin(&h).unwrap().transcript_path;
    Transcript::at(&log).prompt("Header");
    (h, project, log)
}

/// Agent `id`'s own log, as Claude Code keeps it beside its session's.
pub(super) fn agent_log(log: &str, id: &str) -> Transcript {
    Transcript::at(crate::logs::steps::helper_path_for_test(log, id).unwrap())
}

/// Agent `id` searched and got its result back (`open`: and then started another call, its result not in yet).
pub(super) fn agent_lines(log: &str, id: &str, open: bool) {
    let a = agent_log(log, id);
    a.entry(json!({"type": "user", "isSidechain": true, "agentId": id, "message": {"role": "user", "content": "find the header"}}));
    a.entry(json!({"type": "assistant", "isSidechain": true, "agentId": id, "message": {"content": [{"type": "tool_use", "id": "g1", "name": "Grep", "input": {"pattern": "header"}}]}}));
    a.entry(json!({"type": "user", "isSidechain": true, "agentId": id, "message": {"content": [{"type": "tool_result", "tool_use_id": "g1", "content": "Found 2 files"}]}}));
    if open {
        a.entry(json!({"type": "assistant", "isSidechain": true, "agentId": id, "message": {"content": [{"type": "tool_use", "id": "b1", "name": "Bash", "input": {"command": "cargo test"}}]}}));
    }
}

pub(super) fn pass(w: &World, ms: u64) {
    w.advance(ms);
    w.tick(false);
}

pub(super) fn row(w: &World, sid: &str) -> Value {
    w.snapshot().session(sid).clone()
}

/// Its item stalled by now (its act's `stalls_at` passed).
pub(super) fn stalled(w: &World, project: &str) -> bool {
    let stalls = item(&desk(w, project), "Header")["act"]["stalls_at"].as_u64().unwrap_or(0);
    stalls != 0 && stalls <= crate::clock::now_ms()
}

/// Case 1: its turn ended waiting on a background agent that then went quiet with nothing open.
fn waits_on_background_agent(w: &World, open: bool) -> (String, String) {
    let (h, project, log) = at_work(w);
    Transcript::at(&log).background_agent("a1", "Find the header");
    agent_lines(&log, "a1", open);
    w.advance(1000);
    ends(w, &h, "An agent is finding the header.");
    assert_eq!(w.snapshot().state(&h), "agent", "at its prompt, waiting on its agent");
    (h, project)
}

#[test]
fn a_background_agent_that_went_quiet_is_said_to_look_stuck_its_item_stalls_and_its_session_is_told() {
    let w = World::new();
    let (h, project) = waits_on_background_agent(&w, false);
    pass(&w, 10 * MIN);
    assert_eq!(row(&w, &h)["helpers_stuck_ms"].as_u64().unwrap_or(0), 0, "not quiet long enough yet");
    assert!(!stalled(&w, &project));
    pass(&w, 6 * MIN);
    let s = row(&w, &h);
    assert!(s["helpers_stuck_ms"].as_u64().unwrap_or(0) > 0, "its agent looks stuck: {s}");
    assert!(stalled(&w, &project), "its item stalls: {}", item(&desk(&w, &project), "Header"));
    let told: Vec<String> = sent_to(&w, &h).into_iter().filter(|t| t.contains("looks stuck")).collect();
    assert_eq!(told.len(), 1, "its session is told: {:?}", sent_to(&w, &h));
    assert!(told[0].contains("Find the header"), "{}", told[0]);
    // Still quiet: told once.
    pass(&w, 5 * MIN);
    assert_eq!(sent_to(&w, &h).iter().filter(|t| t.contains("looks stuck")).count(), 1);
}

#[test]
fn a_background_agent_in_a_long_tool_call_is_never_said_to_look_stuck() {
    let w = World::new();
    let (h, project) = waits_on_background_agent(&w, true);
    pass(&w, 40 * MIN);
    assert_eq!(row(&w, &h)["helpers_stuck_ms"].as_u64().unwrap_or(0), 0, "a long tool call is work");
    assert!(!stalled(&w, &project), "its item doesn't stall while its agent works");
    assert!(sent_to(&w, &h).iter().all(|t| !t.contains("looks stuck")));
}

/// Case 2: mid-turn, handed to an agent it waits for (an Agent call not in the background).
fn delegating(w: &World, open: bool) -> (String, String) {
    let (h, project, log) = at_work(w);
    Transcript::at(&log).tool_use("call-f1", "Agent", json!({"description": "Find the header", "prompt": "find the header", "subagent_type": "Explore"}));
    agent_lines(&log, "f1", open);
    w.hub().refresh_activity();
    assert!(row(w, &h)["doing"].as_str().unwrap_or("").starts_with("Delegating"), "{}", row(w, &h));
    (h, project)
}

#[test]
fn a_foreground_agent_that_died_or_keeps_retrying_is_said_to_look_stuck_and_its_item_stalls() {
    let w = World::new();
    let (h, project) = delegating(&w, false);
    pass(&w, 10 * MIN);
    assert_eq!(row(&w, &h)["stuck_ms"].as_u64().unwrap_or(0), 0, "not quiet long enough yet");
    pass(&w, 6 * MIN);
    let s = row(&w, &h);
    assert_eq!(s["state"], "working");
    assert!(s["stuck_ms"].as_u64().unwrap_or(0) > 0, "Delegating, its agent silent: stuck: {s}");
    assert!(stalled(&w, &project), "its item stalls: {}", item(&desk(&w, &project), "Header"));
}

#[test]
fn a_foreground_agent_in_a_long_tool_call_is_never_said_to_look_stuck() {
    let w = World::new();
    let (h, project) = delegating(&w, true);
    pass(&w, 40 * MIN);
    assert_eq!(row(&w, &h)["stuck_ms"].as_u64().unwrap_or(0), 0, "a long tool call is work");
    assert!(!stalled(&w, &project));
}

#[test]
fn agents_that_ended_with_their_sessions_process_leave_it_stopped_saying_so() {
    let w = World::new();
    let (h, project) = waits_on_background_agent(&w, true);
    pass(&w, MIN);
    assert_eq!(w.snapshot().state(&h), "agent");
    // Its Claude goes (killed, crashed): its agents ran inside it, so they went too, though no notice says so.
    w.hosted.exits(&h);
    pass(&w, 1000);
    pass(&w, 20_000);
    let s = row(&w, &h);
    assert_ne!(s["state"], "agent", "nothing to wait on: {s}");
    assert_eq!(s["helpers"].as_u64().unwrap_or(0), 0, "{s}");
    let card = w.snapshot().card(&h)["message"].as_str().unwrap_or_default().to_string();
    assert_eq!(card, "Stopped: its agents ended with Claude");
    let it = item(&desk(&w, &project), "Header").clone();
    assert_eq!(it["stopped"].as_bool(), Some(true), "its item stopped: {it}");
}

/// #2045's probe for case 2, as it was written there: a hosted lead mid-turn "Delegating: …" to an agent whose own log
/// went silent on a result 30 minutes ago reads as stuck.
#[test]
fn probe_crew_dead_foreground_agent_lead_never_stuck() {
    use super::hosted::running;
    let side = |kind: &str, content: Value| json!({"type": kind, "isSidechain": true, "agentId": "a1", "message": {"role": kind, "content": content}});
    let w = World::new();
    let sid = running(&w, "review it");
    let log = w.hub().session_origin(&sid).unwrap().transcript_path;
    Transcript::at(&log).tool_use("t1", "Agent", json!({"description": "Review the change", "prompt": "review it", "subagent_type": "general-purpose"}));
    let a = agent_log(&log, "a1");
    a.entry(side("user", json!("review it")));
    a.entry(side("assistant", json!([{"type": "tool_use", "id": "h1", "name": "Read", "input": {"file_path": "/p/a.rs"}}])));
    a.entry(side("user", json!([{"type": "tool_result", "tool_use_id": "h1", "content": "text"}])));
    w.tick(false);
    let o = w.hub().session_origin(&sid).unwrap();
    w.hub().event(o, "doing", "Delegating: Review the change".into(), vec![], "");
    w.settle();
    w.advance(30 * 60_000);
    w.tick(false);
    let (doing, stuck) = w.hub().read(|st| st.sessions.get(&sid).map(|s| (s.doing.clone(), s.stuck_ms)).unwrap());
    assert!(doing.starts_with("Delegating"), "{doing}");
    assert!(stuck > 0, "30 minutes with no line from the lead or its agent: SHOULD read stuck");
}
