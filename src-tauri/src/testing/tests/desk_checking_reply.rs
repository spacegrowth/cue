//! When the lead tells you it's checking, its answer reaches your chat (#1534). The cause: each reply is stamped with
//! who its turn answers (#1439, sessions/answers.rs), and a turn that took in only Cue's messages answered Cue, so it
//! went to Activity. Cue's answer to the lead's own SHOW, or to an ASK it sent back while you're away, started such a
//! turn, though the reply that turn ends finishes the lead's reply to you. So did your own answer to its ASK card or to
//! held steps, which Cue passes on in its own words. Now each request of yours is tagged (sessions/cue_said.rs): your
//! message, and your answer Cue passes on, open one; Cue's answer to the lines of a reply that served one carries its
//! tags on; a reply whose turn took in any tag answers you. A tag you opened with the lead itself is a direct one: on
//! its chain the lead acts on your word (closing an item you check, an ASK shown while Away), as in its reply to you.

use super::desk::{ends, holder, new_lead, sent_to};
use super::desk_unstick::you_write;
use crate::testing::World;
use serde_json::{json, Value};

/// Cue's last message to lead `l` reaches it: taken, as its next turn starts.
fn takes_cues_answer(w: &World, l: &str, has: &str) {
    let told = sent_to(w, l).last().cloned().unwrap_or_default();
    assert!(told.contains(has), "Cue answered: {told}");
    w.advance(1000);
    w.hosted_says(l, crate::hosted::HostedEvent::Taken { text: told });
    w.settle();
}

/// Lead `l`'s reply `text`, as its thread has it: who it answers.
fn answers(w: &World, l: &str, text: &str) -> Value {
    let s = w.snapshot();
    let thread = s.session(l)["thread"].as_array().cloned().unwrap_or_default();
    thread.iter().rev().find(|e| e["role"] == "agent" && e["text"] == text).map(|e| e["answers"].clone()).unwrap_or_else(|| panic!("no reply {text}: {thread:?}"))
}

#[test]
fn after_show_the_leads_answer_goes_to_your_chat() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    let id = w.hub().desk_add(&project, "feature", "Wider footer", "it's there", None).unwrap().id;
    w.advance(1000);
    w.settle();
    you_write(&w, &project, &l, &format!("#{id} done?"));
    ends(&w, &l, &format!("Checking.\nSHOW: #{id}"));
    assert_eq!(answers(&w, &l, &format!("Checking.\nSHOW: #{id}")), json!("you"));
    takes_cues_answer(&w, &l, &format!("#{id} in full, as you asked"));
    ends(&w, &l, &format!("#{id} isn't done: nobody has started it."));
    assert_eq!(answers(&w, &l, &format!("#{id} isn't done: nobody has started it.")), json!("you"), "in your chat, not Activity");
}

#[test]
fn an_ask_after_show_while_away_is_shown_to_you() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    let id = w.hub().desk_add(&project, "feature", "Wider footer", "it's there", None).unwrap().id;
    w.advance(1000);
    w.settle();
    w.hub().desk_away_set(&project, &json!({ "on": true, "budget": null, "rules": {} })).unwrap();
    w.settle();
    you_write(&w, &project, &l, &format!("What about #{id}?"));
    ends(&w, &l, &format!("Checking.\nSHOW: #{id}"));
    takes_cues_answer(&w, &l, &format!("#{id} in full, as you asked"));
    // Its ASK in the turn Cue's answer to its SHOW started is still on your question's direct chain (#1534): you're
    // plainly here, so it's a card for you, not sent back for the lead to decide.
    assert_eq!(says(&w, &l, "ASK: Serif or sans for the footer? | choices: Serif / Sans"), json!("you"), "in your chat");
    assert_eq!(asks(&w, &l).len(), 1, "shown to you");
    assert!(!sent_to(&w, &l).iter().any(|t| t.contains("Cue didn't show them this ASK")), "not sent back: {:?}", sent_to(&w, &l));
}

/// The lead's latest steps on item `id` of `project`.
fn steps(w: &World, project: &str, id: &str) -> Vec<Value> {
    super::desk::desk(w, project)["decisions"].as_array().unwrap().iter().filter(|d| d["item_id"] == id).cloned().collect()
}

