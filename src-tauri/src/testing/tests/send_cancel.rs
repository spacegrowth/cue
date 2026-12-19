//! Cancel on a message of yours still on its way (#1790): Cue stops trying wherever it is, and it leaves the chat
//! (the window puts its words back in the box). A send whose delivery never answers was held for the connection to its
//! machine for good; one waiting its turn behind a stuck one; one handed over that the agent never reads.

use super::hosted::{running, turn_ends};
use crate::hosted::HostedEvent;
use crate::testing::World;

/// A hosted session at rest after a turn, its agent still running.
fn idle(w: &World) -> String {
    let sid = running(w, "go");
    turn_ends(w, &sid, "Done.");
    sid
}

/// Your messages with these words in its chat.
fn yours(w: &World, sid: &str, text: &str) -> usize {
    w.snapshot().thread(sid).into_iter().filter(|(r, t)| r == "you" && t == text).count()
}

fn sent(w: &World, sid: &str, text: &str) -> usize {
    w.hosted.sent().into_iter().filter(|(s, t)| s == sid && t == text).count()
}

/// Its delivery never answered, so it's held for the connection, and would wait however long that takes: Cancel takes
/// it out of what's held and out of the chat, and once the connection is back nothing is sent.
#[test]
fn a_send_whose_delivery_never_answers_stops_on_cancel_and_is_never_sent() {
    let w = World::new();
    w.hosted.keep_inbox();
    let sid = idle(&w);
    w.hosted.connection_down(true);
    w.send_to(&sid, "are you there");
    assert_eq!(w.snapshot().last_yours(&sid)["step"], "connection");
    w.advance(5 * 60 * 1000);
    assert_eq!(w.snapshot().last_yours(&sid)["pending"], true, "still trying after five minutes");
    assert_eq!(w.hub().cancel_send(&sid, "are you there"), Ok("cancelled: it won't be sent".into()));
    assert_eq!(yours(&w, &sid, "are you there"), 0, "out of the chat: {:?}", w.snapshot().thread(&sid));
    w.hosted.connection_down(false);
    w.advance(10 * 60 * 1000);
    assert_eq!(sent(&w, &sid, "are you there"), 0, "never sent: {:?}", w.hosted.sent());
    assert_eq!(yours(&w, &sid, "are you there"), 0, "and never back");
}

/// One waiting its turn behind a send that hangs: cancelled, it never goes, and says nothing went wrong.
#[test]
fn a_message_waiting_behind_a_stuck_send_never_goes_once_cancelled() {
    let w = World::new();
    let sid = idle(&w);
    let release = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    w.hosted.hang_next_send(release.clone());
    let to = sid.clone();
    let first = w.client().spawn(move |c| c.hub.send_to_session(&to, "one", &[], false));
    w.hosted.wait_hung();
    let to = sid.clone();
    let second = w.client().spawn(move |c| c.hub.send_to_session(&to, "two", &[], false));
    w.hub().until_waiting_to_type(&sid, 1);
    assert!(w.hub().cancel_send(&sid, "two").is_ok());
    release.store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(first.join().unwrap().is_ok());
    assert_eq!(second.join().unwrap(), Err(crate::hub::CANCELLED.to_string()));
    assert_eq!(sent(&w, &sid, "two"), 0, "never handed over: {:?}", w.hosted.sent());
    assert_eq!(yours(&w, &sid, "two"), 0, "nor in the chat, as not sent or otherwise");
    assert_eq!(sent(&w, &sid, "one"), 1, "the one before goes as ever");
}

/// Handed over, all in its input, and never read: Cancel ends the wait, so Cue never starts it again for it nor hands it
/// over again. Read after all, it shows as yours then.
#[test]
fn a_message_the_agent_never_reads_stops_being_waited_for_on_cancel() {
    let w = World::new();
    w.hosted.keep_inbox();
    let sid = idle(&w);
    let launches = w.hosted.launched().len();
    w.send_to(&sid, "hello?");
    w.hosted_says(&sid, HostedEvent::Delivered { text: "hello?".into() });
    assert_eq!(w.snapshot().last_yours(&sid)["step"], "delivered");
    assert_eq!(w.hub().cancel_send(&sid, "hello?"), Ok("cancelled: Cue stopped watching for it".into()));
    assert_eq!(yours(&w, &sid, "hello?"), 0);
    w.advance(10 * 60 * 1000);
    assert_eq!(w.hosted.launched().len(), launches, "not started again for it");
    assert_eq!(sent(&w, &sid, "hello?"), 1, "handed over once, never again");
    // Nothing left to cancel says so, and changes nothing.
    assert_eq!(w.hub().cancel_send(&sid, "hello?"), Ok("nothing was on its way".into()));
}
