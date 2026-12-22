//! Crew for Pi and Codex (#1711): a lead's `CREW:` line starts a member as a session of its own (same agent, same
//! folder), shown in its lead's crew; the member's reply goes back to its lead when its turn ends (no card of yours);
//! `CREW TO:` tells it more; `CREW STOP:` or the drawer's Stop stops it. A Pi Desk lead's lines count too; a Claude
//! session's never do.

use super::desk::{ends, sent_to};
use super::hosted::turn_ends;
use super::hosted_agents::started_as;
use crate::hosted::{Agent, HostedEvent};
use crate::testing::World;
use serde_json::Value;

/// Lead `lead`'s crew rows.
fn crew(w: &World, lead: &str) -> Vec<Value> {
    w.snapshot().session(lead)["team"].as_array().cloned().unwrap_or_default()
}

fn row(w: &World, lead: &str, name: &str) -> Value {
    crew(w, lead).into_iter().find(|t| t["name"] == name).unwrap_or_else(|| panic!("no member {name} in {:?}", crew(w, lead)))
}

/// Lead `lead` asks for member `name` and it starts: its session id.
fn member_started(w: &World, lead: &str, name: &str, what: &str) -> String {
    turn_ends(w, lead, &format!("Splitting this.\nCREW: {name} | {what}"));
    w.settle();
    let sid = row(w, lead, name)["session"].as_str().unwrap().to_string();
    w.turn_starts(&sid);
    w.settle();
    sid
}

/// A lead of `agent`, a member started, at work, hearing back, told more, and stopped: from first line to last.
fn a_member_starts_reports_and_stops(agent: &str, program: Agent) {
    let w = World::new();
    let lead = started_as(&w, agent);
    let launched = w.hosted.launched().len();
    let m = member_started(&w, &lead, "parser", "Build the parser in src/parse.rs. Don't commit.");

    // Started as a session of its own: the lead's agent, its folder, with its part.
    let l = w.hosted.launched();
    assert_eq!(l.len(), launched + 1, "one new session");
    assert_eq!(l.last().unwrap().agent, program);
    let first = w.hosted.sent().into_iter().find(|(s, _)| *s == m).map(|(_, t)| t).unwrap_or_default();
    assert!(first.contains("crew member \"parser\"") && first.contains("Build the parser in src/parse.rs."), "its brief: {first}");
    assert_eq!(w.snapshot().session(&m)["cwd"], w.snapshot().session(&lead)["cwd"], "in its lead's folder");
    let r = row(&w, &lead, "parser");
    assert_eq!((r["state"].as_str(), r["agent_id"].as_str()), (Some("working"), Some(m.as_str())), "{r}");

    // Its step shows on its row while it works.
    w.hub().event(w.hub().session_origin(&m).unwrap(), "doing", "Running: cargo test".into(), vec![], "");
    w.settle();
    assert_eq!(row(&w, &lead, "parser")["step"], "Running: cargo test");

    // Its turn ends: its reply goes to its lead, its row is done, and the turn is its lead's, not a card of yours.
    let before = sent_to(&w, &lead).len();
    turn_ends(&w, &m, "Parser built in src/parse.rs; tests pass.");
    let r = row(&w, &lead, "parser");
    assert_eq!((r["state"].as_str(), r["summary"].as_str()), (Some("done"), Some("Parser built in src/parse.rs; tests pass.")), "{r}");
    let told = sent_to(&w, &lead);
    assert_eq!(told.len(), before + 1, "its reply went to its lead: {told:?}");
    assert!(told.last().unwrap().contains("Your crew member parser finished") && told.last().unwrap().contains("tests pass."), "{told:?}");
    assert!(w.snapshot().cards_of(&m).is_empty(), "no card of yours for its turn");
    assert!(w.snapshot().session(&m)["driven_by"].as_str().unwrap_or("").starts_with("its lead"), "it waits on its lead");

    // Told more: at work again, the message in its session.
    turn_ends(&w, &lead, "CREW TO: parser | Also handle tabs.");
    w.settle();
    assert_eq!(w.hosted.sent().last(), Some(&(m.clone(), "Also handle tabs.".to_string())));
    assert_eq!(row(&w, &lead, "parser")["state"], "working");
    w.turn_starts(&m);
    w.settle();

    // Stopped by its lead: its turn stopped, its row says so, and nothing goes back as a reply.
    turn_ends(&w, &lead, "CREW STOP: parser");
    w.settle();
    assert!(w.hosted.interrupted().contains(&m), "its turn stopped: {:?}", w.hosted.interrupted());
    let r = row(&w, &lead, "parser");
    assert_eq!((r["state"].as_str(), r["summary"].as_str()), (Some("stopped"), Some("Stopped by its lead")), "{r}");

    // A second member, stopped from the crew drawer: its lead is told.
    let m2 = member_started(&w, &lead, "tests", "Write tests for the parser.");
    let r = w.hub().team_action(&lead, &m2, "stop").unwrap();
    assert_eq!(r, "Stopped tests");
    assert!(w.hosted.interrupted().contains(&m2));
    assert!(sent_to(&w, &lead).last().unwrap().contains("Your crew member tests was stopped by the user"));
}

