//! Items on another machine in a Desk that lands by pull request (#1542, desk/hub/landing/remote_pr.rs): the holder there
//! works on `desk/<id>` from the remote's main; at its DONE its branch is pushed from there and its pull request opened
//! from here by the repository's name, never landed on this Mac. No network: the remote is a bare repository the clone
//! there reaches under a made-up address, and gh the fake of desk_pr.rs.

use super::desk_commit::{ends, item};
use super::desk_pr::fake_gh;
use super::desk_remote::{done_there, routed_there_with, works_there};
use super::team::git;
use crate::testing::World;
use serde_json::json;
use std::path::{Path, PathBuf};

/// The address the clone there has for its remote: a repository by name, reached at the bare one.
pub(super) const ADDRESS: &str = "https://example.test/acme/widgets.git";

/// An item routed to a session on "box" in a Desk landing `how` ("pr" or "merge_queue"), the clone there reaching the
/// remote by `ADDRESS` (`named`) or by its folder: (main checkout here, bare remote, clone there, project, id, holder,
/// fake gh's folder), and the machine (kept for the test).
pub(super) fn routed(w: &World, how: &'static str, named: bool) -> ((PathBuf, PathBuf, PathBuf, String, String, String, PathBuf), crate::testing::FakeSsh) {
    let fake = std::env::temp_dir().join(format!("cue-remote-pr-{}-{}", std::process::id(), crate::clock::now_ms()));
    let before = |w: &World, project: &str, dir: &Path| {
        w.hub().desk_lands_set(project, &json!({ "how": how })).unwrap();
        let there = dir.join("there");
        if named {
            let bare = dir.join("shared.git");
            git(&there, &["config", "remote.origin.url", ADDRESS]);
            git(&there, &["config", &format!("url.{}.insteadOf", bare.to_string_lossy()), ADDRESS]);
        }
    };
    let ((dir, bare, there, project, id, h), ssh) = routed_there_with(w, before);
    fake_gh(w, &fake);
    ((dir, bare, there, project, id, h, fake), ssh)
}

fn asked(fake: &Path) -> String {
    std::fs::read_to_string(fake.join("args")).unwrap_or_default()
}

fn on_remote(bare: &Path, id: &str) -> String {
    git(bare, &["rev-parse", &format!("desk/{id}")]).trim().to_string()
}

#[test]
fn an_item_on_another_machine_is_pushed_from_there_and_its_pull_request_opened_by_name_never_landed_here() {
    let w = World::new();
    let ((dir, bare, there, project, id, h, fake), _ssh) = routed(&w, "pr", true);
    let before = git(&dir, &["rev-parse", "HEAD"]).trim().to_string();
    // Told to make its branch from the remote's main there; nothing of main sent from here.
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["remote"]["branch"].as_str(), it["remote"]["onto"].as_str()), (Some(format!("desk/{id}").as_str()), Some("main")), "{it}");
    assert_eq!(it["remote"]["base"].as_str().unwrap_or(""), "", "{it}");
    let told = w.hosted.sent().into_iter().filter(|(s, t)| *s == h && t.contains(&format!("Desk item #{id}"))).map(|(_, t)| t).next().unwrap_or_default();
    assert!(told.contains(&format!("git switch -c desk/{id} origin/main")) && told.contains("Don't push"), "{told}");
    assert!(git(&there, &["for-each-ref", "refs/cue/landed/"]).trim().is_empty(), "main not sent there");
    works_there(&there, &id, "a.txt", "a\n", "first go");
    works_there(&there, &id, "b.txt", "b\n", "second go");
    let sha = git(&there, &["rev-parse", &format!("desk/{id}")]).trim().to_string();
    ends(&w, &h, &done_there(&there, &id));
    // Pushed from there, its pull request opened by the repository's name.
    assert_eq!(on_remote(&bare, &id), sha, "its branch pushed from there as it was");
    let args = asked(&fake);
    assert!(args.contains(&format!("pr create --repo example.test/acme/widgets --head desk/{id} --base main --title Header jumps (#{id})")), "{args}");
    assert!(!args.contains("pr merge"), "a pull request, not the queue: {args}");
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["finish"]["step"].as_str(), it["finish"]["pr"].as_str()), (Some("finishing"), Some("review"), Some("https://example.test/o/r/pull/7")), "{it}");
    // Nothing landed, copied or fetched here.
    assert_eq!(git(&dir, &["rev-parse", "HEAD"]).trim(), before, "main here untouched");
    assert!(it["tree"].is_null(), "no copy here: {it}");
    assert!(git(&dir, &["for-each-ref", &format!("refs/cue/remote/{id}")]).trim().is_empty(), "nothing fetched here");
    assert_eq!(git(&bare, &["rev-parse", "main"]).trim(), before, "main on the remote untouched");
    // Merged on GitHub: main here brought up to it, and the item to check.
    git(&bare, &["update-ref", "refs/heads/main", &sha]);
    std::fs::write(fake.join("state"), json!({ "state": "MERGED", "mergeCommit": { "oid": sha } }).to_string()).unwrap();
    w.hub().desk_pr_look(&id);
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"].as_str(), Some("to_check"), "{it}");
    assert_eq!(git(&dir, &["rev-parse", "HEAD"]).trim(), sha, "main here brought up to the merge");
}

