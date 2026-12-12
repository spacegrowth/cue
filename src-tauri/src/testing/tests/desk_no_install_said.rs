//! #1646: three items landed one evening with Cue in Applications left on its morning build and nothing said why:
//! two changed only the window's files (served in place, the window reloaded) and one only a test (nothing to
//! install). Each such landing now says in its Desk's Activity that no install was needed, and why, as an install
//! says "Cue updated to …"; an item that changes the app still gets its install.

use super::desk::desk;
use super::desk_served::done_since_running;
use super::team::git;
use crate::testing::World;
use serde_json::Value;

/// The Activity lines Cue noted for item `id` on Desk `project`: (text, why, act).
fn cue_lines(w: &World, project: &str, id: &str) -> Vec<(String, String, String)> {
    let all = desk(w, project)["decisions"].as_array().cloned().unwrap_or_default();
    let s = |d: &Value, k: &str| d[k].as_str().unwrap_or_default().to_string();
    all.iter().filter(|d| d["item_id"] == id && d["by"] == "Cue").map(|d| (s(d, "text"), s(d, "why"), s(d, "act"))).collect()
}

#[test]
fn an_item_served_in_place_says_the_window_updated_with_no_install() {
    let w = World::new();
    let (fake, dir, project, id) = done_since_running(&w, &["ui/desk.js"]);
    let head = git(&dir, &["rev-parse", "HEAD"]).trim().to_string();
    let lines = cue_lines(&w, &project, &id);
    let want = format!("Cue's window updated to {} with #{id}, no install", &head[..7]);
    assert!(lines.iter().any(|(t, why, act)| *t == want && why.contains("only the window's files changed") && act == "install"), "{lines:?}");
    assert!(fake.started().is_empty());
}

#[test]
fn an_item_that_changed_only_tests_says_it_needs_no_install() {
    let w = World::new();
    let (fake, _, project, id) = done_since_running(&w, &["tests/ui/specs/desk.spec.mjs"]);
    let lines = cue_lines(&w, &project, &id);
    let want = format!("#{id} needs no install");
    assert!(lines.iter().any(|(t, why, _)| *t == want && why.contains("only tests or documents")), "{lines:?}");
    w.advance(30 * 60_000);
    assert!(fake.started().is_empty());
}

#[test]
fn an_item_that_changed_the_app_says_nothing_of_the_kind_and_is_installed() {
    let w = World::new();
    let (fake, _, project, id) = done_since_running(&w, &["ui/desk.js", "src-tauri/desk.rs"]);
    assert!(cue_lines(&w, &project, &id).iter().all(|(t, ..)| !t.contains("no install")), "{:?}", cue_lines(&w, &project, &id));
    w.advance(30 * 60_000);
    assert_eq!(fake.started().len(), 1, "installed");
}
