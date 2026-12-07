//! A paused hosted session woken for a message that doesn't wake (#857): its Claude ends before taking it, or won't
//! start. The message is kept, marked as not woken for, with Try again and Send to a fresh session. One only slow to
//! start or read its message (#1343) is waited for with no stopwatch (#1345): its bubble says where the message is
//! (starting, received, delivered, read), nothing is closed, and Stop and Send again are yours. One whose agent dies
//! before reading what waits in its host's inbox is started again with it, sent once.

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
    assert!(w.hosted.took_back().contains(&(sid.clone(), None)), "said not sent: nothing of it left waiting in its inbox");
}

#[test]
fn a_message_to_a_resting_session_says_where_it_is_and_is_waited_for_with_no_stopwatch() {
    let w = World::new();
    let sid = paused(&w);
    w.send_to(&sid, "next");
    let last = w.snapshot().last_yours(&sid).clone();
    assert_eq!((last["pending"].as_bool(), last["step"].as_str()), (Some(true), Some("received")), "{last}");
    assert!(last["delivery"].to_string().contains("starting it"), "started for it first: {last}");
    // All in, but it's still starting up: Starting it until it reads it (#1468), not Delivered.
    w.hosted_says(&sid, HostedEvent::Delivered { text: "next".into() });
    assert_eq!(w.snapshot().last_yours(&sid)["step"], "starting");
    w.hosted_says(&sid, HostedEvent::Delivered { text: "next".into() });
    assert_eq!(w.snapshot().last_yours(&sid)["step"], "starting");
    w.advance(10 * 60 * 1000);
    let last = w.snapshot().last_yours(&sid).clone();
    assert_eq!((last["pending"].as_bool(), last["step"].as_str()), (Some(true), Some("starting")), "still waited for: {last}");
    assert!(last["unsent"].is_null() && last["no_wake"].is_null(), "never marked failed: {last}");
    assert!(w.hosted.closed().is_empty(), "nothing closed");
    assert!(!w.hub().read(|st| st.sessions.last_no_wake(&sid)), "a Desk lead isn't told to move its item");
    // It reads it: taken, the bubble as any sent one, and its host told so.
    w.hosted_says(&sid, HostedEvent::Taken { text: "next".into() });
    let last = w.snapshot().last_yours(&sid).clone();
    assert!(last["pending"].is_null() && last["step"].is_null(), "{last}");
    assert_eq!(w.snapshot().state(&sid), "working");
    assert!(w.hosted.took_back().contains(&(sid.clone(), Some("next".to_string()))));
}

#[test]
fn a_slow_wake_that_then_exits_before_reading_says_it_didnt_wake() {
    let w = World::new();
    let sid = paused(&w);
    w.hosted.keep_inbox();
    w.send_to(&sid, "next");
    w.advance(60_000);
    w.hosted.exits(&sid);
    w.hosted_says(&sid, HostedEvent::Exited { code: Some(1), during_turn: false, last_words: String::new() });
    let last = w.snapshot().last_yours(&sid).clone();
    assert_eq!((last["unsent"].as_bool(), last["no_wake"].as_bool()), (Some(true), Some(true)), "{last}");
    assert!(last["step"].is_null(), "{last}");
    assert_eq!(w.hosted.launched().iter().filter(|l| l.start == Start::Resume(sid.clone())).count(), 1, "started for it once, not again in a loop");
    assert!(w.hub().read(|st| st.sessions.last_no_wake(&sid)), "it really ended: the Desk hears it");
}

#[test]
fn a_wake_that_takes_the_message_in_time_is_left_alone() {
    let w = World::new();
    let sid = paused(&w);
    w.send_to(&sid, "next");
    w.advance(5000);
    w.hosted_says(&sid, HostedEvent::Taken { text: "next".into() });
    w.advance(60_000);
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
    let sid = running(w, "go");
    turn_ends(w, &sid, "Done.");
    assert!(w.hub().session_origin(&sid).unwrap().agent_pid.is_some(), "still running");
    sid
}

