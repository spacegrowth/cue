//! A change its session commits after its item landed goes into the project too (#2103, desk/hub/landing/late.rs).
//! #1890 landed and waited for its install when its session committed one more fix and said DONE naming it: the name
//! was kept, the commit never fetched, and the item came to check without it.

use super::desk_commit::{ends, item, tick};
use super::desk_finish::{as_this_cue, sent_to, Fake};
use super::desk_commit::routed_with;
use super::desk_remote::{done_there, routed_there, routed_there_with, works_there};
use super::team::git;
use crate::testing::World;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;

type There = ((PathBuf, PathBuf, PathBuf, String, String, String), crate::testing::FakeSsh);

fn head(dir: &Path) -> String {
    git(dir, &["rev-parse", "HEAD"]).trim().to_string()
}

fn at(it: &Value) -> (&str, &str) {
    (it["state"].as_str().unwrap_or(""), it["finish"]["step"].as_str().unwrap_or(""))
}

fn count(dir: &Path) -> usize {
    git(dir, &["rev-list", "--count", "HEAD"]).trim().parse().unwrap()
}

/// An item of this Cue's own source worked on "box", landed and waiting for its install, a.txt in it.
fn waits_for_its_install(w: &World) -> (Arc<Fake>, There) {
    let fake = Arc::new(Fake::default());
    w.hub().desk_set_installer(fake.clone());
    let there = routed_there_with(w, |_, _, dir| as_this_cue(dir));
    let (_, _, clone, project, id, h) = &there.0;
    works_there(clone, id, "a.txt", "one\n", "first go");
    ends(w, h, &done_there(clone, id));
    let it = item(w, project, "Header jumps");
    assert_eq!(at(&it), ("finishing", "queued"), "{it}");
    (fake, there)
}

/// Its install under way, at `step`.
fn installs(w: &World, fake: &Fake, project: &str) {
    for _ in 0..40 {
        if at(&item(w, project, "Header jumps")).1 == "building" {
            return;
        }
        tick(w);
    }
    panic!("no install began: {} {:?}", item(w, project, "Header jumps"), fake.started());
}

#[test]
fn a_commit_named_while_its_item_waits_for_its_install_lands_before_its_ready() {
    let w = World::new();
    let (fake, ((dir, _, there, project, id, h), _ssh)) = waits_for_its_install(&w);
    let first = head(&dir);
    // The same lines as what landed: a real last fix, not only a new file.
    works_there(&there, &id, "a.txt", "two\n", "the fix");
    ends(&w, &h, &done_there(&there, &id));
    fake.runs(&first);
    tick(&w);
    assert_eq!(git(&dir, &["show", "HEAD:a.txt"]).trim(), "two", "the last commit is in: {}", item(&w, &project, "Header jumps"));
    assert_eq!(git(&dir, &["rev-parse", "HEAD~1"]).trim(), first, "one commit more");
    let it = item(&w, &project, "Header jumps");
    assert_eq!(at(&it), ("finishing", "queued"), "not ready till the app has it: {it}");
    fake.runs(&head(&dir));
    tick(&w);
    assert_eq!(item(&w, &project, "Header jumps")["state"], "to_check");
    assert_eq!(count(&dir), 3, "landed once");
}

#[test]
fn a_commit_named_while_its_item_is_being_installed_lands_once_that_install_is_over() {
    let w = World::new();
    let (fake, ((dir, _, there, project, id, h), _ssh)) = waits_for_its_install(&w);
    let first = head(&dir);
    installs(&w, &fake, &project);
    works_there(&there, &id, "a.txt", "two\n", "the fix");
    ends(&w, &h, &done_there(&there, &id));
    assert_eq!((at(&item(&w, &project, "Header jumps")).1, head(&dir)), ("building", first.clone()), "the install goes on");
    fake.goes("installed", "");
    fake.runs(&first);
    tick(&w);
    let it = item(&w, &project, "Header jumps");
    assert_eq!((git(&dir, &["show", "HEAD:a.txt"]).trim(), it["state"].as_str()), ("two", Some("finishing")), "{it}");
    fake.runs(&head(&dir));
    tick(&w);
    assert_eq!((item(&w, &project, "Header jumps")["state"].as_str(), count(&dir)), (Some("to_check"), 3));
}

