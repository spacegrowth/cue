//! Sessions Cue hosts (docs/dev/cue-hosted-sessions.md §4.3, §4.4): started by + New with Settings →
//! Cue-hosted sessions on, what each reports entering as a hook's message would, what's sent to it going
//! straight to it (FakeHosted records it), and its life: paused when its Claude ends, started again by your
//! next message, closed, parked, moved in from a terminal and out to one.

use crate::hosted::{Answer, Ask, AskKind, HostedEvent, InputAction, Start};
use crate::ipc::{end_session, move_to_terminal_now, move_session_to_cue, park, resume_parked_session, start_session_with, StartOpts};
use crate::testing::{until, AgentProcess, Transcript, World};
use serde_json::{json, Value};

/// A hosted session started by + New in the World's folder, with `message`: its id.
pub(super) fn started(w: &World, message: &str) -> String {
    let opts = StartOpts { hosted: true, perm: "auto".into(), extra: "--model opus".into(), ..Default::default() };
    let r = start_session_with(w.hub(), "claude", &w.home().to_string_lossy(), message, "trial", &opts).unwrap();
    r["session_id"].as_str().unwrap().to_string()
}

/// Claude takes `text` (the message Cue handed it), and has written its conversation, as it does from its first
/// message on: a resume finds it.
pub(super) fn takes(w: &World, sid: &str, text: &str) {
    w.hosted_says(sid, HostedEvent::Taken { text: text.into() });
    let log = w.hub().session_origin(sid).unwrap().transcript_path;
    if !std::path::Path::new(&log).is_file() {
        Transcript::at(&log).prompt(text);
    }
}

/// A hosted session started with `message`, which Claude has taken (its turn under way): its id.
pub(super) fn running(w: &World, message: &str) -> String {
    let sid = started(w, message);
    takes(w, &sid, message);
    sid
}

#[test]
fn externally_queued_input_appears_in_the_chat_while_a_turn_is_running() {
    let w = World::new();
    let sid = running(&w, "begin");
    w.hosted_says(&sid, HostedEvent::ExternalInput { text: "hi".into() });
    turn_ends(&w, &sid, "Hello.");
    let snapshot = w.snapshot();
    let thread = snapshot.session(&sid)["thread"].as_array().unwrap();
    assert_eq!(thread.iter().filter(|e| e["role"] == "you" && e["text"] == "hi").count(), 1);
}

/// `sid` at the end of a turn that said `reply`.
pub(super) fn turn_ends(w: &World, sid: &str, reply: &str) {
    w.hosted_says(sid, HostedEvent::TurnEnded { text: reply.into(), failed: false, cost_usd: 0.25, unprompted: false });
    w.settle();
}

fn ask(kind: AskKind, request_id: &str) -> HostedEvent {
    let (tool_name, input) = match kind {
        AskKind::Input => (String::new(), Value::Null),
        AskKind::Question => ("AskUserQuestion".into(), json!({ "questions": [{ "question": "Which?", "options": [{ "label": "A" }, { "label": "B" }] }] })),
        _ => ("Bash".into(), json!({ "command": "rm -rf build" })),
    };
    HostedEvent::Ask(Ask { request_id: request_id.into(), kind, tool_name, input, suggestions: json!([]), agent_id: String::new(), tool_use_id: "t1".into(), server: "forms".into(), message: "Your name?".into(), form: json!({ "type": "object", "properties": { "name": { "type": "string" } } }) })
}

#[test]
fn a_new_session_starts_hosted_whatever_it_asked_for() {
    let w = World::new();
    // Old settings and + New's old picker: Cue's terminal, and hosting off. Neither decides anything now.
    let opts = StartOpts { tmux: Some(true), hosted: false, ..Default::default() };
    let r = start_session_with(w.hub(), "claude", &w.home().to_string_lossy(), "hi", "", &opts).unwrap();
    let sid = r["session_id"].as_str().unwrap().to_string();
    assert_eq!(w.hosted.launched().last().map(|l| l.start.clone()), Some(Start::New(sid.clone())));
    assert!(w.launcher.launched().is_empty(), "no terminal");
    assert!(w.hub().session_origin(&sid).is_some_and(|o| o.hosted));
    assert!(start_session_with(w.hub(), "gemini", &w.home().to_string_lossy(), "hi", "", &opts).is_err(), "only an agent Cue can host");
}

#[test]
fn a_new_hosted_session_starts_claude_with_no_terminal_and_hands_it_its_first_message() {
    let w = World::new();
    let sid = started(&w, "fix the login");
    let l = w.hosted.launched();
    assert_eq!(l.len(), 1);
    assert_eq!((&l[0].start, l[0].permissions.as_str(), &l[0].args[..2]), (&Start::New(sid.clone()), "auto", &["--model".to_string(), "opus".to_string()][..]));
    // Then its name for Claude Code's own list, and the team skill every hosted Claude lead starts with
    // (hub/team/out.rs), and nothing else.
    assert_eq!(&l[0].args[2..4], ["-n", "trial"]);
    assert_eq!((l[0].args.len(), l[0].args[4].as_str()), (6, "--append-system-prompt"));
    assert!(l[0].args[5].starts_with("# Working as a crew lead (Cue)"));
    assert!(w.launcher.launched().is_empty(), "no terminal");
    assert_eq!(w.hosted.sent(), vec![(sid.clone(), "fix the login".to_string())]);
    let o = w.hub().session_origin(&sid).unwrap();
    assert!(o.hosted && o.agent_pid.is_some() && o.tmux_pane.is_empty());
    assert!(o.transcript_path.ends_with(&format!("{sid}.jsonl")), "{}", o.transcript_path);
    let s = w.snapshot();
    assert_eq!(s.session(&sid)["name"], "trial");
    assert_eq!(s.last_yours(&sid)["pending"], true, "handed over, not yet taken");
    takes(&w, &sid, "fix the login");
    let s = w.snapshot();
    assert_eq!(s.state(&sid), "working");
    assert!(s.last_yours(&sid)["pending"].is_null(), "taken");
}

