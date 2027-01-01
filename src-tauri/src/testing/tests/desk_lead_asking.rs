//! An item added while the Desk's lead asks you something (#2181, desk/hub/lead/feed.rs `lead_of`): a question of the
//! lead's that leaves it at its prompt (an ASK line, or Cue's own Trust card on another machine) doesn't hold the item back, so the lead hears of it at once and
//! its question stays open, not closed, answered or asked again; a question card that holds the lead's turn does, and
//! the item says so (`lead_asks`) till you answer and the lead hears of it.

use super::desk::{desk, ends, holder, new_lead, sent_to};
use crate::hosted::{Agent, Ask, AskKind, HostedEvent};
use crate::testing::World;
use serde_json::{json, Value};

const QUESTION: &str = "Which goes first?";

/// The messages to `sid` that carry Desk changes.
fn changes(w: &World, sid: &str) -> Vec<String> {
    sent_to(w, sid).into_iter().filter(|t| t.contains("(Desk changes ")).collect()
}

/// Cue's tick 20 seconds on: whatever was held back has had its chance.
fn wait_20(w: &World) {
    w.advance(20_000);
    w.hub().desk_tick_now();
    w.settle();
}

/// Lead `l`'s open cards that carry its question to you.
fn open_questions(w: &World, l: &str) -> usize {
    w.snapshot().cards_of(l).iter().filter(|c| c.to_string().contains(QUESTION)).count()
}

/// Lead `l` ends its turn asking you (an ASK line): its card is up and it's at its prompt.
fn ask_line(w: &World, l: &str) {
    ends(w, l, &format!("ASK: {QUESTION} | choices: Header / Footer"));
    assert_eq!(open_questions(w, l), 1, "its question waits on you");
}

/// Item `id` as the Desk shows it.
fn shown(w: &World, project: &str, id: &str) -> Value {
    desk(w, project)["items"].as_array().unwrap().iter().find(|i| i["id"] == id).cloned().unwrap_or_else(|| panic!("#{id} on the Desk"))
}

/// Lead `l` takes the last message it was sent and ends its turn on it with `reply`.
fn takes_and_ends(w: &World, l: &str, reply: &str) {
    let last = sent_to(w, l).pop().unwrap_or_default();
    w.hosted_says(l, HostedEvent::Taken { text: last });
    w.settle();
    ends(w, l, reply);
}

/// An item added while lead `l` has an ASK open reaches it within 20 seconds, once, with its question left open.
fn reaches_a_lead_at_its_ask(w: &World, project: &str, l: &str) {
    ask_line(w, l);
    let a = w.hub().desk_add(project, "bug", "Header", "", None).unwrap();
    w.settle();
    wait_20(w);
    let told = changes(w, l);
    assert!(told.iter().any(|t| t.contains(&format!("New item #{}", a.id))), "the lead hears of it: {:?}", sent_to(w, l));
    let last = told.last().unwrap();
    assert!(last.contains(QUESTION) && last.contains("still open") && !last.contains("ASK:"), "told its question stays open, not asked to ask again: {last}");
    assert_eq!(open_questions(w, l), 1, "its question stays, not closed or answered");
    // The lead routes it, writing no ASK again: its question still waits on you, once.
    takes_and_ends(w, l, "Looking at it.");
    assert_eq!(open_questions(w, l), 1, "its question stays after the turn that heard of the item");
    assert_eq!(changes(w, l).iter().filter(|t| t.contains(&format!("New item #{}", a.id))).count(), 1, "told once");
}

#[test]
fn an_item_added_while_the_lead_asks_you_reaches_it_and_its_question_stays() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    reaches_a_lead_at_its_ask(&w, &project, &l);
}

