//! #2069: the Desk lead and your talk with a session. The cause: what you type to a session about its item goes
//! straight to it and the lead gets no copy (#276), so the lead's NOTE, ANSWER and ROUTE back were written without
//! knowing it. Now the lead's block shows your words to the session since its last turn; a line of the lead's to a
//! session you wrote to while it worked goes as ever and the lead is told straight after, with your words; nothing is
//! held, and the order messages reach a session in is the one it always was (your words first, the lead's after the
//! turn on them ends). The same for a session on another machine and with Away on (docs/desk-talk.md).

use super::desk::{desk, ends, sent_to, summary};
use super::desk_answers_crew::takes;
use super::desk_unstick::you_write;
use crate::testing::World;
use serde_json::json;

const MINE: &str = "Make it red, not blue.";

/// An item at work with its holder and the Desk's lead: (project, lead, item, holder).
fn at_work(w: &World) -> (String, String, String, String) {
    let (_, project, id, h) = super::desk_commit::routed_with(w, |_, _, _| {}, |_, _, _| {});
    let l = desk(w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    (project, l, id, h)
}

/// You write item `id`'s holder `h` from the item's page, and it answers you.
fn you_tell_holder(w: &World, id: &str, h: &str, text: &str) {
    w.hub().desk_item_act(id, "note", text).unwrap();
    w.settle();
    takes(w, h, text);
    ends(w, h, "Red it is.");
}

/// How many of what `sid` was sent hold `has`.
fn got(w: &World, sid: &str, has: &str) -> usize {
    sent_to(w, sid).iter().filter(|t| t.contains(has)).count()
}

/// Cue's messages to the lead, all of them, as one text.
fn told_lead(w: &World, l: &str) -> String {
    sent_to(w, l).join("\n---\n")
}

/// (a) Your words show on the item's line in the lead's block, and nothing is sent to the lead for them.
#[test]
fn the_leads_block_shows_your_words_to_its_session_without_waking_it() {
    let w = World::new();
    let (project, l, id, h) = at_work(&w);
    let before = sent_to(&w, &l).len();
    you_tell_holder(&w, &id, &h, MINE);
    assert_eq!(sent_to(&w, &l).len(), before, "the lead isn't woken for your words: {:?}", sent_to(&w, &l));
    let block = summary(&w, &project);
    assert!(block.contains(&format!("the user wrote to its session since your last turn (their words win): \"{MINE}\"")), "{block}");
}

/// (b) A NOTE to a session you wrote to while the lead worked goes as written, once, and the lead is told straight
/// after with your words.
fn note_goes_and_lead_is_told(w: &World, l: &str, id: &str, h: &str) {
    you_tell_holder(w, id, h, MINE);
    ends(w, l, &format!("NOTE: #{id} | Use blue for the header."));
    w.advance(1000);
    assert_eq!(got(w, h, "Use blue for the header."), 1, "sent as ever: {:?}", sent_to(w, h));
    let told = told_lead(w, l);
    assert!(told.contains(&format!("Sent: your NOTE to cue-teams on #{id}. The user wrote to that session while you worked: \"{MINE}\"")), "{told}");
}

#[test]
fn a_note_goes_and_the_lead_hears_your_words_right_after() {
    let w = World::new();
    let (_, l, id, h) = at_work(&w);
    note_goes_and_lead_is_told(&w, &l, &id, &h);
}

#[test]
fn the_same_with_away_on() {
    let w = World::new();
    let (project, l, id, h) = at_work(&w);
    w.hub().desk_away_set(&project, &json!({ "on": true, "until": null, "budget": null, "rules": {} })).unwrap();
    w.settle();
    note_goes_and_lead_is_told(&w, &l, &id, &h);
}

#[test]
fn the_same_for_a_session_on_another_machine() {
    let w = World::new();
    let ((_, _, _, project, id, h), _ssh) = super::desk_remote::routed_there(&w);
    let l = desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    note_goes_and_lead_is_told(&w, &l, &id, &h);
}

/// (b) A ROUTE back to its holder goes too, the lead told the same way.
#[test]
fn a_route_back_goes_and_the_lead_is_told() {
    let w = World::new();
    let (_, l, id, h) = at_work(&w);
    you_tell_holder(&w, &id, &h, MINE);
    ends(&w, &l, &format!("ROUTE: #{id} -> cue-teams | why: make it blue"));
    w.advance(1000);
    assert!(told_lead(&w, &l).contains(&format!("Sent: your ROUTE to cue-teams on #{id}")), "{}", told_lead(&w, &l));
}

/// The order stands for an ANSWER: your words in its own chat answer its question first, so the lead's ANSWER after
/// them finds nothing to answer and isn't sent; Cue tells the lead so.
#[test]
fn your_answer_in_its_chat_comes_before_the_leads() {
    use super::desk::{holder, item, new_lead};
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    ends(&w, &l, "ITEM: Header colour\nROUTE: #new -> cue-teams | why: it knows");
    let id = item(&desk(&w, &project), "Header colour")["id"].as_str().unwrap().to_string();
    takes(&w, &h, "Desk item");
    w.advance(1000);
    ends(&w, &h, "I've put two header colours on the canvas.\n\n- **A:** red.\n- **B:** green.\n\nWhich one: A or B? Once it's built I'll say DONE.");
    assert_eq!(desk(&w, &project)["items"][0]["state"], "needs_you", "it asks you");
    w.send_to(&h, MINE);
    takes(&w, &h, MINE);
    ends(&w, &l, &format!("ANSWER: #{id} | Go with green"));
    w.advance(1000);
    let told = told_lead(&w, &l);
    assert!(told.contains(&format!("No question from #{id} waits on you")) && !told.contains("Sent: your ANSWER"), "your words answered it first: {told}");
    assert_eq!(got(&w, &h, "Go with green"), 0, "nothing sent over your answer");
}

/// Words the lead had seen already (before its turn began) aren't told again.
#[test]
fn words_the_lead_saw_are_not_told_again() {
    let w = World::new();
    let (project, l, id, h) = at_work(&w);
    you_tell_holder(&w, &id, &h, MINE);
    you_write(&w, &project, &l, "How's the header going?");
    ends(&w, &l, &format!("Asking.\nNOTE: #{id} | Is the header done?"));
    w.advance(1000);
    assert_eq!(got(&w, &h, "Is the header done?"), 1);
    assert!(!told_lead(&w, &l).contains("while you worked"), "{}", told_lead(&w, &l));
}

/// The order stands: while the holder is on your message, the lead's NOTE doesn't go in mid-turn; it reaches it once
/// that turn ends, after your words.
#[test]
fn the_leads_note_reaches_it_after_the_turn_on_your_words() {
    let w = World::new().keeps_till_turn_end();
    let (_, l, id, h) = at_work(&w);
    w.hub().desk_item_act(&id, "note", MINE).unwrap();
    w.settle();
    takes(&w, &h, MINE);
    ends(&w, &l, &format!("NOTE: #{id} | Is the header done?"));
    w.advance(1000);
    assert_eq!(got(&w, &h, "Is the header done?"), 0, "not mid-turn: {:?}", sent_to(&w, &h));
    ends(&w, &h, "Red it is.");
    w.advance(1000);
    let sent = sent_to(&w, &h);
    let (mine, lead) = (sent.iter().position(|t| t.contains(MINE)), sent.iter().position(|t| t.contains("Is the header done?")));
    assert!(mine.is_some() && lead.is_some() && mine < lead, "your words first, then the lead's: {sent:?}");
}

/// A STOP goes at once, nothing said about your words.
#[test]
fn a_stop_goes_at_once() {
    let w = World::new();
    let (_, l, id, h) = at_work(&w);
    you_tell_holder(&w, &id, &h, MINE);
    ends(&w, &l, &format!("STOP: #{id} | why: wrong file"));
    w.advance(1000);
    assert!(!told_lead(&w, &l).contains("while you worked"), "{}", told_lead(&w, &l));
}

/// (d) Every brief says your words in its chat win over the lead's.
#[test]
fn the_brief_says_your_words_win() {
    let w = World::new();
    let (_, _, id, h) = at_work(&w);
    let brief = sent_to(&w, &h).into_iter().find(|t| t.starts_with(&format!("Desk item #{id}"))).unwrap_or_else(|| panic!("{:?}", w.hosted.sent()));
    assert!(brief.contains(crate::desk::OWNER_WINS), "{brief}");
}
