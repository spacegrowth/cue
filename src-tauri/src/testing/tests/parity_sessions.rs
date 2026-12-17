//! A session's life on each agent where no other test checked it (#1714, tests/parity/sessions.mjs): Claude's model at
//! + New and by /model, its keep note, its search and delete, a hand-off on its model; Pi and Codex parked, resumed and
//! restarted, a Codex moved to a terminal, a Pi's messages while it compacts and its hand-off, and Pi and Codex
//! sessions closing cold.

use super::hosted::{started, turn_ends};
use super::hosted_agents::started_as;
use crate::hosted::{Agent, HostedEvent, Start};
use crate::ipc::{move_to_terminal_now, park, restart_session_now, resume_older, resume_parked_session};
use crate::testing::{Transcript, World};
use serde_json::json;

const DAY: u64 = 24 * 3_600_000;

/// A hosted session of `agent` at the end of its first turn: its id.
fn idle_as(w: &World, agent: &str) -> String {
    let sid = started_as(w, agent);
    w.hosted_says(&sid, HostedEvent::TurnStarted);
    turn_ends(w, &sid, "Done.");
    sid
}

#[test]
fn a_claude_started_by_new_runs_on_the_model_picked() {
    let w = World::new();
    let sid = started(&w, "");
    let l = w.hosted.launched().last().cloned().unwrap();
    assert_eq!((l.agent, l.start), (Agent::Claude, Start::New(sid)));
    assert!(l.args.windows(2).any(|a| a == ["--model", "opus"]), "the Model row's pick on Claude's command line: {:?}", l.args);
}

#[test]
fn a_claudes_model_changes_mid_session_by_its_own_model_command() {
    let w = World::new();
    let sid = started(&w, "");
    w.hosted_says(&sid, HostedEvent::TurnStarted);
    turn_ends(&w, &sid, "Done.");
    w.send_to(&sid, "/model sonnet");
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), "/model sonnet".to_string())), "Claude Code switches its model itself");
    assert_eq!(w.hosted.launched().len(), 1, "no restart for it");
}

#[test]
fn a_claudes_compact_keeps_what_its_note_says() {
    let w = World::new();
    let sid = idle_as(&w, "claude");
    w.hub().session_command_line(&sid, "/compact Keep: the plan").unwrap();
    assert_eq!(w.hosted.sent().last(), Some(&(sid, "/compact Keep: the plan".to_string())), "Claude Code's own /compact, with the note");
}

#[test]
fn an_older_claude_conversation_is_found_by_its_name_and_resumed_hosted() {
    let w = World::new();
    let (sid, dir) = ("old-claude-1", w.home().join("shop"));
    std::fs::create_dir_all(&dir).unwrap();
    let log = crate::live::claude_transcript_path(&dir.to_string_lossy(), sid);
    Transcript::at(&log)
        .entry(json!({"type": "user", "cwd": dir.to_string_lossy(), "message": {"content": "make the invoices page faster"}}))
        .assistant("Faster now.")
        .entry(json!({"type": "custom-title", "customTitle": "invoices-speed"}))
        .entry(json!({"type": "last-prompt", "lastPrompt": "make the invoices page faster"}));
    let projects = log.parent().unwrap().parent().unwrap();
    crate::logs::archive::refresh_from(projects, &w.home().join("no-pi-here"), &w.home().join("no-codex-here"));
    let found = crate::logs::archive::find("invoices", &Default::default(), 20);
    let hit = found.iter().find(|r| r["session_id"] == sid).unwrap_or_else(|| panic!("{found:?}"));
    assert_eq!((hit["harness"].as_str(), hit["name"].as_str()), (Some("claude"), Some("invoices-speed")));
    resume_older(w.hub(), sid).unwrap();
    let l = w.hosted.launched().last().cloned().expect("resumed hosted");
    assert_eq!((l.agent, l.start), (Agent::Claude, Start::Resume(sid.into())));
    let o = w.hub().session_origin(sid).unwrap();
    assert!(o.hosted && o.harness == "claude", "{o:?}");
}

#[test]
fn deleting_a_claude_session_removes_its_conversation_file() {
    let w = World::new();
    let sid = idle_as(&w, "claude");
    let file = std::path::PathBuf::from(w.hub().session_origin(&sid).unwrap().transcript_path);
    Transcript::at(&file).prompt("hi").assistant("Hi.");
    assert!(file.is_file());
    assert_eq!(crate::ipc::delete(w.hub(), &sid).unwrap(), "Deleted");
    assert!(!file.exists(), "its conversation file went with it");
}

#[test]
fn a_claude_handed_off_goes_on_on_its_model() {
    let w = World::new();
    let sid = idle_as(&w, "claude");
    Transcript::at(w.hub().session_origin(&sid).unwrap().transcript_path).cached_reply(60_000, 50_000, 3600);
    crate::ipc::handoff_fresh_now(w.hub(), &sid).unwrap();
    w.settle();
    let l = w.hosted.launched().pop().unwrap();
    assert_eq!(l.agent, Agent::Claude);
    assert!(l.args.windows(2).any(|a| a == ["--model", "claude-opus-5-5"]), "the model its log says it ran on: {:?}", l.args);
}

