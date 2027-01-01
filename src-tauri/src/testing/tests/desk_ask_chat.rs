//! The lead's question answered in chat (#1907, desk/hub/core/chat_answers.rs): once you write to the lead after it
//! asked, its question card closes, your words its answer; a message you wrote before it asked leaves it open, and so
//! does a message to the lead while Cue's own Yes / No card is up.

use super::desk::{ends, holder, new_lead, sent_to};
use super::desk_unstick::you_write;
use crate::testing::World;

/// The lead's open question cards.
fn questions(w: &World, l: &str) -> Vec<String> {
    w.snapshot().cards_of(l).into_iter().filter(|c| c["kind"] == "question").map(|c| c["tool_input"]["questions"][0]["question"].as_str().unwrap_or("").to_string()).collect()
}

/// A Desk with a lead you just wrote to (so its questions are shown to you, not sent back): (project, lead).
fn desk_here(w: &World) -> (String, String) {
    let (_, project) = holder(w);
    let l = new_lead(w, &project);
    you_write(w, &project, &l, "what's open?");
    ends(w, &l, "Nothing yet.");
    (project, l)
}

#[test]
fn writing_to_the_lead_after_it_asked_closes_its_question() {
    let w = World::new();
    let (project, l) = desk_here(&w);
    ends(&w, &l, "ASK: Which header should #12 build? | choices: A / B / C");
    assert_eq!(questions(&w, &l), vec!["Which header should #12 build?"], "asked");
    let id = w.snapshot().cards_of(&l).into_iter().find(|c| c["kind"] == "question").unwrap()["id"].as_str().unwrap().to_string();
    w.advance(5000);
    you_write(&w, &project, &l, "B might be best, but keep the ring");
    assert!(questions(&w, &l).is_empty(), "answered in chat: {:?}", questions(&w, &l));
    assert_eq!(w.snapshot().history(&id)["outcome"], "answered in chat");
    // Your words went as written; Cue sent no answer of its own for the card.
    assert!(!sent_to(&w, &l).iter().any(|t| t.contains("Your ASK")), "no second answer: {:?}", sent_to(&w, &l));
}

#[test]
fn a_message_written_before_the_question_leaves_it_open() {
    let w = World::new();
    let (project, l) = desk_here(&w);
    // The lead is at work; your message waits for its turn to end, which ends on a question.
    w.hosted_says(&l, crate::hosted::HostedEvent::TurnStarted);
    w.settle();
    let before = sent_to(&w, &l).len();
    crate::ipc::desk_send_with(w.hub(), &project, "and the footer?").unwrap();
    w.settle();
    w.advance(5000);
    ends(&w, &l, "ASK: Serif or sans for the footer? | choices: Serif / Sans");
    w.advance(1000);
    w.settle();
    let sent = sent_to(&w, &l);
    let kept = sent.iter().skip(before).find(|t| t.contains("and the footer?")).cloned().expect("your message went at its turn's end");
    w.hosted_says(&l, crate::hosted::HostedEvent::Taken { text: kept });
    w.settle();
    assert_eq!(questions(&w, &l), vec!["Serif or sans for the footer?"], "you hadn't seen it when you wrote");
}

#[test]
fn cues_own_yes_no_card_stays_open_while_you_chat() {
    let w = World::new();
    let (project, l) = desk_here(&w);
    let id = w.hub().desk_ask(&l, &project, "Push main now?", &["Yes".to_string(), "No".to_string()], None, None).unwrap();
    w.hub().write(|st| {
        if let Some(it) = st.items.iter_mut().find(|i| i.id == id) {
            it.tool_input["desk_old"] = serde_json::json!(project.clone());
        }
    });
    w.advance(5000);
    you_write(&w, &project, &l, "how long will it take?");
    assert_eq!(questions(&w, &l), vec!["Push main now?"], "needs its own Yes or No");
}

/// An ASK of bare letters (#2149) goes back to the lead with why: no card, and while you're Away it isn't kept to send
/// back either (nothing for the lead to decide from it).
#[test]
fn a_bare_ask_goes_back_to_the_lead_with_why_away_or_not() {
    let w = World::new();
    let (project, l) = desk_here(&w);
    ends(&w, &l, "ASK: Which one? | choices: A / B / C");
    assert!(questions(&w, &l).is_empty(), "no card");
    let last = sent_to(&w, &l).last().cloned().unwrap_or_default();
    assert!(last.contains("Refused: ASK: Which one?") && last.contains("ASK: #<id>"), "{last}");
    w.hub().desk_away_set(&project, &serde_json::json!({ "on": true })).unwrap();
    w.advance(1000);
    ends(&w, &l, "ASK: Which footer? | choices: B / C");
    let last = sent_to(&w, &l).last().cloned().unwrap_or_default();
    // Not kept to send back as an away ASK ("The owner is away: Cue didn't show them …", away.rs).
    assert!(last.contains("Refused: ASK: Which footer?") && !last.contains("The owner is away"), "{last}");
    assert!(questions(&w, &l).is_empty());
    assert!(w.hub().read(|st| st.desk.run.away_asked.get(&l).is_none_or(|v| v.is_empty())), "nothing kept for the lead to decide");
}
