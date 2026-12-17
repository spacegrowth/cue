//! The last of the agent parity table's other-machines rows (#1714, tests/parity/machines.mjs): a hosted Claude Code or
//! Codex on a machine says what it's doing, is renamed in its own way and has its "/" menu (read there for Claude Code,
//! Codex's fixed one); a terminal Codex's event from a machine reaches Cue placed there.

use crate::hosted::HostedEvent;
use crate::ipc::{start_session_with, StartOpts};
use crate::machines::{self, hooks};
use crate::testing::{until, FakeSsh, Served, World, RUNS_IT};
use serde_json::{json, Value};
use std::sync::atomic::AtomicBool;

/// The machine's Claude Code answering Cue's setup request (commands.rs `read_on_machine`) with what
/// `$FAKE_HOME/setup` holds; everything else runs for real in the machine's home.
const PLAYS_SETUP: &str = r#"case "$1" in
  *cue-commands*) cat "$FAKE_HOME/setup" 2>/dev/null; exit 0 ;;
esac
"#;

/// Claude Code's answer to the setup request, listing commands `names`.
fn setup_answer(names: &[&str]) -> String {
    let commands: Vec<Value> = names.iter().map(|n| json!({ "name": n, "description": format!("{n} it"), "argumentHint": "" })).collect();
    format!("{}\n", json!({ "type": "control_response", "response": { "subtype": "success", "request_id": "cue-commands", "response": { "commands": commands } } }))
}

/// A World with machine `host`, its Claude Code listing `commands` there, and `agent` started hosted there by + New in
/// a folder of the machine's (`trusted` by Claude Code there, or not): its session id.
fn hosted_on_machine(host: &str, agent: &str, commands: &[&str], trusted: bool) -> (World, FakeSsh, String) {
    let w = World::new();
    let ssh = FakeSsh::new();
    ssh.host(host, &format!("{PLAYS_SETUP}{RUNS_IT}"));
    std::fs::create_dir_all(ssh.home(host)).unwrap();
    std::fs::write(ssh.home(host).join("setup"), setup_answer(commands)).unwrap();
    machines::add(host, "").unwrap();
    let dir = ssh.dir().join("app");
    std::fs::create_dir_all(&dir).unwrap();
    // Trusted: Claude Code there trusts the folder already, so no Trust card of Cue's (machine_trust.rs).
    let real = std::fs::canonicalize(&dir).unwrap().to_string_lossy().into_owned();
    let real = if trusted { real } else { "/elsewhere".into() };
    std::fs::write(ssh.home(host).join(".claude.json"), json!({ "projects": { real: { "hasTrustDialogAccepted": true } } }).to_string()).unwrap();
    let opts = StartOpts { hosted: true, trust: true, machine: host.into(), ..Default::default() };
    let r = start_session_with(w.hub(), agent, &dir.to_string_lossy(), "", "trial", &opts).unwrap();
    let sid = r["session_id"].as_str().unwrap().to_string();
    w.settle();
    (w, ssh, sid)
}

fn names(menu: &Value) -> Vec<String> {
    menu["list"].as_array().into_iter().flatten().map(|c| c["name"].as_str().unwrap_or_default().to_string()).collect()
}

/// The session's "/" menu once it's read (`fresh`: Refresh pressed first), holding `name`.
fn menu_with(w: &World, sid: &str, fresh: bool, name: &str) -> Value {
    let mut menu = crate::ipc::commands_of(w.hub(), sid, fresh);
    until(&format!("the \"/\" menu to hold /{name}"), || {
        if !names(&menu).iter().any(|n| n == name) {
            menu = crate::ipc::commands_of(w.hub(), sid, false);
        }
        names(&menu).iter().any(|n| n == name)
    });
    menu
}

/// The agent writes `lines` to its log on the machine (the file its copy here says it came from, `<copy>.from`):
/// added there, and copied here as they're written (machines/log_mirror.rs).
fn written_there(w: &World, sid: &str, lines: &[Value]) {
    use std::io::Write;
    let copy = w.hub().session_origin(sid).unwrap().transcript_path;
    assert!(!copy.is_empty(), "a log copy here to read its steps from");
    let there = std::fs::read_to_string(format!("{copy}.from")).unwrap_or_else(|e| panic!("where {copy} comes from: {e}"));
    std::fs::create_dir_all(std::path::Path::new(&there).parent().unwrap()).unwrap();
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&there).unwrap();
    for l in lines {
        writeln!(f, "{l}").unwrap();
    }
    let last = lines.last().unwrap().to_string();
    until("what it wrote there to be copied here", || std::fs::read_to_string(&copy).is_ok_and(|c| c.contains(&last)));
}

