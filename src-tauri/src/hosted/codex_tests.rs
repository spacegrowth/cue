//! Codex's app server over lines a real Codex wrote (fixtures/codex_*.jsonl: Codex 0.166 through `codex app-server`,
//! signed in with ChatGPT; streamed deltas, usage and account notices left out, paths and machine names made
//! neutral). The run: a command approved, a file change approved, a message sent mid-turn, a turn stopped; then
//! the conversation resumed in a new process.

use super::codex::Codex;
use super::protocol::Protocol;
use super::{Agent, Answer, AskKind, HostedEvent, Program, Spec, Start};
use crate::model::Decision;
use serde_json::{json, Value};

fn spec(start: Start, permissions: &str) -> Spec {
    Spec { agent: Agent::Codex, cwd: "/work/demo".into(), start, permissions: permissions.into(), model: None, args: vec![], program: Program::Agent, machine: String::new() }
}

/// The protocol after the recorded run, and every event it made.
fn run(fixture: &str, start: Start) -> (Codex, Vec<HostedEvent>) {
    let mut c = Codex::new(&spec(start, ""));
    c.opening();
    let mut es = vec![];
    for l in fixture.lines() {
        let (e, sent) = c.read(l);
        es.extend(e);
        // Codex's config, read before the conversation opens: none of its own instructions files.
        if sent.iter().any(|s| s.contains("\"config/read\"")) {
            es.extend(c.read(CONFIG).0);
            es.extend(c.read(HOOKS).0);
        }
    }
    (c, es)
}

fn decision(behavior: &str) -> Answer {
    Answer::Decision(Decision { behavior: behavior.into(), message: None, answers: None, permission: None })
}

const NEW: &str = include_str!("fixtures/codex_new.jsonl");

/// Codex's answer to `config/read` (id 0) with nothing of its own set.
const CONFIG: &str = r#"{"id":0,"result":{"config":{}}}"#;

/// Codex's answer to `hooks/list` (id 0 again, after the config's) with no hooks: Codex not connected.
pub(super) const HOOKS: &str = r#"{"id":0,"result":{"data":[]}}"#;

#[test]
fn a_queued_user_message_is_reported_as_external_input() {
    let (mut codex, _) = run(NEW, Start::New("x".into()));
    let notification = json!({
        "method": "item/completed",
        "params": { "item": {
            "type": "userMessage", "id": "item-1", "clientId": "queue-client",
            "content": [{ "type": "text", "text": "hi" }]
        }}
    });
    assert_eq!(codex.read(&notification.to_string()).0, vec![HostedEvent::ExternalInput { text: "hi".into() }]);
}

#[test]
fn desk_context_travels_with_a_display_placeholder() {
    let (mut c, _) = run(NEW, Start::New("x".into()));
    let context = "<desk id=\"d1\" name=\"Café\" project=\"cue\">\nOther session (sid:abcdef, 142k)\n</desk>\n\n";
    let note = "Successor now runs Café's Desk. Please route Fix the header.";
    let text = format!("{context}{note}");
    let sent: Value = serde_json::from_str(&c.message(&text)[0]).unwrap();
    let input = &sent["params"]["input"][0];
    assert_eq!(input["text"], text);
    assert_eq!(input["text_elements"], json!([{ "byteRange": { "start": 0, "end": context.len() }, "placeholder": "" }]));
    let plain: Value = serde_json::from_str(&c.message(note)[0]).unwrap();
    assert!(plain["params"]["input"][0].get("text_elements").is_none());
}

/// How they write (Settings → Chat, reply_style.rs, #1741): after a message's words and pictures, a text of its own that
/// Codex shows as nothing; a Desk lead's message goes without it (its Desk block says it).
#[test]
fn how_they_write_follows_each_message_hidden_but_a_desk_leads() {
    let (mut c, _) = run(NEW, Start::New("x".into()));
    let sent: Value = serde_json::from_str(&c.message("fix the header")[0]).unwrap();
    let input = sent["params"]["input"].as_array().unwrap();
    assert_eq!(input[0]["text"], "fix the header", "its words as typed");
    match crate::reply_style::note(crate::reply_style::now()) {
        Some(note) => {
            assert_eq!(input.len(), 2, "{input:?}");
            assert_eq!(input[1]["text"], note.as_str());
            assert!(note.starts_with("(How you write (Cue's setting, "), "{note}");
            assert_eq!(input[1]["text_elements"], json!([{ "byteRange": { "start": 0, "end": note.len() }, "placeholder": "" }]), "shown as nothing");
        }
        None => assert_eq!(input.len(), 1, "Full: nothing after it"),
    }
    let lead = "<desk id=\"d1\" project=\"cue\">\nlines\n</desk>\n\nroute it";
    let to_lead: Value = serde_json::from_str(&c.message(lead)[0]).unwrap();
    assert_eq!(to_lead["params"]["input"].as_array().unwrap().len(), 1, "a Desk lead's: its block says it");
}