#[test]
fn a_hosted_session_that_wont_start_says_why_and_adds_nothing() {
    let w = World::new();
    w.hosted.refuse("couldn't start Claude Code: not found");
    let opts = StartOpts { hosted: true, ..Default::default() };
    let r = start_session_with(w.hub(), "claude", &w.home().to_string_lossy(), "hi", "", &opts);
    assert_eq!(r, Err("couldn't start Claude Code: not found".to_string()));
    assert!(w.snapshot().session_ids().is_empty());
}

#[test]
fn a_message_sent_to_an_idle_one_goes_to_it_directly_and_starts_a_turn_when_taken() {
    let w = World::new();
    let sid = started(&w, "");
    w.send_to(&sid, "add a test");
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), "add a test".to_string())));
    assert!(w.terminal.typed(&sid).is_empty(), "nothing typed anywhere");
    w.hosted_says(&sid, HostedEvent::Taken { text: "add a test".into() });
    let s = w.snapshot();
    assert_eq!(s.state(&sid), "working");
    let yours: Vec<_> = s.thread(&sid).into_iter().filter(|(r, t)| r == "you" && t == "add a test").collect();
    assert_eq!(yours.len(), 1, "one bubble for it: {:?}", s.thread(&sid));
    let last = s.last_yours(&sid);
    assert!(last["pending"].is_null() && last["unsent"].is_null(), "taken, nothing waiting on it (both are left out when false): {last}");
}

/// + New's first message goes under the session's typing gate, as the box's does: a message sent to it while the
/// first is still on its way waits for it, and the two reach Claude in order, never interleaved.
#[test]
fn a_message_sent_while_the_first_is_on_its_way_waits_its_turn() {
    let w = World::new();
    let release = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    w.hosted.hang_next_send(release.clone());
    let dir = w.home().to_string_lossy().into_owned();
    let start = w.client().spawn(move |c| {
        let opts = StartOpts { hosted: true, perm: "auto".into(), ..Default::default() };
        start_session_with(&c.hub, "claude", &dir, "fix the login", "trial", &opts)
    });
    w.hosted.wait_hung();
    let sid = match &w.hosted.launched()[0].start {
        Start::New(sid) => sid.clone(),
        other => panic!("started as {other:?}"),
    };
    let to = sid.clone();
    let second = w.client().spawn(move |c| c.hub.tell(&to, "and the signup", crate::sessions::Kind::Notice));
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(!second.is_finished(), "the second waits while the first is on its way");
    assert!(w.hosted.sent().is_empty(), "nothing handed over yet: {:?}", w.hosted.sent());
    release.store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(start.join().unwrap().is_ok());
    assert!(second.join().unwrap().is_ok());
    assert_eq!(w.hosted.sent(), vec![(sid.clone(), "fix the login".to_string()), (sid, "and the signup".to_string())]);
}

/// #1125: three sent one after another while the first is still on its way reach it in the order you sent them, each
/// once: the ones waiting go first come, first served, not whichever looks first when the way is clear.
#[test]
fn quick_sends_while_one_is_on_its_way_go_in_the_order_sent() {
    let w = World::new();
    let sid = running(&w, "begin");
    turn_ends(&w, &sid, "Ready.");
    let release = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    w.hosted.hang_next_send(release.clone());
    let before = w.hosted.sent().len();
    let mut sends = vec![];
    for (i, text) in ["one", "two", "three", "four"].into_iter().enumerate() {
        let to = sid.clone();
        sends.push(w.client().spawn(move |c| c.hub.send_to_session(&to, text, &[], false)));
        if text == "one" {
            w.hosted.wait_hung();
        } else {
            // Waiting at the gate before the next one is sent, as a person's next send is (#1695: not a fixed
            // 150ms, which a loaded run outlasted and sent the next first).
            w.hub().until_waiting_to_type(&sid, i);
        }
    }
    release.store(true, std::sync::atomic::Ordering::SeqCst);
    for s in sends {
        assert!(s.join().unwrap().is_ok());
    }
    w.settle();
    let sent: Vec<String> = w.hosted.sent()[before..].iter().map(|(_, t)| t.clone()).collect();
    assert_eq!(sent, ["one", "two", "three", "four"], "in order, each once");
    let s = w.snapshot();
    for text in ["one", "two", "three", "four"] {
        assert_eq!(s.session(&sid)["thread"].as_array().unwrap().iter().filter(|e| e["role"] == "you" && e["text"] == text).count(), 1, "{text} once in the chat");
    }
}

/// #1125: ⌘↵ while it replies. The turn is stopped first and the message kept until that turn has ended; then it goes,
/// once, as the next turn's (handed over before the stop, Codex threw it away with the stopped turn).
#[test]
fn send_now_mid_reply_stops_the_turn_first_then_the_message_goes_once() {
    let w = World::new();
    let sid = running(&w, "long job");
    let before = w.hosted.sent().len();
    let said = w.send_now(&sid, "stop and do this");
    assert!(said.to_string().contains("goes the moment that turn ends"), "{said}");
    assert_eq!(w.hosted.interrupted(), [sid.clone()], "its turn is stopped");
    assert_eq!(w.hosted.sent().len(), before, "nothing handed over into the turn being stopped");
    assert_eq!(w.snapshot().session(&sid)["held"]["text"], "stop and do this", "kept, in view, until then");
    turn_ends(&w, &sid, "");
    let after: Vec<String> = w.hosted.sent()[before..].iter().map(|(_, t)| t.clone()).collect();
    assert_eq!(after, ["stop and do this"], "it goes as the stopped turn ends, once");
    takes(&w, &sid, "stop and do this");
    w.hosted_says(&sid, HostedEvent::TurnStarted);
    w.settle();
    let s = w.snapshot();
    assert!(s.session(&sid)["held"].is_null());
    assert!(s.last_yours(&sid)["pending"].is_null(), "taken: {}", s.last_yours(&sid));
    assert_eq!(w.hosted.interrupted().len(), 1, "the turn it started isn't stopped");
}

