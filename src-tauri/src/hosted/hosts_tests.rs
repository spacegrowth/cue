//! Sessions through cue-host, as Cue runs them: a real host (in this process, on a socket of the test's own) and
//! the stand-in Claude (testing::FakeClaude). Above all, a Cue that quits mid-turn and starts again: the turn goes
//! on, nothing it had already seen comes again, an ask still waiting is asked again, and the answer gets there.

use super::running::{Hosted, Report};
use super::{Agent, Answer, AskKind, HostedEvent, Hosts, Program, Spec, Start};
use crate::model::Decision;
use crate::testing::{until, FakeClaude};
use serde_json::json;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

/// Hosts under a folder of the test's own (short: a socket's path must fit in 104 bytes): the one of Cue's own build
/// in `home` (`b-now`), serving; and where Cue keeps what it has read. All of it removed when the test ends.
pub(super) struct Place {
    root: PathBuf,
    pub(super) home: PathBuf,
    seen: PathBuf,
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

pub(super) fn host(name: &str) -> Place {
    let p = place(name);
    serve_at(&p.home);
    p
}

/// The same place, with nothing serving in it yet (the test serves it its own way).
pub(super) fn place(name: &str) -> Place {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let root = PathBuf::from(format!("/tmp/ch-{name}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let home = root.join("b-now");
    Place { seen: root.join("seen"), root, home }
}

/// A host serving `dir` (in this process).
fn serve_at(dir: &Path) {
    serve_on(dir, &dir.join("host.sock"));
}

/// A host keeping its sessions in `dir`, listening on `sock`.
pub(super) fn serve_on(dir: &Path, sock: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    let listener = UnixListener::bind(sock).unwrap();
    let h = cue_host::server::Host::new(dir, cue_host::log::LIMIT);
    let sock = sock.to_path_buf();
    std::thread::spawn(move || h.serve(listener, &sock, Duration::from_secs(600)));
}

/// A Cue's hosted sessions through that host (the host is running: nothing to start it with).
fn cue(p: &Place) -> Hosts {
    cue_at(p, &p.home)
}

/// A Cue whose connection to its host is made again when it drops, as the app's is (the host is running, so the
/// program that would start one is never run).
pub(super) fn cue_coming_back(p: &Place) -> Hosts {
    Hosts::new(p.root.clone(), p.home.clone(), vec!["/usr/bin/false".into()], p.seen.clone())
}

/// A Cue whose own build's host lives in `home` (under the same root).
fn cue_at(p: &Place, home: &Path) -> Hosts {
    Hosts::new(p.root.clone(), home.to_path_buf(), vec![], p.seen.clone())
}

/// Until the host's log for session `sid` has `needle` (something the agent did while no Cue was there).
pub(super) fn until_logged(p: &Place, sid: &str, needle: &str) {
    let log = p.home.join("sessions").join(sid).join("log.jsonl");
    until(&format!("{needle} in {}", log.display()), || std::fs::read_to_string(&log).is_ok_and(|l| l.contains(needle)));
}

pub(super) fn spec(fake: &FakeClaude, start: Start) -> Spec {
    Spec { agent: Agent::Claude, cwd: std::env::temp_dir(), start, permissions: String::new(), model: None, args: vec![], program: Program::At(fake.program()), machine: String::new() }
}

pub(super) fn report() -> (Report, Receiver<HostedEvent>) {
    let (tx, rx) = channel();
    let r: Report = Box::new(move |_, e| {
        let _ = tx.send(e);
    });
    (r, rx)
}

pub(super) fn until_event(rx: &Receiver<HostedEvent>, stop: impl Fn(&HostedEvent) -> bool) -> Vec<HostedEvent> {
    let end = Instant::now() + Duration::from_secs(10);
    let mut seen = vec![];
    loop {
        let e = rx.recv_timeout(end.saturating_duration_since(Instant::now())).unwrap_or_else(|_| panic!("no such event in 10 s; saw {seen:?}"));
        let done = stop(&e);
        seen.push(e);
        if done {
            return seen;
        }
    }
}

pub(super) fn init(sid: &str) -> serde_json::Value {
    json!({ "type": "system", "subtype": "init", "session_id": sid, "model": "claude-haiku-5-5" })
}

pub(super) fn echo(text: &str) -> serde_json::Value {
    json!({ "type": "user", "isReplay": true, "message": { "content": text } })
}

pub(super) fn said(text: &str) -> serde_json::Value {
    json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": text }] } })
}

pub(super) fn bash_ask(id: &str) -> serde_json::Value {
    json!({ "type": "control_request", "request_id": id, "request": { "subtype": "can_use_tool", "tool_name": "Bash", "input": { "command": "ls" }, "tool_use_id": "t1" } })
}

pub(super) fn result(text: &str) -> serde_json::Value {
    json!({ "type": "result", "subtype": "success", "result": text, "total_cost_usd": 0.01 })
}

pub(super) fn allow() -> Answer {
    Answer::Decision(Decision { behavior: "allow".into(), ..Default::default() })
}

#[test]
fn a_session_through_the_host_reports_takes_messages_and_answers_as_one_run_by_cue_does() {
    let p = host("plain");
    let start = Start::fresh();
    let sid = start.session_id().to_string();
    let fake = FakeClaude::new().wait_for("go").say(init(&sid)).say(echo("go")).say(bash_ask("r1")).wait_for("control_response").say(result("done"));
    let hosts = cue(&p);
    let (r, rx) = report();
    let started = hosts.start(&spec(&fake, start), r).unwrap();
    assert_eq!(started.session_id, sid);
    assert!(started.pid > 0 && hosts.running(&sid));
    hosts.send(&sid, "go").unwrap();
    let seen = until_event(&rx, |e| matches!(e, HostedEvent::Ask(_)));
    assert!(seen.contains(&HostedEvent::TurnStarted) && seen.contains(&HostedEvent::Taken { text: "go".into() }), "{seen:?}");
    hosts.answer(&sid, "r1", &allow()).unwrap();
    let end = until_event(&rx, |e| matches!(e, HostedEvent::TurnEnded { .. })).pop().unwrap();
    assert!(matches!(end, HostedEvent::TurnEnded { ref text, failed: false, .. } if text == "done"), "{end:?}");
    hosts.close(&sid);
    until("it's ended", || !hosts.running(&sid));
    assert!(rx.recv_timeout(Duration::from_millis(500)).is_err(), "closed on purpose: no exit reported");
}

#[test]
fn a_cue_that_quits_mid_turn_and_starts_again_carries_the_turn_on_and_asks_again_what_still_waits() {
    let p = host("again");
    let start = Start::fresh();
    let sid = start.session_id().to_string();
    // Asks, waits for its answer; once answered, says more and ends its turn.
    let fake = FakeClaude::new().wait_for("go").say(init(&sid)).say(echo("go")).say(said("about to list")).say(bash_ask("r1")).wait_for("control_response").say(said("listed")).say(result("all done"));
    let s = spec(&fake, start);
    let first = cue(&p);
    let (r, rx) = report();
    first.start(&s, r).unwrap();
    first.send(&sid, "go").unwrap();
    until_event(&rx, |e| matches!(e, HostedEvent::Ask(_)));
    // Cue quits: the agent goes on, under the host, waiting for its answer.
    first.close_all();
    drop(first);
    let again = cue(&p);
    let (r2, rx2) = report();
    let back = again.reattach(&Spec { start: Start::Resume(sid.clone()), ..s.clone() }, r2).unwrap().expect("still running under the host");
    let started = back.started.as_ref().expect("its process");
    assert_eq!(started.session_id, sid);
    assert!(started.in_turn, "mid-turn");
    assert!(rx2.recv_timeout(Duration::from_millis(300)).is_err(), "nothing reported before it's told to go");
    (back.go)();
    // Only the ask comes again; nothing it had seen (the turn starting, its message, what it said) does.
    let Some(HostedEvent::Ask(a)) = rx2.recv_timeout(Duration::from_secs(5)).ok() else { panic!("the ask, again") };
    assert_eq!((a.request_id.as_str(), a.kind), ("r1", AskKind::Permission));
    assert!(rx2.recv_timeout(Duration::from_millis(500)).is_err(), "nothing else from before");
    again.answer(&sid, "r1", &allow()).unwrap();
    let rest = until_event(&rx2, |e| matches!(e, HostedEvent::TurnEnded { .. }));
    assert!(rest.contains(&HostedEvent::Said { text: "listed".into(), agent: None }), "{rest:?}");
    assert!(matches!(rest.last(), Some(HostedEvent::TurnEnded { text, .. }) if text == "all done"));
    again.close(&sid);
}

/// A message through the host is said delivered once all of it is in the agent's input, then taken as the agent reads
/// it (#1345). One whose agent exits without reading it waits in the host's inbox, and the agent started again on the
/// conversation gets it from the host: Cue sends it once.
#[test]
fn a_message_is_said_delivered_then_taken_and_one_its_agent_died_before_reading_goes_to_the_next() {
    let p = host("inbox");
    let start = Start::fresh();
    let sid = start.session_id().to_string();
    let hosts = cue(&p);
    assert!(hosts.keeps_inbox(&sid) || !hosts.running(&sid), "nothing yet");
    // This one never reads its input, and exits.
    let deaf = FakeClaude::new().say(init(&sid)).pause_ms(600).exit(1);
    let (r, rx) = report();
    hosts.start(&spec(&deaf, start), r).unwrap();
    assert!(hosts.keeps_inbox(&sid));
    hosts.send(&sid, "hello").unwrap();
    let seen = until_event(&rx, |e| matches!(e, HostedEvent::Exited { .. }));
    assert!(seen.contains(&HostedEvent::Delivered { text: "hello".into() }), "in its input: {seen:?}");
    assert!(!seen.iter().any(|e| matches!(e, HostedEvent::Taken { .. })), "never read: {seen:?}");
    // Started again on its conversation: the host hands it what it hadn't read.
    let reads = FakeClaude::new().wait_for("hello").say(init(&sid)).say(echo("hello")).say(result("hi"));
    let (r2, rx2) = report();
    hosts.start(&spec(&reads, Start::Resume(sid.clone())), r2).unwrap();
    let seen = until_event(&rx2, |e| matches!(e, HostedEvent::TurnEnded { .. }));
    assert!(seen.contains(&HostedEvent::Delivered { text: "hello".into() }), "{seen:?}");
    assert!(seen.contains(&HostedEvent::Taken { text: "hello".into() }), "{seen:?}");
    hosts.took(&sid, Some("hello"));
    hosts.close(&sid);
    until_logged(&p, &sid, r#""delivered""#);
}

/// Taken back by the id it was sent under (#2040), a message is out of its host's inbox: the agent started again after one
/// that never read is handed only what's left.
#[test]
fn a_message_taken_back_by_its_id_is_gone_from_its_host() {
    let p = host("dropid");
    let start = Start::fresh();
    let sid = start.session_id().to_string();
    let hosts = cue(&p);
    let deaf = FakeClaude::new().say(init(&sid)).pause_ms(600).exit(1);
    let (r, rx) = report();
    hosts.start(&spec(&deaf, start), r).unwrap();
    assert!(hosts.send_marked(&sid, "keep this", "id-1").unwrap());
    assert!(hosts.send_marked(&sid, "never mind", "id-2").unwrap());
    assert_eq!(hosts.drop_message(&sid, "id-2"), crate::hosted::Dropped::Out { handed: true });
    assert_eq!(hosts.drop_message(&sid, "id-2"), crate::hosted::Dropped::NotThere);
    until_event(&rx, |e| matches!(e, HostedEvent::Exited { .. }));
    let reads = FakeClaude::new().wait_for("keep this").say(init(&sid)).say(echo("keep this")).pause_ms(300).say(result("ok"));
    let (r2, rx2) = report();
    hosts.start(&spec(&reads, Start::Resume(sid.clone())), r2).unwrap();
    let seen = until_event(&rx2, |e| matches!(e, HostedEvent::TurnEnded { .. }));
    let handed: Vec<_> = seen.iter().filter_map(|e| if let HostedEvent::Delivered { text } = e { Some(text.as_str()) } else { None }).collect();
    assert_eq!(handed, ["keep this"], "{seen:?}");
    hosts.close(&sid);
}

#[test]
fn what_it_said_while_no_cue_was_there_comes_in_once_cue_is_back_and_an_answered_ask_isnt_asked_again() {
    let p = host("away");
    let start = Start::fresh();
    let sid = start.session_id().to_string();
    let fake = FakeClaude::new().wait_for("go").say(init(&sid)).say(echo("go")).say(bash_ask("r1")).wait_for("control_response").pause_ms(1500).say(said("finished while you were away")).say(result("done"));
    let s = spec(&fake, start);
    let first = cue(&p);
    let (r, rx) = report();
    first.start(&s, r).unwrap();
    first.send(&sid, "go").unwrap();
    until_event(&rx, |e| matches!(e, HostedEvent::Ask(_)));
    first.answer(&sid, "r1", &allow()).unwrap();
    first.close_all();
    drop(first);
    // Its turn ends while no Cue is there (the host has kept the end of it).
    until_logged(&p, &sid, r#"\"type\":\"result\""#);
    let again = cue(&p);
    let (r2, rx2) = report();
    let back = again.reattach(&Spec { start: Start::Resume(sid.clone()), ..s }, r2).unwrap().expect("its agent still runs");
    assert!(back.started.as_ref().unwrap().in_turn, "picked up as Cue left it, mid-turn; the turn's end, which came while it was away, follows");
    (back.go)();
    let seen = until_event(&rx2, |e| matches!(e, HostedEvent::TurnEnded { .. }));
    assert!(seen.iter().all(|e| !matches!(e, HostedEvent::Ask(_))), "answered before Cue quit: not asked again: {seen:?}");
    assert!(seen.contains(&HostedEvent::Said { text: "finished while you were away".into(), agent: None }), "{seen:?}");
    again.close(&sid);
}

#[test]
fn a_session_that_ended_while_cue_was_away_says_so_and_isnt_running() {
    let p = host("ended");
    let start = Start::fresh();
    let sid = start.session_id().to_string();
    let fake = FakeClaude::new().wait_for("go").say(init(&sid)).say(echo("go")).pause_ms(1000).complain("fatal: gone").exit(4);
    let s = spec(&fake, start);
    let first = cue(&p);
    let (r, rx) = report();
    first.start(&s, r).unwrap();
    first.send(&sid, "go").unwrap();
    until_event(&rx, |e| matches!(e, HostedEvent::Taken { .. }));
    first.close_all();
    drop(first);
    until_logged(&p, &sid, r#""exited":4"#);
    let again = cue(&p);
    let (r2, rx2) = report();
    let back = again.reattach(&Spec { start: Start::Resume(sid.clone()), ..s.clone() }, r2).unwrap().expect("it has records Cue hasn't read");
    assert!(back.started.is_none(), "nothing runs for it");
    (back.go)();
    let HostedEvent::Exited { code, during_turn, last_words } = until_event(&rx2, |e| matches!(e, HostedEvent::Exited { .. })).pop().unwrap() else { unreachable!() };
    assert_eq!((code, during_turn), (Some(4), true));
    assert!(last_words.contains("fatal: gone"), "{last_words}");
    assert!(!again.running(&sid));
    // Read to its end (where Cue has read to is kept just after each record is handled): the next Cue has nothing
    // to pick up.
    let last = std::fs::read_to_string(p.home.join("sessions").join(&sid).join("log.jsonl")).unwrap().lines().count() as u64;
    let read_to = || std::fs::read_to_string(p.seen.join(format!("{sid}.json"))).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|v| v["seq"].as_u64());
    until("Cue's place kept at the end", || read_to() == Some(last));
    let (r3, _rx3) = report();
    assert!(cue(&p).reattach(&Spec { start: Start::Resume(sid), ..s }, r3).unwrap().is_none());
}

/// A record whose handling panics (#1207) is passed over: the session's later records still come, and a Cue that
/// starts again doesn't read it again (it would panic there each time).
#[test]
fn a_record_that_panics_its_handler_is_passed_over_and_not_read_again_after_a_restart() {
    let p = host("panics");
    let start = Start::fresh();
    let sid = start.session_id().to_string();
    let fake = FakeClaude::new().wait_for("go").say(init(&sid)).say(echo("go")).say(said("boom")).say(said("after")).say(result("done")).wait_for("never");
    let s = spec(&fake, start);
    let first = cue(&p);
    let (tx, rx) = channel();
    let r: Report = Box::new(move |_, e| {
        if e == (HostedEvent::Said { text: "boom".into(), agent: None }) {
            panic!("a record that panics its handler (test)");
        }
        let _ = tx.send(e);
    });
    first.start(&s, r).unwrap();
    first.send(&sid, "go").unwrap();
    let seen = until_event(&rx, |e| matches!(e, HostedEvent::TurnEnded { .. }));
    assert!(seen.contains(&HostedEvent::Said { text: "after".into(), agent: None }), "the record after it handled: {seen:?}");
    assert!(first.running(&sid));
    // Its place is past every record, the one that panicked included.
    let last = || std::fs::read_to_string(p.home.join("sessions").join(&sid).join("log.jsonl")).unwrap().lines().count() as u64;
    let read_to = || std::fs::read_to_string(p.seen.join(format!("{sid}.json"))).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|v| v["seq"].as_u64());
    until("Cue's place kept at the end", || read_to() == Some(last()));
    first.close_all();
    drop(first);
    let again = cue(&p);
    let (r2, rx2) = report();
    let back = again.reattach(&Spec { start: Start::Resume(sid.clone()), ..s }, r2).unwrap().expect("its agent still runs");
    assert!(!back.started.as_ref().unwrap().in_turn, "its turn ended before the restart");
    (back.go)();
    let after: Vec<HostedEvent> = std::iter::from_fn(|| rx2.recv_timeout(Duration::from_millis(500)).ok()).collect();
    assert!(!after.contains(&HostedEvent::Said { text: "boom".into(), agent: None }), "not read again: {after:?}");
    again.close(&sid);
}

#[test]
fn a_session_running_under_the_host_isnt_ended_as_a_leftover() {
    let p = host("left");
    let start = Start::fresh();
    let sid = start.session_id().to_string();
    let fake = FakeClaude::new();
    let hosts = cue(&p);
    let (r, _rx) = report();
    let pid = hosts.start(&spec(&fake, start), r).unwrap().pid;
    hosts.end_left(&[pid]);
    std::thread::sleep(Duration::from_millis(300));
    assert!(hosts.running(&sid), "the host's: left alone");
    hosts.close(&sid);
}

/// A session `fake` runs, started through `hosts` with a message taken: its id, and where it reports.
pub(super) fn running_session(hosts: &Hosts, fake: &FakeClaude) -> (String, Spec, Receiver<HostedEvent>) {
    let start = Start::fresh();
    let sid = start.session_id().to_string();
    let s = spec(fake, start);
    let (r, rx) = report();
    hosts.start(&s, r).unwrap();
    (sid, s, rx)
}

/// One session stuck (its agent reads nothing and won't end: closing it takes the host its full graces, seconds)
/// holds up no other: a message to another session, sent while the first is still being closed, is taken within a
/// second. Over a hundred sessions being started and closed one after another on the one connection once kept every
/// message to a Desk lead waiting for minutes.
#[test]
fn a_session_stuck_closing_holds_up_no_message_to_another() {
    let p = host("stuck");
    let hosts = std::sync::Arc::new(cue(&p));
    let stuck = FakeClaude::new().ignore_term().pause_ms(60_000);
    let (stuck_sid, _, _stuck_rx) = running_session(&hosts, &stuck);
    let start = Start::fresh();
    let sid = start.session_id().to_string();
    let fake = FakeClaude::new().wait_for("go").say(init(&sid)).say(echo("go")).say(result("done"));
    let (r, rx) = report();
    hosts.start(&spec(&fake, start), r).unwrap();
    let closing = {
        let (hosts, stuck_sid) = (hosts.clone(), stuck_sid.clone());
        std::thread::spawn(move || hosts.close(&stuck_sid))
    };
    // The close is with the host by now, and waits there for an agent that won't go.
    std::thread::sleep(Duration::from_millis(300));
    let sent = Instant::now();
    hosts.send(&sid, "go").unwrap();
    until_event(&rx, |e| matches!(e, HostedEvent::Taken { .. }));
    let took = sent.elapsed();
    assert!(!closing.is_finished(), "the stuck session is still being closed");
    assert!(took < Duration::from_secs(1), "a message to another session took {took:?} behind the close");
    closing.join().unwrap();
    until("the stuck one is ended", || !hosts.running(&stuck_sid));
    hosts.close(&sid);
}

fn sessions_in(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir.join("sessions")).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    v.sort();
    v
}

#[test]
fn after_an_update_a_session_on_the_older_host_is_picked_up_new_ones_go_to_the_new_host_and_the_old_one_goes_once_empty() {
    let p = host("upd");
    let old_home = p.root.join("b-old");
    serve_at(&old_home);
    // The Cue before the update, whose host was the old build's: a session on it, then Cue quits.
    let fake = FakeClaude::new();
    let before = cue_at(&p, &old_home);
    let (old_sid, old_spec, _rx) = running_session(&before, &fake);
    before.close_all();
    drop(before);
    // The updated Cue: its own build's host is `b-now`; the old one is found and kept for what it runs.
    let after = cue(&p);
    let (r, _rx2) = report();
    let back = after.reattach(&Spec { start: Start::Resume(old_sid.clone()), ..old_spec }, r).unwrap().expect("picked up from the older host");
    assert!(back.started.is_some());
    (back.go)();
    after.settled(&[]);
    assert!(old_home.exists(), "it still runs a session: kept");
    assert_eq!(after.host_status()["older"].as_array().map(Vec::len), Some(1));
    // A new session goes to the new build's host, never the old one.
    let fake2 = FakeClaude::new();
    let (new_sid, _, _rx3) = running_session(&after, &fake2);
    assert_eq!(sessions_in(&p.home), [new_sid.clone()]);
    assert_eq!(sessions_in(&old_home), [old_sid.clone()]);
    // A message still reaches the session on the old host.
    after.send(&old_sid, "still there?").unwrap();
    until("the old host's session hears it", || fake.heard().iter().any(|v| v["message"]["content"] == "still there?"));
    // Its agent ends: the old host runs nothing, and goes (its folder with it).
    after.close(&old_sid);
    after.settled(&[]);
    assert!(!old_home.exists(), "the older host's folder is cleared once it runs nothing");
    assert_eq!(after.host_status()["older"].as_array().map(Vec::len), Some(0));
    assert!(after.running(&new_sid), "the new host's session is untouched");
    after.close(&new_sid);
}

/// #1383: an older host still keeps a session's ended run (a NOTE and a TO LEAD line in it), the session ran again on
/// a later build's host, and Cue starts with a newer build still. Where Cue read to was kept for the later host's run,
/// which numbers its records on its own: used against the older host's run, every old turn past it came again.
/// Now a place is kept with the host it was read on, and never used for another's: nothing is sent again.
#[test]
fn starting_with_a_new_build_never_replays_an_older_hosts_ended_run() {
    let p = host("replay");
    let old_home = p.root.join("b-old");
    serve_at(&old_home);
    let start = Start::fresh();
    let sid = start.session_id().to_string();
    // On the old build's host: a long run, read to its end, then over.
    let mut fake = FakeClaude::new().wait_for("go").say(init(&sid)).say(echo("go"));
    for i in 0..20 {
        fake = fake.say(said(&format!("line {i}")));
    }
    let fake = fake.say(said("NOTE: an old note")).say(result("TO LEAD: an old line")).exit(0);
    let s = spec(&fake, start);
    let before = cue_at(&p, &old_home);
    let (r, rx) = report();
    before.start(&s, r).unwrap();
    before.send(&sid, "go").unwrap();
    until_event(&rx, |e| matches!(e, HostedEvent::Exited { .. }));
    let old_log = std::fs::read_to_string(old_home.join("sessions").join(&sid).join("log.jsonl")).unwrap().lines().count() as u64;
    let read_to = || std::fs::read_to_string(p.seen.join(format!("{sid}.json"))).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|v| v["seq"].as_u64());
    until("the old run read to its end", || read_to() == Some(old_log));
    before.close_all();
    drop(before);
    // The next build's Cue: the session resumed on its own host (a short run there), then closed.
    let mid_home = p.root.join("b-mid");
    serve_at(&mid_home);
    let mid = cue_at(&p, &mid_home);
    let fake2 = FakeClaude::new();
    let (r2, _rx2) = report();
    let s2 = Spec { start: Start::Resume(sid.clone()), ..spec(&fake2, Start::fresh()) };
    mid.start(&s2, r2).unwrap();
    mid.close(&sid);
    mid.close_all();
    drop(mid);
    let mark = read_to().expect("a place kept for the later run");
    assert!(mark < old_log, "the later host's place ({mark}) is short of the old run's end ({old_log})");
    // That build's host is gone by the time Cue starts again (it ran nothing, so it was stopped and cleared).
    std::fs::remove_dir_all(&mid_home).unwrap();
    // A newer build's Cue: the old host still answers, with the ended run under the same id.
    let now = cue(&p);
    let (r3, rx3) = report();
    let back = now.reattach(&Spec { start: Start::Resume(sid.clone()), ..s }, r3).unwrap();
    assert!(back.is_none(), "the old host's ended run isn't the one Cue's place was kept for: nothing to pick up");
    assert!(rx3.recv_timeout(Duration::from_millis(500)).is_err(), "nothing from the old run is sent again");
}

/// #2073: a build of Cue from before marks said their host was opened by mistake for a few seconds. It kept its own
/// place over the one kept here, with no host and far back, and the Cue opened after it read the lead's whole run again.
/// Its place is never taken for this Cue's: nothing comes again, and what the agent says next still comes, once.
#[test]
fn an_older_cue_opened_in_between_never_brings_old_turns_again() {
    let p = host("older-cue");
    let start = Start::fresh();
    let sid = start.session_id().to_string();
    let fake = FakeClaude::new().wait_for("one").say(init(&sid)).say(echo("one")).say(result("NOTE: #1 | an old note"))
        .wait_for("two").say(echo("two")).say(result("ROUTE: #1 -> new | why: an old line")).wait_for("three").say(echo("three")).say(result("a new reply"));
    let s = spec(&fake, start);
    let before = cue(&p);
    let (r, rx) = report();
    before.start(&s, r).unwrap();
    for text in ["one", "two"] {
        before.send(&sid, text).unwrap();
        until_event(&rx, |e| matches!(e, HostedEvent::TurnEnded { .. }));
    }
    let place = p.seen.join(format!("{sid}.json"));
    let log = p.home.join("sessions").join(&sid).join("log.jsonl");
    let last = || std::fs::read_to_string(&log).unwrap().lines().count() as u64;
    until("read to the end", || std::fs::read_to_string(&place).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).is_some_and(|v| v["seq"].as_u64() == Some(last())));
    before.close_all();
    drop(before);
    // What that build writes: a place with no host in it, from another host's count.
    std::fs::write(&place, json!({ "session": sid, "seq": 2 }).to_string()).unwrap();
    let after = cue(&p);
    let (r2, rx2) = report();
    let back = after.reattach(&Spec { start: Start::Resume(sid.clone()), ..s }, r2).unwrap().expect("still running: picked up");
    (back.go)();
    after.send(&sid, "three").unwrap();
    let seen = until_event(&rx2, |e| matches!(e, HostedEvent::TurnEnded { text, .. } if text == "a new reply"));
    let ends = seen.iter().filter(|e| matches!(e, HostedEvent::TurnEnded { .. })).count();
    assert_eq!(ends, 1, "only the new turn, no old one again: {seen:?}");
    after.close(&sid);
}

#[test]
fn the_first_host_from_before_builds_is_let_go_too_its_files_cleared_and_the_newer_folders_left() {
    let p = host("legacy");
    // The first host lived in the root itself.
    serve_at(&p.root);
    let fake = FakeClaude::new();
    let before = Hosts::new(p.root.clone(), p.root.clone(), vec![], p.seen.clone());
    let (sid, _, _rx) = running_session(&before, &fake);
    before.close_all();
    drop(before);
    let after = cue(&p);
    assert_eq!(after.host_status()["older"].as_array().map(Vec::len), Some(1), "found in the root");
    // Cue doesn't know its session any more (never picked up): settling closes it, and the host goes.
    after.settled(&[]);
    until("its agent closed", || !p.root.join("host.sock").exists());
    assert!(!p.root.join("sessions").join(&sid).exists(), "its logs are gone");
    assert!(p.home.join("host.sock").exists(), "the new build's host is untouched");
    assert_eq!(after.host_status()["older"].as_array().map(Vec::len), Some(0));
}

#[test]
fn restarting_the_host_ends_every_agent_saying_so_and_the_next_session_starts_on_a_fresh_host() {
    let p = host("restart");
    let fake = FakeClaude::new();
    let hosts = cue(&p);
    let (sid, _, rx) = running_session(&hosts, &fake);
    let said = hosts.restart_host().unwrap();
    assert!(said.contains("1 session ended"), "{said}");
    assert!(matches!(until_event(&rx, |e| matches!(e, HostedEvent::Exited { .. })).pop(), Some(HostedEvent::Exited { .. })), "its exit is reported: it shows paused");
    assert!(!hosts.running(&sid));
    // The in-process host isn't ended by a signal (it's this test): a fresh one would be started; here the same
    // one is reached again for the next session.
    let fake2 = FakeClaude::new();
    let (next, _, _rx2) = running_session(&hosts, &fake2);
    assert!(hosts.running(&next));
    hosts.close(&next);
}

/// #2093: a session whose folder is gone from this Mac says so and starts nothing, whichever agent it is.
#[test]
fn a_session_whose_folder_is_gone_says_so_and_starts_nothing() {
    let p = host("no-folder");
    let hosts = cue(&p);
    for agent in [super::Agent::Claude, super::Agent::Codex, super::Agent::Pi] {
        let gone = p.root.join("gone");
        let spec = Spec { agent, cwd: gone.clone(), start: Start::Resume("0f0e-11".into()), permissions: String::new(), model: None, args: vec![], program: super::Program::Agent, machine: String::new() };
        let e = hosts.start(&spec, report().0).err();
        assert_eq!(e, Some(format!("its folder is gone from this Mac: {}", gone.display())));
        assert!(!hosts.running("0f0e-11"));
    }
}

/// How many times `fake` was sent `text` as a message.
pub(super) fn heard_times(fake: &FakeClaude, text: &str) -> usize {
    fake.heard().iter().filter(|v| v["message"]["content"] == text).count()
}

#[test]
fn a_message_sent_while_the_connection_to_the_host_is_down_is_held_and_gets_there_once_when_its_back() {
    let p = host("held");
    let start = Start::fresh();
    let sid = start.session_id().to_string();
    let fake = FakeClaude::new().wait_for("go").say(init(&sid)).say(echo("go")).say(result("done"));
    let hosts = cue_coming_back(&p);
    let (r, rx) = report();
    hosts.start(&spec(&fake, start), r).unwrap();
    hosts.drop_connection();
    until("the connection is down", || !hosts.connected());
    assert!(hosts.running(&sid), "not known while it's down: taken as running, so nothing starts a second one");
    hosts.send(&sid, "go").expect("held, not refused");
    assert!(hosts.holding(&sid), "held for the connection: its bubble says so (#1346)");
    assert_eq!(heard_times(&fake, "go"), 0, "not there yet");
    let seen = until_event(&rx, |e| matches!(e, HostedEvent::TurnEnded { .. }));
    assert!(seen.contains(&HostedEvent::Received { text: "go".into() }), "said received once with the host: {seen:?}");
    assert!(!hosts.holding(&sid), "nothing held now");
    assert!(seen.contains(&HostedEvent::Taken { text: "go".into() }), "{seen:?}");
    assert!(hosts.connected(), "made again");
    assert_eq!(heard_times(&fake, "go"), 1, "once");
    // And after it, as before.
    hosts.send(&sid, "more").unwrap();
    until("the next one gets there too", || heard_times(&fake, "more") == 1);
    hosts.close(&sid);
}

#[test]
fn a_host_that_comes_back_without_the_session_pauses_it_and_says_what_was_held_wasnt_taken() {
    let p = host("lost");
    let start = Start::fresh();
    let sid = start.session_id().to_string();
    let fake = FakeClaude::new().wait_for("go");
    let hosts = cue_coming_back(&p);
    let (r, rx) = report();
    hosts.start(&spec(&fake, start), r).unwrap();
    // The host dies with the connection, and the next one Cue reaches (in the same place) never ran it.
    hosts.drop_connection();
    until("the connection is down", || !hosts.connected());
    let sock = p.home.join("host.sock");
    std::fs::remove_file(&sock).unwrap();
    serve_on(&p.root.join("b-fresh"), &sock);
    hosts.send(&sid, "go").expect("held, not refused");
    let seen = until_event(&rx, |e| matches!(e, HostedEvent::Exited { .. }));
    assert!(seen.iter().any(|e| matches!(e, HostedEvent::NotTaken { text, .. } if text == "go")), "{seen:?}");
    assert!(!hosts.running(&sid), "paused: a message starts it again");
    assert_eq!(heard_times(&fake, "go"), 0);
}

/// A host that lost records Cue had seen numbers its next ones at or below where Cue has read, so the session's exit
/// is passed over and it stays running here while the host has it ended: every message refused (#1206). The check
/// against the host catches it: it's said to have exited, and a message starts it again.
#[test]
fn an_exit_cue_missed_is_caught_by_checking_with_the_host() {
    let p = host("missed");
    let fake = FakeClaude::new().wait_for("never");
    let hosts = cue(&p);
    let (sid, _, rx) = running_session(&hosts, &fake);
    hosts.read_ahead(&sid, 5);
    hosts.close_in_host(&sid);
    std::thread::sleep(Duration::from_millis(500));
    assert!(hosts.running(&sid), "its exit was passed over: still running here");
    hosts.check_now();
    until_event(&rx, |e| matches!(e, HostedEvent::Exited { .. }));
    assert!(!hosts.running(&sid), "ended here too: a message starts it again");
}

/// The same after the host died and a fresh one came up in its place: it has the session, ended with the host that
/// ran it, and that exit is numbered where Cue had already read. Once the connection is back, it shows ended.
#[test]
fn a_fresh_host_whose_exit_is_numbered_below_where_cue_read_still_pauses_the_session() {
    let p = host("renumbered");
    let fake = FakeClaude::new().wait_for("never");
    let hosts = cue_coming_back(&p);
    let (sid, _, rx) = running_session(&hosts, &fake);
    hosts.read_ahead(&sid, 5);
    hosts.drop_connection();
    until("the connection is down", || !hosts.connected());
    let sock = p.home.join("host.sock");
    std::fs::remove_file(&sock).unwrap();
    serve_on(&p.home, &sock);
    until_event(&rx, |e| matches!(e, HostedEvent::Exited { .. }));
    assert!(hosts.connected(), "made again");
    assert!(!hosts.running(&sid), "paused: a message starts it again");
}

/// A Codex session started new is kept under an id of Cue's, then named; resumed later it runs under its own id, so
/// two files claim it, and the first one's run is over. A Cue that starts again picks up the one that runs.
#[test]
fn a_session_resumed_under_its_own_id_is_picked_up_not_an_earlier_run_of_it() {
    let p = host("twice");
    let start = Start::fresh();
    let sid = start.session_id().to_string();
    let fake = FakeClaude::new().wait_for("go").say(init(&sid)).say(echo("go")).say(bash_ask("r1")).wait_for("control_response").say(result("done"));
    let s = spec(&fake, start);
    let first = cue(&p);
    let (r, rx) = report();
    first.start(&s, r).unwrap();
    first.send(&sid, "go").unwrap();
    until_event(&rx, |e| matches!(e, HostedEvent::Ask(_)));
    first.close_all();
    drop(first);
    // The earlier run's file: read further than this run has gone, and written after it (the order a folder lists
    // its files in is no guide either).
    std::fs::write(p.seen.join("0-earlier-run.json"), json!({ "session": sid, "seq": 99_999 }).to_string()).unwrap();
    let again = cue(&p);
    let (r2, rx2) = report();
    let back = again.reattach(&Spec { start: Start::Resume(sid.clone()), ..s.clone() }, r2).unwrap().expect("the run that's going on");
    assert!(back.started.as_ref().is_some_and(|st| st.in_turn), "mid-turn");
    (back.go)();
    let Some(HostedEvent::Ask(a)) = rx2.recv_timeout(Duration::from_secs(5)).ok() else { panic!("the ask, again") };
    assert_eq!(a.request_id, "r1");
    assert!(!p.seen.join("0-earlier-run.json").exists(), "the earlier run's file goes once this one is picked up");
    again.close(&sid);
}

/// Cue lost sight of a session the host still runs (a launch that couldn't pick it up): a message starts it, and
/// that picks it up rather than being refused as already running.
#[test]
fn starting_a_session_the_host_still_runs_picks_it_up() {
    let p = host("lost-sight");
    let start = Start::fresh();
    let sid = start.session_id().to_string();
    let fake = FakeClaude::new().wait_for("go").say(init(&sid)).say(echo("go")).wait_for("more").say(said("got more")).say(result("done"));
    let s = spec(&fake, start);
    let first = cue(&p);
    let (r, rx) = report();
    first.start(&s, r).unwrap();
    first.send(&sid, "go").unwrap();
    until_event(&rx, |e| matches!(e, HostedEvent::Taken { .. }));
    first.close_all();
    drop(first);
    let again = cue(&p);
    let (r2, rx2) = report();
    let started = again.start(&Spec { start: Start::Resume(sid.clone()), ..s }, r2).expect("picked up, not refused");
    assert_eq!(started.session_id, sid);
    assert!(again.running(&sid));
    again.send(&sid, "more").unwrap();
    let seen = until_event(&rx2, |e| matches!(e, HostedEvent::TurnEnded { .. }));
    assert!(seen.contains(&HostedEvent::Said { text: "got more".into(), agent: None }), "{seen:?}");
    assert_eq!(heard_times(&fake, "go"), 1, "the same run: not started a second time");
    again.close(&sid);
}

/// #761: picking a session up kept its place as 0 while its records were read back, so a Cue quit meanwhile (an
/// install) left it there, and the next Cue reported the whole run again as new (old turns' TO LEAD lines went to the
/// lead a second time). Its place is never kept lower than where Cue had read, and nothing it had read comes again.
#[test]
fn picking_a_session_up_never_keeps_its_place_lower_than_where_cue_had_read() {
    let p = host("place");
    let start = Start::fresh();
    let sid = start.session_id().to_string();
    // A long run (its records take a while to read back), its turn over, at its prompt.
    let mut fake = FakeClaude::new().wait_for("go").say(init(&sid)).say(echo("go"));
    for i in 0..3000 {
        fake = fake.say(said(&format!("line {i}")));
    }
    let fake = fake.say(result("TO LEAD: an old line")).wait_for("never");
    let s = spec(&fake, start);
    let first = cue(&p);
    let (r, rx) = report();
    first.start(&s, r).unwrap();
    first.send(&sid, "go").unwrap();
    until_event(&rx, |e| matches!(e, HostedEvent::TurnEnded { .. }));
    let read_to = || std::fs::read_to_string(p.seen.join(format!("{sid}.json"))).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|v| v["seq"].as_u64());
    let last = std::fs::read_to_string(p.home.join("sessions").join(&sid).join("log.jsonl")).unwrap().lines().count() as u64;
    until("Cue's place kept at the end", || read_to() == Some(last));
    first.close_all();
    drop(first);
    // Its place, looked at all through the next Cue's pick-up.
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let watch = {
        let (stop, file) = (stop.clone(), p.seen.join(format!("{sid}.json")));
        std::thread::spawn(move || {
            let mut lowest = u64::MAX;
            while !stop.load(std::sync::atomic::Ordering::SeqCst) {
                if let Some(seq) = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|v| v["seq"].as_u64()) {
                    lowest = lowest.min(seq);
                }
            }
            lowest
        })
    };
    let again = cue(&p);
    let (r2, rx2) = report();
    let back = again.reattach(&Spec { start: Start::Resume(sid.clone()), ..s }, r2).unwrap().expect("its agent still runs");
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(watch.join().unwrap(), last, "its place kept where Cue had read, all through the pick-up");
    (back.go)();
    assert!(rx2.recv_timeout(Duration::from_millis(500)).is_err(), "nothing it had read comes again");
    again.close(&sid);
}

