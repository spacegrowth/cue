//! PR landing and the push choices (desk/hub/landing/pr.rs). No network: `origin` is a bare repository in a temp folder, and
//! gh is a fake script that keeps its arguments and answers from files the test writes.

use super::desk_commit::{ends, item, routed_with};
use super::desk_lands::{set, Checker};
use super::team::git;
use crate::testing::World;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A bare repository as the main checkout's `origin`, with main pushed to it, and a fake gh: (the bare repository,
/// the fake's folder).
pub(super) fn remote(w: &World, dir: &Path) -> (PathBuf, PathBuf) {
    let at = std::env::temp_dir().join(format!("cue-pr-{}-{}", std::process::id(), crate::clock::now_ms()));
    let bare = at.join("origin.git");
    let fake = at.join("gh");
    std::fs::create_dir_all(&fake).unwrap();
    git(&at, &["init", "-q", "--bare", "-b", "main", &bare.to_string_lossy()]);
    git(dir, &["remote", "add", "origin", &bare.to_string_lossy()]);
    git(dir, &["push", "-q", "origin", "main"]);
    fake_gh(w, &fake);
    (bare, fake)
}

/// The fake gh in folder `fake`, set as the Desk's: it keeps its arguments in `args` and answers from the files there.
pub(super) fn fake_gh(w: &World, fake: &Path) {
    std::fs::create_dir_all(fake).unwrap();
    let script = fake.join("gh");
    let f = fake.to_string_lossy();
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\necho \"$@\" >> '{f}/args'\nif [ -f '{f}/hang' ]; then exec sleep 30; fi\ncase \"$1 $2\" in\n  'pr list') case \"$*\" in *merged*) cat '{f}/merged' 2>/dev/null || echo '[]';; *) cat '{f}/open' 2>/dev/null || echo '[]';; esac;;\n  'pr create') if [ -f '{f}/fail' ]; then cat '{f}/fail' >&2; exit 1; fi; echo 'https://example.test/o/r/pull/7';;\n  'pr view') cat '{f}/state' || exit 1;;\n  'run view') cat '{f}/log' || exit 1;;\n  'pr merge') if [ -f '{f}/nojoin' ]; then cat '{f}/nojoin' >&2; exit 1; fi;;\n  'api graphql') cat '{f}/queue' || exit 1;;\n  'api --hostname') cat '{f}/commit' || exit 1;;\nesac\n"
        ),
    )
    .unwrap();
    std::fs::write(fake.join("state"), r#"{"state":"OPEN","mergeCommit":null}"#).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    w.hub().desk_set_gh(&script.to_string_lossy());
}

/// An item of a project set to `lands`, its copy holding a.txt, said DONE (checked by `Checker`): (main checkout,
/// project, item, its holder, the bare origin and the fake gh's folder; None for both without a remote).
pub(super) fn done(w: &World, lands: Value, with_remote: bool, fail: &str) -> (PathBuf, String, String, String, Option<(PathBuf, PathBuf)>) {
    done_never(w, lands, with_remote, fail, &[])
}

/// `done`, with `never` as the project's words never committed.
pub(super) fn done_never(w: &World, lands: Value, with_remote: bool, fail: &str, never: &[&str]) -> (PathBuf, String, String, String, Option<(PathBuf, PathBuf)>) {
    done_as(w, lands, with_remote, fail, never, |_| {})
}

/// `done` with a remote, `before` done to the main checkout just before it's said DONE (the connection cut, say).
pub(super) fn done_then(w: &World, lands: Value, before: fn(&Path)) -> (PathBuf, String, String, String, Option<(PathBuf, PathBuf)>) {
    done_as(w, lands, true, "", &[], before)
}

fn done_as(w: &World, lands: Value, with_remote: bool, fail: &str, never: &[&str], before: fn(&Path)) -> (PathBuf, String, String, String, Option<(PathBuf, PathBuf)>) {
    w.hub().desk_set_installer(Arc::new(Checker::default()));
    let made = std::sync::Mutex::new(None);
    let (dir, project, id, h) = routed_with(
        w,
        |w, h, dir| {
            set(w, h, lands.clone());
            if !never.is_empty() {
                let project = w.snapshot().session(h)["project"].as_str().unwrap().to_string();
                w.hub().set_setting("project.never", json!({ project: never })).unwrap();
            }
            if with_remote {
                let r = remote(w, dir);
                if !fail.is_empty() {
                    std::fs::write(r.1.join("fail"), fail).unwrap();
                }
                *crate::locking::lock(&made, "test remote") = Some(r);
            }
        },
        |_, _, _| {},
    );
    let path = item(w, &project, "Header jumps")["tree"]["path"].as_str().unwrap().to_string();
    std::fs::write(Path::new(&path).join("a.txt"), "a\n").unwrap();
    before(&dir);
    ends(w, &h, &format!("Fixed.\nDONE: #{id}"));
    let made = crate::locking::lock(&made, "test remote").take();
    (dir, project, id, h, made)
}