/// ⌘↵ just as its turn ended by itself: nothing to stop, so it goes at once and the turn it starts runs on.
#[test]
fn send_now_after_the_reply_ended_goes_at_once_and_stops_nothing() {
    let w = World::new();
    let sid = running(&w, "long job");
    turn_ends(&w, &sid, "Done.");
    w.send_now(&sid, "next thing");
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), "next thing".to_string())));
    assert!(w.hosted.interrupted().is_empty(), "{:?}", w.hosted.interrupted());
}

/// Claude says it started a turn the moment it reads your message, and repeats the message back only with its
/// first words, a second or more later: the message is taken at the first.
#[test]
fn a_message_to_an_idle_one_is_taken_when_its_turn_starts() {
    let w = World::new().keeps_till_turn_end();
    let sid = started(&w, "");
    w.send_to(&sid, "add a test");
    w.turn_starts(&sid);
    let s = w.snapshot();
    assert_eq!(s.state(&sid), "working");
    let last = s.last_yours(&sid);
    assert!(last["pending"].is_null() && last["unsent"].is_null(), "taken (both are left out when false): {last}");
    // A second message, sent before it repeats the first: kept in Cue (it's mid-turn), and the repeat of the
    // first takes nothing else.
    w.send_to(&sid, "and the docs");
    w.hosted_says(&sid, HostedEvent::Taken { text: "add a test".into() });
    let s = w.snapshot();
    assert_eq!(s.session(&sid)["held"]["text"], "and the docs", "{}", s.session(&sid));
    assert!(s.session(&sid)["queued"].is_null());
    let yours = s.thread(&sid).into_iter().filter(|(r, _)| r == "you").count();
    assert_eq!(yours, 1, "{:?}", s.thread(&sid));
}

/// A background task that finished starts a turn of its own: nothing of yours is on its way, nothing changes.
#[test]
fn a_turn_nothing_of_yours_started_takes_nothing() {
    let w = World::new();
    let sid = running(&w, "go");
    turn_ends(&w, &sid, "Started the build in the background.");
    w.hosted_says(&sid, HostedEvent::TurnStarted);
    assert_eq!(w.snapshot().state(&sid), "waiting", "at work only once it does something");
    w.hosted_says(&sid, HostedEvent::Said { text: "The build passed.".into(), agent: None });
    assert_eq!(w.snapshot().state(&sid), "working");
}

/// Once handed to Claude a message can't be taken back: mid-turn Cue keeps it (Esc or Edit brings it back to
/// the box), and it goes when the turn ends.
#[test]
fn a_message_sent_mid_turn_is_kept_in_cue_and_goes_when_the_turn_ends() {
    let w = World::new().keeps_till_turn_end();
    let sid = running(&w, "long job");
    let before = w.hosted.sent().len();
    w.send_to(&sid, "also check the docs");
    assert_eq!(w.hosted.sent().len(), before, "not handed to Claude yet");
    assert_eq!(w.snapshot().session(&sid)["held"]["text"], "also check the docs");
    turn_ends(&w, &sid, "Done.");
    w.settle();
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), "also check the docs".to_string())), "sent as the turn ended");
    assert!(w.snapshot().session(&sid)["held"].is_null());
}

/// `/compact` at its prompt: it says it's compacting, so it isn't waiting on you; what you send meanwhile is
/// kept in Cue and goes once it's done.
#[test]
fn compacting_shows_as_such_and_what_you_send_meanwhile_goes_when_it_is_done() {
    let w = World::new();
    let sid = running(&w, "go");
    turn_ends(&w, &sid, "Done.");
    w.hosted_says(&sid, HostedEvent::Compacting { done: false });
    assert!(w.snapshot().session(&sid)["compacting_ms"].as_u64().unwrap_or(0) > 0, "{}", w.snapshot().session(&sid));
    let before = w.hosted.sent().len();
    w.send_to(&sid, "yes");
    assert_eq!(w.hosted.sent().len(), before, "not handed over mid-compact");
    assert_eq!(w.snapshot().session(&sid)["held"]["text"], "yes");
    w.hosted_says(&sid, HostedEvent::Compacting { done: true });
    w.settle();
    let s = w.snapshot();
    assert_eq!(s.session(&sid)["compacting_ms"].as_u64().unwrap_or(0), 0);
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), "yes".to_string())), "sent once it's done");
}

/// A session (a Desk's lead) compacted between turns, a message kept for it going in once it's done (#1389): Claude
/// reports the compact's run as a turn with an empty result. Its last reply shows once, not again as the compact's
/// (read back from its log), and the message's own turn is the one that ends with the next reply.
#[test]
fn a_compaction_between_turns_shows_the_last_reply_once() {
    let w = World::new();
    let sid = running(&w, "is it ready?");
    let last = "Bug #759 is ready for you to check.";
    Transcript::at(w.hub().session_origin(&sid).unwrap().transcript_path).assistant(last);
    turn_ends(&w, &sid, last);
    // Claude Code 2.1.337's lines for `/compact` and the turn after (fixtures/compact_between_turns.jsonl), as Cue reads them.
    let es = crate::hosted::fixture_events(include_str!("../../hosted/fixtures/compact_between_turns.jsonl"));
    let says = |from: usize, to: usize| es[from..to].iter().flatten().filter(|e| !matches!(e, HostedEvent::Started { .. })).for_each(|e| w.hosted_says(&sid, e.clone()));
    says(4, 5);
    w.send_to(&sid, "anything new?");
    says(5, 12);
    w.settle();
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), "anything new?".to_string())), "the kept message goes once it's done");
    let replies = |w: &World| w.snapshot().thread(&sid).into_iter().filter(|(r, _)| r == "agent").map(|(_, t)| t).collect::<Vec<_>>();
    assert_eq!(replies(&w), vec![last.to_string()], "its last reply once, not again after the compaction");
    Transcript::at(w.hub().session_origin(&sid).unwrap().transcript_path).prompt("anything new?").assistant("Nothing new.");
    says(12, 16);
    w.settle();
    assert_eq!(replies(&w), vec![last.to_string(), "Nothing new.".to_string()], "the next reply is the message's");
}

