//! A helper's copy is its own session's (#2054, desk/hub/landing/own_work.rs `anothers_helper`): an item whose holder
//! stepped into one another session's helper works in never counts it as its own work. #2040's holder searched a copy
//! of #2036's helper; its commit was on main, yet it waited 15 minutes "on worktree-agent-…, not main" and stopped.

use super::desk_commit::{ends, item, log, routed_with, tick};
use super::desk_finish::{crew_in_worktree, crew_leaves_in_worktree};
use super::team::{git, lead};
use crate::testing::transcript::Transcript;
use crate::testing::World;
use serde_json::json;
use std::path::{Path, PathBuf};

fn head(dir: &Path) -> String {
    git(dir, &["rev-parse", "HEAD"]).trim().to_string()
}

/// Holder `h` ran a command in `folder`, as Claude Code logs it (each line's `cwd`).
fn looks_in(w: &World, h: &str, folder: &Path) {
    log(w, h).entry(json!({ "type": "assistant", "cwd": folder, "message": { "content": [{ "type": "text", "text": "Looking." }] } }));
}

/// Item "Header jumps" in its own copy, and that copy.
fn own_copy(w: &World, project: &str) -> PathBuf {
    PathBuf::from(item(w, project, "Header jumps")["tree"]["path"].as_str().unwrap())
}

/// An item at work with no copy of its own: every copy in use as it started.
fn without_a_copy(w: &World) -> (PathBuf, String, String, String) {
    let top = |d: &Path| git(d, &["worktree", "list", "--porcelain"]).lines().next().and_then(|l| l.strip_prefix("worktree ")).unwrap().to_string();
    let (dir, project, id, h) = routed_with(w, |w, _, dir| w.hub().desk_hold_copies(&top(dir), &[1, 2, 3]), |_, _, _| {});
    w.hub().desk_item_act(&id, "start_now_raise", "").unwrap();
    w.settle();
    w.hub().desk_at_work_without_copy(&id, &top(&dir));
    (dir, project, id, h)
}

/// A copy named as Claude Code names a helper's, with a commit in it, that no session Cue knows started.
fn helpers_copy(dir: &Path, agent: &str) -> PathBuf {
    let wt = dir.join(format!(".claude/worktrees/agent-{agent}"));
    git(dir, &["worktree", "add", "-q", "-b", &format!("worktree-agent-{agent}"), &wt.to_string_lossy()]);
    std::fs::write(wt.join("shared.txt"), "a helper's\n").unwrap();
    git(&wt, &["add", "shared.txt"]);
    git(&wt, &["commit", "-q", "-m", "a helper's part"]);
    wt
}

/// The log of helper `agent`, kept under session `sid`'s, beside `like`'s own.
fn helper_log(w: &World, like: &str, sid: &str, agent: &str) {
    let own = PathBuf::from(w.hub().session_origin(like).unwrap().transcript_path);
    Transcript::at(own.parent().unwrap().join(sid).join(format!("subagents/agent-{agent}.jsonl"))).prompt("do it");
}

#[test]
fn an_item_that_looked_in_another_sessions_helpers_copy_still_goes_to_check() {
    let w = World::new();
    let (dir, project, id, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let copy = own_copy(&w, &project);
    let other = lead(&w, "the other item's session");
    let wt = crew_in_worktree(&w, &other, &dir, "shared.txt");
    let theirs = head(&wt);
    looks_in(&w, &h, &wt.join("src"));
    looks_in(&w, &h, &wt);
    std::fs::write(copy.join("b.txt"), "fixed\n").unwrap();
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "to_check", "its own work is on main: {it}");
    assert_eq!(git(&dir, &["show", "--name-only", "--format=", "HEAD"]).trim(), "b.txt", "its own work only");
    assert!(!dir.join("shared.txt").exists() && head(&wt) == theirs, "the other's work stays where it is");
}

#[test]
fn an_item_already_stopped_on_anothers_copy_moves_on_by_itself() {
    let w = World::new();
    let (dir, project, id, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let copy = own_copy(&w, &project);
    let other = lead(&w, "the other item's session");
    let wt = crew_in_worktree(&w, &other, &dir, "shared.txt");
    looks_in(&w, &h, &wt);
    std::fs::write(copy.join("b.txt"), "fixed\n").unwrap();
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    // As #2040 was saved by the Cue before this: landed, then stopped with a question.
    let top = git(&dir, &["rev-parse", "--show-toplevel"]).trim().to_string();
    w.hub().write(|st| {
        let i = st.desk.item_mut(&id).unwrap();
        i.state = "finishing".into();
        let f = i.finish.as_mut().unwrap();
        (f.step, f.repo, f.commit, f.wait_from, f.lead) = ("landing".into(), top.clone(), head(&dir), 1, true);
        f.wait = "on worktree-agent-agentW, not main".into();
        f.question = "Its work isn't on main after 15 minutes: it's on worktree-agent-agentW, not main".into();
    });
    tick(&w);
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "to_check", "{it}");
    assert!(it["finish"]["question"].as_str().unwrap_or("").is_empty(), "nothing asked any more: {it}");
    assert!(!dir.join("shared.txt").exists());
}

