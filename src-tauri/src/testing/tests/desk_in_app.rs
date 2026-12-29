//! #2067: two items that changed only the window's files were in the running Cue seconds after they landed (served in
//! place, the window reloaded), and the lead still told you they weren't on this Mac: it went by the app file's date,
//! as nothing it reads said otherwise, and its INSTALL: main built and restarted Cue for nothing. An item to check now
//! says how the running app has its work, or that it doesn't yet and why; INSTALL: main counts the reloaded window.

use super::desk_commit::{item, tick};
use super::desk_finish::{done_in_cue, installs_after_passes, lead_of};
use super::desk_install::install_goes;
use super::desk_served::{done_since_running, done_since_running_then};
use super::team::git;
use crate::testing::World;
use serde_json::json;

/// Item `id`'s line in the Desk block its lead gets.
fn lead_line(w: &World, project: &str, id: &str) -> String {
    let (block, _) = w.hub().desk_block(project, &lead_of(w, project), "", true, false);
    block.lines().find(|l| l.starts_with(&format!("- #{id} "))).unwrap_or_default().to_string()
}

#[test]
fn an_item_served_in_place_says_the_running_app_has_it() {
    let w = World::new();
    let (_, _, project, id) = done_since_running(&w, &["ui/desk.js"]);
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["finish"]["in_app"].as_str()), (Some("to_check"), Some("window")), "{it}");
    let line = lead_line(&w, &project, &id);
    assert!(line.contains("in the running Cue: its window reloaded with it, no install needed"), "{line}");
}

#[test]
fn install_main_with_only_the_window_changed_starts_nothing_as_the_running_cue_has_it() {
    let w = World::new();
    let (fake, dir, project, _) = done_since_running(&w, &["ui/desk.js"]);
    let said = w.hub().desk_lead_install(&project).unwrap_err();
    assert!(said.contains("already has main") && said.contains("the window reloaded with them") && said.contains("nothing to install"), "{said}");
    assert!(fake.started().is_empty());
    // A change to the app itself after it: that's installed.
    std::fs::write(dir.join("src-tauri/desk.rs"), "// the app's own code\n").unwrap();
    git(&dir, &["add", "src-tauri/desk.rs"]);
    git(&dir, &["commit", "-q", "-m", "the app's own code"]);
    let said = w.hub().desk_lead_install(&project).unwrap();
    assert!(said.contains("Cue's own code is newer"), "{said}");
    assert_eq!(fake.started().len(), 1);
}

#[test]
fn an_item_reviewed_after_its_install_failed_says_the_app_doesnt_have_it_till_it_does() {
    let w = World::new();
    let (fake, dir, project, id) = done_in_cue(&w);
    // Its first failed install stops it (Right away tries once more by itself).
    installs_after_passes(&project);
    install_goes(&w, &fake, &id, "failed");
    w.hub().desk_item_act(&id, "to_review", "").unwrap();
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["finish"]["in_app"].as_str(), it["finish"]["app_why"].as_str()), (Some("to_check"), Some("missing"), Some("its install failed")), "{it}");
    let line = lead_line(&w, &project, &id);
    assert!(line.contains("not in the running Cue yet: its install failed"), "{line}");
    // A later install brings it in: it says so by itself.
    fake.runs(git(&dir, &["rev-parse", "HEAD"]).trim());
    tick(&w);
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["finish"]["in_app"].as_str(), it["finish"]["app_why"].as_str()), (Some("to_check"), Some("installed"), None), "{it}");
}

#[test]
fn an_item_on_a_desk_that_installs_nothing_says_the_app_doesnt_have_it() {
    let w = World::new();
    let nothing = |_: &World, dir: &std::path::Path, _: &str| {
        let project = dir.file_name().unwrap().to_string_lossy().to_string();
        crate::desk::lands::save(&project, crate::desk::lands::Place::Cue, &json!({ "where": "shared", "check": "none", "after": "nothing" })).unwrap();
    };
    let (fake, _, project, id) = done_since_running_then(&w, &["src-tauri/desk.rs"], false, false, "Fixed.", &[], nothing);
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["finish"]["in_app"].as_str()), (Some("to_check"), Some("missing")), "{it}");
    let line = lead_line(&w, &project, &id);
    assert!(line.contains("not in the running Cue yet: this Desk doesn't install Cue after landing"), "{line}");
    assert!(fake.started().is_empty());
}

#[test]
fn an_item_that_changed_only_tests_says_nothing_of_the_app() {
    let w = World::new();
    let (_, _, project, id) = done_since_running(&w, &["tests/ui/specs/desk.spec.mjs"]);
    let it = item(&w, &project, "Header jumps");
    assert!(it["finish"]["in_app"].is_null(), "{it}");
    assert!(!lead_line(&w, &project, &id).contains("running Cue"));
}
