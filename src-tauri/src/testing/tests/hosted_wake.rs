//! A paused hosted session woken for a message that doesn't wake (#857): its Claude ends before taking it, or won't
//! start. The message is kept, marked as not woken for, with Try again and Send to a fresh session. One only slow to
//! start or read its message (#1343) is waited for: its bubble says so, nothing is closed, and Stop and Send again
//! are yours.

use super::hosted::{running, turn_ends};
use crate::hosted::{HostedEvent, Start};
use crate::testing::World;

/// A hosted session whose Claude ended with its turn: paused, a message to it starts it again.
fn paused(w: &World) -> String {
    let sid = running(w, "go");
    turn_ends(w, &sid, "Done.");
    w.hosted.exits(&sid);
    w.hosted_says(&sid, HostedEvent::Exited { code: Some(0), during_turn: false, last_words: String::new() });
    assert_eq!(w.hub().session_origin(&sid).unwrap().agent_pid, None, "paused");
    sid
}

#[test]
fn a_message_whose_wake_exits_before_taking_it_says_it_didnt_wake_and_keeps_it() {
    let w = World::new();
    let sid = paused(&w);
    w.send_to(&sid, "and the docs?");
    assert_eq!(w.hosted.launched().last().map(|l| l.start.clone()), Some(Start::Resume(sid.clone())), "woken for it");
    assert_eq!(w.snapshot().last_yours(&sid)["pending"], true);
    // Its Claude dies resuming, before it takes anything.
    w.hosted.exits(&sid);
    w.hosted_says(&sid, HostedEvent::Exited { code: Some(1), during_turn: false, last_words: String::new() });
    let last = w.snapshot().last_yours(&sid).clone();
    assert_eq!((last["text"].as_str(), last["unsent"].as_bool(), last["no_wake"].as_bool()), (Some("and the docs?"), Some(true), Some(true)), "{last}");
    assert!(last["pending"].is_null(), "no longer on its way: {last}");
    assert!(last["delivery"].to_string().contains("didn't wake"), "{last}");
    // Try again wakes it once more, and this time it goes.
    w.send_to(&sid, "and the docs?");
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), "and the docs?".to_string())));
    w.hosted_says(&sid, HostedEvent::Taken { text: "and the docs?".into() });
    assert!(w.snapshot().last_yours(&sid)["no_wake"].is_null());
}

#[test]
fn a_wake_slow_to_take_the_message_says_still_starting_and_closes_nothing() {
    let w = World::new();
    let sid = paused(&w);
    w.send_to(&sid, "next");
    w.advance(crate::hub::hosted::WAKE_LIMIT_MS - 1000);
    assert_eq!(w.snapshot().last_yours(&sid)["pending"], true, "still on its way before the limit");
    assert!(w.snapshot().last_yours(&sid)["slow"].is_null());
    w.advance(2000);
    let last = w.snapshot().last_yours(&sid).clone();
    assert_eq!((last["pending"].as_bool(), last["slow"].as_str()), (Some(true), Some("starting")), "{last}");
    assert!(last["unsent"].is_null() && last["no_wake"].is_null(), "never marked failed: {last}");
    assert!(w.hosted.closed().is_empty(), "nothing closed");
    assert!(!w.hub().read(|st| st.sessions.last_no_wake(&sid)), "a Desk lead isn't told to move its item");
    // It reads it minutes later: taken, the bubble as any sent one.
    w.advance(3 * 60 * 1000);
    w.hosted_says(&sid, HostedEvent::Taken { text: "next".into() });
    let last = w.snapshot().last_yours(&sid).clone();
    assert!(last["pending"].is_null() && last["slow"].is_null(), "{last}");
    assert_eq!(w.snapshot().state(&sid), "working");
}

