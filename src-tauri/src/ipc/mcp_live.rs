//! `/mcp` in a hosted Claude Code session: its MCP servers as Claude Code itself has them right now, and what its own
//! `/mcp` screen does to them (sign in, reconnect, turn on or off, sign out), asked of the running session through
//! Claude Code's control requests (hosted/driver.rs `control`), with no terminal. ui/chat/mcp.js shows them.
//!
//! Signing in: Claude Code gives a link to open in your browser. A claude.ai connector's link is claude.ai's own page;
//! another server's ends on a page of Claude Code's on `localhost`, which a session on this Mac hears by itself. On
//! another machine that page is the machine's, so the browser can't reach it: you paste the address it ended on
//! (`callbackExpected`), and Cue hands it over (`mcp_signed_in`). Where it can, Cue catches the browser's way back on
//! this Mac itself (mcp_catch.rs), and there's nothing to paste.
//!
//! A switch is the session's alone and stays through every restart (hub/mcp.rs). A resting session is started again to
//! be asked, or to be switched: what's shown is always what its agent says, never what was asked for. What Claude Code's
//! own word leaves out is put right first (hub/mcp_truth.rs), and a server this Mac has that its machine doesn't is
//! listed as missing (hub/mcp_there.rs).

use super::with_hub;
use crate::hub::Hub;
use serde_json::{json, Value};
use std::sync::Arc;
use tauri::State;

/// A hosted Claude Code session's servers, as `rows` gives them. `start`: its list is open, so one at rest is started
/// again to be asked; without it (the ⋯ menu's count) that one says it's paused.
#[tauri::command]
pub(crate) async fn mcp_live(hub: State<'_, Arc<Hub>>, session_id: String, start: Option<bool>) -> Result<Value, String> {
    with_hub(&hub, move |h| if start.unwrap_or(false) { mcp_live_of(h, &session_id) } else { mcp_live_running(h, &session_id) }).await?
}

/// What `mcp_live` answers with for an open list: a session at rest is started again first.
pub(crate) fn mcp_live_of(h: &Arc<Hub>, session_id: &str) -> Result<Value, String> {
    if h.hosted_origin(session_id).is_some() {
        h.mcp_awake(session_id)?;
    }
    mcp_live_running(h, session_id)
}

/// The servers of a session as it is.
/// `pinned`: it runs only the servers picked for it (⋯ → MCP servers in a terminal session, before it was hosted:
/// `--strict-mcp-config`), so the folder's others, and Claude Code's own (claude.ai connectors), aren't in it at all;
/// `mcp_apply_clear` gives it the folder's again.
pub(crate) fn mcp_live_running(h: &Arc<Hub>, session_id: &str) -> Result<Value, String> {
    if let Some(hosted) = pi_session(h, session_id) {
        return super::mcp_pi::live(h, session_id, hosted);
    }
    if super::mcp_codex::is_codex(h, session_id) {
        return super::mcp_codex::live(h, session_id).inspect_err(|e| super::mcp_log::step(session_id, "*", "list", &format!("not answered: {e}")));
    }
    let origin = h.hosted_origin(session_id);
    if let Some(o) = &origin {
        h.mcp_signed_by_now(o);
    }
    let status = ask(h, session_id, json!({ "subtype": "mcp_status" })).map_err(|e| {
        super::mcp_log::step(session_id, "*", "list", &format!("not answered: {e}"));
        plain(&e)
    })?;
    let mut v = rows(&status);
    h.mcp_put_right(session_id, &mut v);
    if let Some(o) = origin.filter(|o| !o.machine.is_empty()) {
        keychain_said(&mut v, &crate::machines::display_name(&o.machine));
        v["missing"] = json!(h.mcp_missing(&o, &status));
    }
    // Its connectors may still be on their way: the window asks again until they'd be there.
    v["filling"] = json!(h.mcp_filling(session_id));
    v["pinned"] = json!(crate::logs::mcp::read_selection(&crate::logs::mcp::selection_path(session_id)).is_some());
    Ok(v)
}

