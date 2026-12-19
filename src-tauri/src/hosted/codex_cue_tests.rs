//! What Cue asks of Codex beyond messages (#1713): pictures, Compact, naming the conversation, a fork, the project's
//! skills on the open, and the instructions files Codex reads. Cue's lines go on its command line (hub/team/out.rs).

use super::codex::Codex;
use super::protocol::Protocol;
use super::{Agent, HostedEvent, Image, Program, Spec, Start};
use serde_json::{json, Value};

fn spec(start: Start) -> Spec {
    Spec { agent: Agent::Codex, cwd: "/work/demo".into(), start, permissions: String::new(), model: None, args: vec![], program: Program::Agent, machine: String::new() }
}

fn sent(line: &str) -> Value {
    serde_json::from_str(line).unwrap()
}

fn says(c: &mut Codex, v: Value) -> Vec<HostedEvent> {
    c.read(&v.to_string()).0
}

/// Set up: initialized, its config read (`config`, Codex's answer), and the line that opens the conversation.
fn set_up(c: &mut Codex, config: Value) -> Value {
    set_up_hooks(c, config, json!({ "data": [] }))
}

/// As `set_up`, with Codex's `hooks/list` answer `hooks`.
fn set_up_hooks(c: &mut Codex, config: Value, hooks: Value) -> Value {
    c.opening();
    c.read(&json!({ "id": 1, "result": {} }).to_string());
    let (_, lines) = c.read(&config.to_string());
    assert_eq!(sent(&lines[0])["method"], "hooks/list");
    let (_, lines) = c.read(&json!({ "id": 0, "result": hooks }).to_string());
    sent(&lines[0])
}

/// Codex's answer to `hooks/list` (id 0, after the config's) with no hooks.
const NO_HOOKS: &str = r#"{"id":0,"result":{"data":[]}}"#;

/// A Codex with conversation T1 open and idle.
fn open() -> Codex {
    let mut c = Codex::new(&spec(Start::New("x".into())));
    set_up(&mut c, json!({ "id": 0, "result": { "config": {} } }));
    c.read(&json!({ "id": 2, "result": { "thread": { "id": "T1", "path": "/codex/T1.jsonl" } } }).to_string());
    assert!(c.ready());
    c
}

fn turn_started(id: &str) -> Value {
    json!({ "method": "turn/started", "params": { "turn": { "id": id } } })
}

fn turn_completed(id: &str, status: &str) -> Value {
    json!({ "method": "turn/completed", "params": { "turn": { "id": id, "status": status } } })
}

fn compaction(done: bool) -> Value {
    json!({ "method": if done { "item/completed" } else { "item/started" }, "params": { "item": { "type": "contextCompaction", "id": "c1" } } })
}

/// Compact asked of Codex: its request, and the id Codex answers it by.
fn compact(c: &mut Codex) -> (Value, u64) {
    let (id, lines) = c.control(json!({ "method": "thread/compact/start" })).unwrap();
    (sent(&lines[0]), id.parse().unwrap())
}

fn png() -> Image {
    Image { mime: "image/png".into(), data: "iVBO".into() }
}

#[test]
fn pictures_go_as_pictures_held_steered_and_sent_again_when_a_steer_is_refused() {
    let mut c = Codex::new(&spec(Start::New("x".into())));
    c.opening();
    assert!(c.message_with_images("look", &[png()], None).is_empty(), "held until the conversation is open");
    c.read(&json!({ "id": 1, "result": {} }).to_string());
    c.read(&json!({ "id": 0, "result": { "config": {} } }).to_string());
    c.read(NO_HOOKS);
    let (_, lines) = c.read(&json!({ "id": 2, "result": { "thread": { "id": "T1" } } }).to_string());
    let held = sent(&lines[0]);
    assert_eq!(held["method"], "turn/start");
    // Its words, then its picture (then, hidden, how they write: codex_tests.rs).
    assert_eq!(held["params"]["input"].as_array().unwrap()[..2], [json!({ "type": "text", "text": "look" }), json!({ "type": "image", "url": "data:image/png;base64,iVBO" })]);
    c.read(&turn_started("U1").to_string());
    let steer = sent(&c.message_with_images("and this", &[png()], None)[0]);
    assert_eq!((steer["method"].as_str(), steer["params"]["input"][1]["url"].as_str()), (Some("turn/steer"), Some("data:image/png;base64,iVBO")));
    let (es, lines) = c.read(&json!({ "id": steer["id"], "error": { "code": -32600, "message": "no active turn to steer" } }).to_string());
    assert!(es.is_empty(), "{es:?}");
    let again = sent(&lines[0]);
    assert_eq!(again["method"], "turn/start");
    assert_eq!(again["params"]["input"], steer["params"]["input"], "the picture goes again with its words");
}

#[test]
fn a_picture_goes_on_the_model_picked() {
    let mut c = open();
    let start = sent(&c.message_with_images("look", &[png()], Some("m2"))[0]);
    assert_eq!((start["params"]["model"].as_str(), start["params"]["input"][1]["type"].as_str()), (Some("m2"), Some("image")));
    let next = sent(&c.message("and then")[0]);
    assert_eq!(next["params"]["model"], "m2", "kept for what follows");
}

