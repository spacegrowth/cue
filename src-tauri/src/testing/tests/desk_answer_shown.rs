//! A finished question item's answer, readable from the Desk (#1584): its holder's last reply, cut to a few lines, in
//! the lead's finished notice, in SHOW: #id while it's to check, and on its Ready to check card in Activity. An item
//! with code to land is checked by trying it: its reply isn't repeated there.

use super::desk::{desk, ends, holder, item, new_lead, sent_to};
use crate::hosted::HostedEvent;
use crate::testing::{Transcript, World};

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
        // Raised afresh: the one its DONE raised is a quiet notice (#1866), let go once the lead's marks pass it.
        st.desk.item_mut(id).unwrap().fed.remove("finished");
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

/// A holder's finishing turn in several messages (progress notes on its way, then its final reply): the answer the
/// Desk shows is that last message alone, never the turn's first messages, in the feed line, SHOW: #id and the card.
#[test]
fn the_answer_is_the_finishing_turns_last_message_not_its_progress_notes() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    let title = "Why does the queue stall";
    ends(&w, &l, &format!("ITEM: task | {title}\nROUTE: #new -> cue-teams | why: it knows"));
    let id = item(&desk(&w, &project), title)["id"].as_str().unwrap().to_string();
    w.advance(1000);
    let brief = format!("Desk item #{id}: {title}");
    w.hosted_says(&h, HostedEvent::Taken { text: brief.clone() });
    w.settle();
    w.advance(1000);
    // Its turn as its transcript has it: three progress notes on its way, then its final reply.
    let notes = ["Looking at the queue's tick first.", "Reading the store's wait list now.", "Running the queue tests."];
    let last = format!("{REPLY}\nDONE: #{id}");
    let log = w.hub().session_origin(&h).unwrap().transcript_path;
    let t = Transcript::at(&log);
    t.prompt(&brief);
    for n in notes {
        t.assistant(n);
    }
    t.final_reply(&last).turn_end();
    ends(&w, &h, &last);

    let words = check_row(&w, &project, &id);
    assert!(words.contains("Its answer:\nThe tick counts a retry as busy."), "starts with the final reply: {words}");
    assert!(words.contains("A test needs a store with a wait."), "{words}");
    assert!(!words.contains("Fifth line"), "cut to a few lines: {words}");
    for n in notes {
        assert!(!words.contains(n), "no progress note: {words}");
    }

    w.hub().write(|st| st.desk.item_mut(&id).unwrap().state = "to_check".into());
    ends(&w, &l, &format!("SHOW: #{id}"));
    let shown = sent_to(&w, &l).into_iter().rev().find(|t| t.contains("in full, as you asked")).unwrap_or_default();
    assert!(shown.contains("its answer: \"The tick counts a retry as busy."), "{shown}");
    assert!(notes.iter().all(|n| !shown.contains(n)), "{shown}");

    let d = desk(&w, &project);
    let card = d["checks"].as_array().unwrap().iter().find(|c| c["id"] == id.as_str()).cloned().unwrap_or_default();
    let answer = card["answer"].as_str().unwrap_or("");
    assert!(answer.starts_with("The tick counts a retry as busy.\nSo a lost retry"), "{card}");
    assert!(notes.iter().all(|n| !answer.contains(n)), "{card}");
    // Its Thread on the item's page still has the whole turn.
    let said = w.hub().read(|st| st.desk.item(&id).map(|i| i.said.last().map(|s| s.text.clone()).unwrap_or_default()).unwrap_or_default());
    assert!(said.contains(notes[0]) && said.contains("Sixth line"), "{said}");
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