/// Server `server` of a hosted Claude Code session: `action` one of "sign-in" (its link to open, and whether to paste
/// back the address the browser ends on), "reconnect", "on", "off", "sign-out".
#[tauri::command]
pub(crate) async fn mcp_act(hub: State<'_, Arc<Hub>>, session_id: String, server: String, action: String) -> Result<Value, String> {
    with_hub(&hub, move |h| mcp_act_on(h, &session_id, &server, &action, true)).await?
}

/// Set server `server`, which this Mac has, up on a session's machine too (hub/mcp_there.rs), and start the session again
/// so it has it: true. False when it's mid-turn: it has it from its next start.
#[tauri::command]
pub(crate) async fn mcp_set_up(hub: State<'_, Arc<Hub>>, session_id: String, server: String) -> Result<bool, String> {
    with_hub(&hub, move |h| {
        h.mcp_set_up(&session_id, &server)?;
        if h.session_record(&session_id).is_some_and(|s| s.state == "working") {
            return Ok(false);
        }
        super::chat::restart_session_now(h, &session_id).map(|_| true)
    })
    .await?
}

/// What `mcp_act` does. `browser_here`: the sign-in page opens in a browser on this Mac (Cue's window); not (another
/// device asked), Claude Code's own page on `localhost` is out of its reach too, so its address is pasted back.
/// Each step is logged (ipc/mcp_log.rs). Anything but a sign-in answers with the server's state once it's done
/// (`status`, null when that couldn't be asked), so the switch shows what Claude Code has, not what was asked for;
/// with `error`, why one that's on doesn't work.
pub(crate) fn mcp_act_on(h: &Arc<Hub>, session_id: &str, server: &str, action: &str, browser_here: bool) -> Result<Value, String> {
    let mut done = act(h, session_id, server, action, browser_here)?;
    if action == "sign-in" {
        h.mcp_signing(session_id, server);
        if browser_here && done["paste_back"] == true {
            let (me, sid, name) = (h.clone(), session_id.to_string(), server.to_string());
            let caught = super::mcp_catch::catch(done["url"].as_str().unwrap_or_default(), move |url| {
                let done = mcp_signed_in_now(&me, &sid, &name, url);
                super::mcp_log::step(&sid, &name, "sign-in", &done.as_ref().map_or_else(|e| format!("the browser came back, not finished: {e}"), |()| "the browser came back here, handed over".into()));
                done
            });
            done["paste_back"] = json!(!caught);
        }
    }
    Ok(done)
}

/// `mcp_act_on`, before the browser's way back is seen to.
fn act(h: &Arc<Hub>, session_id: &str, server: &str, action: &str, browser_here: bool) -> Result<Value, String> {
    let machine = h.hosted_origin(session_id).map(|o| o.machine).filter(|m| !m.is_empty());
    let log = |what: &str| super::mcp_log::step(session_id, server, action, what);
    log(&format!("asked, {}", machine.as_deref().map_or("on this Mac".to_string(), |m| format!("on {m}"))));
    let t = std::time::Instant::now();
    // At rest: started again first. Not for a Codex's switch, which it takes as it starts (mcp_codex.rs).
    let codex_switch = matches!(action, "on" | "off") && super::mcp_codex::is_codex(h, session_id);
    if h.hosted_origin(session_id).is_some() && !codex_switch {
        h.mcp_awake(session_id).inspect_err(|e| log(&format!("not done: {e}")))?;
    }
    let _change = h.mcp_change(session_id);
    if let Some(hosted) = pi_session(h, session_id) {
        let done = super::mcp_pi::act(h, session_id, server, action, hosted, !browser_here || machine.is_some());
        log(&match &done {
            Ok(_) if action == "sign-in" => format!("Pi gave its link in {} ms", t.elapsed().as_millis()),
            Ok(v) => format!("Pi answered in {} ms: it's {} now", t.elapsed().as_millis(), v["status"].as_str().unwrap_or("not listed")),
            Err(e) => format!("not done after {} ms: {e}", t.elapsed().as_millis()),
        });
        return done;
    }
    if super::mcp_codex::is_codex(h, session_id) {
        let done = super::mcp_codex::act(h, session_id, server, action);
        log(&match &done {
            Ok(_) if action == "sign-in" => format!("Codex gave its link in {} ms", t.elapsed().as_millis()),
            Ok(v) => format!("Codex answered in {} ms: it's {} now", t.elapsed().as_millis(), v["status"].as_str().unwrap_or("not listed")),
            Err(e) => format!("not done after {} ms: {e}", t.elapsed().as_millis()),
        });
        return done;
    }
    act_on_claude(h, session_id, server, action, !browser_here || machine.is_some(), &log)
}