#[test]
fn chosen_models_are_applied_to_turns_and_replayed() {
    let (mut c, _) = run(NEW, Start::New("x".into()));
    let lines = c.message_with_model("next task", "picked-model");
    let sent: Value = serde_json::from_str(&lines[0]).unwrap();
    assert_eq!(sent["method"], "turn/start");
    assert_eq!(sent["params"]["model"], "picked-model");
    assert_eq!(sent["params"]["input"][0]["text"], "next task");

    let (mut replayed, _) = run(NEW, Start::New("x".into()));
    replayed.wrote(&lines[0]);
    let next: Value = serde_json::from_str(&replayed.message("another task")[0]).unwrap();
    assert_eq!(next["params"]["model"], "picked-model");

    c.read(&json!({ "method": "turn/started", "params": { "turn": { "id": "active" } } }).to_string());
    let steer: Value = serde_json::from_str(&c.message_with_model("extra detail", "next-model")[0]).unwrap();
    assert_eq!(steer["method"], "turn/steer");
    assert!(steer["params"].get("model").is_none(), "steering takes no model override");
    c.read(&json!({ "method": "turn/completed", "params": { "turn": { "id": "active", "status": "completed" } } }).to_string());
    let next: Value = serde_json::from_str(&c.message("next task")[0]).unwrap();
    assert_eq!(next["params"]["model"], "next-model");
}

#[test]
fn codex_control_answers_reach_the_driver_caller() {
    use super::driver::Driver;
    use std::sync::Arc;
    use std::time::Duration;
    let driver = Driver::new(&spec(Start::New("x".into()), ""), Arc::new(|_, _| {}));
    driver.opening();
    for line in NEW.lines() {
        if driver.read(line).iter().any(|s| s.contains("\"config/read\"")) {
            driver.read(CONFIG);
            driver.read(HOOKS);
        }
    }
    for failed in [false, true] {
        let asked = driver.control(json!({ "method": "model/list", "params": {} })).unwrap();
        let sent: Value = serde_json::from_str(&asked.lines[0]).unwrap();
        let result = json!({ "data": [{ "model": "picked-model" }] });
        let reply = if failed { json!({ "id": sent["id"], "error": { "message": "offline" } }) } else { json!({ "id": sent["id"], "result": result }) };
        driver.read(&reply.to_string());
        assert_eq!(asked.answer(Duration::from_millis(50)), if failed { Err("offline".into()) } else { Ok(result) });
    }
}

#[test]
fn it_sets_up_then_opens_the_conversation_with_the_permissions_chosen() {
    let mut c = Codex::new(&spec(Start::New("ignored".into()), "skip"));
    let first: Value = serde_json::from_str(&c.opening()[0]).unwrap();
    assert_eq!(first["method"], "initialize");
    assert!(!c.ready());
    let (_, lines) = c.read(&json!({ "id": first["id"], "result": {} }).to_string());
    let open: Vec<Value> = lines.iter().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(open[0]["method"], "initialized");
    assert_eq!((open[1]["method"].as_str(), open[1]["id"].as_u64()), (Some("config/read"), Some(0)));
    let (_, lines) = c.read(CONFIG);
    let hooks: Value = serde_json::from_str(&lines[0]).unwrap();
    assert_eq!((hooks["method"].as_str(), hooks["id"].as_u64(), &hooks["params"]["cwds"]), (Some("hooks/list"), Some(0), &json!(["/work/demo"])), "its hooks, before it opens");
    let (_, lines) = c.read(HOOKS);
    let start: Value = serde_json::from_str(&lines[0]).unwrap();
    assert_eq!((start["method"].as_str(), start["params"]["approvalPolicy"].as_str(), start["params"]["sandbox"].as_str()), (Some("thread/start"), Some("never"), Some("danger-full-access")));
    let ask = Codex::new(&spec(Start::New("x".into()), "ask")).open;
    assert_eq!(ask["params"]["approvalPolicy"], "untrusted", "Ask asks, whatever Codex's config says");
    // A command you allow can write in its folder: read-only (Codex's default) refused even an allowed `touch`.
    assert_eq!(ask["params"]["sandbox"], "workspace-write", "an allowed command can write in its folder");
    let there = Codex::new(&Spec { machine: "box".into(), ..spec(Start::New("x".into()), "ask") }).open;
    assert!(there["params"].get("approvalPolicy").is_none(), "Ask on another machine is its own config's (#1239)");
    let resume = Codex::new(&spec(Start::Resume("T1".into()), "")).open;
    assert_eq!((resume["method"].as_str(), resume["params"]["threadId"].as_str()), (Some("thread/resume"), Some("T1")));
    assert!(resume["params"].get("approvalPolicy").is_none(), "Codex's own default");
}

#[test]
fn the_conversation_is_known_by_codexs_id_once_it_is_open_with_its_file() {
    let (c, _) = run(NEW, Start::New("ignored".into()));
    assert!(c.ready());
    assert_eq!(c.session_id().as_deref(), Some("01a1b9b3-f822-7743-9e01-55ded38cf8a5"));
    assert!(c.transcript().unwrap().ends_with("01a1b9b3-f822-7743-9e01-55ded38cf8a5.jsonl"));
}

