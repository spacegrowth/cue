//! Where a Desk's work lands (#1020, desk/hub/landing/lands_on.rs): Lands on in How work lands, this Mac by default
//! for a Desk made here and the machine for a Desk made for a folder there; main sent straight to the machine a session
//! starts on; and a Desk that lands on another machine ("box", whose git runs in place) landing its items there.

use super::desk_commit::{ends, item};
use super::desk_remote::{routed_there, routed_there_with};
use super::team::git;
use crate::testing::World;
use std::path::Path;

/// The holder's work on its branch in the clone there, made from `from`.
fn works_on(there: &Path, id: &str, from: &str, file: &str, text: &str) {
    let branch = format!("desk/{id}");
    if git(there, &["branch", "--list", &branch]).trim().is_empty() {
        git(there, &["branch", "-q", &branch, from]);
    }
    git(there, &["checkout", "-q", &branch]);
    std::fs::write(there.join(file), text).unwrap();
    git(there, &["add", "-f", file]);
    git(there, &["commit", "-q", "-m", "work"]);
}

fn done_on(there: &Path, id: &str) -> String {
    let sha = git(there, &["rev-parse", &format!("desk/{id}")]).trim().to_string();
    format!("Fixed.\nDONE: #{id} | branch: desk/{id} | commit: {sha}")
}

#[test]
fn lands_on_is_this_mac_by_default_and_can_be_set_to_a_machine_the_desk_has_a_folder_on() {
    let w = World::new();
    let ((dir, _, there, project, _, _), _ssh) = routed_there(&w);
    let d = super::desk::desk(&w, &project);
    assert_eq!((d["machines"]["lands_on"].as_str(), d["machines"]["lands_on_default"].as_str(), d["machines"]["lands_on_set"].as_bool()), (Some(""), Some(""), Some(false)), "{}", d["machines"]);
    // A machine the Desk has no folder on is refused.
    assert!(w.hub().desk_lands_set(&project, &serde_json::json!({ "lands_on": "box" })).is_err());
    w.hub().desk_lands_set(&project, &serde_json::json!({ "machine": "box", "machine_folder": there.to_string_lossy() })).unwrap();
    w.hub().desk_lands_set(&project, &serde_json::json!({ "lands_on": "box" })).unwrap();
    let d = super::desk::desk(&w, &project);
    assert_eq!((d["machines"]["lands_on"].as_str(), d["machines"]["lands_on_set"].as_bool()), (Some("box"), Some(true)), "{}", d["machines"]);
    assert!(d["machines"]["lands_on_label"].as_str().is_some_and(|l| !l.is_empty()));
    // Where it lands: box's folder and the branch it's on there.
    let p = w.hub().landing_place(&project).unwrap();
    assert_eq!((p.machine.as_str(), p.folder.as_str(), p.onto.as_str()), ("box", there.to_string_lossy().as_ref(), "main"));
    // Back to this Mac.
    w.hub().desk_lands_set(&project, &serde_json::json!({ "lands_on": "" })).unwrap();
    assert_eq!(w.hub().landing_place(&project).unwrap().machine, "");
    let _ = dir;
}

#[test]
fn a_desk_made_for_a_folder_on_a_machine_lands_there_by_default_and_its_folder_is_never_looked_at_here() {
    let w = World::new();
    let (_, _ssh) = routed_there(&w);
    let space = crate::desk::model::DeskSpace { id: "desk-there".into(), name: "There".into(), project: "app".into(), folder: "/srv/app".into(), machine_folders: Default::default(), machine: "box".into(), ..Default::default() };
    w.hub().desk_put_space(space).unwrap();
    let on = w.hub().read(|st| (crate::desk::hub::landing::lands_on::lands_on(st, "desk-there"), crate::desk::hub::core::view::desk_folder(st, "desk-there")));
    assert_eq!(on, ("box".to_string(), String::new()), "lands on box; no folder here");
    assert_eq!(w.hub().desk_folder("desk-there"), None);
    let d = super::desk::desk(&w, "desk-there");
    assert_eq!((d["machines"]["lands_on"].as_str(), d["machines"]["lands_on_default"].as_str()), (Some("box"), Some("box")), "{}", d["machines"]);
}

