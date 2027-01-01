//! A session whose request Claude can't get through, retrying it (#2043): its label says so in a few words ("No
//! connection · try 4 of 10"), never Thinking; Stop ends it at once with your message kept; its reply clears it; giving
//! up leaves it no longer busy. A hosted session hears each try from its live stream, a terminal one from its log.

use super::hosted::running;
use crate::hosted::{HostedEvent, Live};
use crate::logs::usage::Retry;
use crate::testing::World;
use serde_json::{json, Value};

/// Try `attempt` of 10 that couldn't connect, as Claude's live stream says it (`api_retry`, status null).
fn no_connection(attempt: u64) -> HostedEvent {
    HostedEvent::Retrying(Retry::new("unknown".into(), attempt, 10, 0, true, 0))
}

fn session(w: &World, sid: &str) -> Value {
    w.snapshot().session(sid).clone()
}

#[test]
fn a_hosted_session_retrying_says_no_connection_and_the_try_not_thinking() {
    let w = World::new();
    let sid = running(&w, "fix the footer");
    w.hosted_says(&sid, HostedEvent::Live(Live::Thinking));
    w.hosted_says(&sid, no_connection(3));
    w.hosted_says(&sid, no_connection(4));
    w.settle();
    let s = session(&w, &sid);
    assert_eq!(s["state"], "working");
    assert_eq!(s["doing"], "No connection · try 4 of 10", "{s}");
    assert_eq!((s["retry"]["label"].as_str(), s["retry"]["attempt"].as_u64()), (Some("No connection"), Some(4)));
    assert!(s["retry"]["since_ms"].as_u64().unwrap_or(0) > 0, "timed from its first try: {s}");
}

#[test]
fn an_overloaded_api_gets_its_own_short_label_not_no_connection() {
    let w = World::new();
    let sid = running(&w, "go");
    w.hosted_says(&sid, HostedEvent::Retrying(Retry::new("overloaded".into(), 2, 10, 0, false, 529)));
    w.settle();
    assert_eq!(session(&w, &sid)["doing"], "Claude is overloaded · try 2 of 10");
    // A server error with only its status.
    w.hosted_says(&sid, HostedEvent::Retrying(Retry::new("server_error".into(), 3, 10, 0, false, 500)));
    w.settle();
    assert_eq!(session(&w, &sid)["doing"], "API error 500 · try 3 of 10");
}

#[test]
fn a_hosted_session_that_gets_through_drops_the_retry_line() {
    let w = World::new();
    let sid = running(&w, "go");
    w.hosted_says(&sid, no_connection(5));
    w.hosted_says(&sid, HostedEvent::Live(Live::Thinking));
    w.settle();
    let s = session(&w, &sid);
    assert!(s["retry"].is_null(), "{s}");
    assert_eq!((s["state"].as_str(), s["doing"].as_str()), (Some("working"), Some("Thinking…")));
    w.hosted_says(&sid, HostedEvent::Live(Live::Reply));
    w.settle();
    assert_eq!(session(&w, &sid)["doing"], "Writing its reply…");
}

#[test]
fn stop_during_the_retries_ends_it_at_once_and_keeps_your_message_to_send_again() {
    let w = World::new();
    let sid = running(&w, "fix the footer");
    w.hosted_says(&sid, no_connection(4));
    w.settle();
    w.interrupt(&sid);
    assert_eq!(w.hosted.interrupted(), [sid.clone()], "Claude is told to stop");
    let s = session(&w, &sid);
    assert_ne!(s["state"], "working", "not busy the moment you stop it: {s}");
    assert!(s["retry"].is_null());
    let yours = s["thread"].as_array().unwrap().iter().rev().find(|e| e["role"] == "you" && e["text"] == "fix the footer").cloned().unwrap_or_default();
    assert_eq!((yours["text"].as_str(), yours["unsent"].as_bool()), (Some("fix the footer"), Some(true)), "kept, with Send again: {yours}");
    assert!(yours.to_string().contains("stopped before Claude answered · No connection"), "{yours}");
    // Claude ends the turn as an interrupt ends one (no reply): no error, still not busy.
    w.hosted_says(&sid, HostedEvent::TurnEnded { text: String::new(), failed: true, cost_usd: 0.0, unprompted: false });
    w.settle();
    let s = session(&w, &sid);
    assert_ne!(s["state"], "working");
    assert_ne!(s["state"], "error", "{s}");
}

/// Its turn isn't over (#2126): it waits for the connection (drops.rs), which is neither working nor an error of its own.
#[test]
fn a_session_that_gives_up_for_no_connection_waits_for_it() {
    let w = World::new();
    let sid = running(&w, "go");
    w.hosted_says(&sid, no_connection(10));
    let said = "API Error: Connection refused — a firewall or proxy may be blocking it (ECONNREFUSED)";
    w.hosted_says(&sid, HostedEvent::ApiError { error: "server_error".into(), text: said.into() });
    w.hosted_says(&sid, HostedEvent::TurnEnded { text: said.into(), failed: true, cost_usd: 0.0, unprompted: false });
    w.settle();
    let s = session(&w, &sid);
    assert_eq!((s["no_link"]["held"].as_bool(), s["doing"].as_str()), (Some(true), Some("No connection")), "no try counted any more: {s}");
    assert!(w.snapshot().cards_of(&sid).is_empty());
}

/// A try as Claude Code 2.1.337 logs it in a terminal session's log.
fn logged_try(attempt: u64) -> Value {
    json!({ "type": "system", "subtype": "api_error", "level": "error", "isSidechain": false,
        "timestamp": crate::testing::transcript::iso(crate::model::now_ms()), "retryAttempt": attempt, "maxRetries": 10, "retryInMs": 2000,
        "error": { "message": "Connection error.", "formatted": "Connection refused (ECONNREFUSED)", "connection": { "code": "ECONNREFUSED" }, "isNetworkDown": true } })
}

#[test]
fn a_terminal_session_retrying_says_so_from_its_log_until_the_reply_comes() {
    let w = World::new();
    let a = w.session("loc").claude();
    a.prompt("fix the footer");
    a.transcript().prompt("fix the footer").entry(logged_try(1));
    w.tick(true);
    w.advance(1000);
    a.transcript().entry(logged_try(2));
    w.tick(true);
    w.tick(false);
    let s = session(&w, "loc");
    assert_eq!(s["state"], "working");
    assert_eq!(s["doing"], "No connection · try 2 of 10", "its log's last step isn't taken for Thinking: {s}");
    a.transcript().assistant("Done: the footer stays put.");
    w.tick(true);
    let s = session(&w, "loc");
    assert!(s["retry"].is_null(), "{s}");
    assert_ne!(s["doing"], "No connection · try 2 of 10");
}

#[test]
fn a_terminal_session_that_gives_up_for_no_connection_waits_for_it() {
    let w = World::new();
    let a = w.session("loc").claude();
    a.prompt("go");
    a.transcript().prompt("go").entry(logged_try(10));
    w.tick(true);
    a.transcript().entry(json!({ "type": "assistant", "isApiErrorMessage": true, "error": "server_error", "isSidechain": false,
        "timestamp": crate::testing::transcript::iso(crate::model::now_ms()),
        "message": { "model": "<synthetic>", "content": [{ "type": "text", "text": "API Error: Connection refused (ECONNREFUSED)" }] } }));
    w.advance(21_000);
    w.tick(true);
    let s = session(&w, "loc");
    assert_eq!((s["no_link"]["held"].as_bool(), s["doing"].as_str()), (Some(true), Some("No connection")), "{s}");
}