pub(super) fn fin(w: &World, project: &str) -> Value {
    item(w, project, "Header jumps")["finish"].clone()
}

#[test]
fn a_pull_request_is_opened_from_its_pushed_branch_and_merged_it_lands() {
    let w = World::new();
    let (dir, project, id, _, r) = done(&w, json!({ "how": "pr" }), true, "");
    let (bare, fake) = r.unwrap();
    let before = git(&dir, &["rev-parse", "main"]);
    let f = fin(&w, &project);
    assert_eq!((f["step"].as_str(), f["pr"].as_str()), (Some("review"), Some("https://example.test/o/r/pull/7")), "{f}");
    assert_eq!(git(&dir, &["rev-parse", "main"]), before, "main isn't touched");
    let branch = format!("desk/{id}");
    let pushed = git(&bare, &["rev-parse", &branch]).trim().to_string();
    assert_eq!(git(&bare, &["show", &format!("{pushed}:a.txt")]), "a\n", "its work is on its branch at origin");
    assert_eq!(git(&bare, &["rev-parse", "main"]), before, "origin's main isn't pushed");
    let args = std::fs::read_to_string(fake.join("args")).unwrap();
    assert!(args.contains(&format!("pr create --head {branch} --base main --title Header jumps (#{id})")), "{args}");
    // Still open: in review as it was.
    w.hub().desk_pr_look(&id);
    assert_eq!(fin(&w, &project)["step"], "review");
    // Merged on the remote: landed once its commit is on main.
    git(&bare, &["update-ref", "refs/heads/main", &pushed]);
    std::fs::write(fake.join("state"), json!({ "state": "MERGED", "mergeCommit": { "oid": pushed } }).to_string()).unwrap();
    w.hub().desk_pr_look(&id);
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["tree"].is_null()), (Some("to_check"), true), "landed, its copy removed: {it}");
    assert_eq!(git(&dir, &["rev-parse", "main"]).trim(), pushed, "the main checkout brought up to it");
}

#[test]
fn a_pull_request_closed_without_merging_goes_back_to_its_holder() {
    let w = World::new();
    let (_, project, id, h, r) = done(&w, json!({ "how": "pr" }), true, "");
    let (_, fake) = r.unwrap();
    std::fs::write(fake.join("state"), r#"{"state":"CLOSED","mergeCommit":null}"#).unwrap();
    w.hub().desk_pr_look(&id);
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["finish"]["step"].as_str(), it["finish"]["question"].as_str()), (Some("pr_closed"), Some(crate::desk::hub::landing::pr::PR_CLOSED)), "{it}");
    assert!(!it["tree"].is_null(), "its copy kept for the fix");
    assert!(w.hosted.sent().iter().any(|(s, t)| *s == h && t.contains(crate::desk::hub::landing::pr::PR_CLOSED)), "its holder is told");
}

#[test]
fn with_no_remote_no_pull_request_is_opened_and_the_item_says_why() {
    let w = World::new();
    let (dir, project, _, _, _) = done(&w, json!({ "how": "pr" }), false, "");
    let before = git(&dir, &["rev-parse", "main"]);
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["finish"]["step"], "pr_failed", "{it}");
    assert!(it["finish"]["question"].as_str().unwrap().contains("no remote"), "{it}");
    assert!(!it["tree"].is_null(), "nothing lost: its copy kept");
    assert_eq!(git(&dir, &["rev-parse", "main"]), before);
}

#[test]
fn a_pull_request_gh_refuses_says_why_in_its_words_and_runs_again() {
    let w = World::new();
    let (_, project, id, _, r) = done(&w, json!({ "how": "pr" }), true, "HTTP 422: Validation Failed");
    let (_, fake) = r.unwrap();
    let f = fin(&w, &project);
    assert_eq!((f["step"].as_str(), f["question"].as_str()), (Some("pr_failed"), Some("The pull request couldn't be opened: HTTP 422: Validation Failed")), "{f}");
    std::fs::remove_file(fake.join("fail")).unwrap();
    w.hub().desk_rerun_landing(&id).unwrap();
    w.settle();
    assert_eq!(fin(&w, &project)["step"], "review", "run again, it's opened");
}

