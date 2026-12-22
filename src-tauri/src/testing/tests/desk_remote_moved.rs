//! An item worked on another machine lands with its branch there as it is when it lands, never the older commit
//! fetched at its DONE (#1877: #1864 landed without the test fix its session committed a minute after its DONE).
//! desk/hub/landing/went_on.rs `land_remote_moved`, desk/hub/turn/heard.rs (a DONE again while finishing).

use super::desk_commit::{item, tick};
use super::desk_remote::{done_there, routed_there, works_there};
use super::team::git;
use crate::testing::World;
use std::path::Path;

/// The main checkout here, marked as mid-merge: a landing waits in the line (main_line.rs `in_progress`).
fn mid_merge(dir: &Path, on: bool) {
    let head = git(dir, &["rev-parse", "--git-path", "MERGE_HEAD"]).trim().to_string();
    let at = dir.join(head);
    if on {
        std::fs::write(&at, git(dir, &["rev-parse", "HEAD"])).unwrap();
    } else {
        std::fs::remove_file(&at).unwrap();
    }
}

#[test]
fn a_commit_there_made_while_its_landing_runs_is_never_left_out_and_its_holder_is_told_to_name_it() {
    let w = World::new();
    let ((dir, _, there, project, id, h), _ssh) = routed_there(&w);
    let before = git(&dir, &["rev-parse", "HEAD"]).trim().to_string();
    works_there(&there, &id, "a.txt", "a\n", "first go");
    let done = done_there(&there, &id);
    // Fetched at its DONE; its session commits its fix there while the landing reads that fetched copy.
    let (t, i) = (there.clone(), id.clone());
    crate::desk::hub::landing::tree_files::during_snapshot("read", move || works_there(&t, &i, "b.txt", "b\n", "the fix"));
    super::desk_commit::ends(&w, &h, &done);
    w.advance(1000);
    assert_eq!(git(&dir, &["rev-parse", "HEAD"]).trim(), before, "not landed without the fix");
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"].as_str(), Some("finishing"), "{it}");
    assert!(it["finish"]["wait"].as_str().unwrap_or("").starts_with("Waiting for its branch"), "{it}");
    let told = w.hosted.sent().into_iter().filter(|(s, t)| *s == h && t.contains("waits for its branch")).map(|(_, t)| t).collect::<Vec<_>>();
    assert!(told.len() == 1 && told[0].contains(&format!("DONE: #{id} | branch: desk/{id} | commit:")), "{told:?}");
    // Its DONE naming the fix: landed with it.
    super::desk_commit::ends(&w, &h, &done_there(&there, &id));
    w.advance(1000);
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), format!("Header jumps (#{id})"));
    assert_eq!(git(&dir, &["show", "--name-only", "--format=", "HEAD"]).trim(), "a.txt\nb.txt");
}

#[test]
fn a_done_again_naming_a_newer_commit_while_it_waits_in_the_line_lands_that_commit() {
    let w = World::new();
    let ((dir, _, there, project, id, h), _ssh) = routed_there(&w);
    let before = git(&dir, &["rev-parse", "HEAD"]).trim().to_string();
    works_there(&there, &id, "a.txt", "a\n", "first go");
    mid_merge(&dir, true);
    super::desk_commit::ends(&w, &h, &done_there(&there, &id));
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["finish"]["step"].as_str(), it["finish"]["wait"].as_str()), (Some("line"), Some("The main checkout is in the middle of a merge")), "fetched, waiting in the line: {it}");
    // Its session goes on after DONE: a fix committed there, and its DONE again naming it.
    works_there(&there, &id, "b.txt", "b\n", "the fix");
    super::desk_commit::ends(&w, &h, &done_there(&there, &id));
    mid_merge(&dir, false);
    w.advance(61_000);
    tick(&w);
    tick(&w);
    assert_ne!(git(&dir, &["rev-parse", "HEAD"]).trim(), before, "landed");
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), format!("Header jumps (#{id})"));
    assert_eq!(git(&dir, &["show", "--name-only", "--format=", "HEAD"]).trim(), "a.txt\nb.txt", "with the fix made after its first DONE");
    assert!(!w.hosted.sent().into_iter().any(|(s, t)| s == h && t.contains("waits for its branch")), "nothing asked of its holder");
}
