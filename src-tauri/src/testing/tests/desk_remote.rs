//! Desk items worked by sessions on another machine (#500, desk/hub/landing/remote_item.rs): the holder there is told to
//! work on a branch of its own (`desk/<id>`) from the shared remote's main line; at its DONE Cue word-checks the
//! branch there, pushes it from there, fetches it here and lands it on the main line like any item. Played with a
//! machine ("box") whose git runs in place, on a clone of the same remote.

use super::desk_commit::{ends, item};
use super::team::{git, lead};
use crate::hosted::HostedEvent;
use crate::testing::World;
use std::path::{Path, PathBuf};

/// The main checkout pushed to a bare remote, and the machine's clone of it.
pub(super) fn with_remote(dir: &Path) -> (PathBuf, PathBuf) {
    let bare = dir.join("shared.git");
    let there = dir.join("there");
    git(dir, &["init", "-q", "--bare", "-b", "main", &bare.to_string_lossy()]);
    git(dir, &["remote", "add", "origin", &bare.to_string_lossy()]);
    git(dir, &["push", "-q", "-u", "origin", "main"]);
    git(dir, &["clone", "-q", &bare.to_string_lossy(), &there.to_string_lossy()]);
    git(&there, &["config", "user.email", "t@example.com"]);
    git(&there, &["config", "user.name", "T"]);
    (bare, there)
}

/// An item routed to a session on "box", working in the machine's clone: (repo, bare remote, clone there, project,
/// id, holder), and the machine (kept for the test).
pub(super) fn routed_there(w: &World) -> ((PathBuf, PathBuf, PathBuf, String, String, String), crate::testing::FakeSsh) {
    routed_there_with(w, |_, _, _| {})
}

/// `routed_there`, `before` run (with the project and the main checkout) once its remote is there, before the item is
/// routed.
pub(super) fn routed_there_with(w: &World, before: impl Fn(&World, &str, &Path)) ->((PathBuf, PathBuf, PathBuf, String, String, String), crate::testing::FakeSsh) {
    let ssh = crate::testing::FakeSsh::new();
    ssh.host("box", crate::testing::RUNS_IT);
    crate::machines::add("box", "").unwrap();
    let dir = super::team::main_repo(w);
    let h = lead(w, "hello");
    ends(w, &h, "Hi.");
    let project = w.snapshot().session(&h)["project"].as_str().unwrap().to_string();
    w.hub().desk_set_member(&project, &h, true).unwrap();
    let r = crate::ipc::desk_set_lead_with(w.hub(), &project, None, true).unwrap();
    let d = r["sid"].as_str().unwrap().to_string();
    w.hosted_says(&d, HostedEvent::Taken { text: "hello".into() });
    ends(w, &d, "I run the Desk now.");
    // The Desk's session that takes the item is on "box", in its clone there.
    let (bare, there) = with_remote(&dir);
    before(w, &project, &dir);
    let cwd = there.to_string_lossy().to_string();
    w.hub().write(|st| {
        if let Some(s) = st.sessions.get_mut(&h) {
            (s.origin.machine, s.origin.cwd) = ("box".into(), cwd);
        }
    });
    w.advance(1000);
    ends(w, &d, "ITEM: bug | Header jumps | done when: it stays put\nROUTE: #new -> cue-teams | why: it made the header");
    w.advance(1000);
    let id = item(w, &project, "Header jumps")["id"].as_str().unwrap().to_string();
    ((dir, bare, there, project, id, h), ssh)
}

/// The holder's work on its branch there, as it was told.
pub(super) fn works_there(there: &Path, id: &str, file: &str, text: &str, message: &str) {
    let branch = format!("desk/{id}");
    if git(there, &["branch", "--list", &branch]).trim().is_empty() {
        git(there, &["fetch", "-q", "origin"]);
        git(there, &["switch", "-q", "-c", &branch, "origin/main"]);
    }
    std::fs::write(there.join(file), text).unwrap();
    git(there, &["add", "-f", file]);
    git(there, &["commit", "-q", "-m", message]);
}

/// The holder's DONE, naming its branch there and the last commit on it (#596).
pub(super) fn done_there(there: &Path, id: &str) -> String {
    let sha = git(there, &["rev-parse", &format!("desk/{id}")]).trim().to_string();
    format!("Fixed.\nDONE: #{id} | branch: desk/{id} | commit: {sha}")
}

#[test]
fn an_item_routed_to_a_session_on_another_machine_is_worked_on_a_branch_there_and_lands_here_at_its_done() {
    let w = World::new();
    let ((dir, bare, there, project, id, h), _ssh) = routed_there(&w);
    let before = git(&dir, &["rev-parse", "HEAD"]).trim().to_string();
    // Told to work on a branch of its own there, and not to push; no copy here.
    let it = item(&w, &project, "Header jumps");
    assert!(it["tree"].is_null(), "no copy here for work on another machine: {it}");
    assert_eq!((it["remote"]["branch"].as_str(), it["remote"]["onto"].as_str(), it["machine"].as_str()), (Some(format!("desk/{id}").as_str()), Some("main"), Some("box")), "{it}");
    let told: Vec<String> = w.hosted.sent().into_iter().filter(|(s, t)| *s == h && t.contains(&format!("Desk item #{id}"))).map(|(_, t)| t).collect();
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains(&format!("git switch -c desk/{id} refs/cue/landed/main")) && told[0].contains("Don't push"), "{}", told[0]);
    // Main here was sent there straight over Cue's link before it was told (#1020), nothing through the shared remote.
    assert_eq!(git(&there, &["rev-parse", "refs/cue/landed/main"]).trim(), before, "main sent there");
    assert!(told[0].contains(&format!("DONE: #{id} | branch: desk/{id} | commit: ")), "told to name its branch and commit: {}", told[0]);
    assert!(!told[0].contains(".claude/worktrees"), "no copy here named: {}", told[0]);
    works_there(&there, &id, "a.txt", "a\n", "first go");
    works_there(&there, &id, "b.txt", "b\n", "second go");
    ends(&w, &h, &done_there(&there, &id));
    // Fetched here straight from there (#1020: nothing pushed to the shared remote), landed here as one commit.
    assert!(git(&bare, &["branch", "--list", &format!("desk/{id}")]).trim().is_empty(), "its branch isn't on the remote");
    assert_eq!(git(&bare, &["rev-parse", "main"]).trim(), before, "main on the remote untouched");
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), format!("Header jumps (#{id})"));
    assert_eq!(git(&dir, &["rev-parse", "HEAD~1"]).trim(), before, "one commit on the main line, no merge");
    assert_eq!(git(&dir, &["show", "--name-only", "--format=", "HEAD"]).trim(), "a.txt\nb.txt");
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["finish"]["step"].as_str()), (Some("to_check"), Some("checked")), "{it}");
    assert_eq!(it["commit"].as_str().unwrap(), git(&dir, &["rev-parse", "--short", "HEAD"]).trim());
    assert!(it["tree"].is_null(), "its copy here is gone: {it}");
    assert!(git(&dir, &["for-each-ref", &format!("refs/cue/remote/{id}")]).trim().is_empty(), "and what was fetched");
    assert!(git(&dir, &["worktree", "list"]).lines().count() == 1, "no copy left here");
}

