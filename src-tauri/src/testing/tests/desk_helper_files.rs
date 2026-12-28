//! What an item's helpers leave uncommitted in their own copies never lands by itself (#2037, desk/hub/landing/
//! helper_files.rs). #2036 only reported: its done when says nothing in the repo changes, yet at its DONE its helpers'
//! throwaway tests were committed in their copies and merged into main, and the full run that failed on them could name
//! no item, as a helper's merge wasn't kept as the item's commit.

use super::desk_commit::{commits, ends, item, routed_with};
use super::desk_finish::{crew_in_worktree, crew_leaves_in_worktree, installs_right_away, sent_to};
use super::desk_full_run::{failed_each, in_cue_passed, looks, told};
use super::team::git;
use crate::desk::hub::landing::take_back::back_message;
use crate::testing::World;
use std::path::{Path, PathBuf};

const REPORT: &str = "nothing in the repo changes; a review from the code, with a failing test tried in a copy, not committed";

/// Item `id` only reports.
fn only_reports(w: &World, id: &str) {
    w.hub().write(|st| st.desk.item_mut(id).unwrap().done_when = REPORT.into());
}

/// What git says is uncommitted in `dir`.
fn loose(dir: &Path) -> String {
    git(dir, &["status", "--porcelain"]).trim().to_string()
}

/// How many of the item's messages to its holder `h` name `file` as left uncommitted in copy `wt`.
fn named(w: &World, h: &str, wt: &Path, file: &str) -> usize {
    let place = format!("{} ({file})", wt.to_string_lossy());
    sent_to(w, h).iter().filter(|t| t.contains("Desk item #") && t.contains(&place)).count()
}

fn head(dir: &Path) -> String {
    git(dir, &["rev-parse", "HEAD"]).trim().to_string()
}

#[test]
fn a_report_items_helpers_files_are_never_committed_or_merged_and_it_goes_to_check() {
    let w = World::new();
    let (dir, project, id, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    only_reports(&w, &id);
    let wt = crew_leaves_in_worktree(&w, &h, &dir, "a.txt");
    let (main, theirs) = (head(&dir), head(&wt));
    ends(&w, &h, &format!("The report is in this chat.\nDONE: #{id}"));
    let it = item(&w, &project, "Header jumps");
    assert_eq!(head(&dir), main, "nothing landed: {it}");
    assert_eq!(it["state"], "to_check", "{it}");
    assert!(it["commit"].as_str().unwrap_or("").is_empty() && it["commit_in"].is_null(), "no commit: {it}");
    assert_eq!((head(&wt), loose(&wt).as_str()), (theirs, "?? a.txt"), "its helper's copy is as it left it");
    assert_eq!(named(&w, &h, &wt, "a.txt"), 1, "its holder is told which copy holds what: {:?}", sent_to(&w, &h));
    // Looks right only closes it.
    w.hub().desk_looks_right(&id).unwrap();
    w.settle();
    assert_eq!((item(&w, &project, "Header jumps")["state"].as_str(), head(&dir)), (Some("done"), main));
    assert_eq!(loose(&wt), "?? a.txt", "still there");
}

#[test]
fn a_report_items_helpers_own_commits_stay_on_their_branch() {
    // #2036 as it stood once main was put back: its helpers' branches hold commits, and its next DONE lands none.
    let w = World::new();
    let (dir, project, id, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    only_reports(&w, &id);
    let wt = crew_in_worktree(&w, &h, &dir, "a.txt");
    let (main, theirs) = (head(&dir), head(&wt));
    ends(&w, &h, &format!("The report is in this chat.\nDONE: #{id}"));
    assert_eq!((head(&dir), head(&wt)), (main, theirs), "nothing merged, its helper's commit kept");
    assert_eq!(item(&w, &project, "Header jumps")["state"], "to_check");
}

#[test]
fn a_report_item_whose_helpers_work_was_landed_once_and_taken_off_main_closes_with_nothing_landed() {
    // #2036's own record: open again, its commits still listed, main put back to where they aren't.
    let w = World::new();
    let (dir, project, id, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    only_reports(&w, &id);
    let wt = crew_in_worktree(&w, &h, &dir, "a.txt");
    let (main, theirs) = (head(&dir), head(&wt));
    let short = git(&wt, &["rev-parse", "--short", "HEAD"]).trim().to_string();
    w.hub().write(|st| {
        let i = st.desk.item_mut(&id).unwrap();
        (i.commit, i.commit_in) = (short.clone(), vec![(wt.to_string_lossy().to_string(), short.clone())]);
    });
    ends(&w, &h, &format!("The report is in this chat.\nDONE: #{id}"));
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), head(&dir)), (Some("to_check"), main.clone()), "{it}");
    assert!(it["commit"].as_str().unwrap_or("").is_empty() && it["commit_in"].as_array().is_none_or(|c| c.is_empty()), "a commit that isn't on main isn't shown as its own: {it}");
    w.hub().desk_looks_right(&id).unwrap();
    w.settle();
    assert_eq!((item(&w, &project, "Header jumps")["state"].as_str(), head(&dir)), (Some("done"), main));
    assert_eq!(head(&wt), theirs, "its helper's copy is kept");
    let branch = git(&wt, &["branch", "--show-current"]).trim().to_string();
    assert_eq!(git(&dir, &["rev-parse", &branch]).trim(), theirs, "and its branch");
}

