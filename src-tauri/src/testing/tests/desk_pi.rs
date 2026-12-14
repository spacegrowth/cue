//! The Desk with Pi (#1683): a Claude lead hands an item to a new Pi (`agent: pi`); a hosted Pi starts with the lines
//! Cue reads (INBOX, DECIDED) and the project's skills; a Pi lead is shown as Pi, and a new lead for its Desk stays Pi.

use super::desk::{desk, ends, item, sent_to};
use crate::hosted::{Agent, HostedEvent};
use crate::testing::World;

/// A Desk run by a lead of `agent`: (Desk, lead), the lead at its prompt.
fn desk_of(w: &World, agent: Agent) -> (String, String) {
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
fn agent_goes_only_with_a_new_session_and_names_pi_or_claude() {
    let w = World::new();
    let (_, lead) = desk_of(&w, Agent::Claude);
    ends(&w, &lead, "ITEM: Typo in the footer\nROUTE: #new -> new | agent: codex | why: small");
    w.settle();
    let said = sent_to(&w, &lead).last().cloned().unwrap_or_default();
    assert!(said.contains("Refused: agent: is pi or claude, not codex."), "{said}");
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
