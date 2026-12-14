//! Cue knows where each Pi session's conversation is (#1678): a terminal Pi's extension names its file, a hosted Pi
//! says it when Cue asks at its start (hosted/pi.rs). So what reads a session's log reads a Pi's too: whose edits
//! are whose in an item's commit, Delete's clean-up, and a hosted Pi's Desk lines from any message of its turn.

use super::desk::desk;
use super::desk_commit::{done_with, ends, item};
use super::team::{git, says, writes};
use crate::hosted::{Agent, HostedEvent};
use crate::testing::transcript::Transcript;
use crate::testing::World;
use serde_json::{json, Value};

/// Pi's first line, naming the folder it runs in.
fn header(sid: &str, dir: &std::path::Path) -> Value {
    json!({ "type": "session", "version": 3, "id": sid, "cwd": dir })
}

/// One of Pi's messages: `role`, its `content` blocks (Pi's own: text, toolCall).
fn message(role: &str, content: Value) -> Value {
    json!({ "type": "message", "id": format!("m{}", crate::clock::now_ms()), "message": { "role": role, "content": content } })
}

/// A terminal Pi in the item's folder edited the item's file with its edit tool, then ended: read from its own log,
/// its line is its own, not the item's. The item's part is committed; Pi's line stays in the file, uncommitted.
#[test]
fn a_terminal_pis_edit_stays_out_of_the_items_commit() {
    let w = World::new();
    let (dir, project, _) = done_with(&w, |_, _, _| {}, |w, h, dir| {
        let f = |n: &str| dir.join(n).to_string_lossy().to_string();
        says(w, h, writes("toolu_A", "agentA", "fixer", &[f("a.txt"), f("b.txt")]));
        let pi = w.session("pi-term-1").pi().in_folder(dir);
        let log = pi.transcript();
        log.entry(header("pi-term-1", dir));
        pi.prompt("tidy a");
        w.advance(1000);
        let a = dir.join("a.txt");
        std::fs::write(&a, "fixer wrote this\npi line\n").unwrap();
        log.entry(message("assistant", json!([{ "type": "toolCall", "id": "c1", "name": "edit", "arguments": { "path": "a.txt", "edits": [{ "oldText": "fixer wrote this\n", "newText": "fixer wrote this\npi line\n" }] } }])));
        log.entry(json!({ "type": "message", "message": { "role": "toolResult", "toolCallId": "c1", "toolName": "edit", "content": [{ "type": "text", "text": "Edited a.txt" }], "isError": false } }));
        pi.stop("Tidied.");
        assert_eq!(w.hub().session_origin("pi-term-1").map(|o| o.transcript_path), Some(crate::testing::pi_log("pi-term-1").to_string_lossy().into_owned()), "Cue kept the file its extension named");
        pi.ended();
        w.settle();
    });
    let shown = item(&w, &project, "Header jumps");
    assert_eq!(shown["state"], "to_check", "{shown}");
    assert_eq!(git(&dir, &["show", "HEAD:a.txt"]), "fixer wrote this\n", "only the item's part is committed");
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "fixer wrote this\npi line\n", "the file stays as it is");
    assert_eq!(git(&dir, &["status", "--porcelain", "--", "a.txt", "b.txt"]).trim(), "M a.txt", "Pi's line stays uncommitted");
}

/// Delete takes a Pi's conversation file with it, as it does Claude Code's.
#[test]
fn deleting_a_pi_session_removes_its_conversation_file() {
    let w = World::new();
    let sid = "pi-delete-1";
    let pi = w.session(sid).pi().in_folder(w.home());
    pi.transcript().entry(header(sid, w.home())).entry(message("user", json!([{ "type": "text", "text": "hi" }])));
    pi.prompt("hi").stop("Hi.");
    pi.ended();
    w.settle();
    let file = crate::testing::pi_log(sid);
    assert!(file.is_file());
    assert_eq!(crate::ipc::delete(w.hub(), sid).unwrap(), "Deleted");
    assert!(!file.exists(), "its conversation file went with it");
}

/// A hosted Pi says where its conversation is when it starts, and a Desk lead on Pi has its ITEM line read from an
/// earlier message of its turn, not only its last.
#[test]
fn a_hosted_pi_leads_lines_count_from_any_message_of_its_turn() {
    let w = World::new();
    let dir = super::team::main_repo(&w);
    let r = crate::desk::hub::lead::desk_start_with_agent(w.hub(), &dir.to_string_lossy(), true, None, Agent::Pi).unwrap();
    let (project, lead) = (r["project"].as_str().unwrap().to_string(), r["sid"].as_str().unwrap().to_string());
    let o = w.hub().session_origin(&lead).unwrap();
    assert_eq!((o.harness.as_str(), o.transcript_path.clone()), ("pi", crate::testing::pi_log(&lead).to_string_lossy().into_owned()), "the file Pi named at its start");
    w.hosted_says(&lead, HostedEvent::Taken { text: "hello".into() });
    ends(&w, &lead, "I run the Desk now.");
    w.advance(1000);
    let log = Transcript::at(&o.transcript_path);
    log.entry(header(&lead, &dir)).entry(message("user", json!([{ "type": "text", "text": "the footer jumps" }])));
    log.entry(message("assistant", json!([{ "type": "text", "text": "ITEM: bug | Footer jumps | done when: it stays put" }, { "type": "toolCall", "id": "c1", "name": "bash", "arguments": { "command": "git log -1" } }])));
    log.entry(json!({ "type": "message", "message": { "role": "toolResult", "toolCallId": "c1", "toolName": "bash", "content": [{ "type": "text", "text": "abc fix" }], "isError": false } }));
    log.entry(message("assistant", json!([{ "type": "text", "text": "Filed it." }])));
    w.hosted_says(&lead, HostedEvent::TurnStarted);
    w.hosted_says(&lead, HostedEvent::Taken { text: "the footer jumps".into() });
    ends(&w, &lead, "Filed it.");
    w.advance(1000);
    let d = desk(&w, &project);
    assert!(d["items"].as_array().unwrap().iter().any(|i| i["title"] == "Footer jumps"), "the ITEM line from its first message was filed: {d}");
}