#[test]
fn a_report_items_own_copy_lands_nothing_and_what_it_tried_there_is_kept() {
    let w = World::new();
    let (dir, project, id, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let copy = PathBuf::from(item(&w, &project, "Header jumps")["tree"]["path"].as_str().unwrap());
    only_reports(&w, &id);
    std::fs::write(copy.join("b.txt"), "a test it tried\n").unwrap();
    let main = head(&dir);
    ends(&w, &h, &format!("The report is in this chat.\nDONE: #{id}"));
    let it = item(&w, &project, "Header jumps");
    assert_eq!(head(&dir), main, "nothing landed: {it}");
    assert_eq!(it["state"], "to_check", "{it}");
    assert!(it["tree"].is_null(), "its copy is let go for the next item: {it}");
    let kept = w.hub().read(|st| st.desk.kept.iter().find(|k| k.id == id).map(|k| PathBuf::from(&k.path))).expect("kept");
    assert_eq!(std::fs::read_to_string(kept.join("b.txt")).unwrap(), "a test it tried\n");
    assert!(sent_to(&w, &h).join("\n").contains(&kept.to_string_lossy().to_string()), "its holder is told where: {:?}", sent_to(&w, &h));
}

#[test]
fn a_helpers_loose_files_send_an_item_back_once_and_never_land_by_themselves() {
    let w = World::new();
    let (dir, project, id, h) = routed_with(&w, |_, _, _| {}, |w, h, dir| {
        super::desk_finish::writes_both(w, h, dir);
    });
    let wt = crew_leaves_in_worktree(&w, &h, &dir, "shared.txt");
    let main = head(&dir);
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), head(&dir)), (Some("working"), main), "asked first: {it}");
    assert_eq!(named(&w, &h, &wt, "shared.txt"), 1, "{:?}", sent_to(&w, &h));
    // Left there: it lands without it, and isn't asked again.
    w.advance(1000);
    ends(&w, &h, &format!("Not needed.\nDONE: #{id}"));
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "to_check", "{it}");
    assert_eq!(git(&dir, &["show", "--name-only", "--format=", "HEAD"]).trim(), "a.txt\nb.txt", "its own files only");
    assert_eq!(loose(&wt), "?? shared.txt", "its helper's copy is kept as it was");
    assert_eq!(named(&w, &h, &wt, "shared.txt"), 1, "told once: {:?}", sent_to(&w, &h));
}

#[test]
fn a_helpers_file_its_holder_took_in_lands_with_no_question() {
    let w = World::new();
    let (dir, project, id, h) = routed_with(&w, |_, _, _| {}, |w, h, dir| {
        super::desk_finish::writes_both(w, h, dir);
    });
    let wt = crew_leaves_in_worktree(&w, &h, &dir, "a.txt");
    ends(&w, &h, &format!("Took it in and went on from it.\nDONE: #{id}"));
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "to_check", "{it}");
    assert_eq!(commits(&dir), "2", "the holder's own commit, no merge");
    assert_eq!(named(&w, &h, &wt, "a.txt"), 0, "{:?}", sent_to(&w, &h));
}