#[test]
fn a_pi_handed_off_goes_on_on_its_model() {
    let w = World::new();
    let sid = idle_as(&w, "pi");
    let log = crate::testing::pi_log(&sid);
    std::fs::create_dir_all(log.parent().unwrap()).unwrap();
    let lines = [
        json!({ "type": "session", "version": 3, "id": sid, "cwd": w.home() }),
        json!({ "type": "model_change", "provider": "openai-codex", "modelId": "gpt-5.4" }),
    ];
    std::fs::write(&log, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
    let path = log.to_string_lossy().into_owned();
    w.hub().write(|st| st.sessions.get_mut(&sid).unwrap().origin.transcript_path = path);
    crate::ipc::handoff_fresh_now(w.hub(), &sid).unwrap();
    w.settle();
    let l = w.hosted.launched().pop().unwrap();
    assert_eq!(l.agent, Agent::Pi);
    let on = format!("{} {}", l.args.join(" "), l.model.unwrap_or_default());
    assert!(on.contains("openai-codex/gpt-5.4"), "the model its conversation used, not Pi's default: {on}");
}

/// Parked, resumed from Parked, then restarted: each time the same conversation, hosted, by the same agent.
fn parks_resumes_and_restarts(agent: &str, as_agent: Agent) {
    let w = World::new();
    let sid = idle_as(&w, agent);
    park(w.hub(), &sid).unwrap();
    w.settle();
    assert!(w.hub().parked(&sid).is_some(), "under Parked");
    assert!(w.hosted.closed().contains(&sid), "its {agent} stopped");
    resume_parked_session(w.hub(), &sid, "pick it up").unwrap();
    let l = w.hosted.launched().last().cloned().unwrap();
    assert_eq!((l.agent, l.start), (as_agent, Start::Resume(sid.clone())), "hosted it was, hosted it stays");
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), "pick it up".to_string())));
    turn_ends(&w, &sid, "Picked up.");
    let before = w.hosted.launched().len();
    restart_session_now(w.hub(), &sid).unwrap();
    w.settle();
    let l = w.hosted.launched().last().cloned().unwrap();
    assert_eq!(w.hosted.launched().len(), before + 1, "started again");
    assert_eq!((l.agent, l.start), (as_agent, Start::Resume(sid.clone())));
    let o = w.hub().session_origin(&sid).unwrap();
    assert!(o.hosted && o.harness == agent, "{o:?}");
    assert!(w.launcher.launched().is_empty(), "no terminal");
}

#[test]
fn a_pi_parks_resumes_and_restarts_on_its_conversation() {
    parks_resumes_and_restarts("pi", Agent::Pi);
}

#[test]
fn a_codex_parks_resumes_and_restarts_on_its_thread() {
    parks_resumes_and_restarts("codex", Agent::Codex);
}

#[test]
fn move_to_terminal_resumes_a_hosted_codex_with_codex() {
    let w = World::new();
    let sid = idle_as(&w, "codex");
    move_to_terminal_now(w.hub(), &sid).unwrap();
    let l = w.launcher.last();
    assert!(l.line.contains(&format!("codex resume '{sid}'")) && !l.line.contains("claude"), "{}", l.line);
    assert!(w.hosted.closed().contains(&sid), "the hosted one closed first");
    assert_eq!(w.hub().session_origin(&sid).unwrap().harness, "codex", "still Codex, now in a terminal");
}

#[test]
fn what_you_send_a_compacting_pi_goes_when_it_is_done() {
    let w = World::new();
    let sid = idle_as(&w, "pi");
    w.hosted_says(&sid, HostedEvent::Compacting { done: false });
    let before = w.hosted.sent().len();
    w.send_to(&sid, "yes");
    assert_eq!(w.hosted.sent().len(), before, "not handed over mid-compact");
    assert_eq!(w.snapshot().session(&sid)["held"]["text"], "yes");
    w.hosted_says(&sid, HostedEvent::Compacting { done: true });
    w.settle();
    assert_eq!(w.hosted.sent().last(), Some(&(sid, "yes".to_string())), "sent once it's done");
}

/// Idle four days, with Close cold sessions on: it closes as Close does, its chat kept under Closed.
fn closes_cold(agent: &str) {
    let w = World::new();
    crate::config::set("hosted.close_cold", json!(true)).unwrap();
    let sid = idle_as(&w, agent);
    w.advance(DAY);
    w.tick(true);
    assert!(w.hub().session_origin(&sid).is_some(), "a day idle: still open");
    w.advance(3 * DAY);
    w.tick(true);
    assert!(w.hub().session_origin(&sid).is_none(), "cold: closed");
    assert!(w.snapshot().ended().contains(&sid), "under Closed, its record kept");
}

#[test]
fn a_cold_pi_closes_by_itself() {
    closes_cold("pi");
}

#[test]
fn a_cold_codex_closes_by_itself() {
    closes_cold("codex");
}