#[test]
fn push_after_each_landing_pushes_main_without_asking() {
    let w = World::new();
    let (dir, project, id, _, r) = done(&w, json!({ "push": "after" }), true, "");
    let (bare, _) = r.unwrap();
    let main = git(&dir, &["rev-parse", "main"]);
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), format!("Header jumps (#{id})"), "landed");
    assert_eq!(git(&bare, &["rev-parse", "main"]), main, "origin's main has it");
    assert_eq!(fin(&w, &project)["pushed"], "Pushed to origin");
}

#[test]
fn push_never_and_ask_each_time_push_nothing() {
    for push in ["never", "ask"] {
        let w = World::new();
        let (dir, project, id, _, r) = done(&w, json!({ "push": push }), true, "");
        let (bare, _) = r.unwrap();
        assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), format!("Header jumps (#{id})"), "{push}: landed");
        assert_ne!(git(&bare, &["rev-parse", "main"]), git(&dir, &["rev-parse", "main"]), "{push}: origin's main isn't pushed");
        assert!(fin(&w, &project)["pushed"].is_null(), "{push}");
        assert_eq!(crate::desk::one_way::kinds(&project), ["main"], "{push}: a session's push to main is asked about as before");
    }
}

/// Item in review, its pull request merged on the remote: (main checkout, project, item, the bare origin, the fake
/// gh's folder, the merged commit).
pub(super) fn merged(w: &World) -> (PathBuf, String, String, PathBuf, PathBuf, String) {
    let (dir, project, id, _, r) = done(w, json!({ "how": "pr" }), true, "");
    let (bare, fake) = r.unwrap();
    assert_eq!(fin(w, &project)["step"], "review");
    assert_eq!(fin(w, &project)["base"], "main", "its base branch is kept");
    let pushed = git(&bare, &["rev-parse", &format!("desk/{id}")]).trim().to_string();
    git(&bare, &["update-ref", "refs/heads/main", &pushed]);
    std::fs::write(fake.join("state"), json!({ "state": "MERGED", "mergeCommit": { "oid": pushed } }).to_string()).unwrap();
    (dir, project, id, bare, fake, pushed)
}

#[test]
fn a_merged_pull_request_main_cant_move_to_isnt_landed_and_says_why() {
    let w = World::new();
    let (dir, project, id, _, _, _) = merged(&w);
    // Main moved here meanwhile, not pushed: no fast-forward to the merged commit.
    std::fs::write(dir.join("b.txt"), "b\n").unwrap();
    git(&dir, &["add", "b.txt"]);
    git(&dir, &["commit", "-q", "-m", "here only"]);
    w.hub().desk_pr_look(&id);
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["finish"]["step"].as_str()), (Some("finishing"), Some("review")), "not landed: {it}");
    let wait = it["finish"]["wait"].as_str().unwrap_or("");
    assert!(wait.starts_with("Merged; waiting to bring it onto main: git wouldn't move main"), "{wait}");
    assert!(!it["tree"].is_null(), "its copy kept");
}

#[test]
fn a_merged_pull_request_waits_while_the_main_checkout_is_on_another_branch() {
    let w = World::new();
    let (dir, project, id, _, _, pushed) = merged(&w);
    git(&dir, &["checkout", "-q", "-b", "other"]);
    let other = git(&dir, &["rev-parse", "other"]);
    w.hub().desk_pr_look(&id);
    w.settle();
    let f = fin(&w, &project);
    assert_eq!((f["step"].as_str(), f["wait"].as_str()), (Some("review"), Some("Merged; waiting to bring it onto main: the main checkout is on other, not main")), "{f}");
    assert_eq!(git(&dir, &["rev-parse", "other"]), other, "the branch it's on isn't moved");
    // Back on main: it's brought up and lands.
    git(&dir, &["checkout", "-q", "main"]);
    w.hub().desk_pr_look(&id);
    w.settle();
    assert_eq!(item(&w, &project, "Header jumps")["state"], "to_check");
    assert_eq!(git(&dir, &["rev-parse", "main"]).trim(), pushed);
}