#[test]
fn compact_is_codexs_own_request_and_its_turn_says_only_that_it_compacted() {
    let mut c = open();
    let (req, id) = compact(&mut c);
    assert_eq!((req["method"].as_str(), req["params"]["threadId"].as_str()), (Some("thread/compact/start"), Some("T1")));
    assert!(says(&mut c, json!({ "id": id, "result": {} })).is_empty());
    assert!(says(&mut c, turn_started("K1")).is_empty(), "no turn of yours");
    assert_eq!(says(&mut c, compaction(false)), vec![HostedEvent::Compacting { done: false }]);
    assert_eq!(says(&mut c, compaction(true)), vec![HostedEvent::Compacting { done: true }]);
    assert!(says(&mut c, turn_completed("K1", "completed")).is_empty(), "its end was said already");
    assert!(!c.in_turn());
    c.message("go on");
    assert_eq!(says(&mut c, turn_started("U1")), vec![HostedEvent::TurnStarted], "the next turn is yours as ever");
}

#[test]
fn a_compact_codex_turns_down_or_whose_turn_fails_is_a_failed_compaction() {
    let mut c = open();
    let (_, id) = compact(&mut c);
    assert_eq!(says(&mut c, json!({ "id": id, "error": { "code": -32600, "message": "nothing to compact" } })), vec![HostedEvent::CompactFailed]);
    assert_eq!(says(&mut c, turn_started("U1")), vec![HostedEvent::TurnStarted], "no compaction comes: the next turn is a turn");
    says(&mut c, turn_completed("U1", "completed"));
    let (_, id) = compact(&mut c);
    says(&mut c, json!({ "id": id, "result": {} }));
    assert!(says(&mut c, turn_started("K2")).is_empty());
    says(&mut c, compaction(false));
    assert_eq!(says(&mut c, turn_completed("K2", "failed")), vec![HostedEvent::CompactFailed], "no summary: the Desk hands it off");
}

#[test]
fn a_message_sent_before_the_compactions_turn_begins_waits_and_never_takes_that_turn_for_yours() {
    let mut c = open();
    let (_, id) = compact(&mut c);
    // Sent before Codex even answered, then after: both wait.
    assert!(c.message("first").is_empty(), "held: Compact is on its way");
    assert!(says(&mut c, json!({ "id": id, "result": {} })).is_empty());
    assert!(c.message("second").is_empty(), "held: its turn hasn't begun");
    // The next turn to begin is the compaction's, not yours.
    assert!(says(&mut c, turn_started("K1")).is_empty(), "no turn of yours");
    assert_eq!(says(&mut c, compaction(false)), vec![HostedEvent::Compacting { done: false }]);
    assert_eq!(says(&mut c, compaction(true)), vec![HostedEvent::Compacting { done: true }]);
    let (es, lines) = c.read(&turn_completed("K1", "completed").to_string());
    assert!(es.is_empty(), "{es:?}");
    let texts: Vec<String> = lines.iter().map(|l| sent(l)["params"]["input"][0]["text"].as_str().unwrap_or_default().to_string()).collect();
    assert_eq!(texts, ["first", "second"], "both go once it's done, in order");
    assert_eq!(sent(&lines[0])["method"], "turn/start");
    assert_eq!(says(&mut c, turn_started("U1")), vec![HostedEvent::TurnStarted], "that turn is yours");
    // Turned down: what waited goes at once.
    says(&mut c, turn_completed("U1", "completed"));
    let (_, id) = compact(&mut c);
    assert!(c.message("third").is_empty());
    let (es, lines) = c.read(&json!({ "id": id, "error": { "message": "busy" } }).to_string());
    assert_eq!(es, vec![HostedEvent::CompactFailed]);
    assert_eq!(sent(&lines[0])["params"]["input"][0]["text"], "third");
}

#[test]
fn an_overdue_compact_stops_holding_your_messages_and_sends_them_in_order() {
    let mut c = open();
    assert!(c.compact_overdue().is_empty(), "nothing asked: nothing to do");
    let (_, id) = compact(&mut c);
    assert!(c.message("first").is_empty());
    says(&mut c, json!({ "id": id, "result": {} }));
    assert!(c.message("second").is_empty());
    // Cue's clock says it isn't coming: what waited goes, in order, as turns of yours.
    let released = c.compact_overdue();
    let texts: Vec<(String, String, String)> = released.iter().map(|(l, said)| { let v = sent(l); (v["method"].as_str().unwrap_or_default().to_string(), v["params"]["input"][0]["text"].as_str().unwrap_or_default().to_string(), said.clone()) }).collect();
    let s = |a: &str, b: &str| ("turn/start".to_string(), a.to_string(), b.to_string());
    assert_eq!(texts, [s("first", "first"), s("second", "second")], "each line with its message's words, so a refusal can say which");
    assert!(c.compact_overdue().is_empty(), "once");
    assert_eq!(says(&mut c, turn_started("U1")), vec![HostedEvent::TurnStarted], "the next turn is yours, not taken for the compaction");
    says(&mut c, turn_completed("U1", "completed"));
    assert!(c.control(json!({ "method": "thread/compact/start" })).is_some(), "another may be asked");
    // One whose turn has begun is under way: not overdue, and it still holds.
    let mut c = open();
    let (_, id) = compact(&mut c);
    says(&mut c, json!({ "id": id, "result": {} }));
    says(&mut c, turn_started("K1"));
    assert!(c.message("later").is_empty());
    assert!(c.compact_overdue().is_empty());
    let (_, lines) = c.read(&turn_completed("K1", "completed").to_string());
    assert_eq!(sent(&lines[0])["params"]["input"][0]["text"], "later");
}

