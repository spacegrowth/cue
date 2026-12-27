//! What you asked the Desk lead comes back to your chat when it checks with its crew (#2027, on #1624's tags and
//! #1864's crew): a member's report, its report after CREW TO, its stop past ten minutes, by you or as its session
//! ended, and two members at once for two questions each carry the question they serve; crew the lead started by
//! itself stays Activity's.

use super::desk::{ends, sent_to};
use super::hosted::turn_ends;
use crate::hosted::{Agent, HostedEvent};
use crate::testing::World;
use serde_json::{json, Value};

/// A Pi Desk on the World's repository, its lead at its prompt: (Desk id, lead).
pub(super) fn pi_desk(w: &World) -> (String, String) {
    let r = crate::ipc::desk_start_with_agent(w.hub(), &w.home().to_string_lossy(), true, Some("Desk"), Agent::Pi).unwrap();
    let lead = r["sid"].as_str().unwrap().to_string();
    let first = w.hosted.sent().into_iter().filter(|(s, _)| *s == lead).map(|(_, t)| t).next_back().unwrap_or_default();
    w.hosted_says(&lead, HostedEvent::Taken { text: first });
    ends(w, &lead, "I run the Desk now.");
    (r["id"].as_str().unwrap().to_string(), lead)
}

/// Session `sid`'s reply `text` as stamped: (who it answers, the requests it serves).
pub(super) fn stamp_of(w: &World, sid: &str, text: &str) -> (Value, Vec<u64>) {
    let s = w.snapshot();
    let thread = s.session(sid)["thread"].as_array().cloned().unwrap_or_default();
    let e = thread.iter().rev().find(|e| e["role"] == "agent" && e["text"] == text).cloned().unwrap_or_else(|| panic!("no reply {text}: {thread:?}"));
    (e["answers"].clone(), e["reqs"].as_array().cloned().unwrap_or_default().iter().filter_map(Value::as_u64).collect())
}

/// Session `sid`'s turn ends saying `text`: who that reply answers.
pub(super) fn says(w: &World, sid: &str, text: &str) -> Value {
    ends(w, sid, text);
    stamp_of(w, sid, text).0
}

/// Cue's last message to `sid` holding `has` is taken as its next turn starts.
pub(super) fn takes(w: &World, sid: &str, has: &str) {
    takes_new(w, sid, 0, has);
}

/// `takes`, of the messages Cue sent `sid` from its `from`th on (`sent_to(w, sid).len()` before what sends it).
pub(super) fn takes_new(w: &World, sid: &str, from: usize, has: &str) {
    let told = sent_to(w, sid).into_iter().skip(from).rev().find(|t| t.contains(has)).unwrap_or_else(|| panic!("nothing new with {has:?} sent: {:?}", sent_to(w, sid).into_iter().skip(from).collect::<Vec<_>>()));
    w.advance(1000);
    w.hosted_says(sid, HostedEvent::Taken { text: told });
    w.settle();
}

/// The request your message `text` to lead `lead` opened: its moment in the lead's thread.
pub(super) fn yours(w: &World, lead: &str, text: &str) -> u64 {
    let s = w.snapshot();
    let thread = s.session(lead)["thread"].as_array().cloned().unwrap_or_default();
    thread.iter().rev().find(|e| e["role"] == "you" && e["cue"] != true && e["text"].as_str().is_some_and(|t| t.trim_end().ends_with(text))).and_then(|e| e["at_ms"].as_u64()).unwrap_or_else(|| panic!("no message {text}: {thread:?}"))
}

/// Lead `lead`'s crew row named `name`.
fn row(w: &World, lead: &str, name: &str) -> Value {
    let team = w.snapshot().session(lead)["team"].as_array().cloned().unwrap_or_default();
    team.into_iter().rev().find(|t| t["name"] == name).unwrap_or_else(|| panic!("no member {name}"))
}

/// You ask lead `lead` of `desk` `q`, and it answers with a CREW line for member `name`: its session, at work.
fn asks_crew(w: &World, desk: &str, lead: &str, q: &str, name: &str) -> String {
    super::desk_unstick::you_write(w, desk, lead, q);
    assert_eq!(says(w, lead, &format!("Let me check.\nCREW: {name} | Find out: {q}")), json!("you"));
    let m = row(w, lead, name)["session"].as_str().unwrap().to_string();
    w.turn_starts(&m);
    w.settle();
    m
}

