//! The translator over lines real Claude Code wrote (fixtures/, recorded from Claude Code 2.1.319 in its
//! headless mode, one file per case of docs/dev/cue-hosted-sessions.md §2; paths and lists of the recording
//! machine's own plugins and commands taken out). Each case checks what Cue would show: who asks, for what,
//! and when a turn ends and whether you started it.

use super::translate::Translator;
use super::wire;
use super::{Ask, AskKind, HostedEvent};
use serde_json::json;

fn events(fixture: &str) -> Vec<HostedEvent> {
    let mut t = Translator::default();
    fixture.lines().flat_map(|l| t.step(&wire::parse(l))).collect()
}

fn asks(es: &[HostedEvent]) -> Vec<&Ask> {
    es.iter().filter_map(|e| if let HostedEvent::Ask(a) = e { Some(a) } else { None }).collect()
}

/// Each turn's end: (its text, whether nothing of yours started it).
fn turns(es: &[HostedEvent]) -> Vec<(String, bool)> {
    es.iter().filter_map(|e| if let HostedEvent::TurnEnded { text, unprompted, .. } = e { Some((text.clone(), *unprompted)) } else { None }).collect()
}

#[test]
fn a_bash_permission_is_asked_of_cue_by_the_session_itself() {
    let es = events(include_str!("fixtures/bash_permission.jsonl"));
    let a = asks(&es);
    assert_eq!(a.len(), 1);
    assert_eq!((a[0].kind, a[0].tool_name.as_str(), a[0].agent_id.as_str()), (AskKind::Permission, "Bash", ""));
    assert_eq!(a[0].input["command"], "touch made_by_s1.txt");
    assert!(!a[0].request_id.is_empty() && !a[0].tool_use_id.is_empty());
    let started = es.iter().filter(|e| matches!(e, HostedEvent::Started { .. })).count();
    assert_eq!(started, 1);
    assert!(matches!(es.last(), Some(HostedEvent::TurnEnded { failed: false, cost_usd, .. }) if *cost_usd > 0.0));
}

#[test]
fn a_background_agents_permission_names_the_agent() {
    let es = events(include_str!("fixtures/agent_permission.jsonl"));
    let a = asks(&es);
    assert_eq!(a.len(), 1);
    assert_eq!((a[0].kind, a[0].tool_name.as_str()), (AskKind::Permission, "Bash"));
    assert!(!a[0].agent_id.is_empty(), "asked from inside the agent: {a:?}");
    let by_agent = es.iter().any(|e| matches!(e, HostedEvent::ToolCall { name, agent: Some(_), .. } if name == "Bash"));
    assert!(by_agent, "the agent's own tool call is marked as the agent's");
    assert!(es.iter().any(|e| matches!(e, HostedEvent::Task { what, .. } if what == "task_started")));
}

#[test]
fn a_question_arrives_as_a_question_with_its_choices() {
    let es = events(include_str!("fixtures/question.jsonl"));
    let a = asks(&es);
    assert_eq!((a.len(), a[0].kind), (1, AskKind::Question));
    assert_eq!(a[0].input["questions"][0]["options"].as_array().map(Vec::len), Some(2));
}

#[test]
fn a_sandboxed_commands_network_access_is_asked_of_cue_not_its_terminal() {
    let es = events(include_str!("fixtures/network.jsonl"));
    let a = asks(&es);
    assert_eq!((a.len(), a[0].kind, a[0].tool_name.as_str()), (1, AskKind::Network, "SandboxNetworkAccess"));
    assert_eq!(a[0].input, json!({ "host": "example.com" }));
}

#[test]
fn an_mcp_servers_request_for_input_arrives_with_its_form() {
    let es = events(include_str!("fixtures/mcp_input.jsonl"));
    let a = asks(&es);
    assert_eq!(a.len(), 2, "the tool's own permission, then the server's form: {a:?}");
    assert_eq!((a[0].kind, a[0].tool_name.as_str()), (AskKind::Permission, "mcp__spike__need_input"));
    assert_eq!((a[1].kind, a[1].server.as_str(), a[1].message.as_str()), (AskKind::Input, "spike", "Pick a color"));
    assert_eq!(a[1].form["properties"]["color"]["enum"], json!(["red", "blue"]));
}

