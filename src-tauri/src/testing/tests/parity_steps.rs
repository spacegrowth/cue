//! The agent parity table's steps rows (#1714, tests/parity/steps.mjs): what Cue reads from each agent's own log
//! (Claude Code's transcript, Pi's conversation file, Codex's rollout), and the stuck check on a hosted Claude, Pi
//! and Codex, each started as + New starts it.

use super::hosted_agents::started_as;
use crate::hosted::HostedEvent;
use crate::logs::steps::{edited_between_how, steps, turn_rows, How};
use crate::testing::World;
use serde_json::{json, Value};
use std::io::Write;

const FROM: u64 = 1_797_242_400_000; // 2026-12-14T10:00:00Z
const UNTIL: u64 = FROM + 5_000;

/// A log named `file` (an agent's log is told by its name and lines) with `lines`, in a folder of its own each time:
/// tests run at once, and two reading the same agent's log mustn't write over each other's.
fn log(name: &str, file: &str, lines: &[Value]) -> String {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("cue-parity-steps-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(file);
    std::fs::write(&path, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
    path.to_string_lossy().into_owned()
}

const PI_FILE: &str = "2026-12-14T10-00-00-000Z_p1.jsonl";
const CODEX_FILE: &str = "rollout-2026-12-14T10-00-00-01a2829d-f766-7730-968e-e8d5b1bca5be.jsonl";

fn pi_session() -> Value {
    json!({"type": "session", "version": 3, "id": "p1", "timestamp": "2026-12-14T10:00:00.000Z", "cwd": "/repo"})
}

fn pi_says(at: &str, role: &str, text: &str, extra: Value) -> Value {
    let mut m = json!({"role": role, "content": [{"type": "text", "text": text}]});
    for (k, v) in extra.as_object().into_iter().flatten() {
        m[k] = v.clone();
    }
    json!({"type": "message", "id": at, "timestamp": format!("2026-12-14T10:00:{at}.000Z"), "message": m})
}

/// Two Pi turns on a priced model, each reply with its usage and cost as Pi logs them.
fn pi_log() -> String {
    let reply = |at: &str, cost: f64| pi_says(at, "assistant", "Done.", json!({"model": "claude-opus-5-5", "provider": "anthropic", "stopReason": "stop",
        "usage": {"input": 1_000, "output": 200, "cacheRead": 5_000, "cacheWrite": 0, "totalTokens": 6_200, "cost": {"total": cost}}}));
    log("pi", PI_FILE, &[pi_session(), pi_says("01", "user", "fix it", json!({})), reply("02", 0.0125), pi_says("03", "user", "and the docs", json!({})), reply("04", 0.0075)])
}

const CODEX_META: &str = r#"{"timestamp":"2026-12-14T10:00:00.000Z","type":"session_meta","payload":{"id":"01a2829d","cwd":"/repo"}}"#;

fn codex_turn(at: u32, prompt: &str, total: u64) -> Vec<Value> {
    let ts = |ms: u32| format!("2026-12-14T10:00:{at:02}.{ms:03}Z");
    vec![
        json!({"timestamp": ts(0), "type": "turn_context", "payload": {"turn_id": format!("t{at}"), "cwd": "/repo", "model": "gpt-5.5"}}),
        json!({"timestamp": ts(100), "type": "event_msg", "payload": {"type": "item_completed", "item": {"type": "UserMessage", "content": [{"type": "text", "text": prompt}]}}}),
        json!({"timestamp": ts(500), "type": "response_item", "payload": {"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": "Done."}]}}),
        json!({"timestamp": ts(600), "type": "event_msg", "payload": {"type": "token_count", "info": {
            "total_token_usage": {"input_tokens": total - 100, "cached_input_tokens": 0, "output_tokens": 100, "total_tokens": total},
            "last_token_usage": {"input_tokens": 20_000, "cached_input_tokens": 10_000, "output_tokens": 100, "total_tokens": 20_100},
            "model_context_window": 258_400}}}),
    ]
}

