//! A hosted session's MCP switches stay as you left them (#2070): Claude Code keeps an "off" for the whole project, so
//! Cue keeps each session's own (hosted/claude_mcp.rs) and gives them to it at its every start; a resting session is
//! started to be asked; and one slow to connect to a server isn't taken for one that stopped reading. What real Claude
//! Code does with the requests: hosted/mcp_compat_tests.rs.

use super::hosted::{running, started, turn_ends};
use crate::hosted::{Agent, Program, Spec, Start};
use crate::testing::World;
use serde_json::{json, Value};

/// Claude Code's list with `servers`, by name and state.
fn has(w: &World, servers: &[(&str, &str)]) {
    let rows: Vec<Value> = servers.iter().map(|(n, s)| json!({ "name": n, "status": s, "config": { "type": "stdio" } })).collect();
    w.hosted.answers_control("mcp_status", Ok(json!({ "mcpServers": rows })));
}

/// The servers `sid` is told to turn off as it starts, before any message.
fn off_at_start(sid: &str) -> Vec<String> {
    let spec = Spec { agent: Agent::Claude, cwd: "/work".into(), start: Start::Resume(sid.into()), permissions: String::new(), model: None, args: vec![], program: Program::Agent, machine: String::new() };
    let lines: Vec<Value> = crate::hosted::opening_lines(&spec).iter().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(lines[0]["request"]["subtype"], "initialize", "the handshake first");
    lines.iter().map(|l| &l["request"]).filter(|r| r["subtype"] == "mcp_toggle" && r["enabled"] == false).map(|r| r["serverName"].as_str().unwrap().to_string()).collect()
}

/// The switches asked of `sid`, in order.
fn switched(w: &World, sid: &str) -> Vec<(String, bool)> {
    w.hosted.controls().into_iter().filter(|(s, b)| s == sid && b["subtype"] == "mcp_toggle").map(|(_, b)| (b["serverName"].as_str().unwrap().into(), b["enabled"].as_bool().unwrap())).collect()
}

fn idle(w: &World, first: &str) -> String {
    let sid = running(w, first);
    turn_ends(w, &sid, "Done.");
    sid
}

fn act(w: &World, sid: &str, server: &str, action: &str) -> Result<Value, String> {
    let r = crate::ipc::mcp_act_on(w.hub(), sid, server, action, true);
    w.settle();
    r
}

#[test]
fn a_server_turned_off_is_off_from_a_sessions_first_line_each_time_it_starts_and_on_again_isnt() {
    let w = World::new();
    let sid = idle(&w, "go");
    assert!(off_at_start(&sid).is_empty());
    has(&w, &[("docs", "disabled"), ("web", "connected")]);
    assert_eq!(act(&w, &sid, "docs", "off").unwrap(), json!({ "status": "disabled" }));
    assert_eq!(off_at_start(&sid), ["docs"]);
    has(&w, &[("docs", "connected")]);
    act(&w, &sid, "docs", "on").unwrap();
    assert!(off_at_start(&sid).is_empty());
}

/// The real records' fault: one session's switch became every other session's of the project at its next start.
#[test]
fn a_switch_in_one_session_never_changes_another_of_its_project() {
    let w = World::new();
    let (a, b) = (idle(&w, "first"), idle(&w, "second"));
    // B at rest: it had the server on, as its project does.
    w.hosted.exits(&b);
    has(&w, &[("docs", "disabled")]);
    act(&w, &a, "docs", "off").unwrap();
    assert!(off_at_start(&b).is_empty());
    // Started again, B finds it off for the project: turned on, as it had it.
    w.send_to(&b, "carry on");
    w.settle();
    assert_eq!(switched(&w, &b), [("docs".to_string(), true)]);
    // And A, whose project now has it on, keeps it off.
    assert_eq!(off_at_start(&a), ["docs"]);
}

#[test]
fn a_new_session_starts_with_the_projects_last_switch() {
    let w = World::new();
    let a = idle(&w, "go");
    has(&w, &[("docs", "disabled")]);
    act(&w, &a, "docs", "off").unwrap();
    let later = started(&w, "another");
    assert_eq!(off_at_start(&later), ["docs"]);
}