#[test]
fn an_overdue_compacts_late_answer_is_nobodys_and_its_late_turn_is_still_a_compaction() {
    // Overdue, then Codex turns it down after all: no failed compaction (no hand-off), nothing more.
    let mut c = open();
    let (_, id) = compact(&mut c);
    says(&mut c, json!({ "id": id, "result": {} }));
    c.compact_overdue();
    let (es, lines) = c.read(&json!({ "id": id, "error": { "message": "busy" } }).to_string());
    assert!(es.is_empty() && lines.is_empty(), "{es:?} {lines:?}");
    // Overdue, then its turn begins after all, no message of yours waiting on one: a compaction, not your turn.
    let mut c = open();
    let (_, id) = compact(&mut c);
    c.compact_overdue();
    assert!(says(&mut c, json!({ "id": id, "result": {} })).is_empty());
    assert!(says(&mut c, turn_started("K1")).is_empty(), "no turn of yours");
    assert!(!c.in_turn());
    assert!(c.message("meanwhile").is_empty(), "held again while it compacts");
    assert_eq!(says(&mut c, compaction(false)), vec![HostedEvent::Compacting { done: false }]);
    says(&mut c, compaction(true));
    let (es, lines) = c.read(&turn_completed("K1", "completed").to_string());
    assert!(es.is_empty(), "{es:?}");
    assert_eq!(sent(&lines[0])["params"]["input"][0]["text"], "meanwhile");
    assert_eq!(says(&mut c, turn_started("U1")), vec![HostedEvent::TurnStarted], "and the turn after is yours");
    // Overdue with messages released: the turn that begins is theirs. Once one of yours has ended, a turn no message
    // of yours began isn't taken for that Compact any more.
    let mut c = open();
    let (_, id) = compact(&mut c);
    says(&mut c, json!({ "id": id, "result": {} }));
    c.message("held one");
    assert_eq!(c.compact_overdue().len(), 1);
    assert_eq!(says(&mut c, turn_started("U1")), vec![HostedEvent::TurnStarted], "the released message's turn");
    says(&mut c, turn_completed("U1", "completed"));
    assert_eq!(says(&mut c, turn_started("X1")), vec![HostedEvent::TurnStarted], "no Compact is waited for now");
}

#[test]
fn messages_held_when_its_process_ends_are_said_not_sent() {
    use super::driver::Driver;
    use std::sync::{Arc, Mutex};
    let said: Arc<Mutex<Vec<HostedEvent>>> = Arc::default();
    let heard = said.clone();
    let sink: super::driver::Sink = Arc::new(move |_: &str, e: HostedEvent| heard.lock().unwrap().push(e));
    let d = Driver::new(&spec(Start::New("x".into())), sink);
    d.opening();
    d.read(&json!({ "id": 1, "result": {} }).to_string());
    d.read(&json!({ "id": 0, "result": { "config": {} } }).to_string());
    d.read(NO_HOOKS);
    d.read(&json!({ "id": 2, "result": { "thread": { "id": "T1" } } }).to_string());
    let asked = d.control(json!({ "method": "thread/compact/start" })).unwrap();
    let id = sent(&asked.lines[0])["id"].clone();
    d.read(&json!({ "id": id, "result": {} }).to_string());
    assert!(d.message("while it compacts").is_empty(), "held");
    d.exited(Some(1));
    let events = said.lock().unwrap().clone();
    let unsent = events.iter().position(|e| matches!(e, HostedEvent::NotTaken { text, .. } if text == "while it compacts"));
    let exited = events.iter().position(|e| matches!(e, HostedEvent::Exited { .. }));
    assert!(unsent.is_some() && unsent < exited, "said not sent, before it's said gone: {events:?}");
    // Nothing compacts or is held any more.
    assert!(d.speak(|p| p.compact_overdue()).is_empty());
}

/// A Codex driver with its conversation open, a Compact taken and never started, and `held` sent meanwhile (held):
/// and the events it reports.
fn overdue_with(held: &[&str]) -> (super::driver::Driver, std::sync::Arc<std::sync::Mutex<Vec<HostedEvent>>>) {
    use super::driver::{Driver, Sink};
    use std::sync::{Arc, Mutex};
    let said: Arc<Mutex<Vec<HostedEvent>>> = Arc::default();
    let heard = said.clone();
    let sink: Sink = Arc::new(move |_: &str, e: HostedEvent| heard.lock().unwrap().push(e));
    let d = Driver::new(&spec(Start::New("x".into())), sink);
    d.opening();
    d.read(&json!({ "id": 1, "result": {} }).to_string());
    d.read(&json!({ "id": 0, "result": { "config": {} } }).to_string());
    d.read(NO_HOOKS);
    d.read(&json!({ "id": 2, "result": { "thread": { "id": "T1" } } }).to_string());
    let asked = d.control(json!({ "method": "thread/compact/start" })).unwrap();
    d.read(&json!({ "id": sent(&asked.lines[0])["id"], "result": {} }).to_string());
    for text in held {
        assert!(d.message(text).is_empty(), "held");
    }
    (d, said)
}

fn not_taken(said: &std::sync::Mutex<Vec<HostedEvent>>) -> Vec<(String, String)> {
    said.lock().unwrap().iter().filter_map(|e| if let HostedEvent::NotTaken { text, why } = e { Some((text.clone(), why.clone())) } else { None }).collect()
}

