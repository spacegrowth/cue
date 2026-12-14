//! Whether a drafted loop is ready to start (docs/cue-loops.md §8.14): its check, run once in its folder after its
//! setup, said as ready or as what's wrong. A check that runs and fails is ready (that's what the loop works on); one
//! that can't run (a file or folder that isn't there, a command your shell doesn't know, one that never finishes) is
//! not, and the loop isn't started. A draft found ready is remembered for a while, so the Start that follows a
//! "Check again" doesn't run its setup and check a second time.

use crate::loop_check::Checked;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long a ready answer holds: past this, Start checks again.
const READY_FOR: Duration = Duration::from_secs(15 * 60);

static READIED: Mutex<Option<HashMap<String, (Instant, Ready)>>> = Mutex::new(None);

/// What a ready pass found, as the run keeps it (db `Run.setup`, `Run.ready`): each setup step, run or skipped, and
/// what its check said.
#[derive(Clone, Debug, Default)]
pub(crate) struct Ready {
    pub steps: Vec<crate::db::SetupStep>,
    pub said: String,
}

/// The key a draft is remembered by: the chat it's in and the draft as written.
pub(super) fn key(session_id: &str, draft: &serde_json::Value) -> String {
    format!("{session_id}\n{draft}")
}

/// Draft `key` was found ready just now, as `ready` says.
pub(super) fn remember(key: String, ready: Ready) {
    crate::locking::lock(&READIED, "ready drafts").get_or_insert_with(HashMap::new).insert(key, (Instant::now(), ready));
}

/// Draft `key` was found ready in the last READY_FOR, taken (one Start uses it): what that pass found.
pub(super) fn take(key: &str) -> Option<Ready> {
    let mut held = crate::locking::lock(&READIED, "ready drafts");
    held.as_mut().and_then(|m| m.remove(key)).filter(|(at, _)| at.elapsed() < READY_FOR).map(|(_, r)| r)
}

/// What the check said, judged: Ok(what to show as ready) or Err(what's wrong, in plain words). `folder` is where it
/// ran; a path inside it is said relative to it.
pub(super) fn judge(c: &Checked, folder: &str) -> Result<String, String> {
    if c.pass() {
        return Ok("its check passes now.".into());
    }
    // Which of the two (#1685): ended at its limit (the loop's time, said with what to change), or never started.
    let Some(code) = c.exit else {
        return Err(match c.ended_at_limit_ms {
            0 => format!("its check couldn't start: {}", c.tail.lines().last().unwrap_or("it didn't say why").trim()),
            ms => format!("its check was still running after {} minutes, the limit Cue gives it (the loop's time limit). Give the loop more time under Edit → Gives up at, or a quicker check", ms / 60_000),
        });
    };
    // A shell's own "no such file" carried on from counts only when nothing came after it: a check that reads a file
    // its loop's rounds write (`wc -l < work/x.count`, #1524) said the file's missing, then went on and said its own.
    let lines: Vec<&str> = c.tail.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let last = lines.len().saturating_sub(1);
    if let Some(what) = lines.iter().enumerate().rev().find_map(|(i, l)| missing(l, folder).filter(|_| i == last || !shell_path_line(l))) {
        return Err(what);
    }
    match code {
        126 => return Err("its check isn't something Cue can run (not executable)".into()),
        127 => return Err("its check names a command your shell doesn't know".into()),
        _ => {}
    }
    let failing = c.failed.map(|n| format!(", {n} failing")).unwrap_or_default();
    Ok(format!("its check runs and fails now (exit {code}{failing}): that's what the loop works on."))
}

/// What one line of a check's output says is missing, if it says so: "<path> not found", or the command or module.
/// The shapes zsh, bash/sh, python and node write.
fn missing(line: &str, folder: &str) -> Option<String> {
    let l = line.trim();
    let quoted = |after: &str| l.split_once(after).and_then(|(_, r)| r.split(['\'', '"']).nth(1)).map(str::to_string);
    // python3: can't open file '/x/score.py': [Errno 2] No such file or directory
    if let Some(p) = quoted("can't open file ") {
        return Some(format!("{} not found", rel(&p, folder)));
    }
    // node: Error: Cannot find module '/x/run.js'
    if let Some(p) = quoted("Cannot find module ") {
        return Some(format!("{} not found", rel(&p, folder)));
    }
    // ModuleNotFoundError: No module named 'pandas'
    if let Some(m) = quoted("No module named ") {
        return Some(format!("the Python module {m} isn't installed"));
    }
    // zsh: cd: no such file or directory: scripts/x   ·   zsh: command not found: foo
    if let Some((_, p)) = l.split_once("no such file or directory: ") {
        return Some(format!("{} not found", rel(p.trim(), folder)));
    }
    if let Some((_, w)) = l.split_once("command not found: ") {
        return Some(format!("{} isn't a command your shell knows", w.trim()));
    }
    // bash: line 1: cd: scripts/x: No such file or directory   ·   bash: foo: command not found
    let before = |tail: &str| l.strip_suffix(tail).and_then(|r| r.rsplit(": ").next()).map(str::trim).filter(|p| !p.is_empty());
    if let Some(p) = before(": No such file or directory") {
        return Some(format!("{} not found", rel(p, folder)));
    }
    before(": command not found").map(|w| format!("{w} isn't a command your shell knows"))
}

