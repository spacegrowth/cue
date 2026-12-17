//! Pi's protocol over lines a real Pi wrote (fixtures/pi_rpc.jsonl: Pi 0.87.1 in RPC mode with DeepSeek, Cue's
//! extension loaded; the streaming updates and system prompt left out, as Cue ignores them). The run: a message
//! answered; a message whose command was gated, with a second message sent mid-turn; a command stopped by abort.

use super::pi::Pi;
use super::protocol::Protocol;
use super::{Answer, AskKind, HostedEvent, InputAction};
use crate::model::Decision;
use serde_json::{json, Value};

fn events(lines: &str) -> Vec<HostedEvent> {
    let mut p = Pi::default();
    lines.lines().flat_map(|l| p.read(l).0).collect()
}

fn decision(behavior: &str, answers: Option<Value>) -> Answer {
    Answer::Decision(Decision { behavior: behavior.into(), message: None, answers, permission: None })
}

#[test]
fn turns_start_take_your_messages_say_and_end_in_order() {
    let es = events(include_str!("fixtures/pi_rpc.jsonl"));
    let order: Vec<String> = es.iter().filter_map(|e| match e {
        HostedEvent::TurnStarted => Some("start".into()),
        HostedEvent::Taken { text } => Some(format!("taken:{}", text.split_whitespace().take(2).collect::<Vec<_>>().join(" "))),
        HostedEvent::TurnEnded { .. } => Some("end".into()),
        _ => None,
    }).collect();
    assert_eq!(order, ["start", "taken:Reply with", "end", "start", "taken:Run the", "taken:Also say", "end", "start", "taken:Run the", "end"]);
}

#[test]
fn a_turns_end_says_its_last_words_and_what_it_cost_so_far() {
    let es = events(include_str!("fixtures/pi_rpc.jsonl"));
    let ends: Vec<(String, bool, f64)> = es.iter().filter_map(|e| if let HostedEvent::TurnEnded { text, failed, cost_usd, unprompted } = e { assert!(!unprompted); Some((text.clone(), *failed, *cost_usd)) } else { None }).collect();
    assert_eq!(ends[0].0, "ok");
    assert!(ends[1].0.contains("BANANA"), "the message sent mid-turn was read in the same turn: {ends:?}");
    assert!(!ends[0].1 && !ends[1].1, "{ends:?}");
    assert!(ends[2].1, "the last turn's abort came from outside this protocol (no interrupt was written): Pi calls it an error: {ends:?}");
    assert!(ends[0].2 > 0.0 && ends[1].2 > ends[0].2 && ends[2].2 >= ends[1].2, "running total: {ends:?}");
}

#[test]
fn its_tool_calls_and_their_results_pair_up_and_an_aborted_one_failed() {
    let es = events(include_str!("fixtures/pi_rpc.jsonl"));
    let calls: Vec<(String, Value)> = es.iter().filter_map(|e| if let HostedEvent::ToolCall { id, name, input, .. } = e { assert_eq!(name, "bash"); Some((id.clone(), input.clone())) } else { None }).collect();
    let results: Vec<(String, bool)> = es.iter().filter_map(|e| if let HostedEvent::ToolResult { id, failed, .. } = e { Some((id.clone(), *failed)) } else { None }).collect();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].1["command"], "sleep 4 && echo first-done");
    assert_eq!(results, vec![(calls[0].0.clone(), false), (calls[1].0.clone(), true)]);
}

#[test]
fn a_message_goes_as_a_prompt_that_steers_when_it_is_busy_and_stop_aborts() {
    let mut p = Pi::default();
    let m: Value = serde_json::from_str(&p.message("add a test")[0]).unwrap();
    assert_eq!((m["type"].as_str(), m["message"].as_str(), m["streamingBehavior"].as_str()), (Some("prompt"), Some("add a test"), Some("steer")));
    let a: Value = serde_json::from_str(&p.interrupt()[0]).unwrap();
    assert_eq!(a["type"], "abort");
    assert_ne!(m["id"], a["id"]);
}

