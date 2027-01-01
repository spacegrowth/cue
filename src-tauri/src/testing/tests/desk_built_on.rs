//! A finished item's lines, changed further by later work, are built on, not taken out: the item stays as it is, and
//! no session is told to put its old lines back over the newer ones (#2111). Work really taken back out still opens it
//! again: a revert, the old text restored in whole or in part, a file put back as it was, a merge that keeps the old
//! side. A line the item only added counts as taken out once a later commit removes it with nothing in its place, and
//! as built on when new text takes its place (desk/hub/landing/taken_out.rs).

use super::desk::desk;
use super::desk_commit::{done_with, item, log_edit, tick};
use super::team::git;
use crate::testing::World;

const OLD: &str = "the header scrolls away with the page\n";
const NEW: &str = "the header stays put at the top\n";

fn reopened(w: &World, project: &str) -> bool {
    desk(w, project)["decisions"].as_array().cloned().unwrap_or_default().iter().any(|d| d["text"].as_str().is_some_and(|t| t.contains("took its work back out")))
}

fn state(w: &World, project: &str) -> String {
    item(w, project, "Header jumps")["state"].as_str().unwrap_or("").to_string()
}

/// A done item whose work changed a.txt and b.txt from `old` to `new` (each pair a file's whole text): (repo, project,
/// the commit before its work).
fn done_changing(w: &World, old: [&'static str; 2], new: [&'static str; 2]) -> (std::path::PathBuf, String, String) {
    let before = move |_: &World, _: &str, dir: &std::path::Path| {
        std::fs::write(dir.join("a.txt"), old[0]).unwrap();
        std::fs::write(dir.join("b.txt"), old[1]).unwrap();
        git(dir, &["add", "a.txt", "b.txt"]);
        git(dir, &["commit", "-q", "-m", "As it was"]);
    };
    let work = move |w: &World, h: &str, dir: &std::path::Path| {
        std::fs::write(dir.join("a.txt"), new[0]).unwrap();
        std::fs::write(dir.join("b.txt"), new[1]).unwrap();
        log_edit(w, h, &dir.join("a.txt"));
        log_edit(w, h, &dir.join("b.txt"));
    };
    let (dir, project, id) = done_with(w, before, work);
    let base = git(&dir, &["rev-parse", "HEAD~1"]).trim().to_string();
    w.hub().desk_looks_right(&id).unwrap();
    w.settle();
    assert_eq!(state(w, &project), "done");
    tick(w);
    (dir, project, base)
}

/// The usual one: a.txt's line changed from OLD to NEW, b.txt's from "the footer..." to its fix.
fn done_fixing(w: &World) -> (std::path::PathBuf, String, String) {
    done_changing(w, [OLD, "the footer overlaps the list\n"], [NEW, "the footer sits below the list\n"])
}

fn commit_all(dir: &std::path::Path, files: &[(&str, &str)], subject: &str) {
    for (f, text) in files {
        std::fs::write(dir.join(f), text).unwrap();
    }
    git(dir, &["commit", "-q", "-am", subject]);
}

fn stays_done(w: &World, project: &str) {
    assert_eq!(state(w, project), "done", "{}", item(w, project, "Header jumps"));
    assert!(!reopened(w, project), "nothing says its work was taken out");
}

fn opens_again(w: &World, project: &str) {
    assert_eq!(state(w, project), "working", "{}", item(w, project, "Header jumps"));
    assert!(reopened(w, project));
}

#[test]
fn a_later_item_that_improves_the_same_lines_leaves_the_first_one_done() {
    let w = World::new();
    let (dir, project, _) = done_fixing(&w);
    commit_all(&dir, &[("a.txt", "the header stays put at the top, even on resize\n"), ("b.txt", "the footer sits below the list with a gap\n")], "Better header and footer");
    tick(&w);
    stays_done(&w, &project);
}

#[test]
fn renaming_what_the_item_wrote_leaves_it_done() {
    let w = World::new();
    let (dir, project, _) = done_fixing(&w);
    commit_all(&dir, &[("a.txt", "the title bar stays put at the top\n"), ("b.txt", "the bottom bar sits below the list\n")], "Header is the title bar now");
    tick(&w);
    stays_done(&w, &project);
}

#[test]
fn a_revert_of_the_items_commit_opens_it_again() {
    let w = World::new();
    let (dir, project, _) = done_fixing(&w);
    git(&dir, &["revert", "--no-edit", "HEAD"]);
    tick(&w);
    opens_again(&w, &project);
}

#[test]
fn its_old_text_restored_in_part_opens_it_again() {
    let w = World::new();
    let (dir, project, _) = done_fixing(&w);
    // a.txt's old line back, b.txt's fix kept: half its work taken back out.
    commit_all(&dir, &[("a.txt", OLD)], "Header as before");
    tick(&w);
    opens_again(&w, &project);
}

#[test]
fn its_old_text_restored_among_new_lines_opens_it_again() {
    let w = World::new();
    let (dir, project, _) = done_fixing(&w);
    commit_all(&dir, &[("a.txt", &format!("a new first line here\n{OLD}")), ("b.txt", "the footer overlaps the list\nand a note under it\n")], "Rework");
    tick(&w);
    opens_again(&w, &project);
}

#[test]
fn a_file_put_back_to_its_old_version_opens_it_again() {
    let w = World::new();
    let (dir, project, base) = done_fixing(&w);
    git(&dir, &["checkout", &base, "--", "a.txt", "b.txt"]);
    git(&dir, &["commit", "-q", "-m", "Files as they were"]);
    tick(&w);
    opens_again(&w, &project);
}

#[test]
fn a_merge_that_keeps_the_old_side_opens_it_again() {
    let w = World::new();
    let (dir, project, base) = done_fixing(&w);
    // A branch made before the item, merged with its old files taken over the item's.
    let tree = git(&dir, &["rev-parse", &format!("{base}^{{tree}}")]).trim().to_string();
    let side = git(&dir, &["commit-tree", &tree, "-p", &base, "-m", "Side work"]).trim().to_string();
    git(&dir, &["merge", "--no-ff", "--no-commit", "-s", "ours", &side]);
    git(&dir, &["checkout", &side, "--", "a.txt", "b.txt"]);
    git(&dir, &["commit", "-q", "-m", "Merge side work"]);
    tick(&w);
    opens_again(&w, &project);
}

/// Lines the item only added (nothing was there before them): (repo, project).
fn done_adding(w: &World) -> (std::path::PathBuf, String) {
    let (dir, project, _) = done_changing(w, ["first line of a\n", "first line of b\n"], ["first line of a\nthe line the item added\n", "first line of b\nthe other line it added\n"]);
    (dir, project)
}

#[test]
fn a_line_it_only_added_removed_with_nothing_in_its_place_opens_it_again() {
    let w = World::new();
    let (dir, project) = done_adding(&w);
    commit_all(&dir, &[("a.txt", "first line of a\n"), ("b.txt", "first line of b\n")], "Drop the lines");
    tick(&w);
    opens_again(&w, &project);
}

#[test]
fn a_line_it_only_added_replaced_by_new_text_leaves_it_done() {
    let w = World::new();
    let (dir, project) = done_adding(&w);
    commit_all(&dir, &[("a.txt", "first line of a\nthe line the item added, said better\n"), ("b.txt", "first line of b\nthe other line, said better\n")], "Say them better");
    tick(&w);
    stays_done(&w, &project);
}
