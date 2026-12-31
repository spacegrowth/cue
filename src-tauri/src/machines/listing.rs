//! What Cue reads from each of your machines in one SSH call: the Claude sessions open in a live process
//! there (so it can tell which of its sessions there ended while it wasn't looking).

use std::collections::HashSet;

/// What runs on a machine: the Claude sessions open in a live process there. Only the shell's own commands, never
/// a new process (#1358): on a machine out of processes, a `sed` or `$(…)` that can't start would leave a live
/// session out of the list, and it would be taken for ended.
pub(crate) const LIST: &str = r#"c="${CLAUDE_CONFIG_DIR:-$HOME/.claude}"
echo "__CUE_LIVE__"
for f in "$c"/sessions/*.json; do
  [ -f "$f" ] || continue
  p=${f##*/}
  kill -0 "${p%.json}" 2>/dev/null || continue
  # Claude Code writes these without a final newline: its last line is read all the same.
  while IFS= read -r l || [ -n "$l" ]; do
    case $l in *'"sessionId"'*) i=${l#*'"sessionId"'}; i=${i#*\"}; echo "${i%%\"*}" ;; esac
  done < "$f"
done
exit 0"#;

/// What one read of a machine found.
#[derive(Debug, PartialEq)]
pub enum Reach {
    /// It answered: the Claude sessions running there.
    Live(HashSet<String>),
    /// It answered but couldn't run the check (out of processes or sessions, #1358): what ssh said.
    Busy(String),
    /// It couldn't be reached: the connection refused, the host down or not found, a login it wants.
    Down,
}

/// Read one machine (blocking: an SSH round trip): what runs there, or why that couldn't be told.
pub fn read(host: &str) -> Reach {
    match crate::machines::run(host, LIST) {
        Ok(out) => Reach::Live(live_of(&out)),
        Err(e) if busy(&e) => Reach::Busy(e),
        Err(_) => Reach::Down,
    }
}

/// ssh's words (or the exit code) for a machine that was reached but couldn't start the check: the connection was
/// there, the session or the process it needed wasn't. Anything else, a refusal or a timeout, is out of reach.
pub(crate) fn busy(err: &str) -> bool {
    const BUSY: [&str; 13] = [
        "administratively prohibited",
        "open failed",
        "open refused",
        "session request failed",
        "resource temporarily unavailable",
        "cannot fork",
        "can't fork",
        "fork:",
        "fork failed",
        "too many",
        "cannot allocate memory",
        "kex_exchange_identification",
        "connection reset by peer",
    ];
    let e = err.to_ascii_lowercase();
    // ssh itself fails with 255; any other code was the machine's shell, so the machine was reached.
    BUSY.iter().any(|w| e.contains(w)) || e.strip_prefix("exit ").is_some_and(|c| c != "255" && c != "-1")
}

/// Whether `err`, from starting a session on a machine, means the machine itself couldn't be reached (ssh's own words, or
/// Cue's for them), not that something went wrong on it.
pub(crate) fn out_of_reach(err: &str) -> bool {
    const AWAY: [&str; 9] = ["ssh: ", "can't connect to", "can't reach", "didn't answer", "timed out", "connection closed by", "connection refused", "no route to host", "exit 255"];
    let e = err.to_ascii_lowercase();
    AWAY.iter().any(|w| e.contains(w)) || crate::machines::wants_login(&e)
}

/// The Claude sessions LIST found running.
pub(crate) fn live_of(out: &str) -> HashSet<String> {
    out.split_once("__CUE_LIVE__").map(|(_, l)| l.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_listing_script_gives_one_live_session_per_line() {
        // Two live sessions whose files end without a newline (as Claude Code writes them), and one dead.
        let home = std::env::temp_dir().join(format!("cue-machine-list-{}", std::process::id()));
        std::fs::create_dir_all(home.join("sessions")).unwrap();
        let me = std::process::id();
        std::fs::write(home.join(format!("sessions/{me}.json")), r#"{"pid":1,"sessionId":"L1","cwd":"/tmp"}"#).unwrap();
        std::fs::write(home.join(format!("sessions/{}.json", std::os::unix::process::parent_id())), r#"{"pid":2,"sessionId":"C1","cwd":"/tmp"}"#).unwrap();
        std::fs::write(home.join("sessions/999999.json"), r#"{"pid":3,"sessionId":"DEAD"}"#).unwrap();
        let out = std::process::Command::new("/bin/sh").env("CLAUDE_CONFIG_DIR", &home).env("HOME", &home).env("TMUX_TMPDIR", &home).env_remove("TMUX").args(["-c", LIST]).output().unwrap();
        let out = String::from_utf8_lossy(&out.stdout).to_string();
        assert_eq!(live_of(&out), HashSet::from(["L1".to_string(), "C1".to_string()]), "one id per line, the dead one left out: {out:?}");
        std::fs::remove_dir_all(&home).ok();
    }

    #[test]
    fn a_machine_out_of_processes_is_busy_and_one_that_refuses_is_down() {
        for busy_words in [
            "channel 0: open failed: administratively prohibited: open failed",
            "mux_client_request_session: session request failed: Session open refused by peer",
            "bash: fork: retry: Resource temporarily unavailable",
            "kex_exchange_identification: read: Connection reset by peer",
            "exit 1",
        ] {
            assert!(busy(busy_words), "{busy_words}");
        }
        for down_words in [
            "ssh: connect to host box port 22: Connection refused",
            "ssh: connect to host box port 22: Operation timed out",
            "ssh: connect to host box port 22: Host is down",
            "ssh: Could not resolve hostname box: nodename nor servname provided, or not known",
            "box: Permission denied (publickey).",
            "exit 255",
        ] {
            assert!(!busy(down_words), "{down_words}");
        }
    }
}