#[test]
fn turns_start_take_your_messages_say_and_end_in_order() {
    let (_, es) = run(NEW, Start::New("x".into()));
    let order: Vec<String> = es.iter().filter_map(|e| match e {
        HostedEvent::TurnStarted => Some("start".into()),
        HostedEvent::Taken { text } => Some(format!("taken:{}", text.split_whitespace().take(2).collect::<Vec<_>>().join(" "))),
        HostedEvent::TurnEnded { text, failed, .. } => Some(format!("end:{text}:{failed}")),
        _ => None,
    }).collect();
    assert_eq!(order, ["start", "taken:Run the", "end:hi-from-codex:false", "start", "taken:Create a", "taken:Also say", "end:done BANANA:false", "start", "taken:Run the", "end:Running that command now.:false"]);
}

#[test]
fn a_command_and_a_file_change_are_permission_cards_answered_as_codex_takes_them() {
    let (mut c, es) = run(NEW, Start::New("x".into()));
    let asks: Vec<_> = es.iter().filter_map(|e| if let HostedEvent::Ask(a) = e { Some(a.clone()) } else { None }).collect();
    assert_eq!(asks[0].kind, AskKind::Permission);
    assert_eq!((asks[0].tool_name.as_str(), asks[0].input["command"].as_str()), ("Bash", Some("echo hi-from-codex")));
    let patch = asks.iter().find(|a| a.tool_name == "apply_patch").unwrap();
    assert_eq!(patch.input["file_path"], "/work/demo/note.txt");
    assert!(patch.input["patch"].as_str().unwrap().contains("hello"));
    // Answered in the run already, so nothing waits: a fresh request shows how each answer is spelled.
    let ask = |c: &mut Codex, id: u64, method: &str, params: Value| match c.read(&json!({ "id": id, "method": method, "params": params }).to_string()).0.pop() { Some(HostedEvent::Ask(a)) => a, e => panic!("{e:?}") };
    let a = ask(&mut c, 90, "item/commandExecution/requestApproval", json!({ "itemId": "i", "command": "/bin/zsh -lc 'rm -rf build'", "proposedExecpolicyAmendment": ["rm", "-rf", "build"], "availableDecisions": ["accept", { "acceptWithExecpolicyAmendment": { "execpolicy_amendment": ["rm", "-rf", "build"] } }, "cancel"] }));
    let said: Value = serde_json::from_str(&c.answer(&a.request_id, &decision("allow_always")).unwrap()[0]).unwrap();
    assert_eq!(said, json!({ "jsonrpc": "2.0", "id": 90, "result": { "decision": { "acceptWithExecpolicyAmendment": { "execpolicy_amendment": ["rm", "-rf", "build"] } } } }));
    let a = ask(&mut c, 91, "item/commandExecution/requestApproval", json!({ "itemId": "i", "command": "ls", "availableDecisions": ["accept", "cancel"] }));
    let said: Value = serde_json::from_str(&c.answer(&a.request_id, &decision("deny")).unwrap()[0]).unwrap();
    assert_eq!(said["result"]["decision"], "cancel", "no decline offered");
    assert!(c.answer(&a.request_id, &decision("allow")).is_err(), "answered once");
}

fn always(behavior_permission: Option<Value>) -> Answer {
    Answer::Decision(Decision { behavior: "allow_always".into(), message: None, answers: None, permission: behavior_permission })
}

