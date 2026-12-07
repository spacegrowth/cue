//! Cue starting a hosted session again by itself (#1465): it stopped reading its input, Send again, or Claude Code
//! closed before reading a message. Each covers its pane as ⋯ → Restart session does, saying why, and leaves a
//! "Started again" line in its chat once it's back (or why it didn't come back).

use super::hosted::{running, turn_ends};
use crate::hosted::HostedEvent;
use crate::testing::World;
use serde_json::Value;

fn idle(w: &World) -> String {
    let sid = running(w, "go");
    turn_ends(w, &sid, "Done.");
    sid
}

fn restarting(w: &World, sid: &str) -> Value {
    w.snapshot().0["restarting"][sid].clone()
}

fn restarted(w: &World, sid: &str) -> Value {
    w.snapshot().0["restarted"][sid].clone()
}

#[test]
fn a_session_not_reading_is_covered_while_cue_starts_it_again_then_says_started_again() {
    let w = World::new();
    w.hosted.keep_inbox();
    let sid = idle(&w);
    w.send_to(&sid, "the handoff?");
    w.hosted_says(&sid, HostedEvent::NotReading);
    w.advance(11_000);
    let r = restarting(&w, &sid);
    assert_eq!(r["step"], "load", "{r}");
    assert!(r["why"].as_str().unwrap().starts_with("It stopped reading your messages"), "{r}");
    assert_eq!(r["mcp"], false);
    // Back (on this Mac, once Claude Code lists it; here never, so after the wait): the cover goes, the line stays.
    w.advance(21_000);
    assert_eq!(restarting(&w, &sid), Value::Null);
    let line = &restarted(&w, &sid)[0];
    assert!(line["why"].as_str().unwrap().starts_with("It stopped reading"), "{line}");
    assert!(line["error"].is_null(), "{line}");
}

#[test]
fn send_again_covers_the_pane_saying_why() {
    let w = World::new();
    let sid = idle(&w);
    w.send_to(&sid, "can you hear me");
    w.hosted_says(&sid, HostedEvent::Delivered { text: "can you hear me".into() });
    w.hub().send_slow_again(&sid).unwrap();
    let r = restarting(&w, &sid);
    assert_eq!(r["step"], "load", "{r}");
    assert!(r["why"].as_str().unwrap().starts_with("You pressed Send again"), "{r}");
    w.advance(21_000);
    assert_eq!(restarting(&w, &sid), Value::Null);
    assert!(restarted(&w, &sid)[0]["why"].as_str().unwrap().starts_with("You pressed Send again"));
}

#[test]
fn an_agent_closed_before_reading_is_covered_and_dying_again_says_it_didnt_come_back() {
    let w = World::new();
    w.hosted.keep_inbox();
    let sid = idle(&w);
    w.send_to(&sid, "next");
    w.hosted_says(&sid, HostedEvent::Delivered { text: "next".into() });
    w.hosted.exits(&sid);
    w.hosted_says(&sid, HostedEvent::Exited { code: Some(1), during_turn: false, last_words: String::new() });
    w.settle();
    let r = restarting(&w, &sid);
    assert!(r["why"].as_str().unwrap().starts_with("Claude Code closed before it read your message"), "{r}");
    // It dies again before it's back: the cover goes, and its line says it didn't come back.
    w.hosted.exits(&sid);
    w.hosted_says(&sid, HostedEvent::Exited { code: Some(1), during_turn: false, last_words: String::new() });
    w.settle();
    assert_eq!(restarting(&w, &sid), Value::Null);
    let line = &restarted(&w, &sid)[0];
    assert_eq!(line["error"], "Claude Code closed again before it was back", "{line}");
}

#[test]
fn a_manual_restart_has_no_reason() {
    let w = World::new();
    let sid = idle(&w);
    w.hub().restart_begin(&sid, None, false);
    assert!(restarting(&w, &sid)["why"].is_null());
    w.hub().restart_end(&sid, None);
    w.settle();
    assert!(restarted(&w, &sid)[0]["why"].is_null());
}