#[test]
fn the_landing_isnt_run_again_while_its_pull_request_is_open() {
    let w = World::new();
    let (_, project, id, _, r) = done(&w, json!({ "how": "pr" }), true, "");
    let (_, fake) = r.unwrap();
    let no = w.hub().desk_rerun_landing(&id).unwrap_err();
    assert!(no.contains("open for review"), "{no}");
    assert_eq!(fin(&w, &project)["step"], "review");
    let args = std::fs::read_to_string(fake.join("args")).unwrap();
    assert_eq!(args.matches("pr create").count(), 1, "{args}");
}

#[test]
fn an_open_pull_request_for_its_branch_is_used_again() {
    let w = World::new();
    let (_, project, id, _, r) = done(&w, json!({ "how": "pr" }), true, "HTTP 422: Validation Failed");
    let (_, fake) = r.unwrap();
    assert_eq!(fin(&w, &project)["step"], "pr_failed");
    std::fs::write(fake.join("open"), r#"[{"url":"https://example.test/o/r/pull/3"}]"#).unwrap();
    w.hub().desk_rerun_landing(&id).unwrap();
    w.settle();
    let f = fin(&w, &project);
    assert_eq!((f["step"].as_str(), f["pr"].as_str()), (Some("review"), Some("https://example.test/o/r/pull/3")), "{f}");
    let args = std::fs::read_to_string(fake.join("args")).unwrap();
    assert!(args.contains(&format!("pr list --head desk/{id} --state open --json url")), "{args}");
    assert_eq!(args.matches("pr create").count(), 1, "only the first try created one: {args}");
}

#[test]
fn a_gh_that_hangs_is_cut_off() {
    let w = World::new();
    let (_, project, id, _, r) = done(&w, json!({ "how": "pr" }), true, "");
    let (_, fake) = r.unwrap();
    w.hub().desk_set_net_cap(300);
    std::fs::write(fake.join("hang"), "").unwrap();
    let began = std::time::Instant::now();
    for _ in 0..3 {
        w.hub().desk_pr_look(&id);
    }
    assert!(began.elapsed() < std::time::Duration::from_secs(10), "{:?}", began.elapsed());
    let f = fin(&w, &project);
    assert_eq!(f["step"], "review");
    assert_eq!(f["wait"], "Cue can't read its pull request: gh didn't answer in 300ms", "said from the third miss: {f}");
}

#[test]
fn a_push_that_hangs_is_cut_off() {
    let w = World::new();
    w.hub().desk_set_net_cap(300);
    let at = std::env::temp_dir().join(format!("cue-pr-hang-{}-{}", std::process::id(), crate::clock::now_ms()));
    std::fs::create_dir_all(&at).unwrap();
    // A remote (a folder here) whose receiving end never answers.
    let stuck = at.join("stuck");
    std::fs::write(&stuck, "#!/bin/sh\nexec sleep 30\n").unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&stuck, std::fs::Permissions::from_mode(0o755)).unwrap();
    let (repo, bare) = (at.join("r"), at.join("origin.git"));
    git(&at, &["init", "-q", "--bare", "-b", "main", &bare.to_string_lossy()]);
    git(&at, &["init", "-q", "-b", "main", &repo.to_string_lossy()]);
    git(&repo, &["commit", "-q", "--allow-empty", "-m", "one"]);
    git(&repo, &["remote", "add", "origin", &bare.to_string_lossy()]);
    git(&repo, &["config", "remote.origin.receivepack", &stuck.to_string_lossy()]);
    let began = std::time::Instant::now();
    let said = w.hub().net_git(&repo.to_string_lossy(), &["push", "-q", "origin", "main"]);
    assert!(began.elapsed() < std::time::Duration::from_secs(10), "{:?}", began.elapsed());
    assert_eq!(said.unwrap_err(), "git didn't answer in 300ms");
}