#[test]
fn a_message_kept_mid_turn_can_be_taken_back() {
    let w = World::new().keeps_till_turn_end();
    let sid = running(&w, "long job");
    let before = w.hosted.sent().len();
    w.send_to(&sid, "never mind");
    assert_eq!(w.hub().unhold(&sid).map(|e| e.text).as_deref(), Some("never mind"));
    turn_ends(&w, &sid, "Done.");
    w.settle();
    assert_eq!(w.hosted.sent().len(), before, "nothing went");
}

/// Send now (⌘↵) on a kept message: the turn is stopped, and the message goes the moment it has ended, so it reads it
/// straight away (#1125: handed over before the stop, Codex threw it away with the stopped turn).
#[test]
fn send_now_on_a_kept_message_stops_the_turn_and_it_goes_as_that_ends() {
    let w = World::new().keeps_till_turn_end();
    let sid = running(&w, "long job");
    w.send_to(&sid, "do this instead");
    let before = w.hosted.sent().len();
    w.hub().send_held(&sid, true).unwrap();
    assert_eq!(w.hosted.interrupted(), [sid.clone()], "the turn it was on is stopped");
    assert_eq!(w.hosted.sent().len(), before, "not into the turn being stopped");
    assert_eq!(w.snapshot().session(&sid)["held"]["text"], "do this instead", "still in view, kept");
    // The stopped turn ends as Claude ends one it was told to stop; the message goes then, and the next turn starts
    // with it: taken there, and the turn is about it.
    w.hosted_says(&sid, HostedEvent::TurnEnded { text: "[ede_diagnostic] stopped".into(), failed: true, cost_usd: 0.0, unprompted: false });
    w.settle();
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), "do this instead".to_string())));
    let s = w.snapshot();
    assert!(s.session(&sid)["held"].is_null() && s.session(&sid)["queued"].is_null(), "it's reading it now: {}", s.session(&sid));
    w.turn_starts(&sid);
    let s = w.snapshot();
    let last = s.last_yours(&sid);
    assert!(last["pending"].is_null(), "taken as its turn started: {last}");
    assert_eq!(s.session(&sid)["prompt"], "do this instead");
    assert_eq!(s.state(&sid), "working");
}

/// #473: its turn over, its teammate still at work in the background. The teammate's lines and task news don't
/// make it "working" again, so a message to it goes straight in (Claude takes it as its next turn) with no stop,
/// which would end the teammate too. A Stop pressed on purpose, mid-turn, still stops it.
#[test]
fn a_message_while_only_its_background_agents_work_goes_in_without_stopping_them() {
    let w = World::new();
    let sid = running(&w, "build it with a teammate");
    let agent = Some("call-1".to_string());
    w.hosted_says(&sid, HostedEvent::Task { what: "task_started".into(), detail: json!({ "task_type": "local_agent", "tool_use_id": "call-1", "task_id": "a1" }) });
    turn_ends(&w, &sid, "A teammate is on it.");
    w.hosted_says(&sid, HostedEvent::Task { what: "task_progress".into(), detail: json!({ "task_id": "a1", "tool_use_id": "call-1", "description": "Running the tests" }) });
    w.hosted_says(&sid, HostedEvent::Said { text: "Now the full run.".into(), agent: agent.clone() });
    w.hosted_says(&sid, HostedEvent::ToolCall { id: "t9".into(), name: "Bash".into(), input: json!({ "command": "npm test" }), agent: agent.clone() });
    w.hosted_says(&sid, HostedEvent::ToolResult { id: "t9".into(), output: json!("ok"), failed: false, agent });
    w.settle();
    assert_ne!(w.snapshot().state(&sid), "working", "its own turn is over: its teammate's work isn't its turn");
    w.send_to(&sid, "Doing anything or are you done?");
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), "Doing anything or are you done?".to_string())), "it goes in, not kept");
    assert!(w.snapshot().session(&sid)["held"].is_null());
    // Send now (⌘↵, or a held message's button) with nothing held stops nothing either.
    let _ = w.hub().send_held(&sid, true);
    assert!(w.hosted.interrupted().is_empty(), "nothing stopped its teammate: {:?}", w.hosted.interrupted());
    // Its next turn under way (its own lines): a Stop pressed on purpose stops it.
    w.hosted_says(&sid, HostedEvent::TurnStarted);
    w.hosted_says(&sid, HostedEvent::Said { text: "Still building.".into(), agent: None });
    w.settle();
    assert_eq!(w.snapshot().state(&sid), "working");
    w.hub().interrupt(&sid).unwrap();
    assert_eq!(w.hosted.interrupted(), [sid.clone()], "your Stop stops it");
}