#[test]
fn several_items_added_during_one_question_each_reach_the_lead_once_in_order() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    ask_line(&w, &l);
    let a = w.hub().desk_add(&project, "bug", "Header", "", None).unwrap();
    w.settle();
    wait_20(&w);
    // At work on the first: the next two wait for its turn's end, then go together.
    w.hosted_says(&l, HostedEvent::Taken { text: sent_to(&w, &l).pop().unwrap() });
    w.settle();
    let b = w.hub().desk_add(&project, "task", "Footer", "", None).unwrap();
    let c = w.hub().desk_add(&project, "task", "Menu", "", None).unwrap();
    w.settle();
    wait_20(&w);
    ends(&w, &l, "Routed the header.");
    wait_20(&w);
    let told = changes(&w, &l).join("\n----\n");
    let at: Vec<usize> = [&a.id, &b.id, &c.id]
        .iter()
        .map(|id| {
            let k = format!("New item #{id} ");
            assert_eq!(told.matches(&k).count(), 1, "#{id} told once: {told}");
            told.find(&k).unwrap()
        })
        .collect();
    assert!(at[0] < at[1] && at[1] < at[2], "in the order they were added: {told}");
    assert_eq!(open_questions(&w, &l), 1, "its question stays");
}

#[test]
fn an_item_added_while_a_question_card_holds_the_leads_turn_says_it_waits_for_your_answer() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    w.hosted_says(&l, HostedEvent::Taken { text: "Plan the week".into() });
    w.hosted_says(&l, HostedEvent::Ask(Ask {
        request_id: "q1".into(), kind: AskKind::Question, tool_name: "AskUserQuestion".into(),
        input: json!({"questions": [{"question": QUESTION, "options": [{"label": "Header"}, {"label": "Footer"}]}]}),
        suggestions: json!([]), agent_id: String::new(), tool_use_id: "t1".into(), server: String::new(), message: String::new(), form: Value::Null,
    }));
    w.settle();
    let card = w.snapshot().cards_of(&l).iter().find(|c| c.to_string().contains(QUESTION)).and_then(|c| c["id"].as_str()).expect("its card is up").to_string();
    let a = w.hub().desk_add(&project, "bug", "Header", "", None).unwrap();
    w.settle();
    wait_20(&w);
    // Typing into it now would answer its question: nothing goes, and the item says why.
    assert!(changes(&w, &l).is_empty(), "{:?}", sent_to(&w, &l));
    assert_eq!(open_questions(&w, &l), 1, "its card stays, not answered by Cue");
    let it = shown(&w, &project, &a.id);
    assert_eq!(it["lead_asks"], true, "it says it waits for your answer: {it}");
    // You answer; its turn goes on and ends: the lead hears of it, once, and it no longer waits.
    w.answer(&card, json!({"behavior": "allow", "answers": {QUESTION: "Header"}}));
    w.settle();
    ends(&w, &l, "Header first.");
    wait_20(&w);
    let told = changes(&w, &l);
    assert_eq!(told.iter().filter(|t| t.contains(&format!("New item #{}", a.id))).count(), 1, "{told:?}");
    assert!(shown(&w, &project, &a.id).get("lead_asks").is_none_or(|v| v != true), "{}", shown(&w, &project, &a.id));
}

#[test]
fn a_lead_on_another_machine_hears_of_an_item_added_while_it_asks_you() {
    let w = World::new();
    let ((_, _, project, l), _ssh) = super::desk_remote_lead::desk_led_from_box(&w);
    // Cue's own Trust this folder on box? card is open in its chat too: nothing of the lead's waits on it either.
    assert!(w.snapshot().cards_of(&l).iter().any(|c| c.to_string().contains("Trust this folder")), "{:?}", w.snapshot().cards_of(&l));
    reaches_a_lead_at_its_ask(&w, &project, &l);
    assert!(w.snapshot().cards_of(&l).iter().any(|c| c.to_string().contains("Trust this folder")), "its Trust card stays for you to answer");
}

#[test]
fn codex_and_pi_leads_hear_of_an_item_added_while_they_ask_you() {
    for agent in [Agent::Codex, Agent::Pi] {
        let w = World::new();
        let (project, l) = super::desk_pi::desk_of(&w, agent);
        reaches_a_lead_at_its_ask(&w, &project, &l);
    }
}
