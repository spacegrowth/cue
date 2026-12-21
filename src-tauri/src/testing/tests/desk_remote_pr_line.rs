//! #1841: a Desk that lands by pull request onto a branch of its own ("ship"), its item worked on another machine and
//! landed on this Mac, or worked in its own copy here. Its pull request goes into that branch, merged there it's landed, a pull request of its branch
//! merged there already is taken as its own (no second one), Cue's closed one doesn't fail it when its work is on that
//! branch, and the lead's CLOSE finds its commit there. No network: the remote is a bare repository reached under a
//! made-up address, gh the fake of desk_pr.rs.

use super::desk_commit::{ends, item};
use super::desk_pr::fake_gh;
use super::desk_remote::{done_there, routed_there_with};
use super::team::git;
use crate::testing::World;
use serde_json::json;
use std::path::{Path, PathBuf};

const ADDRESS: &str = "https://example.test/acme/widgets.git";

/// An item routed to a session on "box" in a Desk landing by pull request onto "ship" (on the remote already): (main
/// checkout here, bare remote, clone there, project, id, holder, fake gh's folder), and the machine.
fn routed(w: &World) -> ((PathBuf, PathBuf, PathBuf, String, String, String, PathBuf), crate::testing::FakeSsh) {
    let fake = std::env::temp_dir().join(format!("cue-remote-pr-line-{}-{}", std::process::id(), crate::clock::now_ms()));
    let before = |w: &World, project: &str, dir: &Path| {
        git(dir, &["push", "-q", "origin", "main:ship"]);
        w.hub().desk_lands_set(project, &json!({ "how": "pr", "onto": "ship" })).unwrap();
        let (there, bare) = (dir.join("there"), dir.join("shared.git"));
        git(&there, &["config", "remote.origin.url", ADDRESS]);
        git(&there, &["config", &format!("url.{}.insteadOf", bare.to_string_lossy()), ADDRESS]);
    };
    let ((dir, bare, there, project, id, h), ssh) = routed_there_with(w, before);
    fake_gh(w, &fake);
    ((dir, bare, there, project, id, h, fake), ssh)
}

/// Its holder's work there, on its branch made from the remote's ship: the branch's tip.
fn works_on_ship(there: &Path, id: &str) -> String {
    let branch = format!("desk/{id}");
    git(there, &["fetch", "-q", "origin"]);
    git(there, &["switch", "-q", "-c", &branch, "origin/ship"]);
    std::fs::write(there.join("a.txt"), "a\n").unwrap();
    git(there, &["add", "-f", "a.txt"]);
    git(there, &["commit", "-q", "-m", &format!("Header stays put (#{id})")]);
    git(there, &["rev-parse", &branch]).trim().to_string()
}

fn asked(fake: &Path) -> String {
    std::fs::read_to_string(fake.join("args")).unwrap_or_default()
}

#[test]
fn its_pull_request_goes_into_the_desks_branch_and_merged_there_it_is_landed() {
    let w = World::new();
    let ((dir, bare, there, project, id, h, fake), _ssh) = routed(&w);
    let main = git(&dir, &["rev-parse", "main"]).trim().to_string();
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["remote"]["onto"].as_str(), Some("ship"), "{it}");
    let told = w.hosted.sent().into_iter().filter(|(s, t)| *s == h && t.contains(&format!("Desk item #{id}"))).map(|(_, t)| t).next().unwrap_or_default();
    assert!(told.contains(&format!("git switch -c desk/{id} origin/ship")), "made from ship: {told}");
    let sha = works_on_ship(&there, &id);
    ends(&w, &h, &done_there(&there, &id));
    let args = asked(&fake);
    assert!(args.contains(&format!("--head desk/{id} --base ship --title")), "into ship: {args}");
    assert!(!args.contains("--base main"), "no pull request into main: {args}");
    git(&bare, &["update-ref", "refs/heads/ship", &sha]);
    std::fs::write(fake.join("state"), json!({ "state": "MERGED", "mergeCommit": { "oid": sha } }).to_string()).unwrap();
    w.hub().desk_pr_look(&id);
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"].as_str(), Some("to_check"), "merged into ship is landed: {it}");
    assert_eq!(git(&dir, &["rev-parse", "main"]).trim(), main, "main untouched");
    assert_eq!(asked(&fake).matches("pr create").count(), 1, "one pull request");
}

