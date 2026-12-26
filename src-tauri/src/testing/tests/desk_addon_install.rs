//! Cue installed again when only its add-on changed (#2008). The lead's INSTALL: main compared Cue's own commit alone,
//! so with the add-on's code moved on it answered "nothing to install". The installs here are a fake's.

use super::desk_finish::{as_this_cue, Fake};
use super::desk_commit::{item, tick};
use super::desk_other_repo::{desk_routing_in, done_in_add_on, second_repo};
use super::team::{git, main_repo};
use crate::testing::World;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// `repo`'s main line moved on by a change to `file`: its new tip.
fn moves(repo: &Path, file: &str) -> String {
    std::fs::create_dir_all(repo.join(file).parent().unwrap()).unwrap();
    std::fs::write(repo.join(file), "changed\n").unwrap();
    git(repo, &["add", file]);
    git(repo, &["commit", "-q", "-m", file]);
    tip(repo)
}

fn tip(repo: &Path) -> String {
    git(repo, &["rev-parse", "HEAD"]).trim().to_string()
}

/// Cue's own Desk with nothing waiting to install, its add-on the second repository's `app` folder, and the running
/// Cue built from both as they stand: (fake, Cue's repository, the add-on's, project).
fn running_both(w: &World) -> (Arc<Fake>, PathBuf, PathBuf, String) {
    let dir = main_repo(w);
    let addon = second_repo(&dir);
    let fake = Arc::new(Fake::default());
    w.hub().desk_set_installer(fake.clone());
    let (dir, addon, project, _, _) = desk_routing_in(w, &dir, &addon, "");
    as_this_cue(&dir);
    std::os::unix::fs::symlink(addon.join("app"), dir.join("src-tauri/ext")).unwrap();
    fake.runs(&tip(&dir));
    built_with(&fake, Some(tip(&addon)));
    (fake, dir, addon, project)
}

/// The running Cue was built with the add-on at `commit` (None: without it).
fn built_with(fake: &Fake, commit: Option<String>) {
    *crate::locking::lock(&fake.addon, "fake installer addon") = commit;
}

#[test]
fn install_main_with_neither_newer_starts_nothing() {
    let w = World::new();
    let (fake, _, _, project) = running_both(&w);
    let said = w.hub().desk_lead_install(&project).unwrap_err();
    assert!(said.contains("already has main") && said.contains("and its add-on's code: nothing to install"), "{said}");
    assert!(fake.started().is_empty());
}

#[test]
fn install_main_with_only_cue_newer_installs_and_says_so() {
    let w = World::new();
    let (fake, dir, _, project) = running_both(&w);
    let head = moves(&dir, "a.txt");
    let said = w.hub().desk_lead_install(&project).unwrap();
    assert!(said.contains("Cue's own code is newer") && !said.contains("add-on"), "{said}");
    assert_eq!(fake.started().iter().map(|s| s.1.clone()).collect::<Vec<_>>(), vec![head]);
}

#[test]
fn install_main_with_only_the_add_on_newer_installs_once_and_says_so() {
    let w = World::new();
    let (fake, dir, addon, project) = running_both(&w);
    let head = moves(&addon, "app/more.rs");
    let said = w.hub().desk_lead_install(&project).unwrap();
    assert!(said.contains(&format!("only the add-on is newer, at {}", &head[..7])), "{said}");
    assert_eq!(fake.started().iter().map(|s| s.1.clone()).collect::<Vec<_>>(), vec![tip(&dir)], "Cue's same commit, built again");
    // The new Cue has it: nothing more to install.
    fake.goes("installed", "");
    built_with(&fake, Some(head));
    assert!(w.hub().desk_lead_install(&project).unwrap_err().contains("nothing to install"));
    assert_eq!(fake.started().len(), 1);
}

#[test]
fn install_main_with_both_newer_names_both() {
    let w = World::new();
    let (fake, dir, addon, project) = running_both(&w);
    moves(&dir, "a.txt");
    let head = moves(&addon, "app/more.rs");
    let said = w.hub().desk_lead_install(&project).unwrap();
    assert!(said.contains(&format!("Cue's own code and the add-on, at {}, are newer", &head[..7])), "{said}");
    assert_eq!(fake.started().len(), 1);
}

#[test]
fn a_change_in_the_add_ons_repository_outside_what_cue_builds_installs_nothing() {
    let w = World::new();
    let (fake, _, addon, project) = running_both(&w);
    moves(&addon, "docs/notes.md");
    assert!(w.hub().desk_lead_install(&project).unwrap_err().contains("nothing to install"));
    assert!(fake.started().is_empty());
}

#[test]
fn a_cue_built_without_the_add_on_goes_by_its_own_commit_alone() {
    let w = World::new();
    let (fake, dir, addon, project) = running_both(&w);
    built_with(&fake, None);
    moves(&addon, "app/more.rs");
    let said = w.hub().desk_lead_install(&project).unwrap_err();
    assert!(said.contains("already has main") && !said.contains("add-on"), "{said}");
    assert!(fake.started().is_empty());
    moves(&dir, "a.txt");
    let said = w.hub().desk_lead_install(&project).unwrap();
    assert!(!said.contains("add-on"), "{said}");
    assert_eq!(fake.started().len(), 1);
}

/// The install after an item lands in the add-on: Cue's same commit, built again by itself, once.
#[test]
fn an_item_landed_in_the_add_on_installs_cue_by_itself_once() {
    let w = World::new();
    let (fake, dir, addon, project, _) = done_in_add_on(&w, "app/login.rs");
    fake.runs(&tip(&dir));
    w.advance(31 * 60_000);
    tick(&w);
    assert_eq!(fake.started().iter().map(|s| s.1.clone()).collect::<Vec<_>>(), vec![tip(&dir)], "{}", item(&w, &project, "Login screen"));
    fake.goes("installed", "");
    fake.runs(&tip(&addon));
    tick(&w);
    assert_eq!(item(&w, &project, "Login screen")["state"], "to_check");
    w.advance(31 * 60_000);
    tick(&w);
    assert_eq!(fake.started().len(), 1, "installed once");
}
