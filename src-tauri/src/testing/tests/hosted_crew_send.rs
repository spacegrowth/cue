//! #1675: Send now (⌘↵, or a kept message's button) to a hosted session mid-turn while its crew works. Claude Code ends
//! a session's background agents with a turn an interrupt stops, so Cue's stop to send would stop the crew too: the
//! message is handed over into the turn instead (Claude reads it at its next step), and nothing is stopped.

use super::hosted::{running, turn_ends};
use crate::hosted::HostedEvent;
use crate::testing::World;
use serde_json::json;

/// Claude's list of `sid`'s background tasks: `agents` agents at work (and a shell command, which isn't one).
fn tasks_at_work(w: &World, sid: &str, agents: usize) {
    let mut tasks: Vec<_> = (0..agents).map(|i| json!({ "task_id": format!("a{i}"), "task_type": "local_agent", "description": "crew" })).collect();
    tasks.push(json!({ "task_id": "b1", "task_type": "local_bash", "description": "npm test" }));
    w.hosted_says(sid, HostedEvent::Task { what: "background_tasks_changed".into(), detail: json!({ "tasks": tasks }) });
    w.settle();
}

#[test]
fn send_now_mid_turn_with_a_background_agent_at_work_goes_in_and_stops_nothing() {
    let w = World::new();
    let sid = running(&w, "build it with a helper");
    // A background agent with no name (no crew row): Claude's own list says it's at work.
    w.hosted_says(&sid, HostedEvent::ToolCall { id: "call-1".into(), name: "Agent".into(), input: json!({ "description": "Step 1", "run_in_background": true, "prompt": "do step 1" }), agent: None });
    tasks_at_work(&w, &sid, 1);
    assert_eq!(w.snapshot().state(&sid), "working", "its own turn goes on");
    let said = w.send_now(&sid, "/model opus");
    assert!(w.hosted.interrupted().is_empty(), "its turn isn't stopped, so its agent goes on: {:?}", w.hosted.interrupted());
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), "/model opus".to_string())), "handed over into its turn: {said}");
    assert!(w.snapshot().session(&sid)["held"].is_null(), "not kept for the turn's end");
}

#[test]
fn send_now_on_a_kept_message_while_a_crew_member_works_goes_in_and_stops_nothing() {
    let w = World::new().keeps_till_turn_end();
    let sid = running(&w, "build it with a teammate");
    w.hosted_says(&sid, HostedEvent::ToolCall { id: "call-1".into(), name: "Agent".into(), input: json!({ "name": "parser", "description": "Parser", "run_in_background": true, "prompt": "build the parser" }), agent: None });
    w.hosted_says(&sid, HostedEvent::Task { what: "task_started".into(), detail: json!({ "task_type": "local_agent", "tool_use_id": "call-1", "task_id": "a1" }) });
    w.settle();
    w.send_to(&sid, "do this next");
    assert_eq!(w.snapshot().session(&sid)["held"]["text"], "do this next", "mid-turn, kept as ever");
    w.hub().send_held(&sid, true).unwrap();
    assert!(w.hosted.interrupted().is_empty(), "its crew member isn't stopped: {:?}", w.hosted.interrupted());
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), "do this next".to_string())), "handed over into its turn");
    assert!(w.snapshot().session(&sid)["held"].is_null(), "no longer kept: it has it");
}

#[test]
fn once_its_agents_are_done_send_now_stops_the_turn_as_before() {
    let w = World::new();
    let sid = running(&w, "build it with a helper");
    tasks_at_work(&w, &sid, 1);
    tasks_at_work(&w, &sid, 0);
    let before = w.hosted.sent().len();
    w.send_now(&sid, "stop and do this");
    assert_eq!(w.hosted.interrupted(), [sid.clone()], "nothing left to stop with it: its turn is stopped");
    assert_eq!(w.hosted.sent().len(), before, "kept until that turn ends");
    turn_ends(&w, &sid, "");
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), "stop and do this".to_string())));
}