/// #787: its turn over, waiting on its teammate, which asks you something. Answered, the teammate goes on, and
/// the lead is still at its prompt: your next message goes straight in, nothing kept, nothing stopped (a stop would
/// end the teammate and the turn your message started).
#[test]
fn answering_its_teammates_ask_leaves_it_at_its_prompt_so_your_message_goes_in_and_stops_nothing() {
    let w = World::new();
    let sid = running(&w, "build it with a teammate");
    let log = w.hub().session_origin(&sid).unwrap().transcript_path;
    Transcript::at(&log).background_agent("a1", "Build it");
    turn_ends(&w, &sid, "A teammate is on it.");
    assert_eq!(w.snapshot().state(&sid), "agent", "at its prompt, waiting on its teammate");
    let HostedEvent::Ask(mut a) = ask(AskKind::Permission, "r1") else { unreachable!() };
    a.agent_id = "a1".into();
    w.hosted_says(&sid, HostedEvent::Ask(a));
    let id = w.snapshot().card(&sid)["id"].as_str().unwrap().to_string();
    w.answer(&id, json!({ "behavior": "allow" }));
    w.settle();
    assert_eq!(w.snapshot().state(&sid), "agent", "its teammate goes on; the lead's own turn is still over");
    w.send_to(&sid, "where ?");
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), "where ?".to_string())), "it goes in, not kept");
    assert!(w.snapshot().session(&sid)["held"].is_null());
    let _ = w.hub().send_held(&sid, true);
    assert!(w.hosted.interrupted().is_empty(), "nothing stopped its teammate: {:?}", w.hosted.interrupted());
}

/// #787: Send now on a hosted session is Cue's own stop, to send your message: its log's "[Request interrupted by
/// user]" isn't read as a turn you stopped, so no "Interrupted" card.
#[test]
fn send_now_on_a_hosted_session_is_no_interrupted_card() {
    let w = World::new().keeps_till_turn_end();
    let sid = running(&w, "long job");
    let log = w.hub().session_origin(&sid).unwrap().transcript_path;
    w.send_to(&sid, "do this instead");
    w.hub().send_held(&sid, true).unwrap();
    assert_eq!(w.hosted.interrupted(), [sid.clone()]);
    Transcript::at(&log).entry(json!({ "type": "user", "message": { "content": [{ "type": "text", "text": "[Request interrupted by user]" }] } }));
    w.hosted_says(&sid, HostedEvent::TurnEnded { text: "[ede_diagnostic] stopped".into(), failed: true, cost_usd: 0.0, unprompted: false });
    // The message goes as the stopped turn ends (#1125), and its turn starts with it.
    w.settle();
    assert_eq!(w.hosted.sent().iter().filter(|(_, t)| t == "do this instead").count(), 1);
    w.turn_starts(&sid);
    // Past the moments a message reaching it vouches for it at work (activity.rs LOG_LAG_MS).
    w.advance(15_000);
    w.tick(false);
    let s = w.snapshot();
    assert_eq!(s.state(&sid), "working", "at work on your message");
    assert!(!w.hub().pending().iter().any(|i| i.origin.session_id == sid && i.interrupted), "no Interrupted card");
}

#[test]
fn a_turn_that_ends_is_a_finished_turn_card_with_its_cost() {
    let w = World::new();
    let sid = running(&w, "go");
    turn_ends(&w, &sid, "All done.");
    let s = w.snapshot();
    assert_eq!(s.state(&sid), "waiting");
    assert_eq!(s.card(&sid)["kind"], "waiting");
    assert_eq!(w.hub().session_cost(&sid).unwrap_or(0.25), 0.25);
}

/// A Stop hook of yours sent it back to work (a checklist): the card shows the answer it gave before that,
/// and the hook's follow-up folds away under it, as for a terminal session.
#[test]
fn a_stop_hooks_follow_up_folds_under_the_answer() {
    let w = World::new();
    let sid = running(&w, "fix the token expiry");
    let log = w.hub().session_origin(&sid).unwrap().transcript_path;
    Transcript::at(&log)
        .assistant("Done: expiry fixed.")
        .entry(json!({ "type": "system", "subtype": "stop_hook_summary", "hookCount": 1 }))
        .entry(json!({ "type": "user", "isMeta": true, "message": { "role": "user", "content": "Stop hook feedback:\n[bash rules-check-stop.sh]: Unaudited edits this turn." } }))
        .assistant("1. SHAPE: fine.");
    turn_ends(&w, &sid, "1. SHAPE: fine.");
    let s = w.snapshot();
    let card = s.card(&sid);
    assert_eq!(card["message"], "Done: expiry fixed.");
    assert_eq!(card["followup"], "1. SHAPE: fine.");
}

#[test]
fn a_permission_is_a_card_whose_answer_goes_back_to_the_session() {
    let w = World::new();
    let sid = running(&w, "clean up");
    w.hosted_says(&sid, ask(AskKind::Permission, "r1"));
    let s = w.snapshot();
    let card = s.card(&sid);
    assert_eq!((card["kind"].as_str(), card["tool_name"].as_str(), s.state(&sid).as_str()), (Some("permission"), Some("Bash"), "deciding"));
    let id = card["id"].as_str().unwrap().to_string();
    w.answer(&id, json!({ "behavior": "deny", "message": "use cargo clean" }));
    until("its answer", || !w.hosted.answers().is_empty());
    let (to, request, given) = w.hosted.answers().remove(0);
    assert_eq!((to.as_str(), request.as_str()), (sid.as_str(), "r1"));
    let Answer::Decision(d) = given else { panic!("{given:?}") };
    assert_eq!((d.behavior.as_str(), d.message.as_deref()), ("deny", Some("use cargo clean")));
}

#[test]
fn an_mcp_servers_form_is_an_input_card_answered_with_what_you_filled_in() {
    let w = World::new();
    let sid = running(&w, "sign me up");
    w.hosted_says(&sid, ask(AskKind::Input, "e1"));
    let card = w.snapshot().card(&sid).clone();
    assert_eq!((card["kind"].as_str(), card["tool_name"].as_str()), (Some("input"), Some("forms")));
    assert_eq!((card["tool_input"]["message"].as_str(), card["tool_input"]["form"]["type"].as_str()), (Some("Your name?"), Some("object")));
    w.answer(card["id"].as_str().unwrap(), json!({ "behavior": "allow", "answers": { "name": "Ada" } }));
    until("its answer", || !w.hosted.answers().is_empty());
    let Answer::Input { action, content } = w.hosted.answers().remove(0).2 else { panic!("not a form's answer") };
    assert_eq!((action, content), (InputAction::Accept, json!({ "name": "Ada" })));
}