#[test]
fn a_never_commit_word_on_the_branch_there_hands_it_back_before_anything_is_pushed() {
    let w = World::new();
    let ((dir, bare, there, project, id, h), _ssh) = routed_there(&w);
    w.hub().set_setting("project.never", serde_json::json!({ project.clone(): ["sekrit"] })).unwrap();
    works_there(&there, &id, "a.txt", "the sekrit plan\n", "first go");
    ends(&w, &h, &done_there(&there, &id));
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"].as_str(), Some("working"), "back at work: {it}");
    assert!(git(&bare, &["branch", "--list", &format!("desk/{id}")]).trim().is_empty(), "nothing pushed");
    assert_eq!(git(&dir, &["rev-list", "--count", "HEAD"]).trim(), "1", "nothing landed");
    let back = w.hosted.sent().into_iter().filter(|(s, t)| *s == h && t.contains("isn't done")).map(|(_, t)| t).last().unwrap_or_default();
    assert!(back.contains("sekrit") && back.contains("a.txt"), "{back}");
    assert!(back.contains("history"), "told every commit is pushed: {back}");
    // Taken out of the branch's history there, DONE again: it lands.
    git(&there, &["reset", "-q", "--hard", "origin/main"]);
    works_there(&there, &id, "a.txt", "the plan\n", "reworded");
    ends(&w, &h, &done_there(&there, &id));
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), format!("Header jumps (#{id})"));
    assert_eq!(item(&w, &project, "Header jumps")["state"].as_str(), Some("to_check"));
}

/// Main here carries an older landing with a never-commit word, not pushed yet (#1038): an item worked on another
/// machine from that main, its own commits clean, lands all the same; the push of main still finds that word and
/// sends nothing.
#[test]
fn an_items_clean_work_from_another_machine_lands_on_a_main_with_a_flagged_older_commit_which_the_push_still_refuses() {
    let w = World::new();
    let flagged = |_: &World, _: &str, dir: &Path| {
        std::fs::write(dir.join("old.txt"), "the sekrit plan\n").unwrap();
        git(dir, &["add", "-f", "old.txt"]);
        git(dir, &["commit", "-q", "-m", "an older landing"]);
    };
    let ((dir, bare, there, project, id, h), _ssh) = routed_there_with(&w, flagged);
    w.hub().set_setting("project.never", serde_json::json!({ project.clone(): ["sekrit"] })).unwrap();
    let before = git(&dir, &["rev-parse", "HEAD"]).trim().to_string();
    // Started from main as it was sent there, as it was told.
    git(&there, &["switch", "-q", "-c", &format!("desk/{id}"), "refs/cue/landed/main"]);
    works_there(&there, &id, "fix.txt", "fixed\n", "the fix");
    ends(&w, &h, &done_there(&there, &id));
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"].as_str(), Some("to_check"), "landed, not sent back: {it}");
    assert!(!w.hosted.sent().into_iter().any(|(s, t)| s == h && t.contains("isn't done")), "nothing handed back");
    assert_eq!(git(&dir, &["rev-parse", "HEAD~1"]).trim(), before, "on top of main here");
    assert_eq!(git(&dir, &["show", "--name-only", "--format=", "HEAD"]).trim(), "fix.txt", "only its own change");
    // The push still reads every commit the remote lacks, the older landing too: refused, nothing sent.
    let remote_main = git(&bare, &["rev-parse", "main"]).trim().to_string();
    let e = w.hub().desk_push_main(&project, &dir.to_string_lossy()).unwrap_err();
    assert!(e.starts_with("Not pushed") && e.contains("sekrit") && e.contains("old.txt"), "{e}");
    assert_eq!(git(&bare, &["rev-parse", "main"]).trim(), remote_main, "nothing pushed");
}

#[test]
fn a_machine_that_doesnt_answer_at_done_waits_and_is_tried_again() {
    let w = World::new();
    let ((dir, _, there, project, id, h), ssh) = routed_there(&w);
    works_there(&there, &id, "a.txt", "a\n", "first go");
    // The machine's gone quiet.
    ssh.unplug("box");
    ends(&w, &h, &done_there(&there, &id));
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["finish"]["wait"].as_str()), (Some("finishing"), Some("Machine not answering")), "{it}");
    assert_eq!(git(&dir, &["rev-list", "--count", "HEAD"]).trim(), "1");
    // Back: the tick a minute on lands it.
    ssh.host("box", crate::testing::RUNS_IT);
    w.advance(61_000);
    super::desk_commit::tick(&w);
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), format!("Header jumps (#{id})"));
}

#[test]
fn a_route_on_a_machine_cue_doesnt_know_is_refused() {
    let w = World::new();
    let ((_, _, _, project, _, _), _ssh) = routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> new | on: nowhere | in: /src/app | why: there");
    let refused = w.hosted.sent().into_iter().any(|(s, t)| s == lead && t.contains("no machine called nowhere") && t.contains("box"));
    assert!(refused, "{:?}", w.hosted.sent());
    assert!(item(&w, &project, "Footer jumps")["on_machine"].is_null());
}

#[test]
fn a_commit_with_an_email_git_made_up_from_the_machine_is_handed_back_unpushed() {
    let w = World::new();
    let ((_, bare, there, project, id, h), _ssh) = routed_there(&w);
    git(&there, &["config", "user.email", "t@box"]);
    works_there(&there, &id, "a.txt", "a\n", "first go");
    ends(&w, &h, &done_there(&there, &id));
    assert_eq!(item(&w, &project, "Header jumps")["state"].as_str(), Some("working"));
    assert!(git(&bare, &["branch", "--list", &format!("desk/{id}")]).trim().is_empty(), "nothing pushed");
    let back = w.hosted.sent().into_iter().filter(|(s, t)| *s == h && t.contains("isn't done")).map(|(_, t)| t).last().unwrap_or_default();
    assert!(back.contains("t@box") && back.contains("user.email"), "{back}");
}

#[test]
fn a_holder_no_longer_on_that_machine_finishes_its_item_here_and_nothing_is_pushed_from_there() {
    let w = World::new();
    let ((_, bare, there, project, id, h), _ssh) = routed_there(&w);
    works_there(&there, &id, "a.txt", "a\n", "first go");
    // Its session moved back to this Mac.
    w.hub().write(|st| {
        if let Some(s) = st.sessions.get_mut(&h) {
            s.origin.machine.clear();
        }
    });
    ends(&w, &h, &done_there(&there, &id));
    let it = item(&w, &project, "Header jumps");
    assert!(it["remote"].is_null() && it["machine"].as_str().unwrap_or("").is_empty(), "{it}");
    assert!(git(&bare, &["branch", "--list", &format!("desk/{id}")]).trim().is_empty(), "nothing pushed from there");
}

#[test]
fn an_items_machine_still_shows_once_its_session_on_that_machine_has_closed() {
    let w = World::new();
    let ((_, _, _, project, _, h), _ssh) = routed_there(&w);
    assert_eq!(item(&w, &project, "Header jumps")["machine"].as_str(), Some("box"));
    // Its session closed and nothing of its work was fetched: the machine saved with its holder says where it ran.
    w.hub().write(|st| {
        st.sessions.remove(&h);
        if let Some(it) = st.desk.items.iter_mut().find(|i| i.title == "Header jumps") {
            it.remote = None;
        }
    });
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["machine"].as_str(), Some("box"), "{it}");
}

