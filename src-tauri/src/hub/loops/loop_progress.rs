//! What a drafted loop's Start (or Check again) is running right now (#1685): which setup step or its check, the
//! command, since when, and what it has written so far. The card asks for it while its Start waits, so a check that
//! takes many minutes (a cold build, a full test run) shows what it's doing instead of a bare "Checking…".

use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;

/// The most of a command's output kept for the card (its end).
const KEEP_BYTES: usize = 32 * 1024;
/// The last this many lines go to the card.
const TAIL_LINES: usize = 60;

/// One draft's pass, by the chat it's in (one Start or Check again per chat at a time: loop_decisions::Claim).
struct Pass {
    /// "Setup step 1 of 2", "Its check".
    what: String,
    why: String,
    cmd: String,
    started_ms: u64,
    out: Vec<u8>,
}

static NOW: Mutex<Option<HashMap<String, Pass>>> = Mutex::new(None);

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Chat `sid`'s draft is running `cmd` now, as `what` (its output so far starts empty).
pub(super) fn begin(sid: &str, what: String, why: String, cmd: &str) {
    let pass = Pass { what, why, cmd: cmd.to_string(), started_ms: now_ms(), out: vec![] };
    crate::locking::lock(&NOW, "draft progress").get_or_insert_with(HashMap::new).insert(sid.to_string(), pass);
}

/// More of what chat `sid`'s running command wrote.
pub(super) fn seen(sid: &str, bytes: &[u8]) {
    let mut held = crate::locking::lock(&NOW, "draft progress");
    if let Some(p) = held.as_mut().and_then(|m| m.get_mut(sid)) {
        p.out.extend_from_slice(bytes);
        if p.out.len() > 2 * KEEP_BYTES {
            p.out.drain(..p.out.len() - KEEP_BYTES);
        }
    }
}

/// Chat `sid`'s pass is over (it started, or stopped on what's wrong).
pub(super) fn end(sid: &str) {
    if let Some(m) = crate::locking::lock(&NOW, "draft progress").as_mut() {
        m.remove(sid);
    }
}

/// What chat `sid`'s draft is running now: `{ what, why, cmd, started_ms, tail }`, or null when nothing is.
pub(crate) fn of(sid: &str) -> Value {
    let held = crate::locking::lock(&NOW, "draft progress");
    let Some(p) = held.as_ref().and_then(|m| m.get(sid)) else { return Value::Null };
    let text = String::from_utf8_lossy(&p.out);
    // A progress bar redraws its line with \r: only what it says last.
    let lines: Vec<&str> = text.lines().map(|l| l.rsplit('\r').next().unwrap_or(l)).filter(|l| !l.trim().is_empty()).collect();
    let tail = lines[lines.len().saturating_sub(TAIL_LINES)..].join("\n");
    json!({ "what": p.what, "why": p.why, "cmd": p.cmd, "started_ms": p.started_ms, "tail": tail })
}

/// Ends chat `sid`'s pass when dropped: an early return or a panic never leaves a stale "running".
pub(super) struct Ending(pub String);

impl Drop for Ending {
    fn drop(&mut self) {
        end(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pass_says_what_runs_and_its_latest_output_until_it_ends() {
        let sid = "progress-test-sid";
        assert!(of(sid).is_null());
        {
            let _end = Ending(sid.into());
            begin(sid, "Its check".into(), String::new(), "tests/run.sh unit");
            seen(sid, b"Compiling cue\r 10%\r 55%\n\nrunning 3 tests\n");
            let v = of(sid);
            assert_eq!(v["what"], "Its check");
            assert_eq!(v["cmd"], "tests/run.sh unit");
            assert_eq!(v["tail"], " 55%\nrunning 3 tests");
            assert!(v["started_ms"].as_u64().unwrap() > 0);
        }
        assert!(of(sid).is_null());
    }
}
