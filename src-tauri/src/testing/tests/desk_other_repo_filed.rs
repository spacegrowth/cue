//! An item filed by a session at work in another repository (#1832, desk/hub/turn/heard.rs `filer_repo`): it works in
//! that repository, so the lead's plain `ROUTE: #<id> -> new` starts it there with a copy of that repository, never of
//! the Desk's own.

use super::desk_commit::{ends, item};
use super::desk_other_repo::desk_routing_in;
use super::desk_other_repo::second_repo;
use super::team::main_repo;
use crate::testing::World;
use std::path::PathBuf;

#[test]
fn an_item_filed_by_a_session_in_another_repo_works_and_starts_in_that_repo() {
    let w = World::new();
    let dir = main_repo(&w);
    let second = second_repo(&dir);
    let (_, _, project, _, d) = desk_routing_in(&w, &dir, &second, "ROUTE: #new -> new | repo: {repo} | why: its code is there");
    let by = item(&w, &project, "Login screen")["holder"]["sid"].as_str().unwrap().to_string();
    ends(&w, &by, "Working.\nITEM: bug | Logout button missing | you'll see: a logout button | done when: it logs out | why: another screen");
    w.advance(1000);
    w.settle();
    let it = item(&w, &project, "Logout button missing");
    assert_eq!(it["in_repo"]["repo"], second.to_string_lossy().as_ref(), "filed in the second repository: {it}");
    let id = it["id"].as_str().unwrap().to_string();
    ends(&w, &d, &format!("ROUTE: #{id} -> new | why: a fresh session"));
    w.advance(1000);
    w.settle();
    let it = item(&w, &project, "Logout button missing");
    let holder = it["holder"]["sid"].as_str().unwrap_or_else(|| panic!("nobody took it: {it}")).to_string();
    let cwd = w.snapshot().session(&holder)["cwd"].as_str().unwrap().to_string();
    assert_eq!(PathBuf::from(&cwd).canonicalize().unwrap(), second, "its session starts in the second repository");
    let copy = PathBuf::from(it["tree"]["path"].as_str().unwrap_or_else(|| panic!("no copy: {it}")));
    assert!(copy.starts_with(&second), "a copy of the second repository, not the Desk's: {}", copy.display());
}

#[test]
fn an_item_filed_by_a_session_in_the_desks_repo_stays_in_it() {
    let w = World::new();
    let dir = main_repo(&w);
    let second = second_repo(&dir);
    let (_, _, project, h, _) = desk_routing_in(&w, &dir, &second, "ROUTE: #new -> new | repo: {repo} | why: its code is there");
    ends(&w, &h, "ITEM: bug | Menu label typo | you'll see: the right label | done when: it reads right | why: separate");
    w.advance(1000);
    w.settle();
    let it = item(&w, &project, "Menu label typo");
    assert!(it["in_repo"].is_null(), "the Desk's own repository: {it}");
}
