//! When you check against where an item works (#2109, desk/lands_try.rs): "Before it lands" waits on the item's own
//! copy, so it holds only there. With items on a branch the waiting item would keep the project's folder and hold up
//! every other item; in the shared folder its changes would wait among everyone else's. Both pairs are refused, saying
//! why, from Settings and from the lead; a Desk saved with one before is told plainly that "Once it's finished" runs.

use super::desk::{desk, sent_to};
use super::desk_commit::{ends, item, routed_with};
use super::desk_lands::set;
use super::team::git;
use crate::desk::lands::{save, Place};
use crate::testing::World;
use serde_json::{json, Value};

/// Every pair of Where an item works and When you check, on the Desk's own way and on a way of its own: only an
/// item's own copy with Before it lands is refused nowhere; Once it's finished goes with each.
#[test]
fn before_it_lands_is_saved_only_with_each_item_in_its_own_copy() {
    let _w = World::new();
    let own = |at: &str, first: bool| json!({ "where": at, "way_check_first": first });
    let way = |at: &str, first: bool| json!({ "where": at, "ways": [{ "name": "Try first", "when": "", "check_steps": [], "after_steps": [], "check_first": first }] });
    for (at, why) in [("branch", "hold up every other item"), ("shared", "everyone else's")] {
        for (n, set) in [own(at, true), way(at, true)].into_iter().enumerate() {
            let p = format!("p-{at}-{n}");
            let e = save(&p, Place::Repo, &set).expect_err(&format!("{at} with before it lands is refused: {set}"));
            assert!(e.contains("Before it lands") && e.contains("own copy") && e.contains(why), "{e}");
            assert!(crate::desk::lands::stored(&crate::config::load(), &p).is_none(), "nothing saved: {at}");
        }
        for (n, set) in [own(at, false), way(at, false)].into_iter().enumerate() {
            save(&format!("q-{at}-{n}"), Place::Repo, &set).unwrap_or_else(|e| panic!("{at} once it's finished: {e}"));
        }
    }
    for (n, set) in [own("copy", true), way("copy", true), own("copy", false)].into_iter().enumerate() {
        let l = save(&format!("c-{n}"), Place::Repo, &set).unwrap_or_else(|e| panic!("own copy: {e}"));
        assert_eq!(l.for_way("Try first").check_first || l.check_first, n < 2, "{set}");
    }
    // "I commit it" works only in the shared folder: refused with Before it lands too.
    let e = save("owner", Place::Repo, &json!({ "where": "shared", "how": "owner", "way_check_first": true })).unwrap_err();
    assert!(e.contains("own copy"), "{e}");
    // A folder that isn't a git repository has only the shared folder.
    assert!(save("norepo", Place::NoRepo, &json!({ "way_check_first": true })).is_err());
}

/// Settings draws Before it lands with why it can't be picked for the other places: one line each.
#[test]
fn settings_say_why_before_it_lands_needs_an_own_copy() {
    let w = World::new();
    let (_, project, _, _) = routed_with(&w, |w, h, _| set(w, h, json!({ "where": "copy" })), |_, _, _| {});
    let part = desk(&w, &project)["lands"]["parts"].as_array().unwrap().iter().find(|p| p["key"] == "check_first").cloned().unwrap();
    let before = part["choices"].as_array().unwrap().iter().find(|c| c["key"] == "before").cloned().unwrap();
    assert_eq!(before["ok"], true, "{before}");
    let off = &before["off_where"];
    assert!(off["branch"].as_str().unwrap().contains("hold up every other item"), "{before}");
    assert!(off["shared"].as_str().unwrap().contains("everyone else's"), "{before}");
    assert!(off["copy"].is_null(), "{before}");
    assert_eq!(before["off_why"], "needs each item in its own copy");
}

