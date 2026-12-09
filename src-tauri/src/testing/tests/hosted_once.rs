//! A message sent once shows once, reaches the session once, and is read once (#1535): its turn starting and Claude
//! echoing it back are the same message, never a second one, in the chat, to the session or in the send log.

use super::hosted::started;
use crate::hosted::HostedEvent;
use crate::testing::World;

#[test]
fn one_message_is_stored_handed_over_and_read_once() {
    let w = World::new();
    let sid = started(&w, "");
    let words = "A lot of times you said you were checking and then went silent.";
    w.send_to(&sid, words);
    w.turn_starts(&sid);
    w.hosted_says(&sid, HostedEvent::Taken { text: words.into() });
    let handed = w.hosted.sent().into_iter().filter(|(s, t)| *s == sid && t == words).count();
    assert_eq!(handed, 1, "handed to the session once: {:?}", w.hosted.sent());
    let s = w.snapshot();
    let shown = s.thread(&sid).into_iter().filter(|(r, t)| r == "you" && t == words).count();
    assert_eq!(shown, 1, "one bubble in the chat: {:?}", s.thread(&sid));
    assert_eq!(crate::send_timing::reads(&sid), 1, "read once: the turn's start and the echo are one message");
}
