//! A pull request made safe (#1538, desk/hub/landing/pr_checks.rs): words that must not go public in what a pull
//! request says stop it before anything is pushed, and an open one whose check failed or that clashes goes back to
//! its holder, its next DONE pushing the fix to the same pull request. Fake gh and a bare origin, as desk_pr.rs.

use super::desk_commit::{ends, item};
use super::desk_pr::{done, done_never, fin};
use super::team::git;
use crate::testing::World;
use serde_json::json;
use std::path::Path;

#[test]
fn a_word_in_a_pull_requests_text_stops_it_before_anything_is_pushed() {
    let w = World::new();
    // The item's "done when" ("it stays put") goes into the pull request's text.
    let (_, project, id, _, r) = done_never(&w, json!({ "how": "pr" }), true, "", &["Stays"]);
    let (bare, fake) = r.unwrap();
    let f = fin(&w, &project);
    assert_eq!(f["step"], "pr_failed", "{f}");
    let q = f["question"].as_str().unwrap();
    assert!(q.starts_with("Not pushed") && q.contains("\"Stays\" in its text"), "{q}");
    assert!(git(&bare, &["branch", "--list", &format!("desk/{id}")]).trim().is_empty(), "its branch isn't pushed");
    assert!(!std::fs::read_to_string(fake.join("args")).unwrap_or_default().contains("pr create"), "no pull request opened");
    assert!(!item(&w, &project, "Header jumps")["tree"].is_null(), "its copy kept");
}

/// Item `id`'s pull request as gh says it while open: its head `head`, `mergeable`, and its checks.
fn open(fake: &Path, head: &str, mergeable: &str, checks: serde_json::Value) {
    let state = json!({ "state": "OPEN", "mergeCommit": null, "headRefOid": head, "mergeable": mergeable, "statusCheckRollup": checks });
    std::fs::write(fake.join("state"), state.to_string()).unwrap();
}

#[test]
fn a_failed_check_goes_back_to_its_holder_and_its_fix_goes_to_the_same_pull_request() {
    let w = World::new();
    let (_, project, id, h, r) = done(&w, json!({ "how": "pr" }), true, "");
    let (bare, fake) = r.unwrap();
    let branch = format!("desk/{id}");
    let pushed = git(&bare, &["rev-parse", &branch]).trim().to_string();
    let path = item(&w, &project, "Header jumps")["tree"]["path"].as_str().unwrap().to_string();
    // Still running: nothing to say.
    open(&fake, &pushed, "MERGEABLE", json!([{ "__typename": "CheckRun", "name": "Tests", "status": "IN_PROGRESS", "conclusion": "" }]));
    w.hub().desk_pr_look(&id);
    assert_eq!(fin(&w, &project)["step"], "review");
    // Failed.
    let run = "https://example.test/o/r/actions/runs/42/job/1";
    open(&fake, &pushed, "MERGEABLE", json!([{ "__typename": "CheckRun", "name": "Tests", "status": "COMPLETED", "conclusion": "FAILURE", "detailsUrl": run }]));
    std::fs::write(fake.join("log"), "Tests\trun\tassertion failed: header moved\n").unwrap();
    w.hub().desk_pr_look(&id);
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["finish"].is_null(), it["tree"]["path"].as_str()), (Some("working"), true, Some(path.as_str())), "back at work in its copy: {it}");
    let told = w.hosted.sent().into_iter().find(|(s, t)| *s == h && t.contains(&format!("Desk item #{id}")) && t.contains("\"Tests\" failed on GitHub")).map(|(_, t)| t);
    let told = told.unwrap_or_else(|| panic!("its holder is told which check: {:?}", w.hosted.sent()));
    assert!(told.contains("assertion failed: header moved") && told.contains("https://example.test/o/r/pull/7"), "with the failed log and the pull request: {told}");
    assert!(std::fs::read_to_string(fake.join("args")).unwrap().contains("run view 42 --log-failed"));
    // Fixed and DONE again: pushed to the same branch, the open pull request used again.
    std::fs::write(fake.join("open"), r#"[{"url":"https://example.test/o/r/pull/7"}]"#).unwrap();
    std::fs::write(Path::new(&path).join("a.txt"), "a fixed\n").unwrap();
    ends(&w, &h, &format!("Fixed the test.\nDONE: #{id}"));
    w.settle();
    let f = fin(&w, &project);
    assert_eq!((f["step"].as_str(), f["pr"].as_str()), (Some("review"), Some("https://example.test/o/r/pull/7")), "{f}");
    let again = git(&bare, &["rev-parse", &branch]).trim().to_string();
    assert_ne!(again, pushed, "the fix is pushed");
    assert_eq!(git(&bare, &["show", &format!("{again}:a.txt")]), "a fixed\n");
    assert_eq!(std::fs::read_to_string(fake.join("args")).unwrap().matches("pr create").count(), 1, "no second pull request");
    // gh still showing the old head's failure: not sent back again for it.
    w.hub().desk_pr_look(&id);
    assert_eq!(fin(&w, &project)["step"], "review");
}

#[test]
fn a_pull_request_that_clashes_goes_back_to_its_holder_saying_how_to_settle_it() {
    let w = World::new();
    let (_, project, id, h, r) = done(&w, json!({ "how": "pr" }), true, "");
    let (bare, fake) = r.unwrap();
    let pushed = git(&bare, &["rev-parse", &format!("desk/{id}")]).trim().to_string();
    open(&fake, &pushed, "CONFLICTING", json!([]));
    w.hub().desk_pr_look(&id);
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["tree"].is_null()), (Some("working"), false), "back at work, its copy kept: {it}");
    let told = w.hosted.sent().into_iter().any(|(s, t)| s == h && t.contains("Its pull request clashes with main on GitHub") && t.contains(&format!("merge origin/main into desk/{id}")));
    assert!(told, "its holder is told how to settle it: {:?}", w.hosted.sent());
}
