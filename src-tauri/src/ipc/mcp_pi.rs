//! A Pi session's MCP servers (#1712), for the same list a hosted Claude Code session has (ipc/mcp_live.rs). Pi has
//! no MCP of its own: Cue's Pi extension (pi/cue.ts) is its MCP client. It starts the servers Claude Code would run in
//! the session's folder, gives Pi their tools, and says each one's state:
//! - hosted (here or on a machine): on Pi's status line `cue:mcp`, read from Pi's output (hosted/pi.rs). Cue asks with
//!   the extension's command `/cue-mcp {"action": …, "server": …}`, which Pi runs at once, even mid-turn.
//! - a terminal Pi on this Mac: in `pi-mcp/<session>.json` in Cue's folder. Cue asks down the session's connection
//!   (`{"type": "mcp", …}`) and reads the file again once it has changed.
//!
//! It can turn a server off or on (kept in its conversation, so a restart keeps it) and reconnect one. A server on the
//! web that wants a sign-in (#1714) is signed in to by the extension itself, as Claude Code does its own: "sign-in"
//! gives the link to open (in the servers it says, `sign_in`), and the browser ends on the extension's own page at
//! 127.0.0.1, which it hears; from another device, or Pi on another machine, that page is out of the browser's reach, so
//! the address it ended on is pasted back ("signed-in"). Its tokens are Pi's own (never Claude Code's); "sign-out"
//! forgets them.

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

/// `action` on server `server` of Pi session `session_id`: its state once it's done; for
/// "sign-in", its link and whether to paste back where the browser ends (`elsewhere`: see the top).
pub(crate) fn act(h: &Arc<Hub>, session_id: &str, server: &str, action: &str, hosted: bool, elsewhere: bool) -> Result<Value, String> {
    if !matches!(action, "on" | "off" | "reconnect" | "sign-in" | "sign-out") {
        return Err(format!("no such thing to do to an MCP server: {action}"));
    }
    let ask = json!({ "action": action, "server": server });
    let servers = if hosted { ask_hosted(h, session_id, ask)? } else { ask_terminal(h, session_id, server, ask)? };
    if action == "sign-in" {
        return sign_in(&servers, server, elsewhere);
    }
    // One the extension doesn't have was left alone: said, not passed over as done.
    let status = super::mcp_live::status_in(&servers, server).ok_or_else(|| format!("Pi doesn't list {server} any more: Refresh"))?;
    Ok(json!({ "status": status }))
}

/// The address the browser ended on after signing in to `server`, pasted back (see the top): the extension finishes it.
pub(crate) fn signed_in(h: &Arc<Hub>, session_id: &str, server: &str, url: &str, hosted: bool) -> Result<(), String> {
    let ask = json!({ "action": "signed-in", "server": server, "url": url.trim() });
    let servers = if hosted { ask_hosted(h, session_id, ask)? } else { ask_terminal(h, session_id, server, ask)? };
    if let Some(e) = failed(&servers, server) {
        return Err(format!("Pi couldn't finish signing in: {e}"));
    }
    // Signed in only once it's connected with it.
    match super::mcp_live::status_in(&servers, server).as_deref() {
        Some("connected") => Ok(()),
        Some(s) => Err(format!("Pi took the address, but {server} isn't connected yet (it's {s}). Refresh in a moment; if it still isn't, Sign in again")),
        None => Err(format!("Pi doesn't list {server} any more: Refresh")),
    }
}

/// Why the extension's last sign-in to `server` didn't start or finish, if it said.
fn failed(said: &Value, server: &str) -> Option<String> {
    let s = &said["sign_in"];
    (s["server"] == server).then(|| s["error"].as_str().map(str::to_string)).flatten()
}

/// A sign-in's answer for the window, as Claude Code's is (mcp_live.rs `sign_in`): the link, and whether to ask for the
/// address the browser ends on. The extension always waits on its own page, so that's whenever it's out of reach.
fn sign_in(said: &Value, server: &str, elsewhere: bool) -> Result<Value, String> {
    if let Some(e) = failed(said, server) {
        return Err(format!("Pi couldn't start signing in: {e}"));
    }
    match said["sign_in"]["url"].as_str().filter(|_| said["sign_in"]["server"] == server) {
        // Cue opens it, and its opener takes a file too: only a web page is ever given.
        Some(url) if super::settings::is_web(url) => Ok(json!({ "url": url, "paste_back": elsewhere })),
        Some(_) => Err("Pi's sign-in link isn't a web page, so Cue won't open it".into()),
        None => Err("Pi gave no sign-in link: Cue's Pi extension there may be an older one. Restart session".into()),
    }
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
                Some("sign-in") => s["sign_in"]["server"] == server,
                Some("signed-in") => state.as_deref() == Some("connected") || failed(&s, server).is_some(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pi_sign_in_gives_its_link_and_asks_for_the_address_only_when_its_page_is_out_of_reach() {
        let said = json!({ "servers": [], "sign_in": { "server": "web", "url": "https://auth.example/authorize?x=1" } });
        assert_eq!(sign_in(&said, "web", false).unwrap(), json!({ "url": "https://auth.example/authorize?x=1", "paste_back": false }));
        assert_eq!(sign_in(&said, "web", true).unwrap()["paste_back"], true, "another device, or Pi on another machine");
        assert!(sign_in(&said, "other", false).unwrap_err().contains("no sign-in link"), "another server's link is never given");
        assert!(sign_in(&json!({ "servers": [] }), "web", false).is_err(), "an older extension says none");
        for bad in ["file:///etc/passwd", "/Applications/Calculator.app", "javascript:alert(1)"] {
            let said = json!({ "sign_in": { "server": "web", "url": bad } });
            assert!(sign_in(&said, "web", false).unwrap_err().contains("isn't a web page"), "{bad} is never opened");
        }
        let refused = json!({ "sign_in": { "server": "web", "error": "its sign-in didn't register Pi (400)" } });
        assert_eq!(sign_in(&refused, "web", false).unwrap_err(), "Pi couldn't start signing in: its sign-in didn't register Pi (400)");
        assert_eq!(failed(&refused, "web").as_deref(), Some("its sign-in didn't register Pi (400)"));
        assert_eq!(failed(&said, "web"), None);
    }
}
