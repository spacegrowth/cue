//! A session slow to begin on a message, or one that stopped reading (#2039, hub/not_reading.rs): asked on its own input
//! whether it reads it. One that answers is never started again nor sent anything twice; one that doesn't is.

use super::hosted::{running, turn_ends};
use crate::hosted::HostedEvent;
use crate::testing::{Transcript, World};
use serde_json::json;

const MSG: &str = "move the header up";

/// A session at its prompt, its host keeping its inbox.
fn idle(w: &World) -> String {
    w.hosted.keep_inbox();
    let sid = running(w, "begin");
    turn_ends(w, &sid, "Done.");
    sid
}

/// `MSG` sent to it and all in its input.
fn sent_in(w: &World) -> String {
    let sid = idle(w);
    w.send_to(&sid, MSG);
    w.hosted_says(&sid, HostedEvent::Delivered { text: MSG.into() });
    sid
}

fn handed(w: &World, sid: &str) -> usize {
    w.hosted.sent().into_iter().filter(|(s, t)| s == sid && t == MSG).count()
}

fn log_op(w: &World, sid: &str, op: serde_json::Value) {
    Transcript::at(&w.hub().session_origin(sid).unwrap().transcript_path).entry(op);
}

fn said(sid: &str) -> String {
    crate::send_timing::reading_said(sid).join("\n")
}

/// Never started again, and handed the message once.
fn left_alone(w: &World, sid: &str) {
    assert!(w.hosted.closed().is_empty(), "{}", said(sid));
    assert_eq!(handed(w, sid), 1);
}

#[test]
fn one_slow_but_answering_is_never_started_again_and_its_message_says_so_after_two_minutes() {
    let w = World::new();
    let sid = sent_in(&w);
    w.advance(11_000);
    assert_eq!(w.hosted.asked_reading(&sid), 1);
    w.hosted.answers_reading(&sid);
    w.advance(90_000);
    assert_eq!(w.snapshot().last_yours(&sid)["step"], "delivered", "slow, no more");
    w.advance(30_000);
    let last = w.snapshot().last_yours(&sid).clone();
    assert_eq!((last["step"].as_str(), last["pending"].as_bool()), (Some("not_started"), Some(true)), "{last}");
    w.advance(20 * 60_000);
    left_alone(&w, &sid);
    let log = said(&sid);
    assert!(log.contains("asked whether it reads its input") && log.contains("answered within") && log.contains("hasn't begun on the message"), "{log}");
    // It begins after all.
    w.turn_starts(&sid);
    assert!(w.snapshot().last_yours(&sid)["pending"].is_null());
    assert_eq!(w.snapshot().state(&sid), "working");
}

#[test]
fn send_again_on_one_that_hasnt_begun_is_yours_to_press() {
    let w = World::new();
    let sid = sent_in(&w);
    w.advance(11_000);
    w.hosted.answers_reading(&sid);
    w.advance(120_000);
    w.hub().send_slow_again(&sid).unwrap();
    assert_eq!((w.hosted.closed().len(), handed(&w, &sid)), (1, 2), "once to each process");
}

#[test]
fn one_that_doesnt_answer_is_started_again_with_its_message_once_and_the_log_says_why() {
    let w = World::new();
    let sid = sent_in(&w);
    w.advance(29_000);
    left_alone(&w, &sid);
    w.advance(3_000);
    assert_eq!((w.hosted.closed(), handed(&w, &sid)), (vec![sid.clone()], 2));
    assert!(said(&sid).contains("started again: no answer in 20 s, its connection up"), "{}", said(&sid));
}

#[test]
fn nothing_is_started_again_while_the_connection_is_down_and_the_wait_counts_from_its_return() {
    let w = World::new();
    let sid = sent_in(&w);
    // Down before it would be asked.
    w.hosted.connection_down(true);
    w.advance(10 * 60_000);
    left_alone(&w, &sid);
    assert_eq!(w.hosted.asked_reading(&sid), 0);
    w.hosted.connection_down(false);
    w.advance(21_000);
    assert_eq!(w.hosted.asked_reading(&sid), 1, "back: looked at again");
    // Down while its answer is waited for: the answer waits for the connection too.
    w.hosted.connection_down(true);
    w.advance(10 * 60_000);
    left_alone(&w, &sid);
    w.hosted.connection_down(false);
    w.advance(10_000);
    left_alone(&w, &sid);
    w.hosted.answers_reading(&sid);
    w.advance(60_000);
    left_alone(&w, &sid);
}