#[test]
fn an_idle_claude_that_doesnt_read_a_message_is_waited_for_and_send_again_starts_it_afresh() {
    let w = World::new();
    let sid = idle(&w);
    let launches = w.hosted.launched().len();
    w.send_to(&sid, "can you hear me");
    w.send_to(&sid, "hello?");
    w.hosted_says(&sid, HostedEvent::Delivered { text: "can you hear me".into() });
    w.hosted_says(&sid, HostedEvent::Delivered { text: "hello?".into() });
    w.advance(10 * 60 * 1000);
    let last = w.snapshot().last_yours(&sid).clone();
    assert_eq!((last["pending"].as_bool(), last["step"].as_str()), (Some(true), Some("delivered")), "{last}");
    assert!(w.hosted.closed().is_empty(), "nothing closed on its own, however long it waits");
    assert_eq!(w.hosted.launched().len(), launches, "nor started again");
    // Send again: started afresh on its conversation, both handed to it in order, once each, the same bubbles.
    w.hub().send_slow_again(&sid).unwrap();
    assert_eq!(w.hosted.closed(), vec![sid.clone()]);
    assert_eq!(w.hosted.launched().len(), launches + 1, "started again");
    assert_eq!(w.hosted.launched().last().map(|l| l.start.clone()), Some(Start::Resume(sid.clone())), "on its conversation");
    let sent: Vec<String> = w.hosted.sent().into_iter().filter(|(s, _)| *s == sid).map(|(_, t)| t).collect();
    assert_eq!(sent.iter().rev().take(2).rev().cloned().collect::<Vec<_>>(), vec!["can you hear me".to_string(), "hello?".to_string()], "both handed to the new one, in order: {sent:?}");
    assert_eq!(sent.iter().filter(|t| *t == "hello?").count(), 2, "once to each process: {sent:?}");
    let last = w.snapshot().last_yours(&sid).clone();
    assert_eq!((last["pending"].as_bool(), last["step"].as_str()), (Some(true), Some("starting")), "still on its way, Starting it: {last}");
    assert!(last["delivery"].to_string().contains("Send again"), "{last}");
    w.hosted_says(&sid, HostedEvent::Taken { text: "can you hear me".into() });
    assert_eq!(w.snapshot().state(&sid), "working");
}

/// The connection to its machine is down when you send (#1346): the message says it waits for the connection, is
/// never said failed or closed for however long that takes, and goes on through received and read once it's back.
#[test]
fn a_message_sent_while_the_connection_to_its_machine_is_down_waits_for_it_and_goes_once() {
    let w = World::new();
    w.hosted.keep_inbox();
    let sid = idle(&w);
    let launches = w.hosted.launched().len();
    w.hosted.connection_down(true);
    w.send_to(&sid, "are you there");
    let last = w.snapshot().last_yours(&sid).clone();
    assert_eq!((last["pending"].as_bool(), last["step"].as_str()), (Some(true), Some("connection")), "{last}");
    w.advance(20 * 60 * 1000);
    let last = w.snapshot().last_yours(&sid).clone();
    assert_eq!((last["pending"].as_bool(), last["step"].as_str()), (Some(true), Some("connection")), "still waiting: {last}");
    assert!(last["unsent"].is_null() && last["no_wake"].is_null(), "never said failed: {last}");
    assert!(w.hosted.closed().is_empty(), "not taken for hung, nothing closed");
    assert_eq!(w.hosted.launched().len(), launches, "nor started again");
    // Back: its host has it, then the session reads it. Handed over once.
    w.hosted.connection_down(false);
    w.hosted_says(&sid, HostedEvent::Received { text: "are you there".into() });
    assert_eq!(w.snapshot().last_yours(&sid)["step"], "received");
    w.hosted_says(&sid, HostedEvent::Taken { text: "are you there".into() });
    let last = w.snapshot().last_yours(&sid).clone();
    assert!(last["pending"].is_null(), "read: {last}");
    let sent = w.hosted.sent().into_iter().filter(|(s, t)| *s == sid && t == "are you there").count();
    assert_eq!(sent, 1, "handed over once");
}