#[test]
fn a_done_that_names_no_commit_is_handed_back_with_the_line_to_say() {
    let w = World::new();
    let ((dir, bare, there, project, id, h), _ssh) = routed_there(&w);
    works_there(&there, &id, "a.txt", "a\n", "first go");
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    assert_eq!(item(&w, &project, "Header jumps")["state"].as_str(), Some("working"));
    assert!(git(&bare, &["branch", "--list", &format!("desk/{id}")]).trim().is_empty(), "nothing pushed");
    let back = w.hosted.sent().into_iter().filter(|(s, t)| *s == h && t.contains("isn't done")).map(|(_, t)| t).last().unwrap_or_default();
    assert!(back.contains("didn't name the last commit") && back.contains(&format!("DONE: #{id} | branch: desk/{id} | commit:")), "{back}");
    // Said as it was told: it lands.
    ends(&w, &h, &done_there(&there, &id));
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), format!("Header jumps (#{id})"));
}

#[test]
fn a_done_naming_another_commit_waits_for_its_branch_and_lands_once_the_done_is_right() {
    let w = World::new();
    let ((dir, bare, there, project, id, h), _ssh) = routed_there(&w);
    works_there(&there, &id, "a.txt", "a\n", "first go");
    let named = done_there(&there, &id);
    // A commit after the one its DONE names: the branch there isn't what it said.
    works_there(&there, &id, "b.txt", "b\n", "second go");
    ends(&w, &h, &named);
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"].as_str(), Some("finishing"), "{it}");
    assert!(it["finish"]["wait"].as_str().unwrap_or("").starts_with("Waiting for its branch"), "{it}");
    assert!(git(&bare, &["branch", "--list", &format!("desk/{id}")]).trim().is_empty(), "nothing pushed");
    assert_eq!(git(&dir, &["rev-list", "--count", "HEAD"]).trim(), "1", "nothing landed");
    let told = || w.hosted.sent().into_iter().filter(|(s, t)| *s == h && t.contains("waits for its branch")).map(|(_, t)| t).collect::<Vec<_>>();
    assert_eq!(told().len(), 1, "{:?}", told());
    assert!(told()[0].contains(&format!("DONE: #{id} | branch: desk/{id} | commit:")), "{:?}", told());
    // Tried again a minute on: still waiting, its holder not told again.
    w.advance(61_000);
    super::desk_commit::tick(&w);
    assert!(item(&w, &project, "Header jumps")["finish"]["wait"].as_str().unwrap_or("").starts_with("Waiting for its branch"));
    assert_eq!(told().len(), 1, "told once: {:?}", told());
    // Its DONE again, naming its last commit: it lands at once.
    ends(&w, &h, &done_there(&there, &id));
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), format!("Header jumps (#{id})"));
    assert_eq!(git(&dir, &["show", "--name-only", "--format=", "HEAD"]).trim(), "a.txt\nb.txt");
}

#[test]
fn a_missing_branch_waits_and_lands_once_its_there() {
    let w = World::new();
    let ((dir, _, there, project, id, h), _ssh) = routed_there(&w);
    works_there(&there, &id, "a.txt", "a\n", "first go");
    let named = done_there(&there, &id);
    // Its work is on a branch of another name there.
    git(&there, &["branch", "-q", "-m", &format!("desk/{id}"), "wip"]);
    ends(&w, &h, &named);
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"].as_str(), Some("finishing"), "not handed back: {it}");
    assert!(it["finish"]["wait"].as_str().unwrap_or("").starts_with("Waiting for its branch"), "{it}");
    let told = w.hosted.sent().into_iter().filter(|(s, t)| *s == h && t.contains("waits for its branch")).map(|(_, t)| t).collect::<Vec<_>>();
    assert!(told.len() == 1 && told[0].contains(&format!("can't find the branch desk/{id}")), "{told:?}");
    // Its branch is back: the tick a minute on lands it.
    git(&there, &["branch", "-q", "-m", "wip", &format!("desk/{id}")]);
    w.advance(61_000);
    super::desk_commit::tick(&w);
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), format!("Header jumps (#{id})"));
}

#[test]
fn a_clash_goes_back_to_the_holder_on_the_machine_and_the_page_shows_what_was_fetched() {
    let w = World::new();
    let ((dir, _, there, project, id, h), _ssh) = routed_there(&w);
    // The main line here moved on in the same file.
    std::fs::write(dir.join("a.txt"), "here\n").unwrap();
    git(&dir, &["add", "a.txt"]);
    git(&dir, &["commit", "-q", "-m", "here first"]);
    works_there(&there, &id, "a.txt", "there\n", "first go");
    ends(&w, &h, &done_there(&there, &id));
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"].as_str(), Some("working"), "back to its holder: {it}");
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), "here first", "nothing landed");
    let back = w.hosted.sent().into_iter().filter(|(s, t)| *s == h && t.contains("isn't done")).map(|(_, t)| t).last().unwrap_or_default();
    // Settled from this Desk's latest main as sent there (#1159), brought up to "here first" before it went.
    assert!(back.contains("clashes") && back.contains(&format!("merge refs/cue/landed/main into desk/{id}")), "settled there: {back}");
    assert_eq!(git(&there, &["rev-parse", "refs/cue/landed/main"]).trim(), git(&dir, &["rev-parse", "main"]).trim(), "today's main there");
    assert!(back.contains(&format!("DONE: #{id} | branch: desk/{id} | commit:")), "{back}");
    // Its page: the work fetched here, read here.
    let d = w.hub().desk_item_diff(&id).unwrap();
    assert_eq!(d["machine"].as_str(), Some(""), "{d}");
    assert!(d["diff"].as_str().unwrap_or("").contains("+there"), "{d}");
}

/// The shared remote's main and this one with different histories (#691): a landing pushed there as one commit and
/// here as another with the same files (history cleaned up here), then a newer screen image here. An item started on
/// the machine from the remote's main lands here from its own changes, with no clash on the image and no catch-up
/// round there.
#[test]
fn an_item_from_a_machine_whose_main_has_another_history_lands_here_from_its_own_changes() {
    let w = World::new();
    let ((dir, _, there, project, id, h), _ssh) = routed_there(&w);
    let image = |v: u8| -> Vec<u8> { vec![0x89, b'P', b'N', b'G', 0, 0, v, 0, 1, 2, 3, v] };
    std::fs::write(there.join("screen.png"), image(1)).unwrap();
    git(&there, &["add", "-f", "screen.png"]);
    git(&there, &["commit", "-q", "-m", "baseline (#1)"]);
    git(&there, &["push", "-q", "origin", "main"]);
    std::fs::write(dir.join("screen.png"), image(1)).unwrap();
    git(&dir, &["add", "-f", "screen.png"]);
    git(&dir, &["commit", "-q", "-m", "baseline (#2)"]);
    std::fs::write(dir.join("screen.png"), image(2)).unwrap();
    git(&dir, &["add", "-f", "screen.png"]);
    git(&dir, &["commit", "-q", "-m", "newer baseline"]);
    let before = git(&dir, &["rev-parse", "HEAD"]).trim().to_string();
    works_there(&there, &id, "fix.txt", "fixed\n", "the fix");
    ends(&w, &h, &done_there(&there, &id));
    w.advance(1000);
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"].as_str(), Some("to_check"), "landed, not sent back: {it}");
    assert!(!w.hosted.sent().into_iter().any(|(s, t)| s == h && t.contains("clashes")), "no catch-up round there");
    assert_eq!(git(&dir, &["rev-parse", "HEAD~1"]).trim(), before, "one commit on the main line");
    assert_eq!(git(&dir, &["show", "--name-only", "--format=", "HEAD"]).trim(), "fix.txt", "only its own change");
    assert_eq!(std::fs::read(dir.join("screen.png")).unwrap(), image(2), "the newer image here stays");
}