#[test]
fn a_commands_card_offers_what_codex_lists_and_sends_the_one_picked() {
    let (mut c, es) = run(NEW, Start::New("x".into()));
    // The recorded request lists accept, a rule for commands starting "echo hi-from-codex", and cancel: no session choice.
    let first = es.iter().find_map(|e| if let HostedEvent::Ask(a) = e { Some(a.clone()) } else { None }).unwrap();
    let titles: Vec<&str> = first.suggestions.as_array().unwrap().iter().filter_map(|s| s["title"].as_str()).collect();
    assert_eq!(titles, ["Always allow “echo hi-from-codex …”"]);
    let ask = |c: &mut Codex, id: u64, params: Value| match c.read(&json!({ "id": id, "method": "item/commandExecution/requestApproval", "params": params }).to_string()).0.pop() { Some(HostedEvent::Ask(a)) => a, e => panic!("{e:?}") };
    let said = |c: &mut Codex, id: &str, a: Answer| -> Value { serde_json::from_str::<Value>(&c.answer(id, &a).unwrap()[0]).unwrap()["result"]["decision"].clone() };
    let rule = json!({ "acceptWithExecpolicyAmendment": { "execpolicy_amendment": ["make"] } });
    let site = json!({ "applyNetworkPolicyAmendment": { "network_policy_amendment": { "host": "example.com", "action": "allow" } } });
    let blocked = json!({ "applyNetworkPolicyAmendment": { "network_policy_amendment": { "host": "bad.example", "action": "deny" } } });
    let all = json!(["accept", "acceptForSession", rule, site, blocked, "decline", "cancel"]);
    let a = ask(&mut c, 80, json!({ "itemId": "i", "command": "make test", "proposedExecpolicyAmendment": ["make"], "availableDecisions": all }));
    let offered = a.suggestions.as_array().unwrap().clone();
    let titles: Vec<&str> = offered.iter().filter_map(|s| s["title"].as_str()).collect();
    assert_eq!(titles, ["Allow for this session", "Always allow “make …”", "Always allow example.com"], "no choice for a rule that denies");
    assert_eq!(said(&mut c, &a.request_id, always(Some(offered[0].clone()))), "acceptForSession");
    let a = ask(&mut c, 81, json!({ "itemId": "i", "command": "make test", "proposedExecpolicyAmendment": ["make"], "availableDecisions": all }));
    assert_eq!(said(&mut c, &a.request_id, always(Some(offered[1].clone()))), rule);
    let a = ask(&mut c, 82, json!({ "itemId": "i", "command": "curl example.com", "availableDecisions": all }));
    assert_eq!(said(&mut c, &a.request_id, always(Some(offered[2].clone()))), site);
    // One it didn't offer this time isn't sent: the card's most lasting one goes instead.
    let a = ask(&mut c, 83, json!({ "itemId": "i", "command": "ls", "availableDecisions": ["accept", "acceptForSession", "cancel"] }));
    assert_eq!(said(&mut c, &a.request_id, always(Some(offered[2].clone()))), "acceptForSession");
    // Nothing listed (an older Codex): this session, and its rule when it proposes one.
    let a = ask(&mut c, 84, json!({ "itemId": "i", "command": "ls", "proposedExecpolicyAmendment": ["ls"] }));
    let titles: Vec<String> = a.suggestions.as_array().unwrap().iter().map(|s| s["title"].as_str().unwrap().to_string()).collect();
    assert_eq!(titles, ["Allow for this session", "Always allow “ls …”"]);
    assert_eq!(said(&mut c, &a.request_id, decision("allow")), "accept");
    // A rule that is a whole script: its title is the script's first words, on one line.
    let script = "node <<'JS'\nconst a=require('node:assert/strict'), dir='/work/demo/node_modules/';\nJS";
    let a = ask(&mut c, 86, json!({ "itemId": "i", "command": format!("/bin/zsh -lc \"{script}\""), "proposedExecpolicyAmendment": ["/bin/zsh", "-lc", script] }));
    assert_eq!(a.suggestions[1]["title"], "Always allow “node <<'JS' …”");
    assert_eq!(a.suggestions[1]["decision"]["acceptWithExecpolicyAmendment"]["execpolicy_amendment"][2], script, "the rule itself is Codex's, whole");
    let long = ["python3", "-c", "print('a very long one-line program that goes on and on')"];
    let a = ask(&mut c, 87, json!({ "itemId": "i", "command": "python3", "proposedExecpolicyAmendment": long }));
    assert_eq!(a.suggestions[1]["title"], "Always allow “python3 -c print('a very long one-line p …”");
    let a = ask(&mut c, 85, json!({ "itemId": "i", "command": "ls" }));
    assert_eq!(said(&mut c, &a.request_id, decision("deny")), "decline");
}

#[test]
fn a_file_change_and_more_access_can_be_allowed_for_the_session() {
    let (mut c, _) = run(NEW, Start::New("x".into()));
    let ask = |c: &mut Codex, id: u64, method: &str, params: Value| match c.read(&json!({ "id": id, "method": method, "params": params }).to_string()).0.pop() { Some(HostedEvent::Ask(a)) => a, e => panic!("{e:?}") };
    let a = ask(&mut c, 70, "item/fileChange/requestApproval", json!({ "itemId": "f" }));
    let choice = a.suggestions[0].clone();
    assert_eq!(choice["title"], "Allow for this session");
    let said: Value = serde_json::from_str(&c.answer(&a.request_id, &always(Some(choice))).unwrap()[0]).unwrap();
    assert_eq!(said["result"]["decision"], "acceptForSession");
    let asked = json!({ "network": { "enabled": true } });
    let a = ask(&mut c, 71, "item/permissions/requestApproval", json!({ "itemId": "p", "permissions": asked, "reason": "fetch" }));
    let said: Value = serde_json::from_str(&c.answer(&a.request_id, &always(Some(a.suggestions[0].clone()))).unwrap()[0]).unwrap();
    assert_eq!(said["result"], json!({ "permissions": asked, "scope": "session" }));
    let a = ask(&mut c, 72, "item/permissions/requestApproval", json!({ "itemId": "p", "permissions": asked }));
    let said: Value = serde_json::from_str(&c.answer(&a.request_id, &decision("allow")).unwrap()[0]).unwrap();
    assert_eq!(said["result"]["scope"], "turn");
}

#[test]
fn deny_with_what_to_do_instead_declines_then_says_it() {
    let (mut c, _) = run(NEW, Start::New("x".into()));
    c.read(&json!({ "method": "turn/started", "params": { "turn": { "id": "T9" } } }).to_string());
    let a = match c.read(&json!({ "id": 7, "method": "item/fileChange/requestApproval", "params": { "itemId": "f" } }).to_string()).0.pop() { Some(HostedEvent::Ask(a)) => a, e => panic!("{e:?}") };
    let lines = c.answer(&a.request_id, &Answer::Decision(Decision { behavior: "deny".into(), message: Some("write it under docs/".into()), answers: None, permission: None })).unwrap();
    let (first, then): (Value, Value) = (serde_json::from_str(&lines[0]).unwrap(), serde_json::from_str(&lines[1]).unwrap());
    assert_eq!(first["result"]["decision"], "decline");
    assert_eq!((then["method"].as_str(), then["params"]["expectedTurnId"].as_str()), (Some("turn/steer"), Some("T9")));
}

