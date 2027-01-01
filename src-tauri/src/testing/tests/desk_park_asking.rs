//! Park on an item that's asking you or working (#1782), its session here or on another machine: it's parked; one at
//! work is told to stop at a clean point first, keeping its copy; one asking keeps its question, which waits on you
//! again once Start brings it back.

use super::desk::{desk, sent_to};
use super::desk_commit::{ends, routed_with};
use super::desk_remote::routed_there;
use crate::testing::World;
use serde_json::Value;

/// Item `id` of `project`, as the window shows it.
fn shown(w: &World, project: &str, id: &str) -> Value {
    desk(w, project)["items"].as_array().unwrap().iter().find(|i| i["id"] == id).cloned().unwrap_or_else(|| panic!("no item #{id}"))
}

fn act(w: &World, id: &str, what: &str) {
    w.hub().desk_item_act(id, what, "").unwrap_or_else(|e| panic!("{what} on #{id}: {e}"));
    w.advance(1000);
    w.settle();
}

/// Holder `h` at work on its item (it took the brief and its turn is under way).
fn at_work(w: &World, h: &str) {
    w.turn_starts(h);
    w.settle();
}

/// Park on item `id` held by `h`, at work: parked, its holder told to stop at a clean point and keep its copy; Start
/// gives it back to the same session to carry on.
fn parks_at_work(w: &World, project: &str, id: &str, h: &str) {
    at_work(w, h);
    assert_eq!(shown(w, project, id)["state"], "working");
    assert_eq!(w.snapshot().session(h)["state"], "working", "its session at work");
    act(w, id, "park");
    let it = shown(w, project, id);
    assert_eq!((it["state"].as_str(), it["parked_from"]["state"].as_str(), it["parked_from"]["holder"]["sid"].as_str()), (Some("held"), Some("working"), Some(h)), "{it}");
    // As Pause stops it: its turn is stopped, and the words go as that stopped turn ends.
    assert!(w.hosted.interrupted().iter().any(|s| s == h), "its turn is stopped: {:?}", w.hosted.interrupted());
    w.hosted_says(h, crate::hosted::HostedEvent::TurnEnded { text: "[ede_diagnostic] stopped".into(), failed: true, cost_usd: 0.0, unprompted: false });
    w.settle();
    let stop = sent_to(w, h).into_iter().find(|t| t.contains(&format!("Desk item #{id} is parked from the Desk")));
    let stop = stop.unwrap_or_else(|| panic!("told to stop: {:?}", sent_to(w, h)));
    assert!(stop.contains("Stop at the next clean point") && stop.contains("Keep its copy"), "{stop}");
    act(w, id, "start_now");
    let it = shown(w, project, id);
    assert_eq!((it["state"].as_str(), it["holder"]["sid"].as_str()), (Some("working"), Some(h)), "{it}");
}

/// Park on item `id` whose holder `h` ended its turn on a question to you: parked with that question kept; Start
/// brings it back waiting on you with it.
fn parks_asking(w: &World, project: &str, id: &str, h: &str) {
    // What each option is, or Cue holds the pick back and asks it first (#2149).
    ends(w, h, "Two ways to fix it.\nA: patch the parser\nB: rewrite it\nWhich one: A or B?");
    let it = shown(w, project, id);
    assert_eq!((it["state"].as_str(), it["latest"].as_str()), (Some("needs_you"), Some("Which one: A or B?")), "{it}");
    act(w, id, "park");
    let it = shown(w, project, id);
    assert_eq!((it["state"].as_str(), it["parked_from"]["state"].as_str()), (Some("held"), Some("working")), "{it}");
    assert!(!sent_to(w, h).iter().any(|t| t.contains(&format!("Desk item #{id} is parked"))), "a session waiting on you isn't woken: {:?}", sent_to(w, h));
    act(w, id, "start_now");
    let it = shown(w, project, id);
    assert_eq!((it["state"].as_str(), it["latest"].as_str(), it["holder"]["sid"].as_str()), (Some("needs_you"), Some("Which one: A or B?"), Some(h)), "its question kept: {it}");
}

#[test]
fn an_item_at_work_here_parks_stopping_first() {
    let w = World::new();
    let (_, project, id, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    parks_at_work(&w, &project, &id, &h);
}

#[test]
fn an_item_asking_you_here_parks_keeping_its_question() {
    let w = World::new();
    let (_, project, id, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    parks_asking(&w, &project, &id, &h);
}

#[test]
fn an_item_at_work_on_another_machine_parks_stopping_first() {
    let w = World::new();
    let ((_, _, _, project, id, h), _ssh) = routed_there(&w);
    parks_at_work(&w, &project, &id, &h);
}

#[test]
fn an_item_asking_you_from_another_machine_parks_keeping_its_question() {
    let w = World::new();
    let ((_, _, _, project, id, h), _ssh) = routed_there(&w);
    parks_asking(&w, &project, &id, &h);
}

/// Asked in words, from wherever you write to it: the lead's PARK on an item asking you, then on it at work, its
/// session on another machine. Neither is refused; the asking one keeps its question.
#[test]
fn the_leads_park_on_an_item_asking_you_or_at_work_on_another_machine_is_carried_out() {
    let w = World::new();
    let ((_, _, _, project, id, h), _ssh) = routed_there(&w);
    let l = desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    let park = |w: &World| {
        ends(w, &l, &format!("PARK: #{id} | why: the user asked to park it"));
        w.advance(1000);
        w.settle();
        assert!(!sent_to(w, &l).iter().any(|t| t.contains(&format!("#{id} not parked"))), "{:?}", sent_to(w, &l));
        assert_eq!(shown(w, &project, &id)["state"], "held");
    };
    ends(&w, &h, "A: patch the parser\nB: rewrite it\nWhich one: A or B?");
    assert_eq!(shown(&w, &project, &id)["state"], "needs_you");
    // Its Desk block says so while one asks.
    let block = w.hub().desk_summary(&project, &l, false).0;
    assert!(block.contains("PARK: #<id>") && block.contains("an item asking them or at work parks too"), "{block}");
    park(&w);
    act(&w, &id, "start_now");
    assert_eq!(shown(&w, &project, &id)["state"], "needs_you", "its question kept");
    w.hub().send_yours(&h, "A", &[], false).unwrap();
    at_work(&w, &h);
    assert_eq!(shown(&w, &project, &id)["state"], "working");
    park(&w);
    assert!(w.hosted.interrupted().iter().any(|s| s == &h), "stopped at a clean point first: {:?}", w.hosted.interrupted());
}