#[test]
fn a_desk_that_lands_on_a_machine_lands_its_item_there_and_main_here_stays() {
    let w = World::new();
    let ((dir, bare, there, project, id, h), _ssh) = routed_there_with(&w, |w, project, dir| {
        let there = dir.join("there");
        w.hub().desk_lands_set(project, &serde_json::json!({ "machine": "box", "machine_folder": there.to_string_lossy() })).unwrap();
        w.hub().desk_lands_set(project, &serde_json::json!({ "lands_on": "box" })).unwrap();
    });
    let here = git(&dir, &["rev-parse", "main"]).trim().to_string();
    let before = git(&there, &["rev-parse", "main"]).trim().to_string();
    // On the landing machine it starts from main there.
    let told: Vec<String> = w.hosted.sent().into_iter().filter(|(s, t)| *s == h && t.contains(&format!("Desk item #{id}"))).map(|(_, t)| t).collect();
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains(&format!("desk/{id} from main")), "{}", told[0]);
    works_on(&there, &id, "main", "fix.txt", "fixed\n");
    ends(&w, &h, &done_on(&there, &id));
    w.advance(1000);
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"].as_str(), Some("to_check"), "landed there: {it}");
    assert_eq!(git(&there, &["log", "-1", "--format=%s", "main"]).trim(), format!("Header jumps (#{id})"), "one commit on main there");
    assert_eq!(git(&there, &["rev-parse", "main~1"]).trim(), before);
    assert_eq!(git(&there, &["show", "--name-only", "--format=", "main"]).trim(), "fix.txt");
    assert_eq!(git(&dir, &["rev-parse", "main"]).trim(), here, "main here untouched");
    assert!(git(&bare, &["branch", "--list", &format!("desk/{id}")]).trim().is_empty(), "nothing pushed to the shared remote");
}

#[test]
fn a_desk_that_lands_on_a_machine_runs_its_check_and_after_steps_there_and_a_failed_check_goes_back() {
    let w = World::new();
    let ((_, _, there, project, id, h), _ssh) = routed_there_with(&w, |w, project, dir| {
        let there = dir.join("there");
        w.hub().desk_lands_set(project, &serde_json::json!({ "machine": "box", "machine_folder": there.to_string_lossy() })).unwrap();
        w.hub().desk_lands_set(project, &serde_json::json!({ "lands_on": "box" })).unwrap();
        w.hub().desk_lands_set(project, &serde_json::json!({ "check": "command", "check_steps": ["test -f ok.txt"], "after": "command", "after_steps": ["touch landed-here"] })).unwrap();
    });
    let before = git(&there, &["rev-parse", "main"]).trim().to_string();
    works_on(&there, &id, "main", "fix.txt", "fixed\n");
    ends(&w, &h, &done_on(&there, &id));
    w.advance(1000);
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"].as_str(), Some("working"), "its check failed there: back to its holder: {it}");
    assert_eq!(git(&there, &["rev-parse", "main"]).trim(), before, "nothing landed");
    let back = w.hosted.sent().into_iter().filter(|(s, t)| *s == h && t.contains("check failed")).count();
    assert_eq!(back, 1, "told why");
    works_on(&there, &id, "main", "ok.txt", "ok\n");
    ends(&w, &h, &done_on(&there, &id));
    w.advance(1000);
    assert_eq!(item(&w, &project, "Header jumps")["state"].as_str(), Some("to_check"));
    assert_eq!(git(&there, &["log", "-1", "--format=%s", "main"]).trim(), format!("Header jumps (#{id})"));
    assert!(there.join("landed-here").exists(), "its after step ran in the folder there");
}

