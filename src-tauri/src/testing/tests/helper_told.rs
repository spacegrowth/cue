//! A helper its session stopped leaves the stuck check at once, and one that really goes quiet is told about once
//! (#2125, building on #2049): a stopped background agent or teammate is matched by who it is (its id, or a
//! teammate's name), never its description; what Cue already said outlives the session's own turns and a restart;
//! once the session has answered, it isn't left waiting on that helper for good; a helper that writes again and goes
//! quiet anew may be told once more, after a longer wait; every such notice says no reply is needed.

use super::desk::{ends, sent_to};
use super::helper_gone::{agent_lines, at_work, pass, row, stalled, MIN};
use super::team::{lead, mate, says};
use crate::hosted::HostedEvent;
use crate::sessions::quiet::QUIET_MS;
use crate::testing::{Transcript, World};
use serde_json::json;

fn stuck_notices(w: &World, sid: &str) -> Vec<String> {
    sent_to(w, sid).into_iter().filter(|t| t.contains("looks stuck")).collect()
}

/// A holder waiting at its prompt on background agents `(id, description, a tool call open)`: (holder, project, log).
pub(super) fn waits_on(w: &World, agents: &[(&str, &str, bool)]) -> (String, String, String) {
    let (h, project, log) = at_work(w);
    for (id, desc, open) in agents {
        Transcript::at(&log).background_agent(id, desc);
        agent_lines(&log, id, *open);
    }
    w.advance(1000);
    Transcript::at(&log).final_reply("Agents are on it.");
    ends(w, &h, "Agents are on it.");
    assert_eq!(w.snapshot().state(&h), "agent");
    (h, project, log)
}

#[test]
fn a_background_agent_its_session_stopped_leaves_the_stuck_check_the_count_and_the_card_at_once() {
    let w = World::new();
    let (h, project, log) = waits_on(&w, &[("a1", "Finish save cards", false)]);
    pass(&w, MIN);
    assert_eq!(row(&w, &h)["helpers"].as_u64(), Some(1));
    // Asked to, it stops its agent in a turn of its own, and says so.
    w.hosted_says(&h, HostedEvent::Taken { text: "stop it".into() });
    w.settle();
    Transcript::at(&log).task_stop("a1", "a1", "Finish save cards");
    Transcript::at(&log).final_reply("Stopped it.");
    ends(&w, &h, "Stopped it.");
    let s = row(&w, &h);
    assert_eq!(s["helpers"].as_u64().unwrap_or(0), 0, "stopped: nothing to wait on: {s}");
    assert_ne!(s["state"], "agent", "not left waiting on a stopped agent: {s}");
    pass(&w, 30 * MIN);
    assert!(stuck_notices(&w, &h).is_empty(), "a stopped agent is never called stuck: {:?}", sent_to(&w, &h));
    assert!(!stalled(&w, &project), "its item doesn't stall on it");
}

#[test]
fn of_two_agents_with_the_same_description_the_stopped_one_goes_and_the_one_at_work_is_still_judged() {
    let w = World::new();
    let (h, _, log) = waits_on(&w, &[("a1", "Finish save cards", false), ("a2", "Finish save cards", false)]);
    pass(&w, MIN);
    assert_eq!(row(&w, &h)["helpers"].as_u64(), Some(2));
    Transcript::at(&log).task_stop("a1", "a1", "Finish save cards");
    pass(&w, 1000);
    assert_eq!(row(&w, &h)["helpers"].as_u64(), Some(1), "only the stopped one went");
    assert_eq!(w.snapshot().state(&h), "agent", "still waiting on the other");
    // The other is truly stuck: still reported, once.
    pass(&w, 16 * MIN);
    assert_eq!(stuck_notices(&w, &h).len(), 1, "{:?}", sent_to(&w, &h));
}

#[test]
fn a_teammate_stopped_by_its_name_is_matched_by_who_it_is() {
    let w = World::new();
    let (h, project, log) = at_work(&w);
    let t = Transcript::at(&log);
    t.tool_use("call-a1", "Agent", json!({"description": "Finish save cards", "name": "cards-3", "prompt": "finish", "run_in_background": true}));
    t.entry(json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "call-a1", "content": "Spawned"}]},
        "toolUseResult": {"status": "teammate_spawned", "agentId": "a1", "name": "cards-3", "description": "Finish save cards"}}));
    agent_lines(&log, "a1", false);
    w.advance(1000);
    t.final_reply("cards-3 is on it.");
    ends(&w, &h, "cards-3 is on it.");
    pass(&w, MIN);
    assert_eq!(row(&w, &h)["helpers"].as_u64(), Some(1));
    t.task_stop("cards-3", "a1", "Finish save cards");
    pass(&w, 1000);
    pass(&w, 20_000);
    assert_eq!(row(&w, &h)["helpers"].as_u64().unwrap_or(0), 0);
    pass(&w, 30 * MIN);
    assert!(stuck_notices(&w, &h).is_empty());
    assert!(!stalled(&w, &project));
}