/// A Desk landing by pull request starts each item from its line as the remote has it, and squashes its work onto that
/// line fetched again (#1540, desk/hub/landing/pr_line.rs): never on commits only this machine has. Also a pull request
/// onto the Desk's branch for finished work, and one from a branch in the project's own folder.
mod start {
    use super::super::desk_commit::{ends, item, routed_with};
    use super::super::desk_lands::{set, Checker};
    use super::super::team::git;
    use super::{fin, remote};
    use crate::testing::World;
    use serde_json::{json, Value};
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    /// An item of a project set to `lands` with a remote, `before` run on the main checkout once the remote is there
    /// and before the item starts: (main checkout, project, item, its holder, the bare origin, the fake gh's folder).
    fn started(w: &World, lands: Value, before: impl Fn(&Path, &Path)) -> (PathBuf, String, String, String, PathBuf, PathBuf) {
        w.hub().desk_set_installer(Arc::new(Checker::default()));
        let made = std::sync::Mutex::new(None);
        let (dir, project, id, h) = routed_with(
            w,
            |w, h, dir| {
                set(w, h, lands.clone());
                let r = remote(w, dir);
                before(dir, &r.0);
                *crate::locking::lock(&made, "test remote") = Some(r);
            },
            |_, _, _| {},
        );
        let (bare, fake) = crate::locking::lock(&made, "test remote").take().unwrap();
        (dir, project, id, h, bare, fake)
    }

    /// Its copy's folder.
    fn copy(w: &World, project: &str) -> PathBuf {
        PathBuf::from(item(w, project, "Header jumps")["tree"]["path"].as_str().unwrap())
    }

    /// A commit with file `f` on main here only, never pushed.
    fn here_only(dir: &Path, f: &str) {
        std::fs::write(dir.join(f), "here\n").unwrap();
        git(dir, &["add", "-f", f]);
        git(dir, &["commit", "-q", "-m", "here only"]);
    }

    /// A commit with file `f` pushed to `bare`'s `branch` from another clone, as another machine would: its tip.
    fn pushed_elsewhere(bare: &Path, branch: &str, f: &str) -> String {
        let other = bare.with_file_name(format!("elsewhere-{f}"));
        git(bare.parent().unwrap(), &["clone", "-q", "-b", branch, &bare.to_string_lossy(), &other.to_string_lossy()]);
        git(&other, &["config", "user.email", "t@example.test"]);
        git(&other, &["config", "user.name", "t"]);
        std::fs::write(other.join(f), "there\n").unwrap();
        git(&other, &["add", "-f", f]);
        git(&other, &["commit", "-q", "-m", "elsewhere"]);
        git(&other, &["push", "-q", "origin", branch]);
        git(bare, &["rev-parse", branch]).trim().to_string()
    }

    /// Files in commit `c` of `repo`.
    fn files(repo: &Path, c: &str) -> String {
        git(repo, &["ls-tree", "-r", "--name-only", c])
    }

    /// Its pull request's branch on `bare`, merged into `line` there; the fake gh says so.
    fn merge(bare: &Path, fake: &Path, id: &str, line: &str) -> String {
        let pushed = git(bare, &["rev-parse", &format!("desk/{id}")]).trim().to_string();
        git(bare, &["update-ref", &format!("refs/heads/{line}"), &pushed]);
        std::fs::write(fake.join("state"), json!({ "state": "MERGED", "mergeCommit": { "oid": pushed } }).to_string()).unwrap();
        pushed
    }

    #[test]
    fn its_copy_starts_from_the_remotes_main_and_its_pull_request_carries_nothing_only_this_machine_has() {
        let w = World::new();
        let (dir, project, id, h, bare, _) = started(&w, json!({ "how": "pr" }), |dir, _| here_only(dir, "here.txt"));
        let path = copy(&w, &project);
        assert!(!path.join("here.txt").exists(), "cut from origin's main, not this machine's");
        std::fs::write(path.join("a.txt"), "a\n").unwrap();
        ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
        assert_eq!(fin(&w, &project)["step"], "review", "{}", fin(&w, &project));
        let pushed = git(&bare, &["rev-parse", &format!("desk/{id}")]).trim().to_string();
        assert_eq!(git(&bare, &["rev-parse", &format!("{pushed}^")]).trim(), git(&bare, &["rev-parse", "main"]).trim(), "one commit on origin's main");
        let has = files(&bare, &pushed);
        assert!(has.contains("a.txt") && !has.contains("here.txt"), "{has}");
        assert!(git(&dir, &["log", "--format=%s", "main"]).starts_with("here only"), "this machine's main isn't touched");
    }

