//! The agent parity table's MCP and other-machines rows (#1714, tests/parity/machines.mjs) that no test had yet: a
//! hosted Codex's MCP servers in Cue's list, asked of its own app server (ipc/mcp_codex.rs).

use super::hosted_agents::started_as;
use crate::hosted::{Answer, Ask, AskKind, HostedEvent, PiLines};
use crate::ipc::{start_session_with, StartOpts};
use crate::testing::{until, FakeSsh, World, RUNS_IT};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// A World with machine `host` (a FakeSsh running what Cue sends it), and `agent` started hosted there by + New in a
/// folder of the machine's: its session id.
fn hosted_on_machine(host: &str, agent: &str) -> (World, FakeSsh, String) {
    let w = World::new();
    let ssh = FakeSsh::new();
    ssh.host(host, RUNS_IT);
    crate::machines::add(host, "").unwrap();
    let dir = ssh.dir().join("app");
    std::fs::create_dir_all(&dir).unwrap();
    let opts = StartOpts { hosted: true, trust: true, machine: host.into(), ..Default::default() };
    let r = start_session_with(w.hub(), agent, &dir.to_string_lossy(), "", "trial", &opts).unwrap();
    let sid = r["session_id"].as_str().unwrap().to_string();
    w.settle();
    (w, ssh, sid)
}

/// A hosted Pi or Codex on a machine names its conversation file as it starts (`there`: the machine's path, played
/// by a file on this Mac): Cue copies it here as it's written, and the chat is read from the copy, never the
/// machine's path (hub/hosted.rs `started_transcript`). `lines`: what the agent writes there, `said`: what the chat shows.
fn chat_read_from_a_copy(host: &str, agent: &str, there: impl Fn(&str) -> std::path::PathBuf, lines: &[Value], said: &str) {
    let (w, _ssh, sid) = hosted_on_machine(host, agent);
    let o = w.hub().session_origin(&sid).unwrap();
    assert_eq!((o.machine.as_str(), o.harness.as_str()), (host, agent));
    let there = there(&sid);
    let copy = w.home().join("machines").join(host).join(there.file_name().unwrap());
    assert_eq!(o.transcript_path, copy.to_string_lossy(), "its copy here, named as the machine's file");
    assert_eq!(crate::hub::steps_path(w.hub(), &sid).as_deref(), Some(o.transcript_path.as_str()), "the chat reads the copy");
    assert_eq!(std::fs::read_to_string(copy.with_extension("jsonl.from")).unwrap(), there.to_string_lossy(), "and knows where it came from");
    std::fs::create_dir_all(there.parent().unwrap()).unwrap();
    std::fs::write(&there, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
    until("what it wrote there to be copied here", || std::fs::read_to_string(&copy).is_ok_and(|c| c.contains(said)));
    let chat = crate::logs::steps::steps(&crate::hub::steps_path(w.hub(), &sid).unwrap(), 0);
    assert!(chat.to_string().contains(said), "the chat shows it: {chat}");
    assert_eq!(crate::testing::tails_following(&there).len(), 1, "the machine's tail copies it");
    crate::machines::log_mirror::stop(&crate::machines::get(host).unwrap(), &there.to_string_lossy());
    // Stopped: the machine's `tail` ends with it, never left running after the test.
    until("no tail left following the log there", || crate::testing::tails_following(&there).is_empty());
}

#[test]
fn a_hosted_pis_conversation_on_a_machine_is_copied_here_and_its_chat_read_from_the_copy() {
    let at = |s: &str| format!("2026-12-14T10:00:{s}.000Z");
    let lines = [
        json!({"type": "session", "version": 3, "id": "x", "timestamp": at("00"), "cwd": "/home/me/app"}),
        json!({"type": "message", "id": "01", "timestamp": at("01"), "message": {"role": "user", "content": [{"type": "text", "text": "fix the login"}]}}),
        json!({"type": "message", "id": "02", "timestamp": at("02"), "message": {"role": "assistant", "content": [{"type": "text", "text": "Fixed the login form."}], "stopReason": "stop"}}),
    ];
    chat_read_from_a_copy("pi-chat-box", "pi", crate::testing::pi_log, &lines, "Fixed the login form.");
}

#[test]
fn a_hosted_codexs_rollout_on_a_machine_is_copied_here_and_its_chat_read_from_the_copy() {
    let ts = |ms: u32| format!("2026-12-14T10:00:01.{ms:03}Z");
    let lines = [
        json!({"timestamp": ts(0), "type": "session_meta", "payload": {"id": "x", "cwd": "/home/me/app"}}),
        json!({"timestamp": ts(1), "type": "turn_context", "payload": {"turn_id": "t1", "cwd": "/home/me/app", "model": "gpt-5.5"}}),
        json!({"timestamp": ts(2), "type": "event_msg", "payload": {"type": "item_completed", "item": {"type": "UserMessage", "content": [{"type": "text", "text": "fix the login"}]}}}),
        json!({"timestamp": ts(3), "type": "response_item", "payload": {"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": "Fixed the login form."}]}}),
    ];
    chat_read_from_a_copy("codex-chat-box", "codex", crate::testing::codex_log, &lines, "Fixed the login form.");
}

