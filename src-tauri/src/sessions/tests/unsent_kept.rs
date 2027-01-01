//! A message of yours that didn't go keeps saying so, however much is said after it (#2196): the chat keeps only its
//! last few entries, and that trim never takes one still marked. It goes once it went in, was sent again or cancelled.

use super::*;

/// What a restart of Cue keeps of session `sid`: its saved record, read back.
fn restarted(s: &Sessions, sid: &str) -> Session {
    serde_json::from_str(&serde_json::to_string(&s.0[sid]).unwrap()).unwrap()
}

fn marked(s: &Session, text: &str) -> bool {
    s.thread.iter().any(|e| e.role == "you" && e.text == text && e.unsent)
}

/// Back and forth after it: `n` more entries, yours and its replies.
fn talk(s: &mut Sessions, n: usize, keep: usize) {
    for k in 0..n {
        s.note_yours("a", &format!("next {k}"), &[], keep);
        s.note("a", "agent", &format!("reply {k}"), keep);
    }
}

#[test]
fn a_message_that_didnt_go_keeps_saying_so_however_much_comes_after_it() {
    let mut s = Sessions::default();
    named(&mut s, "a", "claude", "");
    s.note_yours("a", "run the tests", &[], 5);
    s.mark_unsent("a", "run the tests", "the session's machine was away");
    talk(&mut s, 8, 5);
    assert!(marked(&s.0["a"], "run the tests"), "still marked, with Send again, after 16 more entries");
    assert_eq!(s.0["a"].thread.iter().filter(|e| !e.unsent).count(), 5, "the rest of the chat is trimmed as before");
    let back = restarted(&s, "a");
    assert!(marked(&back, "run the tests"), "and after Cue restarts");
    s.0.insert("a".into(), back);
    assert!(s.got_message("a", "run the tests", "its prompt hook"), "it went in after all");
    assert!(!marked(&s.0["a"], "run the tests"));
    talk(&mut s, 3, 5);
    assert!(!s.0["a"].thread.iter().any(|e| e.text == "run the tests"), "gone in, it's trimmed like any other");
}

#[test]
fn sent_again_the_copy_that_didnt_go_gives_way_to_the_new_one() {
    let mut s = Sessions::default();
    named(&mut s, "a", "claude", "");
    s.note_yours("a", "run the tests", &[], 5);
    s.mark_unsent("a", "run the tests", "still in its box");
    talk(&mut s, 4, 5);
    s.note_yours("a", "run the tests", &[], 5);
    let copies: Vec<_> = s.0["a"].thread.iter().filter(|e| e.text == "run the tests").collect();
    assert_eq!(copies.len(), 1, "one copy, the one sent again");
    assert!(!copies[0].unsent);
    talk(&mut s, 3, 5);
    assert!(!s.0["a"].thread.iter().any(|e| e.text == "run the tests"), "nothing left marked to keep");
}

#[test]
fn cancelled_a_message_that_didnt_go_leaves_the_chat() {
    let mut s = Sessions::default();
    named(&mut s, "a", "claude", "");
    s.note_yours("a", "run the tests", &[], 5);
    s.mark_unsent("a", "run the tests", "still in its box");
    talk(&mut s, 4, 5);
    assert!(s.take_unsent("a", "run the tests", "").is_some());
    assert!(!s.0["a"].thread.iter().any(|e| e.text == "run the tests"));
}
