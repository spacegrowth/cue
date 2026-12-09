//! The Desk lead closes an item with you to check when you say so (#957): its DONE, CLOSE or LOOKS RIGHT while its
//! turn answers your message closes it as your Looks right does, a step on the item quoting you; LOOKS RIGHT with no
//! word of yours is refused; and a to-check item goes to a new session when you ask for one.

use super::desk::{desk, sent_to};
use super::desk_asked::to_check;
use super::desk_commit::{ends, item};
use super::desk_unstick::you_write;
use crate::testing::World;
use serde_json::Value;

fn lead_of(w: &World, project: &str) -> String {
    desk(w, project)["lead"]["sid"].as_str().unwrap().to_string()
}

fn steps(w: &World, project: &str, id: &str) -> Vec<Value> {
    desk(w, project)["decisions"].as_array().unwrap().iter().filter(|d| d["item_id"] == id).cloned().collect()
}

#[test]
fn the_leads_line_closes_an_item_to_check_on_your_word_quoting_you() {
    for line in ["LOOKS RIGHT: #{id} | why: the user said so", "CLOSE: #{id} | why: the user said so", "DONE: #{id}"] {
        let w = World::new();
        let (_, project, id, _) = to_check(&w);
        let l = lead_of(&w, &project);
        you_write(&w, &project, &l, &format!("#{id} looks right, close it"));
        ends(&w, &l, &line.replace("{id}", &id));
        w.advance(1000);
        w.settle();
        assert_eq!(item(&w, &project, "Header jumps")["state"], "done", "{line}");
        let s = steps(&w, &project, &id);
        let want = format!("Closed #{id} on your word: “#{id} looks right, close it”");
        assert!(s.iter().any(|d| d["text"] == want.as_str()), "{line}: {s:?}");
    }
}

/// #1552: its line may quote your words; a quote from your message closes it, quoted on its step, and one that isn't
/// in your message is refused, saying what Cue read, the item still to check.
#[test]
fn a_quote_closes_it_only_when_it_is_in_your_message() {
    for (quote, closes) in [("looks right, close it", true), ("ship it, all good", false)] {
        let w = World::new();
        let (_, project, id, _) = to_check(&w);
        let l = lead_of(&w, &project);
        you_write(&w, &project, &l, &format!("#{id} looks right, close it"));
        ends(&w, &l, &format!("LOOKS RIGHT: #{id} | why: they said “{quote}”"));
        w.advance(1000);
        w.settle();
        let state = item(&w, &project, "Header jumps")["state"].clone();
        assert_eq!(state, if closes { "done" } else { "to_check" }, "{quote}");
        if closes {
            let s = steps(&w, &project, &id);
            assert!(s.iter().any(|d| d["text"] == format!("Closed #{id} on your word: “{quote}”").as_str()), "{s:?}");
        } else {
            let told = sent_to(&w, &l);
            assert!(told.iter().any(|t| t.contains(&format!("#{id} not closed: “{quote}” isn't in their message, which reads"))), "{told:?}");
        }
    }
}

#[test]
fn looks_right_without_your_word_is_refused_and_the_item_stays_to_check() {
    let w = World::new();
    let (_, project, id, _) = to_check(&w);
    let l = lead_of(&w, &project);
    ends(&w, &l, &format!("LOOKS RIGHT: #{id} | why: its check passed"));
    w.advance(1000);
    w.settle();
    assert_eq!(item(&w, &project, "Header jumps")["state"], "to_check");
    let told = sent_to(&w, &l);
    assert!(told.iter().any(|t| t.contains(&format!("#{id} not closed: it's with the user to check, and only they close it"))), "{told:?}");
}

#[test]
fn a_to_check_item_goes_to_a_new_session_when_you_ask() {
    let w = World::new();
    let (_, project, id, h) = to_check(&w);
    let l = lead_of(&w, &project);
    // Not asked: refused, as before.
    ends(&w, &l, &format!("ROUTE: #{id} -> new | why: a fresh start"));
    w.advance(1000);
    w.settle();
    assert_eq!(item(&w, &project, "Header jumps")["state"], "to_check");
    you_write(&w, &project, &l, &format!("Give #{id} to a new session, the header still jumps on the Board"));
    ends(&w, &l, &format!("ROUTE: #{id} -> new | why: the header still jumps on the Board"));
    w.advance(1000);
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_ne!(it["state"], "to_check", "{it}");
    assert!(it["holder"]["sid"] != h.as_str(), "not back with its old holder: {it}");
}