/// How Claude Code refuses anything asked of a server its session doesn't have (yet).
const NOT_LISTED: &str = "Server not found";

/// `mcp_act_on` for Claude Code, each step said to `log`. `elsewhere`: the browser can't reach its machine's own pages.
fn act_on_claude(h: &Arc<Hub>, session_id: &str, server: &str, action: &str, elsewhere: bool, log: &dyn Fn(&str)) -> Result<Value, String> {
    let t = std::time::Instant::now();
    let body = request(server, action)?;
    let origin = h.hosted_origin(session_id);
    let switch = match action { "on" => Some(true), "off" => Some(false), _ => None };
    let was_on = switch.zip(origin.as_ref()).is_some_and(|(on, o)| h.mcp_project_has_on(o, server, on));
    let mut said = ask(h, session_id, body.clone());
    // Just started, it may not have listed it yet (a claude.ai connector): done once it has.
    if said.as_ref().is_err_and(|e| e.starts_with(NOT_LISTED)) && h.mcp_listed(session_id, server) {
        log("it wasn't listed yet: asked again");
        said = ask(h, session_id, body);
    }
    log(&match &said {
        Ok(_) => format!("answered in {} ms", t.elapsed().as_millis()),
        Err(e) => format!("not done after {} ms: {e}", t.elapsed().as_millis()),
    });
    if action == "sign-in" {
        return said.map(|v| sign_in(&v, elsewhere)).map_err(|e| plain(&e));
    }
    let unanswered = said.as_ref().is_err_and(|e| e.starts_with("no answer in"));
    // Not asked again of one that doesn't answer, nor of one that can't be reached.
    let after = if unanswered { Err("it doesn't answer".to_string()) } else { ask(h, session_id, json!({ "subtype": "mcp_status" })).map(|v| row_of(&v, server)) };
    log(&match &after {
        Ok(Some((s, why))) => format!("confirmed: it's {s} now{}", why.as_ref().map(|w| format!(" ({w})")).unwrap_or_default()),
        Ok(None) => "confirmed: it isn't in the list any more".to_string(),
        Err(e) => format!("its state couldn't be asked after it: {e}"),
    });
    let mut after = after.ok().flatten();
    // "connected" isn't so for a claude.ai connector nobody signed in to.
    if let (Some((s, _)), Some(o)) = (after.as_mut(), &origin) {
        if matches!(action, "on" | "reconnect") && s == "connected" && h.mcp_waits(o, server) {
            log("it isn't signed in to on claude.ai");
            *s = "needs-auth".into();
        }
    }
    // Turned on, a server that then fails or wants a sign-in is refused by Claude Code, but it's on all the same.
    let on_anyway = matches!(action, "on" | "reconnect") && after.as_ref().is_some_and(|(s, _)| s != "disabled");
    // Unanswered, it may still do it, and it's what you asked for: kept, so its next start has it.
    if let (Some(on), Some(o)) = (switch.filter(|_| said.is_ok() || unanswered || on_anyway), &origin) {
        h.mcp_switched(o, server, on, was_on).unwrap_or_else(|e| log(&e));
    }
    match (said, after) {
        (Err(e), _) if !on_anyway => Err(plain(&e)),
        (_, Some((status, Some(why)))) => Ok(json!({ "status": status, "error": why })),
        (_, after) => Ok(json!({ "status": after.map(|(s, _)| s) })),
    }
}

/// A Pi session's: whether Cue hosts it (None: not Pi). Its servers are its extension's (ipc/mcp_pi.rs).
fn pi_session(h: &Arc<Hub>, session_id: &str) -> Option<bool> {
    h.session_origin(session_id).filter(|o| o.harness == "pi").map(|o| o.hosted)
}

