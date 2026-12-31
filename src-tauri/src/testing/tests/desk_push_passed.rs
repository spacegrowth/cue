//! Sent to GitHub once the steps after landing pass (#1457, desk/lands_words.rs push "passed"), and a Desk whose
//! finished work goes on its own branch pushing that branch (desk/hub/landing/push_main.rs `desk_push_desk_branch`).
//! No network: `origin` is a bare repository in a temp folder (desk_pr.rs `done`).

use super::desk::sent_to;
use super::desk_commit::tick;
use super::desk_pr::{done, fin};
use super::desk_remote::{answer, push_card};
use super::team::git;
use crate::testing::World;
use serde_json::json;
use std::path::Path;

/// Ticks enough for an item's steps after landing to run and it to move on.
fn settle(w: &World) {
    for _ in 0..4 {
        tick(w);
    }
    w.settle();
}

/// A step after landing that notes what origin's main is as it runs, into `probe`.
fn probe_step(probe: &Path) -> String {
    format!("[Probe] git ls-remote origin refs/heads/main > {}", probe.display())
}

#[test]
fn once_its_steps_pass_main_is_pushed_after_them_not_before() {
    let w = World::new();
    let probe = w.home().join("probe");
    let (dir, project, id, _, r) = done(&w, json!({ "push": "passed", "after": "command", "after_steps": [probe_step(&probe)] }), true, "");
    let (bare, _) = r.unwrap();
    settle(&w);
    let main = git(&dir, &["rev-parse", "main"]).trim().to_string();
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), format!("Header jumps (#{id})"), "landed");
    // As the step ran, origin's main was still the one before: the push came after it.
    let seen = std::fs::read_to_string(&probe).unwrap_or_default();
    assert!(!seen.is_empty(), "the step ran");
    assert!(!seen.contains(&main), "pushed before its step ran: {seen}");
    assert_eq!(git(&bare, &["rev-parse", "main"]).trim(), main, "origin's main has it once the step passed");
    assert_eq!(fin(&w, &project)["pushed"], "Pushed to origin");
}

#[test]
fn a_failing_step_sends_nothing_and_the_item_goes_back_to_its_session_with_why() {
    let w = World::new();
    let (dir, project, id, h, r) = done(&w, json!({ "push": "passed", "after": "command", "after_steps": ["[Deploy] echo no way >&2; exit 3"] }), true, "");
    let (bare, _) = r.unwrap();
    settle(&w);
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), format!("Header jumps (#{id})"), "landed");
    assert_ne!(git(&bare, &["rev-parse", "main"]).trim(), git(&dir, &["rev-parse", "main"]).trim(), "nothing sent");
    assert!(fin(&w, &project)["pushed"].is_null(), "{}", fin(&w, &project));
    let told = sent_to(&w, &h);
    let back = told.iter().find(|t| t.contains(&format!("Desk item #{id}")) && t.contains("isn't done")).unwrap_or_else(|| panic!("not sent back: {told:?}"));
    assert!(back.contains("Deploy") && back.contains("Nothing was sent to GitHub"), "{back}");
}

#[test]
fn right_away_still_pushes_before_its_steps() {
    let w = World::new();
    let probe = w.home().join("probe");
    let (dir, _, _, _, r) = done(&w, json!({ "push": "after", "after": "command", "after_steps": [probe_step(&probe)] }), true, "");
    let (bare, _) = r.unwrap();
    settle(&w);
    let main = git(&dir, &["rev-parse", "main"]).trim().to_string();
    assert!(std::fs::read_to_string(&probe).unwrap_or_default().contains(&main), "pushed before its step ran, as Right away says");
    assert_eq!(git(&bare, &["rev-parse", "main"]).trim(), main);
}

