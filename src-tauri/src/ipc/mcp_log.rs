//! Each step of a change to a hosted session's MCP server (turned on or off, reconnected, signed in or out), one line
//! each in ~/Library/Logs/Cue/mcp.log (Cue's own folder when CUE_HOME points elsewhere): asked, handed over (to
//! Claude Code here, or to the machine's cue-host), answered or not and how long it took, and the server's state
//! after it. On a machine its cue-host keeps the other side in the session's log (`~/.cue/host/<build>/sessions/
//! <id>/log.jsonl`): the request written to Claude Code's input ("in", naming the server) and its answer ("out",
//! a `control_response` with the same request id), so a switch that stuck can be followed on both (#1530).

/// Above this the log starts again (the one before kept as mcp.log.1).
#[cfg_attr(test, allow(dead_code))] // tests write no file
const CAP: u64 = 2 * 1024 * 1024;

/// One step: `<time> <session> <server> <action> <what happened>`.
pub(crate) fn step(session_id: &str, server: &str, action: &str, what: &str) {
    let line = format!("{} {} {server:?} {action} {what}", crate::send_timing::stamp(crate::clock::now_ms()), session_id.get(..8).unwrap_or(session_id));
    write(&line);
}

#[cfg(test)]
thread_local! {
    static KEPT: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The lines this test thread logged (tests write no file).
#[cfg(test)]
pub(crate) fn kept() -> Vec<String> {
    KEPT.with(|k| k.borrow().clone())
}

fn write(line: &str) {
    #[cfg(test)]
    KEPT.with(|k| k.borrow_mut().push(line.to_string()));
    #[cfg(not(test))]
    {
        use std::io::Write;
        let p = match std::env::var_os("CUE_HOME") {
            Some(_) => crate::server::cue_dir().join("mcp.log"),
            None => std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Library/Logs/Cue/mcp.log"),
        };
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if std::fs::metadata(&p).map(|m| m.len() > CAP).unwrap_or(false) {
            let _ = std::fs::rename(&p, p.with_extension("log.1"));
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
            let _ = writeln!(f, "{line}");
        }
    }
}