#[test]
fn a_switch_that_wasnt_done_isnt_kept_and_one_that_failed_to_connect_is_on_and_says_why() {
    let w = World::new();
    let sid = idle(&w, "go");
    has(&w, &[("docs", "connected")]);
    w.hosted.answers_control("mcp_toggle", Err("Cue can't reach the machine right now".into()));
    assert!(act(&w, &sid, "docs", "off").is_err());
    assert!(off_at_start(&sid).is_empty(), "nothing was changed");
    // Claude Code refuses to turn on one that then wants a sign-in, or fails: it's on, and its line says which.
    has(&w, &[("web", "needs-auth")]);
    w.hosted.answers_control("mcp_toggle", Err("Server status: needs-auth".into()));
    assert_eq!(act(&w, &sid, "web", "on").unwrap()["status"], "needs-auth");
    w.hosted.answers_control("mcp_status", Ok(json!({ "mcpServers": [{ "name": "bad", "status": "failed", "error": "Connection closed" }] })));
    w.hosted.answers_control("mcp_toggle", Err("Connection closed".into()));
    assert_eq!(act(&w, &sid, "bad", "on").unwrap(), json!({ "status": "failed", "error": "Connection closed" }));
}

#[test]
fn a_resting_sessions_list_starts_it_and_it_stays_up_while_you_look() {
    let w = World::new();
    const MIN: u64 = 60_000;
    let sid = idle(&w, "go");
    w.advance(3 * 60 * MIN);
    w.hub().rest_idle();
    assert!(!w.hub().hosted().running(&sid), "at rest");
    has(&w, &[("docs", "connected")]);
    assert_eq!(crate::ipc::mcp_live_of(w.hub(), &sid).unwrap()["servers"][0]["status"], "connected");
    assert!(w.hub().hosted().running(&sid));
    assert!(w.hosted.sent().iter().all(|(_, t)| t == "go"), "nothing said to it");
    w.hub().rest_idle();
    assert!(w.hub().hosted().running(&sid), "not ended under your eyes");
    w.advance(3 * 60 * MIN);
    w.hub().rest_idle();
    assert!(!w.hub().hosted().running(&sid), "at rest again");
    // A switch starts it too.
    has(&w, &[("docs", "disabled")]);
    assert_eq!(act(&w, &sid, "docs", "off").unwrap()["status"], "disabled");
}

/// Claude Code gives a server 30 s to connect as it's turned on, and answers nothing else until then.
#[test]
fn a_switch_and_the_list_are_waited_for_longer_than_a_server_gets_to_connect() {
    for body in [json!({ "subtype": "mcp_toggle" }), json!({ "subtype": "mcp_status" })] {
        assert!(crate::hosted::wait_for(&body).as_secs() > 30, "{body}");
    }
}

/// Found on a real machine: its claude.ai connectors aren't in the list for seconds after a start, and the switch sent
/// with the handshake is refused ("Server not found"): it came on all the same.
#[test]
fn a_connector_listed_late_is_turned_off_once_it_is_and_the_list_says_its_still_filling() {
    let w = World::new();
    let sid = idle(&w, "go");
    crate::hosted::claude_mcp::set(&sid, "claude.ai Docs", false).unwrap();
    w.hosted.exits(&sid);
    has(&w, &[]);
    w.send_to(&sid, "carry on");
    w.settle();
    assert!(switched(&w, &sid).is_empty());
    assert_eq!(crate::ipc::mcp_live_of(w.hub(), &sid).unwrap()["filling"], true, "asked again by the window");
    has(&w, &[("claude.ai Docs", "connected")]);
    w.advance(2_000);
    assert_eq!(switched(&w, &sid)[0], ("claude.ai Docs".to_string(), false));
    // One it never lists isn't looked for for ever.
    has(&w, &[]);
    w.advance(60_000);
    assert_eq!(w.waiting_work(), 0);
    assert_eq!(crate::ipc::mcp_live_of(w.hub(), &sid).unwrap()["filling"], false);
}

/// Found on every machine: a claude.ai connector nobody signed in to reads "connected" after off and on again, and
/// refuses every call.
#[test]
fn a_connector_nobody_signed_in_to_never_reads_connected_and_is_once_you_have() {
    let w = World::new();
    let sid = idle(&w, "go");
    let list = |status: &str| w.hosted.answers_control("mcp_status", Ok(json!({ "mcpServers": [{ "name": "claude.ai Mail", "status": status, "scope": "claudeai", "tools": [{ "name": "list" }] }] })));
    let shown = || crate::ipc::mcp_live_of(w.hub(), &sid).unwrap()["servers"][0].clone();
    list("connected");
    w.hosted.connectors_are(&[("claude.ai Mail", true)]);
    assert_eq!(act(&w, &sid, "claude.ai Mail", "on").unwrap()["status"], "needs-auth");
    assert_eq!((shown()["status"].as_str(), shown()["tools"].clone()), (Some("needs-auth"), json!([])));
    // Signed in to on claude.ai, from its Sign in: noticed as the list is asked, and connected.
    w.hosted.answers_control("mcp_authenticate", Ok(json!({ "authUrl": "https://claude.ai/x", "callbackExpected": false })));
    act(&w, &sid, "claude.ai Mail", "sign-in").unwrap();
    w.advance(10_000);
    assert_eq!(shown()["status"], "needs-auth", "not yet");
    w.hosted.connectors_are(&[("claude.ai Mail", false)]);
    w.advance(10_000);
    assert_eq!(shown()["status"], "connected");
    assert!(w.hosted.controls().iter().any(|(_, b)| b["subtype"] == "mcp_reconnect"));
}