/// An item worked on "box", landed (a.txt: "one") and to check.
fn to_check_there(w: &World) -> There {
    let there = routed_there(w);
    let (_, _, clone, project, id, h) = &there.0;
    works_there(clone, id, "a.txt", "one\n", "first go");
    ends(w, h, &format!("{}\nCHECK: #{id} | Where: the header | Do: scroll | Expect: it stays", done_there(clone, id)));
    let it = item(w, project, "Header jumps");
    assert_eq!(it["state"], "to_check", "{it}");
    there
}

/// What the Desk's lead was told of a late change.
fn lead_told(w: &World, project: &str) -> Vec<String> {
    let lead = w.hub().desk_lead_sid(project).unwrap();
    sent_to(w, &lead).into_iter().filter(|t| t.contains("said DONE on it again")).collect()
}

fn off(it: &Value) -> &str {
    it["late"]["off"].as_str().unwrap_or("")
}

#[test]
fn a_commit_named_on_an_item_to_check_lands_once_and_what_to_check_stays() {
    let w = World::new();
    let ((dir, _, there, project, id, h), _ssh) = to_check_there(&w);
    let first = head(&dir);
    works_there(&there, &id, "a.txt", "two\n", "the fix");
    let done = done_there(&there, &id);
    ends(&w, &h, &done);
    let it = item(&w, &project, "Header jumps");
    assert_eq!((git(&dir, &["show", "HEAD:a.txt"]).trim(), it["state"].as_str()), ("two", Some("to_check")), "{it}");
    assert_eq!((git(&dir, &["rev-parse", "HEAD~1"]).trim(), git(&dir, &["log", "-1", "--format=%s"]).trim()), (first.as_str(), format!("Header jumps (#{id})").as_str()));
    assert_eq!(it["check"]["do"], "scroll", "what to check is kept: {it}");
    // The same DONE again, then on the tick: nothing starts.
    let (now, rounds) = (head(&dir), it["checks"].as_array().map(Vec::len));
    w.advance(1000);
    ends(&w, &h, &done);
    tick(&w);
    let it = item(&w, &project, "Header jumps");
    assert_eq!((head(&dir), it["state"].as_str(), it["checks"].as_array().map(Vec::len)), (now, Some("to_check"), rounds), "{it}");
    assert!(it["late"].is_null() && lead_told(&w, &project).is_empty(), "{it}");
}

#[test]
fn a_late_commit_main_already_has_by_its_content_starts_nothing() {
    let w = World::new();
    let ((dir, _, there, project, id, h), _ssh) = to_check_there(&w);
    // The same change put on main by someone else, as another commit.
    std::fs::write(dir.join("b.txt"), "b\n").unwrap();
    git(&dir, &["add", "-f", "b.txt"]);
    git(&dir, &["commit", "-q", "-m", "by hand"]);
    let main = head(&dir);
    works_there(&there, &id, "b.txt", "b\n", "the fix");
    let rounds = item(&w, &project, "Header jumps")["checks"].as_array().map(Vec::len);
    ends(&w, &h, &done_there(&there, &id));
    tick(&w);
    let it = item(&w, &project, "Header jumps");
    assert_eq!((head(&dir), it["state"].as_str(), it["checks"].as_array().map(Vec::len)), (main, Some("to_check"), rounds), "{it}");
    assert!(it["late"].is_null(), "{it}");
}

#[test]
fn a_commit_named_on_a_closed_item_is_told_to_the_lead_and_never_lands_by_itself() {
    let w = World::new();
    let ((dir, _, there, project, id, h), _ssh) = to_check_there(&w);
    let main = head(&dir);
    w.hub().desk_looks_right(&id).unwrap();
    works_there(&there, &id, "a.txt", "two\n", "the fix");
    let done = done_there(&there, &id);
    ends(&w, &h, &done);
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), head(&dir)), (Some("done"), main.clone()), "{it}");
    let told = lead_told(&w, &project);
    assert!(told.len() == 1 && told[0].contains(&head(&there)) && told[0].contains("reopen it"), "{told:?}");
    assert!(off(&it).contains("isn't in the project; the Desk lead was told"), "{it}");
    w.advance(1000);
    ends(&w, &h, &done);
    tick(&w);
    assert_eq!((lead_told(&w, &project).len(), head(&dir)), (1, main), "told once");
}