/// A commit named while its pull request is open (#2103, landing/late.rs): pushed to the same branch, the same pull
/// request, never left out of what's merged.
#[test]
fn a_commit_named_while_its_pull_request_is_open_goes_into_it() {
    let w = World::new();
    let ((_, bare, there, project, id, h, fake), _ssh) = routed(&w, "pr", true);
    works_there(&there, &id, "a.txt", "a\n", "first go");
    ends(&w, &h, &done_there(&there, &id));
    std::fs::write(fake.join("open"), r#"[{"url":"https://example.test/o/r/pull/7"}]"#).unwrap();
    works_there(&there, &id, "a.txt", "fixed\n", "the fix");
    let fix = git(&there, &["rev-parse", &format!("desk/{id}")]).trim().to_string();
    ends(&w, &h, &done_there(&there, &id));
    let it = item(&w, &project, "Header jumps");
    assert_eq!((on_remote(&bare, &id), it["finish"]["step"].as_str(), it["finish"]["commit"].as_str()), (fix.clone(), Some("review"), Some(fix.as_str())), "{it}");
    assert_eq!(asked(&fake).matches("pr create").count(), 1, "one pull request");
}

#[test]
fn through_the_merge_queue_a_failed_check_goes_back_to_the_machine_and_the_fix_goes_to_the_same_pull_request() {
    let w = World::new();
    let ((dir, bare, there, project, id, h, fake), _ssh) = routed(&w, "merge_queue", true);
    works_there(&there, &id, "a.txt", "a\n", "first go");
    let first = git(&there, &["rev-parse", &format!("desk/{id}")]).trim().to_string();
    ends(&w, &h, &done_there(&there, &id));
    let args = asked(&fake);
    assert!(args.contains("pr merge https://example.test/o/r/pull/7 --auto"), "joins the queue: {args}");
    assert_eq!(item(&w, &project, "Header jumps")["finish"]["queue"].as_str(), Some("testing"));
    // Its check fails on GitHub: back to its holder on the machine.
    let failed = json!({ "state": "OPEN", "headRefOid": first, "mergeable": "MERGEABLE", "mergeCommit": null, "statusCheckRollup": [{ "__typename": "CheckRun", "name": "Tests", "status": "COMPLETED", "conclusion": "FAILURE" }] });
    std::fs::write(fake.join("state"), failed.to_string()).unwrap();
    w.hub().desk_pr_look(&id);
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"].as_str(), Some("working"), "back at work: {it}");
    let back = w.hosted.sent().into_iter().filter(|(s, t)| *s == h && t.contains("\"Tests\" failed")).count();
    assert_eq!(back, 1, "its holder told which check failed");
    // Fixed there, DONE again: pushed to the same branch, the open pull request used again, not a second one.
    std::fs::write(fake.join("open"), r#"[{"url":"https://example.test/o/r/pull/7"}]"#).unwrap();
    std::fs::write(fake.join("state"), r#"{"state":"OPEN","mergeCommit":null}"#).unwrap();
    works_there(&there, &id, "a.txt", "fixed\n", "the fix");
    let fix = git(&there, &["rev-parse", &format!("desk/{id}")]).trim().to_string();
    ends(&w, &h, &done_there(&there, &id));
    assert_eq!(on_remote(&bare, &id), fix, "the fix pushed from there");
    assert_eq!(asked(&fake).matches("pr create").count(), 1, "one pull request");
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["finish"]["step"].as_str(), it["finish"]["commit"].as_str()), (Some("review"), Some(fix.as_str())), "{it}");
    // Merged by the queue: done at once, nothing landed here by Cue.
    git(&bare, &["update-ref", "refs/heads/main", &fix]);
    std::fs::write(fake.join("state"), json!({ "state": "MERGED", "mergeCommit": { "oid": fix } }).to_string()).unwrap();
    w.hub().desk_pr_look(&id);
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["finish"]["queue"].as_str()), (Some("to_check"), Some("merged")), "{it}");
    assert!(git(&dir, &["log", "--format=%s"]).lines().all(|l| l != format!("Header jumps (#{id})")), "never squashed here");
}

