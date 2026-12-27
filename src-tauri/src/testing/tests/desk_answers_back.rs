//! What you asked the Desk lead comes back to your chat when it asks an item's holder or another Desk (#2027, on
//! #1624's NOTE that carries your question back): the holder's answer a second time, with no item number, only in its
//! own chat, as DONE, as a question, or no answer as it stops; a ROUTE back or to a new session; a holder on another
//! machine; another Desk's lead; the lead at work, compacting or asking as the answer comes; your other words in
//! between; Cue restarted; an answer after more than three hours.

use super::desk::{desk, ends, sent_to};
use super::desk_answers_crew::{says, stamp_of, takes, takes_new, yours};
use super::desk_unstick::you_write;
use crate::hosted::HostedEvent;
use crate::testing::World;
use serde_json::json;

/// An item at work with its holder and the Desk's lead: (project, lead, item, holder).
fn at_work(w: &World) -> (String, String, String, String) {
    let (_, project, id, h) = super::desk_commit::routed_with(w, |_, _, _| {}, |_, _, _| {});
    let l = desk(w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    (project, l, id, h)
}

/// You ask lead `l` `q`, and it NOTEs item `id`'s holder `h`, which takes it.
fn notes(w: &World, project: &str, l: &str, id: &str, h: &str, q: &str) {
    you_write(w, project, l, q);
    assert_eq!(says(w, l, &format!("Let me ask.\nNOTE: #{id} | {q}")), json!("you"));
    takes(w, h, q);
}

#[test]
fn a_holder_asked_a_second_time_answers_each_to_your_chat() {
    let w = World::new();
    let (project, l, id, h) = at_work(&w);
    notes(&w, &project, &l, &id, &h, "Did you change both files?");
    ends(&w, &h, &format!("TO LEAD: #{id} | yes, a.txt and b.txt"));
    takes(&w, &l, "yes, a.txt and b.txt");
    assert_eq!(says(&w, &l, "Yes: both files."), json!("you"));
    notes(&w, &project, &l, &id, &h, "Do the tests pass?");
    ends(&w, &h, &format!("TO LEAD: #{id} | they pass"));
    takes(&w, &l, "they pass");
    assert_eq!(says(&w, &l, "They pass."), json!("you"));
}

#[test]
fn a_holders_answer_with_no_item_number_comes_back_to_your_chat() {
    let w = World::new();
    let (project, l, id, h) = at_work(&w);
    notes(&w, &project, &l, &id, &h, "Did you change both files?");
    ends(&w, &h, "TO LEAD: yes, a.txt and b.txt");
    takes(&w, &l, "yes, a.txt and b.txt");
    assert_eq!(says(&w, &l, "Yes: both files."), json!("you"));
}

#[test]
fn a_holders_answer_only_in_its_own_chat_reaches_the_lead_and_your_chat() {
    let w = World::new();
    let (project, l, id, h) = at_work(&w);
    notes(&w, &project, &l, &id, &h, "Did you change both files?");
    ends(&w, &h, "Yes, I changed a.txt and b.txt.");
    takes(&w, &l, "Yes, I changed a.txt and b.txt.");
    assert_eq!(says(&w, &l, "Yes: both files."), json!("you"));
}

#[test]
fn a_holder_that_answers_with_done_reaches_your_chat() {
    let w = World::new();
    let (project, l, id, h) = at_work(&w);
    notes(&w, &project, &l, &id, &h, "Is it finished?");
    let from = sent_to(&w, &l).len();
    ends(&w, &h, &format!("Finished.\nDONE: #{id}"));
    takes_new(&w, &l, from, &format!("#{id}"));
    assert_eq!(says(&w, &l, "It's finished and ready for you to check."), json!("you"));
}

#[test]
fn a_holder_that_asks_back_reaches_your_chat() {
    let w = World::new();
    let (project, l, id, h) = at_work(&w);
    notes(&w, &project, &l, &id, &h, "Can you make the footer blue too?");
    ends(&w, &h, &format!("TO LEAD: #{id} | which blue: the logo's or the links'?"));
    takes(&w, &l, "which blue");
    assert_eq!(says(&w, &l, "It asks which blue: the logo's or the links'?"), json!("you"));
}

#[test]
fn a_holder_that_stops_without_answering_says_so_in_your_chat() {
    let w = World::new();
    let (project, l, id, h) = at_work(&w);
    notes(&w, &project, &l, &id, &h, "Did you change both files?");
    let from = sent_to(&w, &l).len();
    w.hosted_says(&h, HostedEvent::Exited { code: Some(1), during_turn: true, last_words: String::new() });
    w.settle();
    takes_new(&w, &l, from, &format!("#{id}"));
    assert_eq!(says(&w, &l, "Its session stopped before it answered."), json!("you"));
}

#[test]
fn a_route_back_to_its_holder_made_for_you_answers_in_your_chat() {
    let w = World::new();
    let (_, project, id, h) = super::desk_asked::to_check(&w);
    let l = desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    let from = sent_to(&w, &h).len();
    you_write(&w, &project, &l, &format!("Send #{id} back: make the footer blue too, and tell me which files"));
    assert_eq!(says(&w, &l, &format!("Sending it back.\nROUTE: #{id} -> cue-teams | why: you asked for the footer too")), json!("you"));
    takes_new(&w, &h, from, &format!("#{id}"));
    ends(&w, &h, &format!("TO LEAD: #{id} | footer.css and header.css"));
    takes(&w, &l, "footer.css and header.css");
    assert_eq!(says(&w, &l, "It changed footer.css and header.css."), json!("you"));
}

#[test]
fn a_route_to_a_new_session_made_for_you_answers_in_your_chat() {
    let w = World::new();
    let (project, l, _, _) = at_work(&w);
    you_write(&w, &project, &l, "Have a fresh session find what makes the footer jump, and tell me");
    assert_eq!(says(&w, &l, "Starting one.\nITEM: bug | Footer jumps | done when: we know why\nROUTE: #new -> new | why: a fresh look"), json!("you"));
    w.advance(1000);
    w.settle();
    let it = desk(&w, &project)["items"].as_array().unwrap().iter().find(|i| i["title"] == "Footer jumps").cloned().unwrap();
    let (id, n) = (it["id"].as_str().unwrap().to_string(), it["holder"]["sid"].as_str().unwrap_or_else(|| panic!("no holder: {it}")).to_string());
    takes(&w, &n, &format!("#{id}"));
    ends(&w, &n, &format!("TO LEAD: #{id} | a font that loads late"));
    takes(&w, &l, "a font that loads late");
    assert_eq!(says(&w, &l, "A font that loads late makes it jump."), json!("you"));
}

#[test]
fn a_holder_on_another_machine_answers_to_your_chat() {
    let w = World::new();
    let ((_, _, _, project, id, h), _ssh) = super::desk_remote::routed_there(&w);
    let l = desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    notes(&w, &project, &l, &id, &h, "Did you change both files?");
    ends(&w, &h, &format!("TO LEAD: #{id} | yes, a.txt and b.txt"));
    takes(&w, &l, "yes, a.txt and b.txt");
    assert_eq!(says(&w, &l, "Yes: both files."), json!("you"));
}

#[test]
fn another_desks_lead_asked_for_you_answers_to_your_chat() {
    let w = World::new();
    let start = |name: &str| {
        let r = crate::ipc::desk_start_named(w.hub(), &w.home().to_string_lossy(), true, Some(name)).unwrap();
        (r["id"].as_str().unwrap().to_string(), r["sid"].as_str().unwrap().to_string())
    };
    let (a, lead_a) = start("Feature A");
    let (_, lead_b) = start("Feature B");
    you_write(&w, &a, &lead_a, "Ask Feature B when it lands");
    assert_eq!(says(&w, &lead_a, "Asking.\nTELL DESK: Feature B | When do you land?"), json!("you"));
    takes(&w, &lead_b, "When do you land?");
    ends(&w, &lead_b, "TELL DESK: Feature A | in an hour");
    takes(&w, &lead_a, "in an hour");
    assert_eq!(says(&w, &lead_a, "Feature B lands in an hour."), json!("you"));
}

#[test]
fn an_answer_that_comes_while_the_lead_is_at_work_reaches_your_chat() {
    let w = World::new();
    let (project, l, id, h) = at_work(&w);
    notes(&w, &project, &l, &id, &h, "Did you change both files?");
    // The lead at work on a notice of Cue's as the answer comes: kept for its turn's end.
    w.turn_starts(&l);
    w.settle();
    ends(&w, &h, &format!("TO LEAD: #{id} | yes, a.txt and b.txt"));
    ends(&w, &l, "Looked at the notice.");
    takes(&w, &l, "yes, a.txt and b.txt");
    assert_eq!(says(&w, &l, "Yes: both files."), json!("you"));
}

#[test]
fn an_answer_that_comes_while_the_lead_compacts_reaches_your_chat() {
    let w = World::new();
    let (project, l, id, h) = at_work(&w);
    notes(&w, &project, &l, &id, &h, "Did you change both files?");
    w.hosted_says(&l, HostedEvent::Compacting { done: false });
    w.settle();
    ends(&w, &h, &format!("TO LEAD: #{id} | yes, a.txt and b.txt"));
    w.hosted_says(&l, HostedEvent::Compacting { done: true });
    w.settle();
    takes(&w, &l, "yes, a.txt and b.txt");
    assert_eq!(says(&w, &l, "Yes: both files."), json!("you"));
}

#[test]
fn an_answer_that_comes_while_the_lead_asks_you_reaches_your_chat() {
    let w = World::new();
    let (project, l, id, h) = at_work(&w);
    you_write(&w, &project, &l, "Did you change both files? And serif or sans?");
    assert_eq!(says(&w, &l, &format!("Asking it.\nNOTE: #{id} | did you change both files?\nASK: Serif or sans? | choices: Serif / Sans")), json!("you"));
    takes(&w, &h, "did you change both files?");
    ends(&w, &h, &format!("TO LEAD: #{id} | yes, a.txt and b.txt"));
    let card = w.snapshot().cards_of(&l).into_iter().find(|c| c["kind"] == "question").cloned().expect("its ASK is a card for you");
    w.answer(card["id"].as_str().unwrap(), json!({ "behavior": "allow", "answers": { "Serif or sans?": "Sans" } }));
    w.settle();
    takes(&w, &l, "yes, a.txt and b.txt");
    assert_eq!(says(&w, &l, "Sans it is, and yes: both files."), json!("you"));
}

#[test]
fn your_other_words_in_between_leave_the_answer_carrying_your_first_question() {
    let w = World::new();
    let (project, l, id, h) = at_work(&w);
    notes(&w, &project, &l, &id, &h, "Did you change both files?");
    let q = yours(&w, &l, "Did you change both files?");
    you_write(&w, &project, &l, "Also, is the Desk paused?");
    assert_eq!(says(&w, &l, "No, it's running."), json!("you"));
    ends(&w, &h, &format!("TO LEAD: #{id} | yes, a.txt and b.txt"));
    takes(&w, &l, "yes, a.txt and b.txt");
    ends(&w, &l, "Yes: both files.");
    assert_eq!(stamp_of(&w, &l, "Yes: both files."), (json!("you"), vec![q]), "about your first question");
}

#[test]
fn an_answer_after_cue_restarted_reaches_your_chat() {
    let mut w = World::new();
    let (project, l, id, h) = at_work(&w);
    notes(&w, &project, &l, &id, &h, "Did you change both files?");
    w.relaunch();
    ends(&w, &h, &format!("TO LEAD: #{id} | yes, a.txt and b.txt"));
    takes(&w, &l, "yes, a.txt and b.txt");
    assert_eq!(says(&w, &l, "Yes: both files."), json!("you"));
}

#[test]
fn an_answer_later_than_three_hours_reaches_your_chat() {
    let w = World::new();
    let (project, l, id, h) = at_work(&w);
    notes(&w, &project, &l, &id, &h, "Did you change both files?");
    w.advance(4 * 3_600_000);
    ends(&w, &h, &format!("TO LEAD: #{id} | yes, a.txt and b.txt"));
    takes(&w, &l, "yes, a.txt and b.txt");
    assert_eq!(says(&w, &l, "Yes: both files."), json!("you"));
}

#[test]
fn a_holders_answer_to_a_note_the_lead_sent_by_itself_stays_in_activity() {
    let w = World::new();
    let (_, l, id, h) = at_work(&w);
    ends(&w, &l, &format!("NOTE: #{id} | did you change both files?"));
    takes(&w, &h, "did you change both files?");
    ends(&w, &h, "Yes, I changed a.txt and b.txt.");
    ends(&w, &h, &format!("TO LEAD: #{id} | yes, a.txt and b.txt"));
    takes(&w, &l, "yes, a.txt and b.txt");
    assert_eq!(says(&w, &l, "Good."), json!("cue"));
}

#[test]
fn a_question_that_never_gets_an_answer_says_so_in_your_chat_once() {
    let w = World::new();
    let (project, l, id, h) = at_work(&w);
    notes(&w, &project, &l, &id, &h, "Did you change both files?");
    let from = sent_to(&w, &l).len();
    let now = crate::clock::now_ms();
    w.hub().asked_overdue(now + crate::desk::hub::turn::for_you::NO_ANSWER_MS - 60_000);
    assert_eq!(sent_to(&w, &l).len(), from, "not yet");
    w.hub().asked_overdue(now + crate::desk::hub::turn::for_you::NO_ANSWER_MS + 60_000);
    takes_new(&w, &l, from, "No answer came in a day from cue-teams");
    assert_eq!(says(&w, &l, "No answer from its session in a day."), json!("you"));
    let after = sent_to(&w, &l).len();
    w.hub().asked_overdue(now + 2 * crate::desk::hub::turn::for_you::NO_ANSWER_MS);
    assert_eq!(sent_to(&w, &l).len(), after, "said once");
}

#[test]
fn a_holders_turn_that_ended_before_it_took_the_question_is_not_its_answer() {
    let w = World::new();
    let (project, l, id, h) = at_work(&w);
    w.turn_starts(&h);
    w.settle();
    you_write(&w, &project, &l, "Did you change both files?");
    assert_eq!(says(&w, &l, &format!("Let me ask.\nNOTE: #{id} | did you change both files?")), json!("you"));
    let from = sent_to(&w, &l).len();
    ends(&w, &h, "Still on the header.");
    assert!(!sent_to(&w, &l).iter().skip(from).any(|t| t.contains("Still on the header.")), "its turn before the note isn't the answer");
    takes(&w, &h, "did you change both files?");
    ends(&w, &h, &format!("TO LEAD: #{id} | yes, a.txt and b.txt"));
    takes(&w, &l, "yes, a.txt and b.txt");
    assert_eq!(says(&w, &l, "Yes: both files."), json!("you"));
}