/// Its agent dies before reading what waits in its host's inbox (#1345): started again on its conversation, the host
/// hands it the message again (Cue doesn't send it a second time), and its bubble says so. Dying again before reading
/// says it didn't wake.
#[test]
fn an_agent_that_dies_before_reading_is_started_again_with_the_message_kept_and_sent_once() {
    let w = World::new();
    w.hosted.keep_inbox();
    let sid = idle(&w);
    let launches = w.hosted.launched().len();
    w.send_to(&sid, "next");
    w.hosted_says(&sid, HostedEvent::Delivered { text: "next".into() });
    w.hosted.exits(&sid);
    w.hosted_says(&sid, HostedEvent::Exited { code: Some(1), during_turn: false, last_words: String::new() });
    w.settle();
    assert_eq!(w.hosted.launched().len(), launches + 1, "started again for it");
    assert_eq!(w.hosted.launched().last().map(|l| l.start.clone()), Some(Start::Resume(sid.clone())));
    let sent = w.hosted.sent().into_iter().filter(|(s, t)| *s == sid && t == "next").count();
    assert_eq!(sent, 1, "its host hands it over again, Cue doesn't send it twice");
    let last = w.snapshot().last_yours(&sid).clone();
    assert_eq!((last["pending"].as_bool(), last["step"].as_str()), (Some(true), Some("starting")), "{last}");
    assert!(last["delivery"].to_string().contains("before reading it"), "{last}");
    assert!(last["unsent"].is_null(), "{last}");
    // It dies again before reading it: it didn't wake, the message kept for Try again.
    w.hosted.exits(&sid);
    w.hosted_says(&sid, HostedEvent::Exited { code: Some(1), during_turn: false, last_words: String::new() });
    w.settle();
    assert_eq!(w.hosted.launched().len(), launches + 1, "not started again in a loop");
    let last = w.snapshot().last_yours(&sid).clone();
    assert_eq!((last["unsent"].as_bool(), last["no_wake"].as_bool()), (Some(true), Some(true)), "{last}");
    assert!(w.hosted.took_back().contains(&(sid.clone(), None)), "its inbox let go: Try again sends it once");
}

/// Without an inbox beside it (Cue's own child), an agent that dies first leaves the message said not sent, as before.
#[test]
fn an_agent_with_no_inbox_that_dies_before_reading_says_it_didnt_go() {
    let w = World::new();
    let sid = idle(&w);
    let launches = w.hosted.launched().len();
    w.send_to(&sid, "next");
    w.hosted.exits(&sid);
    w.hosted_says(&sid, HostedEvent::Exited { code: Some(1), during_turn: false, last_words: String::new() });
    w.settle();
    assert_eq!(w.hosted.launched().len(), launches, "not started again");
    let last = w.snapshot().last_yours(&sid).clone();
    assert_eq!(last["unsent"].as_bool(), Some(true), "{last}");
}

#[test]
fn stop_on_a_message_it_hasnt_read_closes_it_and_keeps_the_message() {
    let w = World::new();
    let sid = idle(&w);
    assert!(w.hub().stop_slow(&sid).is_err(), "nothing unread yet");
    w.send_to(&sid, "can you hear me");
    w.hub().stop_slow(&sid).unwrap();
    assert_eq!(w.hosted.closed(), vec![sid.clone()]);
    assert_eq!(w.hub().session_origin(&sid).unwrap().agent_pid, None, "paused: Send again starts it");
    let last = w.snapshot().last_yours(&sid).clone();
    assert_eq!((last["text"].as_str(), last["unsent"].as_bool()), (Some("can you hear me"), Some(true)), "{last}");
    assert!(last["no_wake"].is_null() && last["step"].is_null(), "{last}");
    assert!(last["delivery"].to_string().contains("you stopped it"), "{last}");
}

#[test]
fn an_idle_claude_that_takes_the_message_in_time_is_left_alone() {
    let w = World::new();
    let sid = idle(&w);
    w.send_to(&sid, "next");
    w.hosted_says(&sid, HostedEvent::Taken { text: "next".into() });
    w.advance(60_000);
    assert!(w.hosted.closed().is_empty());
}

#[test]
fn a_message_queued_mid_turn_is_never_taken_for_a_hang() {
    let w = World::new();
    let sid = running(&w, "go");
    w.send_to(&sid, "also this");
    w.advance(60_000);
    assert!(w.hosted.closed().is_empty(), "it reads it at its next step");
}

/// Handed to a session whose agent is mid-turn while Cue shows it idle (a turn Cue's own message started, still
/// thinking, has said nothing yet): the message says it's queued, and stays so whatever the host says after; it's
/// read at its next step. Nothing is closed or offered again (#1345).
#[test]
fn a_message_handed_to_an_agent_mid_turn_says_queued_until_it_reads_it() {
    let w = World::new();
    let sid = idle(&w);
    w.hosted.mid_turn(&sid, true);
    w.send_to(&sid, "box is up");
    let last = w.snapshot().last_yours(&sid).clone();
    assert_eq!((last["pending"].as_bool(), last["step"].as_str()), (Some(true), Some("queued")), "{last}");
    w.hosted_says(&sid, HostedEvent::Delivered { text: "box is up".into() });
    w.advance(60_000);
    assert_eq!(w.snapshot().last_yours(&sid)["step"], "queued", "still queued, not delivered and waiting");
    assert!(w.hosted.closed().is_empty());
    w.hosted.mid_turn(&sid, false);
    w.hosted_says(&sid, HostedEvent::Taken { text: "box is up".into() });
    let last = w.snapshot().last_yours(&sid).clone();
    assert!(last["pending"].is_null() && last["step"].is_null(), "read: {last}");
}