/// A form with nothing to fill in (Codex's "Allow Computer Use to use “Cue”?", #1135): the chat keeps what it asked,
/// in its own words, and how you answered it, "allowed" or "denied", never "node_repl: node_repl" and an empty "answered:".
#[test]
fn an_answered_form_keeps_its_question_and_your_answer_in_the_chat() {
    let w = World::new();
    let sid = running(&w, "check the app");
    let form = |request_id: &str| {
        HostedEvent::Ask(Ask { request_id: request_id.into(), kind: AskKind::Input, tool_name: String::new(), input: Value::Null, suggestions: json!([]), agent_id: String::new(), tool_use_id: String::new(), server: "node_repl".into(), message: "Allow Computer Use to use \"Cue\"?".into(), form: json!({ "type": "object", "properties": {} }) })
    };
    let thread = |w: &World| w.snapshot().session(&sid)["thread"].as_array().unwrap().iter().filter(|e| e["role"] != "you" || e["decision"] == true).map(|e| format!("{}: {}", e["role"].as_str().unwrap(), e["text"].as_str().unwrap())).collect::<Vec<_>>();
    w.hosted_says(&sid, form("0"));
    let id = w.snapshot().card(&sid)["id"].as_str().unwrap().to_string();
    w.answer(&id, json!({ "behavior": "allow", "answers": {} }));
    until("its answer", || w.hosted.answers().len() == 1);
    w.hosted_says(&sid, form("1"));
    let id = w.snapshot().card(&sid)["id"].as_str().unwrap().to_string();
    w.answer(&id, json!({ "behavior": "deny" }));
    until("its answer", || w.hosted.answers().len() == 2);
    let asked = "agent: asked: Allow Computer Use to use \"Cue\"?";
    assert_eq!(thread(&w).into_iter().filter(|e| !e.starts_with("you: check")).collect::<Vec<_>>(), vec![asked.to_string(), "you: allowed".into(), asked.into(), "you: denied".into()]);
    // A form with fields says what you gave it.
    w.hosted_says(&sid, ask(AskKind::Input, "e1"));
    let id = w.snapshot().card(&sid)["id"].as_str().unwrap().to_string();
    w.answer(&id, json!({ "behavior": "allow", "answers": { "name": "Ada" } }));
    until("its answer", || w.hosted.answers().len() == 3);
    assert_eq!(thread(&w)[thread(&w).len() - 2..], ["agent: asked: Your name?".to_string(), "you: answered: Ada".into()]);
}

#[test]
fn a_card_that_goes_unanswered_is_a_denial_so_claude_never_waits_on_it() {
    let w = World::new();
    let sid = running(&w, "go");
    w.hosted_says(&sid, ask(AskKind::Question, "q1"));
    let id = w.snapshot().card(&sid)["id"].as_str().unwrap().to_string();
    w.hub().finish(&id, "gone", "dismissed");
    until("its answer", || !w.hosted.answers().is_empty());
    let Answer::Decision(d) = w.hosted.answers().remove(0).2 else { panic!("not a decision") };
    assert_eq!(d.behavior, "deny");
}

#[test]
fn stop_interrupts_it_directly_and_presses_nothing() {
    let w = World::new();
    let sid = running(&w, "go");
    w.ask(json!({ "type": "interrupt", "session_id": sid }));
    assert_eq!(w.hosted.interrupted(), vec![sid.clone()]);
    assert!(w.terminal.keys(&sid).is_empty());
}

/// Claude ends a turn you stopped as an error ("[ede_diagnostic] …"): that's the stop, not a failure. No "Stopped
/// on an error" card, and it stays stopped though the step it was on reported back in between. A turn that
/// fails on its own still says so.
#[test]
fn a_turn_you_stopped_ends_stopped_not_on_an_error() {
    let w = World::new();
    let sid = running(&w, "go");
    w.ask(json!({ "type": "interrupt", "session_id": sid }));
    w.hosted_says(&sid, HostedEvent::ToolResult { id: "t1".into(), output: json!("[Request interrupted by user for tool use]"), failed: true, agent: None });
    w.hosted_says(&sid, HostedEvent::TurnEnded { text: "[ede_diagnostic] result_type=user last_content_type=n/a stop_reason=tool_use".into(), failed: true, cost_usd: 0.1, unprompted: false });
    w.settle();
    assert!(w.snapshot().cards_of(&sid).is_empty(), "no card: {:?}", w.snapshot().cards_of(&sid));
    assert_eq!(w.snapshot().state(&sid), "stopped");

    takes(&w, &sid, "again");
    w.hosted_says(&sid, HostedEvent::TurnEnded { text: "Overloaded".into(), failed: true, cost_usd: 0.0, unprompted: false });
    w.settle();
    assert_eq!((w.snapshot().state(&sid).as_str(), w.snapshot().session(&sid)["doing"].as_str()), ("working", Some("Claude is overloaded")), "it waits that out (#2126)");
    takes(&w, &sid, "once more");
    w.hosted_says(&sid, HostedEvent::TurnEnded { text: "Bad request".into(), failed: true, cost_usd: 0.0, unprompted: false });
    w.settle();
    assert_eq!(w.snapshot().card(&sid)["message"], "Stopped on an error: Bad request", "nobody stopped this one");
}