/// A hosted Claude Code on a machine doesn't name its file: Cue knows where Claude Code keeps it there (its folder's
/// projects folder), copies it here as it's written, and the chat is read from the copy.
#[test]
fn a_hosted_claudes_conversation_on_a_machine_is_copied_here_and_its_chat_read_from_the_copy() {
    let host = "claude-chat-box";
    let (w, ssh, sid) = hosted_on_machine(host, "claude");
    let o = w.hub().session_origin(&sid).unwrap();
    assert_eq!((o.machine.as_str(), o.harness.as_str()), (host, "claude"));
    let copy = std::path::PathBuf::from(&o.transcript_path);
    assert!(copy.starts_with(w.home().join("machines").join(host)), "its copy here: {copy:?}");
    assert_eq!(crate::hub::steps_path(w.hub(), &sid).as_deref(), Some(o.transcript_path.as_str()), "the chat reads the copy");
    let from = std::fs::read_to_string(copy.with_extension("jsonl.from")).unwrap();
    assert!(from.contains(".claude/projects/") && from.ends_with(&format!("{sid}.jsonl")), "Claude Code's own file there: {from}");
    let there = match from.strip_prefix("~/").or_else(|| from.strip_prefix("$HOME/")) {
        Some(rest) => ssh.home(host).join(rest),
        None => std::path::PathBuf::from(&from),
    };
    let lines = [
        json!({"type": "user", "uuid": "u1", "sessionId": sid, "timestamp": "2026-12-14T10:00:01.000Z", "message": {"role": "user", "content": "fix the login"}}),
        json!({"type": "assistant", "uuid": "a1", "parentUuid": "u1", "sessionId": sid, "timestamp": "2026-12-14T10:00:02.000Z", "message": {"role": "assistant", "content": [{"type": "text", "text": "Fixed the login form."}]}}),
    ];
    std::fs::create_dir_all(there.parent().unwrap()).unwrap();
    std::fs::write(&there, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
    until("what it wrote there to be copied here", || std::fs::read_to_string(&copy).is_ok_and(|c| c.contains("Fixed the login form.")));
    let chat = crate::logs::steps::steps(&crate::hub::steps_path(w.hub(), &sid).unwrap(), 0);
    assert!(chat.to_string().contains("Fixed the login form."), "the chat shows it: {chat}");
    crate::machines::log_mirror::stop(&crate::machines::get(host).unwrap(), &from);
}

/// Hosted session `sid`'s log on machine `host` (played by a file on this Mac), read from the note beside its copy
/// here, and the copy.
fn its_log(w: &World, ssh: &FakeSsh, host: &str, sid: &str) -> (PathBuf, PathBuf) {
    let copy = PathBuf::from(w.hub().session_origin(sid).unwrap().transcript_path);
    let from = std::fs::read_to_string(copy.with_extension("jsonl.from")).unwrap();
    let there = match from.strip_prefix("~/").or_else(|| from.strip_prefix("$HOME/")) {
        Some(rest) => ssh.home(host).join(rest),
        None => PathBuf::from(&from),
    };
    (there, copy)
}

/// The agent writes `said` to its log there: it comes over to the copy here, one `tail` on the machine following it.
fn written_there_and_copied(there: &Path, copy: &Path, said: &str) {
    std::fs::create_dir_all(there.parent().unwrap()).unwrap();
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(there).unwrap();
    std::io::Write::write_all(&mut f, format!("{}\n", json!({ "said": said })).as_bytes()).unwrap();
    until(&format!("{said:?} to be copied here"), || std::fs::read_to_string(copy).is_ok_and(|c| c.contains(said)));
    assert_eq!(crate::testing::tails_following(there).len(), 1, "one tail on the machine copies its log");
}

/// Closed (Close, or the days rule and the idle limit, which close as it does), its log's copy stops: no ssh
/// connection or `tail` is left on the machine until Cue quits. The copy stays, for its chat.
fn closed_on_a_machine_its_copy_stops(host: &str, agent: &str) {
    let (w, ssh, sid) = hosted_on_machine(host, agent);
    let (there, copy) = its_log(&w, &ssh, host, &sid);
    written_there_and_copied(&there, &copy, "one");
    // Cue's own Trust card for Claude Code's folder there (machine_trust.rs) set aside first: Close waits on an open card.
    let cards: Vec<String> = w.snapshot().cards_of(&sid).iter().filter_map(|c| c["id"].as_str().map(str::to_string)).collect();
    for id in cards {
        w.answer(&id, json!({ "behavior": "deny" }));
    }
    crate::hub::end_session(w.hub(), &sid).unwrap();
    until("no tail left following its log there", || crate::testing::tails_following(&there).is_empty());
    assert!(std::fs::read_to_string(&copy).unwrap().contains("one"), "the copy stays");
}

#[test]
fn a_hosted_pi_closed_on_a_machine_stops_copying_its_log() {
    closed_on_a_machine_its_copy_stops("pi-close-box", "pi");
}

#[test]
fn a_hosted_codex_closed_on_a_machine_stops_copying_its_log() {
    closed_on_a_machine_its_copy_stops("codex-close-box", "codex");
}

#[test]
fn a_hosted_claude_closed_on_a_machine_stops_copying_its_log() {
    closed_on_a_machine_its_copy_stops("claude-close-box", "claude");
}

/// Restarted on the same conversation (what Codex's MCP switch does, ipc/mcp_codex.rs), its copy goes on: what it
/// writes after still comes over, through one `tail`, not two.
#[test]
fn a_hosted_codex_restarted_on_a_machine_still_copies_its_log() {
    let host = "codex-restart-box";
    let (w, ssh, sid) = hosted_on_machine(host, "codex");
    let (there, copy) = its_log(&w, &ssh, host, &sid);
    written_there_and_copied(&there, &copy, "before");
    crate::ipc::restart_session_now(w.hub(), &sid).unwrap();
    w.settle();
    assert!(matches!(&w.hosted.launched().last().unwrap().start, crate::hosted::Start::Resume(id) if *id == sid), "started again on the same conversation");
    assert_eq!(w.hub().session_origin(&sid).unwrap().transcript_path, copy.to_string_lossy(), "read from the same copy");
    written_there_and_copied(&there, &copy, "after");
    assert_eq!(std::fs::read_to_string(&copy).unwrap().matches("before").count(), 1, "nothing doubled going on");
    crate::hub::end_session(w.hub(), &sid).unwrap();
    until("no tail left following its log there", || crate::testing::tails_following(&there).is_empty());
}

/// Its agent exited by itself (paused), the copy stops; woken by your next message, it goes on from where it was.
/// Claude Code names no log as it starts: its copy is picked up again from the note beside it.
#[test]
fn a_hosted_claude_paused_on_a_machine_stops_copying_and_woken_copies_again() {
    let host = "claude-wake-box";
    let (w, ssh, sid) = hosted_on_machine(host, "claude");
    let (there, copy) = its_log(&w, &ssh, host, &sid);
    written_there_and_copied(&there, &copy, "before");
    w.hosted.exits(&sid);
    w.hosted_says(&sid, HostedEvent::Exited { code: Some(0), during_turn: false, last_words: String::new() });
    w.settle();
    until("no tail left following its log there once it exited", || crate::testing::tails_following(&there).is_empty());
    w.send_to(&sid, "go on");
    assert!(matches!(&w.hosted.launched().last().unwrap().start, crate::hosted::Start::Resume(id) if *id == sid), "woken on the same conversation");
    written_there_and_copied(&there, &copy, "after");
    assert_eq!(std::fs::read_to_string(&copy).unwrap().matches("before").count(), 1, "nothing doubled going on");
    crate::hub::end_session(w.hub(), &sid).unwrap();
    until("no tail left following its log there", || crate::testing::tails_following(&there).is_empty());
}

/// What Cue answered a hosted session's request `id`, once it did.
fn answered(w: &World, id: &str) -> Option<Answer> {
    w.hosted.answers().into_iter().find(|(_, r, _)| r == id).map(|(_, _, a)| a)
}

/// An ask from a hosted session on machine `host` (`event`, as its driver read it from what came over the machine's
/// cue-host) is a card in Cue; your yes goes back down that session's own connection, never through a file the
/// machine's hook waits on.
fn asked_on_a_machine_and_answered_there(w: &World, ssh: &FakeSsh, host: &str, sid: &str, id: &str, event: HostedEvent) {
    w.hosted_says(sid, event);
    w.settle();
    assert!(answered(w, id).is_none(), "it waits on you");
    let card = w.snapshot().card(sid).clone();
    assert_eq!((card["kind"].as_str(), card["tool_name"].as_str()), (Some("permission"), Some("Bash")), "{card}");
    assert_eq!(w.hub().session_origin(sid).unwrap().machine, host);
    w.answer(card["id"].as_str().unwrap(), json!({ "behavior": "allow" }));
    until("the answer to go back to it", || answered(w, id).is_some());
    assert!(matches!(answered(w, id), Some(Answer::Decision(d)) if d.behavior == "allow"));
    assert!(w.snapshot().cards_of(sid).is_empty(), "answered");
    assert!(!ssh.home(host).join(".cue/out").exists(), "nothing for the machine's hook: the answer went to its session");
}

#[test]
fn a_hosted_pi_on_a_machine_asks_through_its_cue_host_and_is_answered_there() {
    let (w, ssh, sid) = hosted_on_machine("pi-ask-box", "pi");
    // Cue's Pi extension there asking (pi/cue.ts `askHosted`), read by Pi's protocol as its cue-host hands the line over.
    let mut pi = PiLines::default();
    let ask = json!({ "kind": "permission", "tool_name": "Bash", "tool_input": { "command": "make deploy" } });
    let line = json!({ "type": "extension_ui_request", "id": "q1", "method": "input", "title": "cue:ask", "placeholder": ask.to_string() }).to_string();
    let (events, _) = pi.read(&line);
    let [event] = <[HostedEvent; 1]>::try_from(events).expect("one ask");
    asked_on_a_machine_and_answered_there(&w, &ssh, "pi-ask-box", &sid, "q1", event);
    // What goes back to Pi there: its dialog answered, the decision Cue's extension reads.
    let back: Value = serde_json::from_str(&pi.answer("q1", &answered(&w, "q1").unwrap()).unwrap()[0]).unwrap();
    assert_eq!((back["type"].as_str(), back["id"].as_str()), (Some("extension_ui_response"), Some("q1")));
    assert_eq!(serde_json::from_str::<Value>(back["value"].as_str().unwrap()).unwrap()["behavior"], "allow");
}

#[test]
fn a_hosted_codex_on_a_machine_asks_through_its_cue_host_and_is_answered_there() {
    let (w, ssh, sid) = hosted_on_machine("codex-ask-box", "codex");
    // Codex's command approval, as its driver reads it (hosted/codex.rs: a shell command asked as Bash).
    let ask = Ask { request_id: "7".into(), kind: AskKind::Permission, tool_name: "Bash".into(), input: json!({ "command": "make deploy" }), suggestions: json!([]), agent_id: String::new(), tool_use_id: "item1".into(), server: String::new(), message: String::new(), form: Value::Null };
    asked_on_a_machine_and_answered_there(&w, &ssh, "codex-ask-box", &sid, "7", HostedEvent::Ask(ask));
}

fn codex_servers(states: &[(&str, &str)]) -> Value {
    json!({ "data": states.iter().map(|(n, s)| json!({ "name": n, "runtimeStatus": s, "authStatus": "unsupported", "tools": { "echo": { "name": "echo" } }, "resources": [], "resourceTemplates": [] })).collect::<Vec<_>>(), "nextCursor": null })
}

fn asked(w: &World) -> Vec<Value> {
    w.hosted.controls().into_iter().map(|(_, b)| b).collect()
}

#[test]
fn a_hosted_codexs_servers_are_listed_with_their_state_from_its_app_server() {
    let w = World::new();
    let sid = started_as(&w, "codex");
    w.hosted.answers_control("mcpServerStatus/list", Ok(codex_servers(&[("echo", "connected"), ("docs", "authenticationRequired"), ("slow", "starting")])));
    let live = crate::ipc::mcp_live_of(w.hub(), &sid).unwrap();
    let got: Vec<(&str, &str)> = live["servers"].as_array().unwrap().iter().map(|s| (s["name"].as_str().unwrap(), s["status"].as_str().unwrap())).collect();
    assert_eq!(got, [("echo", "connected"), ("docs", "needs-auth"), ("slow", "pending")]);
    assert_eq!((live["agent"].as_str(), live["servers"][0]["tools"].clone()), (Some("codex"), json!(["echo"])));
    assert_eq!(asked(&w).last().unwrap()["method"], "mcpServerStatus/list");
    assert!(w.hosted.sent().is_empty(), "nothing went to it as a message");
    w.hosted.exits(&sid);
    assert!(crate::ipc::mcp_live_running(w.hub(), &sid).unwrap_err().contains("paused"));
}

/// Mid-turn a switch is refused, and nothing of it is kept for a later restart or resume.
#[test]
fn a_hosted_codexs_switch_mid_turn_is_refused_and_left_for_no_later_start() {
    let w = World::new();
    let sid = started_as(&w, "codex");
    w.hub().write(|st| st.sessions.get_mut(&sid).unwrap().state = "working".into());
    let launches = w.hosted.launched().len();
    assert!(crate::ipc::mcp_act_on(w.hub(), &sid, "echo", "off", true).unwrap_err().contains("mid-turn"));
    assert_eq!(w.hosted.launched().len(), launches, "not restarted");
    assert!(crate::hosted::codex_mcp::resume_request(&sid)["params"]["config"].get("mcp_servers").is_none(), "no switch waits for its next resume");
}

/// On and off are this conversation's alone, as Claude Code's are: kept by Cue and given to Codex as the conversation
/// opens again (`config.mcp_servers` on `thread/resume`), never written to your Codex config file.
#[test]
fn a_hosted_codexs_server_is_switched_off_and_on_for_its_conversation_only_and_reconnected() {
    let w = World::new();
    let sid = started_as(&w, "codex");
    let config = w.home().join(".codex/config.toml");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(&config, "[mcp_servers.echo]\ncommand = \"echo-mcp\"\n").unwrap();
    let launches = w.hosted.launched().len();
    w.hosted.answers_control("mcpServerStatus/list", Ok(codex_servers(&[("echo", "disabled")])));
    assert_eq!(crate::ipc::mcp_act_on(w.hub(), &sid, "echo", "off", true).unwrap(), json!({ "status": "disabled" }));
    assert!(asked(&w).iter().all(|b| b["method"] != "config/value/write"), "Codex's own setting never written");
    assert_eq!(crate::hosted::codex_mcp::resume_request(&sid)["params"]["config"], json!({ "mcp_servers": { "echo": { "enabled": false } } }));
    let again = w.hosted.launched();
    assert!(again.len() > launches && matches!(&again.last().unwrap().start, crate::hosted::Start::Resume(id) if *id == sid), "opened again on the same conversation");

    w.hosted.answers_control("mcpServerStatus/list", Ok(codex_servers(&[("echo", "connected")])));
    assert_eq!(crate::ipc::mcp_act_on(w.hub(), &sid, "echo", "on", true).unwrap(), json!({ "status": "connected" }));
    assert_eq!(crate::hosted::codex_mcp::resume_request(&sid)["params"]["config"]["mcp_servers"]["echo"]["enabled"], true);
    assert_eq!(crate::hosted::codex_mcp::resume_request("another")["params"].get("config"), None, "no other conversation's");
    assert_eq!(std::fs::read_to_string(&config).unwrap(), "[mcp_servers.echo]\ncommand = \"echo-mcp\"\n", "your Codex config file untouched");

    let n = asked(&w).iter().filter(|b| b["method"] == "config/mcpServer/reload").count();
    assert_eq!(crate::ipc::mcp_act_on(w.hub(), &sid, "echo", "reconnect", true).unwrap(), json!({ "status": "connected" }));
    assert_eq!(asked(&w).iter().filter(|b| b["method"] == "config/mcpServer/reload").count(), n + 1);
    assert!(crate::ipc::mcp_log::kept().iter().any(|l| l.contains("\"echo\" reconnect Codex answered in") && l.ends_with("it's connected now")));
    assert!(w.hosted.sent().is_empty(), "nothing went to it as a message");
}

#[test]
fn a_hosted_codex_signs_in_to_a_server_with_its_own_link_and_on_a_machine_says_what_to_run_there() {
    let w = World::new();
    let sid = started_as(&w, "codex");
    w.hosted.answers_control("mcpServer/oauth/login", Ok(json!({ "authorizationUrl": "https://auth.example/authorize?x=1", "loginId": "L1" })));
    let said = crate::ipc::mcp_act_on(w.hub(), &sid, "docs", "sign-in", true).unwrap();
    assert_eq!(said, json!({ "url": "https://auth.example/authorize?x=1", "paste_back": false }));
    assert_eq!(asked(&w).last().unwrap(), &json!({ "method": "mcpServer/oauth/login", "params": { "name": "docs" } }));
    assert!(crate::ipc::mcp_act_on(w.hub(), &sid, "docs", "sign-out", true).unwrap_err().contains("codex mcp logout docs"));

    w.hub().write(|st| {
        if let Some(s) = st.sessions.get_mut(&sid) {
            s.origin.machine = "box".into();
        }
    });
    let n = asked(&w).len();
    assert!(crate::ipc::mcp_act_on(w.hub(), &sid, "docs", "sign-in", true).unwrap_err().contains("codex mcp login docs` there"));
    assert_eq!(asked(&w).len(), n, "nothing asked of a Codex whose page the browser can't reach");
}

/// #2070: a Codex at rest takes its switch as it starts for it: started once, not refused.
#[test]
fn a_resting_codexs_switch_starts_it_with_it() {
    let w = World::new();
    let sid = started_as(&w, "codex");
    w.hosted.exits(&sid);
    let starts = w.hosted.launched().len();
    w.hosted.answers_control("mcpServerStatus/list", Ok(codex_servers(&[("echo", "disabled")])));
    assert_eq!(crate::ipc::mcp_act_on(w.hub(), &sid, "echo", "off", true).unwrap(), json!({ "status": "disabled" }));
    assert_eq!(w.hosted.launched().len(), starts + 1);
    assert_eq!(crate::hosted::codex_mcp::switches(&sid)["echo"], false);
}
