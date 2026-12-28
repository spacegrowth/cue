//! Codex and Pi retrying a request, giving up, or out of usage (#2050), over lines as they send them: Codex's app
//! server (`error` with `willRetry`, its message "Reconnecting... 2/5"; a failed turn's `codexErrorInfo`), Pi's RPC
//! (`auto_retry_start`/`auto_retry_end`; a reply that ends on its provider's error).

use super::codex::Codex;
use super::pi::Pi;
use super::protocol::Protocol;
use super::{Agent, HostedEvent, Live, Program, Spec, Start};
use serde_json::json;

fn codex() -> Codex {
    let mut c = Codex::new(&Spec { agent: Agent::Codex, cwd: "/work/demo".into(), start: Start::New("x".into()), permissions: String::new(), model: None, args: vec![], program: Program::Agent, machine: String::new() });
    c.read(&json!({ "method": "turn/started", "params": { "threadId": "t", "turn": { "id": "U1", "status": "inProgress" } } }).to_string());
    c
}

fn lines(p: &mut impl Protocol, lines: &[String]) -> Vec<HostedEvent> {
    lines.iter().flat_map(|l| p.read(l).0).collect()
}

fn retry_lines(es: &[HostedEvent]) -> Vec<String> {
    es.iter().filter_map(|e| if let HostedEvent::Retrying(r) = e { Some(r.line()) } else { None }).collect()
}

fn codex_error(message: &str, info: serde_json::Value, will_retry: bool) -> String {
    json!({ "method": "error", "params": { "threadId": "t", "turnId": "U1", "willRetry": will_retry, "error": { "message": message, "codexErrorInfo": info, "additionalDetails": null } } }).to_string()
}

#[test]
fn codex_reconnecting_says_which_try_and_what_failed_in_a_few_words() {
    let mut c = codex();
    let es = lines(&mut c, &[
        codex_error("Reconnecting... 2/5", json!({ "responseStreamDisconnected": { "httpStatusCode": null } }), true),
        codex_error("Reconnecting... 3/5", json!("serverOverloaded"), true),
        codex_error("Reconnecting... waiting for network", json!({ "httpConnectionFailed": { "httpStatusCode": null } }), true),
        codex_error("Reconnecting... 4/5", json!({ "responseStreamDisconnected": { "httpStatusCode": 500 } }), true),
    ]);
    assert_eq!(retry_lines(&es), ["No connection · try 2 of 5", "Codex is overloaded · try 3 of 5", "No connection", "API error 500 · try 4 of 5"]);
}

#[test]
fn codex_giving_up_is_no_retry_and_its_turn_ends_failed() {
    let mut c = codex();
    let es = lines(&mut c, &[
        codex_error("stream disconnected", json!({ "responseTooManyFailedAttempts": { "httpStatusCode": null } }), false),
        json!({ "method": "turn/completed", "params": { "threadId": "t", "turn": { "id": "U1", "status": "failed", "error": { "message": "stream disconnected before completion", "codexErrorInfo": { "responseTooManyFailedAttempts": { "httpStatusCode": null } } } } } }).to_string(),
    ]);
    assert!(retry_lines(&es).is_empty(), "{es:?}");
    assert!(matches!(es.last(), Some(HostedEvent::TurnEnded { failed: true, .. })), "{es:?}");
}

#[test]
fn codex_out_of_usage_is_said_as_a_usage_limit_not_an_error() {
    let mut c = codex();
    let said = "You’ve hit your usage limit. Upgrade to Plus to continue using Codex (https://chatgpt.com/explore/plus), or try again later.";
    let es = lines(&mut c, &[
        codex_error(said, json!("usageLimitExceeded"), false),
        json!({ "method": "turn/completed", "params": { "threadId": "t", "turn": { "id": "U1", "status": "failed", "error": { "message": said, "codexErrorInfo": "usageLimitExceeded" } } } }).to_string(),
    ]);
    assert!(es.iter().any(|e| matches!(e, HostedEvent::ApiError { error, text } if error == "rate_limit" && text == said)), "{es:?}");
    assert!(matches!(es.last(), Some(HostedEvent::TurnEnded { failed: true, .. })), "{es:?}");
}

#[test]
fn pi_retrying_says_which_try_and_getting_through_is_thinking_again() {
    let mut p = Pi::default();
    let es = lines(&mut p, &[
        r#"{"type":"agent_start"}"#.into(),
        r#"{"type":"message_end","message":{"role":"assistant","content":[],"stopReason":"error","errorMessage":"529 overloaded"}}"#.into(),
        r#"{"type":"agent_end","messages":[],"willRetry":true}"#.into(),
        r#"{"type":"auto_retry_start","attempt":1,"maxAttempts":3,"delayMs":2000,"errorMessage":"529 overloaded"}"#.into(),
        r#"{"type":"auto_retry_start","attempt":2,"maxAttempts":3,"delayMs":4000,"errorMessage":"fetch failed"}"#.into(),
        r#"{"type":"auto_retry_end","success":true,"attempt":2}"#.into(),
        r#"{"type":"message_end","message":{"role":"assistant","content":[{"type":"text","text":"Done."}],"stopReason":"stop"}}"#.into(),
        r#"{"type":"agent_settled"}"#.into(),
    ]);
    assert_eq!(retry_lines(&es), ["Pi is overloaded · try 1 of 3", "No connection · try 2 of 3"]);
    let after = es.iter().rposition(|e| matches!(e, HostedEvent::Retrying(_))).unwrap();
    assert!(matches!(es[after + 1], HostedEvent::Live(Live::Thinking)), "{es:?}");
    assert!(matches!(es.last(), Some(HostedEvent::TurnEnded { failed: false, text, .. }) if text == "Done."), "an error it got past isn't its turn's: {es:?}");
}

#[test]
fn pi_out_of_usage_is_said_as_a_usage_limit_not_an_error() {
    let mut p = Pi::default();
    let said = "You have hit your ChatGPT usage limit (plus plan). Try again in ~42 min.";
    let es = lines(&mut p, &[
        r#"{"type":"agent_start"}"#.into(),
        json!({ "type": "message_end", "message": { "role": "assistant", "content": [], "stopReason": "error", "errorMessage": said } }).to_string(),
        r#"{"type":"agent_settled"}"#.into(),
    ]);
    assert!(es.iter().any(|e| matches!(e, HostedEvent::ApiError { error, text } if error == "rate_limit" && text == said)), "{es:?}");
    assert!(matches!(es.last(), Some(HostedEvent::TurnEnded { failed: true, .. })), "{es:?}");
}
