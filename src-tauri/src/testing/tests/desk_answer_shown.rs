//! A finished question item's answer, readable from the Desk (#1584): its holder's last reply, cut to a few lines, in
//! the lead's finished notice, in SHOW: #id while it's to check, and on its Ready to check card in Activity. An item
//! with code to land is checked by trying it: its reply isn't repeated there.

use super::desk::{desk, ends, holder, item, new_lead, sent_to};
use crate::hosted::HostedEvent;
use crate::testing::World;

/// The holder's reply: six lines, so the cut shows.
const REPLY: &str = "The tick counts a retry as busy.\nSo a lost retry never runs again.\nThe fix is one line in the tick.\nA test needs a store with a wait.\nFifth line, left out.\nSixth line, left out.";

/// Item `title` of kind `kind` routed by lead `l` to holder `h`, taken, and said DONE with `REPLY`: its id.
/// `files`: its own files, as its holder's edits would give it.
fn done_with_reply(w: &World, h: &str, l: &str, project: &str, kind: &str, title: &str, files: &[&str]) -> String {
    ends(w, l, &format!("ITEM: {kind} | {title}\nROUTE: #new -> cue-teams | why: it knows"));
    let id = item(&desk(w, project), title)["id"].as_str().unwrap().to_string();
    w.advance(1000);
    w.hosted_says(h, HostedEvent::Taken { text: format!("Desk item #{id}: {title}") });
    w.settle();
    w.hub().write(|st| st.desk.item_mut(&id).unwrap().files = files.iter().map(|f| f.to_string()).collect());
    w.advance(1000);
    ends(w, h, &format!("{REPLY}\nDONE: #{id}"));
    id
}

/// The finished row the lead is told of item `id` once it's ready for the check.
fn check_row(w: &World, project: &str, id: &str) -> String {
    w.hub().write(|st| {
        crate::desk::hub::lead::feed::finished(st, id, "check", 0);
        st.desk.feed.get(project).and_then(|f| f.rows.iter().rev().find(|r| r.item == id && r.key.starts_with("check:"))).map(|r| r.words.clone()).unwrap_or_default()
    })
}

#[test]
fn the_feed_line_for_a_finished_task_item_carries_its_reply() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    let id = done_with_reply(&w, &h, &l, &project, "task", "Why does the retry stall", &[]);
    let words = check_row(&w, &project, &id);
    assert!(words.contains("ready for the owner's check"), "{words}");
    for line in ["The tick counts a retry as busy.", "A test needs a store with a wait."] {
        assert!(words.contains(line), "its reply's first lines: {words}");
    }
    assert!(!words.contains("Fifth line"), "cut to a few lines: {words}");
    assert!(!words.contains("DONE:"), "the Desk's own lines left out: {words}");

    // SHOW: #id while it's to check: its answer with it.
    w.hub().write(|st| st.desk.item_mut(&id).unwrap().state = "to_check".into());
    ends(&w, &l, &format!("SHOW: #{id}"));
    let shown = sent_to(&w, &l).into_iter().rev().find(|t| t.contains("in full, as you asked")).unwrap_or_default();
    assert!(shown.contains("its answer: \"The tick counts a retry as busy."), "{shown}");
    assert!(!shown.contains("Fifth line"), "{shown}");

    // Its Ready to check card: the same first lines, on its own lines.
    let d = desk(&w, &project);
    let card = d["checks"].as_array().unwrap().iter().find(|c| c["id"] == id.as_str()).cloned().unwrap_or_default();
    let answer = card["answer"].as_str().unwrap_or("");
    assert!(answer.starts_with("The tick counts a retry as busy.\nSo a lost retry"), "{card}");
    assert!(!answer.contains("Fifth line"), "{card}");
}

#[test]
fn a_finished_bug_item_with_files_is_told_without_its_reply() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    let id = done_with_reply(&w, &h, &l, &project, "bug", "Header jumps", &["ui/header.js"]);
    let words = check_row(&w, &project, &id);
    assert!(words.contains("ready for the owner's check") && !words.contains("The tick counts"), "{words}");
    let d = desk(&w, &project);
    let card = d["checks"].as_array().unwrap().iter().find(|c| c["id"] == id.as_str()).cloned().unwrap_or_default();
    assert!(card["answer"].as_str().unwrap_or("").is_empty(), "{card}");
}
