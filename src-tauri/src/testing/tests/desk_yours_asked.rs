//! Things that are yours are asked properly (#1401): while Away is on, the lead's reply to a message you just wrote
//! reaches you with its question; a yes to its "Unpark #n?" brings the parked item back; its done when changes only
//! from your words, keeping the old text, with Undo. Without a message of yours the lead can do none of them.

use super::desk::{desk, ends, holder, new_lead, sent_to};
use super::desk_unstick::you_write;
use crate::testing::World;
use serde_json::{json, Value};

/// The lead's questions waiting on you as cards.
fn asks(w: &World, sid: &str) -> Vec<Value> {
    w.snapshot().cards_of(sid).into_iter().filter(|c| c["kind"] == "question").cloned().collect()
}

fn item(w: &World, project: &str, id: &str) -> Value {
    desk(w, project)["items"].as_array().unwrap().iter().find(|i| i["id"] == id).cloned().unwrap_or_else(|| panic!("no item #{id}"))
}

fn steps(w: &World, project: &str, id: &str) -> Vec<Value> {
    desk(w, project)["decisions"].as_array().unwrap().iter().filter(|d| d["item_id"] == id).cloned().collect()
}

/// A Desk with a lead and one item `title` (done when "it's there"): (project, lead, item id).
fn desk_with(w: &World, title: &str) -> (String, String, String) {
    let (_, project) = holder(w);
    let l = new_lead(w, &project);
    let id = w.hub().desk_add(&project, "feature", title, "it's there", None).unwrap().id;
    w.advance(1000);
    w.settle();
    (project, l, id)
}

#[test]
fn while_away_the_reply_to_your_own_message_asks_you_and_nothing_else_does() {
    let w = World::new();
    let (project, l, _) = desk_with(&w, "Footer");
    w.hub().desk_away_set(&project, &json!({ "on": true, "budget": null, "rules": {} })).unwrap();
    w.settle();
    // Its own turn, not answering you: the question goes back to it to decide.
    ends(&w, &l, "ASK: Which font for the footer? | choices: Serif / Sans");
    assert!(asks(&w, &l).is_empty(), "held while you're away");
    assert!(sent_to(&w, &l).iter().any(|t| t.contains("Cue didn't show them this ASK")), "{:?}", sent_to(&w, &l));
    // Its reply to a message you just wrote: shown in full, its question a card for you.
    you_write(&w, &project, &l, "What's left on the footer?");
    ends(&w, &l, "The font is left.\nASK: Serif or sans for the footer? | choices: Serif / Sans");
    let cards = asks(&w, &l);
    assert_eq!(cards.len(), 1, "{cards:?}");
    assert_eq!(cards[0]["tool_input"]["questions"][0]["question"], "Serif or sans for the footer?");
    assert!(!sent_to(&w, &l).last().unwrap().contains("Serif or sans"), "not sent back to it");
    // Its rules say so.
    let s = w.hub().desk_summary(&project, "", false).0;
    assert!(s.contains("Only in your reply to a message the owner just wrote"), "{s}");
}

#[test]
fn your_yes_to_unpark_on_its_card_brings_the_item_back_and_a_no_keeps_it_parked() {
    let w = World::new();
    let (project, l, id) = desk_with(&w, "Dark sidebar");
    w.hub().desk_item_act(&id, "park", "").unwrap();
    w.advance(1000);
    w.settle();
    assert_eq!(item(&w, &project, &id)["state"], "held");
    // Your message names it without asking for it back: the lead can't unpark it, so it asks.
    you_write(&w, &project, &l, &format!("How is #{id} doing?"));
    ends(&w, &l, &format!("UNPARK: #{id} — why: they named it"));
    assert_eq!(item(&w, &project, &id)["state"], "held", "a guess doesn't unpark it");
    assert!(sent_to(&w, &l).iter().any(|t| t.contains(&format!("ASK: #{id} | Unpark #{id}?"))), "the refusal says how to ask: {:?}", sent_to(&w, &l));
    ends(&w, &l, &format!("ASK: #{id} | Unpark #{id}? | choices: Yes / No"));
    let card = asks(&w, &l).into_iter().next().expect("asked");
    // No: it stays parked.
    w.answer(card["id"].as_str().unwrap(), json!({ "behavior": "allow", "answers": { format!("Unpark #{id}?"): "No" } }));
    w.settle();
    assert_eq!(item(&w, &project, &id)["state"], "held");
    // Yes: new again, a step saying it was your yes, and the lead told to route it.
    ends(&w, &l, &format!("ASK: #{id} | Unpark #{id}? | choices: Yes / No"));
    let card = asks(&w, &l).into_iter().next().expect("asked again");
    w.answer(card["id"].as_str().unwrap(), json!({ "behavior": "allow", "answers": { format!("Unpark #{id}?"): "Yes" } }));
    w.advance(1000);
    w.settle();
    assert_eq!(item(&w, &project, &id)["state"], "new");
    assert!(steps(&w, &project, &id).iter().any(|d| d["act"] == "unpark" && d["by"] == "You" && d["text"].as_str().unwrap().contains("on your yes")), "{:?}", steps(&w, &project, &id));
    assert!(sent_to(&w, &l).iter().any(|t| t.contains(&format!("Cue unparked #{id} on that yes"))), "{:?}", sent_to(&w, &l));
}