#[test]
fn a_named_agents_permission_comes_like_a_background_agents() {
    let es = events(include_str!("fixtures/named_agent.jsonl"));
    let a = asks(&es);
    assert_eq!(a.len(), 1);
    assert!(!a[0].agent_id.is_empty());
    assert!(!es.iter().any(|e| matches!(e, HostedEvent::Refused { .. })));
}

#[test]
fn messages_are_taken_in_order_and_a_turn_no_message_started_is_unprompted() {
    let es = events(include_str!("fixtures/queue_interrupt_unprompted.jsonl"));
    let taken: Vec<&str> = es.iter().filter_map(|e| if let HostedEvent::Taken { text } = e { Some(text.as_str()) } else { None }).collect();
    assert_eq!(taken.len(), 3);
    assert!(taken[1].starts_with("Second message, sent while you were busy"), "{taken:?}");
    let t = turns(&es);
    assert_eq!(t.len(), 3, "{t:?}");
    assert!(t[0].0.contains("BANANA") && !t[0].1, "the message sent mid-turn is answered in the same turn: {t:?}");
    assert!(!t[1].1, "{t:?}");
    assert!(t[2].1, "a background task finishing started the last turn by itself: {t:?}");
    assert_eq!(es.iter().filter(|e| matches!(e, HostedEvent::Started { .. })).count(), 1, "one Started however many turns");
}

#[test]
fn a_turn_says_it_started_before_it_repeats_your_message_and_never_mid_turn() {
    let es = events(include_str!("fixtures/queue_interrupt_unprompted.jsonl"));
    let order: Vec<&str> = es.iter().filter_map(|e| match e {
        HostedEvent::TurnStarted => Some("start"),
        HostedEvent::Taken { .. } => Some("taken"),
        HostedEvent::TurnEnded { .. } => Some("end"),
        _ => None,
    }).collect();
    // Three turns; the second message, sent mid-turn, is taken inside the first; the last a background task started.
    assert_eq!(order, ["start", "taken", "taken", "end", "start", "taken", "end", "start", "end"]);
}

#[test]
fn a_resumed_session_keeps_its_id_and_its_conversation() {
    let first = events(include_str!("fixtures/queue_interrupt_unprompted.jsonl"));
    let resumed = events(include_str!("fixtures/resume.jsonl"));
    let id = |es: &[HostedEvent]| es.iter().find_map(|e| if let HostedEvent::Started { session_id, .. } = e { Some(session_id.clone()) } else { None });
    assert_eq!(id(&resumed), id(&first));
    assert_eq!(turns(&resumed), vec![("BANANA".to_string(), false)]);
}

#[test]
fn started_says_which_commands_only_work_in_a_terminal() {
    let es = events(include_str!("fixtures/bash_permission.jsonl"));
    let Some(HostedEvent::Started { terminal_only, slash_commands, .. }) = es.first() else { panic!("{es:?}") };
    assert_eq!(terminal_only, &["config", "theme"]);
    assert!(slash_commands.contains(&"compact".to_string()));
}

