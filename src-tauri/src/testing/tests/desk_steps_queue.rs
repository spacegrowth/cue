//! A Desk's steps after landing gathered into a batch (#1264, desk/hub/landing/steps_queue.rs): with "Together, in a
//! batch" picked, a finished item waits on main under Waiting to install; its Desk's wait after the first (#1326, #1550), or at
//! once on Install now (or the lead's INSTALL: main), the steps run once for all, here or on the machine the Desk
//! lands on ("box", a stand-in whose commands run in place). The app's own installer never takes them.

use super::desk_commit::{ends, item, routed_with, tick};
use super::desk_lands::{set, Checker};
use super::desk_remote::routed_there_with;
use super::team::git;
use crate::testing::World;
use serde_json::json;
use std::path::Path;
use std::sync::Arc;

/// An installer that notes every install of the app started: none should, on another project's Desk.
#[derive(Default)]
struct Starts(std::sync::Mutex<Vec<String>>);

impl crate::desk::Installer for Starts {
    fn has(&self, _repo: &str, _commit: &str) -> bool {
        false
    }

    fn start(&self, repo: &str, _commit: &str, _tag: &str) -> Result<(), String> {
        crate::locking::lock(&self.0, "starts").push(repo.to_string());
        Ok(())
    }

    fn status(&self) -> Option<crate::desk::InstallStatus> {
        None
    }

    fn contains(&self, repo: &str, commit: &str, of: &str) -> bool {
        crate::install::self_install::is_ancestor(repo, commit, of)
    }
}

/// The holder's work in its copy, and its DONE.
pub(super) fn done_here(w: &World, project: &str, id: &str, h: &str) {
    let path = item(w, project, "Header jumps")["tree"]["path"].as_str().unwrap().to_string();
    std::fs::write(Path::new(&path).join("a.txt"), "a\n").unwrap();
    ends(w, h, &format!("Fixed.\nDONE: #{id}"));
}

#[test]
fn a_desks_steps_after_landing_wait_to_install_and_run_on_install_now() {
    let w = World::new();
    let checker = Arc::new(Checker::default());
    w.hub().desk_set_installer(checker.clone());
    let ran = w.home().join("installed").to_string_lossy().to_string();
    let (dir, project, id, h) = routed_with(&w, |w, h, _| set(w, h, json!({ "after": "command", "after_steps": [format!("[Install] echo in >> {ran}")], "after_when": "queue" })), |_, _, _| {});
    let lands = super::desk::desk(&w, &project)["lands"]["set"].clone();
    assert_eq!((lands["after_when"].as_str(), lands["after_names"].clone()), (Some("queue"), json!({ "installing": "Install" })), "the group reads Waiting to install, its button Install now: {lands}");
    done_here(&w, &project, &id, &h);
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), format!("Header jumps (#{id})"), "landed");
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["finish"]["step"].as_str(), it["finish"]["steps_wait"].as_bool()), (Some("finishing"), Some("queued"), Some(true)), "waiting to install: {it}");
    assert!(!Path::new(&ran).exists(), "its step didn't run as it landed");
    // Nothing runs before its batch's wait is up (#1326, #1550: 5 minutes unless changed); the app's installer never
    // takes it.
    w.advance(4 * 60_000);
    tick(&w);
    assert_eq!(item(&w, &project, "Header jumps")["finish"]["step"], "queued");
    assert!(!Path::new(&ran).exists());
    assert_eq!(w.snapshot().0["desk"]["install_at"].as_u64().unwrap_or(0), 0, "no app install due for it");
    // Install now on the group (the window's, as the lead's INSTALL: main).
    let said = w.hub().desk_lead_install(&project).unwrap();
    assert!(said.contains(&format!("#{id}")), "{said}");
    w.settle();
    w.advance(1000);
    assert_eq!(std::fs::read_to_string(&ran).unwrap_or_default(), "in\n", "run once, in the project's folder");
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"].as_str(), Some("to_check"), "{it}");
    assert!(w.hub().desk_lead_install(&project).is_err(), "nothing waits now");
}

