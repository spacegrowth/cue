//! Build files kept from filling the disk (desk/hub/landing/disk.rs, #1426): as an item lands, its copy's own build
//! output is cleared, once you've said yes on this Mac; before that, the lead asks you, and nothing is cleared.

use super::desk::desk;
use super::desk_commit::{ends, item, routed_with};
use super::team::git;
use crate::testing::World;
use serde_json::json;
use std::path::{Path, PathBuf};

/// A build folder as cargo leaves one: a profile with its lock and what it built.
fn build_folder(t: &Path) {
    let p = t.join("debug");
    std::fs::create_dir_all(p.join("deps")).unwrap();
    std::fs::write(p.join(".cargo-lock"), "").unwrap();
    std::fs::write(p.join("deps/cue_lib-1.rlib"), vec![0u8; 64 * 1024]).unwrap();
}

/// A routed item whose copy builds into a folder of its own under desk-targets (its `src-tauri/target` a link to it,
/// git told to ignore it as the project does): the item, its copy, that folder, the lead.
fn with_build(w: &World) -> (String, String, PathBuf, PathBuf, String) {
    let (dir, project, id, h) = routed_with(w, |_, _, _| {}, |_, _, _| {});
    let path = PathBuf::from(item(w, &project, "Header jumps")["tree"]["path"].as_str().unwrap());
    let common = PathBuf::from(git(&dir, &["rev-parse", "--path-format=absolute", "--git-common-dir"]).trim());
    std::fs::create_dir_all(common.join("info")).unwrap();
    std::fs::write(common.join("info/exclude"), "src-tauri/target\n").unwrap();
    let own = dir.join(".claude/worktrees/desk-targets").join(path.file_name().unwrap());
    build_folder(&own);
    std::fs::create_dir_all(path.join("src-tauri")).unwrap();
    let _ = std::fs::remove_file(path.join("src-tauri/target"));
    std::os::unix::fs::symlink(&own, path.join("src-tauri/target")).unwrap();
    std::fs::write(path.join("a.txt"), "a\n").unwrap();
    // The Desk's setting names that folder, keyed to the copy that landed (Cue's own Desk sets the same).
    let b = crate::desk::build_files::BuildFiles { clear: vec!["{repo}/.claude/worktrees/desk-targets/{copy}".into()], trim: vec![] };
    crate::desk::build_files::set(&project, Some(&b)).unwrap();
    let lead = desk(w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    (project, id, path, own, format!("{h}\n{lead}"))
}

fn disk_card(w: &World, lead: &str) -> Option<serde_json::Value> {
    w.snapshot().cards_of(lead).into_iter().find(|c| c["tool_input"]["desk_disk"].is_string()).cloned()
}

fn settle(w: &World) {
    for _ in 0..3 {
        w.settle();
        w.advance(1000);
    }
    w.settle();
}

#[test]
fn with_your_yes_a_landed_items_copy_build_output_is_cleared_at_once() {
    let w = World::new();
    crate::desk::hub::landing::disk::allow("");
    let (_, id, path, own, hl) = with_build(&w);
    let (h, lead) = hl.split_once('\n').unwrap();
    ends(&w, h, &format!("Fixed.\nDONE: #{id}"));
    settle(&w);
    assert!(!path.exists(), "the copy is gone");
    assert!(!own.join("debug/deps").exists(), "its build output is cleared");
    assert!(own.join("debug/.cargo-lock").exists(), "cargo's lock stays");
    assert!(disk_card(&w, lead).is_none(), "nothing asked: you said yes");
}

/// Item `id` worked in `folder` (its own session's folder, as on another machine): as it lands there (#1487).
fn landed_from(w: &World, id: &str, folder: &Path) {
    let folder = folder.to_string_lossy().to_string();
    w.hub().write(|st| st.desk.item_mut(id).unwrap().remote = Some(crate::desk::RemoteWork { folder, branch: format!("desk/{id}"), ..Default::default() }));
    w.hub().desk_disk_landed_there(id);
    settle(w);
}

#[test]
fn a_finished_item_worked_in_a_folder_of_its_own_has_that_folders_build_output_cleared_and_never_the_projects() {
    let w = World::new();
    crate::desk::hub::landing::disk::allow("");
    let (dir, project, id, _) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let common = PathBuf::from(git(&dir, &["rev-parse", "--path-format=absolute", "--git-common-dir"]).trim());
    std::fs::create_dir_all(common.join("info")).unwrap();
    std::fs::write(common.join("info/exclude"), "src-tauri/target\n").unwrap();
    let b = crate::desk::build_files::BuildFiles { clear: vec!["src-tauri/target".into()], trim: vec![] };
    crate::desk::build_files::set(&project, Some(&b)).unwrap();
    // Its holder's own copy, made by hand there, not by Cue.
    let there = dir.join(format!("own-{id}"));
    git(&dir, &["worktree", "add", "-q", "--detach", &there.to_string_lossy()]);
    build_folder(&there.join("src-tauri/target"));
    build_folder(&dir.join("src-tauri/target"));
    landed_from(&w, &id, &there);
    assert!(!there.join("src-tauri/target/debug/deps").exists(), "its folder's build output is cleared");
    assert!(there.join("src-tauri/target/debug/.cargo-lock").exists(), "cargo's lock stays");
    // Worked in the project's folder itself: never cleared.
    landed_from(&w, &id, &dir);
    assert!(dir.join("src-tauri/target/debug/deps/cue_lib-1.rlib").exists(), "the project's own build folder stays");
}

#[test]
fn before_your_yes_nothing_is_cleared_and_the_lead_asks_you_once() {
    let w = World::new();
    let (project, id, _, own, hl) = with_build(&w);
    let (h, lead) = hl.split_once('\n').unwrap();
    ends(&w, h, &format!("Fixed.\nDONE: #{id}"));
    settle(&w);
    assert!(own.join("debug/deps/cue_lib-1.rlib").exists(), "nothing cleared before you say so");
    let card = disk_card(&w, lead).expect("the lead asks");
    let q = card["tool_input"]["questions"][0]["question"].as_str().unwrap().to_string();
    assert!(q.starts_with("Clear build files on this Mac? It removes {repo}/.claude/worktrees/desk-targets/{copy} in each finished item's copy ("), "{q}");
    assert!(q.contains(&format!(" KB in #{id}'s now) as it lands;")), "{q}");
    assert!(q.contains("never in a copy with work not committed, never while it's building"), "{q}");
    let choices: Vec<&str> = card["tool_input"]["questions"][0]["options"].as_array().unwrap().iter().map(|o| o["label"].as_str().unwrap()).collect();
    assert_eq!(choices, ["Yes", "Not now"]);
    assert!(!crate::desk::hub::landing::disk::allowed(""));
    assert!(w.hub().respond(card["id"].as_str().unwrap(), crate::model::Decision { behavior: "allow".into(), answers: Some(json!({ q: "Yes" })), ..Default::default() }));
    settle(&w);
    assert!(crate::desk::hub::landing::disk::allowed(""), "your yes is kept");
    // The Desk shows this Mac's free space, and that build files are cleared there now.
    let disk = desk(&w, &project)["disk"].clone();
    let mac = disk.as_array().and_then(|a| a.iter().find(|m| m["name"] == "")).cloned().expect("this Mac is listed");
    assert_eq!(mac["label"], "this Mac");
    assert_eq!(mac["ok"], true, "{mac}");
    assert!(mac["free_kb"].as_u64().is_some_and(|k| k > 0), "seen as it landed: {mac}");
}
