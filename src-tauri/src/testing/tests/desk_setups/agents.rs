//! Claude Code, Codex and Pi as the lead and as the sessions, each pair of them (#2100). A session logs what it edits
//! in its own agent's file, in that agent's form (`log_edit`): Cue tells whose change is whose from it.

use super::day::{evening, handed_off, lands, lead_asks_you, question, sent_back_then_right, whole_day};
use super::rig::{Day, Setup};
use crate::hosted::Agent;
use crate::testing::transcript::Transcript;
use serde_json::{json, Value};
use std::path::Path;

/// Session `sid`'s log has it writing `text` to `path`, as its own agent logs that.
pub(super) fn log_edit(d: &Day, sid: &str, path: &Path, text: &str) {
    let o = d.w.hub().session_origin(sid).unwrap();
    if o.harness != "codex" && o.harness != "pi" {
        return super::super::desk_commit::log_edit(&d.w, sid, path);
    }
    let log = Transcript::at(&o.transcript_path);
    let call = format!("call_{}", crate::clock::now_ms());
    let first = std::fs::metadata(&o.transcript_path).map_or(true, |m| m.len() == 0);
    if o.harness == "codex" {
        if first {
            log.entry(json!({ "type": "session_meta", "payload": { "id": sid, "cwd": o.cwd } }));
        }
        let lines: String = text.lines().map(|l| format!("+{l}\n")).collect();
        let patch = format!("*** Begin Patch\n*** Add File: {}\n{lines}*** End Patch", path.to_string_lossy());
        log.entry(json!({ "type": "response_item", "payload": { "type": "custom_tool_call", "name": "apply_patch", "call_id": call, "input": patch } }));
        log.entry(json!({ "type": "response_item", "payload": { "type": "custom_tool_call_output", "call_id": call, "output": "Success. Updated the following files:" } }));
    } else {
        if first {
            log.entry(json!({ "type": "session", "version": 3, "id": sid, "cwd": o.cwd }));
        }
        let says = |m: Value| json!({ "type": "message", "id": format!("m{call}"), "message": m });
        log.entry(says(json!({ "role": "assistant", "content": [{ "type": "toolCall", "id": call, "name": "write", "arguments": { "path": path, "content": text } }] })));
        log.entry(says(json!({ "role": "toolResult", "toolCallId": call, "toolName": "write", "content": [{ "type": "text", "text": "Wrote it" }], "isError": false })));
    }
    d.w.settle();
}

/// The agent each of the Desk's sessions here started as, its lead first.
fn started_as(d: &Day) -> Vec<Agent> {
    d.w.hosted.launched().iter().map(|l| l.agent).collect()
}

/// Agent `a` as a session's row and a route name it.
fn key(a: Agent) -> &'static str {
    match a {
        Agent::Claude => "claude",
        Agent::Codex => "codex",
        Agent::Pi => "pi",
    }
}

/// A shorter day: the lead is `lead` and its sessions are `sessions`, as the window says; an item asked about,
/// answered, handed off, landed, sent back and done; the lead asks you; Cue restarts.
fn short_day(name: &'static str, lead: Agent, sessions: &'static str) {
    let mut d = Day::start(Setup { lead, sessions: Some(sessions), ..Setup::alone(name) });
    let id = d.files("Header jumps", None);
    d.look("filed");
    let shown = |sid: &str| d.w.snapshot().session(sid)["harness"].as_str().unwrap_or("claude").to_string();
    assert_eq!((shown(&d.lead()), shown(&d.holder(&id))), (key(lead).to_string(), sessions.to_string()), "{name}: who runs what");
    question(&d, &id);
    d.writes(&id, "page.txt", "top, half\nmiddle\nend\n");
    handed_off(&d, &id);
    assert_eq!(started_as(&d)[1..], [Agent::named(sessions).unwrap(); 2], "{name}: the item's sessions");
    d.writes(&id, "page.txt", "top, fixed\nmiddle\nend\n");
    d.restart();
    d.look("Cue restarted");
    d.done(&id);
    lands(&d, &id, "Header jumps");
    d.look("landed");
    lead_asks_you(&d);
    sent_back_then_right(&d, &id);
    evening(&d, &[&id]);
}

#[test]
fn claude_lead_and_claude_sessions_a_whole_day() {
    whole_day(Setup { sessions: Some("claude"), ..Setup::alone("Claude Code all round") });
}

#[test]
fn codex_lead_and_codex_sessions_a_whole_day() {
    whole_day(Setup { lead: Agent::Codex, sessions: Some("codex"), ..Setup::alone("Codex all round") });
}

#[test]
fn pi_lead_and_pi_sessions_a_whole_day() {
    whole_day(Setup { lead: Agent::Pi, sessions: Some("pi"), ..Setup::alone("Pi all round") });
}

#[test]
fn a_claude_lead_with_an_item_each_on_claude_codex_and_pi_a_whole_day() {
    whole_day(Setup { sessions: Some("claude/codex/pi"), ..Setup::alone("Claude lead, one session of each") });
}

#[test]
fn a_codex_or_pi_lead_with_no_agent_named_keeps_its_own_kind() {
    for (name, lead) in [("Codex, none named", Agent::Codex), ("Pi, none named", Agent::Pi)] {
        let d = Day::start(Setup { lead, ..Setup::alone(name) });
        let id = d.files("Header jumps", None);
        d.look("filed");
        assert_eq!(started_as(&d), [lead, lead], "{name}");
        d.writes(&id, "page.txt", "top, fixed\nmiddle\nend\n");
        d.done(&id);
        lands(&d, &id, "Header jumps");
        d.look("landed");
    }
}

#[test]
fn a_claude_lead_with_codex_sessions() {
    short_day("Claude lead, Codex sessions", Agent::Claude, "codex");
}

#[test]
fn a_claude_lead_with_pi_sessions() {
    short_day("Claude lead, Pi sessions", Agent::Claude, "pi");
}

#[test]
fn a_codex_lead_with_claude_sessions() {
    short_day("Codex lead, Claude sessions", Agent::Codex, "claude");
}

#[test]
fn a_codex_lead_with_pi_sessions() {
    short_day("Codex lead, Pi sessions", Agent::Codex, "pi");
}

#[test]
fn a_pi_lead_with_claude_sessions() {
    short_day("Pi lead, Claude sessions", Agent::Pi, "claude");
}

#[test]
fn a_pi_lead_with_codex_sessions() {
    short_day("Pi lead, Codex sessions", Agent::Pi, "codex");
}
