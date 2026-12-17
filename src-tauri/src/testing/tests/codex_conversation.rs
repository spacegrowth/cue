//! What reads a session's conversation file reads a Codex's rollout too (#1713): an interrupt in its terminal shows
//! as Interrupted, as Claude Code's does, and Delete takes its rollout with it.

use crate::testing::World;
use serde_json::{json, Value};

/// A Codex rollout's first line, naming the folder it runs in (as Codex 0.178 writes it).
fn meta(sid: &str, dir: &std::path::Path) -> Value {
    json!({ "type": "session_meta", "payload": { "id": sid, "session_id": sid, "cwd": dir } })
}

/// One of Codex's events (`event_msg`): `payload` with its type.
fn event(kind: &str, mut payload: Value) -> Value {
    payload["type"] = kind.into();
    json!({ "type": "event_msg", "payload": payload })
}

/// Your message as Codex 0.178 logs it: an `item_completed` UserMessage.
fn yours(text: &str) -> Value {
    event("item_completed", json!({ "item": { "type": "UserMessage", "content": [{ "type": "text", "text": text }] } }))
}

/// Whether session `sid` shows the Interrupted card.
fn interrupted_card(w: &World, sid: &str) -> bool {
    w.hub().pending().iter().any(|i| i.origin.session_id == sid && i.interrupted)
}

/// Esc in a terminal Codex: it writes `turn_aborted` and runs no Stop hook. Moments later it shows as Interrupted, waiting
/// for you, as a Claude Code session does. Your next message ends it: logged straight after the stop with no
/// `task_started` between (as an older Codex logs it), the rollout no longer reads as stopped either.
#[test]
fn a_terminal_codex_stopped_by_esc_shows_as_interrupted_until_your_next_message() {
    let w = World::new();
    let sid = "codex-esc-1";
    let codex = w.session(sid).codex().in_folder(w.home());
    let log = codex.transcript();
    log.entry(meta(sid, w.home())).entry(event("task_started", json!({ "turn_id": "t1" }))).entry(yours("long job"));
    codex.prompt("long job");
    w.advance(15_000);
    log.entry(event("turn_aborted", json!({ "turn_id": "t1", "reason": "interrupted" })));
    w.advance(5_000);
    w.tick(false);
    assert!(interrupted_card(&w, sid), "an Interrupted card: {:?}", w.hub().pending());
    let path = w.hub().session_origin(sid).unwrap().transcript_path;
    log.entry(yours("continue"));
    assert_eq!(crate::transcript::interrupted_at(&path), None, "your message since, with no task_started");
    codex.prompt("continue");
    w.advance(15_000);
    w.tick(false);
    assert!(!interrupted_card(&w, sid), "the card goes once you answer it: {:?}", w.hub().pending());
    assert_eq!(w.snapshot().state(sid), "working");
}

/// Delete takes a Codex's rollout with it, as it does Claude Code's transcript.
#[test]
fn deleting_a_codex_session_removes_its_rollout() {
    let w = World::new();
    let sid = "01a2829d-f766-7730-968e-e8d5b1bca5be";
    let codex = w.session(sid).codex().in_folder(w.home());
    codex.transcript().entry(meta(sid, w.home()));
    codex.prompt("hi").stop("Hi.");
    let file = std::path::PathBuf::from(w.hub().session_origin(sid).unwrap().transcript_path);
    codex.ended();
    w.settle();
    assert!(file.is_file(), "{file:?}");
    assert_eq!(crate::ipc::delete(w.hub(), sid).unwrap(), "Deleted");
    assert!(!file.exists(), "its rollout went with it");
}

/// A Codex whose hooks never named its rollout: Delete finds it by its id in Codex's sessions folder (the test home's
/// ~/.codex: testing/sandbox.rs) and takes it; one that never wrote one is simply deleted, not "Cue doesn't know where
/// it is".
#[test]
fn deleting_a_codex_session_with_no_rollout_named_looks_it_up() {
    let w = World::new();
    let sid = "01a2829d-0000-7000-8000-c0de1713a001";
    let day = crate::hub::codex_sessions_dir().join("2026/12/14");
    std::fs::create_dir_all(&day).unwrap();
    let file = day.join(format!("rollout-2026-12-14T10-00-00-{sid}.jsonl"));
    std::fs::write(&file, meta(sid, w.home()).to_string() + "\n").unwrap();
    let codex = w.session(sid).codex().without_transcript().in_folder(w.home());
    codex.prompt("hi").stop("Hi.");
    codex.ended();
    w.settle();
    assert_eq!(crate::ipc::delete(w.hub(), sid).unwrap(), "Deleted");
    assert!(!file.exists(), "its rollout, found by its id, went with it");
    let none = "01a2829d-0000-7000-8000-c0de1713a002";
    let codex = w.session(none).codex().without_transcript().in_folder(w.home());
    codex.prompt("hi").stop("Hi.");
    codex.ended();
    w.settle();
    assert_eq!(crate::ipc::delete(w.hub(), none).unwrap(), "Deleted", "it never wrote one");
}
