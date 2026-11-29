//! #967: a DONE that lands nothing new skips the build, install and restart: to check, or closed at once when you
//! said it's done. One that landed something is installed as before.

use super::desk_commit::{commits, ends, item, tick};
use super::desk_finish::*;
use super::team::git;
use crate::testing::World;
use std::sync::Arc;

/// An item done in this Cue's source and in the running Cue, sent back by you, with another
/// change to the app on main since that the running Cue doesn't have: (fake, repo, project, id, holder).
fn installed_then_sent_back(w: &World) -> (Arc<Fake>, std::path::PathBuf, String, String, String) {
    let (fake, dir, project, id) = done_in_cue(w);
    let head = git(&dir, &["rev-parse", "HEAD"]).trim().to_string();
    fake.runs(&head);
    tick(w);
    assert_eq!(item(w, &project, "Header jumps")["state"], "to_check", "installed");
    w.hub().desk_item_act(&id, "send_back", "Check the header once more").unwrap();
    w.settle();
    std::fs::create_dir_all(dir.join("src-tauri/src")).unwrap();
    std::fs::write(dir.join("src-tauri/src/other.rs"), "// another item's\n").unwrap();
    git(&dir, &["add", "-f", "src-tauri/src/other.rs"]);
    git(&dir, &["commit", "-q", "-m", "Another item's change"]);
    let h = holder(w, &project);
    (fake, dir, project, id, h)
}

#[test]
fn a_done_that_lands_nothing_goes_to_check_without_an_install() {
    let w = World::new();
    let (fake, dir, project, id, h) = installed_then_sent_back(&w);
    let before = commits(&dir);
    let check = format!("CHECK: #{id} | Where: the Desk | Do: open the header | Expect: it stays put");
    // Sent back once as nothing new (#811), then its DONE with what you check.
    ends(&w, &h, &format!("Nothing to change.\nDONE: #{id}\n{check}"));
    assert_eq!(item(&w, &project, "Header jumps")["state"], "working");
    ends(&w, &h, &format!("Looked again: nothing to change.\nDONE: #{id}\n{check}"));
    w.settle();
    let shown = item(&w, &project, "Header jumps");
    assert_eq!((shown["state"].as_str(), shown["finish"]["step"].as_str()), (Some("to_check"), Some("checked")), "straight to your check, no install queued: {shown}");
    w.advance(31 * 60_000);
    tick(&w);
    assert!(fake.started().is_empty(), "nothing built or installed: {:?}", fake.started());
    assert_eq!(commits(&dir), before, "nothing committed");
}

#[test]
fn a_done_that_lands_nothing_after_you_said_close_it_goes_straight_to_done() {
    let w = World::new();
    let (fake, dir, project, id, h) = installed_then_sent_back(&w);
    let before = commits(&dir);
    // You told the lead it's done.
    w.hub().write(|st| st.desk.item_mut(&id).unwrap().close_on_check = true);
    ends(&w, &h, &format!("Nothing to change.\nDONE: #{id}"));
    w.settle();
    let shown = item(&w, &project, "Header jumps");
    assert_eq!(shown["state"], "done", "closed, not sent back nor to check: {shown}");
    w.advance(31 * 60_000);
    tick(&w);
    assert!(fake.started().is_empty(), "nothing built or installed: {:?}", fake.started());
    assert_eq!(commits(&dir), before, "nothing committed");
}

#[test]
fn a_done_that_landed_something_is_still_installed() {
    let w = World::new();
    let (fake, dir, project, id) = done_in_cue(&w);
    let head = git(&dir, &["rev-parse", "HEAD"]).trim().to_string();
    let shown = item(&w, &project, "Header jumps");
    assert_eq!((shown["state"].as_str(), shown["finish"]["step"].as_str(), shown["finish"]["commit"].as_str()), (Some("finishing"), Some("queued"), Some(head.as_str())), "{shown}");
    w.hub().desk_item_act(&id, "install_now", "").unwrap();
    w.settle();
    assert_eq!(fake.started().len(), 1, "built and installed");
}
