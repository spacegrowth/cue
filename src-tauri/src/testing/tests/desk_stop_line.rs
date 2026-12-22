//! #1912: the Desk lead stops the session holding an item mid-turn (STOP: #<id>) as your Stop (Esc) does: the item
//! stays with it, and a note kept for it till its turn ended goes right after. A session at its prompt, or an item
//! nobody holds, comes back to the lead with why.

use super::desk::{desk, ends, holder, item, new_lead, sent_to};
use crate::desk::parse::{lines, Line};
use crate::hosted::HostedEvent;
use crate::testing::World;

/// Item `title` routed by lead `l` to holder `h` (cue-teams), which took it and is at work on it: its id.
fn at_work(w: &World, h: &str, l: &str, project: &str, title: &str) -> String {
    ends(w, l, &format!("ITEM: {title}\nROUTE: #new -> cue-teams | why: it knows"));
    let id = item(&desk(w, project), title)["id"].as_str().unwrap().to_string();
    w.advance(1000);
    w.hosted_says(h, HostedEvent::Taken { text: format!("Desk item #{id}: {title}") });
    w.settle();
    id
}

/// Lead `l` writes `text` as a new turn's end, a moment later: what Cue told it back.
fn lead_says(w: &World, l: &str, text: &str) -> String {
    w.advance(1000);
    let at = sent_to(w, l).len();
    w.hosted_says(l, HostedEvent::TurnStarted);
    ends(w, l, text);
    w.settle();
    sent_to(w, l)[at..].join("\n")
}

#[test]
fn stop_lines_are_read_with_or_without_a_why() {
    assert_eq!(lines("STOP: #12"), vec![Line::Stop { id: "12".into() }]);
    assert_eq!(lines("STOP: #12 | why: it's on the wrong file"), vec![Line::Stop { id: "12".into() }]);
    assert!(lines("STOP: #<id> | why: <reason>").is_empty(), "the form with its blanks");
    assert!(lines("STOP: the build").is_empty(), "no item");
}

#[test]
fn the_lead_stops_a_holder_mid_turn_and_its_kept_note_goes_right_after() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    let id = at_work(&w, &h, &l, &project, "Header");
    assert_eq!(w.snapshot().state(&h), "working");
    let before = sent_to(&w, &h).len();
    let told = lead_says(&w, &l, &format!("NOTE: #{id} | use the top bar instead\nSTOP: #{id} | why: it's on the wrong bar"));
    assert!(!told.contains("STOP"), "nothing to tell it: {told}");
    assert_eq!(w.hosted.interrupted(), [h.clone()], "its turn is stopped, as Esc stops it");
    let s = w.snapshot();
    assert_eq!(s.state(&h), "stopped");
    assert!(s.thread(&h).iter().any(|(_, t)| t == "⏹ the Desk lead stopped it"), "{:?}", s.thread(&h));
    let it = item(&desk(&w, &project), "Header").clone();
    assert_eq!(it["holder"]["sid"].as_str(), Some(h.as_str()), "the item stays with it: {it}");
    w.advance(1000);
    w.settle();
    let after = sent_to(&w, &h)[before..].to_vec();
    assert_eq!(after.iter().filter(|t| t.contains("use the top bar instead")).count(), 1, "the note goes right after: {after:?}");
}

#[test]
fn a_holder_at_its_prompt_or_an_item_nobody_holds_comes_back_to_the_lead() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    let id = at_work(&w, &h, &l, &project, "Header");
    ends(&w, &h, "Thinking about it.");
    let told = lead_says(&w, &l, &format!("STOP: #{id}"));
    assert!(told.contains("nothing to stop"), "{told}");
    let told = lead_says(&w, &l, "STOP: #9999");
    assert!(told.contains("Refused: STOP: #9999") && told.contains("no item #9999"), "{told}");
    let told = lead_says(&w, &l, "ITEM: Footer\nSTOP: #new");
    assert!(told.contains("nobody holds"), "{told}");
    assert!(w.hosted.interrupted().is_empty(), "nothing stopped: {:?}", w.hosted.interrupted());
}
