//! TAKE COPY then landing (#1989): the copy taken back is set aside as `kept-<id>` on a detached HEAD, its files and
//! commits as they were, so the item's branch `desk/<id>` is free. Work on the item fetched from where its holder
//! worked lands in a copy here on that branch: it used to fail three times with "'desk/<id>' is already used by
//! worktree at …/kept-<id>". A copy set aside before kept copies were detached lets go of the branch then.

use super::desk::desk;
use super::desk_commit::{ends, item, routed_with};
use super::desk_remote::{done_there, routed_there, works_there};
use super::desk_unstick::top;
use super::team::git;
use crate::testing::World;
use std::path::{Path, PathBuf};

#[test]
fn a_copy_taken_back_keeps_its_work_lets_go_of_its_branch_and_the_item_lands_when_routed_again() {
    let w = World::new();
    let (dir, project, id, _) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let path = PathBuf::from(item(&w, &project, "Header jumps")["tree"]["path"].as_str().unwrap().to_string());
    std::fs::write(path.join("a.txt"), "done\n").unwrap();
    git(&path, &["add", "a.txt"]);
    git(&path, &["commit", "-q", "-m", "a"]);
    std::fs::write(path.join("plan.md"), "not committed\n").unwrap();
    let lead = desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    ends(&w, &lead, &format!("TAKE COPY: #{id} | why: it stalled"));
    w.advance(1000);
    w.settle();
    let kept = desk(&w, &project)["kept"].clone();
    let at = PathBuf::from(kept[0]["path"].as_str().unwrap_or_else(|| panic!("no kept copy: {kept}")));
    assert!(at.ends_with(format!("kept-{id}")), "{}", at.display());
    // On a detached HEAD at its branch's commit: its branch free, nothing in it lost.
    assert_eq!(git(&at, &["branch", "--show-current"]).trim(), "", "its branch let go of");
    assert_eq!(git(&at, &["rev-parse", "HEAD"]), git(Path::new(&top(&w)), &["rev-parse", &format!("desk/{id}")]), "at its branch's commit");
    assert_eq!(std::fs::read_to_string(at.join("a.txt")).unwrap(), "done\n");
    assert_eq!(std::fs::read_to_string(at.join("plan.md")).unwrap(), "not committed\n", "uncommitted work kept");
    // Routed again, it lands.
    ends(&w, &lead, &format!("ROUTE: #{id} -> new | why: it goes on"));
    w.advance(1000);
    w.settle();
    let it = item(&w, &project, "Header jumps");
    let copy = PathBuf::from(it["tree"]["path"].as_str().unwrap_or_else(|| panic!("no copy again: {it}")));
    std::fs::write(copy.join("b.txt"), "b\n").unwrap();
    ends(&w, it["holder"]["sid"].as_str().unwrap(), &format!("Fixed.\nDONE: #{id}"));
    w.advance(1000);
    w.hub().desk_tick_now();
    w.settle();
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), format!("Header jumps (#{id})"), "{}", item(&w, &project, "Header jumps"));
    assert_eq!(std::fs::read_to_string(at.join("plan.md")).unwrap(), "not committed\n", "the kept copy is as it was");
}

/// A kept copy of item `id` in `dir`, as TAKE COPY leaves one: its work committed on `desk/<id>`, and, when
/// `on_branch`, that branch still checked out in it (as before #1989), else detached.
fn kept_copy(dir: &Path, id: &str, on_branch: bool) -> PathBuf {
    let at = dir.join(format!(".claude/worktrees/kept-{id}"));
    git(dir, &["worktree", "add", "-q", "-b", &format!("desk/{id}"), &at.to_string_lossy()]);
    std::fs::write(at.join("shared.txt"), "kept\n").unwrap();
    git(&at, &["add", "shared.txt"]);
    git(&at, &["commit", "-q", "-m", "kept work"]);
    if !on_branch {
        crate::desk::hub::landing::went_on::detach_kept(&at.to_string_lossy()).unwrap();
    }
    at
}

/// Item `id`, worked elsewhere after its copy here was taken back, lands from what's fetched; the kept copy's work
/// stays in it.
fn lands_past_kept_copy(on_branch: bool) {
    let w = World::new();
    let ((dir, _, there, project, id, h), _ssh) = routed_there(&w);
    let at = kept_copy(&dir, &id, on_branch);
    let kept_at = git(&at, &["rev-parse", "HEAD"]);
    works_there(&there, &id, "a.txt", "a\n", "first go");
    ends(&w, &h, &done_there(&there, &id));
    w.advance(1000);
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), format!("Header jumps (#{id})"), "landed: {it}");
    assert_eq!(git(&dir, &["show", "--name-only", "--format=", "HEAD"]).trim(), "a.txt", "its fetched work");
    assert_eq!(git(&at, &["branch", "--show-current"]).trim(), "", "the kept copy let go of its branch");
    assert_eq!(git(&at, &["rev-parse", "HEAD"]), kept_at, "and still holds its work");
    assert_eq!(std::fs::read_to_string(at.join("shared.txt")).unwrap(), "kept\n");
}

#[test]
fn work_fetched_from_elsewhere_lands_past_a_detached_kept_copy_of_its_item() {
    lands_past_kept_copy(false);
}

#[test]
fn a_kept_copy_still_on_its_items_branch_lets_go_of_it_so_the_item_lands() {
    lands_past_kept_copy(true);
}
