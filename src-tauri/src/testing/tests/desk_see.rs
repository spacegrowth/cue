//! An item's two lines (#382): what you'll see when it's done, in plain words (shown to you), and the technical check
//! (told only to the session doing it). Read from ITEM lines and the lead's SEE: lines; the lead asked for missing ones.

use super::desk::{desk, ends, holder, item, new_lead, sent_to};
use crate::desk::parse::{lines, Line};
use crate::testing::World;

#[test]
fn item_and_see_lines_are_read() {
    assert_eq!(
        lines("ITEM: bug | Header jumps | you’ll see: the header stays put | done when: scroll test passes"),
        vec![Line::Item { kind: "bug".into(), title: "Header jumps".into(), see: "the header stays put".into(), done_when: "scroll test passes".into(), why: String::new(), follows: String::new(), picked: String::new(), way: String::new(), from_loop: String::new(), checks: String::new(), about: String::new() }]
    );
    // A title that starts "See" stays the title.
    assert_eq!(
        lines("ITEM: task | See the logs | see: one list of logs"),
        vec![Line::Item { kind: "task".into(), title: "See the logs".into(), see: "one list of logs".into(), done_when: String::new(), why: String::new(), follows: String::new(), picked: String::new(), way: String::new(), from_loop: String::new(), checks: String::new(), about: String::new() }]
    );
    assert_eq!(
        lines("SEE: #12 | the header stays put | done when: scroll test passes\nSEE: #13 | you'll see: a green dot\nSEE: 14 | no hash"),
        vec![
            Line::See { id: "12".into(), see: "the header stays put".into(), done_when: "scroll test passes".into() },
            Line::See { id: "13".into(), see: "a green dot".into(), done_when: String::new() },
        ]
    );
}

#[test]
fn the_lead_is_asked_for_both_lines_and_gives_them_with_see() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    let it = w.hub().desk_add_with(&project, "", "header jumps", "", "", None, &[]).unwrap();
    w.advance(1000);
    let told = sent_to(&w, &l).pop().unwrap();
    assert!(told.contains("Give one missing its two lines both first: SEE:"), "{told}");
    ends(&w, &l, &format!("SEE: #{} | the header stays put when you scroll | done when: desk.spec scroll test passes", it.id));
    let d = desk(&w, &project);
    let got = item(&d, "header jumps");
    assert_eq!((got["see"].as_str(), got["done_when"].as_str()), (Some("the header stays put when you scroll"), Some("desk.spec scroll test passes")));
}

#[test]
fn the_session_doing_it_is_told_both_lines() {
    let it = crate::desk::DeskItem { id: "7".into(), kind: "bug".into(), title: "Header jumps".into(), see: "it stays put".into(), done_when: "scroll test passes".into(), ..Default::default() };
    let told = crate::desk::handed_words(&it, "", "");
    assert!(told.starts_with("Desk item #7 (bug): Header jumps\nYou'll see: it stays put\nDone when: scroll test passes"), "{told}");
}

#[test]
fn every_brief_says_what_to_test_as_its_desk_is_set() {
    let _w = World::new();
    let it = crate::desk::DeskItem { id: "7".into(), project: "p780".into(), kind: "task".into(), title: "Faster".into(), ..Default::default() };
    // A new Desk: every test (#780).
    let told = crate::desk::handed_words(&it, "", "");
    assert!(told.contains("\nTests: run the tests for what you change as you work, and the full suite before you say done.\n"), "{told}");
    // How to run commands so they don't stop on an Allow prompt (#1272): right after the tests line, once.
    assert!(told.contains("\nCommands: run one plain command at a time, and the project's own scripts, rather than chains"), "{told}");
    assert_eq!(told.matches("Commands:").count(), 1, "said once: {told}");
    // Only what changed (#778's rule), then with a full run before it lands: as the Desk's Tests setting is saved.
    crate::desk::lands::save("p780", crate::desk::lands::Place::Repo, &serde_json::json!({ "tests": "changed" })).unwrap();
    let told = crate::desk::handed_words(&it, "", "");
    assert!(told.contains("\nTests: run only the tests for the files you changed and for code that uses them, never the full suite.\n"), "{told}");
    crate::desk::lands::save("p780", crate::desk::lands::Place::Repo, &serde_json::json!({ "tests": "changed_full" })).unwrap();
    let told = crate::desk::handed_words(&it, "", "");
    assert!(told.contains("\nTests: while you work, run only the tests for the files you changed and for code that uses them. Run the full suite once, just before your DONE: your work lands from there.\n"), "{told}");
    assert_eq!(told.matches("Tests:").count(), 1, "said once: {told}");
    // None (#942): no tests, and Cue stops a test command.
    crate::desk::lands::save("p780", crate::desk::lands::Place::Repo, &serde_json::json!({ "tests": "none" })).unwrap();
    let told = crate::desk::handed_words(&it, "", "");
    assert!(told.contains("\nTests: don't run any tests for this item; Cue stops a test command on this Desk.\n"), "{told}");
    // Fixed choices: anything else is refused.
    assert!(crate::desk::lands::save("p780", crate::desk::lands::Place::Repo, &serde_json::json!({ "tests": "run npm test" })).is_err());
    // The rule is written in the routing rules doc too.
    let doc = include_str!("../../../../docs/desk-routing-rules.md");
    assert!(doc.contains("## Tests while you work"), "the doc lost its tests rule");
}

#[test]
fn an_item_you_add_keeps_what_youll_see() {
    let w = World::new();
    let it = w.hub().desk_add_with("web", "", "Header jumps", "it stays put", "", None, &[]).unwrap();
    assert_eq!((it.see.as_str(), it.done_when.as_str()), ("it stays put", ""));
}