#[test]
fn a_pull_request_of_its_branch_merged_into_the_desks_branch_already_is_taken_as_its_own() {
    let w = World::new();
    let ((_dir, bare, there, project, id, h, fake), _ssh) = routed(&w);
    let sha = works_on_ship(&there, &id);
    // Its session opened and merged one into ship itself.
    // (The remote takes it straight from there: the clone there still has ship as it fetched it, as after a merge on
    // GitHub.)
    git(&bare, &["fetch", "-q", &there.to_string_lossy(), &format!("desk/{id}:ship")]);
    std::fs::write(fake.join("merged"), json!([{ "url": "https://example.test/acme/widgets/pull/5", "headRefOid": sha, "baseRefName": "ship" }]).to_string()).unwrap();
    std::fs::write(fake.join("state"), json!({ "state": "MERGED", "mergeCommit": { "oid": sha } }).to_string()).unwrap();
    ends(&w, &h, &done_there(&there, &id));
    let args = asked(&fake);
    assert!(!args.contains("pr create"), "no second pull request: {args}");
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["finish"]["pr"].as_str(), Some("https://example.test/acme/widgets/pull/5"), "{it}");
    w.hub().desk_pr_look(&id);
    w.settle();
    assert_eq!(item(&w, &project, "Header jumps")["state"].as_str(), Some("to_check"));
}

