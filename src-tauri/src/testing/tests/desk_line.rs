//! A Desk that sends finished work to a branch of its own, "ship" here (#1746, desk/hub/landing/line_folder.rs): each
//! item lands there and what runs after landing runs on that branch, by itself, as it does on main for any other Desk:
//! its steps in a folder on that branch (the project's folder stays on main, untouched), Cue built from that branch's
//! tip, a full run on it and a breaking change taken back off it. On this Mac, and on a Desk that lands on another
//! machine ("box", whose git runs in place).

use super::desk_commit::{ends, item, routed_with, tick};
use super::desk_finish::{installs_right_away, Fake};
use super::desk_full_run::{failed, in_cue_passed, looks};
use super::desk_install_passed::ByGit;
use super::desk_lands::set;
use super::desk_remote::routed_there_with;
use super::desk_spec_copies::{copy_of, lead_of, subject};
use super::team::git;
use crate::desk::hub::landing::full_run_kit::Culprit;
use crate::desk::hub::landing::take_back::back_message;
use crate::testing::World;
use serde_json::json;
use std::path::Path;
use std::sync::Arc;

/// Desk `project`'s branch for finished work set to `line`, as the settings screen saves it.
fn lands_on_branch(project: &str, line: &str) {
    crate::config::update("project.lands", |c| {
        let mut map = c.pointer("/project/lands").cloned().filter(serde_json::Value::is_object).unwrap_or_else(|| json!({}));
        map[project]["onto"] = json!(line);
        Some(map)
    })
    .unwrap();
}

fn run_ticks(w: &World) {
    for _ in 0..5 {
        w.advance(2000);
        tick(w);
    }
}

fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_default()
}

#[test]
fn an_item_landed_on_the_desks_branch_runs_its_steps_on_that_branch_by_itself_and_main_stays() {
    let w = World::new();
    let after = w.home().join("after");
    // Its step reads the item's own file: it's there only in a folder on ship.
    let step = format!("[Install] cat a.txt >> {}", after.display());
    let (dir, project, id, h) = routed_with(
        &w,
        |w, h, dir| {
            git(dir, &["branch", "ship"]);
            set(w, h, json!({ "where": "copy", "how": "squash", "onto": "ship", "after": "command", "after_steps": [step.clone()], "after_when": "each" }));
        },
        |_, _, _| {},
    );
    let main = git(&dir, &["rev-parse", "main"]);
    std::fs::write(copy_of(&w, &project, "Header jumps").join("a.txt"), "its work\n").unwrap();
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    run_ticks(&w);
    let it = item(&w, &project, "Header jumps");
    assert_eq!(subject(&dir, "ship"), format!("Header jumps (#{id})"), "landed on ship: {it}");
    assert_eq!(read(&after), "its work\n", "its step ran by itself, on ship: {it}");
    assert_eq!(it["state"], "to_check", "{it}");
    assert_eq!(it["finish"]["line"], "ship", "{it}");
    assert_eq!(git(&dir, &["rev-parse", "main"]), main, "main untouched");
    assert_eq!(git(&dir, &["branch", "--show-current"]).trim(), "main", "the project's folder stays on main");
    assert!(!dir.join("a.txt").exists(), "nothing of it in the project's folder");
    // The lead's CLOSE finds it landed on ship and closes it.
    let d = lead_of(&w, &project);
    ends(&w, &d, &format!("CLOSE: #{id} | why: it's on ship"));
    w.advance(1000);
    w.settle();
    assert_eq!(item(&w, &project, "Header jumps")["state"], "done", "{}", item(&w, &project, "Header jumps"));
    assert_eq!(read(&after), "its work\n", "its step ran once");
}

#[test]
fn a_step_that_fails_on_the_desks_branch_stops_there_and_run_again_runs_it_on_that_branch() {
    let w = World::new();
    let flag = w.home().join("ok");
    let after = w.home().join("after");
    let step = format!("[Install] test -f {} && cat a.txt >> {}", flag.display(), after.display());
    let (dir, project, id, h) = routed_with(
        &w,
        |w, h, dir| {
            git(dir, &["branch", "ship"]);
            set(w, h, json!({ "where": "copy", "how": "squash", "onto": "ship", "after": "command", "after_steps": [step.clone()], "after_when": "each" }));
        },
        |_, _, _| {},
    );
    std::fs::write(copy_of(&w, &project, "Header jumps").join("a.txt"), "its work\n").unwrap();
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    run_ticks(&w);
    let it = item(&w, &project, "Header jumps");
    assert_eq!(subject(&dir, "ship"), format!("Header jumps (#{id})"), "{it}");
    assert_eq!((it["state"].as_str(), it["finish"]["step"].as_str()), (Some("finishing"), Some("after_failed")), "stopped on its step: {it}");
    std::fs::write(&flag, "").unwrap();
    w.hub().desk_rerun_landing(&id).unwrap_or_else(|e| panic!("Run again refused: {e}"));
    run_ticks(&w);
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_eq!(read(&after), "its work\n", "run again on ship: {it}");
    assert_eq!(it["state"], "to_check", "{it}");
}

