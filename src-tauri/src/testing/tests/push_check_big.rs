//! The word check on an item's own commits when they're big (#1976): seven commits, about 46,000 lines and 12.7 MB of
//! stored test data, read whole and in time, here and on a machine, a word in the very last line found as surely as
//! one in the first; a machine's answer that stops part way, or a read past the Desk's step limit, never passes.

use crate::desk::hub::landing::push_check::{hits, own_allowed_words};
use crate::machines;
use crate::testing::{FakeSsh, World, RUNS_IT};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").args(args).current_dir(dir).env("GIT_CONFIG_NOSYSTEM", "1").output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Commits, lines and bytes, as the item that couldn't land had them.
const COMMITS: usize = 7;
const LINES: usize = 46_000;
const BYTES: usize = 12_700_000;

/// A repository with a bare "remote" beside it (nothing leaves the machine), its start pushed, then a branch of
/// COMMITS commits adding LINES lines of plain rows, BYTES in all, the last line of the last file being `last`.
/// The folder, the start, and its root to remove.
fn big_repo(root: &Path, last: &str) -> (PathBuf, String) {
    let _ = std::fs::remove_dir_all(root);
    let (dir, bare) = (root.join("work"), root.join("remote.git"));
    std::fs::create_dir_all(&dir).unwrap();
    git(root, &["init", "-q", "--bare", "-b", "main", bare.to_str().unwrap()]);
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["config", "user.name", "Tester"]);
    git(&dir, &["config", "user.email", "tester@example.com"]);
    git(&dir, &["remote", "add", "origin", bare.to_str().unwrap()]);
    std::fs::write(dir.join("README"), "start\n").unwrap();
    git(&dir, &["add", "README"]);
    git(&dir, &["-c", "commit.gpgsign=false", "commit", "-q", "-m", "start"]);
    git(&dir, &["push", "-q", "-u", "origin", "main"]);
    let start = git(&dir, &["rev-parse", "HEAD"]);
    git(&dir, &["switch", "-q", "-c", "desk/1"]);
    let per = LINES / COMMITS;
    let width = BYTES.div_ceil(LINES) - 1;
    std::fs::create_dir_all(dir.join("data")).unwrap();
    for c in 0..COMMITS {
        let mut text = String::with_capacity(per * (width + 1));
        for i in 0..per {
            let head = format!("row {c}-{i}: ");
            let line = if c == COMMITS - 1 && i == per - 1 { format!("{head}{last}") } else { head };
            text.push_str(&format!("{line:-<width$}\n"));
        }
        let file = format!("data/sample-{c}.txt");
        std::fs::write(dir.join(&file), text).unwrap();
        git(&dir, &["add", &file]);
        git(&dir, &["-c", "commit.gpgsign=false", "commit", "-q", "-m", &format!("Stored test data, part {}", c + 1)]);
    }
    (dir, start)
}

fn words() -> Vec<String> {
    vec!["Zorblax".into(), "quuxcorp".into()]
}

/// How big the diff the check reads really is: at least the size that timed out.
fn diff_size(dir: &Path, start: &str) -> (usize, usize) {
    let out = Command::new("git").args(["log", "-p", "-U0", "--format=", &format!("{start}..desk/1")]).current_dir(dir).output().unwrap();
    let added = out.stdout.split(|b| *b == b'\n').filter(|l| l.starts_with(b"+") && !l.starts_with(b"+++")).count();
    (out.stdout.len(), added)
}

#[test]
fn a_big_items_own_commits_are_read_whole_here_in_time() {
    let root = std::env::temp_dir().join(format!("cue-push-big-here-{}", std::process::id()));
    let (dir, start) = big_repo(&root, "quuxcorp at the very end");
    let d = dir.to_str().unwrap();
    let (bytes, lines) = diff_size(&dir, &start);
    assert!(bytes >= BYTES && lines >= LINES - COMMITS, "the diff is as big as the one that timed out: {bytes} bytes, {lines} lines");
    let t = Instant::now();
    let said = own_allowed_words("", d, &words(), "origin", &start, "desk/1").unwrap_err();
    let took = t.elapsed();
    assert!(said.starts_with("Not landed: words") && said.contains("data/sample-6.txt line 6571") && said.contains("quuxcorp"), "the last line of the last commit is read: {said}");
    assert!(took < Duration::from_secs(60), "well inside the 15-minute step limit: {took:?}");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_big_clean_item_passes_here() {
    let root = std::env::temp_dir().join(format!("cue-push-big-clean-{}", std::process::id()));
    let (dir, start) = big_repo(&root, "nothing to see");
    assert_eq!(own_allowed_words("", dir.to_str().unwrap(), &words(), "origin", &start, "desk/1"), Ok(()));
    let _ = std::fs::remove_dir_all(root);
}

/// A machine that runs what Cue sends it, with the big repository in its home.
fn on_machine(host: &str, last: &str) -> (World, FakeSsh, PathBuf, String) {
    let w = World::new();
    let ssh = FakeSsh::new();
    ssh.host(host, RUNS_IT);
    let (dir, start) = big_repo(&ssh.home(host).join("repo"), last);
    machines::add(host, "").unwrap();
    (w, ssh, dir, start)
}

#[test]
fn a_big_items_own_commits_are_read_whole_on_a_machine() {
    let (_w, _ssh, dir, start) = on_machine("big-box", "a Zorblax note");
    let t = Instant::now();
    let said = own_allowed_words("big-box", dir.to_str().unwrap(), &words(), "origin", &start, "desk/1").unwrap_err();
    let took = t.elapsed();
    assert!(said.contains("data/sample-6.txt line 6571") && said.contains("Zorblax"), "{said}");
    assert!(took < Duration::from_secs(60), "the 20-second cap it hit is gone, well inside the step limit: {took:?}");
}

#[test]
fn a_machines_answer_that_stops_part_way_never_passes() {
    let (_w, ssh, dir, _start) = on_machine("cut-box", "a Zorblax note");
    // The link drops after the first megabyte: what came was clean, but the rest was never read.
    ssh.host("cut-box", &format!("( {} ) | head -c 1000000", RUNS_IT.replacen("exec ", "", 1)));
    let said = hits("cut-box", dir.to_str().unwrap(), "origin", "desk/1", &words()).unwrap_err();
    assert!(said.contains("ended before"), "{said}");
}

#[test]
fn a_read_past_the_desks_step_limit_is_stopped_and_says_so() {
    let (_w, ssh, dir, start) = on_machine("slow-box", "fine");
    ssh.host("slow-box", &format!("case \"$1\" in *\"'log'\"*) sleep 30 ;; esac\n{RUNS_IT}"));
    crate::desk::lands::TEST_STEP_CAP.with(|c| c.set(Some(Duration::from_secs(1))));
    let t = Instant::now();
    let said = own_allowed_words("slow-box", dir.to_str().unwrap(), &words(), "origin", &start, "desk/1");
    crate::desk::lands::TEST_STEP_CAP.with(|c| c.set(None));
    let said = said.unwrap_err();
    assert!(said.contains("couldn't read its commits") && said.contains("took too long (over 1s)"), "{said}");
    assert!(t.elapsed() < Duration::from_secs(10), "stopped at the limit, not left to run: {:?}", t.elapsed());
}