#[test]
fn on_another_projects_desk_a_batch_of_two_runs_its_steps_once_by_itself_its_wait_after_the_first() {
    // #1326: a Desk for a throwaway repository (not Cue's) whose steps after landing run in a batch: both items wait,
    // then the steps run once on their own and both go on to check. Nothing of Cue's own install is touched.
    let w = World::new();
    let starts = Arc::new(Starts::default());
    w.hub().desk_set_installer(starts.clone());
    let ran = w.home().join("installed").to_string_lossy().to_string();
    let (dir, project, a, h) = routed_with(&w, |w, h, _| set(w, h, json!({ "after": "command", "after_steps": [format!("[Install] echo in >> {ran}")], "after_when": "queue" })), |_, _, _| {});
    assert!(!crate::desk::hub::lead::checks::builds_this_cue(&dir.to_string_lossy()), "not Cue's own repository");
    let lead = super::desk::desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    let two = super::desk::second(&w, "cue-two");
    super::desk::ends(&w, &lead, "ITEM: Footer\nROUTE: #new -> cue-two | why: footer");
    w.advance(1000);
    let b = item(&w, &project, "Footer")["id"].as_str().unwrap().to_string();
    done_here(&w, &project, &a, &h);
    w.advance(2 * 60_000);
    let path = item(&w, &project, "Footer")["tree"]["path"].as_str().unwrap().to_string();
    std::fs::write(Path::new(&path).join("b.txt"), "b\n").unwrap();
    ends(&w, &two, &format!("Fixed.\nDONE: #{b}"));
    let log = git(&dir, &["log", "-2", "--format=%s"]);
    assert!(log.contains(&format!("Header jumps (#{a})")) && log.contains(&format!("Footer (#{b})")), "both landed: {log}");
    for t in ["Header jumps", "Footer"] {
        let it = item(&w, &project, t);
        assert_eq!((it["state"].as_str(), it["finish"]["step"].as_str(), it["finish"]["steps_wait"].as_bool()), (Some("finishing"), Some("queued"), Some(true)), "{t} waits in the batch: {it}");
    }
    let snap = w.snapshot().0;
    let due = snap["desk"]["steps_due"][&project].as_u64().unwrap_or(0);
    assert!(due > 0, "the batch says when it runs: {}", snap["desk"]["steps_due"]);
    assert_eq!(snap["desk"]["install_at"].as_u64().unwrap_or(0), 0, "no app install due for them");
    assert!(!Path::new(&ran).exists(), "nothing ran as they landed");
    // The Desk's wait (5 minutes) after the first: the steps run once, for both.
    w.advance(3 * 60_000);
    tick(&w);
    w.settle();
    w.advance(1000);
    assert_eq!(std::fs::read_to_string(&ran).unwrap_or_default(), "in\n", "run once, by itself");
    for t in ["Header jumps", "Footer"] {
        let it = item(&w, &project, t);
        assert_eq!(it["state"].as_str(), Some("to_check"), "{t} moved on: {it}");
    }
    tick(&w);
    w.settle();
    assert_eq!(std::fs::read_to_string(&ran).unwrap_or_default(), "in\n", "not again");
    assert!(w.snapshot().0["desk"]["steps_due"].get(&project).is_none(), "nothing waits now");
    assert!(crate::locking::lock(&starts.0, "starts").is_empty(), "Cue's own install never started");
}

#[test]
fn a_failed_step_on_install_now_stops_the_item_on_a_question_saying_which() {
    let w = World::new();
    w.hub().desk_set_installer(Arc::new(Checker::default()));
    let (_, project, id, h) = routed_with(&w, |w, h, _| set(w, h, json!({ "after": "command", "after_steps": ["[Deploy] echo broke; exit 3"], "after_when": "queue" })), |_, _, _| {});
    assert_eq!(super::desk::desk(&w, &project)["lands"]["set"]["after_names"], json!({ "installing": "Deploy" }), "Waiting for deploy, Deploy now");
    done_here(&w, &project, &id, &h);
    assert_eq!(item(&w, &project, "Header jumps")["finish"]["step"], "queued");
    // Install now on the item itself.
    w.hub().desk_item_act(&id, "install_now", "").unwrap();
    w.settle();
    w.advance(1000);
    // Tried once more by itself first (#1731, retry.rs), then it stops for good.
    assert_eq!(item(&w, &project, "Header jumps")["finish"]["wait"], crate::desk::hub::landing::retry::RETRYING);
    w.advance(31_000);
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["finish"]["step"].as_str(), it["state"].as_str()), (Some("after_failed"), Some("finishing")), "{it}");
    assert!(it["finish"]["question"].as_str().unwrap_or("").contains("\"Deploy\""), "says which step: {it}");
}

