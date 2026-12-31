//! #1441: Cue's answer to a machine's question goes in one trip that, for an answer saying something, also waits there
//! for the hook to take it and takes it back when nobody does ("lost"), instead of a trip a look. Run here under
//! /bin/sh with a home of its own, as ssh runs it there.

use super::answers::answer_trip;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// A home of its own with ~/.cue/out, named for test `name`.
fn home(name: &str) -> PathBuf {
    let home = std::env::temp_dir().join(format!("cue-answer-trip-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(".cue/out")).unwrap();
    home
}

/// The trip's script run once with the answer file on its input: what it said, and how long it took.
fn trip(home: &Path, script: &str) -> (String, Duration) {
    let began = Instant::now();
    let mut c = Command::new("/bin/sh").arg("-c").arg(script).env("HOME", home).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(b"0123456789abcdef0123456789abcdef\n{\"answer\":1}").unwrap();
    let out = c.wait_with_output().unwrap();
    assert!(out.status.success(), "the trip failed: {out:?}");
    (String::from_utf8_lossy(&out.stdout).trim().to_string(), began.elapsed())
}

#[test]
fn an_answer_nobody_takes_is_taken_back_and_said_lost_in_the_one_trip() {
    let home = home("lost");
    let (said, took) = trip(&home, &answer_trip("7-1", false, true));
    let left: Vec<_> = std::fs::read_dir(home.join(".cue/out")).unwrap().flatten().map(|e| e.file_name()).collect();
    let _ = std::fs::remove_dir_all(&home);
    assert_eq!(said, "lost", "the trip itself says nobody took it");
    assert!(left.is_empty(), "taken back, nothing left behind: {left:?}");
    assert!(took >= Duration::from_secs(3), "it waited there for the hook first: {took:?}");
}

#[test]
fn an_answer_the_hook_takes_while_the_trip_waits_is_never_said_lost() {
    let home = home("taken");
    let f = home.join(".cue/out/7-2.json");
    let hook = {
        let f = f.clone();
        std::thread::spawn(move || {
            let end = Instant::now() + Duration::from_secs(10);
            while !f.exists() && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(50));
            }
            std::thread::sleep(Duration::from_millis(600));
            let _ = std::fs::remove_file(&f);
        })
    };
    let (said, took) = trip(&home, &answer_trip("7-2", false, true));
    hook.join().unwrap();
    let _ = std::fs::remove_dir_all(&home);
    assert_eq!(said, "", "taken: nothing to say");
    assert!(took < Duration::from_secs(4), "the trip ends once it's taken: {took:?}");
}

#[test]
fn an_answer_a_hook_still_waits_for_is_left_for_it() {
    let home = home("waits");
    std::fs::write(home.join(".cue/out/7-3.json.took"), "").unwrap();
    let (said, took) = trip(&home, &answer_trip("7-3", false, true));
    let there = std::fs::read_to_string(home.join(".cue/out/7-3.json")).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&home);
    assert_eq!(said, "");
    assert!(there.ends_with("{\"answer\":1}"), "left for the hook: {there:?}");
    assert!(took < Duration::from_secs(3), "no waiting on a hook that waits: {took:?}");
}

#[test]
fn an_empty_answer_is_written_without_waiting_and_a_later_trip_to_a_hook_gone_writes_nothing() {
    let home = home("empty");
    let (said, took) = trip(&home, &answer_trip("7-4", false, false));
    let there = home.join(".cue/out/7-4.json").exists();
    let (gone, _) = trip(&home, &answer_trip("7-5", true, true));
    let none = !home.join(".cue/out/7-5.json").exists();
    let _ = std::fs::remove_dir_all(&home);
    assert_eq!(said, "");
    assert!(there && took < Duration::from_secs(3), "written at once: {took:?}");
    assert_eq!(gone, "gone", "a later trip to a hook that left says so");
    assert!(none, "and writes nothing");
}
