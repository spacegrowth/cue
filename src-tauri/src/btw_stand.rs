//! Tests: what a session's agent writes when By the way asks it, played to Cue's own reading of it (#1745), so a
//! World test goes through the window's ask, the reading of the reply and the log line, with no agent running.
//! Kept per session id, so tests running side by side never meet.

use super::{Answer, Asked};
use std::sync::Mutex;

/// What the agent of one session does when asked.
#[derive(Clone)]
pub enum Plays {
    /// Claude Code or Pi: what it writes to its output and its error output, and the limit Cue ended it at if it ran
    /// out of time.
    Wrote { stdout: String, stderr: String, too_long: Option<u64> },
    /// Codex: its app server, a /bin/sh script reading Cue's requests, given `secs` for the whole ask.
    AppServer { script: String, secs: u64 },
}

static PLAYS: Mutex<Vec<(String, Plays)>> = Mutex::new(Vec::new());

/// Session `session_id`'s agent does `p` from now on when asked.
pub fn plays(session_id: &str, p: Plays) {
    let mut all = crate::locking::lock(&PLAYS, "btw: stand-ins");
    all.retain(|(s, _)| s != session_id);
    all.push((session_id.to_string(), p));
}

/// The answer `origin`'s stand-in gives, read as the real agent's would be; None when it has none.
pub(super) fn answer(origin: &crate::model::Origin, prompt: &str) -> Option<Result<Answer, String>> {
    let p = crate::locking::lock(&PLAYS, "btw: stand-ins").iter().find(|(s, _)| *s == origin.session_id).map(|(_, p)| p.clone());
    Some(match p? {
        Plays::Wrote { stdout, stderr, too_long } => {
            use std::os::unix::process::ExitStatusExt;
            let a = Asked { out: std::process::Output { status: std::process::ExitStatus::from_raw(0), stdout: stdout.into_bytes(), stderr: stderr.into_bytes() }, too_long };
            if origin.harness == "pi" { super::pi_reply(&a) } else { super::reply_full(&a) }
        }
        Plays::AppServer { script, secs } => {
            let mut c = std::process::Command::new("/bin/sh");
            c.args(["-c", &script]);
            super::codex::ask_with(c, &origin.session_id, prompt, secs)
        }
    })
}