#[test]
fn a_message_starts_a_turn_steers_one_running_and_waits_while_the_conversation_opens() {
    let mut c = Codex::new(&spec(Start::New("x".into()), ""));
    c.opening();
    assert!(c.message("early").is_empty(), "held until the conversation is open");
    c.read(&json!({ "id": 1, "result": {} }).to_string());
    c.read(CONFIG);
    c.read(HOOKS);
    let (_, sent) = c.read(&json!({ "id": 2, "result": { "thread": { "id": "T1" } } }).to_string());
    let held: Value = serde_json::from_str(&sent[0]).unwrap();
    assert_eq!((held["method"].as_str(), held["params"]["input"][0]["text"].as_str()), (Some("turn/start"), Some("early")));
    c.read(&json!({ "method": "turn/started", "params": { "turn": { "id": "U1" } } }).to_string());
    let steer: Value = serde_json::from_str(&c.message("more")[0]).unwrap();
    assert_eq!((steer["method"].as_str(), steer["params"]["expectedTurnId"].as_str()), (Some("turn/steer"), Some("U1")));
    let stop: Value = serde_json::from_str(&c.interrupt()[0]).unwrap();
    assert_eq!((stop["method"].as_str(), stop["params"]["turnId"].as_str()), (Some("turn/interrupt"), Some("U1")));
    // Refused (its turn was ending): never taken, so it goes again as a turn of its own (#1125)…
    let refused = json!({ "id": steer["id"], "error": { "code": -32600, "message": "expected active turn id" } }).to_string();
    let (es, again) = c.read(&refused);
    assert!(es.is_empty(), "not reported as not sent: {es:?}");
    let again: Value = serde_json::from_str(&again[0]).unwrap();
    assert_eq!((again["method"].as_str(), again["params"]["input"][0]["text"].as_str()), (Some("turn/start"), Some("more")));
    // …and only a turn/start refused is a message not taken (once: never round again).
    let refused = json!({ "id": again["id"], "error": { "code": -32600, "message": "thread not found" } }).to_string();
    assert!(matches!(c.read(&refused).0.as_slice(), [HostedEvent::NotTaken { text, .. }] if text == "more"));
}

/// As a real Codex (0.171) answered: a steer that lands as its turn completes is refused ("no active turn to steer"),
/// after the turn/completed. It goes again as a new turn, with the model picked, and is taken there (#1125).
#[test]
fn a_message_that_lands_as_its_turn_ends_goes_again_as_a_new_turn() {
    let mut c = Codex::new(&spec(Start::New("x".into()), ""));
    c.opening();
    c.read(&json!({ "id": 1, "result": {} }).to_string());
    c.read(CONFIG);
    c.read(HOOKS);
    c.read(&json!({ "id": 2, "result": { "thread": { "id": "T1" } } }).to_string());
    c.message_with_model("count to 30", "m2");
    c.read(&json!({ "method": "turn/started", "params": { "turn": { "id": "U1" } } }).to_string());
    let steer: Value = serde_json::from_str(&c.message("Say LATE.")[0]).unwrap();
    assert_eq!(steer["method"], "turn/steer");
    c.read(&json!({ "method": "turn/completed", "params": { "turn": { "id": "U1", "status": "completed" } } }).to_string());
    assert!(!c.in_turn());
    let refused = json!({ "id": steer["id"], "error": { "code": -32600, "message": "no active turn to steer" } }).to_string();
    let (es, lines) = c.read(&refused);
    assert!(es.is_empty(), "{es:?}");
    let again: Value = serde_json::from_str(&lines[0]).unwrap();
    assert_eq!((again["method"].as_str(), again["params"]["input"][0]["text"].as_str(), again["params"]["model"].as_str()), (Some("turn/start"), Some("Say LATE."), Some("m2")));
    c.read(&json!({ "method": "turn/started", "params": { "turn": { "id": "U2" } } }).to_string());
    let taken = json!({ "method": "item/completed", "params": { "item": { "type": "userMessage", "id": "i", "content": [{ "type": "text", "text": "Say LATE." }] } } }).to_string();
    assert_eq!(c.read(&taken).0, vec![HostedEvent::Taken { text: "Say LATE.".into() }]);
}

/// Cue's log of its own lines, read again after a restart: a steer is known as one, so its refusal still goes again.
#[test]
fn a_steer_read_back_from_the_log_still_goes_again_when_refused() {
    let mut c = Codex::new(&spec(Start::New("x".into()), ""));
    c.opening();
    c.read(&json!({ "id": 1, "result": {} }).to_string());
    c.read(CONFIG);
    c.read(HOOKS);
    c.read(&json!({ "id": 2, "result": { "thread": { "id": "T1" } } }).to_string());
    c.wrote(&json!({ "jsonrpc": "2.0", "id": 7, "method": "turn/steer", "params": { "threadId": "T1", "expectedTurnId": "U1", "input": [{ "type": "text", "text": "more" }] } }).to_string());
    let (_, lines) = c.read(&json!({ "id": 7, "error": { "message": "no active turn to steer" } }).to_string());
    let again: Value = serde_json::from_str(&lines[0]).unwrap();
    assert_eq!((again["method"].as_str(), again["id"].as_u64()), (Some("turn/start"), Some(8)));
}