/// The session's way (session.rs `compact_overdue`): each released line written to its input. One whose write fails
/// (its input closed) is said not taken, with why; the others still go.
#[test]
fn a_released_message_whose_write_fails_is_said_not_taken() {
    let (d, said) = overdue_with(&["first", "second", "third"]);
    let mut written = vec![];
    let r = d.send_overdue(|line, _| {
        let text = sent(line)["params"]["input"][0]["text"].as_str().unwrap_or_default().to_string();
        if text == "second" {
            return Err("the session is closed".into());
        }
        written.push(text);
        Ok(())
    });
    assert_eq!(r, Err("the session is closed".into()));
    assert_eq!(written, ["first", "third"], "the others still went, in order");
    assert_eq!(not_taken(&said), [("second".to_string(), "the session is closed".to_string())]);
    assert!(d.send_overdue(|_, _| Ok(())).is_ok(), "nothing held any more");
}

/// A remote session's way (remote.rs `compact_overdue`): each released line handed to its host with its message's
/// words. One the host refuses is said not taken, by those words.
#[test]
fn a_released_message_the_host_refuses_is_said_not_taken() {
    let (d, said) = overdue_with(&["one", "two"]);
    let mut offered = vec![];
    let r = d.send_overdue(|line, text| {
        assert_eq!(sent(line)["params"]["input"][0]["text"], text, "the words given with each line are its own");
        offered.push(text.to_string());
        Err("the host refused it: no such session".into())
    });
    assert!(r.is_err());
    assert_eq!(offered, ["one", "two"]);
    let why = "the host refused it: no such session".to_string();
    assert_eq!(not_taken(&said), [("one".to_string(), why.clone()), ("two".to_string(), why)]);
    // None is said delivered again: they were said so when held.
    assert!(said.lock().unwrap().iter().all(|e| !matches!(e, HostedEvent::Delivered { .. })));
}

#[test]
fn a_compact_read_back_after_a_restart_is_never_left_waiting_on() {
    use super::driver::{Driver, Logged};
    use std::sync::Arc;
    let d = Driver::new(&spec(Start::New("x".into())), Arc::new(|_, _| {}));
    let line = |v: Value| v.to_string();
    d.catch_up(vec![
        Logged::In(line(json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }))),
        Logged::Out(line(json!({ "id": 1, "result": {} }))),
        Logged::In(line(json!({ "jsonrpc": "2.0", "id": 0, "method": "config/read", "params": {} }))),
        Logged::Out(line(json!({ "id": 0, "result": { "config": {} } }))),
        Logged::In(line(json!({ "jsonrpc": "2.0", "id": 2, "method": "thread/start", "params": {} }))),
        Logged::Out(line(json!({ "id": 2, "result": { "thread": { "id": "T1" } } }))),
        Logged::In(line(json!({ "jsonrpc": "2.0", "id": 3, "method": "thread/compact/start", "params": { "threadId": "T1" } }))),
    ]);
    assert!(d.ready());
    // No clock of this Cue's waits on that Compact: a message goes at once, never held for it.
    let next = sent(&d.message("after the restart")[0]);
    assert_eq!((next["method"].as_str(), next["params"]["input"][0]["text"].as_str()), (Some("turn/start"), Some("after the restart")));
    // Its refusal, if it comes now, is nobody's.
    let refused = d.speak(|p| p.read(&json!({ "id": 3, "error": { "message": "busy" } }).to_string()));
    assert!(refused.0.is_empty(), "{:?}", refused.0);
    // One read back mid-compaction is left as it is: its end comes by itself.
    let d = Driver::new(&spec(Start::New("x".into())), Arc::new(|_, _| {}));
    d.catch_up(vec![
        Logged::In(line(json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }))),
        Logged::Out(line(json!({ "id": 1, "result": {} }))),
        Logged::In(line(json!({ "jsonrpc": "2.0", "id": 0, "method": "config/read", "params": {} }))),
        Logged::Out(line(json!({ "id": 0, "result": { "config": {} } }))),
        Logged::In(line(json!({ "jsonrpc": "2.0", "id": 2, "method": "thread/start", "params": {} }))),
        Logged::Out(line(json!({ "id": 2, "result": { "thread": { "id": "T1" } } }))),
        Logged::In(line(json!({ "jsonrpc": "2.0", "id": 3, "method": "thread/compact/start", "params": { "threadId": "T1" } }))),
        Logged::Out(line(json!({ "id": 3, "result": {} }))),
        Logged::Out(line(turn_started("K1"))),
    ]);
    assert!(d.message("while it compacts").is_empty(), "held till it ends");
}

#[test]
fn a_compaction_stopped_before_its_summary_compacted_nothing() {
    // Stopped after its summary began: CompactStopped, never "done".
    let mut c = open();
    let (_, id) = compact(&mut c);
    says(&mut c, json!({ "id": id, "result": {} }));
    says(&mut c, turn_started("K1"));
    assert_eq!(says(&mut c, compaction(false)), vec![HostedEvent::Compacting { done: false }]);
    let stop = sent(&c.interrupt()[0]);
    assert_eq!(stop["params"]["turnId"], "K1");
    assert_eq!(says(&mut c, turn_completed("K1", "interrupted")), vec![HostedEvent::CompactStopped]);
    // Stopped before its summary began, or ended "interrupted" by another of Codex's apps: the same.
    let (_, id) = compact(&mut c);
    says(&mut c, json!({ "id": id, "result": {} }));
    says(&mut c, turn_started("K2"));
    c.interrupt();
    assert_eq!(says(&mut c, turn_completed("K2", "failed")), vec![HostedEvent::CompactStopped]);
    let (_, id) = compact(&mut c);
    says(&mut c, json!({ "id": id, "result": {} }));
    says(&mut c, turn_started("K3"));
    says(&mut c, compaction(false));
    assert_eq!(says(&mut c, turn_completed("K3", "interrupted")), vec![HostedEvent::CompactStopped]);
    // Stopped once its summary was written: compacted already, nothing more to say.
    let (_, id) = compact(&mut c);
    says(&mut c, json!({ "id": id, "result": {} }));
    says(&mut c, turn_started("K4"));
    says(&mut c, compaction(false));
    assert_eq!(says(&mut c, compaction(true)), vec![HostedEvent::Compacting { done: true }]);
    c.interrupt();
    assert!(says(&mut c, turn_completed("K4", "interrupted")).is_empty());
}