/// What the row says it's doing, once the second-by-second read of working sessions' logs (hub/activity.rs) says `want`.
fn doing_becomes(w: &World, sid: &str, want: &str) {
    until(&format!("its row to say {want:?}"), || {
        w.hub().refresh_activity();
        w.snapshot().session(sid)["doing"] == want
    });
}

/// Its activity, as for a session on this Mac: what its connection there says (at work, then yours once its turn ends
/// with its reply), and its words read from the copy here of its log there (`steps`: its prompt, a shell command
/// called, and that command's result, as the agent logs them): "Running: …", then "Thinking…".
fn at_work_then_yours(w: &World, sid: &str, steps: [Value; 3]) {
    let [prompt, call, result] = steps;
    w.send_to(sid, "run the tests");
    w.hosted_says(sid, HostedEvent::TurnStarted);
    written_there(w, sid, &[prompt]);
    w.hosted_says(sid, HostedEvent::Taken { text: "run the tests".into() });
    w.hosted_says(sid, HostedEvent::ToolCall { id: "t1".into(), name: "Bash".into(), input: json!({ "command": "cargo test -q" }), agent: None });
    written_there(w, sid, &[call]);
    w.settle();
    assert_eq!(w.snapshot().state(sid), "working");
    doing_becomes(w, sid, "Running: cargo test -q");
    w.hosted_says(sid, HostedEvent::ToolResult { id: "t1".into(), output: json!([]), failed: false, agent: None });
    written_there(w, sid, &[result]);
    w.settle();
    assert_eq!(w.snapshot().state(sid), "working", "still its turn after the tool");
    doing_becomes(w, sid, "Thinking…");
    w.hosted_says(sid, HostedEvent::TurnEnded { text: "Tests pass.".into(), failed: false, cost_usd: 0.0, unprompted: false });
    w.settle();
    assert_eq!(w.snapshot().state(sid), "waiting", "{}", w.snapshot().session(sid));
    assert!(w.snapshot().session(sid).to_string().contains("Tests pass."), "its reply shown");
}

/// Claude Code's transcript lines for `at_work_then_yours`.
fn claude_steps() -> [Value; 3] {
    [
        json!({ "type": "user", "message": { "content": "run the tests" } }),
        json!({ "type": "assistant", "message": { "content": [{ "type": "tool_use", "id": "t1", "name": "Bash", "input": { "command": "cargo test -q" } }] } }),
        json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "tool_use_id": "t1", "content": "ok" }] } }),
    ]
}

/// Codex's rollout lines for `at_work_then_yours`, stamped now: a step older than the turn isn't this turn's.
fn codex_steps() -> [Value; 3] {
    let now = crate::model::now_ms();
    let ts = |ms: u64| crate::testing::transcript::iso(now + ms);
    [
        json!({ "timestamp": ts(1), "type": "event_msg", "payload": { "type": "user_message", "message": "run the tests" } }),
        json!({ "timestamp": ts(2), "type": "response_item", "payload": { "type": "function_call", "name": "exec_command", "arguments": json!({ "cmd": "cargo test -q" }).to_string(), "call_id": "c1" } }),
        json!({ "timestamp": ts(3), "type": "response_item", "payload": { "type": "function_call_output", "call_id": "c1", "output": "ok" } }),
    ]
}

#[test]
fn a_hosted_claude_on_a_machine_works_is_renamed_by_a_message_and_its_menu_is_read_there() {
    let host = "claude-hosted-box";
    let (w, ssh, sid) = hosted_on_machine(host, "claude", &["review-pr"], true);
    let o = w.hub().session_origin(&sid).unwrap();
    assert_eq!((o.machine.as_str(), o.harness.as_str(), o.hosted), (host, "claude", true));
    at_work_then_yours(&w, &sid, claude_steps());

    // Rename: Claude Code's own /rename, sent to it as a message down its connection there; no terminal to type into.
    assert_eq!(w.hub().rename(&sid, "login fix").unwrap(), "Renamed");
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), "/rename login fix".to_string())));
    assert!(w.terminal.typed(&sid).is_empty());

    // The "/" menu: asked of Claude Code in the session's folder there, and asked again on Refresh.
    let asked = || ssh.calls_with(host, "cue-commands");
    let before = asked();
    let menu = menu_with(&w, &sid, false, "review-pr");
    assert_eq!(asked(), before + 1, "read on the machine, once: {menu}");
    crate::ipc::commands_of(w.hub(), &sid, false);
    assert_eq!(asked(), before + 1, "kept");
    std::fs::write(ssh.home(host).join("setup"), setup_answer(&["review-pr", "deploy"])).unwrap();
    let fresh = menu_with(&w, &sid, true, "deploy");
    assert_eq!(asked(), before + 2, "Refresh read it there again: {fresh}");
}