/// Two landings on main here the shared copy doesn't have.
fn two_ahead(_: &World, _: &str, dir: &Path) {
    for (f, m) in [("c.txt", "one landing"), ("d.txt", "another landing")] {
        std::fs::write(dir.join(f), "x\n").unwrap();
        git(dir, &["add", "-f", f]);
        git(dir, &["commit", "-q", "-m", m]);
    }
}

/// The push card waiting in the lead's chat, if any.
pub(super) fn push_card(w: &World, project: &str) -> Option<serde_json::Value> {
    let lead = w.hub().desk_lead_sid(project)?;
    let snap = w.snapshot();
    snap.cards_of(&lead).into_iter().find(|c| !c["tool_input"]["desk_push"].is_null() && c["status"] == "pending").cloned()
}

pub(super) fn answer(w: &World, id: &str, a: &str) {
    w.hub().respond(id, crate::model::Decision { behavior: "allow".into(), answers: Some(serde_json::json!({ "q": a })), ..Default::default() });
    w.settle();
    w.advance(1000);
}

/// Messages to `h` that start item `id` on its branch there.
fn starts(w: &World, h: &str, id: &str) -> Vec<String> {
    let made = format!("switch -c desk/{id}");
    w.hosted.sent().into_iter().filter(|(s, t)| s == h && t.contains(&made)).map(|(_, t)| t).collect()
}

fn same_main(dir: &Path, bare: &Path) -> bool {
    git(bare, &["rev-parse", "main"]).trim() == git(dir, &["rev-parse", "main"]).trim()
}

/// Main here ahead of the shared copy as an item starts on another machine (#1020, was #599's push first): Cue sends
/// main straight to that machine over its own link, nothing asked and nothing pushed to the shared remote; the
/// machine's own main moves up too (nothing changed there), and the holder is told to start from it.
#[test]
fn main_ahead_is_sent_straight_to_the_machine_before_an_item_starts_there_nothing_asked_or_pushed() {
    let w = World::new();
    let ((dir, bare, there, project, id, h), _ssh) = routed_there_with(&w, two_ahead);
    assert!(push_card(&w, &project).is_none(), "nothing asked");
    assert!(!same_main(&dir, &bare), "nothing pushed to the shared remote");
    let main = git(&dir, &["rev-parse", "main"]).trim().to_string();
    assert_eq!(git(&there, &["rev-parse", "refs/cue/landed/main"]).trim(), main, "main here, there");
    assert_eq!(git(&there, &["rev-parse", "main"]).trim(), main, "its own main moved up: nothing was changed there");
    let told = starts(&w, &h, &id);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("refs/cue/landed/main") && !told[0].contains("older work"), "{}", told[0]);
}

/// A clone there with work of its own on main keeps it: only the ref Cue sends moves, and the item still starts.
#[test]
fn a_machine_whose_main_has_changes_keeps_them_and_still_gets_the_latest_main_to_start_from() {
    let w = World::new();
    let ((dir, _, there, _, id, h), _ssh) = routed_there(&w);
    // Main here moves on, and the clone there has a change of its own on its main.
    two_ahead(&w, "", &dir);
    std::fs::write(there.join("mine.txt"), "x\n").unwrap();
    git(&there, &["add", "-f", "mine.txt"]);
    // Woken with it again (a note from the lead): main is sent again; its own main is left as it is under that change.
    let before = git(&there, &["rev-parse", "main"]).trim().to_string();
    note_from_lead(&w, &id);
    assert_eq!(git(&there, &["rev-parse", "main"]).trim(), before, "its main isn't moved under its own changes");
    assert_eq!(git(&there, &["rev-parse", "refs/cue/landed/main"]).trim(), git(&dir, &["rev-parse", "main"]).trim());
    assert_eq!(starts(&w, &h, &id).len(), 1);
}

/// The Desk's lead tells item `id`'s holder something, and it's sent.
pub(super) fn note_from_lead(w: &World, id: &str) {
    let project = w.hub().read(|st| st.desk.item(id).map(|i| i.project.clone())).unwrap();
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    ends(w, &lead, &format!("Telling it.\nNOTE: #{id} | check the header once more"));
    w.advance(1000);
    w.settle();
}

/// Main here moves on while an item is at work on another machine (#1159): anything more sent to its holder there (a
/// note, sent back, a clash to settle) goes only once that machine has this Desk's latest main again, so what it merges
/// to catch up is today's main, not the one it started from.
#[test]
fn a_holder_on_another_machine_told_anything_more_gets_the_latest_main_there_first() {
    let w = World::new();
    let ((dir, _, there, _, id, h), _ssh) = routed_there(&w);
    let started = git(&there, &["rev-parse", "refs/cue/landed/main"]).trim().to_string();
    assert_eq!(started, git(&dir, &["rev-parse", "main"]).trim());
    two_ahead(&w, "", &dir);
    let main = git(&dir, &["rev-parse", "main"]).trim().to_string();
    assert_ne!(main, started);
    note_from_lead(&w, &id);
    let told: Vec<String> = w.hosted.sent().into_iter().filter(|(s, t)| *s == h && t.contains("check the header once more")).map(|(_, t)| t).collect();
    assert_eq!(told.len(), 1, "the note went: {told:?}");
    assert!(!told[0].contains("may be older"), "{}", told[0]);
    assert_eq!(git(&there, &["rev-parse", "refs/cue/landed/main"]).trim(), main, "today's main there");
    assert_eq!(git(&there, &["rev-parse", "main"]).trim(), main, "its own main moved up too: nothing was changed there");
}

#[test]
fn even_with_the_shared_copy_nothing_is_asked_before_a_remote_start() {
    let w = World::new();
    let ((_, _, _, project, id, h), _ssh) = routed_there(&w);
    assert!(push_card(&w, &project).is_none());
    assert_eq!(starts(&w, &h, &id).len(), 1);
}

#[test]
fn a_project_set_to_never_push_isnt_asked_before_a_remote_start() {
    let w = World::new();
    let ((dir, bare, there, project, id, h), _ssh) = routed_there_with(&w, |w, project, dir| {
        w.hub().set_setting("project.lands", serde_json::json!({ project: { "push": "never" } })).unwrap();
        two_ahead(w, project, dir);
    });
    assert!(push_card(&w, &project).is_none(), "never: nothing asked");
    assert!(!same_main(&dir, &bare), "nothing pushed");
    assert_eq!(git(&there, &["rev-parse", "refs/cue/landed/main"]).trim(), git(&dir, &["rev-parse", "main"]).trim(), "main sent there all the same");
    assert_eq!(starts(&w, &h, &id).len(), 1, "started at once");
}

/// "After each landing" pushes as items land, not before a start on another machine: that machine gets main from here.
#[test]
fn a_project_pushed_after_each_landing_doesnt_push_before_a_remote_start() {
    let w = World::new();
    let ((dir, bare, there, project, id, h), _ssh) = routed_there_with(&w, |w, project, dir| {
        w.hub().set_setting("project.lands", serde_json::json!({ project: { "push": "after" } })).unwrap();
        two_ahead(w, project, dir);
    });
    w.settle();
    assert!(push_card(&w, &project).is_none(), "after: nothing asked");
    assert!(!same_main(&dir, &bare), "nothing pushed for the start");
    assert_eq!(git(&there, &["rev-parse", "refs/cue/landed/main"]).trim(), git(&dir, &["rev-parse", "main"]).trim());
    let told = starts(&w, &h, &id);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(!told[0].contains("older work"), "{}", told[0]);
}

