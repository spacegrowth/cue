//! An item taken as changing nothing in the repository, whose session changed project files all the same (#2101,
//! desk/hub/landing/no_code.rs). A bug's done when listed "an item with no code" among the cases to test: it got no
//! copy, its changes stayed uncommitted at its DONE and it went to check as mocks. And an item that does change
//! nothing, on another machine, read a clone a month old.

use super::desk_commit::{ends, item, log_edit, routed_with};
use super::desk_finish::sent_to;
use super::desk_remote::{routed_there, routed_there_with};
use super::team::git;
use crate::testing::World;
use std::path::{Path, PathBuf};

const REPORT: &str = "nothing in the repo changes; a review from the code";
/// A done when that lists an item with no code among its cases.
const CASES: &str = "the cause shown by a failing test; look at a DONE said while finishing, a note within a second of it, and an item with no code), then cover one sent back once and twice, with and without code; related tests only";

fn head(dir: &Path) -> String {
    git(dir, &["rev-parse", "HEAD"]).trim().to_string()
}

/// What the item's holder and its Desk's lead were asked and told about its files.
fn asked(w: &World, h: &str) -> Vec<String> {
    sent_to(w, h).into_iter().filter(|t| t.contains("land: yes")).collect()
}

fn lead_told(w: &World, project: &str, file: &str) -> usize {
    let lead = w.hub().desk_lead_sid(project).unwrap();
    sent_to(w, &lead).iter().filter(|t| t.contains("asked whether") && t.contains(file)).count()
}

fn reports(w: &World, id: &str) {
    w.hub().write(|st| st.desk.item_mut(id).unwrap().done_when = REPORT.into());
}

/// An item of the Desk routed to its session with `done_when`, as its lead files it: its id.
fn files(w: &World, project: &str, h: &str, title: &str, done_when: &str) -> String {
    let lead = w.hub().desk_lead_sid(project).unwrap();
    let name = w.hub().read(|st| st.sessions.get(h).map(crate::desk::hub::core::desk::shown_name)).unwrap();
    w.advance(1000);
    ends(w, &lead, &format!("ITEM: bug | {title} | done when: {done_when}\nROUTE: #new -> {name} | why: it knows it"));
    w.advance(1000);
    item(w, project, title)["id"].as_str().unwrap().to_string()
}

#[test]
fn a_done_when_that_lists_an_item_with_no_code_gets_a_copy_and_its_change_lands() {
    let w = World::new();
    let (dir, project, first, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    w.hub().desk_item_act(&first, "drop", "").unwrap();
    w.settle();
    let id = files(&w, &project, &h, "Old answer shown", CASES);
    let it = item(&w, &project, "Old answer shown");
    let copy = PathBuf::from(it["tree"]["path"].as_str().unwrap_or_else(|| panic!("a copy of its own: {it}")));
    std::fs::write(copy.join("README"), "fixed\n").unwrap();
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    let it = item(&w, &project, "Old answer shown");
    assert_eq!(it["state"], "to_check", "{it}");
    assert_eq!(git(&dir, &["show", "HEAD:README"]).trim(), "fixed", "landed: {it}");
    assert!(it.get("mocks_only").is_none_or(|m| m.is_null() || m == false), "{it}");
}

/// The report item, its holder's change to a tracked file in the item's own copy, said DONE: (repo, project, id,
/// holder, its copy, main before).
fn changed_in_its_copy(w: &World) -> (PathBuf, String, String, String, PathBuf, String) {
    let (dir, project, id, h) = routed_with(w, |_, _, _| {}, |_, _, _| {});
    let copy = PathBuf::from(item(w, &project, "Header jumps")["tree"]["path"].as_str().unwrap());
    reports(w, &id);
    std::fs::write(copy.join("README"), "fixed\n").unwrap();
    let main = head(&dir);
    ends(w, &h, &format!("Fixed.\nDONE: #{id}"));
    let it = item(w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), head(&dir)), (Some("working"), main.clone()), "asked first: {it}");
    let asks = asked(w, &h);
    assert!(asks.len() == 1 && asks[0].contains("README") && asks[0].contains(&format!("DONE: #{id} | land: yes")), "{asks:?}");
    assert_eq!(lead_told(w, &project, "README"), 1, "its lead is told");
    w.advance(1000);
    (dir, project, id, h, copy, main)
}

