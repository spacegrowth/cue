//! A release item's work is its version lines; the next release's version commit replaces them with a newer version.
//! That is a newer release, not the earlier one's work taken back out: the earlier item stays done (#2063). Putting the
//! older version back still takes it out (desk/hub/landing/main_line.rs `taken_out_by`).

use super::desk::desk;
use super::desk_commit::{done_with, item, log_edit, tick};
use super::team::git;
use crate::testing::World;

/// The version lines of a release's files at `v`: a.txt as a package.json, b.txt as a Cargo.toml (the only files the
/// test repository keeps).
fn versions(dir: &std::path::Path, v: &str) {
    std::fs::write(dir.join("a.txt"),format!("{{\n  \"name\": \"app\",\n  \"version\": \"{v}\",\n  \"private\": true\n}}\n")).unwrap();
    std::fs::write(dir.join("b.txt"),format!("[package]\nname = \"app\"\nversion = \"{v}\"\nedition = \"2021\"\n")).unwrap();
}

fn reopened(w: &World, project: &str) -> bool {
    desk(w, project)["decisions"].as_array().cloned().unwrap_or_default().iter().any(|d| d["text"].as_str().is_some_and(|t| t.contains("took its work back out")))
}

/// A done release item whose work was the version commit from 0.2.8 to 0.2.9: (repo, project).
fn released(w: &World) -> (std::path::PathBuf, String) {
    let before = |_: &World, _: &str, dir: &std::path::Path| {
        versions(dir, "0.2.8");
        git(dir, &["add", "a.txt", "b.txt"]);
        git(dir, &["commit", "-q", "-m", "App 0.2.8"]);
    };
    let work = |w: &World, h: &str, dir: &std::path::Path| {
        versions(dir, "0.2.9");
        log_edit(w, h, &dir.join("a.txt"));
        log_edit(w, h, &dir.join("b.txt"));
    };
    let (dir, project, id) = done_with(w, before, work);
    w.hub().desk_looks_right(&id).unwrap();
    w.settle();
    assert_eq!(item(w, &project, "Header jumps")["state"], "done");
    tick(w);
    (dir, project)
}

#[test]
fn the_next_releases_version_commit_leaves_the_release_before_it_done() {
    let w = World::new();
    let (dir, project) = released(&w);
    versions(&dir, "0.2.10");
    git(&dir, &["commit", "-q", "-am", "App 0.2.10"]);
    tick(&w);
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "done", "a newer release leaves it done: {it}");
    assert!(!reopened(&w, &project), "nothing says its work was taken out");
}

#[test]
fn putting_a_releases_version_back_to_the_one_before_reopens_it() {
    let w = World::new();
    let (dir, project) = released(&w);
    versions(&dir, "0.2.8");
    git(&dir, &["commit", "-q", "-am", "Back to 0.2.8"]);
    tick(&w);
    assert_eq!(item(&w, &project, "Header jumps")["state"], "working", "{}", item(&w, &project, "Header jumps"));
    assert!(reopened(&w, &project));
}