#[test]
fn a_hosted_codex_on_a_machine_works_is_renamed_by_its_own_request_and_has_its_fixed_menu() {
    let host = "codex-hosted-box";
    let (w, ssh, sid) = hosted_on_machine(host, "codex", &[], true);
    let o = w.hub().session_origin(&sid).unwrap();
    assert_eq!((o.machine.as_str(), o.harness.as_str(), o.hosted), (host, "codex", true));
    at_work_then_yours(&w, &sid, codex_steps());

    // Rename: Codex's own `thread/name/set`, down its connection there; never a message.
    assert_eq!(w.hub().rename(&sid, "login fix").unwrap(), "Renamed");
    let named: Vec<Value> = w.hosted.controls().into_iter().filter(|(s, b)| *s == sid && b["method"] == "thread/name/set").map(|(_, b)| b).collect();
    assert_eq!(named.last(), Some(&json!({ "method": "thread/name/set", "params": { "name": "login fix" } })));
    assert!(w.hosted.sent().iter().all(|(_, t)| !t.contains("/rename")), "never sent as a message");
    assert_eq!(w.snapshot().session(&sid)["name"], "login fix");

    // The "/" menu: Codex's fixed one, the commands Cue runs for it marked so; Refresh reads nothing on the machine.
    w.hosted.answers_control("model/list", Ok(json!({ "data": [{ "model": "test-model", "displayName": "Test model" }], "nextCursor": null })));
    let calls = ssh.calls().len();
    let menu = crate::ipc::commands_of(w.hub(), &sid, true);
    let rename = menu["list"].as_array().unwrap().iter().find(|c| c["name"] == "rename").unwrap_or_else(|| panic!("{menu}"));
    assert_eq!(rename["kind"], "cue", "{menu}");
    assert!(names(&menu).contains(&"compact".to_string()), "{menu}");
    assert_eq!(menu["reading"], false);
    assert_eq!(ssh.calls_with(host, "cue-commands"), 0, "nothing asked of Claude Code there");
    assert_eq!(ssh.calls().len(), calls, "Refresh asked nothing of the machine");

    // Its rollout's copy is never stopped here: the machine and this World going end the machine's `tail` all the same.
    let there = std::path::PathBuf::from(std::fs::read_to_string(format!("{}.from", w.hub().session_origin(&sid).unwrap().transcript_path)).unwrap());
    assert_eq!(crate::testing::tails_following(&there).len(), 1, "the machine's tail copies it");
    drop(ssh);
    drop(w);
    until("no tail left following the rollout there", || crate::testing::tails_following(&there).is_empty());
}

/// Cue's Trust this folder? card is Cue's own question, which nothing of the agent's waits on (as a Desk lead's Yes / No
/// card on this Mac): a turn that ends while it's open ends all the same, its reply in the chat and the session waiting
/// on you at the card, not shown at work; answered, it's at its prompt.
#[test]
fn a_hosted_claudes_turn_on_a_machine_that_ends_with_cues_trust_card_open_waits_on_you() {
    let (w, _ssh, sid) = turn_ended_at_trust_card("trust-turn-box");
    trust_answered(&w, &sid);
    assert_eq!(w.snapshot().state(&sid), "waiting", "at its prompt, not back at work");
}

/// The same card answered once a new turn has started (its turn ended at the card, then a message of yours went in):
/// it goes on at work, the card's "at its prompt" mark from that turn's end not left to send it back to its prompt.
#[test]
fn cues_trust_card_answered_after_a_new_turn_started_leaves_the_session_at_work() {
    let (w, _ssh, sid) = turn_ended_at_trust_card("trust-again-box");
    let at_prompt = || w.hub().read(|st| st.items.iter().any(|i| i.origin.session_id == sid && i.tool_input["machine_trust"].is_object() && i.at_prompt));
    assert!(at_prompt(), "its turn ended at the card: answered then, it'd be at its prompt");
    w.send_to(&sid, "and the lint");
    w.hosted_says(&sid, HostedEvent::TurnStarted);
    w.hosted_says(&sid, HostedEvent::Taken { text: "and the lint".into() });
    w.settle();
    assert_eq!(w.snapshot().state(&sid), "working", "a new turn: at work again");
    trust_answered(&w, &sid);
    assert_eq!(w.snapshot().state(&sid), "working", "answered mid-turn: still at work, not sent back to its prompt");
    assert!(!at_prompt(), "no card left marked at its prompt");
}