/// #2013: worked on another machine, its session is told who merges, and its green pull request says it's ready for
/// you to merge, waiting on you, never merged by Cue.
#[test]
fn on_another_machine_a_green_pull_request_says_its_ready_for_you_to_merge() {
    let w = World::new();
    let ((_, _, there, project, id, h, fake), _ssh) = routed(&w, "pr", true);
    let told = w.hosted.sent().into_iter().filter(|(s, t)| *s == h && t.contains(&format!("Desk item #{id}"))).map(|(_, t)| t).next().unwrap_or_default();
    assert!(told.contains("a person merges it on GitHub") && told.contains("Cue doesn't merge it"), "{told}");
    works_there(&there, &id, "a.txt", "a\n", "first go");
    let sha = git(&there, &["rev-parse", &format!("desk/{id}")]).trim().to_string();
    ends(&w, &h, &done_there(&there, &id));
    let v = json!({ "state": "OPEN", "mergeCommit": null, "headRefOid": sha, "mergeable": "MERGEABLE", "mergeStateStatus": "CLEAN", "autoMergeRequest": null,
        "statusCheckRollup": [{ "__typename": "CheckRun", "name": "Tests", "status": "COMPLETED", "conclusion": "SUCCESS" }] });
    std::fs::write(fake.join("state"), v.to_string()).unwrap();
    w.hub().desk_pr_look(&id);
    w.settle();
    let f = item(&w, &project, "Header jumps")["finish"].clone();
    assert!(f["wait"].as_str().unwrap_or("").contains("ready for you to merge on GitHub"), "{f}");
    assert_eq!(f["you"], true, "{f}");
    assert!(!asked(&fake).contains("pr merge"), "{}", asked(&fake));
}

#[test]
fn a_remote_that_names_no_repository_opens_no_pull_request_and_says_why() {
    let w = World::new();
    let ((_, bare, there, project, id, h, fake), _ssh) = routed(&w, "pr", false);
    works_there(&there, &id, "a.txt", "a\n", "first go");
    ends(&w, &h, &done_there(&there, &id));
    let it = item(&w, &project, "Header jumps");
    let why = it["finish"]["question"].as_str().unwrap_or_default().to_string();
    assert!(why.contains("can't tell which repository origin") && why.contains("box"), "{it}");
    assert!(git(&bare, &["branch", "--list", &format!("desk/{id}")]).trim().is_empty(), "nothing pushed");
    assert!(!asked(&fake).contains("pr create"), "no pull request");
}

#[test]
fn a_private_word_in_its_title_stops_it_on_the_machine_before_anything_is_pushed() {
    let w = World::new();
    let ((_, bare, there, project, id, h, fake), _ssh) = routed(&w, "pr", true);
    w.hub().set_setting("project.never", json!({ project.clone(): ["jumps"] })).unwrap();
    works_there(&there, &id, "a.txt", "a\n", "first go");
    ends(&w, &h, &done_there(&there, &id));
    let it = item(&w, &project, "Header jumps");
    let why = it["finish"]["question"].as_str().unwrap_or_default().to_string();
    assert!(why.contains("\"jumps\" in its title"), "{it}");
    assert!(git(&bare, &["branch", "--list", &format!("desk/{id}")]).trim().is_empty(), "nothing pushed");
    assert!(!asked(&fake).contains("pr create"), "no pull request");
}