#[test]
fn a_message_pi_turns_down_is_not_taken_with_why() {
    let mut p = Pi::default();
    let m: Value = serde_json::from_str(&p.message("carry on")[0]).unwrap();
    let ok = json!({ "id": m["id"], "type": "response", "command": "prompt", "success": true }).to_string();
    assert!(p.read(&ok).0.is_empty(), "accepted: its events say the rest");
    let m: Value = serde_json::from_str(&p.message("and this")[0]).unwrap();
    let no = json!({ "id": m["id"], "type": "response", "command": "prompt", "success": false, "error": "No API key found for deepseek.\n\nUse /login to log in" }).to_string();
    match p.read(&no).0.as_slice() {
        [HostedEvent::NotTaken { text, why }] => assert_eq!((text.as_str(), why.as_str()), ("and this", "No API key found for deepseek.")),
        es => panic!("{es:?}"),
    }
}

#[test]
fn a_dialog_is_a_card_answered_as_the_dialog_takes_it() {
    let mut p = Pi::default();
    let line = |v: Value| v.to_string();
    let ask = |es: Vec<HostedEvent>| match es.into_iter().next() { Some(HostedEvent::Ask(a)) => a, e => panic!("{e:?}") };
    // A choice: a question with its options; the one you pick goes back.
    let a = ask(p.read(&line(json!({ "type": "extension_ui_request", "id": "d1", "method": "select", "title": "Which branch?", "options": ["main", "dev"] }))).0);
    assert_eq!((a.kind, a.input["questions"][0]["options"][1]["label"].as_str()), (AskKind::Question, Some("dev")));
    let r: Value = serde_json::from_str(&p.answer("d1", &decision("allow", Some(json!({ "Which branch?": "dev" })))).unwrap()[0]).unwrap();
    assert_eq!((r["id"].as_str(), r["value"].as_str()), (Some("d1"), Some("dev")));
    assert!(p.answer("d1", &decision("allow", None)).is_err(), "answered once");
    // Yes or no.
    ask(p.read(&line(json!({ "type": "extension_ui_request", "id": "d2", "method": "confirm", "title": "Delete it?" }))).0);
    let r: Value = serde_json::from_str(&p.answer("d2", &decision("allow", Some(json!({ "Delete it?": "No" })))).unwrap()[0]).unwrap();
    assert_eq!(r["confirmed"], false);
    // A line to type: a form with one field; declined, it's cancelled.
    let a = ask(p.read(&line(json!({ "type": "extension_ui_request", "id": "d3", "method": "input", "title": "Ticket number?" }))).0);
    assert_eq!((a.kind, a.message.as_str()), (AskKind::Input, "Ticket number?"));
    let r: Value = serde_json::from_str(&p.answer("d3", &Answer::Input { action: InputAction::Decline, content: Value::Null }).unwrap()[0]).unwrap();
    assert_eq!(r["cancelled"], true);
    // A status line asks nothing.
    assert!(p.read(&line(json!({ "type": "extension_ui_request", "id": "n1", "method": "setStatus", "text": "busy" }))).0.is_empty());
}

