//! A reply shows once in its chat (#1933). Claude wakes a lead whose background agent (a review) has ended, and the
//! lead may have nothing to add: that turn writes no words and ends with an empty result. Read from its log, "what it
//! wrote since your last prompt" was the reply before, so it was noted a second time, after the message Cue had sent it
//! meanwhile (its review ask), where the chat's folding of a repeat doesn't reach.

use super::hosted::{running, turn_ends};
use crate::hosted::HostedEvent;
use crate::testing::{Transcript, World};

fn replies(w: &World, sid: &str) -> Vec<String> {
    w.snapshot().thread(sid).into_iter().filter(|(r, _)| r == "agent").map(|(_, t)| t).collect()
}

#[test]
fn a_turn_that_writes_nothing_after_cues_message_adds_no_second_copy_of_the_reply() {
    let w = World::new();
    let sid = running(&w, "review the crew's work");
    let review = "Review of lead-crew:\n1. hub/team.rs:40 — should-fix — the list is cut at 8.\nRecommendation: fix first";
    Transcript::at(w.hub().session_origin(&sid).unwrap().transcript_path).assistant(review);
    w.hosted_says(&sid, HostedEvent::Said { text: review.into(), agent: None });
    turn_ends(&w, &sid, review);
    // Cue's own message to it, in its chat, as its review ask is.
    w.hub().write(|st| st.sessions.note(&sid, "you", "Send your teammate lead-crew its review's findings with SendMessage.", 50));
    // Woken for its background agent's end, it writes nothing.
    w.hosted_says(&sid, HostedEvent::TurnStarted);
    turn_ends(&w, &sid, "");
    assert_eq!(replies(&w, &sid), vec![review.to_string()], "the review once: {:?}", w.snapshot().thread(&sid));
}

#[test]
fn a_turn_that_writes_and_ends_on_a_step_still_shows_what_it_wrote() {
    let w = World::new();
    let sid = running(&w, "check both");
    Transcript::at(w.hub().session_origin(&sid).unwrap().transcript_path).assistant("Checked both: all fine.");
    w.hosted_says(&sid, HostedEvent::Said { text: "Checked both: all fine.".into(), agent: None });
    // Its last message a step with no words: Claude's result is empty, but the turn did write.
    turn_ends(&w, &sid, "");
    assert_eq!(replies(&w, &sid), vec!["Checked both: all fine.".to_string()]);
}
