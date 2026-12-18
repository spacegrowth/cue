//! A machine whose disk is full (#1716): the hook can't save its event for Cue, and the watcher can't write its stamp.
//! Before, every checked command there (an `ls` too) was refused with "Cue went away while this waited on the user":
//! the hook read its unsaved question as taken by Cue and the stamp, stale on that disk, as Cue gone. Now the session
//! is told the disk is full and goes on its own flow, and the watcher says so for Cue to show on the machine.
//! A folder that can't be written stands in for the full disk: writing there fails the same way.

use super::scripts::{watch_script, SCRIPT};
use super::tests::{Watcher, WATCHERS};
use serde_json::{json, Value};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn home(name: &str) -> PathBuf {
    let home = std::env::temp_dir().join(format!("cue-mh-full-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(".cue/out")).unwrap();
    std::fs::create_dir_all(home.join(".cue/in")).unwrap();
    home
}

fn mode(p: &Path, m: u32) {
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).unwrap();
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()
}

/// The hook run for `event` (`guard`, `permission`) under `harness`, about `cmd`: what it printed, and how long it took.
fn hook(home: &Path, event: &str, harness: &str, cmd: &str) -> (String, Duration) {
    let input = json!({ "session_id": "s1", "cwd": "", "tool_name": "Bash", "tool_input": { "command": cmd } }).to_string();
    let t = Instant::now();
    let mut c = Command::new("/bin/sh").arg("-c").arg(SCRIPT).arg("cue-hook").args([event, harness]).env("HOME", home).env_remove("CUE_HOSTED").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    let out = c.wait_with_output().unwrap();
    (String::from_utf8_lossy(&out.stdout).to_string(), t.elapsed())
}

#[test]
fn on_a_full_disk_a_command_is_never_refused_as_cue_gone_and_a_claude_session_is_told_the_disk_is_full() {
    let home = home("hook");
    // Cue watched it before the disk filled: a run of Cue named, and the stamp the watcher can't renew any more.
    std::fs::write(home.join(".cue/run-mac"), "1-2\n").unwrap();
    std::fs::write(home.join(".cue/watching"), format!("{}\n", now() - 900)).unwrap();
    mode(&home.join(".cue/in"), 0o500);
    let (out, took) = hook(&home, "guard", "claude", "ls");
    let got: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out:?}"));
    assert_ne!(got["hookSpecificOutput"]["permissionDecision"], "deny", "never refused: {got}");
    assert!(!out.contains(crate::hook::LOST), "not \"Cue went away\": {out}");
    assert!(got["systemMessage"].as_str().is_some_and(|m| m.contains("disk is full")), "you see why: {got}");
    assert!(got["hookSpecificOutput"]["additionalContext"].as_str().is_some_and(|m| m.contains("disk is full")), "the agent is told: {got}");
    assert!(took < Duration::from_secs(3), "at once: {took:?}");
    // The stamp still fresh (the disk filled a moment ago): no ten-minute wait on a question Cue never got.
    std::fs::write(home.join(".cue/watching"), format!("{}\n", now())).unwrap();
    for (event, harness) in [("guard", "claude"), ("guard", "codex"), ("permission", "claude")] {
        let (out, took) = hook(&home, event, harness, "git push");
        assert!(took < Duration::from_secs(3), "{event} {harness}: at once, not waiting on Cue: {took:?}");
        assert!(!out.contains("deny"), "{event} {harness}: never refused: {out}");
        // Codex is given nothing it may not read; a permission goes on to the agent's own ask.
        if (event, harness) != ("guard", "claude") {
            assert_eq!(out, "", "{event} {harness}");
        }
    }
    mode(&home.join(".cue/in"), 0o700);
    assert_eq!(std::fs::read_dir(home.join(".cue/in")).unwrap().count(), 0, "nothing half written left behind");
    let _ = std::fs::remove_dir_all(&home);
}

/// The watcher's lines until `n` have come (or 10 seconds).
fn lines(w: &mut Watcher, n: usize) -> Vec<String> {
    let rx = w.lines();
    let mut got = Vec::new();
    let end = Instant::now() + Duration::from_secs(10);
    while got.len() < n {
        let Ok((l, _)) = rx.recv_timeout(end.saturating_duration_since(Instant::now())) else { break };
        got.push(l);
    }
    got
}

#[test]
fn on_a_full_disk_the_watcher_says_so_before_its_beat_and_when_it_cant_start() {
    let _turn = WATCHERS.lock().unwrap_or_else(|e| e.into_inner());
    let home = home("watch");
    // Space: beats alone. It has recorded itself, in a file of its own that can still be written below.
    let mut w = Watcher::start(&watch_script(), &home, Stdio::piped());
    let got = lines(&mut w, 1);
    drop(w);
    assert_eq!(got, ["@@hb"]);
    // Nothing new can be made in ~/.cue, so its stamp can't be written (each one is written aside first, under the
    // watcher's own pid, #1721): each beat says the disk is full first.
    mode(&home.join(".cue"), 0o500);
    let mut w = Watcher::start(&watch_script(), &home, Stdio::piped());
    let got = lines(&mut w, 2);
    drop(w);
    mode(&home.join(".cue"), 0o700);
    assert_eq!(got, ["@@full", "@@hb"], "the disk full, then alive");
    // Space again: beats alone.
    let mut w = Watcher::start(&watch_script(), &home, Stdio::piped());
    let got = lines(&mut w, 1);
    drop(w);
    assert_eq!(got, ["@@hb"]);
    // Nothing in ~/.cue can be written: it can't record itself, says so and leaves (Cue tries again in a while).
    for f in std::fs::read_dir(home.join(".cue")).unwrap().flatten() {
        if f.file_name().to_string_lossy().starts_with("watcher-") {
            std::fs::remove_file(f.path()).unwrap();
        }
    }
    mode(&home.join(".cue"), 0o500);
    let t = Instant::now();
    let mut w = Watcher::start(&watch_script(), &home, Stdio::piped());
    let got = lines(&mut w, 2);
    let _ = w.0.wait();
    mode(&home.join(".cue"), 0o700);
    assert_eq!(got, ["@@full"], "said, and it ended");
    assert!(t.elapsed() < Duration::from_secs(5));
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn cue_keeps_a_machines_full_disk_until_it_has_space_again() {
    let name = format!("full-disk-test-{}", std::process::id());
    super::watch::set_disk_full(&name, true);
    assert!(super::disk_full().contains(&name));
    super::watch::set_disk_full(&name, false);
    assert!(!super::disk_full().contains(&name));
}