#[test]
fn cues_own_desk_on_a_branch_installs_its_tip_right_away_and_takes_a_breaking_change_back_off_it() {
    let w = World::new();
    let (runner, dir, project, id, h, start) = in_cue_passed(&w);
    installs_right_away(&project);
    lands_on_branch(&project, "ship");
    let fake = Arc::new(Fake::default());
    fake.runs(&start);
    w.hub().desk_set_installer(Arc::new(ByGit(fake.clone())));
    std::fs::write(copy_of(&w, &project, "Header jumps").join("a.txt"), "x\n").unwrap();
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    run_ticks(&w);
    let header = git(&dir, &["rev-parse", "ship"]).trim().to_string();
    assert_eq!(subject(&dir, "ship"), format!("Header jumps (#{id})"), "{}", item(&w, &project, "Header jumps"));
    assert_eq!(git(&dir, &["rev-parse", "main"]).trim(), start, "main untouched");
    // Installed from ship's tip right away, its full run on ship's tip.
    w.advance(6 * 60_000);
    tick(&w);
    let built: Vec<String> = fake.started().into_iter().map(|(_, c, _)| c).collect();
    assert_eq!(built, vec![header.clone()], "built from ship: {}", item(&w, &project, "Header jumps"));
    fake.goes("installed", "");
    fake.runs(&header);
    tick(&w);
    looks(&w);
    let asks = runner.asks();
    assert!(asks.iter().any(|a| a.at == header), "a full run of ship's tip: {asks:?}");
    // It fails on the item's change: taken back off ship, main and the folder untouched.
    runner.ends_with(failed(Some(Culprit { commit: header.clone(), subject: format!("Header jumps (#{id})") }), None));
    looks(&w);
    assert_eq!(subject(&dir, "ship"), back_message(&format!("Header jumps (#{id})")), "taken back off ship");
    assert_eq!(git(&dir, &["rev-parse", "main"]).trim(), start, "main untouched");
    assert_eq!(git(&dir, &["branch", "--show-current"]).trim(), "main");
    assert_eq!(item(&w, &project, "Header jumps")["state"], "working", "open again with its holder");
}

#[test]
fn a_desk_that_lands_on_another_machine_lands_on_its_branch_there_and_runs_its_steps_on_it() {
    let w = World::new();
    let ((dir, _, there, project, id, h), _ssh) = routed_there_with(&w, |w, project, dir| {
        let there = dir.join("there");
        w.hub().desk_lands_set(project, &json!({ "machine": "box", "machine_folder": there.to_string_lossy() })).unwrap();
        w.hub().desk_lands_set(project, &json!({ "lands_on": "box" })).unwrap();
        w.hub().desk_lands_set(project, &json!({ "after": "command", "after_steps": ["[Install] cat fix.txt >> landed-on-ship"] })).unwrap();
        lands_on_branch(project, "ship");
    });
    let here = git(&dir, &["rev-parse", "main"]).trim().to_string();
    let main_there = git(&there, &["rev-parse", "main"]).trim().to_string();
    assert!(!git(&there, &["branch", "--list", "ship"]).trim().is_empty(), "ship made there from main");
    let told: Vec<String> = w.hosted.sent().into_iter().filter(|(s, t)| *s == h && t.contains(&format!("Desk item #{id}"))).map(|(_, t)| t).collect();
    assert!(told.iter().any(|t| t.contains(&format!("desk/{id} from ship"))), "starts from ship: {told:?}");
    let branch = format!("desk/{id}");
    git(&there, &["branch", "-q", &branch, "ship"]);
    git(&there, &["checkout", "-q", &branch]);
    std::fs::write(there.join("fix.txt"), "fixed\n").unwrap();
    git(&there, &["add", "-f", "fix.txt"]);
    git(&there, &["commit", "-q", "-m", "work"]);
    git(&there, &["checkout", "-q", "main"]);
    let sha = git(&there, &["rev-parse", &branch]).trim().to_string();
    ends(&w, &h, &format!("Fixed.\nDONE: #{id} | branch: {branch} | commit: {sha}"));
    w.advance(1000);
    run_ticks(&w);
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_eq!(git(&there, &["log", "-1", "--format=%s", "ship"]).trim(), format!("Header jumps (#{id})"), "one commit on ship there: {it}");
    assert_eq!(git(&there, &["rev-parse", "main"]).trim(), main_there, "main there untouched");
    assert_eq!(git(&dir, &["rev-parse", "main"]).trim(), here, "main here untouched");
    let common = git(&there, &["rev-parse", "--git-common-dir"]).trim().to_string();
    let common = if Path::new(&common).is_absolute() { std::path::PathBuf::from(common) } else { there.join(common) };
    assert_eq!(read(&common.join("cue-line-ship/landed-on-ship")), "fixed\n", "its step ran there, on ship: {it}");
    assert!(!there.join("landed-on-ship").exists(), "not in the folder there, on main");
    assert_eq!(it["state"], "to_check", "{it}");
}