/// Server `server`'s state in the list as the window has it (`rows`, or a Pi's).
pub(super) fn status_in(list: &Value, server: &str) -> Option<String> {
    list["servers"].as_array()?.iter().find(|s| s["name"] == server)?["status"].as_str().map(str::to_string)
}

/// Server `server`'s state in an `mcp_status` answer, and why it doesn't work when it says.
fn row_of(status: &Value, server: &str) -> Option<(String, Option<String>)> {
    let row = status["mcpServers"].as_array()?.iter().find(|s| s["name"] == server)?;
    Some((row["status"].as_str()?.to_string(), row["error"].as_str().map(str::to_string)))
}

/// Its state alone.
pub(crate) fn mcp_status_of(status: &Value, server: &str) -> Option<String> {
    row_of(status, server).map(|(s, _)| s)
}

/// The servers `status` (Claude Code's `mcp_status`) says failed to connect.
pub(crate) fn mcp_failed(status: &Value) -> Vec<String> {
    let all = status["mcpServers"].as_array().cloned().unwrap_or_default();
    all.iter().filter(|s| s["status"] == "failed").filter_map(|s| s["name"].as_str().map(str::to_string)).collect()
}

/// Why a request wasn't done, with what to do about it.
fn plain(e: &str) -> String {
    if e.starts_with("no answer in") {
        return format!("Claude Code gave {e}: it may still be changing it. Refresh in a moment; if it hasn't changed, Restart session");
    }
    if e == "it ended before answering" {
        return "Claude Code ended before answering: send the session a message to start it again".to_string();
    }
    e.to_string()
}

/// The address the browser ended on after signing in to `server` (a session on another machine: see the top).
#[tauri::command]
pub(crate) async fn mcp_signed_in(hub: State<'_, Arc<Hub>>, session_id: String, server: String, url: String) -> Result<(), String> {
    with_hub(&hub, move |h| mcp_signed_in_now(h, &session_id, &server, &url)).await?
}

/// What `mcp_signed_in` does.
pub(crate) fn mcp_signed_in_now(h: &Arc<Hub>, session_id: &str, server: &str, url: &str) -> Result<(), String> {
    if let Some(hosted) = pi_session(h, session_id) {
        return super::mcp_pi::signed_in(h, session_id, server, url, hosted);
    }
    ask(h, session_id, json!({ "subtype": "mcp_oauth_callback_url", "serverName": server, "callbackUrl": url.trim() })).map(|_| ())
}

/// `body` asked of hosted Claude Code session `session_id`: its answer.
fn ask(h: &Arc<Hub>, session_id: &str, body: Value) -> Result<Value, String> {
    let o = h.hosted_origin(session_id).ok_or("only a hosted session's servers can be changed from here")?;
    if o.harness != "claude" {
        return Err("only Claude Code has MCP servers here".into());
    }
    if !h.hosted().running(session_id) {
        return Err("it's paused: send it a message to start it again".into());
    }
    h.hosted().control(session_id, body)
}

/// The control request for `action` on `server`.
fn request(server: &str, action: &str) -> Result<Value, String> {
    let (subtype, more) = match action {
        "sign-in" => ("mcp_authenticate", json!({})),
        "reconnect" => ("mcp_reconnect", json!({})),
        "on" => ("mcp_toggle", json!({ "enabled": true })),
        "off" => ("mcp_toggle", json!({ "enabled": false })),
        "sign-out" => ("mcp_clear_auth", json!({})),
        _ => return Err(format!("no such thing to do to an MCP server: {action}")),
    };
    let mut body = json!({ "subtype": subtype, "serverName": server });
    if let (Some(b), Some(m)) = (body.as_object_mut(), more.as_object()) {
        b.extend(m.clone());
    }
    Ok(body)
}

/// What a sign-in answer means for the window: the link, and whether to ask for the address the browser ends on
/// (only when the browser can't reach Claude Code's own page: `elsewhere`, and only when Claude Code waits on one).
fn sign_in(said: &Value, elsewhere: bool) -> Value {
    let waits = said["callbackExpected"].as_bool().unwrap_or(false);
    json!({ "url": said["authUrl"].as_str().unwrap_or_default(), "paste_back": waits && elsewhere })
}