#[test]
fn an_item_landed_from_its_own_copy_names_the_helpers_copies_with_files_it_didnt_take() {
    let w = World::new();
    let (dir, project, id, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let copy = PathBuf::from(item(&w, &project, "Header jumps")["tree"]["path"].as_str().unwrap());
    let wt = crew_leaves_in_worktree(&w, &h, &dir, "shared.txt");
    std::fs::write(copy.join("b.txt"), "fixed\n").unwrap();
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    assert_eq!(git(&dir, &["show", "--name-only", "--format=", "HEAD"]).trim(), "b.txt", "landed: {}", item(&w, &project, "Header jumps"));
    assert_eq!(loose(&wt), "?? shared.txt");
    assert_eq!(named(&w, &h, &wt, "shared.txt"), 1, "{:?}", sent_to(&w, &h));
}

#[test]
fn a_full_run_that_fails_on_a_helpers_merges_is_traced_to_the_item_and_they_are_taken_back() {
    let w = World::new();
    let (runner, dir, project, id, h, _) = in_cue_passed(&w);
    installs_right_away(&project);
    crew_in_worktree(&w, &h, &dir, "a.txt");
    // A second helper of its, with its own branch: two merges for one item, as #2036 had six.
    let second = dir.join(".claude/worktrees/agent-agentX");
    git(&dir, &["worktree", "add", "-q", "-b", "worktree-agent-agentX", &second.to_string_lossy()]);
    super::team::starts(&w, &h, "toolu_X", "agentX", "tester", true);
    std::fs::write(second.join("b.txt"), "tester's\n").unwrap();
    super::team::runs(&w, &h, "toolu_X", 1, "printf 'x\\n' > b.txt");
    git(&second, &["add", "b.txt"]);
    git(&second, &["commit", "-q", "-m", "its part"]);
    super::team::says(&w, &h, [crate::hosted::HostedEvent::Task { what: "task_notification".into(), detail: serde_json::json!({ "task_id": "agentX", "status": "completed", "summary": "Done." }) }]);
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    looks(&w);
    let log = git(&dir, &["log", "--first-parent", "--merges", "--reverse", "--format=%H %s"]);
    let merges: Vec<(String, String)> = log.lines().filter_map(|l| l.split_once(' ')).map(|(c, s)| (c.to_string(), s.to_string())).collect();
    assert_eq!(merges.len(), 2, "{log}");
    assert!(merges.iter().all(|(_, s)| s.ends_with(&format!("(#{id})"))), "each names its item: {log}");
    let it = item(&w, &project, "Header jumps");
    let kept = it["commit_in"].as_array().cloned().unwrap_or_default();
    assert!(merges.iter().all(|(c, _)| kept.iter().any(|k| c.starts_with(k[1].as_str().unwrap()))), "each is kept as its commit: {it}");

    // As a landing before this wrote them, with no number: told by the commit itself.
    let bare = |s: &str| s.trim_end_matches(&format!(" (#{id})")).to_string();
    let (s0, s1) = (bare(&merges[0].1), bare(&merges[1].1));
    let n = sent_to(&w, &h).len();
    runner.ends_with(failed_each(&[(&merges[0].0, &s0, &["tests/one.test.js"]), (&merges[1].0, &s1, &["tests/two.test.js"])]));
    looks(&w);
    let line = told(&w, &project);
    assert!(!line.contains("not traced"), "{line}");
    assert!(!dir.join("a.txt").exists() && !dir.join("b.txt").exists(), "both are off main: {}", git(&dir, &["log", "--format=%s", "-6"]));
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), back_message(&s0));
    assert_eq!(item(&w, &project, "Header jumps")["state"], "working", "{}", item(&w, &project, "Header jumps"));
    let heard: Vec<String> = sent_to(&w, &h)[n..].iter().filter(|t| t.contains("is open again")).cloned().collect();
    assert_eq!(heard.len(), 1, "told once, not once a merge: {heard:?}");
    assert!(heard[0].contains("tests/one.test.js") && heard[0].contains("tests/two.test.js"), "{}", heard[0]);
    assert!(heard[0].contains(&format!("git cherry-pick -m 1 {} {}", &merges[0].0[..10], &merges[1].0[..10])), "{}", heard[0]);
}