#[test]
fn a_second_compact_is_refused_while_one_is_asked_or_running() {
    let mut c = open();
    let (_, id) = compact(&mut c);
    assert!(c.control(json!({ "method": "thread/compact/start" })).is_none(), "asked, not answered yet");
    says(&mut c, json!({ "id": id, "result": {} }));
    assert!(c.control(json!({ "method": "thread/compact/start" })).is_none(), "taken, its turn not begun");
    says(&mut c, turn_started("K1"));
    assert!(c.control(json!({ "method": "thread/compact/start" })).is_none(), "running");
    assert!(c.control(json!({ "method": "thread/name/set", "params": { "name": "n" } })).is_some(), "other requests still go");
    says(&mut c, compaction(false));
    says(&mut c, compaction(true));
    says(&mut c, turn_completed("K1", "completed"));
    assert!(c.control(json!({ "method": "thread/compact/start" })).is_some(), "done: another may be asked");
}

#[test]
fn compact_is_refused_while_a_messages_turn_is_still_to_start_and_that_turn_stays_yours() {
    let mut c = open();
    assert!(!c.message("go on").is_empty(), "its turn/start went");
    assert!(!c.in_turn(), "Codex hasn't said turn/started yet");
    let body = json!({ "method": "thread/compact/start" });
    assert_eq!(c.refuses(&body).as_deref(), Some("your last message hasn't started yet, so try again in a moment"));
    assert!(c.control(body.clone()).is_none(), "no compact request goes");
    // The turn that starts is the message's: a turn of yours, ended as one, never a compaction.
    assert_eq!(says(&mut c, turn_started("U1")), vec![HostedEvent::TurnStarted]);
    assert!(c.in_turn());
    let ended = says(&mut c, turn_completed("U1", "completed"));
    assert!(matches!(ended.as_slice(), [HostedEvent::TurnEnded { failed: false, .. }]), "{ended:?}");
    assert!(c.refuses(&body).is_none() && c.control(body).is_some(), "its turn over: Compact goes");
}

#[test]
fn cues_own_lines_read_back_from_a_machine_count_once_so_compact_still_goes() {
    // On a machine the host logs what Cue wrote and Cue reads it back (remote.rs): the same turn/start, after Codex
    // may have answered it, is no second message waiting to start.
    let mut c = open();
    let lines = c.message("go on");
    assert!(!lines.is_empty());
    for l in &lines {
        c.wrote(l);
    }
    says(&mut c, turn_started("U1"));
    for l in &lines {
        c.wrote(l);
    }
    says(&mut c, turn_completed("U1", "completed"));
    let body = json!({ "method": "thread/compact/start" });
    assert!(c.refuses(&body).is_none() && c.control(body).is_some(), "its one message started and ended: Compact goes");
}

#[test]
fn a_message_sent_once_the_summary_is_done_waits_for_the_compactions_turn_to_end() {
    // Cue shows the compaction over when Codex says its summary is done (its item completed), so a message may come
    // then; the compaction's turn is still running, so it waits and goes as a turn of its own once that ends.
    let mut c = open();
    let (_, id) = compact(&mut c);
    says(&mut c, json!({ "id": id, "result": {} }));
    says(&mut c, turn_started("K1"));
    says(&mut c, compaction(false));
    assert_eq!(says(&mut c, compaction(true)), vec![HostedEvent::Compacting { done: true }]);
    let next = "what next?";
    assert!(c.message(next).is_empty(), "held while the compaction's turn runs");
    assert!(!c.in_turn());
    let (es, lines) = c.read(&turn_completed("K1", "completed").to_string());
    assert!(es.is_empty(), "{es:?}");
    let start = sent(&lines[0]);
    assert_eq!((start["method"].as_str(), start["params"]["input"][0]["text"].as_str()), (Some("turn/start"), Some(next)));
    assert_eq!(says(&mut c, turn_started("U1")), vec![HostedEvent::TurnStarted]);
}

#[test]
fn a_summary_its_full_context_starts_mid_turn_ends_with_the_turn() {
    let mut c = open();
    c.message("big task");
    assert_eq!(says(&mut c, turn_started("U1")), vec![HostedEvent::TurnStarted]);
    assert_eq!(says(&mut c, compaction(false)), vec![HostedEvent::Compacting { done: false }]);
    let ended = says(&mut c, turn_completed("U1", "completed"));
    assert_eq!(ended[0], HostedEvent::Compacting { done: true }, "{ended:?}");
    assert!(matches!(ended[1], HostedEvent::TurnEnded { failed: false, .. }), "{ended:?}");
    c.message("more");
    says(&mut c, turn_started("U2"));
    says(&mut c, compaction(false));
    assert_eq!(says(&mut c, compaction(true)), vec![HostedEvent::Compacting { done: true }]);
    assert!(matches!(says(&mut c, turn_completed("U2", "completed")).as_slice(), [HostedEvent::TurnEnded { .. }]));
}

