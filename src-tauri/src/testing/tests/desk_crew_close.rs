//! A Desk lead's crew member closed once its report reached its lead (#1954): its session goes (no idle session of
//! yours left behind), its row stays in its lead's crew, and the lead naming it again gets a new member. Leftovers
//! from before are closed by the crew tidy.

use super::desk::{ends, sent_to};
use super::hosted::turn_ends;
use crate::hosted::{Agent, HostedEvent};
use crate::testing::World;
use serde_json::Value;

/// A Pi Desk lead at its prompt: its session id.
fn desk_lead(w: &World) -> String {
    let r = crate::ipc::desk_start_with_agent(w.hub(), &w.home().to_string_lossy(), true, Some("Desk"), Agent::Pi).unwrap();
    let lead = r["sid"].as_str().unwrap().to_string();
    let first = w.hosted.sent().into_iter().filter(|(s, _)| *s == lead).map(|(_, t)| t).next_back().unwrap_or_default();
    w.hosted_says(&lead, HostedEvent::Taken { text: first });
    ends(w, &lead, "I run the Desk now.");
    lead
}

/// Lead `lead`'s crew rows named `name`.
fn rows(w: &World, lead: &str, name: &str) -> Vec<Value> {
    w.snapshot().session(lead)["team"].as_array().cloned().unwrap_or_default().into_iter().filter(|t| t["name"] == name).collect()
}

/// Lead `lead` starts member `name` and it reports `report`: its session id.
fn reported(w: &World, lead: &str, name: &str, report: &str) -> String {
    ends(w, lead, &format!("CREW: {name} | Have a look."));
    let m = rows(w, lead, name).last().unwrap()["session"].as_str().unwrap().to_string();
    w.turn_starts(&m);
    w.settle();
    turn_ends(w, &m, report);
    m
}

#[test]
fn a_desk_leads_member_is_closed_once_its_report_reached_its_lead_and_its_name_starts_a_new_one() {
    let w = World::new();
    let lead = desk_lead(&w);
    let m = reported(&w, &lead, "survey", "Files: a.rs.");
    assert!(sent_to(&w, &lead).iter().any(|t| t.contains("Your crew member survey finished")), "its report reached its lead first");
    w.advance(crate::hub::team::crew_close::CLOSE_AFTER_MS + 1_000);
    assert!(w.snapshot().find(&m).is_none(), "its session is closed: no session of yours left for it");
    let r = rows(&w, &lead, "survey");
    assert_eq!((r.len(), r[0]["state"].as_str(), r[0]["summary"].as_str()), (1, Some("done"), Some("Files: a.rs.")), "its row stays in its lead's crew");

    // Named again: a new member, as the closed one can't be told more.
    let m2 = reported(&w, &lead, "survey", "Files: b.rs.");
    assert_ne!(m2, m, "a new session");
    assert!(!sent_to(&w, &lead).iter().any(|t| t.contains("Refused: CREW: survey")), "{:?}", sent_to(&w, &lead));
}

#[test]
fn a_desk_leads_member_left_open_from_before_is_closed_by_the_crew_tidy_and_one_at_work_stays() {
    let w = World::new();
    let lead = desk_lead(&w);
    let m = reported(&w, &lead, "survey", "Files: a.rs.");
    ends(&w, &lead, "CREW: sizes | Which files are long?");
    let busy = rows(&w, &lead, "sizes")[0]["session"].as_str().unwrap().to_string();
    w.turn_starts(&busy);
    w.settle();
    // Its close at its turn's end never ran (a Cue from before this): the tidy closes it.
    w.hub().team_tidy();
    w.settle();
    assert!(w.snapshot().find(&m).is_none(), "the leftover is closed");
    assert!(w.snapshot().find(&busy).is_some(), "one at work isn't closed");
}

#[test]
fn a_member_of_a_lead_that_runs_no_desk_stays_open_for_its_fixes() {
    let w = World::new();
    let pi = super::hosted_agents::started_as(&w, "pi");
    turn_ends(&w, &pi, "Splitting this.\nCREW: parser | Build the parser.");
    w.settle();
    let m = rows(&w, &pi, "parser")[0]["session"].as_str().unwrap().to_string();
    w.turn_starts(&m);
    w.settle();
    turn_ends(&w, &m, "Built.");
    w.advance(crate::hub::team::crew_close::CLOSE_AFTER_MS + 1_000);
    w.hub().team_tidy();
    w.settle();
    assert!(w.snapshot().find(&m).is_some(), "Send fixes and Resume still go to it");
}
