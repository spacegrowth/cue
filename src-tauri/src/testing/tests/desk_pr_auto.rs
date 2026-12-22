//! A pull request merged when its checks pass (#1893, desk/hub/landing/pr_auto.rs). No network: `origin` is a bare
//! repository and gh the fake of desk_pr.rs, its answers written by each test.

use super::desk_commit::{ends, item, routed_with};
use super::desk_lands::{set, Checker};
use super::desk_pr::{fin, remote};
use super::team::git;
use crate::desk::hub::landing::pr_auto::{AUTO_ON, CUE_WAITS};
use crate::testing::World;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// An item of a Desk landing by a pull request merged when its checks pass, onto `onto` ("" for main, else a branch
/// pushed to origin first), said DONE with a.txt: (main checkout, project, item, the bare origin, the fake gh's folder,
/// the commit pushed).
fn opened(w: &World, onto: &'static str) -> (PathBuf, String, String, PathBuf, PathBuf, String) {
    w.hub().desk_set_installer(Arc::new(Checker::default()));
    let made = std::sync::Mutex::new(None);
    let (dir, project, id, h) = routed_with(
        w,
        |w, h, dir| {
            set(w, h, json!({ "how": "pr_auto", "onto": onto }));
            if !onto.is_empty() {
                git(dir, &["branch", onto]);
            }
            let r = remote(w, dir);
            if !onto.is_empty() {
                git(dir, &["push", "-q", "origin", onto]);
            }
            *crate::locking::lock(&made, "test remote") = Some(r);
        },
        |_, _, _| {},
    );
    let (bare, fake) = crate::locking::lock(&made, "test remote").take().unwrap();
    let path = PathBuf::from(item(w, &project, "Header jumps")["tree"]["path"].as_str().unwrap());
    std::fs::write(path.join("a.txt"), "a\n").unwrap();
    ends(w, &h, &format!("Fixed.\nDONE: #{id}"));
    let f = fin(w, &project);
    assert_eq!((f["step"].as_str(), f["base"].as_str()), (Some("review"), Some(if onto.is_empty() { "main" } else { onto })), "{f}");
    let pushed = git(&bare, &["rev-parse", &format!("desk/{id}")]).trim().to_string();
    (dir, project, id, bare, fake, pushed)
}

/// The fake gh's view of the open pull request at head `head`: GitHub's auto-merge off, `state` its merge state, its
/// one check ending `conclusion`.
fn open_with(fake: &Path, head: &str, state: &str, conclusion: &str) {
    let check = json!({ "__typename": "CheckRun", "name": "Tests", "status": "COMPLETED", "conclusion": conclusion, "detailsUrl": "https://example.test/o/r/actions/runs/42/job/9" });
    let v = json!({ "state": "OPEN", "mergeCommit": null, "headRefOid": head, "mergeable": "MERGEABLE", "mergeStateStatus": state, "autoMergeRequest": null, "statusCheckRollup": [check] });
    std::fs::write(fake.join("state"), v.to_string()).unwrap();
}

fn asked(fake: &Path) -> String {
    std::fs::read_to_string(fake.join("args")).unwrap_or_default()
}

fn look(w: &World, id: &str) {
    w.hub().desk_pr_look(id);
    w.settle();
}

#[test]
fn green_checks_merge_it_and_it_lands_here() {
    let w = World::new();
    let (dir, project, id, bare, fake, pushed) = opened(&w, "");
    // As it opens, GitHub's auto-merge is turned on for it.
    assert!(asked(&fake).contains("pr merge https://example.test/o/r/pull/7 --auto --squash"), "{}", asked(&fake));
    assert_eq!((fin(&w, &project)["step"].as_str(), fin(&w, &project)["wait"].as_str()), (Some("review"), Some(AUTO_ON)));
    // GitHub's auto-merge off after all, its checks still running: it waits for them.
    let v = json!({ "state": "OPEN", "headRefOid": pushed, "mergeStateStatus": "BLOCKED", "autoMergeRequest": null, "statusCheckRollup": [{ "__typename": "CheckRun", "name": "Tests", "status": "IN_PROGRESS" }] });
    std::fs::write(fake.join("state"), v.to_string()).unwrap();
    look(&w, &id);
    assert_eq!(fin(&w, &project)["wait"].as_str(), Some(CUE_WAITS));
    assert!(!asked(&fake).contains("--match-head-commit"), "nothing merged while a check runs");
    // Green: Cue merges it, at the head it pushed only.
    open_with(&fake, &pushed, "CLEAN", "SUCCESS");
    look(&w, &id);
    assert!(asked(&fake).contains(&format!("pr merge https://example.test/o/r/pull/7 --squash --match-head-commit {pushed}")), "{}", asked(&fake));
    // Merged on GitHub: it lands here as a pull request does.
    git(&bare, &["update-ref", "refs/heads/main", &pushed]);
    std::fs::write(fake.join("state"), json!({ "state": "MERGED", "mergeCommit": { "oid": pushed } }).to_string()).unwrap();
    look(&w, &id);
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["tree"].is_null()), (Some("to_check"), true), "landed: {it}");
    assert_eq!(git(&dir, &["rev-parse", "main"]).trim(), pushed, "main here brought up to it");
}

#[test]
fn a_failed_check_stays_on_it_in_review_and_nothing_merges() {
    let w = World::new();
    let (_, project, id, _, fake, pushed) = opened(&w, "");
    open_with(&fake, &pushed, "UNSTABLE", "FAILURE");
    look(&w, &id);
    let it = item(&w, &project, "Header jumps");
    let f = &it["finish"];
    assert_eq!(f["step"].as_str(), Some("review"), "still in review: {it}");
    let wait = f["wait"].as_str().unwrap_or("");
    assert!(wait.contains("\"Tests\" failed on GitHub") && wait.contains("nothing merges"), "{wait}");
    assert!(!it["tree"].is_null(), "its copy kept");
    assert!(!asked(&fake).contains("--match-head-commit"), "never merged: {}", asked(&fake));
    // Re-run green on GitHub: it merges then.
    open_with(&fake, &pushed, "CLEAN", "SUCCESS");
    look(&w, &id);
    assert!(asked(&fake).contains("--match-head-commit"), "{}", asked(&fake));
}

#[test]
fn already_merged_onto_the_desks_branch_it_lands_without_merging_again() {
    let w = World::new();
    let (dir, project, id, bare, fake, pushed) = opened(&w, "next");
    let main = git(&dir, &["rev-parse", "main"]);
    assert!(asked(&fake).contains(&format!("pr create --head desk/{id} --base next")), "{}", asked(&fake));
    // Merged on GitHub before Cue looked (its auto-merge, or someone there).
    git(&bare, &["update-ref", "refs/heads/next", &pushed]);
    std::fs::write(fake.join("state"), json!({ "state": "MERGED", "mergeCommit": { "oid": pushed } }).to_string()).unwrap();
    look(&w, &id);
    assert_eq!(item(&w, &project, "Header jumps")["state"], "to_check");
    assert_eq!((git(&dir, &["rev-parse", "next"]).trim(), git(&dir, &["rev-parse", "main"])), (pushed.as_str(), main), "next brought up, main untouched");
    let a = asked(&fake);
    assert_eq!((a.matches("pr create").count(), a.matches("--match-head-commit").count()), (1, 0), "opened once, never merged by Cue: {a}");
    // Looked at again: nothing more is sent.
    look(&w, &id);
    assert_eq!(asked(&fake), a);
}