/// A shared remote that can't be reached doesn't matter: main goes straight to the machine, nothing asked.
#[test]
fn a_shared_copy_that_cant_be_reached_doesnt_hold_a_remote_start() {
    let w = World::new();
    let ((dir, _, there, project, id, h), _ssh) = routed_there_with(&w, |_, _, dir| {
        let gone = dir.join("no-such-remote.git");
        git(dir, &["remote", "set-url", "origin", gone.to_str().unwrap()]);
    });
    assert!(push_card(&w, &project).is_none());
    assert_eq!(git(&there, &["rev-parse", "refs/cue/landed/main"]).trim(), git(&dir, &["rev-parse", "main"]).trim());
    let told = starts(&w, &h, &id);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(!told[0].contains("older work"), "{}", told[0]);
}

/// What the lead was told after it routed, the last message to it holding `words`.
fn told_lead(w: &World, lead: &str, words: &str) -> String {
    w.hosted.sent().into_iter().filter(|(s, t)| s == lead && t.contains(words)).map(|(_, t)| t).last().unwrap_or_default()
}

#[test]
fn a_desks_first_item_on_a_machine_waits_for_your_yes_and_its_folder_then_the_machine_is_the_desks() {
    let w = World::new();
    let ((_, _, _, project, _, _), _ssh) = routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    // Never used here: refused, and told to ask first.
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> new | on: box | why: there");
    let back = told_lead(&w, &lead, "hasn't used");
    assert!(back.contains("ASK: #") && back.contains("in: <folder there>"), "{back}");
    assert!(item(&w, &project, "Footer jumps")["on_machine"].is_null());
    // A folder that isn't a full path there isn't taken either.
    let id = item(&w, &project, "Footer jumps")["id"].as_str().unwrap().to_string();
    ends(&w, &lead, &format!("ROUTE: #{id} -> new | on: box | in: code/app | why: you said yes"));
    assert!(told_lead(&w, &lead, "full path").contains("code/app"));
    // After your yes, with its folder: routed, and the Desk remembers the folder.
    ends(&w, &lead, &format!("ROUTE: #{id} -> new | on: box | in: /srv/app/ | why: you said yes"));
    let it = item(&w, &project, "Footer jumps");
    assert_eq!((it["on_machine"]["machine"].as_str(), it["on_machine"]["folder"].as_str()), (Some("box"), Some("/srv/app")), "{it}");
    // Once started there the folder is the Desk's; until then the next item there is asked about too.
    crate::desk::machine_pref::remember(&project, "box", "/srv/app");
    ends(&w, &lead, "ITEM: bug | Sidebar jumps | done when: it stays put\nROUTE: #new -> new | on: box | why: there too");
    assert_eq!(item(&w, &project, "Sidebar jumps")["on_machine"]["folder"].as_str(), Some("/srv/app"));
}

#[test]
fn an_item_nobody_has_shows_the_desks_machine_and_your_choice_beats_the_leads() {
    let w = World::new();
    let ((_, _, _, project, header, _), _ssh) = routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    // No folder known there: you can't pick it yet.
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put");
    let id = item(&w, &project, "Footer jumps")["id"].as_str().unwrap().to_string();
    assert!(w.hub().desk_start_on(&id, "box").unwrap_err().contains("folder"));
    assert!(item(&w, &project, "Footer jumps")["machine"].as_str().unwrap_or("").is_empty(), "this Mac by default");
    // The Desk starts its sessions on box: its unstarted items show it.
    w.hub().desk_lands_set(&project, &serde_json::json!({ "machine": "box", "machine_folder": "/srv/app" })).unwrap();
    assert_eq!(item(&w, &project, "Footer jumps")["machine"].as_str(), Some("box"));
    // You chose this Mac for it: shown, and the lead can't send it elsewhere.
    let it = w.hub().desk_start_on(&id, "").unwrap();
    assert!(it.on_machine.is_none() && it.start_on.as_deref() == Some(""));
    assert!(item(&w, &project, "Footer jumps")["machine"].as_str().unwrap_or("").is_empty());
    ends(&w, &lead, &format!("ROUTE: #{id} -> new | on: box | why: there"));
    assert!(told_lead(&w, &lead, "chose to start").contains("this Mac"));
    assert!(item(&w, &project, "Footer jumps")["on_machine"].is_null());
    // On box: the lead's on: this Mac is refused too, and a route without on: is taken.
    w.hub().desk_start_on(&id, "box").unwrap();
    ends(&w, &lead, &format!("ROUTE: #{id} -> new | on: this Mac | why: here"));
    assert!(told_lead(&w, &lead, "chose to start").contains("box"));
    // An item already started stays where it is.
    assert!(w.hub().desk_start_on(&header, "").unwrap_err().contains("started"));
}

/// #1259: an item Cue just started a session for, in the wrong place: the lead's route to new naming another place
/// moves it at once (that session's turn stopped, as #1241 does), not once its first turn ends. The same route said
/// again, naming where it already is, still starts nothing (#656).
#[test]
fn an_item_just_started_in_the_wrong_place_moves_when_the_lead_routes_it_elsewhere() {
    let w = World::new();
    let ((_, _, there, project, _, _), _ssh) = routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    let there = there.to_string_lossy().to_string();
    crate::desk::machine_pref::remember(&project, "box", &there);
    let launches = w.hosted.launched().len();
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> new | on: this Mac | why: here");
    w.advance(1000);
    let it = item(&w, &project, "Footer jumps");
    let id = it["id"].as_str().unwrap().to_string();
    let first = it["holder"]["sid"].as_str().unwrap_or_else(|| panic!("started: {it}")).to_string();
    assert_eq!(w.hosted.launched().len(), launches + 1);
    // It takes its brief and is at work, in its first turn.
    let brief = w.hosted.sent().into_iter().filter(|(s, t)| *s == first && t.contains(&format!("Desk item #{id}"))).map(|(_, t)| t).last().unwrap();
    w.hosted_says(&first, HostedEvent::Taken { text: brief });
    w.settle();
    // Said again where it already is: it stays, and nothing is stopped.
    ends(&w, &lead, &format!("ROUTE: #{id} -> new | on: this Mac | why: here, again"));
    w.advance(1000);
    assert!(told_lead(&w, &lead, "is in a new session already").contains("on: a machine"));
    assert_eq!(w.hosted.launched().len(), launches + 1);
    assert_eq!(item(&w, &project, "Footer jumps")["holder"]["sid"].as_str(), Some(first.as_str()));
    assert!(!w.hosted.interrupted().contains(&first));
    // Elsewhere: moved now, its turn stopped and it told so, and a new session starts there.
    ends(&w, &lead, &format!("ROUTE: #{id} -> new | on: box | why: its code is on box"));
    w.advance(1000);
    assert!(w.hosted.interrupted().contains(&first), "its turn is stopped now");
    // Its stopped turn ends: the word that the item moved is what it reads next; what it wrote stays.
    ends(&w, &first, "Stopped.");
    let told = w.hosted.sent().into_iter().filter(|(s, t)| *s == first && t.contains(&format!("Desk item #{id} (Footer jumps) has moved to"))).count();
    assert_eq!(told, 1);
    let it = item(&w, &project, "Footer jumps");
    assert_ne!(it["holder"]["sid"].as_str(), Some(first.as_str()), "{it}");
    assert_eq!((it["on_machine"]["machine"].as_str(), it["on_machine"]["folder"].as_str()), (Some("box"), Some(there.as_str())), "{it}");
    assert_eq!(w.hosted.launched().len(), launches + 2, "{it}");
}