#[test]
fn a_late_answer_spares_it_up_to_the_moment_it_would_be_closed() {
    // Just before its time is up.
    let w = World::new();
    let sid = sent_in(&w);
    w.advance(28_500);
    w.hosted.answers_reading(&sid);
    w.advance(5 * 60_000);
    left_alone(&w, &sid);
    drop(w);
    // After it was started again: that answer is the old process's, and changes nothing.
    let w = World::new();
    let sid = sent_in(&w);
    w.advance(32_000);
    assert_eq!((w.hosted.closed().len(), handed(&w, &sid)), (1, 2));
    w.hosted.answers_reading(&sid);
    w.advance(60_000);
    assert_eq!((w.hosted.closed().len(), handed(&w, &sid)), (1, 2));
}

/// Its time is up while something else holds its typing gate, and its answer comes before Cue gets to close it.
#[test]
fn an_answer_that_comes_as_cue_waits_to_close_it_spares_it() {
    let w = World::new();
    let sid = sent_in(&w);
    w.advance(11_000);
    let (_keep, answer) = {
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(Ok(json!({}))).unwrap();
        (tx, rx)
    };
    w.hub().restart_not_reading(&sid, "no answer in 20 s, its connection up", Some(answer));
    left_alone(&w, &sid);
}

#[test]
fn a_message_only_partly_handed_over_is_started_again_at_once_unless_the_connection_is_down() {
    let w = World::new();
    let sid = idle(&w);
    w.send_to(&sid, MSG);
    w.hosted_says(&sid, HostedEvent::NotReading);
    w.hosted.connection_down(true);
    w.advance(5 * 60_000);
    left_alone(&w, &sid);
    w.hosted.connection_down(false);
    w.advance(21_000);
    assert_eq!((w.hosted.closed().len(), handed(&w, &sid)), (1, 2), "not all in: no question needed");
    assert_eq!(w.hosted.asked_reading(&sid), 0);
    assert!(said(&sid).contains("started again: a message isn't all in its input"), "{}", said(&sid));
}

#[test]
fn one_that_cant_be_asked_keeps_the_rule_of_two_looks() {
    let w = World::new();
    w.hosted.cant_ask_reading("it takes no requests of Cue's");
    let sid = sent_in(&w);
    w.advance(19_000);
    left_alone(&w, &sid);
    w.advance(2_000);
    assert_eq!((w.hosted.closed().len(), handed(&w, &sid)), (1, 2));
    assert!(said(&sid).contains("can't be asked"), "{}", said(&sid));
}

#[test]
fn what_its_log_shows_it_read_never_goes_to_the_next_process() {
    let w = World::new();
    let sid = sent_in(&w);
    w.send_to(&sid, "and the footer");
    log_op(&w, &sid, json!({"type": "queue-operation", "operation": "enqueue", "content": MSG}));
    log_op(&w, &sid, json!({"type": "queue-operation", "operation": "dequeue"}));
    w.hub().send_slow_again(&sid).unwrap();
    assert_eq!(handed(&w, &sid), 1, "read by the old one");
    assert_eq!(w.hosted.sent().iter().filter(|(_, t)| t == "and the footer").count(), 2, "this one wasn't");
}

/// The same words sent before, and read then, aren't this message.
#[test]
fn the_same_words_read_an_hour_ago_dont_count_as_this_message() {
    let w = World::new();
    let sid = idle(&w);
    log_op(&w, &sid, json!({"type": "queue-operation", "operation": "enqueue", "content": MSG}));
    log_op(&w, &sid, json!({"type": "queue-operation", "operation": "dequeue"}));
    w.advance(3_600_000);
    w.send_to(&sid, MSG);
    w.hosted_says(&sid, HostedEvent::Delivered { text: MSG.into() });
    w.advance(32_000);
    assert_eq!((w.hosted.closed().len(), handed(&w, &sid)), (1, 2), "not read: goes to the new process");
}

/// #2070: Claude Code answers nothing while it connects to an MCP server just turned on, up to 30 s: no sign it stopped
/// reading. Once the switch is over, the same silence is one again.
#[test]
fn one_turning_on_an_mcp_server_is_not_started_again_for_its_silence() {
    let w = World::new();
    let sid = sent_in(&w);
    let turning_on = w.hub().mcp_change(&sid);
    w.advance(60_000);
    left_alone(&w, &sid);
    drop(turning_on);
    w.advance(45_000);
    assert_eq!((w.hosted.closed().len(), handed(&w, &sid)), (1, 2));
}
