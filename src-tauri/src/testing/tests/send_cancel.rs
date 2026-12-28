//! Cancel on a message of yours still on its way (#1790): stopped wherever it is, it leaves the chat, and its words and
//! pictures come back for the box. A send whose delivery never answers was held for the connection to its machine for
//! good; one waiting its turn behind a stuck one; one handed over that the agent never reads. One the session has
//! already says so and stays in the chat (#2040): hidden, it was read all the same, and sent again it went twice.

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

/// Cancel on your message with these words, as its button does (its id with it, when it has one): its words back.
fn cancel(w: &World, sid: &str, text: &str) -> Result<String, String> {
    let id = w.snapshot().session(sid)["thread"].as_array().unwrap().iter().rev().find(|e| e["role"] == "you" && e["text"] == text).and_then(|e| e["msg_id"].as_str().map(str::to_string)).unwrap_or_default();
    w.hub().cancel_send(sid, text, &id).map(|b| b.text)
}

/// Claude Code answers a cancel request with `said`.
fn claude_says(w: &World, said: Result<bool, &str>) {
    w.hosted.answers_control("cancel_async_message", said.map(|yes| serde_json::json!({ "cancelled": yes })).map_err(str::to_string));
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
    assert_eq!(cancel(&w, &sid, "are you there"), Ok("are you there".into()));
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
    assert_eq!(cancel(&w, &sid, "two"), Ok("two".into()));
    release.store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(first.join().unwrap().is_ok());
    assert_eq!(second.join().unwrap(), Err(crate::hub::CANCELLED.to_string()));
    assert_eq!(sent(&w, &sid, "two"), 0, "never handed over: {:?}", w.hosted.sent());
    assert_eq!(yours(&w, &sid, "two"), 0, "nor in the chat, as not sent or otherwise");
    assert_eq!(sent(&w, &sid, "one"), 1, "the one before goes as ever");
}

/// Handed over, all in its input, and never read, its Claude Code answering nothing: Cancel says Cue is still checking,
/// and Cue never starts it again for it nor hands it over again. It ends up saying it didn't go, its words kept.
#[test]
fn a_message_the_agent_never_reads_stops_being_waited_for_on_cancel() {
    let w = World::new();
    w.hosted.keep_inbox();
    let sid = idle(&w);
    let launches = w.hosted.launched().len();
    w.send_to(&sid, "hello?");
    w.hosted_says(&sid, HostedEvent::Delivered { text: "hello?".into() });
    assert_eq!(w.snapshot().last_yours(&sid)["step"], "delivered");
    claude_says(&w, Err("no answer in 20 s"));
    let said = cancel(&w, &sid, "hello?").unwrap_err();
    assert!(!said.starts_with("too late") && said.contains("keeps checking"), "{said}");
    assert_eq!(yours(&w, &sid, "hello?"), 1, "still in the chat: it may be read yet");
    w.advance(10 * 60 * 1000);
    assert_eq!(w.hosted.launched().len(), launches, "not started again for it");
    assert_eq!(sent(&w, &sid, "hello?"), 1, "handed over once, never again");
    let e = w.snapshot().last_yours(&sid);
    assert_eq!((e["pending"] == true, e["unsent"] == true), (false, true), "it says it didn't go: {e}");
    // Read after all: it's shown as read.
    w.hosted_says(&sid, HostedEvent::Taken { text: "hello?".into() });
    assert_ne!(w.snapshot().last_yours(&sid)["unsent"], true);
}

/// Delivered, and Claude Code has it already: Cancel says so, and the message stays in the chat, so its words aren't back
/// in the box to be sent a second time.
#[test]
fn cancel_on_a_message_the_session_already_has_says_so_and_leaves_it_there() {
    let w = World::new();
    w.hosted.keep_inbox();
    let sid = idle(&w);
    w.send_to(&sid, "hello?");
    w.hosted_says(&sid, HostedEvent::Delivered { text: "hello?".into() });
    claude_says(&w, Ok(false));
    assert!(cancel(&w, &sid, "hello?").unwrap_err().starts_with("too late"));
    assert_eq!((yours(&w, &sid, "hello?"), w.snapshot().last_yours(&sid)["pending"] == true), (1, true), "there, on its way");
    super::hosted::takes(&w, &sid, "hello?");
    assert!(cancel(&w, &sid, "hello?").unwrap_err().starts_with("too late"), "read now: too late too");
    assert_eq!(yours(&w, &sid, "hello?"), 1);
}

