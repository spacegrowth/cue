//! Codex and Pi sessions retrying, giving up, or out of usage, said as Claude's are (#2050): the short retry line in
//! place of Thinking, out of usage when their plan's limit is hit (their own, not Claude Code's), and a session
//! that gave up for want of a connection waits and goes on by itself (#2126, drops.rs).

use super::hosted::running;
use super::hosted_agents::started_as;
use crate::hosted::HostedEvent;
use crate::logs::usage::Retry;
use crate::testing::World;
use serde_json::Value;

fn session(w: &World, sid: &str) -> Value {
    w.snapshot().session(sid).clone()
}

/// A hosted `agent` session at work on a message of yours.
fn working(w: &World, agent: &str) -> String {
    let sid = started_as(w, agent);
    w.hosted_says(&sid, HostedEvent::TurnStarted);
    w.hosted_says(&sid, HostedEvent::Taken { text: "fix the footer".into() });
    w.settle();
    sid
}

fn last_words(w: &World, sid: &str) -> String {
    let s = session(w, sid);
    s["thread"].as_array().unwrap().iter().rev().find(|e| e["role"] != "you").map(|e| e["text"].as_str().unwrap_or_default().to_string()).unwrap_or_default()
}

#[test]
fn a_codex_session_retrying_says_so_not_thinking() {
    let w = World::new();
    let sid = working(&w, "codex");
    w.hosted_says(&sid, HostedEvent::Retrying(Retry::new("serverOverloaded".into(), 3, 5, 0, false, 0).by("Codex")));
    w.settle();
    let s = session(&w, &sid);
    assert_eq!((s["state"].as_str(), s["doing"].as_str()), (Some("working"), Some("Codex is overloaded · try 3 of 5")), "{s}");
}

#[test]
fn a_codex_session_out_of_usage_is_out_of_usage_as_codex_not_claude_code() {
    let w = World::new();
    let sid = working(&w, "codex");
    let said = "You’ve hit your usage limit. To get more access now, send a request to your admin or try again later.";
    w.hosted_says(&sid, HostedEvent::ApiError { error: "rate_limit".into(), text: said.into() });
    w.hosted_says(&sid, HostedEvent::TurnEnded { text: said.into(), failed: true, cost_usd: 0.0, unprompted: false });
    w.settle();
    let s = session(&w, &sid);
    assert_eq!(s["state"], "limited", "{s}");
    assert_eq!((s["limit"]["scope"].as_str(), s["limit"]["kind"].as_str()), (Some("Codex"), Some("agent")), "{s}");
    // A Claude session's turn ending well says nothing of Codex's plan.
    let c = running(&w, "go");
    w.hosted_says(&c, HostedEvent::TurnEnded { text: "Done.".into(), failed: false, cost_usd: 0.0, unprompted: false });
    w.settle();
    assert!(session(&w, &sid)["limit"]["resets_ms"].is_null(), "still out: {}", session(&w, &sid));
}

#[test]
fn a_pi_session_out_of_usage_is_out_of_usage() {
    let w = World::new();
    let sid = working(&w, "pi");
    let said = "You have hit your ChatGPT usage limit (plus plan). Try again in ~42 min.";
    w.hosted_says(&sid, HostedEvent::ApiError { error: "rate_limit".into(), text: said.into() });
    w.hosted_says(&sid, HostedEvent::TurnEnded { text: said.into(), failed: true, cost_usd: 0.0, unprompted: false });
    w.settle();
    let s = session(&w, &sid);
    assert_eq!((s["state"].as_str(), s["limit"]["scope"].as_str()), (Some("limited"), Some("Pi")), "{s}");
}

#[test]
fn a_claude_session_that_gave_up_waits_for_the_connection() {
    let w = World::new();
    let sid = running(&w, "go");
    w.hosted_says(&sid, HostedEvent::Retrying(Retry::new("unknown".into(), 10, 10, 0, true, 0)));
    let said = "API Error: Connection refused — a firewall or proxy may be blocking it (ECONNREFUSED)";
    w.hosted_says(&sid, HostedEvent::ApiError { error: "server_error".into(), text: said.into() });
    w.hosted_says(&sid, HostedEvent::TurnEnded { text: said.into(), failed: true, cost_usd: 0.0, unprompted: false });
    w.settle();
    assert_eq!(session(&w, &sid)["doing"], "No connection");
    assert_eq!(last_words(&w, &sid), "", "no error in its chat");
}

#[test]
fn a_codex_session_that_gave_up_waits_for_the_connection() {
    let w = World::new();
    let sid = working(&w, "codex");
    w.hosted_says(&sid, HostedEvent::Retrying(Retry::new("network".into(), 5, 5, 0, true, 0).by("Codex")));
    w.hosted_says(&sid, HostedEvent::TurnEnded { text: "stream disconnected before completion".into(), failed: true, cost_usd: 0.0, unprompted: false });
    w.settle();
    let s = session(&w, &sid);
    assert_eq!((s["no_link"]["held"].as_bool(), s["doing"].as_str()), (Some(true), Some("No connection")), "{s}");
    assert_eq!(last_words(&w, &sid), "");
}
