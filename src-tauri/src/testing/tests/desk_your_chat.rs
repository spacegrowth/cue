//! Your chat with the Desk lead is yours (#1624, docs/reviews/desk-lead-chat-plan.md step 1): Cue's answers that only
//! say a step went ahead (Queued, Started, No question waits) don't carry your request on, so the lead's echo of them
//! is Activity's; a question the lead asks a session while answering you comes back to your chat with that session's
//! answer; and you're not taken as away while you wrote the lead in the last few minutes.

use super::desk::{ends, holder, new_lead, sent_to};
use super::desk_unstick::you_write;
use crate::testing::World;
use serde_json::{json, Value};

/// Session `sid`'s turn ends saying `text`: who that reply answers.
fn says(w: &World, sid: &str, text: &str) -> Value {
    ends(w, sid, text);
    let s = w.snapshot();
    let thread = s.session(sid)["thread"].as_array().cloned().unwrap_or_default();
    thread.iter().rev().find(|e| e["role"] == "agent" && e["text"] == text).map(|e| e["answers"].clone()).unwrap_or_else(|| panic!("no reply {text}: {thread:?}"))
}

/// Cue's last message to `sid`, which holds `has`, is taken as its next turn starts.
fn takes(w: &World, sid: &str, has: &str) {
    let told = sent_to(w, sid).last().cloned().unwrap_or_default();
    assert!(told.contains(has), "Cue sent: {told}");
    w.advance(1000);
    w.hosted_says(sid, crate::hosted::HostedEvent::Taken { text: told });
    w.settle();
}

/// A Desk with a lead and one item: (project, lead, item id).
fn desk_with(w: &World) -> (String, String, String) {
    let (_, project) = holder(w);
    let l = new_lead(w, &project);
    let id = w.hub().desk_add(&project, "feature", "Wider footer", "it's there", None).unwrap().id;
    w.advance(1000);
    w.settle();
    (project, l, id)
}

#[test]
fn the_leads_echo_of_a_step_that_went_ahead_is_activitys() {
    let w = World::new();
    let (project, l, id) = desk_with(&w);
    you_write(&w, &project, &l, &format!("Pass #{id} on"));
    assert_eq!(says(&w, &l, &format!("Done.\nPASS: #{id}")), json!("you"));
    takes(&w, &l, &format!("No question from #{id} waits on you"));
    assert_eq!(says(&w, &l, &format!("#{id} had no question waiting.")), json!("cue"), "Activity's, not your chat's");
}

#[test]
fn a_sessions_answer_to_what_the_lead_asked_it_for_you_comes_back_to_your_chat() {
    let w = World::new();
    let (_, project, id, h) = super::desk_asked::to_check(&w);
    let l = super::desk::desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    you_write(&w, &project, &l, &format!("Did #{id} change both files?"));
    assert_eq!(says(&w, &l, &format!("Let me ask.\nNOTE: #{id} | did you change both files?")), json!("you"));
    assert!(sent_to(&w, &h).iter().any(|t| t.contains("did you change both files?")), "the holder got the note");
    ends(&w, &h, &format!("TO LEAD: #{id} | yes, a.txt and b.txt"));
    takes(&w, &l, "yes, a.txt and b.txt");
    assert_eq!(says(&w, &l, "Yes: both files changed."), json!("you"), "the answer is in your chat");
    // Once: the holder's next words on it, with nothing asked for you, are Cue's again.
    ends(&w, &h, &format!("TO LEAD: #{id} | also, the tests pass"));
    takes(&w, &l, "also, the tests pass");
    assert_eq!(says(&w, &l, "Noted the tests."), json!("cue"));
}

#[test]
fn a_question_the_lead_asks_a_session_on_its_own_is_answered_in_activity() {
    let w = World::new();
    let (_, project, id, h) = super::desk_asked::to_check(&w);
    let l = super::desk::desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    ends(&w, &l, &format!("NOTE: #{id} | did you change both files?"));
    ends(&w, &h, &format!("TO LEAD: #{id} | yes, a.txt and b.txt"));
    takes(&w, &l, "yes, a.txt and b.txt");
    assert_eq!(says(&w, &l, "Good."), json!("cue"));
}

#[test]
fn you_are_not_away_while_you_wrote_the_lead_a_few_minutes_ago() {
    let w = World::new();
    let (project, l, _) = desk_with(&w);
    w.hub().desk_away_set(&project, &json!({ "on": true, "budget": null, "rules": {} })).unwrap();
    w.settle();
    you_write(&w, &project, &l, "How's the footer going?");
    assert_eq!(says(&w, &l, "Not started yet."), json!("you"));
    let notice = |w: &World, title: &str| {
        w.hub().desk_add(&project, "feature", title, "it's there", None).unwrap();
        w.advance(1000);
        w.settle();
        let told = sent_to(w, &l).last().cloned().unwrap_or_default();
        w.hosted_says(&l, crate::hosted::HostedEvent::Taken { text: told });
        w.settle();
    };
    // Two minutes later, on a notice: you're plainly at the chat, so its question is a card for you.
    w.advance(120_000);
    notice(&w, "Dark sidebar");
    ends(&w, &l, "ASK: Serif or sans for the footer? | choices: Serif / Sans");
    let cards = |w: &World| w.snapshot().cards_of(&l).into_iter().filter(|c| c["kind"] == "question").count();
    assert_eq!(cards(&w), 1, "shown to you");
    assert!(!sent_to(&w, &l).iter().any(|t| t.contains("Cue didn't show them this ASK")), "not sent back");
    // You answer it; long after that, you're away again, so a new question goes back to the lead.
    let card = w.snapshot().cards_of(&l).into_iter().find(|c| c["kind"] == "question").cloned().unwrap();
    w.answer(card["id"].as_str().unwrap(), json!({ "behavior": "allow", "answers": { "Serif or sans for the footer?": "Sans" } }));
    w.settle();
    takes(&w, &l, "The answer: Sans");
    ends(&w, &l, "Sans it is.");
    w.advance(10 * 60_000);
    notice(&w, "Bigger logo");
    ends(&w, &l, "ASK: Round or square logo? | choices: Round / Square");
    assert!(sent_to(&w, &l).iter().any(|t| t.contains("Cue didn't show them this ASK")), "sent back: {:?}", sent_to(&w, &l));
}