#[test]
fn a_named_commit_cue_cant_find_is_said_on_the_items_page() {
    let w = World::new();
    let ((dir, _, there, project, id, h), _ssh) = to_check_there(&w);
    let main = head(&dir);
    ends(&w, &h, &format!("One more.\nDONE: #{id} | branch: desk/{id} | commit: 1234567890abcdef1234567890abcdef12345678"));
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), head(&dir)), (Some("to_check"), main), "{it}");
    assert!(off(&it).starts_with("Its last change (commit 1234567890) isn't in the project: Cue can't find it on box"), "{it}");
    // Named right this time: it lands, and nothing more is said.
    works_there(&there, &id, "b.txt", "b\n", "the fix");
    w.advance(1000);
    ends(&w, &h, &done_there(&there, &id));
    let it = item(&w, &project, "Header jumps");
    assert_eq!((git(&dir, &["show", "HEAD:b.txt"]).trim(), it["state"].as_str(), off(&it)), ("b", Some("to_check"), ""), "{it}");
}

/// An item on this Mac landed from its own copy (a.txt: "one") and to check: (repo, project, id, holder).
fn to_check_here(w: &World) -> (PathBuf, String, String, String) {
    let (dir, project, id, h) = routed_with(w, |_, _, _| {}, |_, _, _| {});
    let copy = PathBuf::from(item(w, &project, "Header jumps")["tree"]["path"].as_str().unwrap());
    std::fs::write(copy.join("a.txt"), "one\n").unwrap();
    git(&copy, &["add", "-f", "a.txt"]);
    git(&copy, &["commit", "-q", "-m", "first go"]);
    ends(w, &h, &format!("Fixed.\nDONE: #{id}"));
    let it = item(w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), git(&dir, &["show", "HEAD:a.txt"]).trim()), (Some("to_check"), "one"), "{it}");
    (dir, project, id, h)
}

/// A worktree its session makes itself, with `text` in a.txt committed: its commit.
fn commits_beside(dir: &Path, id: &str, text: &str) -> String {
    let at = dir.join("beside");
    git(dir, &["worktree", "add", "-q", "-b", &format!("desk/{id}"), &at.to_string_lossy(), "main"]);
    std::fs::write(at.join("a.txt"), text).unwrap();
    git(&at, &["commit", "-q", "-a", "-m", "the fix"]);
    head(&at)
}

#[test]
fn a_commit_named_after_landing_on_this_mac_lands_too() {
    let w = World::new();
    let (dir, project, id, h) = to_check_here(&w);
    let first = head(&dir);
    let sha = commits_beside(&dir, &id, "two\n");
    ends(&w, &h, &format!("One more.\nDONE: #{id} | commit: {sha}"));
    tick(&w);
    let it = item(&w, &project, "Header jumps");
    assert_eq!((git(&dir, &["show", "HEAD:a.txt"]).trim(), it["state"].as_str()), ("two", Some("to_check")), "{it}");
    assert_eq!(git(&dir, &["rev-parse", "HEAD~1"]).trim(), first, "one commit");
    assert!(it["tree"].is_null() && it["late"].is_null() && !dir.join(format!(".claude/worktrees/last-{id}")).exists(), "{it}");
}

#[test]
fn a_change_named_on_a_closed_item_on_this_mac_is_the_leads_to_settle() {
    let w = World::new();
    let (dir, project, id, h) = to_check_here(&w);
    let main = head(&dir);
    w.hub().desk_looks_right(&id).unwrap();
    let sha = commits_beside(&dir, &id, "two\n");
    ends(&w, &h, &format!("One more.\nDONE: #{id}"));
    tick(&w);
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), head(&dir)), (Some("done"), main), "{it}");
    let told = lead_told(&w, &project);
    assert!(told.len() == 1 && told[0].contains(&sha), "{told:?}");
}

