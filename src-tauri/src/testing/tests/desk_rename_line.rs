//! #1849: the Desk lead renames any session on its Desk (RENAME: <session> -> <new name>) as your ✎ does: the window,
//! its items and the Desk block show the new name, and an item it's put to later doesn't rename it. A wrong, ambiguous
//! or taken name comes back to the lead with why.

use super::desk::{desk, ends, holder, item, new_lead, second, sent_to};
use crate::desk::parse::{lines, Line};
use crate::testing::World;

/// The session holding the item titled `title` on `project`'s Desk: (its id, its item number).
fn held(w: &World, project: &str, title: &str) -> (String, String) {
    let it = item(&desk(w, project), title).clone();
    let sid = it["holder"]["sid"].as_str().unwrap_or_default().to_string();
    let no = w.snapshot().session(&sid)["item_no"].as_str().unwrap_or_default().to_string();
    (sid, no)
}

#[test]
fn rename_lines_are_read_with_or_without_a_why() {
    assert_eq!(lines("RENAME: Typo footer -> Footer fixes"), vec![Line::Rename { who: "Typo footer".into(), name: "Footer fixes".into() }]);
    assert_eq!(lines("RENAME: #1413 → “Login work” | why: the user asked"), vec![Line::Rename { who: "#1413".into(), name: "Login work".into() }]);
    assert_eq!(lines("RENAME: me => Dispatch"), vec![Line::Rename { who: "me".into(), name: "Dispatch".into() }]);
    assert!(lines("RENAME: <session> -> <new name>").is_empty(), "the form with its blanks");
    assert!(lines("RENAME: Typo footer").is_empty(), "no new name");
}

#[test]
fn the_lead_renames_a_session_and_a_later_item_keeps_the_name() {
    for by in ["name", "number"] {
        let w = World::new();
        let (_, project) = holder(&w);
        let l = new_lead(&w, &project);
        ends(&w, &l, "ITEM: Typo in the footer\nROUTE: #new -> new | why: nobody's near it");
        let (sid, no) = held(&w, &project, "Typo in the footer");
        assert_eq!(w.snapshot().session(&sid)["name"], "Typo footer");
        ends(&w, &sid, &format!("DONE: #{no}"));
        let who = if by == "name" { "typo footer".to_string() } else { format!("#{no}") };
        let at = sent_to(&w, &l).len();
        ends(&w, &l, &format!("RENAME: {who} -> Footer fixes | why: the user asked"));
        let told = sent_to(&w, &l)[at..].join("\n");
        assert!(!told.contains("RENAME:"), "{by}: nothing to tell it: {told}");
        // The window's list (the chat header and board card show the same), its item and the Desk block.
        assert_eq!(w.snapshot().session(&sid)["name"], "Footer fixes", "{by}");
        assert_eq!(item(&desk(&w, &project), "Typo in the footer")["holder"]["name"], "Footer fixes", "{by}");
        assert!(w.hub().desk_summary(&project, &l, false).0.contains("Footer fixes"), "{by}");
        // Its agent was told, as ✎ tells it.
        assert!(w.hosted.sent().iter().any(|(s, t)| *s == sid && t == "/rename Footer fixes"), "{by}: {:?}", sent_to(&w, &sid));
        // Given its next item: an item route renames a session going by Cue's name, never one named so.
        // (Given as a route to it once it's free does: its first item still waits for your check.)
        let next = w.hub().desk_add(&project, "", "Header colour drifts on scroll", "", None).unwrap();
        w.hub().desk_give(&next.id, &sid).unwrap();
        w.settle();
        w.hub().desk_name_old_sessions();
        let next = item(&desk(&w, &project), "Header colour drifts on scroll").clone();
        assert_eq!(next["holder"]["sid"].as_str(), Some(sid.as_str()), "{by}: {next}");
        assert_eq!(w.snapshot().session(&sid)["name"], "Footer fixes", "{by}: kept after the route");
    }
}

#[test]
fn a_wrong_ambiguous_or_taken_name_comes_back_to_the_lead_with_why() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    let a = second(&w, "Login work");
    let b = second(&w, "login work");
    let told = |line: &str| {
        let at = sent_to(&w, &l).len();
        ends(&w, &l, line);
        sent_to(&w, &l)[at..].join("\n")
    };
    let t = told("RENAME: Nobody here -> Footer fixes");
    assert!(t.contains("Refused: RENAME: Nobody here -> Footer fixes") && t.contains("no session on this Desk goes by Nobody here"), "{t}");
    let t = told("RENAME: Login work -> Footer fixes");
    assert!(t.contains("could be any of") && t.contains(&a[..8]) && t.contains(&b[..8]), "{t}");
    let held_name = w.snapshot().session(&h)["name"].as_str().unwrap_or_default().to_string();
    let t = told(&format!("RENAME: {} -> Login work", &a[..8]));
    assert!(t.contains("goes by Login work already") || t.contains("two sessions under one name"), "{t}");
    for sid in [&a, &b] {
        assert!(w.snapshot().session(sid)["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case("login work")), "nothing renamed");
    }
    assert_eq!(w.snapshot().session(&h)["name"].as_str().unwrap_or_default(), held_name);
    // By the start of its id, it's the one meant.
    let t = told(&format!("RENAME: {} -> Login form", &a[..8]));
    assert!(!t.contains("Refused"), "{t}");
    assert_eq!(w.snapshot().session(&a)["name"], "Login form");
}