/// Two Codex turns: its running total of tokens 20,100 then 40,200.
fn codex_log() -> String {
    let mut lines = vec![serde_json::from_str(CODEX_META).unwrap()];
    lines.extend(codex_turn(1, "fix it", 20_100));
    lines.extend(codex_turn(3, "and the docs", 40_200));
    log("codex", CODEX_FILE, &lines)
}

/// What a Claude Code session edited and wrote, from its transcript's Edit, MultiEdit and Write calls, named as it named
/// them; a file it only read isn't, and one past `until` isn't this stretch's.
#[test]
fn a_claude_transcripts_edits_and_writes_are_named_in_its_folder() {
    let at = |s: u32| format!("2026-12-14T10:00:{s:02}.000Z");
    let calls = |s: u32, tools: Value| json!({"type": "assistant", "timestamp": at(s), "cwd": "/repo", "message": {"content": tools}});
    let p = log("claude", "s.jsonl", &[
        json!({"type": "user", "timestamp": at(1), "cwd": "/repo", "message": {"content": "fix it"}}),
        calls(2, json!([{"type": "tool_use", "id": "t1", "name": "Read", "input": {"file_path": "/repo/x.rs"}}, {"type": "tool_use", "id": "t2", "name": "Edit", "input": {"file_path": "/repo/src/a.rs", "old_string": "one", "new_string": "uno"}}])),
        calls(3, json!([{"type": "tool_use", "id": "t3", "name": "Write", "input": {"file_path": "/repo/b.txt", "content": "new\n"}}, {"type": "tool_use", "id": "t4", "name": "MultiEdit", "input": {"file_path": "/repo/c.rs", "edits": [{"old_string": "x", "new_string": "y"}]}}])),
        calls(9, json!([{"type": "tool_use", "id": "t5", "name": "Edit", "input": {"file_path": "/repo/later.rs", "old_string": "a", "new_string": "b"}}])),
    ]);
    let named = |f: &str| (f.to_string(), How::Named);
    assert_eq!(edited_between_how(&p, FROM, UNTIL), [named("/repo/src/a.rs"), named("/repo/b.txt"), named("/repo/c.rs")]);
}

/// A Pi's cost is what its replies cost, as its log says each: the chat's header shows it.
#[test]
fn a_pis_cost_is_read_from_its_log() {
    let meta = steps(&pi_log(), 0)["meta"].clone();
    assert!((meta["cost"].as_f64().unwrap() - 0.02).abs() < 1e-9, "{meta}");
    assert_eq!(meta["model"], "claude-opus-5-5", "{meta}");
}

/// Codex logs no cost: its tokens so far, its own running total, are what the header shows in its place.
#[test]
fn a_codexs_tokens_are_shown_in_place_of_a_cost() {
    let meta = steps(&codex_log(), 0)["meta"].clone();
    assert!(meta["cost"].is_null(), "{meta}");
    assert_eq!(meta["tokens"], 40_200, "{meta}");
}

/// A Pi session's turns in Insights: each with its prompt, model, tokens by kind, and its price.
#[test]
fn a_pis_turns_are_in_insights() {
    let rows = turn_rows(&pi_log(), 0, u64::MAX).0;
    assert_eq!(rows.iter().map(|r| r.prompt.as_str()).collect::<Vec<_>>(), ["fix it", "and the docs"]);
    let r = &rows[0];
    assert_eq!((r.model.as_str(), r.tokens, r.usage.fresh, r.usage.read, r.usage.output, r.cwd.as_str()), ("claude-opus-5-5", 6_200, 1_000, 5_000, 200, "/repo"));
    assert!(crate::logs::prices::cost(&r.model, &r.usage).is_some_and(|c| c > 0.0), "priced");
}

/// A Codex session's turns in Insights: each with its prompt, model and its own tokens (what the total grew by).
#[test]
fn a_codexs_turns_are_in_insights() {
    let rows = turn_rows(&codex_log(), 0, u64::MAX).0;
    assert_eq!(rows.iter().map(|r| r.prompt.as_str()).collect::<Vec<_>>(), ["fix it", "and the docs"]);
    for r in &rows {
        assert_eq!((r.model.as_str(), r.tokens, r.usage.fresh, r.usage.read, r.usage.output, r.cwd.as_str()), ("gpt-5.5", 20_100, 10_000, 10_000, 100, "/repo"));
    }
}