#[test]
fn this_mac_gets_the_landing_machines_main_straight_from_it() {
    let w = World::new();
    let ((dir, bare, there, project, _, _), _ssh) = routed_there_with(&w, |w, project, dir| {
        let there = dir.join("there");
        w.hub().desk_lands_set(project, &serde_json::json!({ "machine": "box", "machine_folder": there.to_string_lossy() })).unwrap();
        w.hub().desk_lands_set(project, &serde_json::json!({ "lands_on": "box" })).unwrap();
    });
    // Main moves on there, never pushed anywhere.
    git(&there, &["checkout", "-q", "main"]);
    std::fs::write(there.join("new.txt"), "n\n").unwrap();
    git(&there, &["add", "-f", "new.txt"]);
    git(&there, &["commit", "-q", "-m", "landed there"]);
    let main = git(&there, &["rev-parse", "main"]).trim().to_string();
    let r = w.hub().desk_sync_to(&project, "", &dir.to_string_lossy()).unwrap();
    assert_eq!(r.as_deref(), Some("refs/cue/landed/main"));
    assert_eq!(git(&dir, &["rev-parse", "refs/cue/landed/main"]).trim(), main);
    assert_eq!(git(&dir, &["rev-parse", "main"]).trim(), main, "main here moved up: nothing was changed here");
    assert_ne!(git(&bare, &["rev-parse", "main"]).trim(), main, "the shared remote never saw it");
}

#[test]
fn two_starts_and_a_landing_at_once_queue_up_and_none_fails() {
    let w = World::new();
    let ((dir, _, there, project, id, h), _ssh) = routed_there_with(&w, |w, project, dir| {
        let there = dir.join("there");
        w.hub().desk_lands_set(project, &serde_json::json!({ "machine": "box", "machine_folder": there.to_string_lossy() })).unwrap();
        w.hub().desk_lands_set(project, &serde_json::json!({ "lands_on": "box" })).unwrap();
    });
    works_on(&there, &id, "main", "fix.txt", "fixed\n");
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    // Two sessions starting here at once, each bringing this Mac up to box's main, again and again while main there
    // moves and an item lands there: every one goes through the one copy their refs pass through.
    let starts: Vec<_> = (0..2)
        .map(|_| {
            let (hub, project, folder, stop) = (w.hub().clone(), project.clone(), dir.to_string_lossy().to_string(), stop.clone());
            std::thread::spawn(move || {
                let mut failed = Vec::new();
                let mut n = 0;
                while !stop.load(std::sync::atomic::Ordering::SeqCst) || n < 3 {
                    if let Err(e) = hub.desk_sync_to(&project, "", &folder) {
                        failed.push(e);
                    }
                    n += 1;
                }
                failed
            })
        })
        .collect();
    // Main moves on box meanwhile (other items landed there), its folder there left on the item's branch.
    for n in 0..6 {
        let tip = git(&there, &["rev-parse", "main"]).trim().to_string();
        let tree = git(&there, &["rev-parse", "main^{tree}"]).trim().to_string();
        let c = git(&there, &["commit-tree", &tree, "-p", &tip, "-m", &format!("landed {n}")]).trim().to_string();
        git(&there, &["update-ref", "refs/heads/main", &c, &tip]);
    }
    git(&there, &["checkout", "-q", &format!("desk/{id}")]);
    git(&there, &["merge", "-q", "--no-edit", "main"]);
    // And the item lands there while they run.
    ends(&w, &h, &done_on(&there, &id));
    w.advance(1000);
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    let failed: Vec<String> = starts.into_iter().flat_map(|t| t.join().unwrap()).collect();
    assert!(failed.is_empty(), "every start brought this Mac up to main: {failed:?}");
    assert_eq!(item(&w, &project, "Header jumps")["state"].as_str(), Some("to_check"), "and the item landed");
    let main = git(&there, &["rev-parse", "main"]).trim().to_string();
    assert_eq!(git(&there, &["log", "-1", "--format=%s", "main"]).trim(), format!("Header jumps (#{id})"));
    w.hub().desk_sync_to(&project, "", &dir.to_string_lossy()).unwrap();
    assert_eq!(git(&dir, &["rev-parse", "refs/cue/landed/main"]).trim(), main, "this Mac has box's latest main");
}
