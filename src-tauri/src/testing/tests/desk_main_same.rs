//! This Mac's main and the remote's stay the same after landing (#1581, desk/hub/landing/catch_up.rs). No network:
//! `origin` is a bare repository in a temp folder (desk_pr.rs `remote`), never a real one.

use super::desk_commit::{ends, item, routed_with};
use super::desk_lands::{set, Checker};
use super::desk_pr::{fin, merged, remote};
use super::team::git;
use crate::testing::World;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// git with a name to commit under, for commits made on the bare origin or a clone of it.
fn git_as(dir: &Path, args: &[&str]) -> String {
    let mut all = vec!["-c", "user.name=t", "-c", "user.email=t@example.test", "-c", "commit.gpgsign=false"];
    all.extend_from_slice(args);
    git(dir, &all).trim().to_string()
}

/// A commit with `b.txt` on main here, and the same change on `bare`'s main (from a clone of it, as another
/// machine would push it): main here then has a commit of its own the remote has already.
fn same_commit_both_places(dir: &Path, bare: &Path) {
    std::fs::write(dir.join("b.txt"), "b\n").unwrap();
    git(dir, &["add", "-f", "b.txt"]);
    git_as(dir, &["commit", "-q", "-m", "b, also on origin"]);
    let other = bare.with_file_name("elsewhere");
    git(bare.parent().unwrap(), &["clone", "-q", "-b", "main", &bare.to_string_lossy(), &other.to_string_lossy()]);
    git(&other, &["fetch", "-q", &dir.to_string_lossy(), "main"]);
    git_as(&other, &["cherry-pick", "FETCH_HEAD"]);
    git(&other, &["push", "-q", "origin", "main"]);
}

#[test]
fn work_its_session_merged_on_the_remote_lands_as_the_remotes_main_with_nothing_squashed() {
    let w = World::new();
    w.hub().desk_set_installer(Arc::new(Checker::default()));
    let made = std::sync::Mutex::new(None);
    let (dir, project, id, h) = routed_with(
        &w,
        |w, h, dir| {
            set(w, h, json!({}));
            *crate::locking::lock(&made, "test remote") = Some(remote(w, dir));
        },
        |_, _, _| {},
    );
    let (bare, _) = crate::locking::lock(&made, "test remote").take().unwrap();
    let t = item(&w, &project, "Header jumps")["tree"].clone();
    let (copy, branch) = (PathBuf::from(t["path"].as_str().unwrap()), t["branch"].as_str().unwrap().to_string());
    std::fs::write(copy.join("a.txt"), "a\n").unwrap();
    git(&copy, &["add", "a.txt"]);
    git_as(&copy, &["commit", "-q", "-m", "its work"]);
    // Its session merged it on the remote itself: a merge commit on origin's main.
    git(&dir, &["push", "-q", "origin", &format!("{branch}:refs/heads/{branch}")]);
    let (was, tip) = (git_as(&bare, &["rev-parse", "main"]), git_as(&bare, &["rev-parse", &branch]));
    let tree = git_as(&bare, &["rev-parse", &format!("{tip}^{{tree}}")]);
    let merge = git_as(&bare, &["commit-tree", &tree, "-p", &was, "-p", &tip, "-m", "Merge pull request"]);
    git(&bare, &["update-ref", "refs/heads/main", &merge]);
    ends(&w, &h, &format!("Merged it myself.\nDONE: #{id}"));
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert!(it["tree"].is_null() && it["state"] != "finishing", "landed: {it}");
    assert_eq!(git_as(&dir, &["rev-parse", "main"]), merge, "main here is origin's main: no squash of the same work beside it");
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "a\n", "the main checkout has its work");
}

#[test]
fn a_merged_pull_request_lands_when_mains_own_commits_are_on_the_remote_already() {
    let w = World::new();
    let (dir, project, id, bare, _, pushed) = merged(&w);
    same_commit_both_places(&dir, &bare);
    let theirs = git_as(&bare, &["rev-parse", "main"]);
    assert_ne!(theirs, pushed, "origin's main went on past the merge");
    w.hub().desk_pr_look(&id);
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "to_check", "{it}");
    assert_eq!(git_as(&dir, &["rev-parse", "main"]), theirs, "main here is origin's main");
}

#[test]
fn a_merged_pull_request_main_cant_come_onto_tells_the_lead_after_a_few_tries() {
    let w = World::new();
    let (dir, project, id, _, _, _) = merged(&w);
    std::fs::write(dir.join("b.txt"), "b\n").unwrap();
    git(&dir, &["add", "b.txt"]);
    git_as(&dir, &["commit", "-q", "-m", "only on this Mac"]);
    let told = |w: &World| w.hosted.sent().into_iter().filter(|(_, t)| t.contains(&format!("#{id} (Header jumps)")) && t.contains("can't be brought up")).count();
    for _ in 1..crate::desk::hub::landing::catch_up::TELL_AFTER {
        w.hub().desk_pr_look(&id);
    }
    w.settle();
    assert_eq!(told(&w), 0, "a try or two isn't news");
    w.hub().desk_pr_look(&id);
    w.settle();
    let said: Vec<String> = w.hosted.sent().into_iter().map(|(_, t)| t).filter(|t| t.contains("can't be brought up")).collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("only on this Mac") && said[0].contains("Push them, or move them off main"), "{}", said[0]);
    assert_eq!(fin(&w, &project)["step"], "review", "still tried each minute");
    let lead = w.hub().read(|st| st.desk.lead_sid(&project).map(str::to_string)).unwrap();
    let (block, _) = w.hub().desk_block(&project, &lead, "", true, false);
    assert!(block.contains("its pull request is merged, but this Mac's main can't come up to it yet"), "the Desk block says so: {block}");
    w.hub().desk_pr_look(&id);
    w.settle();
    assert_eq!(told(&w), 1, "told once");
}