#[test]
fn your_typed_yes_to_its_unpark_question_lets_its_unpark_through() {
    let w = World::new();
    let (project, l, id) = desk_with(&w, "Dark sidebar");
    w.hub().desk_item_act(&id, "park", "").unwrap();
    w.advance(1000);
    w.settle();
    you_write(&w, &project, &l, &format!("Is #{id} the sidebar one?"));
    ends(&w, &l, &format!("Yes, it's parked. Unpark #{id}?"));
    you_write(&w, &project, &l, "yes");
    ends(&w, &l, &format!("UNPARK: #{id} — why: they said yes"));
    w.advance(1000);
    w.settle();
    assert_eq!(item(&w, &project, &id)["state"], "new");
}

#[test]
fn its_done_when_changes_by_the_lead_or_your_words_keeps_the_old_text_and_undoes() {
    let w = World::new();
    let (project, l, id) = desk_with(&w, "Search box");
    // The lead's own call (#1747): changed, the old text kept, listed with Undo.
    ends(&w, &l, &format!("SEE: #{id} | done when: it's there and it's fast"));
    let it = item(&w, &project, &id);
    assert_eq!((it["done_when"].as_str(), it["done_when_was"].as_str()), (Some("it's there and it's fast"), Some("it's there")), "{it}");
    let own = steps(&w, &project, &id).into_iter().find(|d| d["act"] == "done_when").unwrap_or_else(|| panic!("{:?}", steps(&w, &project, &id)));
    assert_eq!(own["text"], format!("Changed #{id}'s done when: now “it's there and it's fast”, was “it's there”"), "{own}");
    assert_eq!((own["undo"].as_str(), own["call"].as_bool()), (Some("can"), Some(true)), "{own}");
    w.hub().desk_undo(own["id"].as_str().unwrap()).unwrap();
    assert_eq!(item(&w, &project, &id)["done_when"], "it's there", "undone: the old text back");
    // You add to it: changed from your words, the old text kept, a call on the Desk with Undo.
    you_write(&w, &project, &l, &format!("#{id} should also search the item titles"));
    ends(&w, &l, &format!("SEE: #{id} | done when: it's there and it searches item titles"));
    let it = item(&w, &project, &id);
    assert_eq!((it["done_when"].as_str(), it["done_when_was"].as_str()), (Some("it's there and it searches item titles"), Some("it's there")), "{it}");
    let call = steps(&w, &project, &id).into_iter().find(|d| d["act"] == "done_when" && d["text"].as_str().is_some_and(|t| t.contains("on your word"))).unwrap_or_else(|| panic!("{:?}", steps(&w, &project, &id)));
    let text = call["text"].as_str().unwrap();
    assert!(text.contains("should also search the item titles") && text.contains("was “it's there”") && call["undo"] == "can" && call["call"] == true, "{call}");
    // Undo: the old text back, and it can't be undone twice.
    w.hub().desk_undo(call["id"].as_str().unwrap()).unwrap();
    let it = item(&w, &project, &id);
    assert_eq!(it["done_when"], "it's there");
    assert!(w.hub().desk_undo(call["id"].as_str().unwrap()).is_err());
    // A first done when, on an item that has none, is still the lead's to write.
    let bare = w.hub().desk_add(&project, "task", "Trim logs", "", None).unwrap().id;
    ends(&w, &l, &format!("SEE: #{bare} | logs are short | done when: under 1MB"));
    assert_eq!(item(&w, &project, &bare)["done_when"], "under 1MB");
}
