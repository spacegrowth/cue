//! Items go only to machines that can do them (#1021, desk/hub/landing/fit.rs): before a new session starts, Cue asks
//! each place what it has for the Desk; an item needing something a place lacks (here: the Desk's build step, a script
//! only one folder has) starts on the Desk's landing machine, and the lead hears why. A Desk landing on this Mac, and
//! one landing on "box" (a machine whose commands run in place, on a clone of the same project).

use super::desk_commit::{ends, item};
use super::desk_remote::{routed_there, routed_there_with};
use crate::testing::World;
use std::path::Path;

/// A build script in `folder`, ready to run.
fn build_script(folder: &Path) {
    let p = folder.join("build.sh");
    std::fs::write(&p, "#!/bin/sh\ntrue\n").unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// What lead `lead` was sent, or its Desk's feed holds for it, with `words` in it.
fn told(w: &World, project: &str, lead: &str, words: &str) -> String {
    let sent = w.hosted.sent().into_iter().filter(|(s, t)| s == lead && t.contains(words)).map(|(_, t)| t).last();
    sent.or_else(|| w.hub().read(|st| st.desk.feed.get(project).and_then(|f| f.rows.iter().find(|r| r.words.contains(words)).map(|r| r.words.clone())))).unwrap_or_default()
}

#[test]
fn a_desk_landing_here_keeps_an_item_off_a_machine_that_cant_build_it_until_that_machine_can() {
    let w = World::new();
    let ((dir, _, there, project, _, _), _ssh) = routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    // New items start on box only; its check builds with a script only this Mac's folder has.
    build_script(&dir);
    w.hub().desk_lands_set(&project, &serde_json::json!({ "machines": ["box"], "machine_folders": { "box": there.to_string_lossy() }, "check": "command", "check_steps": ["[Build] ./build.sh"] })).unwrap();
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> new | why: next");
    w.advance(1000);
    let it = item(&w, &project, "Footer jumps");
    assert!(it["holder"]["sid"].as_str().is_some(), "started: {it}");
    assert_eq!(it["machine"].as_str().unwrap_or(""), "", "on this Mac, where the Desk lands: {it}");
    let why = told(&w, &project, &lead, "won't start on box");
    assert!(why.contains("./build.sh, to build it") && why.contains("this Mac, where this Desk's work lands"), "the lead hears why: {why}");
    // Known now: the next route's reply says it at once.
    ends(&w, &lead, "ITEM: bug | Menu jumps | done when: it stays put\nROUTE: #new -> new | why: next");
    w.advance(1000);
    let menu = item(&w, &project, "Menu jumps");
    assert_eq!(menu["machine"].as_str().unwrap_or(""), "", "{menu}");
    let id = menu["id"].as_str().unwrap();
    assert!(!told(&w, &project, &lead, &format!("#{id} won't start on box")).is_empty(), "said with the route");
    // Box gets the script, and its check in Settings → Machines asks again: it can build it now.
    build_script(&there);
    let desks = w.hub().desk_fit_of_machine("box");
    assert!(desks.iter().any(|d| d["desk"] == project.as_str() && d["lacks"].is_null()), "{desks:?}");
    ends(&w, &lead, "ITEM: bug | Sidebar jumps | done when: it stays put\nROUTE: #new -> new | why: next");
    w.advance(1000);
    let side = item(&w, &project, "Sidebar jumps");
    assert_eq!(side["machine"].as_str(), Some("box"), "box can do it now: {side}");
}

#[test]
fn a_desk_landing_on_a_machine_starts_an_item_there_when_this_mac_cant_build_it() {
    let w = World::new();
    let ((_, _, there, project, _, _), _ssh) = routed_there_with(&w, |w, project, dir| {
        let there = dir.join("there");
        w.hub().desk_lands_set(project, &serde_json::json!({ "machine": "box", "machine_folder": there.to_string_lossy() })).unwrap();
        w.hub().desk_lands_set(project, &serde_json::json!({ "lands_on": "box" })).unwrap();
    });
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    // New items start on this Mac only; the build script is only in box's folder.
    build_script(&there);
    w.hub().desk_lands_set(&project, &serde_json::json!({ "machines": [""], "check": "command", "check_steps": ["./build.sh"] })).unwrap();
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> new | why: next");
    w.advance(1000);
    let it = item(&w, &project, "Footer jumps");
    assert!(it["holder"]["sid"].as_str().is_some(), "started: {it}");
    assert_eq!(it["machine"].as_str(), Some("box"), "on box, where the Desk lands: {it}");
    let why = told(&w, &project, &lead, "won't start on this Mac");
    assert!(why.contains("./build.sh, to build it") && why.contains("box, where this Desk's work lands"), "the lead hears why: {why}");
    // The lead naming this Mac itself: it still starts where the work lands, and the route's reply says why.
    ends(&w, &lead, "ITEM: bug | Menu jumps | done when: it stays put\nROUTE: #new -> new | on: this Mac | why: next");
    w.advance(1000);
    let menu = item(&w, &project, "Menu jumps");
    assert_eq!(menu["machine"].as_str(), Some("box"), "{menu}");
    let id = menu["id"].as_str().unwrap();
    assert!(!told(&w, &project, &lead, &format!("#{id} won't start on this Mac")).is_empty(), "said with the route");
}