#[test]
fn a_crew_members_report_on_your_question_comes_back_to_your_chat() {
    let w = World::new();
    let (desk, lead) = pi_desk(&w);
    let m = asks_crew(&w, &desk, &lead, "Which file holds the footer?", "look");
    turn_ends(&w, &m, "footer.rs");
    takes(&w, &lead, "Your crew member look finished");
    assert_eq!(says(&w, &lead, "The footer is in footer.rs."), json!("you"), "the answer is in your chat");
}

#[test]
fn a_report_after_crew_to_comes_back_to_your_chat() {
    let w = World::new();
    let (desk, lead) = pi_desk(&w);
    let m = asks_crew(&w, &desk, &lead, "Which file holds the footer?", "look");
    turn_ends(&w, &m, "footer.rs");
    takes(&w, &lead, "Your crew member look finished");
    ends(&w, &lead, "It's footer.rs.");
    // Your next question goes to the same member with CREW TO.
    super::desk_unstick::you_write(&w, &desk, &lead, "And the header?");
    assert_eq!(says(&w, &lead, "Asking it.\nCREW TO: look | And the header?"), json!("you"));
    w.turn_starts(&m);
    w.settle();
    turn_ends(&w, &m, "header.rs");
    takes(&w, &lead, "Its reply:\n\nheader.rs");
    assert_eq!(says(&w, &lead, "The header is in header.rs."), json!("you"));
}

#[test]
fn a_member_stopped_past_ten_minutes_says_so_in_your_chat() {
    let w = World::new();
    let (desk, lead) = pi_desk(&w);
    let now = crate::clock::now_ms();
    asks_crew(&w, &desk, &lead, "Which tests are slow?", "slow");
    w.hub().crew_overtime_check(now + crate::hub::team::members::DESK_CREW_MS + 60_000);
    takes(&w, &lead, "ran past its 10 minutes");
    assert_eq!(says(&w, &lead, "My check ran too long; I'll file an item for it."), json!("you"));
}

#[test]
fn a_member_you_stopped_says_so_in_your_chat() {
    let w = World::new();
    let (desk, lead) = pi_desk(&w);
    asks_crew(&w, &desk, &lead, "Which tests are slow?", "slow");
    let call = row(&w, &lead, "slow")["call"].as_str().unwrap().to_string();
    w.hub().team_action(&lead, &call, "stop").unwrap();
    w.settle();
    takes(&w, &lead, "was stopped by the user");
    assert_eq!(says(&w, &lead, "Stopped: no answer on the slow tests."), json!("you"));
}

#[test]
fn a_member_whose_session_ended_says_so_in_your_chat() {
    let w = World::new();
    let (desk, lead) = pi_desk(&w);
    let m = asks_crew(&w, &desk, &lead, "Which tests are slow?", "slow");
    w.hosted_says(&m, HostedEvent::Exited { code: Some(1), during_turn: true, last_words: String::new() });
    w.settle();
    assert_ne!(row(&w, &lead, "slow")["state"], "working");
    takes(&w, &lead, "Your crew member slow");
    assert_eq!(says(&w, &lead, "My check stopped before it answered."), json!("you"), "the lead hears, and says so to you");
}

#[test]
fn two_members_at_once_each_carry_the_question_they_answer() {
    let w = World::new();
    let (desk, lead) = pi_desk(&w);
    let a = asks_crew(&w, &desk, &lead, "Which file holds the footer?", "foot");
    let qa = yours(&w, &lead, "Which file holds the footer?");
    let b = asks_crew(&w, &desk, &lead, "Which file holds the header?", "head");
    let qb = yours(&w, &lead, "Which file holds the header?");
    turn_ends(&w, &b, "header.rs");
    takes(&w, &lead, "Your crew member head finished");
    ends(&w, &lead, "The header is in header.rs.");
    assert_eq!(stamp_of(&w, &lead, "The header is in header.rs."), (json!("you"), vec![qb]), "the header question only");
    turn_ends(&w, &a, "footer.rs");
    takes(&w, &lead, "Your crew member foot finished");
    ends(&w, &lead, "The footer is in footer.rs.");
    assert_eq!(stamp_of(&w, &lead, "The footer is in footer.rs."), (json!("you"), vec![qa]), "the footer question only");
}

#[test]
fn crew_the_lead_started_by_itself_reports_to_activity() {
    let w = World::new();
    let (_, lead) = pi_desk(&w);
    ends(&w, &lead, "CREW: tidy | List the stale branches.");
    let m = row(&w, &lead, "tidy")["session"].as_str().unwrap().to_string();
    w.turn_starts(&m);
    w.settle();
    turn_ends(&w, &m, "None.");
    takes(&w, &lead, "Your crew member tidy finished");
    assert_eq!(says(&w, &lead, "No stale branches."), json!("cue"), "Activity's");
}