#[test]
fn what_its_session_went_on_with_in_its_copy_as_it_landed_lands_at_its_next_done() {
    let w = World::new();
    let (dir, project, id, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let copy = PathBuf::from(item(&w, &project, "Header jumps")["tree"]["path"].as_str().unwrap());
    std::fs::write(copy.join("a.txt"), "one\n").unwrap();
    git(&copy, &["add", "-f", "a.txt"]);
    git(&copy, &["commit", "-q", "-m", "first go"]);
    // Let go of as it landed, its session already past what landed (#1369): the copy is kept.
    let t = w.hub().read(|st| st.desk.item(&id).and_then(|i| i.tree.clone())).unwrap();
    let work = crate::desk::hub::landing::tree_files::snapshot(&t.path).unwrap();
    git(&dir, &["merge", "-q", "--squash", &t.branch]);
    git(&dir, &["commit", "-q", "-m", &format!("Header jumps (#{id})")]);
    let first = head(&dir);
    w.hub().write(|st| {
        let i = st.desk.item_mut(&id).unwrap();
        crate::desk::hub::turn::heard::begin_finishing(i, "x".into(), 1);
        i.finish.as_mut().unwrap().step = "line".into();
    });
    std::fs::write(copy.join("a.txt"), "two\n").unwrap();
    w.hub().finish_landed(&id, &crate::desk::ItemTree { landed_work: work, ..t }, &first);
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), head(&dir)), (Some("to_check"), first.clone()), "{it}");
    ends(&w, &h, &format!("One more line.\nDONE: #{id}"));
    tick(&w);
    let it = item(&w, &project, "Header jumps");
    assert_eq!((git(&dir, &["show", "HEAD:a.txt"]).trim(), it["state"].as_str()), ("two", Some("to_check")), "{it}");
    assert_eq!(git(&dir, &["rev-parse", "HEAD~1"]).trim(), first, "one commit");
    assert!(!w.hub().read(|st| st.desk.kept.iter().any(|k| k.id == id)), "nothing left kept");
}

#[test]
fn a_machine_that_doesnt_answer_is_said_on_the_page_and_its_commit_lands_once_it_does() {
    let w = World::new();
    let ((dir, _, there, project, id, h), ssh) = to_check_there(&w);
    let main = head(&dir);
    works_there(&there, &id, "a.txt", "two\n", "the fix");
    let done = done_there(&there, &id);
    ssh.host("box", "exit 255");
    ends(&w, &h, &done);
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), head(&dir)), (Some("to_check"), main), "{it}");
    assert!(off(&it).contains("isn't in the project: box isn't answering"), "{it}");
    ssh.host("box", crate::testing::RUNS_IT);
    w.advance(61_000);
    tick(&w);
    tick(&w);
    let it = item(&w, &project, "Header jumps");
    assert_eq!((git(&dir, &["show", "HEAD:a.txt"]).trim(), it["state"].as_str(), off(&it)), ("two", Some("to_check"), ""), "{it}");
}

#[test]
fn a_late_commit_goes_through_the_items_check_and_a_failed_one_goes_back_to_its_session() {
    let w = World::new();
    let ((dir, _, there, project, id, h), _ssh) = to_check_there(&w);
    let main = head(&dir);
    w.hub().set_setting("project.never", serde_json::json!({ project.clone(): ["sekrit"] })).unwrap();
    works_there(&there, &id, "b.txt", "the sekrit plan\n", "the fix");
    ends(&w, &h, &done_there(&there, &id));
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), head(&dir)), (Some("working"), main), "{it}");
    assert!(sent_to(&w, &h).iter().any(|t| t.contains("isn't done") && t.contains("sekrit")));
}

#[test]
fn a_late_change_runs_the_items_steps_after_landing_again() {
    let w = World::new();
    let ran = w.home().join("after-ran");
    let step = format!("[Deploy] echo one >> {}", ran.to_string_lossy());
    let (dir, project, id, h) = routed_with(&w, |w, h, _| super::desk_lands::set(w, h, serde_json::json!({ "after": "command", "after_steps": [step] })), |_, _, _| {});
    let copy = PathBuf::from(item(&w, &project, "Header jumps")["tree"]["path"].as_str().unwrap());
    std::fs::write(copy.join("a.txt"), "one\n").unwrap();
    git(&copy, &["add", "-f", "a.txt"]);
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    assert_eq!(std::fs::read_to_string(&ran).unwrap(), "one\n");
    let sha = commits_beside(&dir, &id, "two\n");
    ends(&w, &h, &format!("One more.\nDONE: #{id} | commit: {sha}"));
    let it = item(&w, &project, "Header jumps");
    assert_eq!((std::fs::read_to_string(&ran).unwrap().as_str(), it["state"].as_str()), ("one\none\n", Some("to_check")), "{it}");
}
