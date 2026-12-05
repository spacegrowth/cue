//! What you write on an item's page reaches the chat of the session holding it (#1339), as your own words (never
//! marked Cue's, which a Desk chat moves to Activity), at once: a question on an item to check, and a note on one at
//! work. An item that moved on is the window's to show (tests/ui/specs/desk-item-earlier-holders.spec.mjs).

use super::desk::sent_to;
use super::desk_commit::{item, ready};
use crate::testing::World;

/// Session `sid`'s chat as the window gets it: (role, marked as Cue's, text) for each message.
fn chat(w: &World, sid: &str) -> Vec<(String, bool, String)> {
    let s = w.snapshot().session(sid).clone();
    s["thread"].as_array().cloned().unwrap_or_default().iter()
        .map(|e| (e["role"].as_str().unwrap_or("").to_string(), e["cue"].as_bool().unwrap_or(false) || e["kind"].as_str().is_some_and(|k| !k.is_empty()), e["text"].as_str().unwrap_or("").to_string()))
        .collect()
}

/// Whether holder `sid`'s chat shows `words` as yours.
fn yours_in_chat(w: &World, sid: &str, words: &str) -> bool {
    chat(w, sid).iter().any(|(role, cue, text)| role == "you" && !cue && text.contains(words))
}

#[test]
fn a_question_on_an_item_to_check_shows_in_its_holders_chat_as_yours() {
    let w = World::new();
    let (_, project, id) = ready(&w);
    let h = item(&w, &project, "Header jumps")["holder"]["sid"].as_str().unwrap().to_string();
    w.hub().desk_item_act(&id, "note", "Why does it stay put now?").unwrap();
    w.settle();
    assert!(sent_to(&w, &h).last().is_some_and(|t| t.starts_with(&format!("A question about Desk item #{id} (Header jumps)"))));
    assert!(yours_in_chat(&w, &h, "Why does it stay put now?"), "{:#?}", chat(&w, &h));
}

#[test]
fn a_note_on_an_item_at_work_shows_in_its_holders_chat_as_yours() {
    let w = World::new();
    let (_, project, id) = ready(&w);
    let h = item(&w, &project, "Header jumps")["holder"]["sid"].as_str().unwrap().to_string();
    w.hub().desk_item_act(&id, "send_back", "It still jumps").unwrap();
    w.settle();
    assert_eq!(item(&w, &project, "Header jumps")["state"], "working");
    w.hub().desk_item_act(&id, "note", "Is the footer the same?").unwrap();
    w.settle();
    assert!(yours_in_chat(&w, &h, &format!("About #{id} (Header jumps): Is the footer the same?")), "{:#?}", chat(&w, &h));
}