#[test]
fn project_files_changed_for_an_item_that_changes_nothing_land_once_its_session_says_so() {
    let w = World::new();
    let (dir, project, id, h, _, main) = changed_in_its_copy(&w);
    ends(&w, &h, &format!("They belong in it.\nDONE: #{id} | land: yes"));
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "to_check", "{it}");
    assert_eq!((git(&dir, &["show", "HEAD:README"]).trim(), git(&dir, &["rev-parse", "HEAD~1"]).trim()), ("fixed", main.as_str()), "one commit on main");
    assert!(!it["commit"].as_str().unwrap_or("").is_empty(), "{it}");
    assert_eq!(asked(&w, &h).len(), 1, "asked once");
}

#[test]
fn project_files_its_session_says_stay_out_are_kept_and_it_goes_to_check() {
    let w = World::new();
    let (dir, project, id, h, _, main) = changed_in_its_copy(&w);
    ends(&w, &h, &format!("Only tried there.\nDONE: #{id}"));
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), head(&dir)), (Some("to_check"), main), "{it}");
    assert_eq!((asked(&w, &h).len(), lead_told(&w, &project, "README")), (1, 1), "asked and told once");
    let kept = w.hub().read(|st| st.desk.kept.iter().find(|k| k.id == id).map(|k| PathBuf::from(&k.path))).expect("kept");
    assert_eq!(std::fs::read_to_string(kept.join("README")).unwrap(), "fixed\n");
}

#[test]
fn project_files_changed_in_the_shared_folder_are_asked_about_too_and_land() {
    let w = World::new();
    let (dir, project, first, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    w.hub().desk_item_act(&first, "drop", "").unwrap();
    w.settle();
    let id = files(&w, &project, &h, "Look at the header", REPORT);
    assert!(item(&w, &project, "Look at the header")["tree"].is_null(), "no copy");
    std::fs::write(dir.join("README"), "fixed\n").unwrap();
    log_edit(&w, &h, &dir.join("README"));
    let main = head(&dir);
    ends(&w, &h, &format!("Done.\nDONE: #{id}"));
    let it = item(&w, &project, "Look at the header");
    assert_eq!((it["state"].as_str(), asked(&w, &h).len(), head(&dir)), (Some("working"), 1, main), "{it}");
    w.advance(1000);
    ends(&w, &h, &format!("Yes.\nDONE: #{id} | land: yes"));
    let it = item(&w, &project, "Look at the header");
    assert_eq!((it["state"].as_str(), git(&dir, &["show", "HEAD:README"]).trim()), (Some("to_check"), "fixed"), "{it}");
}

/// The clone there left behind: main here two commits on, its own main with someone's uncommitted change.
fn left_behind(dir: &Path, there: &Path) {
    std::fs::write(there.join("README"), "someone's\n").unwrap();
    for n in ["one", "two"] {
        std::fs::write(dir.join("a.txt"), n).unwrap();
        git(dir, &["add", "a.txt"]);
        git(dir, &["commit", "-q", "-m", n]);
    }
}

#[test]
fn an_item_that_changes_nothing_on_another_machine_is_told_the_latest_main_and_loose_work_there_is_untouched() {
    let w = World::new();
    let ((dir, _, there, project, first, h), _ssh) = routed_there_with(&w, |_, _, dir| left_behind(dir, &dir.join("there")));
    w.hub().desk_item_act(&first, "drop", "").unwrap();
    w.settle();
    let old = head(&there);
    let id = files(&w, &project, &h, "Look at the header", REPORT);
    let main = head(&dir);
    let told: Vec<String> = sent_to(&w, &h).into_iter().filter(|t| t.contains(&crate::desk::brief_marker(&id))).collect();
    assert_eq!(told.len(), 1, "one brief: {told:?}");
    assert!(told[0].contains(&main) && told[0].contains(&format!("git show {main}:")), "the exact commit to read: {}", told[0]);
    assert_eq!(git(&there, &["show", &format!("{main}:a.txt")]).trim(), "two", "and it's there to read");
    assert_eq!((head(&there), git(&there, &["status", "--porcelain", "--untracked-files=no"]).trim()), (old, "M README"), "that clone is as it was");
    assert_eq!(std::fs::read_to_string(there.join("README")).unwrap(), "someone's\n");
    assert!(item(&w, &project, "Look at the header")["remote"].is_null(), "no branch of its own");
}

#[test]
fn project_files_changed_on_another_machine_are_asked_about_and_land_from_its_branch() {
    let w = World::new();
    let ((dir, _, there, project, id, h), _ssh) = routed_there(&w);
    w.hub().write(|st| {
        let i = st.desk.item_mut(&id).unwrap();
        (i.remote, i.done_when) = (None, REPORT.into());
    });
    // Committed on the item's branch there, never fetched here.
    super::desk_remote::works_there(&there, &id, "a.txt", "a\n", "the fix");
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "working", "{it}");
    let asks = asked(&w, &h);
    assert!(asks.len() == 1 && asks[0].contains("a.txt") && asks[0].contains(&format!("branch: desk/{id}")), "{asks:?}");
    assert_eq!(lead_told(&w, &project, "a.txt"), 1);
    w.advance(1000);
    let sha = git(&there, &["rev-parse", &format!("desk/{id}")]).trim().to_string();
    ends(&w, &h, &format!("Yes.\nDONE: #{id} | land: yes | branch: desk/{id} | commit: {sha}"));
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "to_check", "{it} {:?}", sent_to(&w, &h).last());
    assert_eq!(git(&dir, &["show", "--name-only", "--format=%s", "HEAD"]).trim(), format!("Header jumps (#{id})\n\na.txt"));
}