#[test]
fn naming_the_conversation_is_codexs_own_request_and_its_new_name_comes_back() {
    let mut c = open();
    let (_, lines) = c.control(json!({ "method": "thread/name/set", "params": { "name": "login fix" } })).unwrap();
    let req = sent(&lines[0]);
    assert_eq!((req["method"].as_str(), req["params"].clone()), (Some("thread/name/set"), json!({ "name": "login fix", "threadId": "T1" })));
    assert_eq!(says(&mut c, json!({ "method": "thread/name/updated", "params": { "threadId": "T1", "threadName": "login fix" } })), vec![HostedEvent::Named { name: "login fix".into() }]);
    assert!(c.control(json!({ "method": "thread/archive" })).is_none(), "only the requests Cue makes");
    let mut shut = Codex::new(&spec(Start::New("x".into())));
    assert!(shut.control(json!({ "method": "thread/name/set", "params": { "name": "n" } })).is_none(), "nothing open yet: nothing to name");
}

#[test]
fn a_fork_opens_as_a_copy_with_the_projects_skills() {
    let dir = std::env::temp_dir().join(format!("cue-codex-skills-{}", std::process::id()));
    std::fs::create_dir_all(dir.join(".claude/skills")).unwrap();
    let mut c = Codex::new(&Spec { cwd: dir.clone(), ..spec(Start::Fork { id: "new".into(), from: "T0".into() }) });
    assert_eq!((c.open["method"].as_str(), c.open["params"]["threadId"].as_str()), (Some("thread/fork"), Some("T0")));
    c.opening();
    let (_, lines) = c.read(&json!({ "id": 1, "result": {} }).to_string());
    let skills = sent(&lines[1]);
    let root = dir.join(".claude/skills").to_string_lossy().into_owned();
    assert_eq!((skills["method"].as_str(), skills["params"]["extraRoots"][0].as_str()), (Some("skills/extraRoots/set"), Some(root.as_str())), "before the conversation opens");
    assert_eq!(sent(&lines[2])["method"], "config/read");
    c.read(&json!({ "id": 2, "result": {} }).to_string());
    c.read(&json!({ "id": 0, "result": { "config": {} } }).to_string());
    let (_, lines) = c.read(NO_HOOKS);
    assert_eq!(sent(&lines[0])["method"], "thread/fork");
    c.read(&json!({ "id": 3, "result": { "thread": { "id": "T2" } } }).to_string());
    assert_eq!(c.session_id().as_deref(), Some("T2"), "the copy's own id");
    std::fs::remove_dir_all(&dir).ok();
    // No skills folder here: none named (on a machine, its path whatever this Mac has).
    let mut plain = Codex::new(&spec(Start::New("x".into())));
    plain.opening();
    let (_, lines) = plain.read(&json!({ "id": 1, "result": {} }).to_string());
    assert_eq!(lines.len(), 2, "initialized, config/read: {lines:?}");
    let mut there = Codex::new(&Spec { machine: "box".into(), ..spec(Start::New("x".into())) });
    there.opening();
    let (_, lines) = there.read(&json!({ "id": 1, "result": {} }).to_string());
    assert_eq!(sent(&lines[1])["params"]["extraRoots"][0], "/work/demo/.claude/skills");
}