/// Cue stopped mid-turn (a reinstall): the session comes back paused at its prompt, not still working, so your
/// next message starts it with a turn of its own instead of sitting as queued behind one that's gone.
#[test]
fn restarted_mid_turn_a_message_starts_it_rather_than_queueing() {
    let mut w = World::new();
    let sid = running(&w, "go");
    assert_eq!(w.snapshot().state(&sid), "working");
    w.relaunch();
    assert_ne!(w.snapshot().state(&sid), "working", "its turn ended with the Cue that ran it");
    assert_eq!(w.snapshot().session(&sid)["cut_by_restart"], true, "the chat says Cue ended it, not you");
    w.ask(json!({ "type": "send_to", "session_id": sid, "text": "what are you doing" }));
    assert_eq!(w.hosted.launched().last().map(|l| l.start.clone()), Some(Start::Resume(sid.clone())));
    assert!(w.snapshot().session(&sid)["queued"].is_null(), "not queued: nothing is working on a turn");
    takes(&w, &sid, "what are you doing");
    assert!(w.snapshot().session(&sid)["cut_by_restart"].is_null(), "at work again: the note goes");
}

/// Cue starting picks up the hosted sessions cue-host kept running off the window's thread (#456: with many, the
/// window took no click or key for seconds after every restart), and a message sent meanwhile waits until they
/// are picked up: it never reaches one mid-pickup.
#[test]
fn starting_cue_picks_hosted_sessions_up_without_holding_the_window_and_a_message_meanwhile_waits() {
    let mut w = World::new();
    let sid = running(&w, "go");
    turn_ends(&w, &sid, "Done.");
    w.hosted.under_host(&sid);
    w.hosted.slow_reattach(600);
    let t0 = std::time::Instant::now();
    let picking = w.relaunch_as_cue_starts();
    assert!(t0.elapsed() < std::time::Duration::from_millis(300), "the window's thread goes on at once: {:?}", t0.elapsed());
    w.ask(json!({ "type": "send_to", "session_id": sid, "text": "next" }));
    assert!(t0.elapsed() >= std::time::Duration::from_millis(600), "the message waited for the pickup: {:?}", t0.elapsed());
    picking.join().unwrap();
    assert!(w.hosted.sent_mid_pickup().is_empty(), "{:?}", w.hosted.sent_mid_pickup());
    assert!(w.hosted.sent().contains(&(sid.clone(), "next".to_string())), "then it went: {:?}", w.hosted.sent());
}

/// Stop, or Send now, while Claude is starting up with your message next in its input: nothing is interrupted
/// (that would end the turn your message starts before it begins).
#[test]
fn stop_while_it_starts_up_doesnt_end_the_turn_your_message_starts() {
    let mut w = World::new();
    let sid = running(&w, "go");
    turn_ends(&w, &sid, "Done.");
    w.relaunch();
    w.ask(json!({ "type": "send_to", "session_id": sid, "text": "next" }));
    w.ask(json!({ "type": "interrupt", "session_id": sid }));
    assert!(w.hosted.interrupted().is_empty(), "Claude hasn't started a turn yet: {:?}", w.hosted.interrupted());
    // Once it has, Stop stops it.
    takes(&w, &sid, "next");
    w.ask(json!({ "type": "interrupt", "session_id": sid }));
    assert_eq!(w.hosted.interrupted(), vec![sid.clone()]);
}

#[test]
fn claude_exiting_mid_turn_leaves_it_paused_with_a_card_and_the_next_message_starts_it_again() {
    let w = World::new();
    let sid = running(&w, "go");
    w.hosted_says(&sid, ask(AskKind::Permission, "r1"));
    w.hosted.exits(&sid);
    w.hosted_says(&sid, HostedEvent::Exited { code: Some(3), during_turn: true, last_words: "fatal: out of memory\n".into() });
    w.settle();
    let s = w.snapshot();
    let card = s.card(&sid);
    assert_eq!(card["kind"], "waiting", "its ask went; the turn's end says why");
    assert!(card["message"].as_str().unwrap_or("").contains("out of memory"), "{card}");
    assert_eq!(w.hub().session_origin(&sid).unwrap().agent_pid, None, "paused");
    w.send_to(&sid, "try again");
    let l = w.hosted.launched();
    assert_eq!(l.last().map(|l| &l.start), Some(&Start::Resume(sid.clone())));
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), "try again".to_string())));
    assert!(w.hub().session_origin(&sid).unwrap().agent_pid.is_some());
}

#[test]
fn after_a_relaunch_it_is_paused_kept_and_resumed_by_your_next_message() {
    let mut w = World::new();
    let sid = running(&w, "go");
    turn_ends(&w, &sid, "Done.");
    w.relaunch();
    let o = w.hub().session_origin(&sid).expect("still there after the relaunch");
    assert!(o.hosted && o.agent_pid.is_none(), "paused: its Claude ended with the old Cue");
    // Claude Code's own list of running sessions never has a hosted one: that's no reason to end it.
    w.hub().sweep("", Some(&Default::default()));
    w.advance(60 * 60 * 1000);
    w.hub().sweep("", Some(&Default::default()));
    assert!(w.hub().session_origin(&sid).is_some());
    w.send_to(&sid, "next");
    assert_eq!(w.hosted.launched().last().map(|l| l.start.clone()), Some(Start::Resume(sid.clone())));
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), "next".to_string())));
}

#[test]
fn close_ends_its_claude_and_the_session() {
    let w = World::new();
    let sid = running(&w, "go");
    turn_ends(&w, &sid, "Done.");
    end_session(w.hub(), &sid).unwrap();
    assert_eq!(w.hosted.closed(), vec![sid.clone()]);
    assert!(w.hub().session_origin(&sid).is_none());
}

#[test]
fn a_parked_hosted_session_resumes_hosted() {
    let w = World::new();
    let sid = running(&w, "go");
    turn_ends(&w, &sid, "Done.");
    park(w.hub(), &sid).unwrap();
    assert!(w.hub().parked(&sid).is_some());
    resume_parked_session(w.hub(), &sid, "pick it up").unwrap();
    assert_eq!(w.hosted.launched().last().map(|l| l.start.clone()), Some(Start::Resume(sid.clone())), "hosted it was, hosted it stays");
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), "pick it up".to_string())));
    assert!(w.launcher.launched().is_empty());
    assert!(w.hub().session_origin(&sid).is_some_and(|o| o.hosted));
}

