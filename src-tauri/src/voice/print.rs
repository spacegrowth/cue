//! Only my voice (#1923): hands-free writes down only you, not a TV or someone nearby. `cue-voice enroll` (the
//! Swift helper, voice/) learns your voice once, from a line you read aloud, and keeps its print in Cue's data
//! folder (voiceprint.json, which never leaves the Mac); `cue-voice listen --only-me` then passes on only speech in
//! that voice (talk.rs dictation). Settings → Voice → Hands-free starts it (ipc/terminal.rs voice_enroll, the window's
//! chat/handsfree_voice.js), and can forget the print again.

use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

/// Your voice print, as cue-voice enroll writes it and cue-voice listen reads it.
pub fn print_file() -> std::path::PathBuf {
    crate::server::cue_dir().join("voiceprint.json")
}

/// Whether Cue has learned your voice (its print is there).
pub fn enrolled() -> bool {
    print_file().exists()
}

/// Whether the voice learned was checked for being one voice alone (#1988). One learned before that check may be partly a
/// TV's, and drops what you say (#2059): Settings says to learn it again.
fn checked() -> bool {
    let saved = std::fs::read(print_file()).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok());
    saved.is_some_and(|v| v["checked"] == true)
}

/// Settings' read-only facts about it, put in its `voice` part.
pub fn facts(voice: &mut Value) {
    voice["enrolled"] = enrolled().into();
    voice["voice_checked"] = checked().into();
}

/// Your voice print gone: hands-free writes down whoever it hears again. Not there already is fine.
pub fn forget() -> Result<(), String> {
    match std::fs::remove_file(print_file()) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("Couldn't forget your voice: {e}")),
        _ => Ok(()),
    }
}

/// The learning under way, if any: its turn and its stdin (closing that cancels it; cue-voice saves nothing then).
static ENROLLING: Mutex<Option<(u64, ChildStdin)>> = Mutex::new(None);
static TURN: AtomicU64 = AtomicU64::new(0);

/// cue-voice in its enroll mode; None without it (a Mac without Apple silicon, or a build without cue-voice).
fn command() -> Option<Command> {
    if cfg!(not(target_arch = "aarch64")) {
        return None;
    }
    let mut c = Command::new(super::talk::helper()?);
    c.arg("enroll");
    Some(c)
}

/// Learns your voice: runs `cue-voice enroll`, each JSON line of it handed to `line` ({"status": "loading"},
/// {"status": "room"} while it checks nobody's talking already, {"status": "talking"} while it waits for quiet, {"listening": true, "seconds": 8}, {"level"}, then {"enrolled": true} or {"error"}), until it exits. True once
/// it learned it, false when it was cancelled (`cancel`); its error when it couldn't. One started while another
/// runs cancels that one.
pub fn enroll(mut line: impl FnMut(Value)) -> Result<bool, String> {
    let mut cmd = command().ok_or("Learning your voice needs cue-voice, on a Mac with Apple silicon")?;
    let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    let turn = TURN.fetch_add(1, Ordering::Relaxed) + 1;
    *crate::locking::lock(&ENROLLING, "voice enroll") = child.stdin.take().map(|i| (turn, i));
    let out = child.stdout.take().ok_or("no output from cue-voice")?;
    let (mut learned, mut error) = (false, None);
    for l in BufReader::new(out).lines().map_while(Result::ok) {
        let Ok(v) = serde_json::from_str::<Value>(&l) else { continue };
        learned |= v["enrolled"] == true;
        if let Some(e) = v["error"].as_str() {
            error = Some(e.to_string());
        }
        // Cancelled (or another started since): its last lines, as it quits, aren't the window's to show.
        if current(turn) {
            line(v);
        }
    }
    let ok = child.wait().is_ok_and(|s| s.success());
    let cancelled = {
        let mut slot = crate::locking::lock(&ENROLLING, "voice enroll");
        let ours = slot.as_ref().is_some_and(|(t, _)| *t == turn);
        if ours {
            slot.take();
        }
        !ours
    };
    outcome(learned && ok, cancelled, error)
}

/// Whether the learning started as `turn` is still the one under way.
fn current(turn: u64) -> bool {
    crate::locking::lock(&ENROLLING, "voice enroll").as_ref().is_some_and(|(t, _)| *t == turn)
}

/// What a finished enroll comes to: learned, else cancelled (nothing to say), else why not.
fn outcome(learned: bool, cancelled: bool, error: Option<String>) -> Result<bool, String> {
    match (learned, error) {
        (true, _) => Ok(true),
        (false, Some(e)) => Err(e),
        (false, None) if cancelled => Ok(false),
        (false, None) => Err("It stopped before it learned your voice. Try again.".into()),
    }
}

/// Stop learning: cue-voice enroll's stdin closed, so it quits without saving anything.
pub fn cancel() {
    crate::locking::lock(&ENROLLING, "voice enroll").take();
}

#[cfg(test)]
mod tests {
    use super::{cancel, current, outcome, ENROLLING};
    use std::process::{Command, Stdio};

    #[test]
    fn a_cancelled_or_replaced_enroll_is_no_longer_current_so_its_late_lines_are_dropped() {
        let mut stand_in = Command::new("cat").stdin(Stdio::piped()).stdout(Stdio::null()).spawn().expect("cat");
        *crate::locking::lock(&ENROLLING, "voice enroll") = stand_in.stdin.take().map(|i| (41, i));
        assert!(current(41), "the one under way");
        assert!(!current(40), "one from before it");
        cancel();
        assert!(!current(41), "cancelled: what it says as it quits isn't shown");
        let _ = stand_in.wait();
    }

    #[test]
    fn an_enroll_ends_learned_cancelled_or_with_why_not() {
        assert_eq!(outcome(true, false, None), Ok(true));
        assert_eq!(outcome(false, true, None), Ok(false), "cancelled: nothing to say");
        assert_eq!(outcome(false, false, Some("I didn't hear enough.".into())), Err("I didn't hear enough.".into()));
        assert!(outcome(false, false, None).is_err(), "stopped without a word: said so");
    }
}