/// A new Codex in a project with skills (`.claude/skills`) is given them before its conversation opens, as a fork is.
#[test]
fn a_new_codex_opens_with_the_projects_skills() {
    let dir = std::env::temp_dir().join(format!("cue-codex-new-skills-{}", std::process::id()));
    std::fs::create_dir_all(dir.join(".claude/skills")).unwrap();
    let mut c = Codex::new(&Spec { cwd: dir.clone(), ..spec(Start::New("x".into())) });
    assert_eq!(c.open["method"].as_str(), Some("thread/start"));
    c.opening();
    let (_, lines) = c.read(&json!({ "id": 1, "result": {} }).to_string());
    let skills = sent(&lines[1]);
    let root = dir.join(".claude/skills").to_string_lossy().into_owned();
    assert_eq!((skills["method"].as_str(), skills["params"]["extraRoots"][0].as_str()), (Some("skills/extraRoots/set"), Some(root.as_str())));
    c.read(&json!({ "id": 2, "result": {} }).to_string());
    c.read(&json!({ "id": 0, "result": { "config": {} } }).to_string());
    let (_, lines) = c.read(NO_HOOKS);
    assert_eq!(sent(&lines[0])["method"], "thread/start", "the conversation opens after its skills were set");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn claude_md_is_added_to_the_files_codex_reads_for_instructions_never_put_in_their_place() {
    let open_after = |config: Value| set_up(&mut Codex::new(&spec(Start::New("x".into()))), config);
    let none = open_after(json!({ "id": 0, "result": { "config": {} } }));
    assert_eq!((none["method"].as_str(), none["params"]["config"]["project_doc_fallback_filenames"].clone()), (Some("thread/start"), json!(["CLAUDE.md"])));
    let theirs = open_after(json!({ "id": 0, "result": { "config": { "project_doc_fallback_filenames": ["TEAM.md"] } } }));
    assert_eq!(theirs["params"]["config"]["project_doc_fallback_filenames"], json!(["TEAM.md", "CLAUDE.md"]), "theirs kept, CLAUDE.md after");
    let has = open_after(json!({ "id": 0, "result": { "config": { "project_doc_fallback_filenames": ["CLAUDE.md", "TEAM.md"] } } }));
    assert_eq!(has["params"]["config"]["project_doc_fallback_filenames"], json!(["CLAUDE.md", "TEAM.md"]));
    let old = open_after(json!({ "id": 0, "error": { "code": -32601, "message": "unknown method" } }));
    assert_eq!(old["method"], "thread/start");
    assert!(old["params"].get("config").is_none(), "a Codex that can't say: its config as it is");
}

/// Ask me before (#1713): the conversation opens with Cue's guard from your hooks file trusted for it, as Codex
/// 0.178 takes it (`config.hooks.state.<key>.trusted_hash`), beside the instructions files; nothing else trusted.
#[test]
fn the_conversation_opens_with_cues_guard_trusted_so_ask_me_before_holds() {
    // The guard's command is the one each Codex read as it was made (it names Cue's folder, which other tests running
    // at the same time move): read from it, never worked out again here.
    let hook = |key: &str, command: &str, trust: &str| json!({ "key": key, "command": command, "eventName": "preToolUse", "source": "user", "trustStatus": trust, "currentHash": format!("sha256:{key}") });
    let mut c = Codex::new(&spec(Start::New("x".into())));
    let list = json!({ "data": [{ "cwd": "/work/demo", "hooks": [hook("k-guard", &c.guard.clone(), "untrusted"), hook("k-yours", "my-hook", "untrusted")] }] });
    let open = set_up_hooks(&mut c, json!({ "id": 0, "result": { "config": {} } }), list);
    assert_eq!(open["method"], "thread/start");
    assert_eq!(open["params"]["config"], json!({ "project_doc_fallback_filenames": ["CLAUDE.md"], "hooks": { "state": { "k-guard": { "trusted_hash": "sha256:k-guard" } } } }));
    // Resumed or forked, the same: each conversation is trusted on its own.
    let mut c = Codex::new(&spec(Start::Resume("T0".into())));
    let list = json!({ "data": [{ "hooks": [hook("k-guard", &c.guard.clone(), "untrusted")] }] });
    let resumed = set_up_hooks(&mut c, json!({ "id": 0, "error": { "message": "unknown method" } }), list);
    assert_eq!((resumed["method"].as_str(), &resumed["params"]["config"]), (Some("thread/resume"), &json!({ "hooks": { "state": { "k-guard": { "trusted_hash": "sha256:k-guard" } } } })), "with no config read too");
    // Trusted already (you ran /hooks), or a Codex that can't list its hooks: it opens as it is.
    let mut c = Codex::new(&spec(Start::New("x".into())));
    let list = json!({ "data": [{ "hooks": [hook("k-guard", &c.guard.clone(), "trusted")] }] });
    let trusted = set_up_hooks(&mut c, json!({ "id": 0, "result": { "config": {} } }), list);
    assert!(trusted["params"]["config"].get("hooks").is_none());
    let mut old = Codex::new(&spec(Start::New("x".into())));
    old.opening();
    old.read(&json!({ "id": 1, "result": {} }).to_string());
    old.read(&json!({ "id": 0, "result": { "config": {} } }).to_string());
    let (_, lines) = old.read(&json!({ "id": 0, "error": { "code": -32601, "message": "unknown method" } }).to_string());
    assert_eq!(sent(&lines[0])["method"], "thread/start", "an older Codex opens anyway");
}

/// MCP servers switched in Cue's list for one conversation (codex_mcp.rs) come back as it's resumed, beside the
/// instructions files and the guard's trust; a fork of it opens without them.
#[test]
fn a_resumed_conversation_opens_with_its_own_mcp_switches_beside_its_instructions_and_trust() {
    let _w = crate::testing::World::new(); // Cue's folder, where the switches are kept, held still
    super::codex_mcp::set("T-mcp", "echo", false).unwrap();
    let mut c = Codex::new(&spec(Start::Resume("T-mcp".into())));
    let hook = json!({ "key": "k-guard", "command": c.guard.clone(), "eventName": "preToolUse", "source": "user", "trustStatus": "untrusted", "currentHash": "sha256:k-guard" });
    let open = set_up_hooks(&mut c, json!({ "id": 0, "result": { "config": {} } }), json!({ "data": [{ "hooks": [hook] }] }));
    assert_eq!(open["method"], "thread/resume");
    assert_eq!(
        open["params"]["config"],
        json!({ "mcp_servers": { "echo": { "enabled": false } }, "project_doc_fallback_filenames": ["CLAUDE.md"], "hooks": { "state": { "k-guard": { "trusted_hash": "sha256:k-guard" } } } })
    );
    let fork = Codex::new(&spec(Start::Fork { from: "T-mcp".into(), id: "F1".into() }));
    assert!(fork.open["params"].get("config").is_none(), "a fork has no switches of its own");
}

#[test]
fn a_folder_from_your_home_on_a_machine_is_made_whole_for_codex() {
    let at = |cwd: &str, setup: Value| {
        let mut c = Codex::new(&Spec { machine: "box".into(), cwd: cwd.into(), ..spec(Start::New("x".into())) });
        c.opening();
        let (_, lines) = c.read(&json!({ "id": 1, "result": setup }).to_string());
        lines.iter().map(|l| sent(l)).collect::<Vec<Value>>()
    };
    let lines = at("~/demo", json!({ "codexHome": "/home/me/.codex" }));
    assert_eq!((lines[1]["method"].as_str(), lines[1]["params"]["extraRoots"][0].as_str()), (Some("skills/extraRoots/set"), Some("/home/me/demo/.claude/skills")));
    assert_eq!(lines[2]["params"]["cwd"], "/home/me/demo", "the conversation's folder too");
    assert_eq!(at("~", json!({ "codexHome": "/Users/me/.codex/" }))[1]["params"]["extraRoots"][0], "/Users/me/.claude/skills");
    // Codex's folder moved (CODEX_HOME), or not said: your home there isn't known, so no skills folder is named.
}

#[test]
fn a_folder_from_a_home_codex_doesnt_say_fails_the_open_and_says_why() {
    for setup in [json!({ "codexHome": "/opt/codex" }), json!({})] {
        let mut c = Codex::new(&Spec { machine: "box".into(), cwd: "~/demo".into(), ..spec(Start::New("x".into())) });
        c.opening();
        let (es, lines) = c.read(&json!({ "id": 1, "result": setup }).to_string());
        assert_eq!(lines.iter().map(|l| sent(l)["method"].as_str().unwrap_or_default().to_string()).collect::<Vec<_>>(), ["initialized"], "neither config/read nor thread/start with `~` in it");
        let [HostedEvent::TurnEnded { text, failed: true, .. }] = es.as_slice() else { panic!("{es:?}") };
        assert!(text.starts_with("Codex couldn't open the conversation") && text.contains("~/demo") && text.contains("whole path"), "{text}");
        assert!(!c.ready());
    }
}

#[test]
fn a_message_while_codex_compacts_is_no_steer_and_goes_as_a_turn_once_it_ends() {
    let mut c = open();
    let (_, id) = compact(&mut c);
    says(&mut c, json!({ "id": id, "result": {} }));
    says(&mut c, turn_started("K1"));
    assert!(!c.in_turn(), "compacting is no turn of yours");
    assert!(c.message("then do this").is_empty(), "held, never steered into the compaction");
    says(&mut c, compaction(false));
    let (_, lines) = c.read(&compaction(true).to_string());
    assert!(lines.is_empty(), "not till its turn ends");
    let (es, lines) = c.read(&turn_completed("K1", "completed").to_string());
    assert!(es.is_empty(), "{es:?}");
    let start = sent(&lines[0]);
    assert_eq!((start["method"].as_str(), start["params"]["input"][0]["text"].as_str()), (Some("turn/start"), Some("then do this")));
    assert_eq!(says(&mut c, turn_started("U1")), vec![HostedEvent::TurnStarted]);
    assert!(c.in_turn());
    // Stop during a compaction stops that turn; its end is a stop, not a failure.
    says(&mut c, turn_completed("U1", "completed"));
    let (_, id) = compact(&mut c);
    says(&mut c, json!({ "id": id, "result": {} }));
    says(&mut c, turn_started("K2"));
    let stop = sent(&c.interrupt()[0]);
    assert_eq!((stop["method"].as_str(), stop["params"]["turnId"].as_str()), (Some("turn/interrupt"), Some("K2")));
    assert_eq!(says(&mut c, turn_completed("K2", "failed")), vec![HostedEvent::CompactStopped], "stopped: nothing compacted, nothing failed");
}

#[test]
fn a_compact_read_back_from_the_hosts_log_is_known_as_one() {
    let line = json!({ "jsonrpc": "2.0", "id": 5, "method": "thread/compact/start", "params": { "threadId": "T1" } }).to_string();
    let mut c = open();
    c.wrote(&line);
    assert!(says(&mut c, turn_started("K1")).is_empty(), "its turn is the compaction's");
    says(&mut c, compaction(false));
    assert_eq!(says(&mut c, turn_completed("K1", "failed")), vec![HostedEvent::CompactFailed]);
    let mut c = open();
    c.wrote(&line);
    assert_eq!(says(&mut c, json!({ "id": 5, "error": { "message": "busy" } })), vec![HostedEvent::CompactFailed]);
    assert_eq!(says(&mut c, turn_started("U1")), vec![HostedEvent::TurnStarted]);
}

/// Stop: Codex's own interrupt of the turn running, which then ends `interrupted` (or `failed`, a request cut off) as a
/// turn that ended with what it said so far, never a failure (#1714). One nobody stopped that fails still says why.
#[test]
fn a_turn_you_stopped_ends_as_stopped_not_failed() {
    let mut c = open();
    c.message("go");
    says(&mut c, turn_started("U1"));
    says(&mut c, json!({ "method": "item/completed", "params": { "item": { "type": "agentMessage", "id": "m1", "text": "Running it now." } } }));
    let stop = sent(&c.interrupt()[0]);
    assert_eq!((stop["method"].as_str(), stop["params"]["turnId"].as_str()), (Some("turn/interrupt"), Some("U1")));
    for status in ["interrupted", "failed"] {
        let ended = says(&mut c, turn_completed("U1", status));
        assert!(matches!(ended.last(), Some(HostedEvent::TurnEnded { failed: false, text, .. }) if text == "Running it now." || status == "failed"), "{status}: {ended:?}");
        c.message("again");
        says(&mut c, turn_started("U1"));
        c.interrupt();
    }
    let mut c = open();
    c.message("go");
    says(&mut c, turn_started("U2"));
    assert!(matches!(says(&mut c, turn_completed("U2", "failed")).last(), Some(HostedEvent::TurnEnded { failed: true, .. })), "not stopped: a failure");
}