#[test]
fn on_this_mac_starts_it_here_whatever_the_desk_starts_on() {
    let w = World::new();
    let ((_, _, _, project, _, _), _ssh) = routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    w.hub().desk_lands_set(&project, &serde_json::json!({ "machine": "box", "machine_folder": "/srv/app" })).unwrap();
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> new | on: this Mac | why: here");
    let it = item(&w, &project, "Footer jumps");
    assert_eq!(it["on_machine"]["machine"].as_str(), Some(""), "{it}");
    assert!(it["machine"].as_str().unwrap_or("").is_empty(), "{it}");
}

// A quiet machine (#598): the holder's branch there is pushed at each of its stops, so its work isn't only on that
// machine; after half an hour quiet the lead asks you to wait or move it; moved, its new holder starts from that push.

/// Item `id`'s machine "box" gone quiet since now: it doesn't answer, and Cue has marked it so.
fn box_quiet(w: &World, ssh: &crate::testing::FakeSsh) {
    ssh.unplug("box");
    let now = crate::clock::now_ms();
    w.hub().write(|st| crate::hub::machine_quiet_from(st, "box", now));
}

#[test]
fn a_holder_on_another_machine_has_its_branch_fetched_here_at_each_stop() {
    let w = World::new();
    let ((dir, bare, there, project, id, h), _ssh) = routed_there(&w);
    let branch = format!("desk/{id}");
    // A stop before any commit: nothing to push.
    ends(&w, &h, "Looking around.");
    w.advance(1000);
    assert!(git(&dir, &["for-each-ref", &format!("refs/cue/remote/{id}")]).trim().is_empty(), "nothing fetched before a commit");
    works_there(&there, &id, "a.txt", "a\n", "first go");
    ends(&w, &h, "Half way.");
    w.advance(1000);
    let head = git(&there, &["rev-parse", &branch]).trim().to_string();
    assert!(git(&bare, &["branch", "--list", &branch]).trim().is_empty(), "never pushed to the shared remote (#1020)");
    assert_eq!(git(&dir, &["rev-parse", &format!("refs/cue/remote/{id}")]).trim(), head, "fetched here at its stop");
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["remote"]["sha"].as_str(), Some(head.as_str()), "{it}");
    assert!(it["remote"]["pushed_at"].as_u64().unwrap_or(0) > 0, "{it}");
    assert_eq!(it["state"].as_str(), Some("working"), "still at work: {it}");
    // A never-commit word on it: that stop fetches nothing, and the last good one stays.
    w.hub().set_setting("project.never", serde_json::json!({ project.clone(): ["sekrit"] })).unwrap();
    works_there(&there, &id, "b.txt", "the sekrit plan\n", "second go");
    ends(&w, &h, "More.");
    w.advance(1000);
    assert_eq!(git(&dir, &["rev-parse", &format!("refs/cue/remote/{id}")]).trim(), head, "not fetched past the word");
}

#[test]
fn a_machine_too_busy_for_the_check_keeps_its_working_session_and_isnt_called_quiet() {
    let w = World::new();
    let ((_, _, _, project, _, h), ssh) = routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    let before = w.snapshot().session(&h)["state"].clone();
    // The machine is there, but out of sessions: the check can't start (#1358).
    ssh.host("box", "echo 'channel 3: open failed: administratively prohibited: open failed' >&2; exit 255");
    for _ in 0..4 {
        w.hub().machine_read("box", crate::machines::listing::read("box"));
        w.advance(10 * 60_000);
        super::desk_commit::tick(&w);
    }
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["remote"]["quiet_since"].as_u64(), Some(0), "busy isn't quiet: {it}");
    assert!(it["remote"]["busy_since"].as_u64().unwrap_or(0) > 0, "{it}");
    assert_eq!(it["state"].as_str(), Some("working"), "{it}");
    let s = w.snapshot();
    assert_eq!(s.session(&h)["state"], before, "its session as Cue last saw it");
    assert_eq!(s.0["unreachable"], serde_json::json!([]));
    assert!(told_lead(&w, &lead, "hasn't answered").is_empty(), "40 minutes busy: no ask to wait or move it");
    // Now really out of reach: not answering, and no longer busy.
    ssh.unplug("box");
    w.hub().machine_read("box", crate::machines::listing::read("box"));
    let it = item(&w, &project, "Header jumps");
    assert!(it["remote"]["quiet_since"].as_u64().unwrap_or(0) > 0, "{it}");
    assert_eq!(it["remote"]["busy_since"].as_u64(), Some(0), "{it}");
}

#[test]
fn a_machine_quiet_for_half_an_hour_has_the_lead_ask_you_to_wait_or_move_it() {
    let w = World::new();
    let ((_, _, there, project, id, h), ssh) = routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    works_there(&there, &id, "a.txt", "a\n", "first go");
    ends(&w, &h, "Half way.");
    w.advance(1000);
    box_quiet(&w, &ssh);
    // The item says so, with how long.
    w.advance(12 * 60_000);
    let it = item(&w, &project, "Header jumps");
    assert!(it["remote"]["quiet_since"].as_u64().unwrap_or(0) > 0, "{it}");
    super::desk_commit::tick(&w);
    assert!(told_lead(&w, &lead, "hasn't answered").is_empty(), "not asked before half an hour");
    w.advance(20 * 60_000);
    super::desk_commit::tick(&w);
    let asked = told_lead(&w, &lead, "hasn't answered");
    assert!(asked.contains(&format!("ASK: #{id}")) && asked.contains("Wait") && asked.contains("Move it"), "{asked}");
    assert!(asked.contains(&format!("starts from desk/{id}, last pushed")), "{asked}");
}

#[test]
fn an_item_moved_off_a_quiet_machine_starts_its_new_holder_here_from_its_last_push() {
    let w = World::new();
    let ((dir, _, there, project, id, h), ssh) = routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    works_there(&there, &id, "a.txt", "a\n", "first go");
    ends(&w, &h, "Half way.");
    w.advance(1000);
    let pushed = git(&there, &["rev-parse", &format!("desk/{id}")]).trim().to_string();
    // Not pushed: work after its last stop stays there.
    works_there(&there, &id, "b.txt", "b\n", "second go");
    box_quiet(&w, &ssh);
    w.advance(31 * 60_000);
    // You said move it: the lead routes it to a new session here.
    ends(&w, &lead, &format!("ROUTE: #{id} -> new | on: this Mac | why: you said move it"));
    w.advance(1000);
    let it = item(&w, &project, "Header jumps");
    assert!(it["remote"].is_null() && it["pushed_before"].is_null(), "taken as its new holder started: {it}");
    let copy = it["tree"]["path"].as_str().unwrap_or_else(|| panic!("a copy here: {it}")).to_string();
    let copy = std::path::Path::new(&copy);
    assert_eq!(git(copy, &["rev-parse", "HEAD"]).trim(), pushed, "its copy starts from the last push");
    assert!(copy.join("a.txt").is_file() && !copy.join("b.txt").exists());
    assert_eq!(it["tree"]["base"].as_str(), Some(git(&dir, &["rev-parse", "main"]).trim()), "{it}");
    let holder = it["holder"]["sid"].as_str().unwrap().to_string();
    assert_ne!(holder, h);
    let told = w.hosted.sent().into_iter().filter(|(s, t)| *s == holder && t.contains("moved here from box")).count();
    assert_eq!(told, 1, "its new holder is told where it starts");
}

