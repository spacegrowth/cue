//! An item whose work is finished never sits in Working (#1882): a session that says in words it's finished, with no
//! DONE, is asked once for it and then the lead is told; one that says it waits on nothing that runs is shown to the
//! lead; a copy held by an idle item is named in the lead's summary; and the lead moves a stopped item with committed
//! work to Landing itself (LAND), kept on the Decisions list with Undo (desk/hub/stall/lead_land.rs).

use super::desk::desk;
use super::desk_commit::{ends, item, routed_with};
use super::desk_unstick::top;
use super::team::git;
use crate::desk::parse::{lines, Line};
use crate::testing::World;
use serde_json::Value;
use std::path::{Path, PathBuf};

fn lead_of(w: &World, project: &str) -> String {
    desk(w, project)["lead"]["sid"].as_str().unwrap().to_string()
}

fn sent_to(w: &World, sid: &str) -> Vec<String> {
    w.hosted.sent().into_iter().filter(|(s, _)| s == sid).map(|(_, t)| t).collect()
}

/// The lead's LAND decisions on item `id`.
fn land_calls(w: &World, project: &str, id: &str) -> Vec<Value> {
    desk(w, project)["decisions"].as_array().unwrap().iter().filter(|d| d["item_id"] == id && d["act"] == "land").cloned().collect()
}

fn copy_of(w: &World, project: &str) -> PathBuf {
    PathBuf::from(item(w, project, "Header jumps")["tree"]["path"].as_str().unwrap_or_else(|| panic!("no copy")))
}

/// Work committed in copy `path`: a file and a commit of its own.
fn commit_in(path: &Path) {
    std::fs::write(path.join("a.txt"), "a\n").unwrap();
    git(path, &["add", "a.txt"]);
    git(path, &["commit", "-q", "-m", "header"]);
}

fn lead_says(w: &World, project: &str, text: &str) {
    ends(w, &lead_of(w, project), text);
    w.advance(1000);
    w.settle();
}

#[test]
fn the_land_line_is_read() {
    let want = Line::Unstick { what: "land".into(), id: "12".into(), commit: String::new(), why: "its work is committed".into() };
    assert_eq!(lines("LAND: #12 | why: its work is committed"), [want.clone()]);
    assert_eq!(lines("LAND: #12 — why: its work is committed"), [want]);
    assert!(matches!(&lines("LAND FIRST: #12 | why: x")[..], [Line::Unstick { what, .. }] if what == "land_first"), "LAND FIRST stays its own line");
}

/// A holder that ended its turn with its work committed but no DONE: the lead's LAND sends it into the landing line,
/// it lands on main as a DONE would, its holder is told to stop, and the move is on the Decisions list with Undo.
#[test]
fn the_lead_lands_an_item_whose_session_stopped_with_its_work_committed() {
    let w = World::new();
    let (dir, project, id, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    commit_in(&copy_of(&w, &project));
    ends(&w, &h, "Fixed the header. The work is committed.");
    w.advance(1000);
    assert_eq!(item(&w, &project, "Header jumps")["state"], "working", "no DONE: still at work");
    lead_says(&w, &project, &format!("LAND: #{id} | why: its work is committed and its session stopped"));
    w.hub().desk_tick_now();
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_ne!(it["state"], "working", "moved on: {it}");
    assert!(git(&dir, &["log", "-1", "--format=%s"]).contains(&format!("(#{id})")), "on main: {}", git(&dir, &["log", "-3", "--oneline"]));
    assert!(sent_to(&w, &h).iter().any(|t| t.contains(&format!("Desk item #{id}: the Desk lead moved it to Landing"))), "{:?}", sent_to(&w, &h));
    let calls = land_calls(&w, &project, &id);
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!((calls[0]["call"].as_bool(), calls[0]["undo"].as_str()), (Some(true), Some("can")), "{}", calls[0]);
    assert!(calls[0]["why"].as_str().unwrap().starts_with("its work is committed"), "{}", calls[0]);
}

/// Undo on the lead's LAND while the item still waits in the landing line: back at work with its session, told so.
#[test]
fn undo_puts_a_landed_by_the_lead_item_back_at_work_while_it_waits_in_line() {
    let w = World::new();
    let (dir, project, id, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    commit_in(&copy_of(&w, &project));
    ends(&w, &h, "Done with the header.");
    w.advance(1000);
    // The main checkout mid-merge: it waits in the line.
    std::fs::write(dir.join(".git/MERGE_HEAD"), git(&dir, &["rev-parse", "HEAD"])).unwrap();
    lead_says(&w, &project, &format!("LAND: #{id} | why: committed"));
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["finish"]["step"].as_str()), (Some("finishing"), Some("line")), "{it}");
    let d = land_calls(&w, &project, &id)[0]["id"].as_str().unwrap().to_string();
    w.hub().desk_undo(&d).unwrap();
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["holder"]["sid"].as_str()), (Some("working"), Some(h.as_str())), "{it}");
    assert!(sent_to(&w, &h).iter().any(|t| t.contains(&format!("Desk item #{id} is back with you"))), "{:?}", sent_to(&w, &h));
    assert_eq!(land_calls(&w, &project, &id)[0]["undo"], "none", "undone once");
    assert!(w.hub().desk_undo(&d).is_err(), "not twice");
    std::fs::remove_file(dir.join(".git/MERGE_HEAD")).unwrap();
}