/// This Mac's own MCP servers for a test, in the tests' Claude Code config: what else it says stays, and it's put back.
struct ServersHere(std::path::PathBuf, Option<String>);

impl ServersHere {
    fn are(servers: Value) -> ServersHere {
        let p = std::path::PathBuf::from(std::env::var("HOME").unwrap()).join(".claude.json");
        let was = std::fs::read_to_string(&p).ok();
        let mut c: Value = was.as_deref().and_then(|t| serde_json::from_str(t).ok()).unwrap_or_else(|| json!({}));
        c["mcpServers"] = servers;
        std::fs::write(&p, c.to_string()).unwrap();
        ServersHere(p, was)
    }
}

impl Drop for ServersHere {
    fn drop(&mut self) {
        let _ = match &self.1 {
            Some(t) => std::fs::write(&self.0, t),
            None => std::fs::remove_file(&self.0),
        };
    }
}

/// This Mac's servers a machine lacks: said, and set up there in Claude Code's own settings on your word.
#[test]
fn a_server_this_mac_has_and_the_machine_doesnt_is_listed_and_set_up_there_without_any_key() {
    let w = World::new();
    let ssh = crate::testing::FakeSsh::new();
    ssh.host("tools-box", crate::testing::RUNS_IT);
    crate::machines::add("tools-box", "").unwrap();
    let m = crate::machines::get("tools-box").unwrap();
    crate::machines::run(&m.host, "true").unwrap();
    let home = ssh.home("tools-box");
    std::fs::create_dir_all(home.join("bin")).unwrap();
    std::fs::write(home.join("bin/claude"), "#!/bin/sh\necho \"$*\" >>\"$HOME/asked\"\n").unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(home.join("bin/claude"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let env = home.join(".cue/env.sh");
    let had = std::fs::read_to_string(&env).unwrap_or_default();
    std::fs::write(&env, format!("{had}PATH=\"{}/bin:/usr/bin:/bin\"; export PATH\n", home.display())).unwrap();
    let _servers = ServersHere::are(json!({
        "tracker": { "type": "http", "url": "https://mcp.tracker.example/mcp" },
        "keyed": { "type": "http", "url": "https://keyed.example/mcp", "headers": { "X-Key": "k" } },
        "files": { "command": "no-such-program-here", "args": [] },
        "docs": { "type": "http", "url": "https://docs.example/mcp" },
    }));
    let dir = ssh.dir().join("app");
    std::fs::create_dir_all(&dir).unwrap();
    w.session("far").claude().hosted().on_machine("tools-box").in_folder(&dir).started();
    has(&w, &[("docs", "connected")]);
    // At rest, its list starts it: nothing is called missing while it's still listing its own.
    assert_eq!(crate::ipc::mcp_live_of(w.hub(), "far").unwrap()["missing"], json!([]));
    w.advance(20_000);
    let missing = crate::ipc::mcp_live_of(w.hub(), "far").unwrap()["missing"].clone();
    let of = |n: &str| missing.as_array().unwrap().iter().find(|m| m["name"] == n).unwrap_or_else(|| panic!("{n}: {missing}")).clone();
    assert_eq!(of("tracker"), json!({ "name": "tracker", "why": "Not set up on tools-box", "can": true }));
    assert_eq!(of("files")["why"], "Not on tools-box: it needs no-such-program-here, which isn't installed there");
    assert!(of("keyed")["why"].as_str().unwrap().contains("uses a key"));
    assert_eq!(missing.as_array().unwrap().len(), 3, "one that's there isn't missing");
    w.hub().mcp_set_up("far", "tracker").unwrap();
    assert_eq!(std::fs::read_to_string(home.join("asked")).unwrap().trim(), "mcp add --transport http --scope user tracker https://mcp.tracker.example/mcp");
    assert!(w.hub().mcp_set_up("far", "keyed").is_err(), "never one with a key");
}
