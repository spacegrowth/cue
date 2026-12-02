//! A Desk's steps after landing gathered till you say install (#1264, desk/hub/landing/steps_queue.rs): with "When
//! you say install" picked, a finished item waits on main under Waiting to install, nothing runs by itself, and
//! Install now (or the lead's INSTALL: main) runs the steps once, here or on the machine the Desk lands on ("box",
//! a stand-in whose commands run in place). The app's own installer never takes them.

use super::desk_commit::{ends, item, routed_with, tick};
use super::desk_lands::{set, Checker};
use super::desk_remote::routed_there_with;
use super::team::git;
use crate::testing::World;
use serde_json::json;
use std::path::Path;
use std::sync::Arc;

/// The holder's work in its copy, and its DONE.
fn done_here(w: &World, project: &str, id: &str, h: &str) {
    let path = item(w, project, "Header jumps")["tree"]["path"].as_str().unwrap().to_string();
    std::fs::write(Path::new(&path).join("a.txt"), "a\n").unwrap();
    ends(w, h, &format!("Fixed.\nDONE: #{id}"));
}

#[test]
fn a_desks_steps_after_landing_wait_to_install_and_run_on_install_now() {
    let w = World::new();
    let checker = Arc::new(Checker::default());
    w.hub().desk_set_installer(checker.clone());
    let ran = w.home().join("installed").to_string_lossy().to_string();
    let (dir, project, id, h) = routed_with(&w, |w, h, _| set(w, h, json!({ "after": "command", "after_steps": [format!("[Install] echo in >> {ran}")], "after_when": "queue" })), |_, _, _| {});
    let lands = super::desk::desk(&w, &project)["lands"]["set"].clone();
    assert_eq!((lands["after_when"].as_str(), lands["after_names"].clone()), (Some("queue"), json!({ "installing": "Install" })), "the group reads Waiting to install, its button Install now: {lands}");
    done_here(&w, &project, &id, &h);
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), format!("Header jumps (#{id})"), "landed");
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["finish"]["step"].as_str(), it["finish"]["steps_wait"].as_bool()), (Some("finishing"), Some("queued"), Some(true)), "waiting to install: {it}");
    assert!(!Path::new(&ran).exists(), "its step didn't run as it landed");
    // Nothing runs by itself, however long it waits; the app's installer never takes it.
    w.advance(31 * 60_000);
    tick(&w);
    assert_eq!(item(&w, &project, "Header jumps")["finish"]["step"], "queued");
    assert!(!Path::new(&ran).exists());
    assert_eq!(w.snapshot().0["desk"]["install_at"].as_u64().unwrap_or(0), 0, "no app install due for it");
    // Install now on the group (the window's, as the lead's INSTALL: main).
    let said = w.hub().desk_lead_install(&project).unwrap();
    assert!(said.contains(&format!("#{id}")), "{said}");
    w.settle();
    w.advance(1000);
    assert_eq!(std::fs::read_to_string(&ran).unwrap_or_default(), "in\n", "run once, in the project's folder");
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"].as_str(), Some("to_check"), "{it}");
    assert!(w.hub().desk_lead_install(&project).is_err(), "nothing waits now");
}

#[test]
fn a_failed_step_on_install_now_stops_the_item_on_a_question_saying_which() {
    let w = World::new();
    w.hub().desk_set_installer(Arc::new(Checker::default()));
    let (_, project, id, h) = routed_with(&w, |w, h, _| set(w, h, json!({ "after": "command", "after_steps": ["[Deploy] echo broke; exit 3"], "after_when": "queue" })), |_, _, _| {});
    assert_eq!(super::desk::desk(&w, &project)["lands"]["set"]["after_names"], json!({ "installing": "Deploy" }), "Waiting for deploy, Deploy now");
    done_here(&w, &project, &id, &h);
    assert_eq!(item(&w, &project, "Header jumps")["finish"]["step"], "queued");
    // Install now on the item itself.
    w.hub().desk_item_act(&id, "install_now", "").unwrap();
    w.settle();
    w.advance(1000);
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["finish"]["step"].as_str(), it["state"].as_str()), (Some("after_failed"), Some("finishing")), "{it}");
    assert!(it["finish"]["question"].as_str().unwrap_or("").contains("\"Deploy\""), "says which step: {it}");
}

#[test]
fn on_a_desk_that_lands_on_another_machine_the_steps_wait_and_run_there_on_install_now() {
    let w = World::new();
    let ((dir, _, there, project, id, h), _ssh) = routed_there_with(&w, |w, project, dir| {
        let there = dir.join("there");
        w.hub().desk_lands_set(project, &json!({ "machine": "box", "machine_folder": there.to_string_lossy() })).unwrap();
        w.hub().desk_lands_set(project, &json!({ "lands_on": "box" })).unwrap();
        w.hub().desk_lands_set(project, &json!({ "after": "command", "after_steps": ["[Install] echo in >> installed-there"], "after_when": "queue" })).unwrap();
    });
    let branch = format!("desk/{id}");
    git(&there, &["checkout", "-q", "-b", &branch, "main"]);
    std::fs::write(there.join("fix.txt"), "fixed\n").unwrap();
    git(&there, &["add", "-f", "fix.txt"]);
    git(&there, &["commit", "-q", "-m", "work"]);
    let sha = git(&there, &["rev-parse", &branch]).trim().to_string();
    ends(&w, &h, &format!("Fixed.\nDONE: #{id} | branch: {branch} | commit: {sha}"));
    w.advance(1000);
    assert_eq!(git(&there, &["log", "-1", "--format=%s", "main"]).trim(), format!("Header jumps (#{id})"), "landed there");
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["finish"]["step"].as_str(), it["finish"]["steps_wait"].as_bool()), (Some("finishing"), Some("queued"), Some(true)), "waiting to install: {it}");
    assert!(!there.join("installed-there").exists(), "nothing ran as it landed");
    w.hub().desk_lead_install(&project).unwrap();
    w.settle();
    w.advance(1000);
    assert_eq!(std::fs::read_to_string(there.join("installed-there")).unwrap_or_default(), "in\n", "run once, in the folder on the machine");
    assert!(!dir.join("installed-there").exists(), "not here");
    assert_eq!(item(&w, &project, "Header jumps")["state"].as_str(), Some("to_check"));
}

#[test]
fn the_lead_sets_it_with_a_lands_line_you_confirm() {
    let w = World::new();
    crate::logs::repos::known_now(&w.home().to_string_lossy());
    let (_h, project) = super::desk::holder(&w);
    w.hub().desk_lands_set(&project, &json!({ "where": "shared", "how": "owner", "after": "command", "after_steps": ["[Deploy] make deploy"] })).unwrap();
    let l = super::desk::new_lead(&w, &project);
    let now = |w: &World| super::desk::desk(w, &project)["lands"]["set"]["after_when"].clone();
    assert_eq!(now(&w), "each");
    ends(&w, &l, "Sure.\nLANDS: after when -> queue | why: the user wants to install by hand");
    let card = w.snapshot().cards_of(&l).into_iter().find(|c| !c["tool_input"]["desk_lands"].is_null()).cloned().expect("asked");
    assert!(card["tool_input"]["desk_lands"]["after"].as_str().unwrap_or("").contains("once you say install"), "{card}");
    assert_eq!(now(&w), "each", "nothing saved before your yes");
    w.hub().respond(card["id"].as_str().unwrap(), crate::model::Decision { behavior: "allow".into(), answers: Some(json!({ "q": "Yes" })), ..Default::default() });
    w.settle();
    w.advance(1000);
    assert_eq!(now(&w), "queue");
}