#[test]
fn a_turn_you_stopped_ends_as_stopped_not_failed() {
    let mut p = Pi::default();
    p.read(r#"{"type":"agent_start"}"#);
    p.read(r#"{"type":"message_end","message":{"role":"assistant","content":[{"type":"text","text":"Running it now."}]}}"#);
    p.interrupt();
    let es: Vec<HostedEvent> = [r#"{"type":"message_end","message":{"role":"assistant","content":[],"stopReason":"error","errorMessage":"This operation was aborted"}}"#, r#"{"type":"agent_settled"}"#].iter().flat_map(|l| p.read(l).0).collect();
    assert!(matches!(es.last(), Some(HostedEvent::TurnEnded { failed: false, text, .. }) if text == "Running it now."), "{es:?}");
}

#[test]
fn a_reply_that_failed_ends_the_turn_as_failed_with_why() {
    let mut p = Pi::default();
    let es: Vec<HostedEvent> = [r#"{"type":"agent_start"}"#, r#"{"type":"message_end","message":{"role":"assistant","content":[],"stopReason":"error","errorMessage":"401 invalid api key"}}"#, r#"{"type":"agent_settled"}"#].iter().flat_map(|l| p.read(l).0).collect();
    assert!(matches!(es.last(), Some(HostedEvent::TurnEnded { failed: true, text, unprompted: true, .. }) if text == "401 invalid api key"), "{es:?}");
}

#[test]
fn cues_own_gate_asks_through_a_dialog_and_gets_the_decision_back() {
    let mut p = Pi::default();
    let gate = |id: &str, ask: Value| json!({ "type": "extension_ui_request", "id": id, "method": "input", "title": "cue:ask", "placeholder": ask.to_string() }).to_string();
    let ask = |es: Vec<HostedEvent>| match es.into_iter().next() { Some(HostedEvent::Ask(a)) => a, e => panic!("{e:?}") };
    let value = |lines: Vec<String>| -> Value { let r: Value = serde_json::from_str(&lines[0]).unwrap(); serde_json::from_str(r["value"].as_str().unwrap()).unwrap() };
    // A gated command: a permission card for the tool call, not a form.
    let a = ask(p.read(&gate("g1", json!({ "kind": "permission", "tool_name": "bash", "tool_input": { "command": "rm -rf target" } }))).0);
    assert_eq!((a.kind, a.tool_name.as_str(), a.input["command"].as_str(), a.request_id.as_str()), (AskKind::Permission, "bash", Some("rm -rf target"), "g1"));
    let d = value(p.answer("g1", &Answer::Decision(Decision { behavior: "deny".into(), message: Some("use cargo clean".into()), ..Default::default() })).unwrap());
    assert_eq!((d["behavior"].as_str(), d["message"].as_str()), (Some("deny"), Some("use cargo clean")));
    // Its ask_user: a question card; the answer goes back as the decision's answers.
    let a = ask(p.read(&gate("g2", json!({ "kind": "question", "tool_name": "ask_user", "tool_input": { "questions": [{ "question": "Which?", "options": [{ "label": "A" }] }] } }))).0);
    assert_eq!((a.kind, a.tool_name.as_str()), (AskKind::Question, "ask_user"));
    let d = value(p.answer("g2", &decision("allow", Some(json!({ "Which?": "A" })))).unwrap());
    assert_eq!(d["answers"]["Which?"], "A");
    // Gone unanswered (a form's answer can't be one): a denial, so the gate never lets it through.
    ask(p.read(&gate("g3", json!({ "kind": "permission", "tool_name": "bash", "tool_input": { "command": "sudo ls" } }))).0);
    assert_eq!(value(p.answer("g3", &Answer::Input { action: InputAction::Cancel, content: Value::Null }).unwrap())["behavior"], "deny");
    // Anything that only looks like it is another extension's dialog: a form, answered as typed.
    let a = ask(p.read(&json!({ "type": "extension_ui_request", "id": "x1", "method": "input", "title": "cue:ask", "placeholder": "not json" }).to_string()).0);
    assert_eq!(a.kind, AskKind::Input);
}

/// Pi's answer to Cue's opening `get_state`, as Pi 0.87 writes it (rpc-mode.js), less the fields Cue ignores.
pub(super) const STATE_ANSWER: &str = r#"{"id":"cue-state","type":"response","command":"get_state","success":true,"data":{"thinkingLevel":"medium","isStreaming":false,"sessionFile":"/Users/x/.pi/agent/sessions/--work-app--/2026-12-14T10-00-00-000Z_p1.jsonl","sessionId":"p1","messageCount":0}}"#;

#[test]
fn it_opens_by_asking_where_the_conversation_is_and_is_ready_once_pi_says() {
    let mut p = Pi::default();
    let asked: Value = serde_json::from_str(&p.opening()[0]).unwrap();
    assert_eq!((asked["type"].as_str(), asked["id"].as_str()), (Some("get_state"), Some("cue-state")));
    assert!(!p.ready() && p.transcript().is_none(), "not open until Pi answers");
    assert!(p.read(STATE_ANSWER).0.is_empty(), "nothing to show for it");
    assert!(p.ready());
    assert_eq!(p.transcript().as_deref(), Some("/Users/x/.pi/agent/sessions/--work-app--/2026-12-14T10-00-00-000Z_p1.jsonl"));
    // A message sent after it is still Cue's own, numbered apart from the opening.
    let m: Value = serde_json::from_str(&p.message("hi")[0]).unwrap();
    assert_eq!(m["id"], "cue-1");
}

#[test]
fn a_pi_that_cant_say_where_still_opens() {
    let mut p = Pi::default();
    p.opening();
    p.read(r#"{"id":"cue-state","type":"response","command":"get_state","success":false,"error":"no"}"#);
    assert!(p.ready() && p.transcript().is_none());
}

#[test]
fn pictures_go_in_the_prompt_as_pis_image_blocks() {
    let mut p = Pi::default();
    let images = [super::Image { mime: "image/png".into(), data: "iVBORw==".into() }];
    let m: Value = serde_json::from_str(&p.message_with_images("what is this? /tmp/a.png", &images, None)[0]).unwrap();
    assert_eq!(m["message"], "what is this? /tmp/a.png");
    assert_eq!(m["images"], json!([{ "type": "image", "data": "iVBORw==", "mimeType": "image/png" }]));
    let plain: Value = serde_json::from_str(&p.message("hi")[0]).unwrap();
    assert!(plain.get("images").is_none());
}

#[test]
fn its_compactions_start_and_end_and_one_without_a_summary_failed() {
    let es = events(concat!(
        r#"{"type":"compaction_start","reason":"manual"}"#, "\n",
        r#"{"type":"compaction_end","reason":"manual","result":{"summary":"s","tokensBefore":9},"aborted":false,"willRetry":false}"#, "\n",
        r#"{"type":"compaction_end","reason":"manual","aborted":true,"willRetry":false}"#, "\n",
        r#"{"type":"compaction_end","reason":"threshold","aborted":false,"willRetry":false,"errorMessage":"no key"}"#,
    ));
    assert_eq!(es, vec![HostedEvent::Compacting { done: false }, HostedEvent::Compacting { done: true }, HostedEvent::Compacting { done: true }, HostedEvent::CompactFailed]);
}

/// Pi's own requests (compact, set_model) go with an id of Cue's, and Pi's `response` to it is their answer: its data,
/// or why it refused.
#[test]
fn its_own_requests_are_answered_by_its_response_with_that_id() {
    use super::{Agent, Program, Spec, Start};
    let spec = Spec { agent: Agent::Pi, cwd: "/tmp".into(), start: Start::fresh(), permissions: String::new(), model: None, args: vec![], program: Program::Agent, machine: String::new() };
    let d = super::driver::Driver::new(&spec, std::sync::Arc::new(|_: &str, _| {}));
    let asked = d.control(json!({ "type": "compact" })).unwrap();
    let line: Value = serde_json::from_str(&asked.lines[0]).unwrap();
    assert_eq!((line["type"].as_str(), line["id"].as_str()), (Some("compact"), Some("cue-1")));
    d.read(r#"{"id":"cue-1","type":"response","command":"compact","success":true,"data":{"summary":"s"}}"#);
    assert_eq!(asked.answer(std::time::Duration::from_secs(1)).unwrap()["summary"], "s");
    let refused = d.control(json!({ "type": "compact" })).unwrap();
    d.read(r#"{"id":"cue-2","type":"response","command":"compact","success":false,"error":"Nothing to compact"}"#);
    assert_eq!(refused.answer(std::time::Duration::from_secs(1)), Err("Nothing to compact".to_string()));
}

/// #1712: Cue's extension says its MCP servers' state on Pi's status line `cue:mcp`; Cue asks with its command, and
/// the ask is answered with the state said before Pi's "done" (as a real Pi orders them: tests/pi_mcp_real.test.js).
#[test]
fn an_mcp_ask_goes_as_the_extensions_command_and_is_answered_with_the_state_it_said() {
    let mut p = Pi::default();
    let (id, lines) = p.control(json!({ "type": "cue_mcp", "ask": { "action": "off", "server": "linear" } })).unwrap();
    let line: Value = serde_json::from_str(&lines[0]).unwrap();
    assert_eq!(line, json!({ "id": id, "type": "prompt", "message": r#"/cue-mcp {"action":"off","server":"linear"}"# }));
    let state = json!({ "servers": [{ "name": "linear", "status": "disabled", "tools": [] }] });
    let status = json!({ "type": "extension_ui_request", "id": "u1", "method": "setStatus", "statusKey": "cue:mcp", "statusText": state.to_string() });
    assert!(p.read(&status.to_string()).0.is_empty(), "no card for it");
    p.read(&json!({ "id": id, "type": "response", "command": "prompt", "success": true }).to_string());
    assert_eq!(p.control_answer(&id, Ok(Value::Null)), Ok(state.clone()));
    // Another of Cue's requests is answered as Pi said it; a refusal stays one.
    assert_eq!(p.control_answer("cue-99", Ok(json!({ "x": 1 }))), Ok(json!({ "x": 1 })));
    let (again, _) = p.control(json!({ "type": "cue_mcp", "ask": { "action": "status" } })).unwrap();
    assert_eq!(p.control_answer(&again, Err("no answer in 20 s".into())), Err("no answer in 20 s".into()));
    // An extension that never said any (an older one): an empty list.
    let mut old = Pi::default();
    let (id, _) = old.control(json!({ "type": "cue_mcp", "ask": {} })).unwrap();
    assert_eq!(old.control_answer(&id, Ok(Value::Null)), Ok(json!({ "servers": [] })));
}

#[test]
fn an_mcp_ask_read_back_from_the_log_is_no_message_of_yours() {
    let mut p = Pi::default();
    p.wrote(r#"{"id":"cue-4","type":"prompt","message":"/cue-mcp {\"action\":\"status\"}"}"#);
    let es = p.read(r#"{"id":"cue-4","type":"response","command":"prompt","success":false,"error":"busy"}"#).0;
    assert!(es.is_empty(), "nothing said about a message you never sent");
}

/// "Always…" on a hosted Pi's permission card (Pi keeps no allow list): allowed for this session, the same command
/// (or any call of an edit tool) is let through at once, with no card; another command still asks.
#[test]
fn always_on_its_card_lets_the_same_call_through_for_the_session() {
    let mut p = Pi::default();
    let gate = |id: &str, tool: &str, input: Value| json!({ "type": "extension_ui_request", "id": id, "method": "input", "title": "cue:ask", "placeholder": json!({ "kind": "permission", "tool_name": tool, "tool_input": input }).to_string() }).to_string();
    let value = |lines: &[String]| -> Value { let r: Value = serde_json::from_str(&lines[0]).unwrap(); serde_json::from_str(r["value"].as_str().unwrap()).unwrap() };
    let card = |es: Vec<HostedEvent>| match es.into_iter().next() { Some(HostedEvent::Ask(a)) => a, e => panic!("a card: {e:?}") };
    let a = card(p.read(&gate("g1", "bash", json!({ "command": "cargo test" }))).0);
    let titles: Vec<&str> = a.suggestions.as_array().unwrap().iter().filter_map(|s| s["title"].as_str()).collect();
    assert_eq!(titles, ["Allow for this session"]);
    let always = Answer::Decision(Decision { behavior: "allow_always".into(), permission: Some(a.suggestions[0].clone()), ..Default::default() });
    assert_ne!(value(&p.answer("g1", &always).unwrap())["behavior"], "deny", "allowed");
    // The same command again: answered yes at once, no card.
    let (es, out) = p.read(&gate("g2", "bash", json!({ "command": "cargo test" })));
    assert!(es.is_empty(), "{es:?}");
    assert_eq!(value(&out)["behavior"], "allow");
    // Another command still asks; a plain allow lets nothing through later.
    card(p.read(&gate("g3", "bash", json!({ "command": "rm -rf target" }))).0);
    p.answer("g3", &decision("allow", None)).unwrap();
    card(p.read(&gate("g4", "bash", json!({ "command": "rm -rf target" }))).0);
    // An edit allowed always: every edit after it goes through.
    let a = card(p.read(&gate("g5", "edit", json!({ "path": "src/a.rs" }))).0);
    assert_eq!(a.suggestions[0]["where"], "every edit call, until this session ends");
    p.answer("g5", &Answer::Decision(Decision { behavior: "allow_always".into(), ..Default::default() })).unwrap();
    let (es, out) = p.read(&gate("g6", "edit", json!({ "path": "src/b.rs" })));
    assert!(es.is_empty() && value(&out)["behavior"] == "allow");
    // A question is never answered for you, and has no "Always…".
    let q = json!({ "type": "extension_ui_request", "id": "q1", "method": "input", "title": "cue:ask", "placeholder": json!({ "kind": "question", "tool_name": "ask_user", "tool_input": { "questions": [] } }).to_string() });
    let (es, out) = p.read(&q.to_string());
    assert!(out.is_empty());
    assert_eq!(card(es).suggestions, json!([]));
}

/// #1714: a hosted Pi on another machine can't reach Cue's socket, so Cue's rename and its "/" menu are Pi's own RPC
/// requests (Pi 0.87.1, docs/rpc-commands.md): `set_session_name` and `get_commands`, answered by Pi's `response` with
/// that id (its data: `{"commands": [...]}`). Neither is a prompt, so nothing reaches its model or its chat.
#[test]
fn a_rename_and_the_slash_menu_are_pis_own_rpc_requests_answered_by_its_response() {
    use super::{Agent, Program, Spec, Start};
    let spec = Spec { agent: Agent::Pi, cwd: "/tmp".into(), start: Start::fresh(), permissions: String::new(), model: None, args: vec![], program: Program::Agent, machine: String::new() };
    let d = super::driver::Driver::new(&spec, std::sync::Arc::new(|_: &str, _| {}));
    let named = d.control(json!({ "type": "set_session_name", "name": "footer work" })).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&named.lines[0]).unwrap(), json!({ "type": "set_session_name", "name": "footer work", "id": "cue-1" }));
    d.read(r#"{"id":"cue-1","type":"response","command":"set_session_name","success":true}"#);
    assert_eq!(named.answer(std::time::Duration::from_secs(1)), Ok(Value::Null));

    let menu = d.control(json!({ "type": "get_commands" })).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&menu.lines[0]).unwrap(), json!({ "type": "get_commands", "id": "cue-2" }));
    d.read(r#"{"id":"cue-2","type":"response","command":"get_commands","success":true,"data":{"commands":[{"name":"fix-tests","description":"Fix failing tests","source":"prompt","sourceInfo":{"path":"/p/fix-tests.md","source":"local","scope":"project","origin":"top-level"}}]}}"#);
    let said = menu.answer(std::time::Duration::from_secs(1)).unwrap();
    assert_eq!((said["commands"][0]["name"].as_str(), said["commands"][0]["source"].as_str()), (Some("fix-tests"), Some("prompt")));

    // A rename Pi turns down stays a refusal, with Pi's reason.
    let refused = d.control(json!({ "type": "set_session_name", "name": "" })).unwrap();
    d.read(r#"{"id":"cue-3","type":"response","command":"set_session_name","success":false,"error":"Session name cannot be empty"}"#);
    assert_eq!(refused.answer(std::time::Duration::from_secs(1)), Err("Session name cannot be empty".to_string()));
    // Read back from a machine's log: neither is a message of yours.
    let mut p = Pi::default();
    p.wrote(r#"{"type":"set_session_name","name":"x","id":"cue-8"}"#);
    assert!(p.read(r#"{"id":"cue-8","type":"response","command":"set_session_name","success":false,"error":"busy"}"#).0.is_empty());
}

/// Cue's own lines are remembered for their read-back only as hashes, and only the last 512: a long session doesn't
/// keep every message (and its pictures) it ever sent. The latest still count once read back.
#[test]
fn only_its_latest_lines_are_remembered_for_their_read_back() {
    let mut p = Pi::default();
    let first = p.message("the first");
    for i in 0..600 {
        let l = p.message(&format!("m{i}"));
        p.read(&json!({ "id": serde_json::from_str::<Value>(&l[0]).unwrap()["id"], "type": "response", "command": "prompt", "success": true }).to_string());
    }
    p.read(r#"{"id":"cue-1","type":"response","command":"prompt","success":true}"#);
    let last = p.message("the last");
    p.read(r#"{"id":"cue-602","type":"response","command":"prompt","success":true}"#);
    p.wrote(&last[0]);
    assert!(p.read(r#"{"id":"cue-602","type":"response","command":"prompt","success":false,"error":"busy"}"#).0.is_empty(), "the latest: counted once");
    p.wrote(&first[0]);
    let es = p.read(r#"{"id":"cue-1","type":"response","command":"prompt","success":false,"error":"busy"}"#).0;
    assert_eq!(es.len(), 1, "600 lines on, the first is forgotten: {es:?}");
}

/// A log holding two runs of a Pi (it was started again, and numbers its requests from cue-1 again), read back after
/// Cue restarts: the later run's messages and its Stop count, though their ids were the earlier run's; and Cue's next
/// request numbers on past both.
#[test]
fn a_log_of_a_pi_started_again_counts_the_later_runs_lines_too() {
    let mut p = Pi::default();
    for l in [r#"{"id":"cue-1","type":"prompt","message":"first run","streamingBehavior":"steer"}"#, r#"{"id":"cue-2","type":"abort"}"#] {
        p.wrote(l);
    }
    p.read(r#"{"id":"cue-1","type":"response","command":"prompt","success":true}"#);
    // The later run, from cue-1 again.
    p.wrote(r#"{"id":"cue-1","type":"prompt","message":"second run","streamingBehavior":"steer"}"#);
    let es = p.read(r#"{"id":"cue-1","type":"response","command":"prompt","success":false,"error":"No model selected"}"#).0;
    assert_eq!(es, vec![HostedEvent::NotTaken { text: "second run".into(), why: "No model selected".into() }], "the later run's message was counted");
    p.read(r#"{"type":"agent_start"}"#);
    p.wrote(r#"{"id":"cue-2","type":"abort"}"#);
    let es: Vec<_> = [r#"{"type":"message_end","message":{"role":"assistant","content":[],"stopReason":"error","errorMessage":"This operation was aborted"}}"#, r#"{"type":"agent_settled"}"#].iter().flat_map(|l| p.read(l).0).collect();
    assert!(matches!(es.last(), Some(HostedEvent::TurnEnded { failed: false, .. })), "the later run's Stop counted: your stop, no failure: {es:?}");
    // Cue's next message numbers on past both runs, and read back from the log it counts once.
    let next = p.message("go");
    assert_eq!(serde_json::from_str::<Value>(&next[0]).unwrap()["id"], "cue-3");
    p.wrote(&next[0]);
    p.read(r#"{"id":"cue-3","type":"response","command":"prompt","success":true}"#);
    p.wrote(&next[0]);
    assert!(p.read(r#"{"id":"cue-3","type":"response","command":"prompt","success":false,"error":"busy"}"#).0.is_empty(), "taken already");
}

/// On a machine the host logs what Cue wrote and Cue reads it back (remote.rs), maybe more than once: each line
/// counts once. A message Pi took and answered isn't waiting again, and a Stop read back during a later turn doesn't
/// make that turn's failure look like your stop. (Before lines were checked against what this protocol wrote, only the
/// last check failed: the abort read back mid-turn.)
///
/// A line repeated in the log itself is out of scope here, on purpose: the host logs each line Cue writes once, and
/// remote.rs reads each record once (its cursor), so a line twice in a log was written twice: by a Pi started again,
/// whose requests are numbered from cue-1 again, and whose identical Stop (`{"id":"cue-2","type":"abort"}`) must count
/// again (`a_log_of_a_pi_started_again_counts_the_later_runs_lines_too`). A copy read twice is told apart only from
/// what this protocol wrote itself (`counted`), checked here.
#[test]
fn cues_own_lines_read_back_from_a_machine_count_once() {
    let mut p = Pi::default();
    let reads = |p: &mut Pi, lines: &[&str]| lines.iter().flat_map(|l| p.read(l).0).collect::<Vec<_>>();
    let go = p.message("go on");
    for l in &go {
        p.wrote(l);
    }
    reads(&mut p, &[r#"{"id":"cue-1","type":"response","command":"prompt","success":true}"#, r#"{"type":"agent_start"}"#]);
    for l in &go {
        p.wrote(l);
    }
    let stop = p.interrupt();
    for l in &stop {
        p.wrote(l);
    }
    let es = reads(&mut p, &[r#"{"type":"message_end","message":{"role":"assistant","content":[],"stopReason":"error","errorMessage":"This operation was aborted"}}"#, r#"{"type":"agent_settled"}"#]);
    assert!(matches!(es.last(), Some(HostedEvent::TurnEnded { failed: false, .. })), "your stop: {es:?}");
    // The next turn: the same lines read back again in the middle of it.
    let next = p.message("again");
    reads(&mut p, &[r#"{"type":"agent_start"}"#]);
    for l in go.iter().chain(&stop).chain(&next) {
        p.wrote(l);
    }
    let late = p.read(r#"{"id":"cue-1","type":"response","command":"prompt","success":false,"error":"busy"}"#).0;
    assert!(late.is_empty(), "the first message was taken long ago, not turned down now: {late:?}");
    let es = reads(&mut p, &[r#"{"type":"message_end","message":{"role":"assistant","content":[],"stopReason":"error","errorMessage":"401 invalid api key"}}"#, r#"{"type":"agent_settled"}"#]);
    assert!(matches!(es.last(), Some(HostedEvent::TurnEnded { failed: true, text, .. }) if text == "401 invalid api key"), "a failure, not your old stop: {es:?}");
}