#[test]
fn a_request_cue_doesnt_know_is_refused_at_once() {
    let mut c = Codex::new(&spec(Start::New("x".into()), ""));
    let (es, lines) = c.read(&json!({ "id": 5, "method": "account/chatgptAuthTokens/refresh", "params": {} }).to_string());
    assert!(es.is_empty());
    let r: Value = serde_json::from_str(&lines[0]).unwrap();
    assert_eq!((r["id"].as_u64(), r["error"]["code"].as_i64()), (Some(5), Some(-32601)));
}

#[test]
fn a_resumed_conversation_answers_from_what_came_before() {
    let (c, es) = run(include_str!("fixtures/codex_resume.jsonl"), Start::Resume("01a1b9b2-d1a0-71e2-88a9-df79897d8d8d".into()));
    assert_eq!(c.session_id().as_deref(), Some("01a1b9b2-d1a0-71e2-88a9-df79897d8d8d"));
    assert!(es.iter().any(|e| matches!(e, HostedEvent::TurnEnded { text, failed: false, .. } if text == "late")), "{es:?}");
}

/// A form an MCP server asks through Codex (#1135), as Codex 0.171 sent it (its turn metadata left out): a card
/// with its question and whose it is, not the server's name twice; Allow accepts it with nothing filled in.
#[test]
fn an_mcp_servers_form_is_a_card_with_its_question() {
    let line = r#"{"method":"mcpServer/elicitation/request","id":0,"params":{"threadId":"T1","turnId":"U1","serverName":"node_repl","environmentId":null,"mode":"form","_meta":{"callId":"exec-1","codex_approval_kind":"mcp_tool_call","connector_id":"computer-use","connector_name":"Computer Use","persist":["session","always"],"riskLevel":"low","tool_name":"get_app_state","tool_params":{"app":"dev.spacegrowth.cue"},"tool_params_display":[{"display_name":"App","name":"app","value":"Cue"}]},"message":"Allow Computer Use to use \"Cue\"?","requestedSchema":{"type":"object","properties":{}}}}"#;
    let mut c = Codex::new(&spec(Start::New("x".into()), ""));
    let (es, lines) = c.read(line);
    assert!(lines.is_empty(), "kept for your answer, not refused: {lines:?}");
    let [HostedEvent::Ask(a)] = es.as_slice() else { panic!("{es:?}") };
    assert_eq!((a.kind, a.server.as_str(), a.message.as_str()), (AskKind::Input, "node_repl", "Allow Computer Use to use \"Cue\"?"));
    assert_eq!(a.form, json!({ "type": "object", "properties": {} }));
    let sent = c.answer(&a.request_id, &Answer::Input { action: super::InputAction::Accept, content: json!({}) }).unwrap();
    let r: Value = serde_json::from_str(&sent[0]).unwrap();
    assert_eq!((r["id"].as_u64(), r["result"].clone()), (Some(0), json!({ "action": "accept", "content": {} })));
}