/// Whether `line` is the shell saying a path isn't there (zsh's "no such file or directory: x", bash's "x: No such
/// file or directory"), not a program it ran saying so (python's "can't open file", node's "Cannot find module").
fn shell_path_line(line: &str) -> bool {
    !line.contains("can't open file ") && (line.contains("no such file or directory: ") || line.ends_with(": No such file or directory"))
}

/// `p` relative to `folder` when it's inside it (as written, or as the system resolves it: /tmp is /private/tmp).
fn rel(p: &str, folder: &str) -> String {
    let real = std::fs::canonicalize(folder).map(|r| r.to_string_lossy().to_string()).unwrap_or_default();
    [folder, real.as_str()]
        .iter()
        .filter(|f| !f.is_empty())
        .find_map(|f| p.strip_prefix(f.trim_end_matches('/')).and_then(|r| r.strip_prefix('/')).filter(|r| !r.is_empty()))
        .unwrap_or(p)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::{judge, missing};
    use crate::loop_check::Checked;

    #[test]
    fn a_check_that_never_finished_says_which_reason_and_the_limit() {
        let ended = Checked { exit: None, tail: "Building 812/1630\n[Cue ended it: still running after 45 minutes]".into(), ended_at_limit_ms: 45 * 60_000, ..Default::default() };
        let why = judge(&ended, "/w/proj").unwrap_err();
        assert!(why.starts_with("its check was still running after 45 minutes") && why.contains("Gives up at"), "{why}");
        let never = Checked { exit: None, tail: "couldn't run it in /w/proj: No such file or directory".into(), ..Default::default() };
        assert_eq!(judge(&never, "/w/proj").unwrap_err(), "its check couldn't start: couldn't run it in /w/proj: No such file or directory");
    }

    fn said(exit: Option<i32>, tail: &str) -> Result<String, String> {
        judge(&Checked { exit, tail: tail.into(), ..Default::default() }, "/w/proj")
    }

    #[test]
    fn a_missing_path_is_said_relative_to_the_folder_in_each_shells_words() {
        let f = "/w/proj";
        assert_eq!(missing("cd:cd:1: no such file or directory: scripts/uptrend-loop", f).unwrap(), "scripts/uptrend-loop not found");
        assert_eq!(missing("bash: line 1: cd: scripts/uptrend-loop: No such file or directory", f).unwrap(), "scripts/uptrend-loop not found");
        assert_eq!(missing("/opt/python3: can't open file '/w/proj/score.py': [Errno 2] No such file or directory", f).unwrap(), "score.py not found");
        assert_eq!(missing("Error: Cannot find module '/w/proj/run.mjs'", f).unwrap(), "run.mjs not found");
        assert_eq!(missing("ModuleNotFoundError: No module named 'pandas'", f).unwrap(), "the Python module pandas isn't installed");
        assert_eq!(missing("zsh:1: command not found: pytest", f).unwrap(), "pytest isn't a command your shell knows");
        assert_eq!(missing("bash: pytest: command not found", f).unwrap(), "pytest isn't a command your shell knows");
        assert_eq!(missing("FAILED test_x.py::test_a - assert 1 == 2", f), None);
    }

    #[test]
    fn a_check_that_runs_red_is_ready_and_one_that_cant_run_is_not() {
        assert_eq!(said(Some(0), "ok").unwrap(), "its check passes now.");
        assert!(said(Some(1), "1 failed, 3 passed").unwrap().starts_with("its check runs and fails now (exit 1"));
        assert_eq!(said(Some(1), "cd:cd:1: no such file or directory: scripts/uptrend-loop").unwrap_err(), "scripts/uptrend-loop not found");
        assert_eq!(said(None, "").unwrap_err(), "its check couldn't start: it didn't say why");
        assert!(said(Some(127), "something odd").unwrap_err().contains("doesn't know"));
    }

    // #1524: a check that reads a file its loop's rounds write (the count of messages sent) is ready before the first
    // round: the shell says the file isn't there, then the check goes on and says its own. One that stops at a missing
    // path still isn't.
    #[test]
    fn a_check_that_goes_on_past_a_missing_file_is_ready() {
        let tail = "zsh:2: no such file or directory: work/inbox-hi-test.count\n0 of 5 sent\n";
        assert!(said(Some(1), tail).unwrap().starts_with("its check runs and fails now (exit 1"));
        let bash = "bash: line 1: work/inbox-hi-test.count: No such file or directory\n0 of 5 sent";
        assert!(said(Some(1), bash).is_ok());
        assert_eq!(said(Some(1), "zsh:1: no such file or directory: scripts/score.sh\n\n").unwrap_err(), "scripts/score.sh not found");
        assert_eq!(said(Some(1), "bash: line 1: cd: scripts/x: No such file or directory").unwrap_err(), "scripts/x not found");
        // A program saying what it can't find stays fatal, whatever follows it.
        assert_eq!(said(Some(1), "Error: Cannot find module '/w/proj/run.mjs'\nRequire stack:\nNode.js v22").unwrap_err(), "run.mjs not found");
    }
}