#[test]
fn an_item_with_no_copy_of_its_own_never_merges_another_sessions_helpers_work() {
    let w = World::new();
    let (dir, project, id, h) = without_a_copy(&w);
    let other = lead(&w, "the other item's session");
    let wt = crew_in_worktree(&w, &other, &dir, "shared.txt");
    looks_in(&w, &h, &wt);
    looks_in(&w, &h, &dir);
    std::fs::write(dir.join("a.txt"), "fixed\n").unwrap();
    super::desk_commit::log_edit(&w, &h, &dir.join("a.txt"));
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "to_check", "{it}");
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "fixed\n");
    assert!(!git(&dir, &["log", "--format=%s", "main"]).contains("Merge worktree-agent"), "nothing of the other's merged");
}

#[test]
fn a_helper_whose_session_cue_no_longer_has_is_told_by_its_log() {
    let w = World::new();
    let (dir, project, id, h) = without_a_copy(&w);
    let (gone, mine) = (helpers_copy(&dir, "gone1"), helpers_copy(&dir, "mine1"));
    std::fs::write(mine.join("b.txt"), "my helper's\n").unwrap();
    git(&mine, &["add", "b.txt"]);
    git(&mine, &["commit", "-q", "-m", "my helper's part"]);
    helper_log(&w, &h, "an-old-session", "gone1");
    helper_log(&w, &h, &h, "mine1");
    looks_in(&w, &h, &gone);
    looks_in(&w, &h, &mine);
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "to_check", "{it}");
    let on_main = git(&dir, &["log", "--format=%s", "main"]);
    assert!(on_main.contains("Merge worktree-agent-mine1"), "its own helper's is merged as before: {on_main}");
    assert!(!on_main.contains("worktree-agent-gone1"), "the old session's isn't: {on_main}");
}

#[test]
fn files_read_by_path_in_another_sessions_helpers_copy_never_hold_an_item() {
    // #2039: its session read and copied files out of #2036's helpers' copies without going into them.
    let w = World::new();
    let (dir, project, id, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let copy = own_copy(&w, &project);
    let other = lead(&w, "the other item's session");
    let wt = crew_in_worktree(&w, &other, &dir, "shared.txt");
    let l = log(&w, &h);
    l.tool_use("toolu_r1", "Read", json!({ "file_path": wt.join("shared.txt") }));
    l.tool_use("toolu_r2", "Bash", json!({ "command": format!("cp {} {}", wt.join("shared.txt").display(), copy.join("b.txt").display()) }));
    std::fs::copy(wt.join("shared.txt"), copy.join("b.txt")).unwrap();
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "to_check", "{it}");
    assert_eq!(git(&dir, &["show", "--name-only", "--format=", "HEAD"]).trim(), "b.txt", "its own copy's work only");
}

#[test]
fn a_helper_of_the_session_that_handed_off_to_its_holder_is_still_its_own() {
    let w = World::new();
    let (dir, project, id, h) = without_a_copy(&w);
    let wt = helpers_copy(&dir, "before1");
    helper_log(&w, &h, "the-one-before", "before1");
    crate::db::handoff_sent("the-one-before", "handoff", false, 0);
    crate::db::handoff_continued("the-one-before", &h);
    looks_in(&w, &h, &wt);
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "to_check", "{it}");
    assert!(git(&dir, &["log", "--format=%s", "main"]).contains("Merge worktree-agent-before1"), "merged as before");
}

#[test]
fn a_helper_its_session_started_for_an_earlier_item_isnt_this_items() {
    let w = World::new();
    let (dir, project, id, h) = without_a_copy(&w);
    let wt = crew_in_worktree(&w, &h, &dir, "shared.txt");
    // The helper was started while its session was on another item, before it went to this one.
    let started = w.hub().read(|st| st.sessions.team(&h)[0].started_ms);
    w.hub().write(|st| {
        let mut earlier = st.desk.item(&id).cloned().unwrap();
        (earlier.id, earlier.title, earlier.state) = ("901".into(), "Earlier".into(), "to_check".into());
        (earlier.held_from, earlier.held_before) = (Some((h.clone(), started.saturating_sub(10))), Vec::new());
        st.desk.items.push(earlier);
        st.desk.item_mut(&id).unwrap().held_from = Some((h.clone(), started + 1));
    });
    w.advance(1000);
    looks_in(&w, &h, &wt);
    std::fs::write(dir.join("a.txt"), "fixed\n").unwrap();
    super::desk_commit::log_edit(&w, &h, &dir.join("a.txt"));
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "to_check", "{it}");
    assert!(!git(&dir, &["log", "--format=%s", "main"]).contains("Merge worktree-agent"), "the earlier item's helper's work isn't merged with this one");
}

#[test]
fn an_items_own_helpers_commit_not_on_main_still_holds_it() {
    let w = World::new();
    let (dir, project, id, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let copy = own_copy(&w, &project);
    let wt = crew_leaves_in_worktree(&w, &h, &dir, "shared.txt");
    git(&wt, &["add", "shared.txt"]);
    git(&wt, &["commit", "-q", "-m", "its part"]);
    looks_in(&w, &h, &wt);
    std::fs::write(copy.join("b.txt"), "fixed\n").unwrap();
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["finish"]["wait"].as_str()), (Some("finishing"), Some("on worktree-agent-agentW, not main")), "{it}");
}