#[test]
fn a_slow_wake_that_then_exits_before_reading_says_it_didnt_wake() {
    let w = World::new();
    let sid = paused(&w);
    w.send_to(&sid, "next");
    w.advance(crate::hub::hosted::WAKE_LIMIT_MS + 1000);
    w.hosted.exits(&sid);
    w.hosted_says(&sid, HostedEvent::Exited { code: Some(1), during_turn: false, last_words: String::new() });
    let last = w.snapshot().last_yours(&sid).clone();
    assert_eq!((last["unsent"].as_bool(), last["no_wake"].as_bool()), (Some(true), Some(true)), "{last}");
    assert!(last["slow"].is_null(), "{last}");
    assert!(w.hub().read(|st| st.sessions.last_no_wake(&sid)), "it really ended: the Desk hears it");
}

#[test]
fn a_wake_that_takes_the_message_in_time_is_left_alone() {
    let w = World::new();
    let sid = paused(&w);
    w.send_to(&sid, "next");
    w.advance(5000);
    w.hosted_says(&sid, HostedEvent::Taken { text: "next".into() });
    w.advance(crate::hub::hosted::WAKE_LIMIT_MS);
    assert!(w.hosted.closed().is_empty());
    assert!(w.snapshot().last_yours(&sid)["unsent"].is_null());
    assert_eq!(w.snapshot().state(&sid), "working");
}

#[test]
fn a_wake_that_wont_start_says_it_didnt_wake() {
    let w = World::new();
    let sid = paused(&w);
    w.hosted.refuse("claude: not found");
    let _ = w.hub().send_to_session(&sid, "next", &[], false);
    let last = w.snapshot().last_yours(&sid).clone();
    assert_eq!((last["unsent"].as_bool(), last["no_wake"].as_bool()), (Some(true), Some(true)), "{last}");
    assert!(last["delivery"].to_string().contains("claude: not found"), "{last}");
}

#[test]
fn send_to_a_fresh_session_starts_one_from_its_last_reply_with_the_message_and_closes_the_old() {
    let w = World::new();
    let sid = paused(&w);
    w.send_to(&sid, "and the docs?");
    w.hosted.exits(&sid);
    w.hosted_says(&sid, HostedEvent::Exited { code: Some(1), during_turn: false, last_words: String::new() });
    let r = crate::hub::handoff_fresh_with(w.hub(), &sid, "and the docs?").unwrap();
    let new_id = r["session_id"].as_str().unwrap().to_string();
    assert!(!new_id.is_empty() && new_id != sid, "{r}");
    let first = w.hosted.sent().into_iter().find(|(s, _)| *s == new_id).map(|(_, t)| t).unwrap_or_default();
    assert!(first.contains("and the docs?") && first.contains("Carry on from an earlier session"), "{first}");
    assert!(w.hub().session_origin(&sid).is_none(), "the old one is closed (Closed keeps it)");
}

/// A hosted session whose Claude runs, its turn over: idle, its process still there.
fn idle(w: &World) -> String {
    w.hosted.watch_hangs();
    let sid = running(w, "go");
    turn_ends(w, &sid, "Done.");
    assert!(w.hub().session_origin(&sid).unwrap().agent_pid.is_some(), "still running");
    sid
}