#[test]
fn a_pi_lead_starts_hears_from_and_stops_a_crew_member() {
    a_member_starts_reports_and_stops("pi", Agent::Pi);
}

#[test]
fn a_codex_lead_starts_hears_from_and_stops_a_crew_member() {
    a_member_starts_reports_and_stops("codex", Agent::Codex);
}

#[test]
fn what_cue_cant_do_is_said_back_and_a_claude_sessions_lines_start_nothing() {
    let w = World::new();
    let pi = started_as(&w, "pi");
    turn_ends(&w, &pi, "CREW TO: ghost | hello\nCREW STOP: ghost");
    w.settle();
    let said = sent_to(&w, &pi).last().cloned().unwrap_or_default();
    assert!(said.contains("Refused: CREW TO: ghost: no crew member") && said.contains("Refused: CREW STOP: ghost"), "{said}");
    member_started(&w, &pi, "parser", "Build it.");
    turn_ends(&w, &pi, "CREW: parser | Build it again.");
    w.settle();
    assert!(sent_to(&w, &pi).last().unwrap().contains("it's at work already"), "one member a name");
    assert_eq!(crew(&w, &pi).len(), 1);

    let claude = started_as(&w, "claude");
    let launched = w.hosted.launched().len();
    turn_ends(&w, &claude, "CREW: parser | Build it.");
    w.settle();
    assert_eq!(w.hosted.launched().len(), launched, "Claude has its Agent tool: its lines start nothing");
    assert!(crew(&w, &claude).is_empty());
}

#[test]
fn pi_and_codex_start_with_the_crew_lines_and_codex_gets_them_as_its_instructions() {
    let w = World::new();
    started_as(&w, "pi");
    let l = w.hosted.launched().pop().unwrap();
    let prompt = l.args.windows(2).find(|a| a[0] == "--append-system-prompt").map(|a| a[1].clone()).unwrap_or_default();
    assert!(prompt.contains("CREW: <short-name>") && prompt.contains("CREW STOP: <name>"), "{prompt}");
    started_as(&w, "codex");
    let l = w.hosted.launched().pop().unwrap();
    let dev = l.args.windows(2).find(|a| a[0] == "-c" && a[1].starts_with("developer_instructions=")).map(|a| a[1].clone()).unwrap_or_default();
    assert!(dev.contains("CREW: <short-name>") && dev.contains("INBOX:"), "{:?}", l.args);
}

#[test]
fn a_pi_desk_lead_can_start_a_crew_member_and_hears_its_reply() {
    let w = World::new();
    let r = crate::ipc::desk_start_with_agent(w.hub(), &w.home().to_string_lossy(), true, Some("Desk"), Agent::Pi).unwrap();
    let lead = r["sid"].as_str().unwrap().to_string();
    let first = w.hosted.sent().into_iter().filter(|(s, _)| *s == lead).map(|(_, t)| t).next_back().unwrap_or_default();
    w.hosted_says(&lead, HostedEvent::Taken { text: first });
    ends(&w, &lead, "I run the Desk now.");
    ends(&w, &lead, "CREW: survey | List the open items' files.");
    w.settle();
    let m = row(&w, &lead, "survey")["session"].as_str().unwrap().to_string();
    assert_eq!(w.hosted.launched().last().unwrap().agent, Agent::Pi);
    w.turn_starts(&m);
    turn_ends(&w, &m, "Files: a.rs, b.rs.");
    assert_eq!(row(&w, &lead, "survey")["state"], "done");
    assert!(sent_to(&w, &lead).iter().any(|t| t.contains("Your crew member survey finished") && t.contains("Files: a.rs, b.rs.")));
}
