//! A session's throwaway spec never holds its item from landing (#1498). The cue-ui-tests skill has a session write
//! `tests/ui/specs/zz-<item>.spec.mjs` to see a screen; deleting it after waits for your yes. Left behind, it held #1480
//! and #1497: on another machine a DONE is sent back while `git status` there shows anything loose ("some of its work
//! isn't committed"), and in a copy here it would have been committed with the rest. The repository's .gitignore
//! names those files now, so git, and Cue with it, never sees one. Played with the repository's own rules for them.

use super::desk_commit::{ends, item, routed_with};
use super::desk_remote::{done_there, routed_there_with, works_there};
use super::desk_spec_copies::{copy_of, files_of, subject};
use super::team::git;
use crate::testing::World;
use std::path::Path;

/// The repository's own rules for throwaway files (its .gitignore lines that name `zz-` files).
fn throwaway_rules() -> String {
    let rules: Vec<&str> = include_str!("../../../../.gitignore").lines().filter(|l| l.contains("zz-") && !l.starts_with('#')).collect();
    assert!(rules.iter().any(|l| *l == "tests/ui/specs/zz-*"), "the repository ignores throwaway specs: {rules:?}");
    rules.join("\n") + "\n"
}

/// The World's main checkout set to keep its test files (it ignores everything else), then the repository's rules for
/// throwaway ones, committed.
fn keeps_tests(dir: &Path) {
    let start = std::fs::read_to_string(dir.join(".gitignore")).unwrap();
    std::fs::write(dir.join(".gitignore"), format!("{start}!*/\n!*.mjs\n{}", throwaway_rules())).unwrap();
    git(dir, &["add", ".gitignore"]);
    git(dir, &["commit", "-q", "-m", "keep tests"]);
}

/// A throwaway spec, as a session leaves it, in `dir`.
fn leaves_throwaway(dir: &Path, id: &str) -> String {
    let rel = format!("tests/ui/specs/zz-{id}.spec.mjs");
    std::fs::create_dir_all(dir.join("tests/ui/specs")).unwrap();
    std::fs::write(dir.join(&rel), "test(\"zz look\", async () => {});\n").unwrap();
    // A spec of any other name is one git would see.
    std::fs::write(dir.join("tests/ui/specs/kept.spec.mjs"), "\n").unwrap();
    assert!(git(dir, &["status", "--porcelain", "--untracked-files=all"]).contains("kept.spec.mjs"), "a real spec counts");
    std::fs::remove_file(dir.join("tests/ui/specs/kept.spec.mjs")).unwrap();
    rel
}

/// Seen on #1497: worked on another machine, its throwaway spec left in its folder there; its DONE lands all the same.
#[test]
fn an_item_on_another_machine_with_a_throwaway_spec_left_in_its_folder_lands_at_its_done() {
    let w = World::new();
    let ((dir, _, there, project, id, h), _ssh) = routed_there_with(&w, |_, _, dir| {
        keeps_tests(dir);
        git(dir, &["push", "-q", "origin", "main"]);
    });
    works_there(&there, &id, "a.txt", "a\n", "the fix");
    let rel = leaves_throwaway(&there, &id);
    ends(&w, &h, &done_there(&there, &id));
    w.advance(1000);
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"].as_str(), Some("to_check"), "landed, not sent back for the spec: {it}");
    assert_eq!(subject(&dir, "HEAD"), format!("Header jumps (#{id})"));
    assert_eq!(files_of(&dir, "HEAD"), "a.txt", "the throwaway spec isn't in it");
    assert!(there.join(&rel).exists(), "nothing deleted there");
    let back = w.hosted.sent().into_iter().any(|(s, t)| s == h && t.contains("isn't committed"));
    assert!(!back, "never told to commit it: {:?}", w.hosted.sent());
}

/// Seen on #1480: worked in its own copy here, its throwaway spec left in the copy; it lands without it.
#[test]
fn an_item_in_its_own_copy_with_a_throwaway_spec_left_in_it_lands_without_it() {
    let w = World::new();
    let (dir, project, id, h) = routed_with(&w, |_, _, dir| keeps_tests(dir), |_, _, _| {});
    let copy = copy_of(&w, &project, "Header jumps");
    std::fs::write(copy.join("a.txt"), "header\n").unwrap();
    leaves_throwaway(&copy, &id);
    ends(&w, &h, &format!("Fixed the header.\nDONE: #{id}"));
    w.advance(1000);
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"].as_str(), Some("to_check"), "landed: {it}");
    assert_eq!(subject(&dir, "HEAD"), format!("Header jumps (#{id})"));
    assert_eq!(files_of(&dir, "HEAD"), "a.txt", "the throwaway spec isn't in it");
}
