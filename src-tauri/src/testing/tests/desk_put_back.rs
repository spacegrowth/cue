//! #2016: an item working in its own copy had left early edits in three files of the shared folder; you said yes to
//! putting them back, the lead passed it on, and the copy guard still refused the session's `git restore` there, with
//! nothing the lead could do instead. Now the lead's `PUT BACK: #<id> | <files>` on your yes has Cue put just those
//! files back to main's version. Refused, nothing changed, when a file holds lines that are neither in the item's copy
//! nor on its branch (unless your words say to drop them), isn't on main, or wasn't changed by the item's own session;
//! never without your yes. Its copy not made yet, its session can't change the shared folder at all.

use super::desk::desk;
use super::desk_commit::{ends, item, log, routed_with};
use super::desk_unstick::you_write;
use super::team::git;
use crate::testing::World;
use serde_json::json;
use std::path::{Path, PathBuf};

/// Item "Header jumps" at work in its copy, with a.txt, b.txt and shared.txt on main: (shared folder, project, id,
/// holder, its copy, the lead).
fn at_work(w: &World) -> (PathBuf, String, String, String, PathBuf, String) {
    let tracked = |_: &World, _: &str, dir: &Path| {
        for (f, t) in [("a.txt", "one\n"), ("b.txt", "bee\n"), ("shared.txt", "common\n")] {
            std::fs::write(dir.join(f), t).unwrap();
        }
        git(dir, &["add", "a.txt", "b.txt", "shared.txt"]);
        git(dir, &["commit", "-q", "-m", "tracked"]);
    };
    let (dir, project, id, h) = routed_with(w, tracked, |_, _, _| {});
    let copy = PathBuf::from(item(w, &project, "Header jumps")["tree"]["path"].as_str().expect("a copy").to_string());
    let lead = desk(w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    (dir, project, id, h, copy, lead)
}

/// Session `sid`'s Write of `text` to `path`, in its log.
fn wrote(w: &World, sid: &str, path: &Path, text: &str) {
    std::fs::write(path, text).unwrap();
    log(w, sid).tool_use(&format!("toolu_w{}", crate::clock::now_ms()), "Write", json!({ "file_path": path, "content": text }));
    w.advance(10);
    w.settle();
}

/// Its holder's early edits: a.txt and b.txt in the shared folder, the same in its copy.
fn early_edits(w: &World, dir: &Path, h: &str, copy: &Path) {
    for (f, t) in [("a.txt", "one\ntwo\n"), ("b.txt", "bee\nbuzz\n")] {
        wrote(w, h, &dir.join(f), t);
        wrote(w, h, &copy.join(f), t);
    }
}

fn read(dir: &Path, f: &str) -> String {
    std::fs::read_to_string(dir.join(f)).unwrap_or_default()
}

fn told(w: &World, to: &str, from: usize) -> Vec<String> {
    w.hosted.sent().into_iter().skip(from).filter(|(s, _)| s == to).map(|(_, t)| t).collect()
}

/// You write `said` to the lead, and its turn ends with `line`: what it's told after.
fn lead_puts_back(w: &World, project: &str, lead: &str, said: &str, line: &str) -> Vec<String> {
    you_write(w, project, lead, said);
    let n = w.hosted.sent().len();
    ends(w, lead, line);
    w.advance(1000);
    w.settle();
    told(w, lead, n)
}

#[test]
fn your_yes_puts_back_just_the_files_named_and_nothing_else_in_the_folder() {
    let w = World::new();
    let (dir, project, id, h, copy, lead) = at_work(&w);
    early_edits(&w, &dir, &h, &copy);
    wrote(&w, &h, &dir.join("plan.md"), "an untracked note\n");
    // Another session's edit in the same folder, uncommitted.
    std::fs::write(dir.join("shared.txt"), "common\ntheirs\n").unwrap();
    let n = w.hosted.sent().len();
    let said = lead_puts_back(&w, &project, &lead, "Put them back", &format!("PUT BACK: #{id} | a.txt, b.txt"));
    assert_eq!((read(&dir, "a.txt"), read(&dir, "b.txt")), ("one\n".into(), "bee\n".into()), "both back to main's version");
    assert!(git(&dir, &["status", "--porcelain", "--", "a.txt", "b.txt"]).trim().is_empty(), "index and file alike");
    assert_eq!(read(&dir, "shared.txt"), "common\ntheirs\n", "another session's edit untouched");
    assert_eq!(read(&dir, "plan.md"), "an untracked note\n", "an untracked file untouched");
    assert_eq!(read(&copy, "a.txt"), "one\ntwo\n", "its copy keeps its work");
    assert!(said.iter().any(|t| t.contains(&format!("PUT BACK: #{id}: done")) && t.contains("a.txt, b.txt")), "{said:?}");
    assert!(told(&w, &h, n).iter().any(|t| t.contains("Cue put back these files") && t.contains(copy.to_str().unwrap())), "its session hears it");
    let steps: Vec<String> = desk(&w, &project)["decisions"].as_array().unwrap().iter().filter(|d| d["item_id"] == id).map(|d| d["text"].as_str().unwrap_or("").to_string()).collect();
    assert!(steps.iter().any(|s| s.starts_with(&format!("Put back #{id}'s files")) && s.contains("Put them back")), "a step quoting you: {steps:?}");
}

#[test]
fn a_file_with_lines_not_in_the_items_work_is_refused_unless_your_words_say_to_drop_them() {
    let w = World::new();
    let (dir, project, id, h, copy, lead) = at_work(&w);
    early_edits(&w, &dir, &h, &copy);
    wrote(&w, &h, &dir.join("a.txt"), "one\ntwo\nonly here\n");
    let said = lead_puts_back(&w, &project, &lead, "Put them back", &format!("PUT BACK: #{id} | a.txt, b.txt"));
    assert!(said.iter().any(|t| t.starts_with(&format!("Refused: PUT BACK: #{id}")) && t.contains("only here") && t.contains("Nothing was changed") && t.contains("| drop")), "{said:?}");
    assert_eq!((read(&dir, "a.txt"), read(&dir, "b.txt")), ("one\ntwo\nonly here\n".into(), "bee\nbuzz\n".into()), "all or none: b.txt stays too");
    // "| drop" the lead added on its own: your words don't say so.
    let said = lead_puts_back(&w, &project, &lead, "yes put them back", &format!("PUT BACK: #{id} | a.txt | drop"));
    assert!(said.iter().any(|t| t.contains("don't say to drop them")), "{said:?}");
    assert_eq!(read(&dir, "a.txt"), "one\ntwo\nonly here\n");
    // Your words say to drop them: it goes back.
    let said = lead_puts_back(&w, &project, &lead, "Put them back and drop the extra line", &format!("PUT BACK: #{id} | a.txt | drop"));
    assert!(said.iter().any(|t| t.contains(&format!("PUT BACK: #{id}: done"))), "{said:?}");
    assert_eq!((read(&dir, "a.txt"), read(&dir, "b.txt")), ("one\n".into(), "bee\nbuzz\n".into()), "only the file named");
}

#[test]
fn without_your_yes_nothing_is_put_back() {
    let w = World::new();
    let (dir, project, id, h, copy, lead) = at_work(&w);
    early_edits(&w, &dir, &h, &copy);
    let said = lead_puts_back(&w, &project, &lead, "what are those three files?", &format!("PUT BACK: #{id} | a.txt"));
    assert!(said.iter().any(|t| t.starts_with(&format!("Refused: PUT BACK: #{id}")) && t.contains("only on the user's yes")), "{said:?}");
    let said = lead_puts_back(&w, &project, &lead, "no, don't put them back", &format!("PUT BACK: #{id} | a.txt"));
    assert!(said.iter().any(|t| t.contains("only on the user's yes")), "{said:?}");
    assert_eq!(read(&dir, "a.txt"), "one\ntwo\n");
}

#[test]
fn an_untracked_file_or_another_sessions_edit_is_never_put_back() {
    let w = World::new();
    let (dir, project, id, h, copy, lead) = at_work(&w);
    early_edits(&w, &dir, &h, &copy);
    wrote(&w, &h, &dir.join("plan.md"), "an untracked note\n");
    let said = lead_puts_back(&w, &project, &lead, "Put them back", &format!("PUT BACK: #{id} | a.txt, plan.md"));
    assert!(said.iter().any(|t| t.contains("plan.md isn't on main")), "{said:?}");
    assert_eq!((read(&dir, "a.txt"), read(&dir, "plan.md")), ("one\ntwo\n".into(), "an untracked note\n".into()), "nothing changed");
    std::fs::write(dir.join("shared.txt"), "common\ntheirs\n").unwrap();
    let said = lead_puts_back(&w, &project, &lead, "yes", &format!("PUT BACK: #{id} | shared.txt"));
    assert!(said.iter().any(|t| t.contains("shared.txt wasn't changed there by this item's own session")), "{said:?}");
    assert_eq!(read(&dir, "shared.txt"), "common\ntheirs\n");
}

#[test]
fn the_guard_still_refuses_a_restore_in_the_shared_folder_and_says_what_to_do() {
    let w = World::new();
    let (dir, _, id, h, copy, _) = at_work(&w);
    early_edits(&w, &dir, &h, &copy);
    let mut origin = w.hub().session_origin(&h).unwrap();
    origin.cwd = dir.to_string_lossy().to_string();
    let why = w.hub().copy_guard(&origin, "Bash", &json!({ "command": "git restore a.txt b.txt" })).expect("refused as before");
    assert!(why.contains("works only in its own copy") && why.contains(&format!("PUT BACK: #{id} | <files>")), "{why}");
    assert_eq!(read(&dir, "a.txt"), "one\ntwo\n");
}

#[test]
fn before_its_copy_is_made_its_session_changes_nothing_in_the_shared_folder() {
    let w = World::new();
    let (dir, _, id, h, _, _) = at_work(&w);
    // As when its session wasn't known yet as it went to work: no copy made, none waited for.
    w.hub().write(|st| st.desk.item_mut(&id).unwrap().tree = None);
    let origin = w.hub().session_origin(&h).unwrap();
    let edit = json!({ "file_path": dir.join("a.txt") });
    let why = w.hub().copy_guard(&origin, "Edit", &edit).expect("stopped");
    assert!(why.contains(&format!("Desk item #{id} works in a copy of its own, which isn't ready yet")), "{why}");
    // Its copy couldn't be made: it works in the shared folder, as before.
    w.hub().write(|st| {
        let it = st.desk.item_mut(&id).unwrap();
        (it.tree, it.copy_failed) = (None, true);
    });
    assert!(w.hub().copy_guard(&origin, "Edit", &edit).is_none());
}