/// LAND is refused, with why and what to do, for an item whose copy has nothing committed of its own, one with work
/// not committed, and one whose session is at work.
#[test]
fn the_lead_cant_land_an_item_without_committed_work_or_at_work_and_is_told_why() {
    let w = World::new();
    let (_, project, id, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let lead = lead_of(&w, &project);
    let told = |what: &str| sent_to(&w, &lead).iter().any(|t| t.contains(&format!("#{id} not moved to Landing")) && t.contains(what));
    // At work: refused at once.
    w.hosted_says(&h, crate::hosted::HostedEvent::Taken { text: "go".into() });
    w.settle();
    lead_says(&w, &project, &format!("LAND: #{id} | why: x"));
    assert!(told("is at work on it now"), "{:?}", sent_to(&w, &lead));
    // Idle, nothing committed in its copy.
    ends(&w, &h, "Looked at it.");
    w.advance(1000);
    lead_says(&w, &project, &format!("LAND: #{id} | why: x"));
    assert!(told("no commits of its own"), "{:?}", sent_to(&w, &lead));
    // Work left uncommitted as its turn ended.
    std::fs::write(copy_of(&w, &project).join("b.txt"), "b\n").unwrap();
    w.hosted_says(&h, crate::hosted::HostedEvent::Taken { text: "go on".into() });
    w.settle();
    w.advance(1000);
    ends(&w, &h, "Wrote some of it.");
    w.advance(1000);
    lead_says(&w, &project, &format!("LAND: #{id} | why: x"));
    assert!(told("Not committed") || told("aren't committed"), "{:?}", sent_to(&w, &lead));
    assert_eq!(item(&w, &project, "Header jumps")["state"], "working");
    assert!(land_calls(&w, &project, &id).is_empty());
}

/// A turn that says in words it's finished, with no DONE: asked once for its DONE in words that say why (not taken
/// as waiting on you, though it ends "Waiting for you to check it"), then the lead is told it stopped.
#[test]
fn a_session_that_says_its_finished_without_done_is_asked_once_then_the_lead_is_told() {
    let w = World::new();
    let (_, project, id, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let lead = lead_of(&w, &project);
    let words = crate::desk::hub::stall::stall::finished_words(&id);
    ends(&w, &h, "The header stays put now and the work is committed.\n\nWaiting for you to check it.");
    w.advance(1000);
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "working", "not waiting on you: {it}");
    assert_eq!(sent_to(&w, &h).iter().filter(|t| **t == words).count(), 1, "{:?}", sent_to(&w, &h));
    w.hosted_says(&h, crate::hosted::HostedEvent::Taken { text: words.clone() });
    w.settle();
    w.advance(1000);
    ends(&w, &h, "It's ready for your check.");
    w.advance(1000);
    assert_eq!(sent_to(&w, &h).iter().filter(|t| **t == words).count(), 1, "asked once");
    let stop = sent_to(&w, &lead).into_iter().find(|t| t.contains(&format!("#{id} (Header jumps) stopped:")));
    let stop = stop.unwrap_or_else(|| panic!("lead told: {:?}", sent_to(&w, &lead)));
    assert!(stop.contains(&format!("LAND: #{id}")), "names LAND: {stop}");
    assert_eq!(item(&w, &project, "Header jumps")["stopped"], true);
}

/// A turn that ends saying it waits, with nothing of its own running and nobody asked: the item shows that wait (not
/// stopped). Waiting on its own build, its holder is told once to carry on (#1913); still sitting on it after that,
/// the lead hears why it may sit there and what moves it on.
#[test]
fn a_wait_on_nothing_that_runs_is_shown_to_the_lead() {
    let w = World::new();
    let (_, project, id, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let lead = lead_of(&w, &project);
    ends(&w, &h, "Part of it is in.\nWaiting for the build to finish.");
    w.advance(1000);
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["waiting"].as_str(), it["stopped"].as_bool()), (Some("working"), Some("Waiting for the build to finish."), None), "{it}");
    let carry = crate::desk::hub::stall::stall::carry_on_words(&id, "Waiting for the build to finish.");
    assert!(sent_to(&w, &h).contains(&carry), "holder told to carry on: {:?}", sent_to(&w, &h));
    assert!(sent_to(&w, &lead).iter().all(|t| !t.contains("waits on nothing that runs")), "not the lead's yet");
    ends(&w, &h, "Part of it is in.\nWaiting for the build to finish.");
    w.advance(1000);
    w.settle();
    assert_eq!(sent_to(&w, &h).iter().filter(|t| **t == carry).count(), 1, "told once");
    let told = sent_to(&w, &lead).into_iter().find(|t| t.contains(&format!("#{id} (Header jumps) waits on nothing that runs")));
    let told = told.unwrap_or_else(|| panic!("lead told: {:?}", sent_to(&w, &lead)));
    assert!(told.contains(&format!("LAND: #{id}")) && told.contains("Waiting for the build to finish."), "{told}");
}