/// Delivered, not read, and Claude Code drops it: it's gone from the chat and from its host, and its words and picture
/// come back.
#[test]
fn cancel_on_a_delivered_message_claude_code_drops_gives_back_its_words_and_pictures() {
    let w = World::new();
    w.hosted.keep_inbox();
    let sid = idle(&w);
    let png = crate::model::Upload { name: "shot.png".into(), mime: "image/png".into(), data: format!("data:image/png;base64,{}", base64::Engine::encode(&base64::engine::general_purpose::STANDARD, b"a png")) };
    // Once with words, once a picture alone (found by its id: it has no words to go by).
    for text in ["look at this", ""] {
        w.hub().send_to_session(&sid, text, &[png.clone()], false).unwrap();
        let id = w.snapshot().last_yours(&sid)["msg_id"].as_str().unwrap().to_string();
        claude_says(&w, Ok(true));
        let back = w.hub().cancel_send(&sid, text, &id).unwrap();
        assert_eq!((back.text.as_str(), back.images.len()), (text, 1), "{back:?}");
        assert_eq!(yours(&w, &sid, text), 0);
    }
    w.hosted.close_quietly(&sid);
    w.send_to(&sid, "next");
    assert_eq!(w.hosted.handed_at_start(&sid), Vec::<String>::new(), "nothing of them left at its host");
}

/// One in a terminal, typed already: Cue can't take it back out, so it says so and the message stays.
#[test]
fn cancel_on_a_message_with_no_id_says_the_session_has_it() {
    let w = World::new();
    let sid = idle(&w);
    w.send_to(&sid, "hello?");
    w.hub().write(|st| {
        let id = st.sessions.all_pending(&sid).len();
        assert_eq!(id, 1);
        let e = st.sessions.thread(&sid).last().unwrap().msg_id.clone();
        st.sessions.unmark_id(&sid, &e);
    });
    assert!(cancel(&w, &sid, "hello?").unwrap_err().starts_with("too late"));
    assert_eq!(yours(&w, &sid, "hello?"), 1);
}

/// Cue starts it again with your message unread (Send again here; Restart session and one that stopped reading its
/// input go the same way): the new process gets it under an id of its own, its picture with it, so Cancel drops it
/// there and at its host and gives back its words and picture. Never handed over again after; with a host from before
/// it could drop one by its id too (`old`) (#2053).
fn restarted_with_it_unread_cancel_takes_it_back(old: bool) {
    let w = World::new();
    w.hosted.keep_inbox();
    if old {
        w.hosted.old_host();
    }
    let sid = idle(&w);
    let png = crate::model::Upload { name: "shot.png".into(), mime: "image/png".into(), data: format!("data:image/png;base64,{}", base64::Engine::encode(&base64::engine::general_purpose::STANDARD, b"a png")) };
    w.hub().send_to_session(&sid, "look at this", &[png], false).unwrap();
    let before = w.snapshot().last_yours(&sid)["msg_id"].as_str().unwrap_or_default().to_string();
    w.hub().send_slow_again(&sid).unwrap();
    let id = w.snapshot().last_yours(&sid)["msg_id"].as_str().unwrap_or_default().to_string();
    let (to, line, marked) = w.hosted.marked().pop().unwrap();
    assert_eq!((to.as_str(), marked.as_str()), (sid.as_str(), id.as_str()), "handed to the new process under the id its bubble has: {line}");
    assert!(line.starts_with("look at this ") && line.ends_with(".png"), "its picture with it: {line}");
    assert!(!id.is_empty() && id != before, "a new id: its host skips one it has written");
    claude_says(&w, Ok(true));
    let back = w.hub().cancel_send(&sid, "look at this", &id).expect("taken back");
    assert_eq!((back.text.as_str(), back.images.len()), ("look at this", 1), "{back:?}");
    assert_eq!(yours(&w, &sid, "look at this"), 0, "out of the chat");
    let handed = w.hosted.handed_at_start(&sid).len();
    w.hosted.exits(&sid);
    w.hosted_says(&sid, HostedEvent::Exited { code: Some(1), during_turn: false, last_words: String::new() });
    w.settle();
    w.send_to(&sid, "next");
    assert!(w.hosted.handed_at_start(&sid)[handed..].iter().all(|t| !t.starts_with("look at this")), "never handed over again: {:?}", w.hosted.handed_at_start(&sid));
    assert_eq!(w.hosted.sent().iter().filter(|(_, t)| t.starts_with("look at this")).count(), 2, "once to each process: {:?}", w.hosted.sent());
}

#[test]
fn cancel_on_a_message_a_restarted_session_hasnt_read_takes_it_back() {
    restarted_with_it_unread_cancel_takes_it_back(false);
}

#[test]
fn cancel_on_a_message_a_restarted_session_hasnt_read_takes_it_back_with_an_older_host() {
    restarted_with_it_unread_cancel_takes_it_back(true);
}
