//! Which words an item's landing is checked for (#1576): the repository it lands in, not its Desk's when that's another.

use super::never_words;
use crate::desk::found_words::{set_for_test, Found, Known};
use crate::desk::hub::landing::push_check::own_allowed_words;
use crate::desk::{DeskItem, InRepo};
use std::path::Path;
use std::process::Command;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").args(args).current_dir(dir).env("GIT_CONFIG_NOSYSTEM", "1").output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A public Desk project "deskapp" and a private one, "hushproj", in its folder "hushproj"; your name "Pat Example".
fn found() {
    let known = |p: &str, public| Known { project: p.into(), shown: p.into(), folder: p.into(), public };
    set_for_test(Found { mine: vec!["Pat Example".into()], projects: vec![known("deskapp", true), known("hushproj", false)] });
}

fn item(in_repo: Option<&str>) -> DeskItem {
    DeskItem { id: "7".into(), project: "deskapp".into(), in_repo: in_repo.map(|p| InRepo { repo: format!("/src/{p}"), project: p.into() }), ..Default::default() }
}

/// A repository whose one commit past its start adds a file naming "hushproj": (its folder, the start, the root).
fn work_naming_it(name: &str) -> (String, String, std::path::PathBuf) {
    let root = std::env::temp_dir().join(format!("cue-other-repo-words-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    git(&root, &["init", "-q"]);
    git(&root, &["config", "user.name", "Tester"]);
    git(&root, &["config", "user.email", "tester@example.com"]);
    std::fs::write(root.join("README"), "start\n").unwrap();
    git(&root, &["add", "README"]);
    git(&root, &["-c", "commit.gpgsign=false", "commit", "-q", "-m", "start"]);
    let start = git(&root, &["rev-parse", "HEAD"]);
    std::fs::write(root.join("build.sh"), "cd ../hushproj && make\n").unwrap();
    git(&root, &["add", "build.sh"]);
    git(&root, &["-c", "commit.gpgsign=false", "commit", "-q", "-m", "Build script"]);
    (root.to_string_lossy().to_string(), start, root)
}

#[test]
fn an_item_landing_in_a_private_repo_isnt_held_to_the_public_desks_words() {
    found();
    let words = never_words("deskapp", &item(Some("hushproj")));
    assert!(!words.iter().any(|w| w == "hushproj"), "its own name is fine in its own repository: {words:?}");
    assert!(words.iter().any(|w| w == "Pat Example"), "your names still apply there: {words:?}");
    let (dir, start, root) = work_naming_it("private");
    assert_eq!(own_allowed_words("", &dir, &words, "origin", &start, "HEAD"), Ok(()), "a file naming its own repository lands");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn an_item_landing_in_the_public_desks_repo_naming_a_private_project_is_still_refused() {
    found();
    let words = never_words("deskapp", &item(None));
    assert!(words.iter().any(|w| w == "hushproj"), "{words:?}");
    let (dir, start, root) = work_naming_it("public");
    let said = own_allowed_words("", &dir, &words, "origin", &start, "HEAD").unwrap_err();
    assert!(said.starts_with("Not landed") && said.contains("\"hushproj\"") && said.contains("build.sh line 1"), "{said}");
    // Routed back to the Desk's own repository by name, the same.
    assert!(never_words("deskapp", &item(Some("deskapp"))).iter().any(|w| w == "hushproj"));
    let _ = std::fs::remove_dir_all(root);
}