#[test]
fn a_quiet_agent_is_told_about_once_says_no_reply_is_needed_and_once_answered_isnt_waited_on_for_good() {
    let w = World::new();
    let (h, project, _) = waits_on(&w, &[("a1", "Find the header", false)]);
    pass(&w, 16 * MIN);
    let told = stuck_notices(&w, &h);
    assert_eq!(told.len(), 1, "{:?}", sent_to(&w, &h));
    assert!(told[0].contains("No reply needed"), "{}", told[0]);
    assert!(stalled(&w, &project), "its item stalls meanwhile");
    // The notice wakes it (a turn of its own), and back at its prompt it is not told again.
    w.hosted_says(&h, HostedEvent::Taken { text: told[0].clone() });
    w.settle();
    ends(&w, &h, "Noted; carrying on without it.");
    for _ in 0..10 {
        pass(&w, MIN);
    }
    assert_eq!(stuck_notices(&w, &h).len(), 1, "told once: {:?}", sent_to(&w, &h));
    pass(&w, 20_000);
    let s = row(&w, &h);
    assert_ne!(s["state"], "agent", "answered: not left waiting on it for good: {s}");
    assert_eq!(s["helpers_stuck_ms"].as_u64().unwrap_or(0), 0, "{s}");
    assert!(!stalled(&w, &project), "nor its item stalled on it");
}

#[test]
fn an_agent_that_writes_again_and_goes_quiet_anew_is_told_once_more_after_a_longer_wait() {
    let w = World::new();
    let (h, _, log) = waits_on(&w, &[("a1", "Find the header", false)]);
    pass(&w, 16 * MIN);
    assert_eq!(stuck_notices(&w, &h).len(), 1);
    // It writes again (it was only slow), then goes quiet anew.
    agent_lines(&log, "a1", false);
    pass(&w, MIN);
    pass(&w, QUIET_MS + MIN);
    assert_eq!(stuck_notices(&w, &h).len(), 1, "not again after one more quiet spell of the same length");
    pass(&w, QUIET_MS);
    assert_eq!(stuck_notices(&w, &h).len(), 2, "told once more, after a longer wait: {:?}", sent_to(&w, &h));
}

#[test]
fn what_was_told_outlives_a_cue_restart() {
    let mut w = World::new();
    let (h, _, _) = waits_on(&w, &[("a1", "Find the header", false)]);
    w.hosted.under_host(&h);
    pass(&w, 16 * MIN);
    assert_eq!(stuck_notices(&w, &h).len(), 1);
    w.relaunch();
    for _ in 0..5 {
        pass(&w, MIN);
    }
    assert_eq!(stuck_notices(&w, &h).len(), 1, "not told again after the restart: {:?}", sent_to(&w, &h));
}

