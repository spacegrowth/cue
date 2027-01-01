//! Your own check with items in the shared folder (#2114, desk/hub/landing/shared_check.rs): before anything is
//! committed, the check runs on just the item's changes on top of main, never on other sessions' unfinished edits in
//! the folder. Failed, the folder and every edit in it stay exactly as they were and the item goes back to its session
//! with the reason; passed, it lands as before. The same on a way of its own, and after a restart midway.

use super::desk_commit::{commits, ends, item, routed_with, tick};
use super::desk_lands::set;
use super::team::{git, says, writes};
use crate::testing::World;
use serde_json::{json, Value};

/// An item in the shared folder whose Desk is set as `lands`: its crew wrote a.txt ("fixer wrote this"), another
/// session's unfinished b.txt sits in the folder beside it, and its holder said DONE: (repo, project, id, holder).
fn done_shared(w: &World, lands: Value) -> (std::path::PathBuf, String, String, String) {
    let (dir, project, id, h) = routed_with(w, |w, h, _| set(w, h, lands.clone()), |w, h, dir| {
        says(w, h, writes("toolu_A", "agentA", "fixer", &[dir.join("a.txt").to_string_lossy().to_string()]));
    });
    std::fs::write(dir.join("b.txt"), "someone else's half-done edit\n").unwrap();
    ends(w, &h, &format!("Fixed.\nDONE: #{id}"));
    (dir, project, id, h)
}

/// The folder as it stands: each file's content and git's word for it.
fn folder(dir: &std::path::Path) -> (String, String, String) {
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap_or_default();
    (read("a.txt"), read("b.txt"), git(dir, &["status", "--porcelain"]))
}

/// A check its work fails: nothing committed, the folder as it was, and the item back with its session, told why.
#[test]
fn a_failing_check_in_the_shared_folder_commits_nothing_and_sends_the_item_back() {
    let w = World::new();
    let (dir, project, _, h) = done_shared(&w, json!({ "where": "shared", "check": "command", "check_steps": ["[Says tidy] grep -q tidy a.txt"] }));
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "working", "back with its session: {it}");
    assert_eq!(commits(&dir), "1", "nothing reached main");
    let (a, b, status) = folder(&dir);
    assert_eq!((a.as_str(), b.as_str()), ("fixer wrote this\n", "someone else's half-done edit\n"), "every edit stays");
    assert!(status.contains("?? a.txt") && status.contains("?? b.txt"), "nothing staged or committed: {status}");
    assert_eq!(git(&dir, &["diff", "--cached", "--name-only"]).trim(), "", "nothing left staged");
    let told = super::desk_spec_copies::sent_to(&w, &h).last().cloned().unwrap_or_default();
    assert!(told.contains("Its check failed at \"Says tidy\""), "the reason is said: {told}");
}

/// A check its work passes lands as before, run on the item's changes alone: another session's b.txt in the folder
/// was not in what it checked, and stays there uncommitted.
#[test]
fn a_passing_check_in_the_shared_folder_runs_on_the_items_changes_alone_and_lands() {
    let w = World::new();
    let (dir, project, _, _) = done_shared(&w, json!({ "where": "shared", "check": "command", "check_steps": ["[Only mine] grep -q fixer a.txt && test ! -e b.txt"] }));
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "to_check", "{it}");
    assert_eq!(git(&dir, &["show", "--name-only", "--format=%s", "HEAD"]).trim(), "Header jumps\n\na.txt");
    assert!(git(&dir, &["status", "--porcelain"]).contains("?? b.txt"), "b.txt stays, uncommitted");
    let ran = it["finish"]["ran"].as_array().cloned().unwrap_or_default();
    assert!(ran.iter().any(|r| r["step"] == "check" && r["name"] == "Only mine" && r["ok"] == true), "its pass kept: {it}");
}

/// The check of the way the item lands by, not the Desk's own (none here).
#[test]
fn an_item_on_a_way_of_its_own_is_checked_by_that_ways_check() {
    let w = World::new();
    let strict = json!({ "name": "Strict", "when": "", "check": "command", "check_steps": ["[Strict] grep -q tidy a.txt"], "after_steps": [] });
    let (dir, project, _, h) = done_shared(&w, json!({ "where": "shared", "ways": [strict], "way_default": "Strict" }));
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "working", "{it}");
    assert_eq!(commits(&dir), "1");
    let told = super::desk_spec_copies::sent_to(&w, &h).last().cloned().unwrap_or_default();
    assert!(told.contains("Its check failed at \"Strict\""), "{told}");
}

/// Cue quit while its check ran: on the next start its tick runs the check again, and nothing lands unchecked.
#[test]
fn a_check_cut_short_by_a_restart_runs_again_before_anything_lands() {
    let w = World::new();
    let ok = w.home().join("check-may-pass").to_string_lossy().to_string();
    let (dir, project, id, _) = done_shared(&w, json!({ "where": "shared", "check": "command", "check_steps": [format!("[Gate] test -e {ok}")] }));
    assert_eq!(commits(&dir), "1");
    // As a restart leaves it: still finishing, at its check, nobody running it.
    w.hub().write(|st| {
        let i = st.desk.items.iter_mut().find(|i| i.id == id).unwrap();
        i.state = "finishing".into();
        let f = i.finish.get_or_insert_with(Default::default);
        (f.step, f.question, f.shared_check) = ("checking".into(), String::new(), true);
        st.desk.run.finish_claims.remove(&id);
    });
    std::fs::write(&ok, "").unwrap();
    tick(&w);
    w.settle();
    assert_eq!(item(&w, &project, "Header jumps")["state"], "to_check", "{}", item(&w, &project, "Header jumps"));
    assert_eq!(git(&dir, &["show", "--name-only", "--format=%s", "HEAD"]).trim(), "Header jumps\n\na.txt");
}