#[test]
fn files_changed_on_a_machine_that_doesnt_answer_hold_the_done_until_cue_can_look() {
    let w = World::new();
    let ((_, _, there, project, id, h), ssh) = routed_there(&w);
    w.hub().write(|st| {
        let i = st.desk.item_mut(&id).unwrap();
        (i.remote, i.done_when) = (None, REPORT.into());
    });
    std::fs::write(there.join("README"), "fixed\n").unwrap();
    log_edit(&w, &h, &there.join("README"));
    ssh.unplug("box");
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["finish"]["wait"].as_str()), (Some("finishing"), Some("Machine not answering")), "{it}");
    ssh.host("box", crate::testing::RUNS_IT);
    w.advance(61_000);
    super::desk_commit::tick(&w);
    let asks = asked(&w, &h);
    assert!(asks.len() == 1 && asks[0].contains("README"), "{asks:?}");
    assert_eq!(item(&w, &project, "Header jumps")["state"], "working");
}

#[test]
fn an_item_that_changes_nothing_here_is_told_the_latest_main_only_when_its_folder_is_behind() {
    let w = World::new();
    let (dir, project, first, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    w.hub().desk_item_act(&first, "drop", "").unwrap();
    w.settle();
    let at_main = files(&w, &project, &h, "Look at the header", REPORT);
    let brief = |id: &str| sent_to(&w, &h).into_iter().find(|t| t.contains(&crate::desk::brief_marker(id))).unwrap_or_else(|| panic!("no brief for #{id}: {:?}", sent_to(&w, &h)));
    assert!(!brief(&at_main).contains("git show"), "its folder is the latest main: {}", brief(&at_main));
    ends(&w, &h, &format!("Looked.\nDONE: #{at_main}\nCHECK: #{at_main} | Nothing to try: it was only read"));
    w.hub().desk_looks_right(&at_main).unwrap();
    w.settle();
    // Its session's folder is one left on an older commit.
    let old = dir.join("older");
    git(&dir, &["worktree", "add", "-q", "--detach", &old.to_string_lossy()]);
    left_behind(&dir, &old);
    w.hub().write(|st| st.sessions.get_mut(&h).unwrap().origin.cwd = old.to_string_lossy().to_string());
    let id = files(&w, &project, &h, "Look at the footer", REPORT);
    assert!(brief(&id).contains(&format!("git show {}:", head(&dir))), "{}", brief(&id));
    assert_eq!(std::fs::read_to_string(old.join("README")).unwrap(), "someone's\n");
}
