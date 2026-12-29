//! A hosted Codex session's MCP servers, for the same list a hosted Claude Code session has (ipc/mcp_live.rs), asked
//! of Codex's own app server (hosted/codex.rs `control`):
//! - the list: `mcpServerStatus/list` for the conversation, each server's connection state, its tools and its sign-in;
//! - on and off: for this conversation only, as Claude Code's switch is. Codex's own `enabled` setting is in your
//!   config.toml, for every Codex session, so Cue never writes it: it keeps the switch (hosted/codex_mcp.rs) and opens
//!   the conversation again with it (`config.mcp_servers.<name>.enabled` on `thread/resume`). Codex takes such a
//!   setting only as a conversation opens, so the session restarts on the same conversation (not mid-turn; one at rest just starts);
//! - reconnect: `config/mcpServer/reload`;
//! - sign in: `mcpServer/oauth/login`, whose link opens in your browser and ends on Codex's own page on `localhost`.
//!   On another machine that page is the machine's, and Codex takes no address pasted back, so it says what to run
//!   there. Codex's app server has no sign-out: it says what to run.

use crate::hub::Hub;
use serde_json::{json, Value};
use std::sync::Arc;

/// Whether `session_id` is a hosted Codex session.
pub(crate) fn is_codex(h: &Arc<Hub>, session_id: &str) -> bool {
    h.hosted_origin(session_id).is_some_and(|o| o.harness == "codex")
}

/// Its servers: `{ "servers": [...], "agent": "codex", "pinned": false }`.
pub(crate) fn live(h: &Arc<Hub>, session_id: &str) -> Result<Value, String> {
    let mut servers = vec![];
    let mut cursor = Value::Null;
    // Every page of them (a short list is one page).
    for _ in 0..20 {
        let page = ask(h, session_id, "mcpServerStatus/list", json!({ "cursor": cursor }))?;
        servers.extend(page["data"].as_array().into_iter().flatten().map(row));
        cursor = page["nextCursor"].clone();
        if cursor.is_null() {
            break;
        }
    }
    Ok(json!({ "servers": servers, "agent": "codex", "pinned": false }))
}

/// `action` on server `server`: its state once done, or (sign-in) the link to open.
pub(crate) fn act(h: &Arc<Hub>, session_id: &str, server: &str, action: &str) -> Result<Value, String> {
    match action {
        "on" | "off" => {
            if server.is_empty() {
                return Err("no server named".into());
            }
            if h.session_record(session_id).is_some_and(|s| s.state == "working") {
                return Err("it's mid-turn: switch it once it's idle (Codex takes it as the conversation opens again)".into());
            }
            // For this conversation only: kept by Cue, and the conversation opened again with it (the top). A restart
            // refused leaves the switches as they were, so none waits for a later one.
            let before = crate::hosted::codex_mcp::switches(session_id);
            crate::hosted::codex_mcp::set(session_id, server, action == "on")?;
            let opened = if h.hosted().running(session_id) { super::chat::restart_session_now(h, session_id).map(|_| ()) } else { h.mcp_awake(session_id) };
            if let Err(e) = opened {
                crate::hosted::codex_mcp::keep(session_id, before)?;
                return Err(e);
            }
            // What Codex says once it's open: null when it couldn't be asked, never taken for done.
            let now = live(h, session_id).ok().and_then(|l| super::mcp_live::status_in(&l, server));
            return Ok(json!({ "status": now }));
        }
        "reconnect" => {
            ask(h, session_id, "config/mcpServer/reload", Value::Null)?;
        }
        "sign-in" => {
            if h.hosted_origin(session_id).is_some_and(|o| !o.machine.is_empty()) {
                return Err(format!("Codex signs in on its own page on the machine, which your browser can't reach: run `codex mcp login {server}` there"));
            }
            let said = ask(h, session_id, "mcpServer/oauth/login", json!({ "name": server }))?;
            return Ok(json!({ "url": said["authorizationUrl"].as_str().unwrap_or_default(), "paste_back": false }));
        }
        "sign-out" => return Err(format!("Codex signs out with `codex mcp logout {server}`, run where it runs")),
        _ => return Err(format!("no such thing to do to an MCP server: {action}")),
    }
    let list = live(h, session_id)?;
    Ok(json!({ "status": super::mcp_live::status_in(&list, server) }))
}

/// One of Codex's server states as the list shows it: the states a Claude Code server has.
fn row(s: &Value) -> Value {
    let status = match s["runtimeStatus"].as_str() {
        Some("connected") => "connected",
        Some("authenticationRequired") => "needs-auth",
        Some("disabled") => "disabled",
        Some("failed") | Some("cancelled") => "failed",
        _ if s["authStatus"] == "notLoggedIn" => "needs-auth",
        _ => "pending",
    };
    let mut tools: Vec<&str> = s["tools"].as_object().into_iter().flatten().map(|(k, t)| t["name"].as_str().unwrap_or(k)).collect();
    tools.sort_unstable();
    json!({
        "name": s["name"],
        "title": s.pointer("/serverInfo/title").cloned().unwrap_or(Value::Null),
        "status": status,
        "scope": "user",
        "error": s.get("toolsError").cloned().unwrap_or(Value::Null),
        "tools": tools,
        "can_sign_out": false,
    })
}

fn ask(h: &Arc<Hub>, session_id: &str, method: &str, params: Value) -> Result<Value, String> {
    if !h.hosted().running(session_id) {
        return Err("it's paused: send it a message to start it again".into());
    }
    h.hosted().control(session_id, json!({ "method": method, "params": params })).map_err(|e| {
        if e.starts_with("no answer in") {
            format!("Codex gave {e}: it may still be changing it. Refresh in a moment; if it hasn't changed, Restart session")
        } else {
            e
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codexs_server_states_read_as_claude_codes_with_their_tools() {
        let r = row(&json!({ "name": "docs", "runtimeStatus": "authenticationRequired", "authStatus": "notLoggedIn", "tools": {} }));
        assert_eq!((r["status"].as_str(), r["can_sign_out"].as_bool()), (Some("needs-auth"), Some(false)));
        let r = row(&json!({ "name": "echo", "runtimeStatus": "connected", "authStatus": "unsupported", "tools": { "b": { "name": "b" }, "a": { "name": "a" } } }));
        assert_eq!((r["status"].as_str(), r["tools"].clone()), (Some("connected"), json!(["a", "b"])));
        assert_eq!(row(&json!({ "name": "x", "runtimeStatus": null, "authStatus": "unsupported" }))["status"], "pending");
        assert_eq!(row(&json!({ "name": "x", "runtimeStatus": "disabled" }))["status"], "disabled");
    }
}
