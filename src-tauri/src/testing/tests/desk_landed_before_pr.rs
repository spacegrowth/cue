//! #1887: on a Desk that lands by pull request onto a branch of its own ("ship"), an item worked on another machine that
//! started before its Desk sent work there (its holder told to start from main, as before #1841). Its pull request was
//! merged into ship by hand while it was still at work; at its DONE Cue opened a second pull request, into main. Now
//! its pull request goes into ship whatever it started from, and work already on ship lands with no pull request at
//! all. No network: the remote is a bare repository reached under a made-up address, gh the fake of desk_pr.rs.

use super::desk_commit::{ends, item};
use super::desk_pr::fake_gh;
use super::desk_remote::{done_there, routed_there_with};
use super::team::git;
use crate::testing::World;
use serde_json::json;
use std::path::{Path, PathBuf};

const ADDRESS: &str = "https://example.test/acme/widgets.git";

/// An item on "box" in a Desk landing by pull request, started onto main, its Desk set to land on "ship" only after:
/// (main checkout here, bare remote, clone there, project, id, holder, fake gh's folder), and the machine.
fn started_on_main(w: &World) -> ((PathBuf, PathBuf, PathBuf, String, String, String, PathBuf), crate::testing::FakeSsh) {
    let fake = std::env::temp_dir().join(format!("cue-landed-before-pr-{}-{}", std::process::id(), crate::clock::now_ms()));
    let before = |w: &World, project: &str, dir: &Path| {
        w.hub().desk_lands_set(project, &json!({ "how": "pr" })).unwrap();
        let (there, bare) = (dir.join("there"), dir.join("shared.git"));
        git(&there, &["config", "remote.origin.url", ADDRESS]);
        git(&there, &["config", &format!("url.{}.insteadOf", bare.to_string_lossy()), ADDRESS]);
    };
    let ((dir, bare, there, project, id, h), ssh) = routed_there_with(w, before);
    fake_gh(w, &fake);
    assert_eq!(item(w, &project, "Header jumps")["remote"]["onto"].as_str(), Some("main"), "started onto main");
    git(&dir, &["push", "-q", "origin", "main:ship"]);
    w.hub().desk_lands_set(&project, &json!({ "how": "pr", "onto": "ship" })).unwrap();
    ((dir, bare, there, project, id, h, fake), ssh)
}

/// Its holder's work there, on its branch made from the remote's main as it was told: the branch's tip.
fn works(there: &Path, id: &str) -> String {
    let branch = format!("desk/{id}");
    git(there, &["fetch", "-q", "origin"]);
    git(there, &["switch", "-q", "-c", &branch, "origin/main"]);
    std::fs::write(there.join("a.txt"), "a\n").unwrap();
    git(there, &["add", "-f", "a.txt"]);
    git(there, &["commit", "-q", "-m", &format!("Header stays put (#{id})")]);
    git(there, &["rev-parse", &branch]).trim().to_string()
}

/// Its work squash-merged into the remote's ship by hand (a commit of its own there, as GitHub's squash makes).
fn squashed_into_ship(there: &Path, id: &str) {
    git(there, &["switch", "-q", "-c", "by-hand", "origin/ship"]);
    git(there, &["checkout", &format!("desk/{id}"), "--", "a.txt"]);
    git(there, &["commit", "-q", "-m", "Merged by hand"]);
    git(there, &["push", "-q", "origin", "by-hand:ship"]);
    git(there, &["switch", "-q", &format!("desk/{id}")]);
}

fn asked(fake: &Path) -> String {
    std::fs::read_to_string(fake.join("args")).unwrap_or_default()
}

#[test]
fn work_merged_into_the_desks_branch_by_hand_while_at_work_lands_with_no_second_pull_request() {
    let w = World::new();
    let ((dir, bare, there, project, id, h, fake), _ssh) = started_on_main(&w);
    let main = git(&dir, &["rev-parse", "main"]).trim().to_string();
    works(&there, &id);
    squashed_into_ship(&there, &id);
    ends(&w, &h, &done_there(&there, &id));
    w.settle();
    let args = asked(&fake);
    assert!(!args.contains("pr create"), "no second pull request: {args}");
    assert!(git(&bare, &["branch", "--list", &format!("desk/{id}")]).trim().is_empty(), "nothing pushed");
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"].as_str(), Some("to_check"), "landed on ship: {it}");
    assert_eq!(it["finish"]["base"].as_str(), Some("ship"), "{it}");
    assert_eq!(git(&dir, &["rev-parse", "main"]).trim(), main, "main untouched");
    assert_eq!(git(&bare, &["rev-parse", "main"]).trim(), main, "main on the remote untouched");
}

#[test]
fn an_item_started_onto_main_has_its_pull_request_go_into_the_desks_branch_never_main() {
    let w = World::new();
    let ((_dir, _bare, there, project, id, h, fake), _ssh) = started_on_main(&w);
    works(&there, &id);
    ends(&w, &h, &done_there(&there, &id));
    let args = asked(&fake);
    assert!(args.contains(&format!("--head desk/{id} --base ship --title")), "into ship: {args}");
    assert!(!args.contains("--base main"), "no pull request into main: {args}");
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["finish"]["step"].as_str(), it["finish"]["base"].as_str()), (Some("review"), Some("ship")), "{it}");
    assert_eq!(it["remote"]["onto"].as_str(), Some("ship"), "its line kept as where it went: {it}");
}