#[test]
fn cues_pull_request_closed_with_its_work_on_the_desks_branch_lands_it_instead_of_failing_it() {
    let w = World::new();
    let ((_dir, bare, there, project, id, h, fake), _ssh) = routed(&w);
    let sha = works_on_ship(&there, &id);
    ends(&w, &h, &done_there(&there, &id));
    assert_eq!(item(&w, &project, "Header jumps")["finish"]["step"].as_str(), Some("review"));
    // Its work reached ship another way; you close Cue's pull request.
    git(&bare, &["update-ref", "refs/heads/ship", &sha]);
    std::fs::write(fake.join("state"), r#"{"state":"CLOSED","mergeCommit":null}"#).unwrap();
    w.hub().desk_pr_look(&id);
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"].as_str(), Some("to_check"), "landed, not failed: {it}");
}

#[test]
fn cues_pull_request_closed_with_nothing_of_it_on_the_desks_branch_goes_back_as_before() {
    let w = World::new();
    let ((_dir, _bare, there, project, id, h, fake), _ssh) = routed(&w);
    works_on_ship(&there, &id);
    ends(&w, &h, &done_there(&there, &id));
    std::fs::write(fake.join("state"), r#"{"state":"CLOSED","mergeCommit":null}"#).unwrap();
    w.hub().desk_pr_look(&id);
    w.settle();
    assert_ne!(item(&w, &project, "Header jumps")["state"].as_str(), Some("to_check"));
}

/// An item worked in its own copy on this Mac, in a Desk landing by pull request onto "ship" (on the remote already),
/// said DONE with a.txt: (main checkout, project, id, bare remote, fake gh's folder), its pull request open.
fn done_here(w: &World) -> (PathBuf, String, String, PathBuf, PathBuf) {
    done_here_as(w, false)
}

/// `done_here`; `merged_first`: its session committed a.txt and merged it into the remote's ship before its DONE.
fn done_here_as(w: &World, merged_first: bool) -> (PathBuf, String, String, PathBuf, PathBuf) {
    w.hub().desk_set_installer(std::sync::Arc::new(super::desk_lands::Checker::default()));
    let made = std::sync::Mutex::new(None);
    let (dir, project, id, h) = super::desk_commit::routed_with(
        w,
        |w, h, dir| {
            let r = super::desk_pr::remote(w, dir);
            git(dir, &["push", "-q", "origin", "main:ship"]);
            super::desk_lands::set(w, h, json!({ "where": "copy", "how": "pr", "onto": "ship" }));
            *crate::locking::lock(&made, "test remote") = Some(r);
        },
        |_, _, _| {},
    );
    let path = item(w, &project, "Header jumps")["tree"]["path"].as_str().unwrap().to_string();
    let copy = Path::new(&path);
    std::fs::write(copy.join("a.txt"), "a\n").unwrap();
    if merged_first {
        git(copy, &["add", "-f", "a.txt"]);
        git(copy, &["commit", "-q", "-m", &format!("Header stays put (#{id})")]);
        git(copy, &["push", "-q", "origin", "HEAD:ship"]);
    }
    ends(w, &h, &format!("Fixed.\nDONE: #{id}"));
    let (bare, fake) = crate::locking::lock(&made, "test remote").take().unwrap();
    (dir, project, id, bare, fake)
}

#[test]
fn here_work_its_session_merged_into_the_desks_branch_already_lands_with_no_pull_request_of_cues() {
    let w = World::new();
    let (dir, project, _id, _bare, fake) = done_here_as(&w, true);
    let main = git(&dir, &["rev-parse", "main"]).trim().to_string();
    assert!(!asked(&fake).contains("pr create"), "no second pull request: {}", asked(&fake));
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"].as_str(), Some("to_check"), "{it}");
    assert_eq!(git(&dir, &["rev-parse", "main"]).trim(), main, "main untouched");
}

#[test]
fn here_too_its_pull_request_goes_into_the_desks_branch_and_merged_there_it_is_landed() {
    let w = World::new();
    let (dir, project, id, bare, fake) = done_here(&w);
    let main = git(&dir, &["rev-parse", "main"]).trim().to_string();
    let f = item(&w, &project, "Header jumps")["finish"].clone();
    assert_eq!((f["step"].as_str(), f["base"].as_str()), (Some("review"), Some("ship")), "{f}");
    let args = asked(&fake);
    assert!(args.contains(&format!("--head desk/{id} --base ship --title")) && !args.contains("--base main"), "into ship: {args}");
    let pushed = git(&bare, &["rev-parse", &format!("desk/{id}")]).trim().to_string();
    git(&bare, &["update-ref", "refs/heads/ship", &pushed]);
    std::fs::write(fake.join("state"), json!({ "state": "MERGED", "mergeCommit": { "oid": pushed } }).to_string()).unwrap();
    w.hub().desk_pr_look(&id);
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"].as_str(), Some("to_check"), "merged into ship is landed: {it}");
    assert_eq!(git(&dir, &["rev-parse", "main"]).trim(), main, "main untouched");
}

#[test]
fn here_too_cues_closed_pull_request_with_its_work_on_the_desks_branch_lands_it() {
    let w = World::new();
    let (_dir, project, id, bare, fake) = done_here(&w);
    let pushed = git(&bare, &["rev-parse", &format!("desk/{id}")]).trim().to_string();
    git(&bare, &["update-ref", "refs/heads/ship", &pushed]);
    std::fs::write(fake.join("state"), r#"{"state":"CLOSED","mergeCommit":null}"#).unwrap();
    w.hub().desk_pr_look(&id);
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"].as_str(), Some("to_check"), "landed, not failed: {it}");
}

#[test]
fn here_too_the_leads_close_takes_a_commit_on_the_desks_branch() {
    let w = World::new();
    let (dir, project, id, bare, _fake) = done_here(&w);
    let pushed = git(&bare, &["rev-parse", &format!("desk/{id}")]).trim().to_string();
    git(&bare, &["update-ref", "refs/heads/ship", &pushed]);
    let d = super::desk::desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    ends(&w, &d, &format!("CLOSE: #{id} | commit: {} | why: merged into ship", &pushed[..9]));
    w.advance(1000);
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"].as_str(), Some("done"), "{it}");
    assert!(git(&dir, &["log", "--format=%s", "main"]).lines().all(|l| !l.contains(&format!("#{id}"))), "main untouched");
}

#[test]
fn the_leads_close_takes_a_commit_on_the_desks_branch_for_an_item_in_review() {
    let w = World::new();
    let ((dir, bare, there, project, id, h, _fake), _ssh) = routed(&w);
    let sha = works_on_ship(&there, &id);
    ends(&w, &h, &done_there(&there, &id));
    assert_eq!(item(&w, &project, "Header jumps")["finish"]["step"].as_str(), Some("review"));
    git(&bare, &["update-ref", "refs/heads/ship", &sha]);
    let d = super::desk::desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    ends(&w, &d, &format!("CLOSE: #{id} | commit: {} | why: merged into ship", &sha[..9]));
    w.advance(1000);
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"].as_str(), Some("done"), "{it}");
    assert!(git(&dir, &["log", "--format=%s", "main"]).lines().all(|l| !l.contains(&format!("#{id}"))), "main untouched");
}