#[test]
fn a_commands_card_shows_all_it_runs_not_only_its_first_part() {
    let mut c = Codex::new(&spec(Start::New("x".into()), ""));
    let card = |c: &mut Codex, id: u64, params: Value| match c.read(&json!({ "id": id, "method": "item/commandExecution/requestApproval", "params": params }).to_string()).0.pop() { Some(HostedEvent::Ask(a)) => a.input["command"].as_str().unwrap().to_string(), e => panic!("{e:?}") };
    let both = json!({ "itemId": "i", "command": "/bin/zsh -lc 'cargo test && rm -rf x'", "commandActions": [{ "type": "unknown", "command": "cargo test" }, { "type": "unknown", "command": "rm -rf x" }] });
    assert_eq!(card(&mut c, 1, both), "cargo test && rm -rf x", "not its first part alone");
    let quoted = json!({ "itemId": "i", "command": r#"/bin/zsh -lc 'echo '"'"'hi there'"'"' > out.txt'"# });
    assert_eq!(card(&mut c, 2, quoted), "echo 'hi there' > out.txt");
    assert_eq!(card(&mut c, 3, json!({ "itemId": "i", "command": "bash -c \"say \\\"hi\\\" \\$HOME\"" })), "say \"hi\" $HOME");
    assert_eq!(card(&mut c, 4, json!({ "itemId": "i", "command": "ls -la" })), "ls -la", "no shell around it: as it is");
    assert_eq!(card(&mut c, 5, json!({ "itemId": "i", "command": "/bin/zsh -lc 'open" })), "/bin/zsh -lc 'open", "one that doesn't read: whole");
    assert_eq!(card(&mut c, 6, json!({ "itemId": "i", "command": ["/bin/bash", "-lc", "make && make install"] })), "make && make install");
}

#[test]
fn a_command_with_more_than_words_outside_its_quotes_shows_whole() {
    let mut c = Codex::new(&spec(Start::New("x".into()), ""));
    let card = |c: &mut Codex, id: u64, command: &str| match c.read(&json!({ "id": id, "method": "item/commandExecution/requestApproval", "params": { "itemId": "i", "command": command } }).to_string()).0.pop() { Some(HostedEvent::Ask(a)) => a.input["command"].as_str().unwrap().to_string(), e => panic!("{e:?}") };
    let mut id = 0;
    for tail in [";rm -rf x", "&rm -rf x", "&&rm x", "|tee y", "||rm x", ">y", "<y", "$(rm x)", "`rm x`", "$HOME", "(rm x)", "\nrm x", " #rm", " *", " ~/x"] {
        id += 1;
        let line = format!("/bin/zsh -lc 'a'{tail}");
        assert_eq!(card(&mut c, id, &line), line, "never `a` alone: {tail:?}");
    }
    // Inside double quotes, `$` and a backquote are still the outer shell's: whole too. Inside single quotes, words.
    assert_eq!(card(&mut c, 90, "bash -c \"echo $HOME\""), "bash -c \"echo $HOME\"");
    assert_eq!(card(&mut c, 91, "bash -c \"echo `id`\""), "bash -c \"echo `id`\"");
    assert_eq!(card(&mut c, 92, "/bin/zsh -lc 'a; rm x | y > z'"), "a; rm x | y > z");
}

#[test]
fn only_a_shell_by_its_own_name_has_its_script_taken_out() {
    let mut c = Codex::new(&spec(Start::New("x".into()), ""));
    let ask = |c: &mut Codex, id: u64, params: Value| match c.read(&json!({ "id": id, "method": "item/commandExecution/requestApproval", "params": params }).to_string()).0.pop() { Some(HostedEvent::Ask(a)) => a, e => panic!("{e:?}") };
    let command = |c: &mut Codex, id: u64, line: Value| ask(c, id, json!({ "itemId": "i", "command": line })).input["command"].as_str().unwrap().to_string();
    assert_eq!(command(&mut c, 1, json!("ssh -c aes128 host")), "ssh -c aes128 host");
    assert_eq!(command(&mut c, 2, json!("ssh -c 'rm x'")), "ssh -c 'rm x'", "ssh isn't a shell");
    assert_eq!(command(&mut c, 3, json!("git push -c x")), "git push -c x");
    assert_eq!(command(&mut c, 4, json!("push -c 'rm x'")), "push -c 'rm x'");
    for shell in ["sh", "/bin/bash", "zsh", "/usr/bin/dash", "ksh", "/opt/homebrew/bin/fish"] {
        assert_eq!(command(&mut c, 5, json!(format!("{shell} -c 'ls'"))), "ls", "{shell}");
    }
    // A rule's title: an ssh command keeps its own words.
    let a = ask(&mut c, 6, json!({ "itemId": "i", "command": "ssh -c aes128 host", "proposedExecpolicyAmendment": ["ssh", "-c", "aes128"] }));
    assert_eq!(a.suggestions.as_array().unwrap().last().unwrap()["title"], "Always allow “ssh -c aes128 …”");
}

#[test]
fn a_command_given_as_its_words_keeps_their_quoting() {
    let mut c = Codex::new(&spec(Start::New("x".into()), ""));
    let command = |c: &mut Codex, id: u64, words: Value| match c.read(&json!({ "id": id, "method": "item/commandExecution/requestApproval", "params": { "itemId": "i", "command": words } }).to_string()).0.pop() { Some(HostedEvent::Ask(a)) => a.input["command"].as_str().unwrap().to_string(), e => panic!("{e:?}") };
    assert_eq!(command(&mut c, 1, json!(["rm", "a b"])), "rm 'a b'");
    assert_eq!(command(&mut c, 2, json!(["echo", "it's"])), r#"echo 'it'\''s'"#);
    assert_eq!(command(&mut c, 3, json!(["echo", ""])), "echo ''");
    assert_eq!(command(&mut c, 4, json!(["echo", "a;b", "$HOME"])), "echo 'a;b' '$HOME'");
    assert_eq!(command(&mut c, 5, json!(["git", "commit", "-m", "x", "--author=a@b.c"])), "git commit -m x --author=a@b.c", "plain words as they are");
}

/// As Codex 0.178 asks: a site the command would reach, and what kind of approval it is, reach Cue's gate with the card.
#[test]
fn a_commands_site_and_kind_reach_its_card() {
    let mut c = Codex::new(&spec(Start::New("x".into()), ""));
    let input = |c: &mut Codex, id: u64, params: Value| match c.read(&json!({ "id": id, "method": "item/commandExecution/requestApproval", "params": params }).to_string()).0.pop() { Some(HostedEvent::Ask(a)) => a.input, e => panic!("{e:?}") };
    let net = json!({ "host": "example.com", "protocol": "https" });
    let a = input(&mut c, 1, json!({ "itemId": "i", "command": "curl example.com", "reason": "fetch it", "networkApprovalContext": net, "kind": "command" }));
    assert_eq!((a["command"].clone(), a["description"].clone(), a["networkApprovalContext"].clone(), a["kind"].clone()), (json!("curl example.com"), json!("fetch it"), net, json!("command")));
    let a = input(&mut c, 2, json!({ "itemId": "i", "command": "cat", "kind": "writeStdin", "networkApprovalContext": null }));
    assert_eq!(a["kind"], "writeStdin");
    assert!(a.get("networkApprovalContext").is_none(), "null: left out");
    let a = input(&mut c, 3, json!({ "itemId": "i", "command": "ls" }));
    assert!(a.get("kind").is_none() && a.get("networkApprovalContext").is_none(), "an older Codex: neither");
    assert!(a.get("cwd").is_none(), "no folder said: none on the card");
    let a = input(&mut c, 4, json!({ "itemId": "i", "command": "make", "cwd": "/work/demo/sub" }));
    assert_eq!(a["cwd"], "/work/demo/sub", "where it would run");
}

/// A file moved (`update` with a `move_path`): the card names where it lands too, so the copy guard checks both.
#[test]
fn a_moved_files_card_names_where_it_lands() {
    let mut c = Codex::new(&spec(Start::New("x".into()), ""));
    let changes = json!([
        { "path": "/work/demo/a.txt", "kind": { "type": "update", "move_path": "/tmp/elsewhere/a.txt" }, "diff": "" },
        { "path": "/work/demo/b.txt", "kind": { "type": "update", "move_path": null }, "diff": "@@ -1 +1 @@\n-x\n+y" },
        { "path": "/work/demo/c.txt", "kind": { "type": "add" }, "diff": "+new" }
    ]);
    c.read(&json!({ "method": "item/started", "params": { "item": { "type": "fileChange", "id": "f1", "changes": changes } } }).to_string());
    let a = match c.read(&json!({ "id": 9, "method": "item/fileChange/requestApproval", "params": { "itemId": "f1" } }).to_string()).0.pop() { Some(HostedEvent::Ask(a)) => a, e => panic!("{e:?}") };
    assert_eq!(a.input["files"], json!(["/work/demo/a.txt", "/tmp/elsewhere/a.txt", "/work/demo/b.txt", "/work/demo/c.txt"]), "out of the folder: named");
    assert_eq!(a.input["file_path"], "/work/demo/a.txt");
    assert_eq!(a.input["changes"], json!([
        { "path": "/work/demo/a.txt", "kind": "update", "move_path": "/tmp/elsewhere/a.txt" },
        { "path": "/work/demo/b.txt", "kind": "update" },
        { "path": "/work/demo/c.txt", "kind": "add" }
    ]), "each file's kind of change, by its path");
}

/// Codex's questions (`request_user_input`): a question card, one choice each (Codex has no pick-any), and the choice
/// goes back under each question's id.
#[test]
fn a_question_is_a_card_of_one_choice_answered_under_its_id() {
    let (mut c, _) = run(NEW, Start::New("x".into()));
    let q = json!({ "id": 90, "method": "item/tool/requestUserInput", "params": { "threadId": "t", "turnId": "u", "itemId": "i", "questions": [
        { "id": "db", "header": "Database", "question": "Which database?", "options": [{ "label": "Postgres", "description": "" }, { "label": "SQLite", "description": "" }] }
    ] } });
    let a = match c.read(&q.to_string()).0.pop() { Some(HostedEvent::Ask(a)) => a, e => panic!("{e:?}") };
    assert_eq!((a.kind, a.tool_name.as_str()), (AskKind::Question, "AskUserQuestion"));
    assert_eq!(a.input["questions"][0]["question"], "Which database?");
    assert_eq!(a.input["questions"][0]["multiSelect"], false, "one choice");
    assert_eq!(a.input["questions"][0]["options"][1]["label"], "SQLite");
    let answer = Answer::Decision(Decision { behavior: "allow".into(), message: None, answers: Some(json!({ "Which database?": "SQLite" })), permission: None });
    let said: Value = serde_json::from_str(&c.answer(&a.request_id, &answer).unwrap()[0]).unwrap();
    assert_eq!((said["id"].clone(), said["result"]["answers"].clone()), (json!(90), json!({ "db": { "answers": ["SQLite"] } })));
}

/// + New's Permissions as the conversation Codex opens: Ask holds back every command it doesn't know to be safe and
/// every edit (`untrusted`); Edits keeps Codex's own approval policy and lets it write in its folder; Skip all asks
/// nothing and leaves the sandbox.
#[test]
fn each_mode_opens_the_conversation_with_codexs_approval_policy_and_sandbox() {
    let opened = |perm: &str| {
        let p = Codex::new(&spec(Start::New("x".into()), perm)).open["params"].clone();
        (p.get("approvalPolicy").and_then(Value::as_str).map(str::to_string), p.get("sandbox").and_then(Value::as_str).map(str::to_string))
    };
    let s = |v: &str| Some(v.to_string());
    assert_eq!(opened("ask"), (s("untrusted"), s("workspace-write")), "Ask: edits and commands ask first");
    assert_eq!(opened("edits"), (None, s("workspace-write")), "Edits: no approval policy of Cue's, and it writes in its folder");
    assert_eq!(opened("skip"), (s("never"), s("danger-full-access")));
    assert_eq!(opened(""), (None, None), "nothing picked: Codex's own config");
}
