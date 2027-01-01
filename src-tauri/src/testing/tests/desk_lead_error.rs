//! A hosted Desk lead's turn that ends on an API error (#1598): the Desk lines it wrote before the error are carried
//! out, once, and its chat says the turn ended on an error. Its turn carried on or sent again, the same lines file
//! and route nothing twice.

use super::desk::{desk, ends, holder, item, new_lead, sent_to};
use crate::hosted::HostedEvent;
use crate::testing::transcript::Transcript;
use crate::testing::World;

/// Lead `l`'s turn: `prompt`, then a message with `lines` in it (logged in its transcript), then the turn ends on an
/// API error of type `error` saying `said`.
fn ends_on_error(w: &World, l: &str, prompt: &str, lines: &str, error: &str, said: &str) {
    let t = Transcript::at(w.hub().session_origin(l).unwrap().transcript_path);
    w.advance(1000);
    t.prompt(prompt);
    w.hosted_says(l, HostedEvent::Taken { text: prompt.into() });
    w.settle();
    t.assistant(lines);
    w.hosted_says(l, HostedEvent::Said { text: lines.into(), agent: None });
    t.assistant(said);
    w.hosted_says(l, HostedEvent::ApiError { error: error.into(), text: said.into() });
    w.hosted_says(l, HostedEvent::TurnEnded { text: said.into(), failed: true, cost_usd: 0.0, unprompted: false });
    w.settle();
}

/// The items of `project`'s Desk titled `title`.
fn titled(w: &World, project: &str, title: &str) -> usize {
    desk(w, project)["items"].as_array().unwrap().iter().filter(|i| i["title"] == title).count()
}

/// The briefs session `h` was sent for item `id`.
fn briefs(w: &World, h: &str, id: &str) -> usize {
    sent_to(w, h).iter().filter(|t| t.starts_with(&format!("Desk item #{id}"))).count()
}

/// Its ITEM and ROUTE lines, written before an API error ended its turn, happen; the service failing, it waits to be sent
/// on (#2126), and its line says what failed.
/// Sent again after the error, the same lines file and route nothing twice.
#[test]
fn a_leads_lines_before_an_api_error_are_carried_out_once() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    let lines = "Filing it.\nITEM: bug | Footer jumps | you'll see: it stays put\nROUTE: #new -> cue-teams | why: it knows";
    ends_on_error(&w, &l, "file the footer bug", lines, "server_error", "API Error: 500 Internal server error");
    assert_eq!(titled(&w, &project, "Footer jumps"), 1, "{}", desk(&w, &project));
    let id = item(&desk(&w, &project), "Footer jumps")["id"].as_str().unwrap().to_string();
    assert_eq!(briefs(&w, &h, &id), 1, "routed: {:?}", sent_to(&w, &h));
    assert!(w.snapshot().cards_of(&l).is_empty(), "it waits: nothing for you to do");
    assert_eq!(w.snapshot().session(&l)["doing"], "API error 500", "its line says the error");
    // The holder takes its brief and works on it.
    let brief = sent_to(&w, &h).into_iter().find(|t| t.starts_with(&format!("Desk item #{id}"))).unwrap();
    w.hosted_says(&h, HostedEvent::Taken { text: brief });
    w.settle();
    // Sent again (you press Send again, or Cue carries it on): the same lines once more.
    w.advance(1000);
    w.hosted_says(&l, HostedEvent::Taken { text: "file the footer bug".into() });
    ends(&w, &l, lines);
    assert_eq!(titled(&w, &project, "Footer jumps"), 1, "{}", desk(&w, &project));
    assert_eq!(briefs(&w, &h, &id), 1, "routed once: {:?}", sent_to(&w, &h));
}

/// A usage limit that ends its turn: its lines before it happen too, and it's left limited as before.
#[test]
fn a_leads_lines_before_a_usage_limit_are_carried_out() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    let limit = "You've hit your session limit · resets 4:10am (America/Los_Angeles)";
    ends_on_error(&w, &l, "file it", "ITEM: bug | Header lags\nROUTE: #new -> cue-teams | why: it knows", "rate_limit", limit);
    let id = item(&desk(&w, &project), "Header lags")["id"].as_str().unwrap().to_string();
    assert_eq!(briefs(&w, &h, &id), 1, "routed: {:?}", sent_to(&w, &h));
    assert_eq!(w.snapshot().session(&l)["state"], "limited");
}