#[test]
fn a_request_of_an_unknown_kind_is_refused_and_lines_it_doesnt_know_are_skipped() {
    let mut t = Translator::default();
    let refused = t.step(&wire::parse(r#"{"type":"control_request","request_id":"r9","request":{"subtype":"something_new"}}"#));
    assert_eq!(refused, vec![HostedEvent::Refused { request_id: "r9".into(), subtype: "something_new".into() }]);
    for line in ["zsh: a greeting", r#"{"type":"rate_limit_event"}"#, r#"{"type":"system","subtype":"thinking_tokens"}"#, "{}"] {
        assert_eq!(t.step(&wire::parse(line)), vec![], "{line}");
    }
}

#[test]
fn a_rate_limit_event_reports_the_plans_usage_as_the_status_line_would() {
    let es = events(include_str!("fixtures/resume.jsonl"));
    let rates: Vec<_> = es.iter().filter_map(|e| if let HostedEvent::Rates(v) = e { Some(v) } else { None }).collect();
    assert_eq!(rates.len(), 1, "{es:?}");
    assert_eq!(rates[0]["five_hour"]["used_percentage"].as_f64().map(f64::round), Some(28.0));
    assert_eq!(rates[0]["five_hour"]["resets_at"], 1794078000);
    assert_eq!(rates[0]["seven_day"]["resets_at"], 1794668400);
    // One that only names its own window still says that one.
    let mut t = Translator::default();
    let es = t.step(&wire::parse(r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","resetsAt":1794078000,"rateLimitType":"five_hour","utilization":0.5}}"#));
    let [HostedEvent::Rates(v)] = es.as_slice() else { panic!("{es:?}") };
    assert_eq!((v["five_hour"]["used_percentage"].as_f64(), v.get("seven_day")), (Some(50.0), None));
    assert_eq!(v["partial"], true, "it says nothing about the weekly window");
}

#[test]
fn an_ultra_rate_limit_event_has_only_the_weekly_window() {
    // As Claude Code sent it on 19 Nov 2026, right after the upgrade to Ultra.
    let mut t = Translator::default();
    let es = t.step(&wire::parse(r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","resetsAt":1795273200,"rateLimitType":"seven_day","overageStatus":"rejected","overageDisabledReason":"out_of_credits","isUsingOverage":false,"unifiedWindows":{"seven_day":{"utilization":0,"resetsAt":1795273200,"status":"allowed"}}}}"#));
    let [HostedEvent::Rates(v)] = es.as_slice() else { panic!("{es:?}") };
    assert_eq!((v.get("five_hour"), v["seven_day"]["used_percentage"].as_f64(), v.get("partial")), (None, Some(0.0), None));
}

#[test]
fn compacting_is_said_as_it_starts_and_once_it_is_done() {
    // The lines as Claude Code 2.1.322 sends them for `/compact` (trimmed).
    let mut t = Translator::default();
    let start = t.step(&wire::parse(r#"{"type":"system","subtype":"status","status":"compacting","session_id":"d1"}"#));
    assert_eq!(start, vec![HostedEvent::Compacting { done: false }]);
    let done = t.step(&wire::parse(r#"{"type":"system","subtype":"status","status":null,"compact_result":"success","session_id":"d1"}"#));
    assert_eq!(done, vec![], "between turns: done once its closing lines are out");
    let closed = t.step(&wire::parse(r#"{"type":"result","subtype":"success","is_error":false,"result":"","total_cost_usd":0.5,"session_id":"d1"}"#));
    assert_eq!(closed.last(), Some(&HostedEvent::Compacting { done: true }), "{closed:?}");
    assert_eq!(t.step(&wire::parse(r#"{"type":"system","subtype":"status","status":null,"session_id":"d1"}"#)), vec![], "another status says nothing");
    let failed = t.step(&wire::parse(r#"{"type":"system","subtype":"status","status":null,"compact_result":"failed","session_id":"d1"}"#));
    assert_eq!(failed, vec![HostedEvent::CompactFailed], "any other result: it failed");
}

/// `/compact` between turns (#1389): Claude reports its run as a turn of its own (a start, its "Compacted" output
/// handed back, an empty result). That's no turn for Cue: no start, no end (its empty end had Cue read the reply from
/// before the compaction as a new one), only the command, run. The next message's turn is said as ever.
#[test]
fn a_compact_between_turns_is_no_turn_of_its_own() {
    // Claude Code 2.1.337's lines for a turn, `/compact`, and the next turn (trimmed).
    let es = super::fixture_events(include_str!("fixtures/compact_between_turns.jsonl"));
    let started = |e: &[HostedEvent]| e.iter().any(|e| *e == HostedEvent::TurnStarted);
    let ended = |e: &[HostedEvent]| e.iter().find_map(|e| if let HostedEvent::TurnEnded { text, .. } = e { Some(text.clone()) } else { None });
    assert!(started(&es[0]) && ended(&es[3]).as_deref() == Some("PINEAPPLE READY"), "the turn before: {es:?}");
    assert_eq!(es[5], vec![], "done only once its closing lines are out (#1384)");
    assert!(!started(&es[6]), "the compact's own start isn't a turn's: {:?}", es[6]);
    assert_eq!(es[10], vec![HostedEvent::CommandRan { text: "/compact".into() }], "its output: the command run, no message taken");
    assert_eq!(es[11], vec![HostedEvent::Compacting { done: true }], "its empty end: done, and no turn's end");
    assert!(started(&es[12]), "the next message's turn starts: {:?}", es[12]);
    assert_eq!(es[13], vec![HostedEvent::Taken { text: "anything new?".into() }]);
    assert_eq!(ended(&es[15]).as_deref(), Some("Nothing new."));
}

/// A compaction followed by a turn that does something (a message folded into it): a turn after all, said to start
/// as its first step comes.
#[test]
fn a_compact_turn_that_goes_on_to_say_something_is_a_turn_after_all() {
    let mut t = Translator::default();
    t.step(&wire::parse(r#"{"type":"system","subtype":"status","status":"compacting","session_id":"d1"}"#));
    t.step(&wire::parse(r#"{"type":"system","subtype":"status","status":null,"compact_result":"success","session_id":"d1"}"#));
    let init = t.step(&wire::parse(r#"{"type":"system","subtype":"init","session_id":"d1","model":"m"}"#));
    assert!(!init.contains(&HostedEvent::TurnStarted));
    let said = t.step(&wire::parse(r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"On it."}]},"parent_tool_use_id":null}"#));
    assert_eq!(said, vec![HostedEvent::TurnStarted, HostedEvent::Said { text: "On it.".into(), agent: None }]);
    let end = t.step(&wire::parse(r#"{"type":"result","subtype":"success","result":"On it.","total_cost_usd":0.01}"#));
    assert!(matches!(end.as_slice(), [HostedEvent::TurnEnded { text, .. }, HostedEvent::Compacting { done: true }] if text == "On it."), "{end:?}");
}

/// Compacting mid-turn (its context filled up while it worked): the turn goes on as it was, its end said.
#[test]
fn a_compaction_mid_turn_leaves_the_turn_as_it_was() {
    let mut t = Translator::default();
    t.step(&wire::parse(r#"{"type":"system","subtype":"init","session_id":"d1","model":"m"}"#));
    t.step(&wire::parse(r#"{"type":"system","subtype":"status","status":"compacting","session_id":"d1"}"#));
    t.step(&wire::parse(r#"{"type":"system","subtype":"status","status":null,"compact_result":"success","session_id":"d1"}"#));
    let end = t.step(&wire::parse(r#"{"type":"result","subtype":"success","result":"Done.","total_cost_usd":0.01}"#));
    assert!(matches!(end.as_slice(), [HostedEvent::TurnEnded { text, .. }] if text == "Done."), "{end:?}");
    let next = t.step(&wire::parse(r#"{"type":"system","subtype":"init","session_id":"d1","model":"m"}"#));
    assert!(next.contains(&HostedEvent::TurnStarted), "the next turn starts as ever");
}

#[test]
fn a_prompt_suggestion_says_what_you_d_likely_type_next() {
    // The line as Claude Code 2.1.319 sends it after the turn's result (initialize asked for them).
    let mut t = Translator::default();
    let es = t.step(&wire::parse(r#"{"type":"prompt_suggestion","suggestion":"yes, add tests","uuid":"473f35b6","session_id":"478c46e9"}"#));
    assert_eq!(es, vec![HostedEvent::Suggested { text: "yes, add tests".into() }]);
    assert_eq!(t.step(&wire::parse(r#"{"type":"prompt_suggestion","suggestion":"  "}"#)), vec![], "an empty one says nothing");
    let init: serde_json::Value = serde_json::from_str(&wire::initialize("i1")).unwrap();
    assert_eq!(init["request"]["promptSuggestions"], true, "setup asks for them");
}

#[test]
fn a_turn_is_under_way_from_your_message_to_its_end() {
    let mut t = Translator::default();
    assert!(!t.in_turn());
    t.step(&wire::parse(r#"{"type":"user","isReplay":true,"message":{"role":"user","content":"hi"}}"#));
    assert!(t.in_turn());
    t.step(&wire::parse(r#"{"type":"result","subtype":"success","result":"hello","total_cost_usd":0.01}"#));
    assert!(!t.in_turn());
}

#[test]
fn a_background_agents_lines_after_its_turn_ended_are_no_turn_of_its_own() {
    let mut t = Translator::default();
    t.step(&wire::parse(r#"{"type":"user","isReplay":true,"message":{"role":"user","content":"start a teammate"}}"#));
    t.step(&wire::parse(r#"{"type":"result","subtype":"success","result":"A teammate is on it.","total_cost_usd":0.01}"#));
    t.step(&wire::parse(r#"{"type":"assistant","parent_tool_use_id":"call-1","message":{"content":[{"type":"text","text":"Running the tests."}]}}"#));
    assert!(!t.in_turn(), "its teammate works, it doesn't (#787)");
    let es = t.step(&wire::parse(r#"{"type":"system","subtype":"init","session_id":"s"}"#));
    assert!(es.contains(&HostedEvent::TurnStarted), "your next message starts a turn: {es:?}");
}

#[test]
fn a_background_tasks_finish_notice_is_no_message_taken() {
    let mut t = Translator::default();
    let notice = r#"{"type":"user","isReplay":true,"origin":{"kind":"task-notification","producer":"session-task","runId":"r1"},"message":{"role":"user","content":"<task-notification>\n<task-id>b1</task-id>\n<status>completed</status>\n</task-notification>"}}"#;
    assert_eq!(t.step(&wire::parse(notice)), vec![], "nobody wrote it");
    assert!(t.in_turn(), "it still starts or carries a turn");
    let yours = t.step(&wire::parse(r#"{"type":"user","isReplay":true,"message":{"role":"user","content":"look at rule.py"}}"#));
    assert_eq!(yours, vec![HostedEvent::Taken { text: "look at rule.py".into() }]);
}

#[test]
fn a_turn_that_fails_before_saying_anything_says_why() {
    let mut t = Translator::default();
    let line = r#"{"type":"result","subtype":"error_during_execution","is_error":true,"errors":["No conversation found with session ID: x"],"total_cost_usd":0}"#;
    let e = t.step(&crate::hosted::wire::parse(line));
    assert!(matches!(&e[..], [HostedEvent::TurnEnded { text, failed: true, .. }] if text == "No conversation found with session ID: x"), "{e:?}");
}

/// `/compact` between turns as Claude Code 2.1.x sent it to the Desk lead on 5 Dec 2026 at 16:45 (the host's record,
/// trimmed): done, then a start line, the summary it goes on with, its own command repeated back and a result. Those
/// closing lines are no turn of a message (#1384): no turn starts, nothing is taken, and it's said done only with the
/// result, so what Cue sends it after is never settled by them.
#[test]
fn a_compaction_between_turns_is_done_only_after_its_closing_lines_and_starts_no_turn() {
    let mut t = Translator::default();
    let mut seen = vec![];
    for line in [
        r#"{"type":"system","subtype":"status","status":"compacting","session_id":"d1"}"#,
        r#"{"type":"system","subtype":"status","status":null,"compact_result":"success","session_id":"d1"}"#,
        r#"{"type":"system","subtype":"init","cwd":"/w","session_id":"d1","model":"opus"}"#,
        r#"{"type":"system","subtype":"compact_boundary","session_id":"d1"}"#,
        r#"{"type":"user","message":{"role":"user","content":"This session is being continued from a previous conversation"},"session_id":"d1","isReplay":false,"isSynthetic":true}"#,
        r#"{"type":"user","message":{"role":"user","content":"<local-command-stdout>Compacted</local-command-stdout>"},"session_id":"d1","isReplay":true,"local_command_run":{"command":"compact","args":""}}"#,
    ] {
        seen.extend(t.step(&wire::parse(line)));
    }
    assert!(!seen.iter().any(|e| matches!(e, HostedEvent::TurnStarted | HostedEvent::Taken { .. } | HostedEvent::Compacting { done: true })), "{seen:?}");
    let closed = t.step(&wire::parse(r#"{"type":"result","subtype":"success","is_error":false,"num_turns":0,"result":"","total_cost_usd":1.0,"session_id":"d1"}"#));
    // Done, and no turn's end (#1389): an empty one had Cue read the reply from before the compaction as a new one.
    assert_eq!(closed, vec![HostedEvent::Compacting { done: true }]);
    assert!(!t.in_turn());
    // The next start line is a turn of its own again: the message it reads.
    let next = t.step(&wire::parse(r#"{"type":"system","subtype":"init","cwd":"/w","session_id":"d1","model":"opus"}"#));
    assert!(next.contains(&HostedEvent::TurnStarted), "{next:?}");
}

/// Compacting mid-turn (its context ran out while it worked): done at once, its turn going on.
#[test]
fn a_compaction_mid_turn_is_done_at_once() {
    let mut t = Translator::default();
    t.step(&wire::parse(r#"{"type":"user","isReplay":true,"message":{"role":"user","content":"go"}}"#));
    t.step(&wire::parse(r#"{"type":"system","subtype":"status","status":"compacting","session_id":"d1"}"#));
    let done = t.step(&wire::parse(r#"{"type":"system","subtype":"status","status":null,"compact_result":"success","session_id":"d1"}"#));
    assert_eq!(done, vec![HostedEvent::Compacting { done: true }]);
}

/// #2043: what Claude Code 2.1.337 streams while it retries a request (recorded against a closed port and a fake API
/// answering 529, trimmed): a try at a time, which, and what failed; giving up, an API-error reply and a failed result.
#[test]
fn each_retry_is_said_with_its_try_and_a_short_label_then_the_api_error() {
    let mut t = Translator::default();
    t.step(&wire::parse(r#"{"type":"user","isReplay":true,"message":{"role":"user","content":"say hi"}}"#));
    let retries = |t: &mut Translator, line: &str| -> Vec<String> {
        t.step(&wire::parse(line)).into_iter().filter_map(|e| if let HostedEvent::Retrying(r) = e { Some(r.line()) } else { None }).collect()
    };
    let refused = r#"{"type":"system","subtype":"api_retry","attempt":4,"max_retries":10,"retry_delay_ms":4518,"error_status":null,"error":"unknown","session_id":"p1"}"#;
    assert_eq!(retries(&mut t, refused), ["No connection · try 4 of 10"]);
    let busy = r#"{"type":"system","subtype":"api_retry","attempt":2,"max_retries":3,"retry_delay_ms":1237,"error_status":529,"error":"overloaded","session_id":"p2"}"#;
    assert_eq!(retries(&mut t, busy), ["Claude is overloaded · try 2 of 3"]);
    let gave_up = t.step(&wire::parse(r#"{"type":"assistant","message":{"model":"<synthetic>","role":"assistant","content":[{"type":"text","text":"API Error: Connection refused — a firewall or proxy may be blocking it (ECONNREFUSED)"}]},"parent_tool_use_id":null,"session_id":"p1","error":"server_error","is_api_error_message":true,"api_error":"connection_failed"}"#));
    assert!(matches!(&gave_up[0], HostedEvent::ApiError { error, text } if error == "server_error" && text.contains("ECONNREFUSED")), "{gave_up:?}");
    let end = t.step(&wire::parse(r#"{"type":"result","subtype":"success","is_error":true,"terminal_reason":"api_error","api_error":"connection_failed","result":"API Error: Connection refused (ECONNREFUSED)","total_cost_usd":0,"session_id":"p1"}"#));
    assert!(matches!(end.last(), Some(HostedEvent::TurnEnded { failed: true, .. })), "{end:?}");
}