/// A pull request of an item's branch merged by hand before its session said DONE: Cue finds its work on main and
/// moves it on to Ready to check by itself, with a step saying why and its session told to stop. A branch not merged
/// stays at work.
#[test]
fn an_item_whose_pull_request_was_merged_by_hand_before_done_moves_to_ready_to_check() {
    let w = World::new();
    let (dir, project, id, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let copy = copy_of(&w, &project);
    commit_in(&copy);
    ends(&w, &h, "Opened a pull request for the header.");
    w.advance(1000);
    w.hub().desk_merged_check(false);
    w.settle();
    assert_eq!(item(&w, &project, "Header jumps")["state"], "working", "not merged yet");
    // Its pull request merged by hand, as GitHub's merge button does.
    git(&dir, &["merge", "-q", "--no-ff", &format!("desk/{id}"), "-m", "Merge pull request #7 from desk"]);
    w.hub().desk_merged_check(false);
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "to_check", "{it}");
    let s: Vec<Value> = desk(&w, &project)["decisions"].as_array().unwrap().iter().filter(|d| d["item_id"] == id.as_str()).cloned().collect();
    assert!(s.iter().any(|d| d["text"].as_str().unwrap().starts_with(&format!("Moved #{id} to Ready to check: its work is already on main"))), "{s:?}");
    assert!(sent_to(&w, &h).iter().any(|t| t.contains(&format!("Desk item #{id}: its work is already on main"))), "{:?}", sent_to(&w, &h));
    assert!(!copy.exists(), "its copy, all landed, is gone");
}

/// An item in line for a free copy while the copy is held by an item whose session sits idle on it: the lead's
/// summary names that item and the lines that free its copy.
#[test]
fn a_copy_held_by_an_idle_item_is_named_in_the_leads_summary() {
    let w = World::new();
    let (_, project, id, h) = routed_with(&w, |w, _, _| w.hub().desk_hold_copies(&top(w), &[2, 3]), |_, _, _| {});
    ends(&w, &h, "Looked at it.");
    w.advance(1000);
    lead_says(&w, &project, "ITEM: bug | Footer | done when: it shows\nROUTE: #new -> new | why: it made the footer");
    assert_eq!(item(&w, &project, "Footer")["tree_wait"], true, "all copies held");
    let s = w.hub().desk_summary(&project, &lead_of(&w, &project), false).0;
    assert!(s.contains(&format!("#{id}'s session sits idle on it: LAND")), "{s}");
}