/// A hosted Claude on machine `host` in a folder Claude Code there doesn't trust, whose turn ended with Cue's Trust
/// card open: waiting on you (deciding), its reply in its chat. The machine's FakeSsh (kept: the answer writes there)
/// and its session id.
fn turn_ended_at_trust_card(host: &str) -> (World, FakeSsh, String) {
    let (w, ssh, sid) = hosted_on_machine(host, "claude", &[], false);
    until("Cue's Trust card", || {
        w.settle();
        trust_card(&w, &sid).is_some()
    });
    w.send_to(&sid, "run the tests");
    w.hosted_says(&sid, HostedEvent::TurnStarted);
    w.hosted_says(&sid, HostedEvent::Taken { text: "run the tests".into() });
    w.settle();
    assert_eq!(w.snapshot().state(&sid), "working", "the card is Cue's: it goes on at work");
    w.hosted_says(&sid, HostedEvent::TurnEnded { text: "Tests pass.".into(), failed: false, cost_usd: 0.0, unprompted: false });
    w.settle();
    assert_eq!(w.snapshot().state(&sid), "deciding", "its turn over: waiting on you, at the card: {}", w.snapshot().session(&sid));
    assert!(w.snapshot().session(&sid).to_string().contains("Tests pass."), "its reply in its chat");
    (w, ssh, sid)
}

/// Session `sid`'s open Trust card, as the window has it.
fn trust_card(w: &World, sid: &str) -> Option<Value> {
    w.snapshot().cards_of(sid).into_iter().find(|c| c["tool_input"]["machine_trust"].is_object()).cloned()
}

/// Session `sid`'s Trust card answered Trust, and gone.
fn trust_answered(w: &World, sid: &str) {
    let card = trust_card(w, sid).unwrap();
    let q = card["tool_input"]["questions"][0]["question"].as_str().unwrap().to_string();
    let d = crate::model::Decision { behavior: "allow".into(), answers: Some(json!({ q: "Trust" })), ..Default::default() };
    assert!(w.hub().respond(card["id"].as_str().unwrap(), d));
    w.settle();
    assert!(trust_card(w, sid).is_none(), "answered: {:?}", trust_card(w, sid));
}

/// The machine's watcher prints `$FAKE_HOME/stream` and ends; a log copy prints `$FAKE_HOME/log`.
const PLAYS_STREAM: &str = r#"case "$1" in
  *cue-watch*) exec cat "$FAKE_HOME/stream" ;;
  *cue-copy*) cat "$FAKE_HOME/log" 2>/dev/null; exit 0 ;;
esac
"#;

/// One event line as the machine's hook leaves it for a terminal Codex: `@@<written>-<pid> {event, harness, …}`.
fn codex_event(n: u32, event: &str, input: Value) -> String {
    format!("@@1700000000-{n} {}", json!({ "event": event, "harness": "codex", "pane": "", "tmux": "", "input": input }))
}

#[test]
fn a_terminal_codexs_event_on_a_machine_reaches_cue_placed_on_that_machine() {
    let host = "codex-term-box";
    let w = World::new();
    let _served: Served = w.serve();
    let ssh = FakeSsh::new();
    ssh.host(host, &format!("{PLAYS_STREAM}{RUNS_IT}"));
    let home = ssh.home(host);
    std::fs::create_dir_all(&home).unwrap();
    let rollout = "/home/v/.codex/sessions/2026/12/14/rollout-2026-12-14T10-00-00-c1.jsonl";
    let input = |more: Value| {
        let mut i = json!({ "session_id": "c1", "cwd": "/home/v/app", "transcript_path": rollout });
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        i
    };
    let stream = [codex_event(1, "prompt", input(json!({ "prompt": "fix the login" }))), codex_event(2, "stop", input(json!({ "last_assistant_message": "Fixed." })))];
    std::fs::write(home.join("stream"), format!("{}\n", stream.join("\n"))).unwrap();
    std::fs::write(home.join("log"), "").unwrap();
    let m = machines::add(host, "").unwrap();
    hooks::stream(&m, &AtomicBool::new(false)).unwrap();
    w.settle();
    until("the session to reach Cue", || w.hub().session_record("c1").is_some());
    w.settle();
    let rec = w.hub().session_record("c1").unwrap();
    assert_eq!((rec.origin.machine.as_str(), rec.origin.harness.as_str(), rec.origin.hosted), (host, "codex", false));
    assert_eq!(w.snapshot().state("c1"), "waiting", "its turn ended: yours");
    assert!(rec.origin.transcript_path.starts_with(&*w.home().join("machines").join(host).to_string_lossy()), "its copy on this Mac, never the machine's path: {}", rec.origin.transcript_path);
}