#[test]
fn a_desk_on_its_own_branch_pushes_that_branch_never_main() {
    let w = World::new();
    let (dir, project, id, _, r) = done(&w, json!({ "push": "after", "onto": "web" }), true, "");
    let (bare, _) = r.unwrap();
    settle(&w);
    let main = git(&bare, &["rev-parse", "main"]).trim().to_string();
    assert_eq!(git(&dir, &["log", "-1", "--format=%s", "web"]).trim(), format!("Header jumps (#{id})"), "landed on web");
    assert_eq!(git(&bare, &["rev-parse", "web"]).trim(), git(&dir, &["rev-parse", "web"]).trim(), "origin's web has it");
    assert_eq!(git(&dir, &["rev-parse", "main"]).trim(), main, "main untouched, here and there");
    assert_eq!(fin(&w, &project)["pushed"], "Pushed web to origin");
    drop(w);
    // Once its steps pass is at once there: nothing runs after an item on web.
    let w = World::new();
    let (dir, _, _, _, r) = done(&w, json!({ "push": "passed", "onto": "web" }), true, "");
    let (bare, _) = r.unwrap();
    settle(&w);
    assert_eq!(git(&bare, &["rev-parse", "web"]).trim(), git(&dir, &["rev-parse", "web"]).trim(), "passed: origin's web has it");
}

#[test]
fn a_desk_on_its_own_branch_that_asks_first_pushes_that_branch_on_yes() {
    let w = World::new();
    let (dir, project, _, _, r) = done(&w, json!({ "push": "ask", "onto": "web" }), true, "");
    let (bare, _) = r.unwrap();
    settle(&w);
    assert!(git_ok(&bare, &["rev-parse", "--verify", "-q", "refs/heads/web"]).is_none(), "nothing sent before your yes");
    let card = push_card(&w, &project).expect("asked");
    assert_eq!(card["tool_input"]["desk_push"]["branch"], "web", "{card}");
    assert!(card.to_string().contains("Upload web to"), "{card}");
    answer(&w, card["id"].as_str().unwrap(), "Yes");
    settle(&w);
    assert_eq!(git(&bare, &["rev-parse", "web"]).trim(), git(&dir, &["rev-parse", "web"]).trim(), "pushed on yes");
}

#[test]
fn a_branch_moved_on_the_remote_is_never_overwritten() {
    let w = World::new();
    let (dir, project, _, _, r) = done(&w, json!({ "push": "after", "onto": "web" }), true, "");
    let (bare, _) = r.unwrap();
    settle(&w);
    // Someone else pushes to web; this Mac adds work of its own to web too.
    let other = bare.parent().unwrap().join("other");
    git(bare.parent().unwrap(), &["clone", "-q", "-b", "web", &bare.to_string_lossy(), &other.to_string_lossy()]);
    std::fs::write(other.join("theirs.txt"), "theirs\n").unwrap();
    git(&other, &["add", "-f", "theirs.txt"]);
    git(&other, &["-c", "user.email=t@example.com", "-c", "user.name=T", "commit", "-q", "-m", "theirs"]);
    git(&other, &["push", "-q", "origin", "web"]);
    let theirs = git(&bare, &["rev-parse", "web"]).trim().to_string();
    let mine = git(&dir, &["commit-tree", "-p", "web", "-m", "mine", &format!("{}^{{tree}}", git(&dir, &["rev-parse", "web"]).trim())]).trim().to_string();
    git(&dir, &["update-ref", "refs/heads/web", &mine]);
    let e = w.hub().desk_push_branch(&project, &dir.to_string_lossy(), "web").unwrap_err();
    assert!(e.contains("nothing there was overwritten"), "{e}");
    assert_eq!(git(&bare, &["rev-parse", "web"]).trim(), theirs, "theirs kept");
    assert_eq!(git(&dir, &["rev-parse", "web"]).trim(), mine, "ours kept too");
}

#[test]
fn the_lead_cant_pick_once_its_steps_pass() {
    // Only on the owner's own words (#2097): it's a change that asks less, checked where the lead's line is saved.
    let c = json!({});
    assert!(crate::desk::lands::propose(&c, "p", crate::desk::lands::Place::Repo, "push", "passed", &[]).is_ok());
    assert_eq!(crate::desk::one_way::settings_less::lands_less("push", "passed"), Some(crate::desk::one_way::asks_less::Less::PushAfter));
}

/// git in `dir`, None when it fails.
fn git_ok(dir: &Path, args: &[&str]) -> Option<String> {
    let out = std::process::Command::new("git").args(args).current_dir(dir).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).to_string())
}
