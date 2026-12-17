//! A Pi session's MCP servers (#1712), for the same list a hosted Claude Code session has (ipc/mcp_live.rs). Pi has
//! no MCP of its own: Cue's Pi extension (pi/cue.ts) is its MCP client. It starts the servers Claude Code would run in
//! the session's folder, gives Pi their tools, and says each one's state:
//! - hosted (here or on a machine): on Pi's status line `cue:mcp`, read from Pi's output (hosted/pi.rs). Cue asks with
//!   the extension's command `/cue-mcp {"action": …, "server": …}`, which Pi runs at once, even mid-turn.
//! - a terminal Pi on this Mac: in `pi-mcp/<session>.json` in Cue's folder. Cue asks down the session's connection
//!   (`{"type": "mcp", …}`) and reads the file again once it has changed.
//!
//! It can turn a server off or on (kept in its conversation, so a restart keeps it) and reconnect one; it can't sign in
//! (a server's sign-in is Claude Code's own), so a server that wants one says so.

use crate::hub::Hub;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long a terminal Pi gets to say a server's new state.
const SETTLE: Duration = Duration::from_secs(15);

/// Where a terminal Pi on this Mac leaves its servers' state (pi/cue.ts `MCP_STATE_DIR`).
pub(crate) fn state_path(session_id: &str) -> PathBuf {
    crate::server::cue_dir().join("pi-mcp").join(format!("{session_id}.json"))
}

fn read_state(session_id: &str) -> Option<Value> {
    std::fs::read_to_string(state_path(session_id)).ok().and_then(|t| serde_json::from_str(&t).ok())
}

/// The servers of Pi session `session_id`, as its extension last said them: `{ "servers": [...] }`.
pub(crate) fn live(h: &Arc<Hub>, session_id: &str, hosted: bool) -> Result<Value, String> {
    let mut v = if hosted {
        ask_hosted(h, session_id, json!({ "action": "status" }))?
    } else {
        let s = read_state(session_id).ok_or("Pi hasn't said its MCP servers: Cue's Pi extension there may be an older one. Restart session")?;
        json!({ "servers": s["servers"] })
    };
    v["pinned"] = json!(false);
    v["agent"] = json!("pi");
    Ok(v)
}

/// `action` on server `server` of Pi session `session_id`: its state once it's done (null when it isn't listed).
pub(crate) fn act(h: &Arc<Hub>, session_id: &str, server: &str, action: &str, hosted: bool) -> Result<Value, String> {
    if !matches!(action, "on" | "off" | "reconnect") {
        return Err("Pi can't sign in to an MCP server or out of one: its sign-in is Claude Code's. Sign in from a Claude session".into());
    }
    let ask = json!({ "action": action, "server": server });
    let servers = if hosted { ask_hosted(h, session_id, ask)? } else { ask_terminal(h, session_id, server, ask)? };
    Ok(json!({ "status": super::mcp_live::status_in(&servers, server) }))
}

/// A hosted Pi asked through its extension's command: the servers as it said them.
fn ask_hosted(h: &Arc<Hub>, session_id: &str, ask: Value) -> Result<Value, String> {
    if !h.hosted().running(session_id) {
        return Err("it's paused: send it a message to start it again".into());
    }
    h.hosted().control(session_id, json!({ "type": "cue_mcp", "ask": ask })).map_err(|e| plain(&e))
}

/// A terminal Pi asked down its connection: the servers once its file says the change (or after `SETTLE`).
fn ask_terminal(h: &Arc<Hub>, session_id: &str, server: &str, ask: Value) -> Result<Value, String> {
    let before = read_state(session_id).map(|s| s["at_ms"].clone());
    let mut msg = ask.clone();
    msg["type"] = json!("mcp");
    if !h.tell_listening(session_id, msg) {
        return Err("Pi isn't connected to Cue: is it still running?".into());
    }
    let since = Instant::now();
    loop {
        if let Some(s) = read_state(session_id) {
            let state = super::mcp_live::status_in(&s, server);
            let settled = match ask["action"].as_str() {
                Some("off") => state.as_deref() == Some("disabled"),
                _ => state.as_deref() != Some("pending") && state.as_deref() != Some("disabled"),
            };
            if (Some(&s["at_ms"]) != before.as_ref() && settled) || since.elapsed() > SETTLE {
                return Ok(s);
            }
        }
        if since.elapsed() > SETTLE {
            return Err("Pi didn't say its MCP servers in 15 s. Refresh in a moment".into());
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

/// Why an ask wasn't done, with what to do about it.
fn plain(e: &str) -> String {
    if e.starts_with("no answer in") {
        return format!("Pi gave {e}: it may still be connecting. Refresh in a moment; if it hasn't changed, Restart session");
    }
    if e == "it ended before answering" {
        return "Pi ended before answering: send the session a message to start it again".into();
    }
    e.to_string()
}