/// A teammate of a hosted lead, at work, then stopped by its lead's TaskStop (by its name): off the team's stuck check.
#[test]
fn a_hosted_leads_teammate_it_stopped_leaves_the_quiet_check_at_once() {
    let w = World::new();
    let sid = lead(&w, "two parts");
    says(&w, &sid, [
        HostedEvent::ToolCall { id: "toolu_A".into(), name: "Agent".into(), input: json!({ "name": "cards-3", "description": "Finish save cards", "prompt": "do it", "run_in_background": true }), agent: None },
        HostedEvent::Task { what: "task_started".into(), detail: json!({ "subtype": "task_started", "tool_use_id": "toolu_A", "task_id": "agentA", "task_type": "local_agent" }) },
        HostedEvent::ToolCall { id: "toolu_B".into(), name: "Agent".into(), input: json!({ "name": "cards-4", "description": "Finish save cards", "prompt": "do it", "run_in_background": true }), agent: None },
        HostedEvent::Task { what: "task_started".into(), detail: json!({ "subtype": "task_started", "tool_use_id": "toolu_B", "task_id": "agentB", "task_type": "local_agent" }) },
        HostedEvent::TurnEnded { text: "On it.".into(), failed: false, cost_usd: 0.0, unprompted: false },
    ]);
    let result = json!({"message": "Successfully stopped task: agentA (Finish save cards)", "task_id": "agentA", "task_type": "local_agent", "command": "Finish save cards"});
    says(&w, &sid, [
        HostedEvent::ToolCall { id: "s1".into(), name: "TaskStop".into(), input: json!({ "task_id": "cards-3" }), agent: None },
        HostedEvent::ToolResult { id: "s1".into(), output: json!(result.to_string()), failed: false, agent: None },
    ]);
    let stopped = mate(&w, &sid, "cards-3")["state"].as_str().unwrap_or_default().to_string();
    assert!(stopped == "stopped" || stopped == "aside", "matched by who it is, and off the crew's work: {stopped}");
    assert_eq!(mate(&w, &sid, "cards-4")["state"], "working", "the other, with the same description, is at work");
    let from = mate(&w, &sid, "cards-4")["step_ms"].as_u64().unwrap();
    w.hub().team_quiet_check(from + QUIET_MS);
    let nudges: Vec<String> = sent_to(&w, &sid).into_iter().filter(|t| t.contains("has been quiet")).collect();
    assert_eq!(nudges.len(), 1, "only the one at work: {nudges:?}");
    assert!(nudges[0].contains("cards-4") && nudges[0].contains("No reply needed"), "{}", nudges[0]);
}

/// A session on another machine (its log a copy here): its stopped agent leaves the count the same way, and one that
/// goes quiet is marked, never told (Cue never types into a terminal unasked).
#[test]
fn a_session_on_another_machine_drops_its_stopped_agent_the_same_way() {
    let w = World::new();
    let a = w.session("m2125").claude().on_machine("box2125");
    a.started();
    a.prompt("find the header");
    let log = w.hub().session_origin("m2125").unwrap().transcript_path;
    let t = Transcript::at(&log);
    t.background_agent("a1", "Finish save cards");
    t.background_agent("a2", "Finish save cards");
    agent_lines(&log, "a1", false);
    agent_lines(&log, "a2", true);
    t.final_reply("Agents are on it.");
    a.stop("Agents are on it.");
    w.settle();
    pass(&w, MIN);
    assert_eq!(row(&w, "m2125")["helpers"].as_u64(), Some(2), "{}", row(&w, "m2125"));
    t.task_stop("a1", "a1", "Finish save cards");
    pass(&w, 1000);
    assert_eq!(row(&w, "m2125")["helpers"].as_u64(), Some(1), "the stopped one went, by its id");
    pass(&w, 30 * MIN);
    assert_eq!(row(&w, "m2125")["helpers_stuck_ms"].as_u64().unwrap_or(0), 0, "the other is in a long tool call: at work");
    assert!(sent_to(&w, "m2125").is_empty());
}

/// Stopped, then replaced by another with the same description: the first's watch ends with its stop, and the
/// replacement is judged on its own (told once, by its own silence).
#[test]
fn a_stopped_agent_replaced_by_another_is_no_longer_watched_and_the_replacement_is_watched_on_its_own() {
    let w = World::new();
    let (h, _, log) = waits_on(&w, &[("a1", "Finish save cards", false)]);
    pass(&w, 16 * MIN);
    assert_eq!(stuck_notices(&w, &h).len(), 1);
    // It stops the first and starts a replacement in the turn the notice woke.
    w.hosted_says(&h, HostedEvent::Taken { text: stuck_notices(&w, &h)[0].clone() });
    w.settle();
    let t = Transcript::at(&log);
    t.task_stop("a1", "a1", "Finish save cards");
    t.background_agent("a3", "Finish save cards");
    agent_lines(&log, "a3", false);
    t.final_reply("Replaced it.");
    ends(&w, &h, "Replaced it.");
    assert_eq!(row(&w, &h)["helpers"].as_u64(), Some(1), "only the replacement: {}", row(&w, &h));
    assert_eq!(w.snapshot().state(&h), "agent");
    for _ in 0..10 {
        pass(&w, MIN);
    }
    assert_eq!(stuck_notices(&w, &h).len(), 1, "nothing about the stopped one, nor the replacement while it's new");
    pass(&w, 7 * MIN);
    assert_eq!(stuck_notices(&w, &h).len(), 2, "the replacement, quiet on its own, is told of once: {:?}", sent_to(&w, &h));
    for _ in 0..10 {
        pass(&w, MIN);
    }
    assert_eq!(stuck_notices(&w, &h).len(), 2);
}