#[test]
fn an_idle_claude_that_doesnt_read_a_message_says_so_and_send_again_starts_it_afresh() {
    let w = World::new();
    let sid = idle(&w);
    let launches = w.hosted.launched().len();
    w.send_to(&sid, "can you hear me");
    w.send_to(&sid, "hello?");
    w.advance(crate::hub::hosted::TAKE_LIMIT_MS - 1000);
    assert!(w.snapshot().last_yours(&sid)["slow"].is_null(), "not before the limit");
    w.advance(2000);
    let last = w.snapshot().last_yours(&sid).clone();
    assert_eq!((last["pending"].as_bool(), last["slow"].as_str()), (Some(true), Some("unread")), "{last}");
    assert!(w.hosted.closed().is_empty(), "nothing closed on its own");
    assert_eq!(w.hosted.launched().len(), launches, "nor started again");
    w.advance(10 * 60 * 1000);
    assert!(w.hosted.closed().is_empty(), "however long it waits");
    // Send again: started afresh on its conversation, both handed to it in order, the same bubbles.
    w.hub().send_slow_again(&sid).unwrap();
    assert_eq!(w.hosted.closed(), vec![sid.clone()]);
    assert_eq!(w.hosted.launched().len(), launches + 1, "started again");
    assert_eq!(w.hosted.launched().last().map(|l| l.start.clone()), Some(Start::Resume(sid.clone())), "on its conversation");
    let sent: Vec<String> = w.hosted.sent().into_iter().filter(|(s, _)| *s == sid).map(|(_, t)| t).collect();
    assert_eq!(sent.iter().rev().take(2).rev().cloned().collect::<Vec<_>>(), vec!["can you hear me".to_string(), "hello?".to_string()], "both handed to the new one, in order: {sent:?}");
    let last = w.snapshot().last_yours(&sid).clone();
    assert_eq!(last["pending"], true, "still on its way: {last}");
    assert!(last["slow"].is_null(), "{last}");
    assert!(last["delivery"].to_string().contains("Send again"), "{last}");
    w.hosted_says(&sid, HostedEvent::Taken { text: "can you hear me".into() });
    assert_eq!(w.snapshot().state(&sid), "working");
}

#[test]
fn stop_on_a_message_it_hasnt_read_closes_it_and_keeps_the_message() {
    let w = World::new();
    let sid = idle(&w);
    assert!(w.hub().stop_slow(&sid).is_err(), "nothing slow yet");
    w.send_to(&sid, "can you hear me");
    w.advance(crate::hub::hosted::TAKE_LIMIT_MS + 1000);
    w.hub().stop_slow(&sid).unwrap();
    assert_eq!(w.hosted.closed(), vec![sid.clone()]);
    assert_eq!(w.hub().session_origin(&sid).unwrap().agent_pid, None, "paused: Send again starts it");
    let last = w.snapshot().last_yours(&sid).clone();
    assert_eq!((last["text"].as_str(), last["unsent"].as_bool()), (Some("can you hear me"), Some(true)), "{last}");
    assert!(last["no_wake"].is_null() && last["slow"].is_null(), "{last}");
    assert!(last["delivery"].to_string().contains("you stopped it"), "{last}");
}

#[test]
fn an_idle_claude_that_takes_the_message_in_time_is_left_alone() {
    let w = World::new();
    let sid = idle(&w);
    w.send_to(&sid, "next");
    w.hosted_says(&sid, HostedEvent::Taken { text: "next".into() });
    w.advance(crate::hub::hosted::TAKE_LIMIT_MS + 1000);
    assert!(w.hosted.closed().is_empty());
}

#[test]
fn a_message_queued_mid_turn_is_never_taken_for_a_hang() {
    let w = World::new();
    w.hosted.watch_hangs();
    let sid = running(&w, "go");
    w.send_to(&sid, "also this");
    w.advance(crate::hub::hosted::TAKE_LIMIT_MS + 1000);
    assert!(w.hosted.closed().is_empty(), "it reads it at its next step");
}


#[test]
fn a_claude_idle_a_long_while_gets_the_message_as_it_is() {
    let w = World::new();
    let sid = idle(&w);
    let launches = w.hosted.launched().len();
    w.advance(20 * 60 * 1000);
    w.send_to(&sid, "back again");
    assert!(w.hosted.closed().is_empty(), "never closed for sitting idle");
    assert_eq!(w.hosted.launched().len(), launches);
    let sent: Vec<String> = w.hosted.sent().into_iter().filter(|(s, _)| *s == sid).map(|(_, t)| t).collect();
    assert_eq!(sent.iter().filter(|t| *t == "back again").count(), 1, "handed over once: {sent:?}");
}