#[test]
fn after_show_the_lead_closes_an_item_to_check_on_your_word() {
    let w = World::new();
    let (_, project, id, _) = super::desk_asked::to_check(&w);
    let l = super::desk::desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    you_write(&w, &project, &l, &format!("#{id} looks right, close it"));
    ends(&w, &l, &format!("Checking it first.\nSHOW: #{id}"));
    takes_cues_answer(&w, &l, &format!("#{id} in full, as you asked"));
    ends(&w, &l, &format!("LOOKS RIGHT: #{id} | why: the user said so"));
    w.advance(1000);
    w.settle();
    assert_eq!(super::desk_commit::item(&w, &project, "Header jumps")["state"], "done");
    let want = format!("Closed #{id} on your word: “#{id} looks right, close it”");
    assert!(steps(&w, &project, &id).iter().any(|d| d["text"] == want.as_str()), "{:?}", steps(&w, &project, &id));
}

#[test]
fn a_turn_a_plain_notice_started_neither_closes_on_your_word_nor_shows_its_ask_while_away() {
    let w = World::new();
    let (_, project, id, _) = super::desk_asked::to_check(&w);
    let l = super::desk::desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    w.hub().desk_away_set(&project, &json!({ "on": true, "budget": null, "rules": {} })).unwrap();
    w.settle();
    // A direct chain of yours that ends: it lends nothing to the turn after it.
    you_write(&w, &project, &l, &format!("Is #{id} still to check?"));
    ends(&w, &l, &format!("Checking.\nSHOW: #{id}"));
    takes_cues_answer(&w, &l, &format!("#{id} in full, as you asked"));
    assert_eq!(says(&w, &l, &format!("Yes: #{id} waits for your check.")), json!("you"));
    // Past the 5 minutes after your message in which you count as here (#1625): you're away when the notice comes.
    w.advance(6 * 60_000);
    w.hub().desk_add(&project, "feature", "Dark sidebar", "it's dark", None).unwrap();
    w.advance(1000);
    w.settle();
    let told = sent_to(&w, &l).last().cloned().unwrap_or_default();
    w.hosted_says(&l, crate::hosted::HostedEvent::Taken { text: told });
    w.settle();
    let reply = format!("LOOKS RIGHT: #{id} | why: its check passed\nASK: Serif or sans for the footer? | choices: Serif / Sans");
    assert_eq!(says(&w, &l, &reply), json!("cue"), "a notice isn't your request");
    w.advance(1000);
    w.settle();
    assert_eq!(super::desk_commit::item(&w, &project, "Header jumps")["state"], "to_check", "not closed");
    let told = sent_to(&w, &l);
    assert!(told.iter().any(|t| t.contains(&format!("#{id} not closed: it's with the user to check"))), "{told:?}");
    assert!(asks(&w, &l).is_empty(), "no card for you");
    assert!(told.iter().any(|t| t.contains("Cue didn't show them this ASK")), "sent back: {told:?}");
}

/// Session `sid`'s turn ends saying `text`: who that reply answers.
fn says(w: &World, sid: &str, text: &str) -> Value {
    ends(w, sid, text);
    answers(w, sid, text)
}

/// The lead's questions waiting on you as cards.
fn asks(w: &World, sid: &str) -> Vec<Value> {
    w.snapshot().cards_of(sid).into_iter().filter(|c| c["kind"] == "question").cloned().collect()
}

