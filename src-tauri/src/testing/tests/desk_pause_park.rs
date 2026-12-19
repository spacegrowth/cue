//! Pause and Park on a Desk item in any state (#1727, desk/hub/stall/park.rs): not started (new, queued after another),
//! at work, finishing (waiting for its install, or with its install under way) and to check. Each keeps the item's
//! holder and landing, and Resume / Start puts it back where it was; items waiting on it keep waiting.

use super::desk::{desk, holder, item, new_lead, sent_to};
use super::desk_commit::{ends, routed_with, tick};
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

/// A new item: paused, it's off the queue and shown paused, its lead not asked to route it; Resume makes it new again
/// for its lead. Parked, the same, and Start brings it back new.
#[test]
fn a_new_item_pauses_and_parks_and_comes_back_new() {
    let w = World::new();
    let (_, project, _, _) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let l = desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    let id = w.hub().desk_add(&project, "task", "Tidy the README", "it reads well", None).unwrap().id;
    act(&w, &id, "pause");
    let it = shown(&w, &project, &id);
    assert_eq!((it["state"].as_str(), it["parked_from"]["state"].as_str()), (Some("paused"), Some("new")), "{it}");
    let block = w.hub().desk_summary(&project, &l, false).0;
    assert!(block.contains(&format!("#{id} task: Tidy the README | paused")) && block.contains("comes back as new"), "{block}");
    act(&w, &id, "resume");
    let it = shown(&w, &project, &id);
    assert!(it["state"] == "new" && it["paused"].is_null() && it["parked_from"].is_null(), "{it}");
    act(&w, &id, "park");
    assert_eq!(shown(&w, &project, &id)["state"], "held");
    act(&w, &id, "start_now");
    assert_eq!(shown(&w, &project, &id)["state"], "new");
}

/// An item queued after another for a busy session: parked, it keeps what it waits on and its session; the one it
/// waited on finishes meanwhile, and Start sends it to work at once. An item queued after a parked one keeps waiting.
#[test]
fn a_queued_item_parks_keeping_its_wait_and_starts_once_unparked_if_that_wait_is_over() {
    let w = World::new();
    let (h, project) = holder(&w);
    let d = new_lead(&w, &project);
    ends(&w, &d, "ITEM: Header\nROUTE: #new -> cue-teams | why: first");
    let a = item(&desk(&w, &project), "Header")["id"].as_str().unwrap().to_string();
    ends(&w, &h, "On it.");
    ends(&w, &d, &format!("ITEM: Footer\nROUTE: #new -> cue-teams | after: #{a} | why: same file"));
    let b = item(&desk(&w, &project), "Footer")["id"].as_str().unwrap().to_string();
    ends(&w, &d, &format!("ITEM: Links\nROUTE: #new -> cue-teams | after: #{b} | why: same file"));
    let c = item(&desk(&w, &project), "Links")["id"].as_str().unwrap().to_string();
    act(&w, &b, "park");
    let it = shown(&w, &project, &b);
    assert_eq!((it["state"].as_str(), it["parked_from"]["state"].as_str(), it["parked_from"]["after"].as_str()), (Some("held"), Some("queued"), Some(a.as_str())), "{it}");
    assert_eq!((shown(&w, &project, &c)["state"].as_str(), shown(&w, &project, &c)["after"].as_str()), (Some("queued"), Some(b.as_str())), "what waits on a parked item keeps waiting");
    // The one it waited on is done while it's parked: it doesn't start.
    ends(&w, &h, &format!("DONE: #{a}"));
    w.hub().desk_item_act(&a, "looks_right", "").unwrap();
    w.settle();
    assert_eq!(shown(&w, &project, &b)["state"], "held");
    assert_eq!(shown(&w, &project, &c)["state"], "queued");
    // Start: back in the queue with what it waited on over, so it starts now, as that finishing would have started it.
    act(&w, &b, "start_now");
    let it = shown(&w, &project, &b);
    assert!(it["state"] == "working" && it["after"].is_null(), "{it}");
    assert!(sent_to(&w, &h).iter().any(|t| t.contains(&format!("Desk item #{b}"))), "{:?}", sent_to(&w, &h));
}