#[test]
fn on_a_desk_that_lands_on_another_machine_the_steps_wait_and_run_there_on_install_now() {
    let w = World::new();
    let ((dir, _, there, project, id, h), _ssh) = routed_there_with(&w, |w, project, dir| {
        let there = dir.join("there");
        w.hub().desk_lands_set(project, &json!({ "machine": "box", "machine_folder": there.to_string_lossy() })).unwrap();
        w.hub().desk_lands_set(project, &json!({ "lands_on": "box" })).unwrap();
        w.hub().desk_lands_set(project, &json!({ "after": "command", "after_steps": ["[Install] echo in >> installed-there"], "after_when": "queue" })).unwrap();
    });
    let branch = format!("desk/{id}");
    git(&there, &["checkout", "-q", "-b", &branch, "main"]);
    std::fs::write(there.join("fix.txt"), "fixed\n").unwrap();
    git(&there, &["add", "-f", "fix.txt"]);
    git(&there, &["commit", "-q", "-m", "work"]);
    let sha = git(&there, &["rev-parse", &branch]).trim().to_string();
    ends(&w, &h, &format!("Fixed.\nDONE: #{id} | branch: {branch} | commit: {sha}"));
    w.advance(1000);
    assert_eq!(git(&there, &["log", "-1", "--format=%s", "main"]).trim(), format!("Header jumps (#{id})"), "landed there");
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["finish"]["step"].as_str(), it["finish"]["steps_wait"].as_bool()), (Some("finishing"), Some("queued"), Some(true)), "waiting to install: {it}");
    assert!(!there.join("installed-there").exists(), "nothing ran as it landed");
    w.hub().desk_lead_install(&project).unwrap();
    w.settle();
    w.advance(1000);
    assert_eq!(std::fs::read_to_string(there.join("installed-there")).unwrap_or_default(), "in\n", "run once, in the folder on the machine");
    assert!(!dir.join("installed-there").exists(), "not here");
    assert_eq!(item(&w, &project, "Header jumps")["state"].as_str(), Some("to_check"));
}

#[test]
fn the_lead_sets_it_with_a_lands_line_saved_at_once() {
    let w = World::new();
    crate::logs::repos::known_now(&w.home().to_string_lossy());
    let (_h, project) = super::desk::holder(&w);
    w.hub().desk_lands_set(&project, &json!({ "where": "shared", "how": "owner", "after": "command", "after_steps": ["[Deploy] make deploy"] })).unwrap();
    let l = super::desk::new_lead(&w, &project);
    let now = |w: &World| super::desk::desk(w, &project)["lands"]["set"]["after_when"].clone();
    assert_eq!(now(&w), "each");
    ends(&w, &l, "Sure.\nLANDS: after when -> queue | why: the user wants to install by hand");
    // The lead decides it (#1747): saved at once, no Yes / No card, with Undo.
    assert!(w.snapshot().cards_of(&l).into_iter().all(|c| c["tool_input"]["desk_lands"].is_null()), "not asked");
    assert_eq!(now(&w), "queue");
    let said = super::desk::sent_to(&w, &l).into_iter().rev().find(|t| t.starts_with("Done: ")).expect("the lead told it's done");
    let id = said.split("(change ").nth(1).and_then(|r| r.split(')').next()).unwrap().to_string();
    w.hub().desk_lands_undo(&project, &id).unwrap();
    assert_eq!(now(&w), "each", "undone");
}

#[test]
fn a_desks_own_install_wait_sets_when_its_batch_runs_and_a_later_save_keeps_it() {
    // #1550: Install after is the Desk's, in How work lands: here 15 minutes, saved as the window saves it, then a save
    // without it (the lead's LANDS:, an older window) keeps it.
    let w = World::new();
    let checker = Arc::new(Checker::default());
    w.hub().desk_set_installer(checker.clone());
    let ran = w.home().join("installed").to_string_lossy().to_string();
    let steps = json!([format!("[Install] echo in >> {ran}")]);
    let (_, project, id, h) = routed_with(&w, |w, h, _| set(w, h, json!({ "after": "command", "after_steps": steps, "after_when": "queue", "install_wait": 15 })), |_, _, _| {});
    w.hub().desk_lands_set(&project, &json!({ "after": "command", "after_steps": steps, "after_when": "queue", "chosen": ["after_when"] })).unwrap();
    let shown = super::desk::desk(&w, &project)["lands"].clone();
    assert_eq!((shown["set"]["install_wait"].as_u64(), shown["install_wait"].clone()), (Some(15), json!({ "min": 0, "max": 120 })), "Settings shows the Desk's wait: {shown}");
    done_here(&w, &project, &id, &h);
    let at = item(&w, &project, "Header jumps")["finish"]["at"].as_u64().unwrap();
    assert_eq!(w.snapshot().0["desk"]["steps_due"][&project].as_u64(), Some(at + 15 * 60_000), "due 15 minutes after it waited");
    w.advance(10 * 60_000);
    tick(&w);
    assert!(!Path::new(&ran).exists(), "not before its 15 minutes");
    w.advance(6 * 60_000);
    tick(&w);
    w.settle();
    w.advance(1000);
    assert_eq!(std::fs::read_to_string(&ran).unwrap_or_default(), "in\n", "run by itself once its wait was up");
    assert!(w.hub().desk_lands_set(&project, &json!({ "install_wait": 121, "chosen": [] })).is_err(), "two hours at most");
}