/// A Pi's or a Codex's conversation, as its agent writes it, its last reply `ago_ms` ago with `context` tokens, read
/// mostly from a cache; the session's log from now on.
fn grown(w: &World, sid: &str, agent: &str, context: u64, ago_ms: u64) {
    let at = crate::testing::transcript::iso(crate::clock::now_ms() - ago_ms);
    let lines = if agent == "pi" {
        vec![
            json!({ "type": "session", "version": 3, "id": sid, "timestamp": at, "cwd": w.home() }),
            json!({ "type": "model_change", "id": "m", "timestamp": at, "provider": "openai-codex", "modelId": "gpt-5.5" }),
            json!({ "type": "message", "id": "a", "timestamp": at, "message": { "role": "user", "content": [{ "type": "text", "text": "go on" }] } }),
            json!({ "type": "message", "id": "b", "timestamp": at, "message": { "role": "assistant", "model": "gpt-5.5", "stopReason": "stop",
                "usage": { "input": 1000, "output": 20, "cacheRead": context - 1000, "cacheWrite": 0 }, "content": [{ "type": "text", "text": "Done." }] } }),
        ]
    } else {
        vec![
            json!({ "timestamp": at, "type": "session_meta", "payload": { "id": sid, "cwd": w.home() } }),
            json!({ "timestamp": at, "type": "turn_context", "payload": { "model": "gpt-5.5" } }),
            json!({ "timestamp": at, "type": "event_msg", "payload": { "type": "token_count", "info": { "total_token_usage": { "total_tokens": context },
                "last_token_usage": { "input_tokens": context, "cached_input_tokens": context - 1000, "output_tokens": 20, "total_tokens": context + 20 }, "model_context_window": 1_000_000 } } }),
        ]
    };
    let log = w.home().join(format!("{sid}-{agent}.jsonl"));
    std::fs::write(&log, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
    let path = log.to_string_lossy().into_owned();
    w.hub().write(|st| {
        st.sessions.get_mut(sid).unwrap().origin.transcript_path = path.clone();
        st.items.iter_mut().filter(|i| i.origin.session_id == sid).for_each(|i| i.origin.transcript_path = path.clone());
    });
}

/// A Desk (its lead a Claude) and a `agent` session on it at its prompt: (the Desk, its lead, the session).
fn on_a_desk(w: &World, agent: &str) -> (String, String, String) {
    let (project, lead) = super::desk_pi::desk_of(w, Agent::Claude);
    let sid = idle_as(w, agent);
    (project, lead, sid)
}

/// Over the Desk's mark, a Pi's or a Codex's numbers reach the window (its card's Compact now / Fresh session read
/// them) and the Desk compacts it in place by its agent's own request, never as a message.
fn compacted_over_the_mark(agent: &str, request: (&str, &str)) {
    let w = World::new();
    let (project, _, sid) = on_a_desk(&w, agent);
    w.hub().desk_add(&project, "bug", "Footer", "", Some(&sid)).unwrap();
    grown(&w, &sid, agent, 405_000, 60_000);
    let sent = w.hosted.sent().len();
    w.tick(true);
    w.settle();
    let insight = w.snapshot().0["insight"][&sid].clone();
    assert!(insight["tokens"].as_u64().is_some_and(|t| t >= 405_000), "its size, for its card: {insight}");
    assert!(insight["until_ms"].as_u64().unwrap_or(0) > crate::clock::now_ms(), "its cache's end, for its card: {insight}");
    let asked: Vec<_> = w.hosted.controls().into_iter().filter(|(s, b)| *s == sid && b[request.0] == request.1).collect();
    assert_eq!(asked.len(), 1, "compacted by {agent}'s own request: {:?}", w.hosted.controls());
    assert_eq!(w.hosted.sent().len(), sent, "never sent as a message");
    let d = super::desk::desk(&w, &project)["decisions"].as_array().cloned().unwrap_or_default();
    assert!(d.iter().any(|d| d["by"] == "Cue" && d["text"].as_str().is_some_and(|t| t.ends_with("in place")) && d["why"] == "405k, over the 400k mark"), "{d:?}");
}

#[test]
fn a_pi_over_the_desks_mark_shows_its_size_and_is_compacted_by_pi() {
    compacted_over_the_mark("pi", ("type", "compact"));
}

#[test]
fn a_codex_over_the_desks_mark_shows_its_size_and_is_compacted_by_codex() {
    compacted_over_the_mark("codex", ("method", "thread/compact/start"));
}

/// Big and cold (its cache gone two hours), holding nothing: its lead can't route new work to it.
fn marked_too_big(agent: &str) {
    let w = World::new();
    let (project, lead, sid) = on_a_desk(&w, agent);
    w.hub().desk_set_member(&project, &sid, true).unwrap();
    grown(&w, &sid, agent, 205_000, 2 * 3_600_000);
    w.tick(true);
    let s = w.hub().desk_summary(&project, &lead, false).0;
    assert!(s.contains("Also 1 cold sessions too big for new work, holding nothing") && !s.contains(&format!("sid:{sid}")), "{s}");
}

#[test]
fn a_big_cold_pi_is_marked_for_no_new_work() {
    marked_too_big("pi");
}

#[test]
fn a_big_cold_codex_is_marked_for_no_new_work() {
    marked_too_big("codex");
}
