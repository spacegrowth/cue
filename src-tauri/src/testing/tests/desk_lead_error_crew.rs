//! A hosted Desk lead whose turn ends on an API error just after a crew member's
//! report reached it (#2043): the report isn't lost with the turn, it's handed to the lead again, and what you asked
//! the lead stays open, so its answer once it's back still comes to your chat. For want of a connection its turn isn't
//! over (#2126): it waits, and goes on with the report it has.

use super::desk::{holder, new_lead, sent_to};
use super::desk_answers_crew::{says, stamp_of, takes, takes_new, yours};
use super::hosted::turn_ends;
use crate::hosted::HostedEvent;
use crate::testing::World;
use serde_json::{json, Value};

/// Lead `lead`'s crew row named `name`: its session.
fn member(w: &World, lead: &str, name: &str) -> String {
    let team = w.snapshot().session(lead)["team"].as_array().cloned().unwrap_or_default();
    let row: Value = team.into_iter().rev().find(|t| t["name"] == name).unwrap_or_else(|| panic!("no member {name}"));
    row["session"].as_str().unwrap().to_string()
}

/// A Claude lead's Desk: (project, lead).
fn claude_desk(w: &World) -> (String, String) {
    let (_, project) = holder(w);
    let l = new_lead(w, &project);
    (project, l)
}

/// You ask lead `lead` `q`; it answers with `lines` (CREW lines for `names`): each member's session, at work.
fn asks_crew(w: &World, project: &str, lead: &str, q: &str, lines: &str, names: &[&str]) -> Vec<String> {
    super::desk_unstick::you_write(w, project, lead, q);
    assert_eq!(says(w, lead, &format!("Let me check.\n{lines}")), json!("you"));
    names
        .iter()
        .map(|n| {
            let m = member(w, lead, n);
            w.turn_starts(&m);
            w.settle();
            m
        })
        .collect()
}

/// Lead `lead`'s turn, on a crew report it took, gives up for want of a connection.
fn errs(w: &World, lead: &str) {
    errs_on(w, lead, "API Error: Connection refused");
}

/// The same, on an error of its own.
fn fails(w: &World, lead: &str) {
    errs_on(w, lead, "API Error: 400 messages: bad request");
}

fn errs_on(w: &World, lead: &str, said: &str) {
    w.hosted_says(lead, HostedEvent::ApiError { error: "server_error".into(), text: said.into() });
    w.hosted_says(lead, HostedEvent::TurnEnded { text: said.into(), failed: true, cost_usd: 0.0, unprompted: false });
    w.settle();
}

/// The crew report the failed turn took is sent to the lead again, once; taken, the lead's answer to it is your
/// chat's and serves your question.
#[test]
fn a_crew_report_before_an_api_error_goes_to_the_lead_again() {
    let w = World::new();
    let (project, l) = claude_desk(&w);
    let q = "Which file holds the footer?";
    let m = asks_crew(&w, &project, &l, q, &format!("CREW: look | Find out: {q}"), &["look"]).remove(0);
    let tag = yours(&w, &l, q);
    turn_ends(&w, &m, "footer.rs");
    takes(&w, &l, "Your crew member look finished");
    let before = sent_to(&w, &l).len();
    fails(&w, &l);
    let chat = w.snapshot().card(&l)["message"].as_str().unwrap_or_default().to_string();
    assert!(chat.contains("Stopped on an error"), "its chat says the error: {chat}");
    let again = sent_to(&w, &l).into_iter().skip(before).filter(|t| t.contains("Your crew member look finished")).count();
    assert_eq!(again, 1, "the report goes to the lead again, once: {:?}", sent_to(&w, &l));
    takes_new(&w, &l, before, "Your crew member look finished");
    assert_eq!(says(&w, &l, "The footer is in footer.rs."), json!("you"), "the answer is in your chat");
    assert_eq!(stamp_of(&w, &l, "The footer is in footer.rs.").1, vec![tag], "it serves your question");
}

/// An error that comes again on the report sent again: it isn't sent a third time.
#[test]
fn a_crew_report_is_sent_again_only_once() {
    let w = World::new();
    let (project, l) = claude_desk(&w);
    let m = asks_crew(&w, &project, &l, "Which file?", "CREW: look | Find out which file.", &["look"]).remove(0);
    turn_ends(&w, &m, "footer.rs");
    takes(&w, &l, "Your crew member look finished");
    let before = sent_to(&w, &l).len();
    fails(&w, &l);
    takes_new(&w, &l, before, "Your crew member look finished");
    let after = sent_to(&w, &l).len();
    fails(&w, &l);
    assert_eq!(sent_to(&w, &l).len(), after, "nothing sent a third time: {:?}", sent_to(&w, &l));
}

/// No connection: the report isn't sent into the drop. Sent on once it's back, its answer is your chat's and serves your
/// question.
#[test]
fn a_crew_report_taken_before_the_connection_went_is_answered_once_its_back() {
    let w = World::new();
    let (project, l) = claude_desk(&w);
    let q = "Which file holds the footer?";
    let m = asks_crew(&w, &project, &l, q, &format!("CREW: look | Find out: {q}"), &["look"]).remove(0);
    let tag = yours(&w, &l, q);
    turn_ends(&w, &m, "footer.rs");
    takes(&w, &l, "Your crew member look finished");
    let before = sent_to(&w, &l).len();
    errs(&w, &l);
    w.net.is("", crate::reach::Reach::Offline);
    super::drops::goes_by(&w, 5 * 60_000);
    assert_eq!(sent_to(&w, &l).len(), before, "nothing sent into the drop: {:?}", &sent_to(&w, &l)[before..]);
    w.net.is("", crate::reach::Reach::Up);
    super::drops::goes_by(&w, 75_000);
    takes_new(&w, &l, before, crate::sessions::no_link::CARRY_ON);
    assert_eq!(says(&w, &l, "The footer is in footer.rs."), json!("you"), "the answer is in your chat");
    assert_eq!(stamp_of(&w, &l, "The footer is in footer.rs.").1, vec![tag], "it serves your question");
    let again = sent_to(&w, &l).into_iter().skip(before).filter(|t| t.contains("Your crew member look finished")).count();
    assert_eq!(again, 0, "it had it already");
}

/// The failed turn doesn't answer your question: another member asked for it still reports to your chat.
#[test]
fn your_question_stays_open_when_the_lead_errs_on_a_crew_report() {
    let w = World::new();
    let (project, l) = claude_desk(&w);
    let q = "Where do the footer and header live?";
    let ms = asks_crew(&w, &project, &l, q, "CREW: foot | Find the footer's file.\nCREW: head | Find the header's file.", &["foot", "head"]);
    let tag = yours(&w, &l, q);
    turn_ends(&w, &ms[0], "footer.rs");
    takes(&w, &l, "Your crew member foot finished");
    errs(&w, &l);
    let open = w.hub().read(|st| st.desk.asked_for.open.values().any(|a| a.reqs.contains(&tag)));
    assert!(open, "your question is still open: {:?}", w.hub().read(|st| st.desk.asked_for.open.clone()));
    let before = sent_to(&w, &l).len();
    turn_ends(&w, &ms[1], "header.rs");
    takes_new(&w, &l, before, "Your crew member head finished");
    let reply = "The footer is in footer.rs, the header in header.rs.";
    assert_eq!(says(&w, &l, reply), json!("you"), "the answer is in your chat");
    assert!(stamp_of(&w, &l, reply).1.contains(&tag), "it serves your question");
}
