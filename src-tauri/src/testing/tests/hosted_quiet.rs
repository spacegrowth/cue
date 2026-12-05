//! Cue's own messages never crowd out yours (#1344): a notice to a resting hosted session doesn't start it and goes
//! after the next message that reaches it; Cue's work for it (a route) still starts it; only a few resting sessions
//! start at once, the rest saying they wait to start.

use super::hosted::{running, turn_ends};
use crate::hosted::{HostedEvent, Start};
use crate::sessions::Kind;
use crate::testing::World;

/// A hosted session whose Claude ended with its turn: resting, a message to it starts it again.
fn resting(w: &World, first: &str) -> String {
    let sid = running(w, first);
    turn_ends(w, &sid, "Done.");
    w.hosted.exits(&sid);
    w.hosted_says(&sid, HostedEvent::Exited { code: Some(0), during_turn: false, last_words: String::new() });
    assert_eq!(w.hub().session_origin(&sid).unwrap().agent_pid, None, "resting");
    sid
}

fn launches(w: &World, sid: &str) -> usize {
    w.hosted.launched().iter().filter(|l| l.start == Start::Resume(sid.to_string())).count()
}

fn sent_to(w: &World, sid: &str) -> Vec<String> {
    w.hosted.sent().into_iter().filter(|(s, _)| s == sid).map(|(_, t)| t).collect()
}

#[test]
fn a_notice_to_a_resting_session_waits_for_its_next_message_and_goes_after_it() {
    let w = World::new();
    let sid = resting(&w, "go");
    let before = sent_to(&w, &sid).len();
    let told = w.hub().tell(&sid, "The setting changed. No reply needed.", Kind::Notice).unwrap();
    assert!(told.contains("next starts"), "{told}");
    assert_eq!(launches(&w, &sid), 0, "not started for a notice");
    assert_eq!(sent_to(&w, &sid).len(), before, "nothing handed over");
    w.send_to(&sid, "and the docs?");
    assert_eq!(launches(&w, &sid), 1, "your message starts it");
    assert_eq!(sent_to(&w, &sid)[before..], ["and the docs?".to_string(), "The setting changed. No reply needed.".to_string()], "yours first, then the notice");
    // The notice shows as Cue's, not yours.
    let last = w.snapshot().last_yours(&sid);
    assert_eq!((last["text"].as_str(), last["cue"].as_bool()), (Some("The setting changed. No reply needed."), Some(true)), "{last}");
}

#[test]
fn work_for_a_resting_session_still_starts_it() {
    let w = World::new();
    let sid = resting(&w, "go");
    w.hub().tell(&sid, "Desk item #4 is open again: fix the test, then say DONE: #4.", Kind::Route).unwrap();
    assert_eq!(launches(&w, &sid), 1, "a route is work: started for it");
}

#[test]
fn a_notice_to_a_running_session_goes_at_once() {
    let w = World::new();
    let sid = running(&w, "go");
    turn_ends(&w, &sid, "Done.");
    w.hub().tell(&sid, "FYI", Kind::Notice).unwrap();
    assert_eq!(sent_to(&w, &sid).last().map(String::as_str), Some("FYI"));
}

#[test]
fn only_a_few_resting_sessions_start_at_once_the_rest_wait_their_turn() {
    let w = World::new();
    let most = crate::hub::quiet::MOST_STARTS;
    let sids: Vec<String> = (0..=most).map(|n| resting(&w, &format!("go {n}"))).collect();
    // The first few start for their messages and haven't read them yet.
    for sid in &sids[..most] {
        w.send_to(sid, "next");
        assert_eq!(launches(&w, sid), 1);
    }
    let last = sids[most].clone();
    let to = last.clone();
    let send = w.client().spawn(move |c| c.hub.send_to_session(&to, "next", &[], false));
    crate::testing::ssh::until("the last waits to start", || w.snapshot().last_yours(&last)["step"] == "waiting");
    assert_eq!(launches(&w, &last), 0, "not started while the others start");
    // One reads its message: its place goes to the one waiting.
    w.hosted_says(&sids[0], HostedEvent::Taken { text: "next".into() });
    assert!(send.join().unwrap().is_ok());
    assert_eq!(launches(&w, &last), 1, "started once a place was free");
    assert_ne!(w.snapshot().last_yours(&last)["step"], "waiting", "no longer waiting");
    assert_eq!(sent_to(&w, &last).last().map(String::as_str), Some("next"));
}