/// Esc in a terminal Pi: its extension says the turn ended as any other, and its log ends on the reply it cut off,
/// "aborted". It shows as Interrupted, waiting for you, until your next message.
#[test]
fn a_terminal_pi_stopped_by_esc_shows_as_interrupted() {
    let w = World::new();
    let sid = "pi-esc-1";
    let pi = w.session(sid).pi().in_folder(w.home());
    let t = pi.transcript();
    t.entry(pi_session()).entry(pi_says("01", "user", "long job", json!({})));
    pi.prompt("long job");
    t.entry(pi_says("02", "assistant", "Running it now.", json!({"stopReason": "aborted", "errorMessage": "Request was aborted"})));
    pi.stop("Running it now.");
    let card = |w: &World| w.hub().pending().into_iter().find(|i| i.origin.session_id == sid);
    assert!(card(&w).is_some_and(|i| i.interrupted && i.message.starts_with("Interrupted")), "{:?}", w.hub().pending());
    assert_eq!(w.snapshot().state(sid), "waiting");
    // Your next message: it's at work again, and a turn that ends as usual is no interrupt.
    t.entry(pi_says("03", "user", "continue", json!({})));
    pi.prompt("continue");
    t.entry(pi_says("04", "assistant", "Done.", json!({"stopReason": "stop"})));
    pi.stop("Done.");
    assert!(card(&w).is_some_and(|i| !i.interrupted && i.message == "Done."), "{:?}", w.hub().pending());
}

/// A line written to `path` now, by the World's clock (what the stuck check reads is when its log was last written).
fn writes(path: &str, line: &Value) {
    std::fs::create_dir_all(std::path::Path::new(path).parent().unwrap()).unwrap();
    let mut f = std::fs::OpenOptions::new().append(true).create(true).open(path).unwrap();
    writeln!(f, "{line}").unwrap();
    f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_millis(crate::clock::now_ms())).unwrap();
}

/// A hosted `agent` at work with nothing new in its log past the stuck mark (5 minutes, only thinking) is found
/// stuck; one whose log was written just now isn't, and writing again takes it back.
fn stuck_and_wrote_just_now(agent: &str) {
    let w = World::new();
    let sid = started_as(&w, agent);
    w.send_to(&sid, "long job");
    w.hosted_says(&sid, HostedEvent::Taken { text: "long job".into() });
    w.settle();
    assert_eq!(w.snapshot().state(&sid), "working", "{agent}");
    let path = w.hub().session_record(&sid).unwrap().origin.transcript_path;
    assert!(!path.is_empty(), "{agent}: Cue knows its log");
    let line = match agent {
        "pi" => pi_says("01", "user", "long job", json!({})),
        "codex" => serde_json::from_str(CODEX_META).unwrap(),
        _ => json!({"type": "user", "message": {"content": "long job"}}),
    };
    let stuck = |w: &World| {
        w.tick(false);
        w.hub().session_record(&sid).unwrap().stuck_ms > 0
    };
    writes(&path, &line);
    w.advance(4 * 60_000);
    writes(&path, &line);
    w.advance(2 * 60_000);
    assert!(!stuck(&w), "{agent}: six minutes at work, but its log was written two minutes ago");
    w.advance(4 * 60_000);
    assert!(stuck(&w), "{agent}: six quiet minutes while thinking");
    assert_eq!(w.snapshot().state(&sid), "working", "{agent}: stuck is still at work");
    writes(&path, &line);
    assert!(!stuck(&w), "{agent}: it wrote just now");
}

#[test]
fn stuck_and_wrote_just_now_on_claude() {
    stuck_and_wrote_just_now("claude");
}
#[test]
fn stuck_and_wrote_just_now_on_pi() {
    stuck_and_wrote_just_now("pi");
}
#[test]
fn stuck_and_wrote_just_now_on_codex() {
    stuck_and_wrote_just_now("codex");
}
