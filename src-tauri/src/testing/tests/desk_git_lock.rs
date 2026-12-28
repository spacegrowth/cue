//! A git lock file left behind (#2055, desk/hub/landing/git_lock.rs): a git that crashed in the project's folder
//! leaves `.git/index.lock`, and every landing stops on it. An old, empty one that no process has open is said on the
//! waiting item in a few words, with one Clear it for you; once cleared, every waiting landing carries on by itself.
//! One in use (new, written to, or open in a process), or one that can't be checked, is never cleared.

use super::desk_commit::{ends, item, routed_with, tick};
use super::desk_spec_copies::{another, copy_of, lead_of, sent_to, subject};
use crate::testing::World;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// The main folder's index lock, made as a crashed git leaves it: empty, `age` old.
fn lock_left(dir: &Path, age: Duration) -> PathBuf {
    let lock = dir.join(".git").join("index.lock");
    let f = std::fs::File::create(&lock).unwrap();
    f.set_modified(SystemTime::now() - age).unwrap();
    lock
}

/// Two items at work in copies of their own, both said DONE while the main folder has a lock: (repo, project, ids).
fn two_waiting(w: &World, age: Duration) -> (PathBuf, String, [String; 2], PathBuf) {
    let (dir, project, id, h) = routed_with(w, |_, _, _| {}, |_, _, _| {});
    let (f, fh) = another(w, &project, "Footer");
    std::fs::write(copy_of(w, &project, "Header jumps").join("a.txt"), "header\n").unwrap();
    std::fs::write(copy_of(w, &project, "Footer").join("b.txt"), "footer\n").unwrap();
    let lock = lock_left(&dir, age);
    ends(w, &h, &format!("Fixed the header.\nDONE: #{id}"));
    ends(w, &fh, &format!("Fixed the footer.\nDONE: #{f}"));
    tick(w);
    (dir, project, [id, f], lock)
}

#[test]
fn an_old_empty_lock_no_process_has_open_is_said_and_one_clear_lands_everything_waiting() {
    let w = World::new();
    let (dir, project, ids, lock) = two_waiting(&w, Duration::from_secs(600));
    for title in ["Header jumps", "Footer"] {
        let it = item(&w, &project, title);
        assert_eq!(it["state"], "finishing", "not landed while the lock is there: {it}");
        assert_eq!(it["finish"]["wait"], crate::desk::hub::landing::git_lock::LEFT_WAIT, "said in a few words: {it}");
        let named = std::fs::canonicalize(it["finish"]["lock"].as_str().unwrap_or_else(|| panic!("no lock named: {it}"))).unwrap();
        assert_eq!(named, std::fs::canonicalize(&lock).unwrap(), "the file to clear: {it}");
    }
    assert!(lock.exists(), "never cleared by Cue on its own");
    // The lead isn't asked per item to find what holds it: the button is yours.
    for _ in 0..4 {
        w.advance(10 * 60_000);
        tick(&w);
    }
    assert!(lock.exists());
    let lead = lead_of(&w, &project);
    let stuck: Vec<String> = sent_to(&w, &lead).into_iter().filter(|t| t.contains("is stuck finishing")).collect();
    assert!(stuck.is_empty(), "{stuck:?}");
    let it = w.hub().desk_item_act(&ids[0], "clear_lock", "").unwrap();
    assert!(!lock.exists(), "your one press cleared it");
    assert_eq!(it.id, ids[0]);
    // Pressed on the other item too (its page was open): nothing left to clear, and no error.
    w.hub().desk_item_act(&ids[1], "clear_lock", "").unwrap();
    tick(&w);
    tick(&w);
    for title in ["Header jumps", "Footer"] {
        let it = item(&w, &project, title);
        assert_eq!(it["state"], "to_check", "landed by itself once cleared: {it}");
        assert!(it["finish"]["lock"].is_null(), "{it}");
    }
    let subjects = [subject(&dir, "HEAD"), subject(&dir, "HEAD~1")];
    assert!(subjects.contains(&format!("Header jumps (#{})", ids[0])) && subjects.contains(&format!("Footer (#{})", ids[1])), "{subjects:?}");
}

#[test]
fn a_new_lock_is_taken_as_in_use_and_never_cleared() {
    let w = World::new();
    let (_, project, ids, lock) = two_waiting(&w, Duration::ZERO);
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "finishing", "{it}");
    assert!(it["finish"]["lock"].is_null(), "not offered to clear: {it}");
    assert_ne!(it["finish"]["wait"], crate::desk::hub::landing::git_lock::LEFT_WAIT, "{it}");
    assert!(w.hub().desk_item_act(&ids[0], "clear_lock", "").is_err(), "refused");
    assert!(lock.exists());
}

#[test]
fn an_old_lock_a_process_has_open_or_one_with_something_in_it_is_never_cleared() {
    let w = World::new();
    let (_, project, ids, lock) = two_waiting(&w, Duration::from_secs(600));
    assert!(item(&w, &project, "Header jumps")["finish"]["lock"].is_string());
    // A git at work keeps it open: this test is that process now.
    let held = std::fs::OpenOptions::new().append(true).open(&lock).unwrap();
    held.set_modified(SystemTime::now() - Duration::from_secs(600)).unwrap();
    assert!(w.hub().desk_item_act(&ids[0], "clear_lock", "").is_err(), "open in a process: refused");
    assert!(lock.exists());
    tick(&w);
    assert!(item(&w, &project, "Header jumps")["finish"]["lock"].is_null(), "no longer offered");
    drop(held);
    // Written to: a git at work on it, not one that crashed before writing.
    std::fs::write(&lock, "DIRC").unwrap();
    std::fs::File::options().write(true).open(&lock).unwrap().set_modified(SystemTime::now() - Duration::from_secs(600)).unwrap();
    assert!(w.hub().desk_item_act(&ids[0], "clear_lock", "").is_err(), "not empty: refused");
    assert!(lock.exists());
}
