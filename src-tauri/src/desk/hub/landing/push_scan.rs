//! The word check's log, read as git writes it (#1976): here, or on a machine over Cue's link to it, one commit's
//! record at a time (records start with a NUL, as push_check.rs asks git for them), so a log of any size is read
//! whole: nothing is cut at an output limit, nothing waits for all of it to arrive first. A run may take as long as
//! one step of its Desk's checks may (Limits: One step may run); past that it's stopped and says so.
//!
//! On a machine the exit code of git comes last, a record of its own: a link that drops part way through is a
//! failure, never a check that passed on what had arrived.

use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};
use std::time::Duration;

/// How the exit code of git is said on a machine, after a NUL.
const EXIT: &str = "@@cue-exit ";

/// Each record (the text between NULs, empty ones left out) of `git args` in `dir` on `machine` ("" for this Mac)
/// given to `each` as it comes: Ok once git ended well, else why not ("it took too long (over 15 minutes)", git's
/// own last words). A record given before a failure counts for nothing: the caller drops what it found.
pub(crate) fn each_record(machine: &str, dir: &str, args: &[&str], limit: Duration, each: &mut dyn FnMut(&str)) -> Result<(), String> {
    let filters = crate::safe_git::filters_for(machine, dir, args);
    let w = crate::safe_git::words(dir, &filters, args);
    if machine.is_empty() {
        let mut cmd = Command::new(crate::safe_git::git_bin());
        cmd.args(&w[1..]);
        let (code, err, _) = run(cmd, limit, each)?;
        return if code == Some(0) { Ok(()) } else { Err(crate::safe_git::last_words(&err)) };
    }
    let host = crate::machines::get(machine).ok_or_else(|| format!("Cue doesn't know a machine called {machine}"))?.host;
    let script = format!("{}; printf '\\000{EXIT}%s\\n' $?", crate::safe_git::sh_words(&w));
    let mut attempt = || run(crate::machines::ssh_command(&host, &script), limit, each);
    let (mut code, mut err, mut said) = attempt()?;
    // The shared connection not taken yet (ssh's 255 before anything came): once more, as every machine call does.
    if code == Some(255) && said.is_none() {
        std::thread::sleep(Duration::from_millis(400));
        (code, err, said) = attempt()?;
    }
    match said {
        Some(0) => Ok(()),
        Some(n) => Err(format!("git exited {n} there")),
        None => {
            let e = crate::safe_git::last_words(&err);
            Err(if e.is_empty() || code == Some(0) { "the machine's answer ended before git's did".into() } else { e })
        }
    }
}

/// All `git args` says in `dir` on this Mac, however long (a diff to check for words: never cut at an output limit,
/// as plain runs are), within `limit`: its output, or why not.
pub(crate) fn read_whole(dir: &str, args: &[&str], limit: Duration) -> Result<String, String> {
    let mut all = String::new();
    each_record("", dir, args, limit, &mut |part| all.push_str(part))?;
    Ok(all)
}

/// The diff from `from` to `to` in `repo` here, added lines only around each change (-U0), read whole (`read_whole`)
/// for the word check of a landing (#1976), within one step's time of its Desk's checks.
pub(crate) fn diff_whole(repo: &str, from: &str, to: &str) -> Result<String, String> {
    read_whole(repo, &["diff", "-U0", "--no-color", "--no-ext-diff", "--no-textconv", from, to], crate::desk::lands::step_cap())
}

/// `cmd` run, each record of its output given to `each`, stopped after `limit`: its exit code (None when stopped by
/// a signal), its error output, and the exit code a machine said after its last record. Its output is read on a
/// thread of its own, a few records ahead at most, so a run past its limit is left at once, whatever still holds
/// the output open.
fn run(mut cmd: Command, limit: Duration, each: &mut dyn FnMut(&str)) -> Result<(Option<i32>, String, Option<i32>), String> {
    let deadline = std::time::Instant::now() + limit;
    let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let stdout = child.stdout.take().ok_or("no output")?;
    let (tx, records) = std::sync::mpsc::sync_channel::<Result<Vec<u8>, String>>(8);
    std::thread::spawn(move || {
        let mut out = BufReader::with_capacity(1 << 20, stdout);
        loop {
            let mut rec = Vec::new();
            let sent = match out.read_until(0, &mut rec) {
                Ok(0) => break,
                Ok(_) => {
                    if rec.last() == Some(&0) {
                        rec.pop();
                    }
                    rec.is_empty() || tx.send(Ok(rec)).is_ok()
                }
                Err(e) => {
                    let _ = tx.send(Err(e.to_string()));
                    false
                }
            };
            if !sent {
                break;
            }
        }
    });
    let mut stderr = child.stderr.take();
    let errs = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(e) = stderr.as_mut() {
            let _ = e.take(64 << 10).read_to_string(&mut s);
            let _ = std::io::copy(e, &mut std::io::sink());
        }
        s
    });
    let mut said = None;
    loop {
        let why = match records.recv_timeout(deadline.saturating_duration_since(std::time::Instant::now())) {
            Ok(Ok(rec)) => {
                let text = String::from_utf8_lossy(&rec);
                match text.strip_prefix(EXIT) {
                    Some(code) => said = code.trim().parse().ok(),
                    None => each(&text),
                }
                continue;
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            Ok(Err(e)) => e,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => format!("it took too long (over {})", crate::desk::lands::cap_words(limit)),
        };
        // Ended, and left to finish on its own.
        let _ = child.kill();
        std::thread::spawn(move || child.wait());
        return Err(why);
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    Ok((status.code(), errs.join().unwrap_or_default(), said))
}
