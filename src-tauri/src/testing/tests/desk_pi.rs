//! The Desk with Pi (#1683): a Claude lead hands an item to a new Pi (`agent: pi`); a hosted Pi starts with the lines
//! Cue reads (INBOX, DECIDED) and the project's skills; a Pi lead is shown as Pi, and a new lead for its Desk stays Pi.

use super::desk::{desk, ends, item, sent_to};
use crate::hosted::{Agent, HostedEvent};
use crate::testing::World;

/// A Desk run by a lead of `agent`: (Desk, lead), the lead at its prompt.
pub(super) fn desk_of(w: &World, agent: Agent) -> (String, String) {
    let r = crate::ipc::desk_start_with_agent(w.hub(), &w.home().to_string_lossy(), true, Some("Desk"), agent).unwrap();
    let (project, lead) = (r["id"].as_str().unwrap().to_string(), r["sid"].as_str().unwrap().to_string());
    let first = w.hosted.sent().into_iter().filter(|(s, _)| *s == lead).map(|(_, t)| t).next_back().unwrap_or_default();
    w.hosted_says(&lead, HostedEvent::Taken { text: first });
    ends(w, &lead, "I run the Desk now.");
    (project, lead)
}

#[test]
fn a_claude_lead_hands_an_item_to_a_new_pi_that_starts_with_cues_lines_and_the_skills() {
    let w = World::new();
    let (project, lead) = desk_of(&w, Agent::Claude);
    ends(&w, &lead, "ITEM: Typo in the footer\nROUTE: #new -> new | agent: pi | why: the user asked for Pi");
    w.settle();
    let d = desk(&w, &project);
    let it = item(&d, "Typo in the footer");
    assert_eq!(it["agent"], "pi", "{it}");
    let l = w.hosted.launched().pop().unwrap();
    assert_eq!(l.agent, Agent::Pi, "the new holder is Pi");
    let args = l.args.join(" ");
    assert!(args.contains("--model openai-codex/gpt-5.5"), "on ChatGPT, not the lead's Claude model: {args}");
    let prompt = l.args.windows(2).find(|a| a[0] == "--append-system-prompt").map(|a| a[1].clone()).unwrap_or_default();
    assert!(prompt.contains("INBOX: a few words | the message") && prompt.contains("DECIDED:"), "Cue's lines: {prompt}");
    assert!(!prompt.contains("Agent tool"), "no crew rules for Pi: {prompt}");
    assert!(l.args.windows(2).any(|a| a[0] == "--skill" && a[1] == ".claude/skills"), "the project's skills: {args}");

    // Without agent: the lead's own.
    ends(&w, &lead, "ITEM: Footer colour\nROUTE: #new -> new | why: small");
    w.settle();
    assert_eq!(w.hosted.launched().pop().unwrap().agent, Agent::Claude);
}

#[test]
fn agent_goes_only_with_a_new_session() {
    let w = World::new();
    let (_, lead) = desk_of(&w, Agent::Claude);
    ends(&w, &lead, "ITEM: Typo in the footer\nROUTE: #new -> me | agent: pi | why: small");
    w.settle();
    let said = sent_to(&w, &lead).last().cloned().unwrap_or_default();
    assert!(said.contains("Refused: agent: picks what a new session is, so it goes with -> new."), "{said}");
}

#[test]
fn a_pi_lead_is_shown_as_pi_and_a_new_lead_for_its_desk_stays_pi() {
    let w = World::new();
    let (project, lead) = desk_of(&w, Agent::Pi);
    assert_eq!(desk(&w, &project)["lead"]["harness"], "pi");
    assert_eq!(crate::desk::hub::lead::last_lead_agent(w.hub(), &project), Agent::Pi);
    let before = w.hosted.launched().len();
    crate::ipc::desk_set_lead_with(w.hub(), &project, None, true).unwrap();
    let launched = w.hosted.launched();
    assert!(launched.len() > before, "a new lead started");
    assert_eq!(launched.last().unwrap().agent, Agent::Pi, "Start a new lead keeps the Desk on Pi");
    assert_ne!(desk(&w, &project)["lead"]["sid"], lead);
}

/// A Pi lead has no system prompt of the Desk's rules (hub/hosted.rs hosted_skill): they go with its Desk block. After
/// it compacts, its next block carries them whole again, as its first did; between, a block of changes carries none.
#[test]
fn a_pi_lead_gets_its_full_rules_again_after_it_compacts() {
    let w = World::new();
    let (project, lead) = desk_of(&w, Agent::Pi);
    let whole_rules = "LOOP: <project>";
    let first = sent_to(&w, &lead).first().cloned().unwrap_or_default();
    assert!(first.contains(whole_rules), "its first message has the rules whole: {first}");
    // Your first message to it carries a block it then has (the Desk's hello isn't one: desk_summary notes nothing).
    let (yours, _) = w.hub().desk_block(&project, &lead, "", false, true);
    assert!(yours.contains(whole_rules), "the first block it's sent carries them: {yours}");
    // Something changes on the Desk: the next block says it, and only it.
    w.hub().desk_add(&project, "bug", "Header jumps", "", None).unwrap();
    let (between, _)= w.hub().desk_block(&project, &lead, "", false, true);
    assert!(between.contains("Header jumps"), "a block of changes, not an empty one: {between}");
    assert!(!between.contains(whole_rules), "a block of changes doesn't repeat them: {between}");

    w.advance(1000);
    w.hosted_says(&lead, HostedEvent::Compacting { done: false });
    w.hosted_says(&lead, HostedEvent::Compacting { done: true });
    w.advance(1000);
    let (after, _) = w.hub().desk_block(&project, &lead, "", false, true);
    assert!(after.contains(whole_rules), "after its compaction the rules come whole again: {after}");
}