/// Claude Code's `mcp_status` answer as the window shows it: each server's name, state ("connected", "needs-auth",
/// "pending", "failed", "disabled"), where it comes from, its tools' names, and why it failed.
pub(crate) fn rows(status: &Value) -> Value {
    let rows: Vec<Value> = status["mcpServers"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|s| {
            let kind = s.pointer("/config/type").and_then(Value::as_str).unwrap_or_default();
            json!({
                "name": s["name"],
                "title": s.pointer("/serverInfo/title").cloned().unwrap_or(Value::Null),
                "status": s["status"],
                "scope": s["scope"],
                "error": s.get("error").cloned().unwrap_or(Value::Null),
                "tools": s["tools"].as_array().into_iter().flatten().filter_map(|t| t["name"].as_str()).collect::<Vec<_>>(),
                // Only a server reached over the web signs in with its own account (Claude Code's own sign-out works
                // on no other kind); a claude.ai connector is signed out of on claude.ai.
                "can_sign_out": matches!(kind, "http" | "sse") && s["status"] == "connected",
            })
        })
        .collect();
    json!({ "servers": rows })
}

/// Claude Code's words for a server whose sign-in it can't read on a Mac reached over SSH, whose keychain stays shut to
/// it ("If your Mac's keychain is locked, unlock it"), said for `there`: they'd read as this Mac's.
fn keychain_said(list: &mut Value, there: &str) {
    for r in list["servers"].as_array_mut().into_iter().flatten() {
        if r["error"].as_str().is_some_and(|e| e.contains("stored credentials") && e.contains("keychain")) {
            r["error"] = json!(format!("{there}'s keychain is locked for sessions Cue starts there, so Claude Code can't use this server's sign-in. As a claude.ai connector it would work"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_codes_status_reads_as_rows_with_tool_names_and_only_web_servers_signed_out_of() {
        let status = json!({ "mcpServers": [
            { "name": "linear", "status": "connected", "config": { "type": "http" }, "scope": "user", "serverInfo": { "title": "Linear" }, "tools": [{ "name": "list_issues" }, { "name": "get_issue" }] },
            { "name": "claude.ai Gmail", "status": "needs-auth", "config": { "type": "claudeai-proxy" }, "scope": "claudeai" },
            { "name": "local", "status": "failed", "config": { "type": "stdio" }, "scope": "project", "error": "spawn ENOENT" },
        ]});
        let r = rows(&status);
        let s = r["servers"].as_array().unwrap();
        assert_eq!(s[0]["tools"], json!(["list_issues", "get_issue"]));
        assert_eq!((s[0]["title"].as_str(), s[0]["can_sign_out"].as_bool()), (Some("Linear"), Some(true)));
        assert_eq!((s[1]["status"].as_str(), s[1]["can_sign_out"].as_bool()), (Some("needs-auth"), Some(false)));
        assert_eq!(s[2]["error"], "spawn ENOENT");
        assert_eq!(rows(&json!({}))["servers"], json!([]));
    }

    #[test]
    fn each_action_is_claude_codes_own_request_and_nothing_else_is_one() {
        assert_eq!(request("x", "off").unwrap(), json!({ "subtype": "mcp_toggle", "serverName": "x", "enabled": false }));
        assert_eq!(request("x", "sign-in").unwrap(), json!({ "subtype": "mcp_authenticate", "serverName": "x" }));
        assert_eq!(request("x", "sign-out").unwrap()["subtype"], "mcp_clear_auth");
        assert!(request("x", "delete").is_err());
    }

    #[test]
    fn the_address_is_asked_for_only_on_another_machine_when_claude_code_waits_on_its_own_page() {
        let waits = json!({ "authUrl": "https://auth.example/x", "callbackExpected": true });
        assert_eq!(sign_in(&waits, true), json!({ "url": "https://auth.example/x", "paste_back": true }));
        assert_eq!(sign_in(&waits, false)["paste_back"], false, "on this Mac Claude Code hears the browser itself");
        assert_eq!(sign_in(&json!({ "authUrl": "https://claude.ai/x", "callbackExpected": false }), true)["paste_back"], false, "a claude.ai connector");
    }
}