/// The long test's case (#2128, seed 65): told about a first quiet agent, the session has a second that then goes quiet
/// too. The notice names only the second (the first was told of this spell), at the second's own first threshold.
#[test]
fn a_second_agent_gone_quiet_is_told_of_by_itself_and_the_first_is_never_named_again() {
    let w = World::new();
    let (h, _, log) = waits_on(&w, &[("a1", "Review the cards", false)]);
    pass(&w, 16 * MIN);
    let told = stuck_notices(&w, &h);
    assert_eq!(told.len(), 1);
    assert!(told[0].contains("Review the cards"), "{}", told[0]);
    // A second agent of its starts (it hasn't answered the first notice), works a little, then goes quiet.
    Transcript::at(&log).background_agent("a2", "Save the cards");
    agent_lines(&log, "a2", false);
    for _ in 0..14 {
        pass(&w, MIN);
    }
    assert_eq!(stuck_notices(&w, &h).len(), 1, "the second isn't quiet long enough yet");
    pass(&w, 2 * MIN);
    let told = stuck_notices(&w, &h);
    assert_eq!(told.len(), 2, "the second, quiet its own full spell, is told of: {:?}", sent_to(&w, &h));
    assert!(told[1].contains("Save the cards") && !told[1].contains("Review the cards"), "names only the one not told of yet: {}", told[1]);
    // Each once per quiet spell, a restart included.
    for _ in 0..20 {
        pass(&w, MIN);
    }
    assert_eq!(stuck_notices(&w, &h).len(), 2, "{:?}", sent_to(&w, &h));
}

/// The same after a restart between the two: what the first notice said is still known.
#[test]
fn a_second_agent_gone_quiet_after_a_restart_is_told_of_by_itself() {
    let mut w = World::new();
    let (h, _, log) = waits_on(&w, &[("a1", "Review the cards", false)]);
    w.hosted.under_host(&h);
    pass(&w, 16 * MIN);
    assert_eq!(stuck_notices(&w, &h).len(), 1);
    w.relaunch();
    Transcript::at(&log).background_agent("a2", "Save the cards");
    agent_lines(&log, "a2", false);
    for _ in 0..18 {
        pass(&w, MIN);
    }
    let told = stuck_notices(&w, &h);
    assert_eq!(told.len(), 2, "{:?}", sent_to(&w, &h));
    assert!(told[1].contains("Save the cards") && !told[1].contains("Review the cards"), "{}", told[1]);
}

/// The same for a hosted lead's teammates: told of a first quiet one, a second gone quiet later is named by itself,
/// and neither again for the same spell.
#[test]
fn a_second_teammate_gone_quiet_is_named_by_itself_and_the_first_is_not_named_again() {
    let w = World::new();
    let sid = lead(&w, "two parts");
    let start = |call: &str, id: &str, name: &str| vec![
        HostedEvent::ToolCall { id: call.into(), name: "Agent".into(), input: json!({ "name": name, "description": "Finish save cards", "prompt": "do it", "run_in_background": true }), agent: None },
        HostedEvent::Task { what: "task_started".into(), detail: json!({ "subtype": "task_started", "tool_use_id": call, "task_id": id, "task_type": "local_agent" }) },
        HostedEvent::ToolResult { id: format!("{call}-r"), output: json!("ok"), failed: false, agent: Some(call.into()) },
    ];
    says(&w, &sid, start("toolu_A", "agentA", "cards-3"));
    says(&w, &sid, [HostedEvent::TurnEnded { text: "On it.".into(), failed: false, cost_usd: 0.0, unprompted: false }]);
    let nudges = |w: &World| sent_to(w, &sid).into_iter().filter(|t| t.contains("has been quiet")).collect::<Vec<_>>();
    let a = mate(&w, &sid, "cards-3")["step_ms"].as_u64().unwrap();
    w.hub().team_quiet_check(a + QUIET_MS);
    assert_eq!(nudges(&w).len(), 1);
    w.advance(10 * MIN);
    says(&w, &sid, start("toolu_B", "agentB", "cards-4"));
    let b = mate(&w, &sid, "cards-4")["step_ms"].as_u64().unwrap();
    w.hub().team_quiet_check(b + QUIET_MS);
    let all = nudges(&w);
    assert_eq!(all.len(), 2, "{all:?}");
    assert!(all[1].contains("cards-4") && !all[1].contains("cards-3"), "{}", all[1]);
    w.hub().team_quiet_check(b + QUIET_MS + 5 * MIN);
    assert_eq!(nudges(&w).len(), 2, "each once a spell");
}
