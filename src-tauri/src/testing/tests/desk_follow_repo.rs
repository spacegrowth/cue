//! An item that follows another works in that item's repository (#1886): what a pick on an item in another repository
//! files (desk/hub/turn/pick.rs `file_follow_ups`), and an item the lead files with `from: #<id>` (desk/hub/turn/said.rs
//! `follow_on`), start in a copy of that repository, never of the Desk's own.

use super::desk_commit::{ends, item};
use super::desk_other_repo::{desk_routing_in, second_repo};
use super::team::main_repo;
use crate::testing::World;
use serde_json::Value;
use std::path::PathBuf;

/// Item `title` was taken, by a session started in `repo`, with a copy of `repo`.
fn starts_in(w: &World, project: &str, title: &str, repo: &PathBuf) -> Value {
    let it = item(w, project, title);
    assert_eq!(it["in_repo"]["repo"], repo.to_string_lossy().as_ref(), "works in the other repository: {it}");
    let holder = it["holder"]["sid"].as_str().unwrap_or_else(|| panic!("nobody took it: {it}")).to_string();
    let cwd = w.snapshot().session(&holder)["cwd"].as_str().unwrap().to_string();
    assert_eq!(PathBuf::from(&cwd).canonicalize().unwrap(), *repo, "its session starts in the other repository");
    let copy = PathBuf::from(it["tree"]["path"].as_str().unwrap_or_else(|| panic!("no copy: {it}")));
    assert!(copy.starts_with(repo), "a copy of the other repository, not the Desk's: {}", copy.display());
    it
}

#[test]
fn what_a_pick_on_an_item_in_another_repo_files_starts_in_that_repo() {
    let w = World::new();
    let dir = main_repo(&w);
    let second = second_repo(&dir);
    let (_, _, project, _, _) = desk_routing_in(&w, &dir, &second, "ROUTE: #new -> new | repo: {repo} | why: its code is there");
    let it = item(&w, &project, "Login screen");
    let id = it["id"].as_str().unwrap().to_string();
    let by = it["holder"]["sid"].as_str().unwrap().to_string();
    ends(&w, &by, &format!("Two ways. Pick one: A or B.\nIF PICKED: #{id} | A | feature | Build login A | you'll see: login A | done when: it works | by: new"));
    w.advance(1000);
    w.settle();
    w.hub().desk_item_act(&id, "pick", "A").unwrap();
    w.advance(1000);
    w.settle();
    let built = starts_in(&w, &project, "Build login A", &second);
    assert_eq!(built["builds"], id.as_str(), "{built}");
}

#[test]
fn an_item_the_lead_files_from_one_in_another_repo_starts_in_that_repo() {
    let w = World::new();
    let dir = main_repo(&w);
    let second = second_repo(&dir);
    let (_, _, project, _, d) = desk_routing_in(&w, &dir, &second, "ROUTE: #new -> new | repo: {repo} | why: its code is there");
    let id = item(&w, &project, "Login screen")["id"].as_str().unwrap().to_string();
    ends(&w, &d, &format!("ITEM: feature | Remember me box | done when: it remembers | from: #{id}\nROUTE: #new -> new | why: a fresh session"));
    w.advance(1000);
    w.settle();
    let it = starts_in(&w, &project, "Remember me box", &second);
    assert_eq!(it["builds"], id.as_str(), "{it}");
}

#[test]
fn an_item_filed_from_one_in_the_desks_repo_stays_in_it() {
    let w = World::new();
    let dir = main_repo(&w);
    let second = second_repo(&dir);
    let (_, _, project, _, d) = desk_routing_in(&w, &dir, &second, "ROUTE: #new -> new | repo: {repo} | why: its code is there");
    ends(&w, &d, "ITEM: feature | Help page | done when: it shows");
    w.advance(1000);
    let id = item(&w, &project, "Help page")["id"].as_str().unwrap().to_string();
    ends(&w, &d, &format!("ITEM: feature | Help search | done when: it finds | from: #{id}"));
    w.advance(1000);
    w.settle();
    let it = item(&w, &project, "Help search");
    assert!(it["in_repo"].is_null(), "the Desk's own repository: {it}");
}