#[test]
fn the_machine_picked_in_desk_settings_is_saved_to_disk_and_comes_back() {
    let w = World::new();
    let ((_, _, _, project, _, _), _ssh) = routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put");
    // As the window's Save sends it (ui/lands.js landsSave): the machine and its folder, on their own.
    w.hub().desk_lands_set(&project, &serde_json::json!({ "machine": "box", "machine_folder": "/srv/app" })).unwrap();
    let on_disk = |w: &World| -> serde_json::Value {
        let _ = w;
        serde_json::from_str(&std::fs::read_to_string(crate::server::cue_dir().join("config.json")).unwrap()).unwrap()
    };
    let c = on_disk(&w);
    assert_eq!(c.pointer(&format!("/project/machine/{project}/machine")).and_then(|v| v.as_str()), Some("box"), "{c}");
    let d = super::desk::desk(&w, &project);
    assert_eq!(d["machines"]["machine"].as_str(), Some("box"), "{}", d["machines"]);
    assert_eq!(item(&w, &project, "Footer jumps")["machine"].as_str(), Some("box"));
}

// A Desk set to several machines (#661): its new items spread over them, each to the one with the fewest at work.

#[test]
fn a_desk_with_two_machines_ticked_spreads_its_new_items_over_both() {
    let w = World::new();
    let ((_, _, _, project, _, _), ssh) = routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    // As the window's Save sends it: this Mac and box ticked, box's folder given.
    w.hub().desk_lands_set(&project, &serde_json::json!({ "machines": ["", "box"], "machine_folders": { "box": "~/code/app" } })).unwrap();
    let c: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(crate::server::cue_dir().join("config.json")).unwrap()).unwrap();
    assert_eq!(c.pointer(&format!("/project/machine/{project}/machines")), Some(&serde_json::json!(["", "box"])), "{c}");
    let d = super::desk::desk(&w, &project);
    assert_eq!(d["machines"]["picked"], serde_json::json!(["", "box"]), "{}", d["machines"]);
    // Two routed at once, then two more: each goes where fewer are at work.
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> new | why: next\nITEM: bug | Sidebar jumps | done when: it stays put\nROUTE: #new -> new | why: next");
    w.advance(1000);
    ends(&w, &lead, "ITEM: bug | Header jumps | done when: it stays put\nROUTE: #new -> new | why: next\nITEM: bug | Menu jumps | done when: it stays put\nROUTE: #new -> new | why: next");
    w.advance(1000);
    let on: Vec<String> = ["Footer jumps", "Sidebar jumps", "Header jumps", "Menu jumps"]
        .iter()
        .map(|t| {
            let it = item(&w, &project, t);
            assert!(it["holder"]["sid"].as_str().is_some(), "started: {it}");
            it["machine"].as_str().unwrap_or("").to_string()
        })
        .collect();
    assert_eq!(on.iter().filter(|m| *m == "box").count(), 2, "two on box, two here: {on:?}");
    assert_eq!(on.iter().filter(|m| *m == "This Mac").count(), 2, "two on box, two here, each saying where: {on:?}");
    assert!(ssh.home("box").join("code/app/.git").exists(), "box's items started in its folder there");
    // One ticked again: all on it, the list gone.
    w.hub().desk_lands_set(&project, &serde_json::json!({ "machines": ["box"], "machine_folders": {} })).unwrap();
    assert_eq!(super::desk::desk(&w, &project)["machines"]["picked"], serde_json::json!(["box"]));
    // None ticked is refused.
    assert!(w.hub().desk_lands_set(&project, &serde_json::json!({ "machines": [] })).is_err());
}

// A machine that never had the project (#664): Cue downloads it into the folder there from its online home, then
// starts the session; when it can't, the item says why.

#[test]
fn a_new_session_on_a_machine_without_the_project_downloads_it_there_first() {
    let w = World::new();
    let ((_, _, _, project, _, _), ssh) = routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    // You picked box for the Desk, in a folder that isn't there yet.
    w.hub().desk_lands_set(&project, &serde_json::json!({ "machine": "box", "machine_folder": "~/code/app" })).unwrap();
    let folder = ssh.home("box").join("code/app");
    assert!(!folder.exists());
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> new | why: next");
    w.advance(1000);
    let it = item(&w, &project, "Footer jumps");
    assert!(it["start_failed"].as_str().unwrap_or("").is_empty(), "{it}");
    assert!(it["holder"]["sid"].as_str().is_some(), "started there: {it}");
    assert_eq!(git(&folder, &["rev-parse", "HEAD"]).trim(), git(&folder, &["rev-parse", "origin/main"]).trim(), "a clone of its online home");
    // The next item there: it's there now, nothing downloaded again.
    let calls = ssh.calls().iter().filter(|(_, c)| c.contains("git clone")).count();
    ends(&w, &lead, "ITEM: bug | Sidebar jumps | done when: it stays put\nROUTE: #new -> new | why: next");
    w.advance(1000);
    assert!(item(&w, &project, "Sidebar jumps")["holder"]["sid"].as_str().is_some());
    assert_eq!(ssh.calls().iter().filter(|(_, c)| c.contains("git clone")).count(), calls, "no second download");
}

#[test]
fn a_folder_there_with_other_files_in_it_isnt_downloaded_over_and_the_item_says_why() {
    let w = World::new();
    let ((_, _, _, project, _, _), ssh) = routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    let folder = ssh.home("box").join("notes");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("todo.txt"), "mine\n").unwrap();
    w.hub().desk_lands_set(&project, &serde_json::json!({ "machine": "box", "machine_folder": "~/notes" })).unwrap();
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> new | why: next");
    w.advance(1000);
    // Box lacks a clone of the project, so the item starts where this Desk's work lands instead (#1021), and the lead
    // hears why.
    let it = item(&w, &project, "Footer jumps");
    assert!(it["holder"]["sid"].as_str().is_some() && it["machine"].as_str().unwrap_or("").is_empty(), "started on this Mac: {it}");
    let id = it["id"].as_str().unwrap();
    let words = format!("#{id} won't start on box");
    // Said with the answers to its route (fit.rs `route_words`), in a message to the lead.
    let why = w.hosted.sent().into_iter().filter(|(s, t)| *s == lead && t.contains(&words)).map(|(_, t)| t).last().unwrap_or_default();
    // Exactly what failed there (#1234): git's own words.
    assert!(why.contains(&format!("{words}: box lacks a clone of the project (its folder there isn't one: git there says \"not a git repository")), "the lead hears why: {why}");
    assert_eq!(std::fs::read_to_string(folder.join("todo.txt")).unwrap(), "mine\n", "left as it was");
    assert!(!folder.join(".git").exists());
}

// Two items on one machine (#679): each new session there starts in a copy of its own in the Desk's clone, on its own
// branch, so neither's work lands under the other's name; a route to a session whose folder another item's work is in
// is refused.