/// Every reply in lead `l`'s chat says who it answers (its asks, noted as its own lines, are no replies).
fn all_stamped(w: &World, l: &str) {
    let s = w.snapshot();
    let thread = s.session(l)["thread"].as_array().cloned().unwrap_or_default();
    let reply = |e: &&Value| e["role"] == "agent" && !e["text"].as_str().unwrap_or("").starts_with("asked: ");
    let unstamped: Vec<&Value> = thread.iter().filter(reply).filter(|e| e["answers"].as_str().unwrap_or("").is_empty()).collect();
    assert!(unstamped.is_empty(), "replies without a stamp: {unstamped:?}");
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
fn your_answer_to_an_ask_the_lead_wrote_on_its_own_goes_to_your_chat() {
    let w = World::new();
    let (_, l, _) = desk_with(&w);
    // Its own turn, nobody's message: its question is a card for you, its reply Cue's.
    assert_eq!(says(&w, &l, "ASK: Serif or sans for the footer? | choices: Serif / Sans"), json!("cue"));
    let card = asks(&w, &l).into_iter().next().expect("asked");
    w.answer(card["id"].as_str().unwrap(), json!({ "behavior": "allow", "answers": { "Serif or sans for the footer?": "Sans" } }));
    w.settle();
    takes_cues_answer(&w, &l, "The answer: Sans");
    assert_eq!(says(&w, &l, "Sans it is: I'll route the footer with that."), json!("you"), "your answer, in your chat");
    all_stamped(&w, &l);
}

#[test]
fn a_sessions_reply_to_your_answer_on_its_held_steps_answers_you() {
    let w = World::new();
    let (h, project) = holder(&w);
    new_lead(&w, &project);
    w.hub().ask_before_set(&project, Some(&["main".into(), "release".into(), "data".into()])).unwrap();
    let s = w.session(&h).in_folder(w.home());
    w.hub().desk_away_set(&project, &json!({ "on": true, "until": null, "budget": null, "rules": {} })).unwrap();
    w.settle();
    assert_eq!(s.guard_bash("git push origin main", "main").unwrap().told().unwrap()["behavior"], "deny", "held");
    ends(&w, &h, "The push is held for the owner.");
    let id = w.snapshot().0["desk"]["projects"].as_array().unwrap().iter().find(|p| p["project"] == project).unwrap()["held"][0]["id"].as_str().unwrap().to_string();
    w.hub().desk_held_answer(&id, true).unwrap();
    w.settle();
    takes_cues_answer(&w, &h, "The owner answered");
    assert_eq!(says(&w, &h, "Pushed."), json!("you"), "your answer, in your chat");
}

#[test]
fn a_refused_line_in_a_reply_to_you_keeps_the_follow_up_in_your_chat() {
    let w = World::new();
    let (project, l, _) = desk_with(&w);
    you_write(&w, &project, &l, "Call the footer item Footer");
    assert_eq!(says(&w, &l, "Renamed.\nTITLE: #999 | Footer"), json!("you"));
    takes_cues_answer(&w, &l, "Refused: TITLE #999");
    assert_eq!(says(&w, &l, "Wrong number, sorry: which item did you mean?"), json!("you"), "in your chat, not Activity");
    // Cue says nothing more: the request's chain ends there, and the next notice is Cue's again.
    w.hub().desk_add(&project, "feature", "Dark sidebar", "it's dark", None).unwrap();
    w.advance(1000);
    w.settle();
    let told = sent_to(&w, &l).last().cloned().unwrap_or_default();
    w.hosted_says(&l, crate::hosted::HostedEvent::Taken { text: told });
    w.settle();
    assert_eq!(says(&w, &l, "A new item: I'll route it."), json!("cue"), "a notice isn't your request");
    all_stamped(&w, &l);
}

#[test]
fn answers_held_while_the_lead_asks_you_keep_the_follow_up_in_your_chat() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    you_write(&w, &project, &l, "Rename the footer item and ask me about the font");
    // Its question is a card: Cue's answer to its refused line waits for its next Desk block.
    ends(&w, &l, "TITLE: #999 | Footer\nASK: Serif or sans for the footer? | choices: Serif / Sans");
    let held = w.hub().read(|st| st.desk.run.routes_held.get(&project).cloned().unwrap_or_default());
    assert!(held.contains("Refused: TITLE #999"), "held: {held}");
    // A session's question, Cue's own message, carries that block: the reply to it answers you.
    ends(&w, &h, "Looked at it.\nTO LEAD: Should the footer wrap?");
    w.advance(1000);
    w.settle();
    takes_cues_answer(&w, &l, "Refused: TITLE #999");
    assert_eq!(says(&w, &l, "Wrong number on that rename: which item did you mean? And no wrapping."), json!("you"), "in your chat, not Activity");
}

#[test]
fn a_notice_and_a_sessions_question_stay_cues() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    w.hub().desk_add(&project, "feature", "Wider footer", "it's there", None).unwrap();
    w.advance(1000);
    w.settle();
    let told = sent_to(&w, &l).last().cloned().unwrap_or_default();
    w.hosted_says(&l, crate::hosted::HostedEvent::Taken { text: told });
    w.settle();
    assert_eq!(says(&w, &l, "A new item: I'll route it."), json!("cue"), "a notice");
    ends(&w, &h, "Looked at it.\nTO LEAD: Should the footer wrap?");
    w.advance(1000);
    w.settle();
    takes_cues_answer(&w, &l, "Should the footer wrap?");
    assert_eq!(says(&w, &l, "No wrapping."), json!("cue"), "a session's question");
    all_stamped(&w, &l);
}