#[test]
fn a_message_handed_to_an_idle_agent_isnt_queued() {
    let w = World::new();
    let sid = idle(&w);
    w.send_to(&sid, "next");
    assert_eq!(w.snapshot().last_yours(&sid)["step"], "received");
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

/// How many times `text` was handed to session `sid`.
fn handed(w: &World, sid: &str, text: &str) -> usize {
    w.hosted.sent().into_iter().filter(|(s, t)| s == sid && t == text).count()
}

/// Its host says an idle session isn't reading its input (#1361): the message says so, and once Cue has seen it idle
/// about 10 s more it starts it again by itself, as Send again does, the message going in once. Not again and again.
#[test]
fn an_idle_session_that_isnt_reading_is_started_again_by_itself_once() {
    let w = World::new();
    w.hosted.keep_inbox();
    let sid = idle(&w);
    let launches = w.hosted.launched().len();
    w.send_to(&sid, "the handoff?");
    w.hosted_says(&sid, HostedEvent::NotReading);
    assert_eq!(w.snapshot().last_yours(&sid)["step"], "not_reading");
    w.advance(9_000);
    assert!(w.hosted.closed().is_empty(), "not before it's been idle a while");
    w.advance(2_000);
    assert!(w.hosted.closed().is_empty(), "idle at one look: it may only be slow (#1468)");
    w.advance(10_000);
    assert_eq!(w.hosted.closed(), vec![sid.clone()]);
    assert_eq!(w.hosted.launched().last().map(|l| l.start.clone()), Some(Start::Resume(sid.clone())), "on its conversation");
    assert_eq!(w.hosted.launched().len(), launches + 1);
    assert_eq!(handed(&w, &sid, "the handoff?"), 2, "once to each process");
    let last = w.snapshot().last_yours(&sid).clone();
    assert_eq!((last["pending"].as_bool(), last["step"].as_str()), (Some(true), Some("starting")), "still on its way: {last}");
    assert!(last["delivery"].to_string().contains("wasn't reading its input"), "{last}");
    // The new one doesn't read either: left as it is, not started over and over.
    w.hosted_says(&sid, HostedEvent::NotReading);
    w.advance(60_000);
    assert_eq!(w.hosted.launched().len(), launches + 1);
    w.hosted_says(&sid, HostedEvent::Taken { text: "the handoff?".into() });
    assert_eq!(w.snapshot().state(&sid), "working");
}

/// Not reading while its agent is at work (a turn Cue doesn't show yet), or compacting (Claude's own, set off by the
/// message): never closed meanwhile; idle at two looks after, started again (#1361, #1468).
#[test]
fn a_session_at_work_or_compacting_is_never_started_again_for_not_reading() {
    let w = World::new();
    w.hosted.keep_inbox();
    let sid = idle(&w);
    let launches = w.hosted.launched().len();
    w.send_to(&sid, "next");
    w.hosted.mid_turn(&sid, true);
    w.hosted_says(&sid, HostedEvent::NotReading);
    w.advance(5 * 60_000);
    assert!(w.hosted.closed().is_empty(), "at work: never closed");
    w.hosted.mid_turn(&sid, false);
    w.hosted_says(&sid, HostedEvent::Compacting { done: false });
    w.advance(5 * 60_000);
    assert!(w.hosted.closed().is_empty(), "compacting: never closed");
    assert_eq!(w.snapshot().last_yours(&sid)["pending"], true);
    w.hosted_says(&sid, HostedEvent::Compacting { done: true });
    w.advance(9_000);
    assert!(w.hosted.closed().is_empty(), "just back from compacting: not yet");
    w.advance(12_000);
    assert!(w.hosted.closed().is_empty(), "idle at one look since: it may only be slow (#1468)");
    w.advance(10_000);
    assert_eq!(w.hosted.closed(), vec![sid.clone()], "idle at two looks after: started again");
    assert_eq!(w.hosted.launched().len(), launches + 1);
}

/// Not reading, then all of it goes in and it's read: nothing more to do (#1361).
#[test]
fn a_message_that_goes_in_and_is_read_after_all_needs_no_restart() {
    let w = World::new();
    w.hosted.keep_inbox();
    let sid = idle(&w);
    w.send_to(&sid, "slow line");
    w.hosted_says(&sid, HostedEvent::NotReading);
    w.hosted_says(&sid, HostedEvent::Delivered { text: "slow line".into() });
    assert_eq!(w.snapshot().last_yours(&sid)["step"], "delivered");
    w.advance(3_000);
    w.hosted_says(&sid, HostedEvent::TurnStarted);
    w.advance(60_000);
    assert!(w.hosted.closed().is_empty());
}

/// A message handed to an idle session and never taken, with no word from its host that it isn't reading (#1361):
/// what happened to the Desk lead after a compaction, every message waiting in the host behind a line already stuck,
/// or a short line that went all in and was never read. The first such message gets it started again, about 10 s on,
/// and goes in once; nothing waits for it to be given up on.
#[test]
fn a_send_handed_to_an_idle_session_but_never_taken_starts_it_again() {
    let w = World::new();
    w.hosted.keep_inbox();
    let sid = idle(&w);
    let launches = w.hosted.launched().len();
    w.send_to(&sid, "you never answered me");
    w.hosted_says(&sid, HostedEvent::Delivered { text: "you never answered me".into() });
    w.advance(9_000);
    assert!(w.hosted.closed().is_empty(), "an idle Claude gets its few seconds to read it");
    w.advance(2_000);
    assert!(w.hosted.closed().is_empty(), "idle at one look: it may only be slow (#1468)");
    w.advance(10_000);
    assert_eq!(w.hosted.closed(), vec![sid.clone()], "not taken, idle at two looks, not in its log: started again");
    assert_eq!(w.hosted.launched().len(), launches + 1);
    assert_eq!(w.hosted.launched().last().map(|l| l.start.clone()), Some(Start::Resume(sid.clone())));
    assert_eq!(handed(&w, &sid, "you never answered me"), 2, "once to each process");
    // A second message meanwhile doesn't start it a second time.
    w.send_to(&sid, "hello?");
    w.advance(60_000);
    assert_eq!(w.hosted.launched().len(), launches + 1);
    w.turn_starts(&sid);
    assert_eq!(w.snapshot().state(&sid), "working");
}

/// A message handed mid-turn waits for the turn, however long; only once it's idle and still hasn't taken it is the
/// session started again (#1361). One taken at the turn's end is left alone.
#[test]
fn a_message_queued_mid_turn_is_only_looked_at_once_the_turn_is_over() {
    let w = World::new();
    w.hosted.keep_inbox();
    let sid = idle(&w);
    w.hosted.mid_turn(&sid, true);
    w.send_to(&sid, "after this");
    assert_eq!(w.snapshot().last_yours(&sid)["step"], "queued");
    w.advance(20 * 60_000);
    assert!(w.hosted.closed().is_empty(), "mid-turn: never closed");
    w.hosted.mid_turn(&sid, false);
    w.advance(5_000);
    w.turn_starts(&sid);
    w.advance(60_000);
    assert!(w.hosted.closed().is_empty(), "it read it at the turn's end");
}

/// A session with no inbox beside it (not run by a host) is never started again for this: nothing says it reads
/// (#1361).
#[test]
fn a_session_with_no_host_inbox_is_never_started_again_for_not_reading() {
    let w = World::new();
    let sid = idle(&w);
    w.send_to(&sid, "anyone?");
    w.advance(10 * 60_000);
    assert!(w.hosted.closed().is_empty());
}

/// What was handed to session `sid` from the `from`th send on, in order.
fn sent_since(w: &World, sid: &str, from: usize) -> Vec<String> {
    w.hosted.sent()[from..].iter().filter(|(s, _)| s == sid).map(|(_, t)| t.clone()).collect()
}

/// Whether your message `text` to `sid` is still on its way (not read).
fn on_its_way(w: &World, sid: &str, text: &str) -> bool {
    w.snapshot().session(sid)["thread"].as_array().unwrap().iter().any(|e| e["role"] == "you" && e["text"] == text && e["pending"] == true)
}

/// Two sends close together to a session that isn't reading (#1361): Cue starts it again once, and both go to the new
/// one, in order, once each. The newer one never takes the older one's place.
#[test]
fn two_sends_close_together_to_a_session_not_reading_both_go_in_order() {
    let w = World::new();
    w.hosted.keep_inbox();
    let sid = idle(&w);
    let launches = w.hosted.launched().len();
    let before = w.hosted.sent().len();
    w.send_to(&sid, "see these");
    w.advance(3_000);
    w.send_to(&sid, "are you working");
    w.advance(18_000);
    assert_eq!(w.hosted.launched().len(), launches + 1, "started again once");
    assert_eq!(sent_since(&w, &sid, before), ["see these", "are you working", "see these", "are you working"], "both again, in order, once each");
    w.advance(60_000);
    assert_eq!(w.hosted.launched().len(), launches + 1, "the second one's look starts nothing more");
    w.turn_starts(&sid);
    assert!(!on_its_way(&w, &sid, "see these"), "the older one is the one read first");
    assert!(on_its_way(&w, &sid, "are you working"), "the newer one is still on its way, never dropped");
}

/// Two messages on their way to a session that isn't reading, then ⋯ → Restart session (it parks and resumes it, which
/// lets its host's inbox go), then one more (#1361: what happened to the Desk lead at 17:38). The two go to the new
/// process again first, in order, once each, then the new one; the first turn it starts is the oldest's, so none is
/// taken for read without it.
#[test]
fn restart_session_sends_what_it_hadnt_read_again_in_order_before_anything_newer() {
    let w = World::new();
    w.hosted.keep_inbox();
    let sid = idle(&w);
    w.send_to(&sid, "see these");
    w.send_to(&sid, "don't just hack it");
    w.hosted_says(&sid, HostedEvent::NotReading);
    let before = w.hosted.sent().len();
    crate::ipc::park(w.hub(), &sid).unwrap();
    crate::ipc::resume_parked_session(w.hub(), &sid, "").unwrap();
    w.send_to(&sid, "are you working");
    assert_eq!(sent_since(&w, &sid, before), ["see these", "don't just hack it", "are you working"]);
    for t in ["see these", "don't just hack it", "are you working"] {
        assert!(on_its_way(&w, &sid, t), "{t} on its way");
    }
    w.turn_starts(&sid);
    assert!(!on_its_way(&w, &sid, "see these"));
    assert!(on_its_way(&w, &sid, "don't just hack it") && on_its_way(&w, &sid, "are you working"), "the rest still on their way");
}

/// A message its host still held, not all in, when Cue closed its agent never reached it (#1373): it says it didn't go,
/// with Send again, even one Cue had already taken for read. One still on its way here goes again as before, once.
#[test]
fn send_again_says_a_message_the_host_still_held_that_cue_took_for_read_didnt_go() {
    let w = World::new();
    w.hosted.keep_inbox();
    let sid = idle(&w);
    w.send_to(&sid, "the whole summary");
    // Taken for read too early (a compaction's own turn start and end, as it was sent): its bubble looks sent.
    w.hosted_says(&sid, HostedEvent::Taken { text: "the whole summary".into() });
    turn_ends(&w, &sid, "Compacted.");
    assert!(w.snapshot().last_yours(&sid)["pending"].is_null());
    w.send_to(&sid, "hello?");
    // Neither went in: the first is stuck, the second waits behind it.
    w.hosted.holds(&sid, &["the whole summary", "hello?"]);
    w.hub().send_slow_again(&sid).unwrap();
    let snap = w.snapshot();
    let yours: Vec<serde_json::Value> = snap.session(&sid)["thread"].as_array().unwrap().iter().filter(|e| e["role"] == "you").cloned().collect();
    let summary = yours.iter().find(|e| e["text"] == "the whole summary").unwrap();
    assert_eq!(summary["unsent"], true, "says it didn't go, with Send again: {summary}");
    assert!(summary["delivery"].to_string().contains("closed before this went in"), "{summary}");
    let hello = yours.iter().find(|e| e["text"] == "hello?").unwrap();
    assert_eq!((hello["pending"].as_bool(), hello["unsent"].as_bool()), (Some(true), None), "still on its way, sent again: {hello}");
    let sent: Vec<String> = w.hosted.sent().into_iter().filter(|(s, _)| *s == sid).map(|(_, t)| t).collect();
    assert_eq!(sent.iter().filter(|t| *t == "hello?").count(), 2, "once to each process: {sent:?}");
    assert_eq!(sent.iter().filter(|t| *t == "the whole summary").count(), 1, "not sent again on its own: you choose: {sent:?}");
}

/// Across Cue starting again (the host kept the agent running), then ⋯ Restart: what the host still held comes back
/// as didn't go in the chat the session is resumed with, though this Cue never had it on its way.
#[test]
fn a_restart_after_cue_started_again_says_what_the_host_still_held_didnt_go() {
    let mut w = World::new();
    w.hosted.keep_inbox();
    let sid = idle(&w);
    w.hosted.under_host(&sid);
    w.send_to(&sid, "are you working");
    w.hosted_says(&sid, HostedEvent::Taken { text: "are you working".into() });
    turn_ends(&w, &sid, "Compacted.");
    w.relaunch();
    assert!(w.snapshot().last_yours(&sid)["pending"].is_null(), "this Cue has nothing on its way");
    w.hosted.holds(&sid, &["are you working"]);
    crate::ipc::park(w.hub(), &sid).unwrap();
    crate::ipc::resume_parked_session(w.hub(), &sid, "").unwrap();
    let last = w.snapshot().last_yours(&sid).clone();
    assert_eq!((last["text"].as_str(), last["unsent"].as_bool()), (Some("are you working"), Some(true)), "{last}");
}

/// The Desk lead at 16:45 and 18:27 (#1384): Cue compacts it between turns, and what it sends once that's done (the
/// whole Desk summary) doesn't go in. A turn start that comes meanwhile (a compaction's own closing lines carry one)
/// never counts it as read: it stays on its way, its host's "isn't reading" marks it, and Cue starts the session again
/// with it a few seconds on, instead of leaving it at "received" behind everything sent after it.
#[test]
fn a_message_sent_after_a_compaction_that_doesnt_go_in_stays_unread_and_is_started_again() {
    let w = World::new();
    w.hosted.keep_inbox();
    let sid = idle(&w);
    let launches = w.hosted.launched().len();
    w.hosted_says(&sid, HostedEvent::Compacting { done: false });
    w.send_to(&sid, "the whole Desk summary");
    assert_eq!(w.snapshot().session(&sid)["held"]["text"], "the whole Desk summary", "kept while it compacts");
    // Its closing lines end with a result, and only then is it done (translate.rs): what was kept goes.
    w.hosted_says(&sid, HostedEvent::TurnEnded { text: "Compacted".into(), failed: false, cost_usd: 0.0, unprompted: true });
    w.hosted_says(&sid, HostedEvent::Compacting { done: true });
    w.settle();
    assert_eq!(handed(&w, &sid, "the whole Desk summary"), 1, "sent once it's done");
    // A turn starts before any of it is in: not read.
    w.hosted_says(&sid, HostedEvent::TurnStarted);
    assert!(on_its_way(&w, &sid, "the whole Desk summary"), "a turn that started before it was in didn't read it");
    w.hosted_says(&sid, HostedEvent::TurnEnded { text: String::new(), failed: false, cost_usd: 0.0, unprompted: true });
    w.hosted_says(&sid, HostedEvent::NotReading);
    assert_eq!(w.snapshot().last_yours(&sid)["step"], "not_reading", "its host's word lands on it");
    w.advance(21_000);
    assert_eq!(w.hosted.closed(), vec![sid.clone()], "not read, idle: started again with it");
    assert_eq!(w.hosted.launched().len(), launches + 1);
    assert_eq!(handed(&w, &sid, "the whole Desk summary"), 2, "and it goes to the new process");
    assert!(on_its_way(&w, &sid, "the whole Desk summary"), "still on its way until the new process reads it");
    w.turn_starts(&sid);
    assert!(!on_its_way(&w, &sid, "the whole Desk summary"), "read once it's all in and a turn starts");
}

/// A turn can start a moment before its host's word that the message is all in arrives (they come on different
/// lines): the message is settled as that turn's once the word comes, while the turn is on (#1384).
#[test]
fn a_turn_that_starts_just_before_its_message_is_said_all_in_takes_it_when_that_comes() {
    let w = World::new();
    let sid = idle(&w);
    w.send_to(&sid, "add a test");
    w.hosted_says(&sid, HostedEvent::TurnStarted);
    assert!(on_its_way(&w, &sid, "add a test"), "not in yet: not read");
    w.hosted_says(&sid, HostedEvent::Delivered { text: "add a test".into() });
    assert!(!on_its_way(&w, &sid, "add a test"), "all in, its turn on: read");
    assert_eq!(w.snapshot().state(&sid), "working");
    // Said all in only after that turn ended: not that turn's.
    turn_ends(&w, &sid, "Done.");
    w.send_to(&sid, "and the docs");
    w.hosted_says(&sid, HostedEvent::TurnStarted);
    w.hosted_says(&sid, HostedEvent::TurnEnded { text: String::new(), failed: false, cost_usd: 0.0, unprompted: true });
    w.hosted_says(&sid, HostedEvent::Delivered { text: "and the docs".into() });
    assert!(on_its_way(&w, &sid, "and the docs"), "the turn it started before was over: still on its way");
}

// ---- #1472: the two waits of docs/reviews/lead-delivered-waiting.md made to happen (its note:
// docs/reviews/lead-delivered-waiting-repro.md), fixed in #1468: a slow reader is left to read, and a message sent
// while its session is started again says Starting it.

/// Its agent's own log says message `text` is in its queue (Claude Code's `enqueue` line): it has read it from its
/// input, whether or not its turn has started.
fn in_its_log(w: &World, sid: &str, text: &str) {
    let log = w.hub().session_origin(sid).unwrap().transcript_path;
    crate::testing::Transcript::at(&log).entry(serde_json::json!({"type": "queue-operation", "operation": "enqueue", "content": text}));
}

/// Wait 1 as the records have it (07:49:39): the Desk lead, idle, took 12.6 s to read a message that was all in its
/// input, on a Mac busy with a build. Cue looked 10 s on, called it not reading and closed a lead that was working.
#[test]
fn a_session_that_reads_its_input_twelve_seconds_on_is_not_started_again() {
    let w = World::new();
    w.hosted.keep_inbox();
    let sid = idle(&w);
    let launches = w.hosted.launched().len();
    w.send_to(&sid, "#1441 looks stuck");
    w.hosted_says(&sid, HostedEvent::Delivered { text: "#1441 looks stuck".into() });
    w.advance(10_300);
    assert!(w.hosted.closed().is_empty(), "10.3 s on it hasn't read it yet, and Cue closed it: it was 2.3 s from reading it");
    w.advance(2_300);
    in_its_log(&w, &sid, "#1441 looks stuck");
    w.turn_starts(&sid);
    assert_eq!(w.snapshot().state(&sid), "working");
    assert_eq!((w.hosted.launched().len(), handed(&w, &sid, "#1441 looks stuck")), (launches, 1), "the same process, handed it once");
}

/// Wait 2 as the records have it (07:52:26): the lead had the message at once (its log's `enqueue` line, 0.2 s on),
/// then its step before the turn (the prompt hooks) ran 14 s. Its log says it has the message, yet 10 s on Cue starts
/// it again. On the day it was spared only because Cue had started it again 2.5 minutes before (not twice in 5).
#[test]
fn a_session_whose_log_has_the_message_is_not_started_again_while_its_turn_is_slow_to_start() {
    let w = World::new();
    w.hosted.keep_inbox();
    let sid = idle(&w);
    let launches = w.hosted.launched().len();
    w.send_to(&sid, "is #1441 moving?");
    w.hosted_says(&sid, HostedEvent::Delivered { text: "is #1441 moving?".into() });
    w.advance(200);
    in_its_log(&w, &sid, "is #1441 moving?");
    assert_eq!(w.snapshot().last_yours(&sid)["step"], "delivered", "what its line says meanwhile: Delivered · waiting for it to read it");
    w.advance(14_100);
    assert!(w.hosted.closed().is_empty(), "its log has the message and its turn is about to start, and Cue closed it");
    w.turn_starts(&sid);
    assert_eq!(w.snapshot().state(&sid), "working");
    assert_eq!((w.hosted.launched().len(), handed(&w, &sid, "is #1441 moving?")), (launches, 1), "the same process, handed it once");
}

/// Wait 1's other half (07:50:26): a message of yours sent while Cue is starting the session again. Its host has it
/// all in the new process's input at once, so its line says "Delivered · waiting for it to read it" for as long as
/// that process takes to load (48 s that day), when the session isn't up yet.
#[test]
fn a_message_sent_while_its_session_is_started_again_says_starting_not_delivered() {
    let w = World::new();
    w.hosted.keep_inbox();
    let sid = idle(&w);
    let launches = w.hosted.launched().len();
    w.send_to(&sid, "#1441 looks stuck");
    w.hosted_says(&sid, HostedEvent::Delivered { text: "#1441 looks stuck".into() });
    // Idle at two looks, 10 s apart, and never in its log: it isn't reading.
    w.advance(10_300);
    assert!(w.hosted.closed().is_empty(), "one look isn't enough: it may only be slow");
    w.advance(10_000);
    assert_eq!((w.hosted.closed(), w.hosted.launched().len()), (vec![sid.clone()], launches + 1), "Cue is starting it again");
    assert_eq!(w.snapshot().last_yours(&sid)["step"], "starting", "what it hadn't read says Starting it too");
    // 36 s on, the new process still loading: your message.
    w.advance(36_000);
    w.send_to(&sid, "what's the plan for today?");
    w.hosted_says(&sid, HostedEvent::Delivered { text: "what's the plan for today?".into() });
    let last = w.snapshot().last_yours(&sid).clone();
    assert_eq!(last["pending"], true, "{last}");
    assert_eq!(last["step"], "starting", "it isn't up yet, and its line says Delivered · waiting for it to read it: {last}");
    // Up 18 s later, it reads what waited, the oldest first.
    w.advance(18_000);
    w.turn_starts(&sid);
    assert!(!on_its_way(&w, &sid, "#1441 looks stuck"));
}