/// Item `id`'s holder and the folder on "box" it works in.
fn holder_there(w: &World, project: &str, title: &str) -> (String, String, PathBuf) {
    let it = item(w, project, title);
    let id = it["id"].as_str().unwrap().to_string();
    let h = it["holder"]["sid"].as_str().unwrap_or_else(|| panic!("started: {it}")).to_string();
    let cwd = PathBuf::from(w.hub().read(|st| st.sessions.get(&h).map(|s| s.origin.cwd.clone())).unwrap_or_default());
    (id, h, cwd)
}

#[test]
fn two_items_started_on_one_machine_each_work_in_a_copy_of_their_own_and_land_only_their_own_changes() {
    let w = World::new();
    let ((dir, _, there, project, _, _), _ssh) = routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    w.hub().desk_lands_set(&project, &serde_json::json!({ "machine": "box", "machine_folder": there.to_string_lossy() })).unwrap();
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> new | why: next\nITEM: bug | Sidebar jumps | done when: it stays put\nROUTE: #new -> new | why: next");
    w.advance(1000);
    let (a, ha, at) = holder_there(&w, &project, "Footer jumps");
    let (b, hb, bt) = holder_there(&w, &project, "Sidebar jumps");
    let there = there.canonicalize().unwrap();
    assert_eq!(at.canonicalize().unwrap(), there.join(format!(".claude/worktrees/desk-{a}")), "a copy of its own");
    assert_eq!(bt.canonicalize().unwrap(), there.join(format!(".claude/worktrees/desk-{b}")), "a copy of its own");
    for (t, i, h) in [(&at, &a, &ha), (&bt, &b, &hb)] {
        assert_eq!(git(t, &["symbolic-ref", "--short", "HEAD"]).trim(), format!("desk/{i}"), "on its branch already");
        let told: Vec<String> = w.hosted.sent().into_iter().filter(|(s, x)| s == h && x.contains(&format!("Desk item #{i}"))).map(|(_, x)| x).collect();
        assert!(told.iter().any(|x| x.contains("a copy of its own") && x.contains("don't switch branches") && !x.contains("switch -c")), "{told:?}");
    }
    assert!(git(&there, &["status", "--porcelain"]).trim().is_empty(), "the copies aren't loose files in the clone");
    // Both at work at once, each in its own folder.
    std::fs::write(at.join("footer.txt"), "footer\n").unwrap();
    std::fs::write(bt.join("sidebar.txt"), "sidebar\n").unwrap();
    for (t, f) in [(&at, "footer.txt"), (&bt, "sidebar.txt")] {
        git(t, &["add", "-f", f]);
        git(t, &["-c", "user.email=t@example.com", "-c", "user.name=T", "commit", "-q", "-m", "fix"]);
    }
    let done = |t: &Path, i: &str| format!("Fixed.\nDONE: #{i} | branch: desk/{i} | commit: {}", git(t, &["rev-parse", "HEAD"]).trim());
    ends(&w, &ha, &done(&at, &a));
    w.advance(1000);
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), format!("Footer jumps (#{a})"));
    assert_eq!(git(&dir, &["show", "--name-only", "--format=", "HEAD"]).trim(), "footer.txt", "only its own change");
    ends(&w, &hb, &done(&bt, &b));
    w.advance(1000);
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), format!("Sidebar jumps (#{b})"));
    assert_eq!(git(&dir, &["show", "--name-only", "--format=", "HEAD"]).trim(), "sidebar.txt", "only its own change");
}

#[test]
fn a_route_to_a_session_in_a_folder_another_items_work_is_in_is_refused() {
    let w = World::new();
    let ((_, _, there, project, id, _), _ssh) = routed_there(&w);
    // A second session in the same clone there.
    let opts = crate::ipc::StartOpts { hosted: true, perm: "auto".into(), ..Default::default() };
    let r = crate::ipc::start_session_with(w.hub(), "claude", &w.home().to_string_lossy(), "hi", "cue-footer", &opts).unwrap();
    let h2 = r["session_id"].as_str().unwrap().to_string();
    w.hosted_says(&h2, HostedEvent::Taken { text: "hi".into() });
    ends(&w, &h2, "Hi.");
    w.hub().desk_set_member(&project, &h2, true).unwrap();
    let cwd = there.to_string_lossy().to_string();
    w.hub().write(|st| {
        if let Some(s) = st.sessions.get_mut(&h2) {
            (s.origin.machine, s.origin.cwd) = ("box".into(), cwd);
        }
    });
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> cue-footer | why: it made the footer");
    w.advance(1000);
    assert!(item(&w, &project, "Footer jumps")["holder"].is_null(), "not routed");
    let refused = told_lead(&w, &lead, "two items in one folder");
    assert!(refused.contains(&format!("#{id} is being worked")) && refused.contains("Route it to new"), "{refused}");
}

#[test]
fn a_desk_that_lands_by_pull_request_still_gives_each_item_on_a_machine_a_copy_of_its_own() {
    let w = World::new();
    let ((_, _, there, project, _, _), _ssh) = routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    w.hub().desk_lands_set(&project, &serde_json::json!({ "how": "pr" })).unwrap();
    w.hub().desk_lands_set(&project, &serde_json::json!({ "machine": "box", "machine_folder": there.to_string_lossy() })).unwrap();
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> new | why: next\nITEM: bug | Sidebar jumps | done when: it stays put\nROUTE: #new -> new | why: next");
    w.advance(1000);
    let (a, _, at) = holder_there(&w, &project, "Footer jumps");
    let (b, _, bt) = holder_there(&w, &project, "Sidebar jumps");
    let there = there.canonicalize().unwrap();
    assert_eq!(at.canonicalize().unwrap(), there.join(format!(".claude/worktrees/desk-{a}")));
    assert_eq!(bt.canonicalize().unwrap(), there.join(format!(".claude/worktrees/desk-{b}")));
}

#[test]
fn copies_on_a_machine_of_closed_items_go_as_the_next_is_made_unless_something_in_them_isnt_committed() {
    let w = World::new();
    let ((_, _, there, project, _, _), _ssh) = routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    w.hub().desk_lands_set(&project, &serde_json::json!({ "machine": "box", "machine_folder": there.to_string_lossy() })).unwrap();
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> new | why: next\nITEM: bug | Sidebar jumps | done when: it stays put\nROUTE: #new -> new | why: next");
    w.advance(1000);
    let (a, ha, at) = holder_there(&w, &project, "Footer jumps");
    let (b, hb, bt) = holder_there(&w, &project, "Sidebar jumps");
    // Both closed and their sessions gone; one left a file it never committed.
    std::fs::write(bt.join("half.txt"), "half\n").unwrap();
    w.hub().write(|st| {
        for i in [&a, &b] {
            if let Some(it) = st.desk.item_mut(i) {
                it.state = "done".into();
            }
        }
        st.sessions.remove(&ha);
        st.sessions.remove(&hb);
    });
    ends(&w, &lead, "ITEM: bug | Header wraps | done when: it stays put\nROUTE: #new -> new | why: next");
    w.advance(1000);
    let (c, _, ct) = holder_there(&w, &project, "Header wraps");
    assert!(ct.is_dir(), "#{c}'s own copy");
    assert!(!at.exists(), "a closed item's copy is gone");
    assert!(!git(&there, &["branch", "--list", &format!("desk/{a}")]).trim().is_empty(), "its branch stays");
    assert!(bt.join("half.txt").is_file(), "one with uncommitted work stays");
}