    #[test]
    fn its_work_is_squashed_onto_the_remotes_main_as_it_is_at_done() {
        let w = World::new();
        let (dir, project, id, h, bare, _) = started(&w, json!({ "how": "pr" }), |_, _| {});
        let here = git(&dir, &["rev-parse", "main"]);
        std::fs::write(copy(&w, &project).join("a.txt"), "a\n").unwrap();
        // Main moved on the remote after the copy was cut.
        let theirs = pushed_elsewhere(&bare, "main", "there.txt");
        ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
        assert_eq!(fin(&w, &project)["step"], "review", "{}", fin(&w, &project));
        let pushed = git(&bare, &["rev-parse", &format!("desk/{id}")]).trim().to_string();
        assert_eq!(git(&bare, &["rev-parse", &format!("{pushed}^")]).trim(), theirs, "on top of origin's main as it is now");
        assert!(files(&bare, &pushed).contains("there.txt"));
        assert_eq!(git(&dir, &["rev-parse", "main"]), here, "this machine's main isn't touched");
    }

    #[test]
    fn a_remote_that_cant_be_read_at_done_holds_it_in_the_line_saying_why() {
        let w = World::new();
        let (dir, project, id, h, bare, fake) = started(&w, json!({ "how": "pr" }), |_, _| {});
        std::fs::write(copy(&w, &project).join("a.txt"), "a\n").unwrap();
        git(&dir, &["remote", "set-url", "origin", &bare.with_file_name("gone.git").to_string_lossy()]);
        ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
        let f = fin(&w, &project);
        assert_eq!(f["step"], "line", "{f}");
        assert!(f["wait"].as_str().unwrap_or("").starts_with("Cue couldn't read main from origin"), "{f}");
        assert!(!fake.join("args").exists() || !std::fs::read_to_string(fake.join("args")).unwrap().contains("pr create"), "no pull request opened");
    }

    #[test]
    fn a_pull_request_goes_onto_the_desks_branch_as_the_remote_has_it_and_merged_it_lands() {
        let w = World::new();
        let (dir, project, id, h, bare, fake) = started(&w, json!({ "how": "pr", "onto": "next" }), |dir, _| {
            git(dir, &["branch", "next"]);
            git(dir, &["push", "-q", "origin", "next"]);
        });
        let theirs = git(&bare, &["rev-parse", "next"]).trim().to_string();
        let main = git(&dir, &["rev-parse", "main"]);
        std::fs::write(copy(&w, &project).join("a.txt"), "a\n").unwrap();
        ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
        let f = fin(&w, &project);
        assert_eq!((f["step"].as_str(), f["base"].as_str()), (Some("review"), Some("next")), "{f}");
        let args = std::fs::read_to_string(fake.join("args")).unwrap();
        assert!(args.contains(&format!("pr create --head desk/{id} --base next")), "{args}");
        let pushed = merge(&bare, &fake, &id, "next");
        assert_eq!(git(&bare, &["rev-parse", &format!("{pushed}^")]).trim(), theirs);
        // Merged: landed, next here brought up to it, main untouched.
        w.hub().desk_pr_look(&id);
        w.settle();
        assert_eq!(item(&w, &project, "Header jumps")["state"], "to_check");
        assert_eq!(git(&dir, &["rev-parse", "next"]).trim(), pushed);
        assert_eq!(git(&dir, &["rev-parse", "main"]), main);
    }

    #[test]
    fn a_branch_in_the_projects_folder_opens_a_pull_request_and_merged_the_folder_goes_back_to_main() {
        let w = World::new();
        let (dir, project, id, h, bare, fake) = started(&w, json!({ "where": "branch", "how": "pr" }), |_, _| {});
        assert_eq!(item(&w, &project, "Header jumps")["tree"]["in_place"], true);
        let branch = format!("desk/{id}");
        assert_eq!(git(&dir, &["branch", "--show-current"]).trim(), branch);
        std::fs::write(dir.join("a.txt"), "a\n").unwrap();
        ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
        assert_eq!(fin(&w, &project)["step"], "review", "{}", fin(&w, &project));
        assert_eq!(git(&dir, &["branch", "--show-current"]).trim(), branch, "the folder stays on its branch while it's in review");
        let pushed = merge(&bare, &fake, &id, "main");
        w.hub().desk_pr_look(&id);
        w.settle();
        let it = item(&w, &project, "Header jumps");
        assert_eq!((it["state"].as_str(), it["tree"].is_null()), (Some("to_check"), true), "{it}");
        assert_eq!(git(&dir, &["branch", "--show-current"]).trim(), "main", "the folder is back on main");
        assert_eq!(git(&dir, &["rev-parse", "main"]).trim(), pushed, "brought up to the merge");
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "a\n");
    }
}
