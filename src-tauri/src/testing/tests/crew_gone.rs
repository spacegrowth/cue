//! A Pi or Codex lead's crew member that ran out of usage or went silent (#2049, from #2045's report): its row says so
//! in a few words instead of "working", and its lead is told once. One really at work (a command running) never reads
//! as stuck.

use super::desk::sent_to;
use super::hosted::turn_ends;
use super::hosted_agents::started_as;
use crate::hosted::HostedEvent;
use crate::testing::{Transcript, World};
use serde_json::Value;

const MIN: u64 = 60_000;

fn row(w: &World, lead: &str, name: &str) -> Value {
    let team = w.snapshot().session(lead)["team"].as_array().cloned().unwrap_or_default();
    team.into_iter().find(|t| t["name"] == name).unwrap_or_else(|| panic!("no member {name}"))
}

/// Lead `lead` asks for member `name` and it starts: its session id.
fn member_started(w: &World, lead: &str, name: &str) -> String {
    turn_ends(w, lead, &format!("Splitting this.\nCREW: {name} | Build the parser."));
    w.settle();
    let sid = row(w, lead, name)["session"].as_str().unwrap().to_string();
    w.turn_starts(&sid);
    w.settle();
    sid
}

fn told(w: &World, lead: &str, words: &str) -> Vec<String> {
    sent_to(w, lead).into_iter().filter(|t| t.contains(words)).collect()
}

fn out_of_usage(agent: &str) {
    let w = World::new();
    let lead = started_as(&w, agent);
    let m = member_started(&w, &lead, "parser");
    let said = "You've hit your limit · resets 4:10am (America/Los_Angeles)";
    w.hosted_says(&m, HostedEvent::ApiError { error: "rate_limit".into(), text: said.into() });
    w.hosted_says(&m, HostedEvent::TurnEnded { text: said.into(), failed: true, cost_usd: 0.0, unprompted: false });
    w.settle();
    assert_eq!(w.snapshot().state(&m), "limited");
    let r = row(&w, &lead, "parser");
    assert_eq!(r["quiet"], "limited", "{agent}: its row says it's out of usage, not working: {r}");
    let t = told(&w, &lead, "out of usage");
    assert_eq!(t.len(), 1, "{agent}: its lead is told: {:?}", sent_to(&w, &lead));
    assert!(t[0].contains("parser"), "{}", t[0]);
}

#[test]
fn a_pi_leads_member_out_of_usage_says_so_and_its_lead_is_told() {
    out_of_usage("pi");
}

#[test]
fn a_codex_leads_member_out_of_usage_says_so_and_its_lead_is_told() {
    out_of_usage("codex");
}

/// Member `m` did `doing`, its conversation last written now.
fn does(w: &World, m: &str, doing: &str) {
    let log = w.hub().session_origin(m).unwrap().transcript_path;
    assert!(!log.is_empty(), "a member's conversation is read");
    Transcript::at(&log).assistant("On it.");
    w.hub().event(w.hub().session_origin(m).unwrap(), "doing", doing.into(), vec![], "");
    w.settle();
}

fn pass(w: &World, ms: u64) {
    w.advance(ms);
    w.tick(false);
}

#[test]
fn a_silent_member_reads_as_stuck_on_its_row_and_its_lead_is_told_once() {
    let w = World::new();
    let lead = started_as(&w, "pi");
    let m = member_started(&w, &lead, "parser");
    does(&w, &m, "Thinking…");
    pass(&w, 3 * MIN);
    assert_eq!(row(&w, &lead, "parser")["quiet"].as_str().unwrap_or(""), "");
    pass(&w, 15 * MIN);
    let r = row(&w, &lead, "parser");
    assert_eq!(r["quiet"], "stuck", "its row: {r}");
    assert_eq!(told(&w, &lead, "looks stuck").len(), 1, "{:?}", sent_to(&w, &lead));
    pass(&w, 5 * MIN);
    assert_eq!(told(&w, &lead, "looks stuck").len(), 1, "once a quiet spell");
    // It moves again: no longer stuck.
    does(&w, &m, "Editing parse.rs");
    pass(&w, 1000);
    assert_eq!(row(&w, &lead, "parser")["quiet"].as_str().unwrap_or(""), "");
}

#[test]
fn a_member_running_a_long_command_never_reads_as_stuck() {
    let w = World::new();
    let lead = started_as(&w, "codex");
    let m = member_started(&w, &lead, "parser");
    does(&w, &m, "Running: cargo test");
    pass(&w, 40 * MIN);
    assert_ne!(row(&w, &lead, "parser")["quiet"], "stuck");
    assert!(told(&w, &lead, "looks stuck").is_empty());
}
