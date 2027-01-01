//! A Desk made in New Desk for a folder on another machine, "box" (#2116): its new sessions start there with nothing
//! ticked by hand; one made before that is put right when Cue starts; a place you picked is never overwritten; and a
//! Desk whose folder is on this Mac still starts here. Its whole days are in `machines.rs`.

use super::super::desk::{desk, ends};
use super::super::desk_commit::item;
use super::super::desk_health::{free_on_box, set_disk};
use crate::hosted::Agent;
use crate::testing::{FakeSsh, World};
use serde_json::{json, Value};

/// The machine session `sid` runs on ("" for this Mac).
fn machine_of(w: &World, sid: &str) -> String {
    w.hub().session_origin(sid).map(|o| o.machine).unwrap_or_default()
}

/// A Desk made for a folder on box, as New Desk sends it (`lands` with it; no place ticked for new sessions):
/// (Desk, lead, its folder there), and the machine (kept for the test).
fn desk_of_a_folder_on_box(w: &World, lands: Value) -> ((String, String, String), FakeSsh) {
    let dir = w.home().join("shop");
    std::fs::create_dir_all(&dir).unwrap();
    super::super::team::git(&dir, &["init", "-q", "-b", "main"]);
    super::super::team::git(&dir, &["-c", "user.email=t@example.com", "-c", "user.name=T", "commit", "-q", "--allow-empty", "-m", "start"]);
    let ssh = FakeSsh::new();
    ssh.host("box", &set_disk());
    free_on_box(&ssh, 50 * 1024 * 1024);
    crate::machines::add("box", "").unwrap();
    let r = crate::desk::hub::lead::desk_start_on_lands(w.hub(), "box", &dir.to_string_lossy(), true, Some("Shop"), Agent::Claude, None, Some(&lands)).unwrap();
    w.settle();
    let folder = w.hub().read(|st| st.desk.spaces[r["id"].as_str().unwrap()].folder.clone());
    ((r["id"].as_str().unwrap().to_string(), r["sid"].as_str().unwrap().to_string(), folder), ssh)
}

const HEADER: &str = "ITEM: bug | Header jumps | done when: it's right\nROUTE: #new -> new | why: next";

/// The machine item `title`'s session runs on.
fn held_on(w: &World, project: &str, title: &str) -> String {
    let it = item(w, project, title);
    machine_of(w, it["holder"]["sid"].as_str().unwrap_or_else(|| panic!("nobody took it: {it}")))
}

#[test]
fn a_new_desk_for_a_folder_on_another_machine_starts_its_work_there() {
    let w = World::new();
    let ((project, lead, _), _ssh) = desk_of_a_folder_on_box(&w, json!({}));
    assert_eq!(desk(&w, &project)["machines"]["picked"], json!(["box"]), "its settings show box ticked");
    ends(&w, &lead, HEADER);
    w.advance(5000);
    assert_eq!(held_on(&w, &project, "Header jumps"), "box");
}

#[test]
fn a_desk_stuck_on_another_machines_folder_starts_its_waiting_items_there() {
    let w = World::new();
    let ((project, lead, folder), _ssh) = desk_of_a_folder_on_box(&w, json!({}));
    // As one made before #2116 was saved: its folder on box, and no place for new sessions.
    crate::config::update("project.machine", |_| Some(json!({ &project: { "machine": "", "folders": { "box": folder } } }))).unwrap();
    ends(&w, &lead, HEADER);
    w.advance(5000);
    let it = item(&w, &project, "Header jumps");
    assert!(it["holder"].is_null() && it["start_failed"].as_str().is_some_and(|e| e.contains("no folder known")), "stuck: {it}");
    // Cue starts: the Desk is put right, and the item goes by itself.
    w.hub().desk_settle_places();
    w.tick(true);
    w.advance(5000);
    assert_eq!(held_on(&w, &project, "Header jumps"), "box");
    assert!(item(&w, &project, "Header jumps")["start_failed"].as_str().unwrap_or_default().is_empty());
}

#[test]
fn a_place_you_picked_for_new_sessions_is_never_overwritten() {
    let w = World::new();
    // Picked in what New Desk sends: kept over the folder's machine.
    let ((project, _, folder), _ssh) = desk_of_a_folder_on_box(&w, json!({ "machines": ["", "box"] }));
    let picked = |w: &World| {
        w.hub().desk_settle_places();
        desk(w, &project)["machines"]["picked"].clone()
    };
    assert_eq!(picked(&w), json!(["", "box"]));
    // This Mac alone, either way the settings send it.
    for set in [json!({ "machines": [""] }), json!({ "machine": "" })] {
        w.hub().desk_lands_set(&project, &json!({ "machines": ["box"], "machine_folders": { "box": folder } })).unwrap();
        assert_eq!(picked(&w), json!(["box"]));
        w.hub().desk_lands_set(&project, &set).unwrap();
        assert_eq!(picked(&w), json!([""]), "{set}");
    }
}

#[test]
fn a_desk_with_a_folder_on_this_mac_still_starts_here() {
    let w = World::new();
    super::super::team::main_repo(&w);
    let r = crate::ipc::desk_start_with_agent(w.hub(), &w.home().to_string_lossy(), true, Some("Here"), Agent::Claude).unwrap();
    let (project, lead) = (r["id"].as_str().unwrap().to_string(), r["sid"].as_str().unwrap().to_string());
    w.hub().desk_settle_places();
    assert_eq!(crate::desk::machine_pref::of(&project), Default::default(), "nothing saved for it");
    ends(&w, &lead, HEADER);
    w.advance(5000);
    assert_eq!(held_on(&w, &project, "Header jumps"), "");
}