#[test]
fn move_to_cue_resumes_a_terminal_session_hosted() {
    let w = World::new();
    let agent = AgentProcess::start();
    let a = w.session("t").in_folder(w.home()).running_as(agent.pid);
    a.transcript().prompt("go").assistant("Done.").turn_end();
    a.prompt("go").stop("Done.");
    w.hub().name_new("t", "mine");
    let said = move_session_to_cue(w.hub(), "t").unwrap();
    assert_eq!(said, "Moved to Cue: hosted here now");
    assert!(!agent.running(), "the terminal one ended first");
    assert_eq!(w.hosted.launched().last().map(|l| l.start.clone()), Some(Start::Resume("t".into())));
    assert!(w.launcher.launched().is_empty(), "no tmux window");
    let o = w.hub().session_origin("t").unwrap();
    assert!(o.hosted && o.tty.is_empty());
    assert_eq!(w.snapshot().session("t")["name"], "mine");
}

#[test]
fn move_to_terminal_closes_it_and_resumes_it_in_a_tab_as_a_terminal_session() {
    let w = World::new();
    let sid = running(&w, "go");
    turn_ends(&w, &sid, "Done.");
    move_to_terminal_now(w.hub(), &sid).unwrap();
    assert_eq!(w.hosted.closed(), vec![sid.clone()]);
    let l = w.launcher.last();
    assert!(l.line.contains(&format!("claude --resume '{sid}'")), "{}", l.line);
    assert!(l.machine.is_empty(), "a plain tab of your terminal app on this Mac");
    let o = w.hub().session_origin(&sid).unwrap();
    assert!(!o.hosted && o.agent_pid.is_none());
    assert_eq!(w.snapshot().session(&sid)["name"], "trial");
}

#[test]
fn its_card_isnt_taken_for_answered_in_a_terminal_it_doesnt_have() {
    let w = World::new();
    let sid = running(&w, "clean up");
    let log = Transcript::at(w.hub().session_origin(&sid).unwrap().transcript_path);
    log.tool_use("toolu_1", "Bash", json!({ "command": "rm -rf build" }));
    w.hosted_says(&sid, ask(AskKind::Permission, "r1"));
    // Cue's answer reached it a moment ago, and its transcript already says so.
    log.tool_result("toolu_1");
    w.tick(false);
    assert_eq!(w.snapshot().card(&sid)["kind"], "permission", "still the card you answer: only Cue answers it");
}

#[test]
fn the_watcher_leaves_a_hosted_session_to_its_own_exit_report() {
    let w = World::new();
    let sid = running(&w, "go");
    // The stand-in's process ids are no real process's: to the watcher, its Claude looks dead.
    w.tick(false);
    assert!(w.hub().session_origin(&sid).is_some(), "not dropped: an exit is the session's to report, and it pauses it");
}

/// An old session of Cue's terminal, as its row was saved: in a tmux pane, not hosted, no conversation path, its
/// folder changed after it started (Claude keeps the conversation under the folder it started in). It ended there.
fn old_terminal_session(w: &World, sid: &str, started_in: &std::path::Path, now_in: &std::path::Path) {
    for d in [started_in, now_in] {
        std::fs::create_dir_all(d).unwrap();
    }
    let o = crate::model::Origin { session_id: sid.into(), harness: "claude".into(), cwd: now_in.to_string_lossy().into(), term_program: "tmux".into(), tmux_pane: "%3".into(), tty: "/dev/ttys004".into(), ..Default::default() };
    w.hub().event(o.clone(), "active", "fix the login".into(), vec![], "");
    w.hub().event(o.clone(), "stopped", "Fixed.".into(), vec![], "");
    w.hub().event(o, "ended", String::new(), vec![], "");
    w.settle();
}

#[test]
fn an_old_terminal_session_resumes_hosted_with_its_conversation() {
    let w = World::new();
    let (a, b) = (w.home().join("started-here"), w.home().join("moved-here"));
    old_terminal_session(&w, "old1", &a, &b);
    let log = crate::live::claude_transcript_path(&a.to_string_lossy(), "old1");
    Transcript::at(&log).entry(json!({"type": "user", "cwd": a.to_string_lossy(), "message": {"content": "fix the login"}})).assistant("Fixed.");
    // Closed, then resumed from there (and the same from Parked).
    let p = crate::ipc::closed_record(w.hub(), "old1").unwrap();
    assert_eq!(crate::ipc::resume_record(w.hub(), p, "").unwrap(), "Resumed, hosted in Cue");
    let l = w.hosted.launched().last().cloned().unwrap();
    assert_eq!(l.start, Start::Resume("old1".into()), "its conversation picked up, not a new empty one");
    assert_eq!(std::fs::canonicalize(&l.cwd).unwrap(), std::fs::canonicalize(&a).unwrap(), "from the folder Claude keeps it under");
    assert!(w.launcher.launched().is_empty(), "no terminal");
    let o = w.hub().session_origin("old1").unwrap();
    assert!(o.hosted && o.tmux_pane.is_empty() && o.tty.is_empty(), "{o:?}");
    assert_eq!(std::path::PathBuf::from(&o.transcript_path), log);
}

#[test]
fn an_old_terminal_session_whose_conversation_is_gone_says_so_instead_of_starting_empty() {
    let w = World::new();
    let a = w.home().join("gone-here");
    old_terminal_session(&w, "old2", &a, &a);
    let p = crate::ipc::closed_record(w.hub(), "old2").unwrap();
    w.hub().add_parked(p.session);
    assert_eq!(resume_parked_session(w.hub(), "old2", ""), Err("Claude Code no longer has its conversation, so it would start empty".to_string()));
    assert!(w.hosted.launched().is_empty());
    assert!(w.hub().parked("old2").is_some(), "still under Parked");
}