/// An item at work: parked, its holder is told to stop at a clean point and keep its notes; nobody holds it and the
/// lead can't route it. Start gives it back to the same session to carry on. The lead's PARK on one at work is no
/// longer refused.
#[test]
fn an_item_at_work_parks_and_goes_back_to_its_session() {
    let w = World::new();
    let (_, project, id, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    act(&w, &id, "park");
    let it = shown(&w, &project, &id);
    assert_eq!((it["state"].as_str(), it["parked_from"]["state"].as_str(), it["parked_from"]["holder"]["sid"].as_str()), (Some("held"), Some("working"), Some(h.as_str())), "{it}");
    assert!(it["holder"].is_null(), "{it}");
    act(&w, &id, "start_now");
    let it = shown(&w, &project, &id);
    assert_eq!((it["state"].as_str(), it["holder"]["sid"].as_str()), (Some("working"), Some(h.as_str())), "{it}");
    assert!(sent_to(&w, &h).iter().any(|t| t.starts_with(&format!("Desk item #{id} (Header jumps) is back: carry on from where you stopped"))), "{:?}", sent_to(&w, &h));
    // The lead parks it as you asked: told to stop if it's at work, parked all the same.
    let l = desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    ends(&w, &l, &format!("PARK: #{id} | why: the user wants it later"));
    w.advance(1000);
    w.settle();
    assert_eq!(shown(&w, &project, &id)["state"], "held");
    assert!(!sent_to(&w, &l).iter().any(|t| t.contains(&format!("#{id} not parked"))), "{:?}", sent_to(&w, &l));
}

/// An item waiting for its install: paused, no install starts for it and its row says it's held; Resume lets it
/// install. Parked there (a safe point), it's parked at once and Start puts it back in line for the install.
#[test]
fn a_finishing_item_pauses_and_parks_at_a_safe_point_and_lands_once_back() {
    let w = World::new();
    let (fake, _, project, id) = super::desk_finish::done_in_cue(&w);
    assert_eq!(super::desk_finish::step(&w, &project), "queued");
    act(&w, &id, "pause");
    let it = shown(&w, &project, &id);
    assert!(it["state"] == "finishing" && !it["paused"].is_null(), "{it}");
    w.advance(31 * 60_000);
    tick(&w);
    assert!(fake.started().is_empty(), "nothing installs while it's paused");
    act(&w, &id, "resume");
    tick(&w);
    assert_eq!(fake.started().len(), 1, "it installs once resumed");
    // Parked while that install runs: it waits for a safe point, then it's parked.
    act(&w, &id, "park");
    let it = shown(&w, &project, &id);
    assert!(it["state"] == "finishing" && !it["park_due"].is_null(), "still finishing, to park at a safe point: {it}");
    tick(&w);
    assert_eq!(shown(&w, &project, &id)["state"], "finishing", "not half way through its install");
    let commit = fake.started()[0].1.clone();
    fake.runs(&commit);
    tick(&w);
    let it = shown(&w, &project, &id);
    assert_eq!((it["state"].as_str(), it["parked_from"]["state"].as_str()), (Some("held"), Some("to_check")), "parked once its install was over: {it}");
    act(&w, &id, "start_now");
    assert_eq!(shown(&w, &project, &id)["state"], "to_check", "back with you to check");
}

/// Parked while it waits for its install (a safe point): parked at once, and Start puts it back in the install line.
#[test]
fn a_finishing_item_parked_while_it_waits_goes_back_in_line() {
    let w = World::new();
    let (fake, _, project, id) = super::desk_finish::done_in_cue(&w);
    act(&w, &id, "park");
    let it = shown(&w, &project, &id);
    assert_eq!((it["state"].as_str(), it["parked_from"]["state"].as_str(), it["finish"]["step"].as_str()), (Some("held"), Some("finishing"), Some("queued")), "{it}");
    w.advance(31 * 60_000);
    tick(&w);
    assert!(fake.started().is_empty(), "nothing installs while it's parked");
    act(&w, &id, "start_now");
    let it = shown(&w, &project, &id);
    assert_eq!((it["state"].as_str(), it["finish"]["step"].as_str()), (Some("finishing"), Some("queued")), "{it}");
    w.advance(31 * 60_000);
    tick(&w);
    assert_eq!(fake.started().len(), 1, "it installs once it's back");
}

/// An item with you to check: paused, it stays to check, marked; Resume clears it. Parked, Start brings it back to check.
/// The lead's PAUSE: on one to check isn't refused either.
#[test]
fn an_item_to_check_pauses_and_parks_and_comes_back_to_check() {
    let w = World::new();
    let (_, project, id) = super::desk_commit::ready(&w);
    act(&w, &id, "pause");
    let it = shown(&w, &project, &id);
    assert!(it["state"] == "to_check" && !it["paused"].is_null(), "{it}");
    act(&w, &id, "resume");
    assert!(shown(&w, &project, &id)["paused"].is_null());
    act(&w, &id, "park");
    assert_eq!(shown(&w, &project, &id)["state"], "held");
    act(&w, &id, "start_now");
    assert_eq!(shown(&w, &project, &id)["state"], "to_check");
    let l = desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    ends(&w, &l, &format!("PAUSE: #{id} | why: the user is away"));
    w.advance(1000);
    w.settle();
    assert_eq!(shown(&w, &project, &id)["paused"][1], "the user is away");
    assert!(!sent_to(&w, &l).iter().any(|t| t.contains(&format!("#{id} not paused"))), "{:?}", sent_to(&w, &l));
}
