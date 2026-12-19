//! Settings → Chat → How they write (#1741, reply_style.rs): Short, Short + full or Full, for every session and Desk
//! lead. A Desk lead is told in the Desk block of its next message; Claude Code by its prompt hook; a finished item's
//! answer and what's read aloud take a reply's short lines.

use super::desk::{desk, ends, holder, item, new_lead, sent_to};
use crate::hosted::HostedEvent;
use crate::reply_style::{FOLD, FOLD_LEAD, FULL_LEAD, SHORT, SHORT_LEAD};
use crate::testing::World;
use serde_json::json;

fn set(style: &str) {
    crate::config::set("reply.style", json!(style)).unwrap();
}

/// What lead `l` of `project` is sent with your message `text` in its chat, from its Desk block on.
fn told(w: &World, project: &str, l: &str, text: &str) -> String {
    crate::ipc::desk_send_with(w.hub(), project, text).unwrap();
    w.settle();
    sent_to(w, l).into_iter().rev().find(|t| t.contains(text)).unwrap_or_default()
}

#[test]
fn a_desk_lead_is_told_each_choice_in_the_desk_block_of_its_next_message() {
    let w = World::new();
    let (_h, project) = holder(&w);
    let l = new_lead(&w, &project);
    set("fold");
    let fold = told(&w, &project, &l, "where are we?");
    assert!(fold.contains(FOLD_LEAD), "Short + full, in its block: {fold}");
    assert!(crate::desk::without_block(&fold).trim() == "where are we?", "in the block, not after your words: {fold}");
    ends(&w, &l, "All quiet.");

    set("short");
    let short = told(&w, &project, &l, "and now?");
    assert!(short.contains(SHORT_LEAD) && !short.contains(FOLD_LEAD), "the change goes with the next message: {short}");
    ends(&w, &l, "Still quiet.");

    set("full");
    let full = told(&w, &project, &l, "tell me everything");
    assert!(full.contains(FULL_LEAD) && !full.contains(SHORT_LEAD), "Full is said too, so Short ends: {full}");
    assert!(crate::desk::LEAD_SKILL.contains("How you write line of your Desk block"), "the lead's rules point at it");
    set("fold");
}

#[test]
fn claude_codes_prompt_hook_adds_the_words_but_not_to_a_desk_leads_message() {
    let _w = World::new();
    set("short");
    assert_eq!(crate::reply_style::prompt_style("fix the header"), Some(SHORT));
    assert_eq!(crate::reply_style::prompt_style("<desk id=\"d\">\nlines\n</desk>\n\nfix it"), None, "its Desk block says it");
    set("fold");
    assert_eq!(crate::reply_style::prompt_style("fix the header"), Some(FOLD));
    set("full");
    assert_eq!(crate::reply_style::prompt_style("fix the header"), None, "Full: nothing added");
    // With a voice message's line: one context, a paragraph each.
    assert_eq!(crate::reply_style::added_context(Some("(Voice)"), Some(SHORT)), Some(format!("(Voice)\n\n{SHORT}")));
    assert_eq!(crate::reply_style::added_context(None, None), None);
    set("fold");
}

#[test]
fn a_finished_tasks_answer_on_the_desk_is_its_short_lines() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    ends(&w, &l, "ITEM: task | Why does the retry stall\nROUTE: #new -> cue-teams | why: it knows");
    let id = item(&desk(&w, &project), "Why does the retry stall")["id"].as_str().unwrap().to_string();
    w.advance(1000);
    w.hosted_says(&h, HostedEvent::Taken { text: format!("Desk item #{id}: Why does the retry stall") });
    w.settle();
    w.advance(1000);
    ends(&w, &h, &format!("A lost retry never runs again.\nThe fix is one line.\n<!-- full reply -->\nThe tick counts a retry as busy, so…\nDONE: #{id}"));
    w.hub().write(|st| st.desk.item_mut(&id).unwrap().state = "to_check".into());
    let d = desk(&w, &project);
    let card = d["checks"].as_array().unwrap().iter().find(|c| c["id"] == id.as_str()).cloned().unwrap_or_default();
    let answer = card["answer"].as_str().unwrap_or("");
    assert!(answer.starts_with("A lost retry never runs again.\nThe fix is one line."), "{card}");
    assert!(!answer.contains("full reply") && !answer.contains("counts a retry"), "the short lines, the marker never: {card}");
    assert!(answer.ends_with(" …"), "more folded under them: {answer}");
}