#[test]
fn only_cue_writes_to_a_hosted_session_another_process_without_the_key_is_refused() {
    use std::io::{BufRead, BufReader, Write};
    let p = host("key");
    let fake = FakeClaude::new();
    let hosts = cue(&p);
    let (sid, _, _rx) = running_session(&hosts, &fake);
    let host_sid = sessions_in(&p.home).pop().expect("its session on the host");
    // Another process of yours, on the host's socket, without the key.
    let mut raw = std::os::unix::net::UnixStream::connect(p.home.join("host.sock")).unwrap();
    let mut lines = BufReader::new(raw.try_clone().unwrap()).lines();
    let mut ask = |req: serde_json::Value| -> serde_json::Value {
        writeln!(raw, "{req}").unwrap();
        serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap()
    };
    assert_eq!(ask(json!({ "id": 1, "op": "hello", "version": 1 }))["result"]["keyed"], true, "Cue gave the host its key");
    let wrote = ask(json!({ "id": 2, "op": "write", "session": host_sid, "line": "{\"type\":\"user\"}", "msg": null }));
    assert_eq!(wrote["ok"], false);
    assert!(wrote["error"].as_str().unwrap_or("").contains("only Cue may"), "{wrote}");
    assert_eq!(ask(json!({ "id": 3, "op": "key", "key": "a guess" }))["ok"], false);
    // Cue itself still writes, and a Cue started again reaches it with the key it kept.
    hosts.send(&sid, "from cue").unwrap();
    until("the session hears Cue", || heard_times(&fake, "from cue") == 1);
    drop(hosts);
    let again = cue(&p);
    let (r, _rx2) = report();
    let back = again.reattach(&Spec { start: Start::Resume(sid.clone()), ..spec(&fake, Start::fresh()) }, r).unwrap().expect("picked up again");
    (back.go)();
    again.send(&sid, "after restart").unwrap();
    until("the session hears the Cue started again", || heard_times(&fake, "after restart") == 1);
    assert!(!fake.heard().iter().any(|v| v["type"] == "user" && v.get("message").is_none()), "nothing written without the key");
    again.close(&sid);
}