/// The lead's when you check, or where an item works, making the pair: not changed, the lead told why.
#[test]
fn the_lead_is_told_why_before_it_lands_cant_go_with_a_branch() {
    let w = World::new();
    let (_, project, _, h) = routed_with(&w, |w, h, _| set(w, h, json!({ "where": "branch" })), |_, _, _| {});
    let lead = desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    let now = || desk(&w, &project)["lands"]["set"].clone();
    ends(&w, &lead, "LANDS: way Standard -> check before it lands | why: the user wants to try it first");
    assert_eq!(now()["check_first"], "finished", "not saved: {}", now());
    let told = sent_to(&w, &lead).into_iter().rev().find(|x| x.contains("Nothing changed")).expect("the lead told");
    assert!(told.contains("own copy") && told.contains("hold up every other item"), "{told}");
    // From an own copy that checks before it lands, a move to a branch is refused the same way.
    set(&w, &h, json!({ "where": "copy", "way_check_first": true }));
    ends(&w, &lead, "LANDS: where -> branch | why: the user wants one folder");
    assert_eq!((now()["where"].as_str(), now()["check_first"].as_str()), (Some("copy"), Some("before")), "{}", now());
    let told = sent_to(&w, &lead).into_iter().rev().find(|x| x.contains("Nothing changed")).expect("the lead told");
    assert!(told.contains("own copy"), "{told}");
}

/// A Desk saved with items on a branch and Before it lands, before it was refused: Settings and the lead say "Once
/// it's finished" runs and why; its item lands at DONE as that says; saving any other part still works.
#[test]
fn a_desk_saved_with_before_it_lands_on_a_branch_is_told_it_lands_once_finished() {
    let w = World::new();
    let (dir, project, id, h) = routed_with(&w, |w, h, _| saved_raw(w, h, json!({ "where": "branch", "way_check_first": true })), |_, _, _| {});
    let kept = desk(&w, &project)["lands"]["kept"].clone();
    let line = kept.as_array().unwrap().iter().filter_map(Value::as_str).find(|k| k.contains("before it lands")).unwrap_or_else(|| panic!("said: {kept}")).to_string();
    assert!(line.contains("Once it's finished runs instead") && line.contains("hold up every other item"), "{line}");
    assert_eq!(desk(&w, &project)["lands"]["set"]["check_first"], "finished", "as it runs");
    assert!(w.hub().desk_lands_line(&project).contains("Not as saved: You saved when you check: before it lands"), "the lead reads it too");
    std::fs::write(dir.join("a.txt"), "a\n").unwrap();
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    assert_eq!(item(&w, &project, "Header jumps")["state"], "to_check", "landed, as Once it's finished says");
    assert_eq!(git(&dir, &["log", "-1", "--format=%s", "main"]).trim(), format!("Header jumps (#{id})"));
    // Another part saved: the Desk isn't stuck on what it had.
    set(&w, &h, json!({ "tests": "changed" }));
}

/// The shared folder saved with Before it lands: said the same way.
#[test]
fn a_desk_saved_with_before_it_lands_in_the_shared_folder_is_told_it_lands_once_finished() {
    let w = World::new();
    let (_, project, _, _) = routed_with(&w, |w, h, _| saved_raw(w, h, json!({ "where": "shared", "ways": [{ "name": "Try first", "when": "", "check_steps": [], "after_steps": [], "check_first": true }], "way_default": "Try first" })), |_, _, _| {});
    let kept = desk(&w, &project)["lands"]["kept"].clone();
    let line = kept.as_array().unwrap().iter().filter_map(Value::as_str).find(|k| k.contains("before it lands")).unwrap_or_else(|| panic!("said: {kept}")).to_string();
    assert!(line.contains("Try first") && line.contains("everyone else's"), "{line}");
    let ways = desk(&w, &project)["lands"]["ways"].clone();
    assert!(ways.as_array().unwrap().iter().all(|w| w["check_first"] == false), "as it runs: {ways}");
}

/// Project setting `l` written as an older Cue saved it, past `save`'s refusals.
fn saved_raw(w: &World, h: &str, l: Value) {
    let project = w.snapshot().session(h)["project"].as_str().unwrap().to_string();
    crate::config::update("project.lands", |c| {
        let mut map = c.pointer("/project/lands").cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
        map[project.as_str()] = l.clone();
        Some(map)
    })
    .unwrap();
}
