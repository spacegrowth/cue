//! Messages between sessions in a session's chat, both ways: one it got says who sent it (the name Cue shows for that
//! session) and its project; one a hosted session sent with SendMessage says who to and how it did: sending, waiting,
//! answered when that session wrote back, or failed with why.

use crate::hosted::HostedEvent;
use crate::ipc::{start_session_with, StartOpts};
use crate::testing::{Transcript, World};
use serde_json::{json, Value};

/// A hosted session started with `message`, which Claude has taken (its turn under way, its log written): its id.
fn running(w: &World, message: &str) -> String {
    let opts = StartOpts { hosted: true, perm: "auto".into(), extra: "--model opus".into(), ..Default::default() };
    let sid = start_session_with(w.hub(), "claude", &w.home().to_string_lossy(), message, "trial", &opts).unwrap()["session_id"].as_str().unwrap().to_string();
    w.hosted_says(&sid, HostedEvent::Taken { text: message.into() });
    Transcript::at(&log(w, &sid)).prompt(message);
    sid
}

fn log(w: &World, sid: &str) -> String {
    w.hub().session_origin(sid).unwrap().transcript_path
}

fn turn_ends(w: &World, sid: &str, reply: &str) {
    w.hosted_says(sid, HostedEvent::TurnEnded { text: reply.into(), failed: false, cost_usd: 0.25, unprompted: false });
    w.settle();
}

fn sends(w: &World, sid: &str, id: &str, to: &str, message: &str) {
    w.hosted_says(sid, HostedEvent::ToolCall { id: id.into(), name: "SendMessage".into(), input: json!({ "to": to, "message": message, "summary": "a word" }), agent: None });
}

fn comes_back(w: &World, sid: &str, id: &str, result: Value) {
    let output = json!([{ "type": "text", "text": result.to_string() }]);
    w.hosted_says(sid, HostedEvent::ToolResult { id: id.into(), output, failed: false, agent: None });
}

/// The session with pid `pid` wrote `body` to `sid`: in `sid`'s log, as Claude Code puts another session's message.
fn writes_to(w: &World, sid: &str, pid: i32, body: &str) {
    w.advance(1000);
    let text = format!("Another Claude session sent a message:\n<cross-session-message from-name=\"cue-9e\">\n{body}\n</cross-session-message>");
    Transcript::at(&log(w, sid)).prompt_from(&text, "p2", json!({ "kind": "peer", "name": "cue-9e", "body": body, "verifiedPeerPid": pid }));
    w.advance(1000);
}

fn peers(w: &World, sid: &str) -> Vec<Value> {
    w.snapshot().session(sid)["thread"].as_array().unwrap().iter().filter(|e| e["role"] == "peer").cloned().collect()
}

#[test]
fn a_message_it_sends_another_session_shows_sending_then_waiting_then_answered_when_that_session_writes_back() {
    let w = World::new();
    w.session("b").in_project("loops").running_as(4242).prompt("go");
    w.hub().rename("b", "helper").unwrap();
    let a = running(&w, "ask the helper");
    sends(&w, &a, "s1", "helper [f7c5db]", "Can #452 wait about 20 min?");
    let sent = peers(&w, &a);
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!((sent[0]["to"].as_str(), sent[0]["to_sid"].as_str(), sent[0]["sent"].as_str(), sent[0]["text"].as_str()), (Some("helper"), Some("b"), Some("sending"), Some("Can #452 wait about 20 min?")));
    assert!(sent[0].get("from").is_none(), "a message it sent has no sender: {}", sent[0]);
    comes_back(&w, &a, "s1", json!({ "success": true, "message": "Message sent to helper" }));
    assert_eq!(peers(&w, &a)[0]["sent"], "waiting");
    writes_to(&w, &a, 4242, "It can wait.");
    turn_ends(&w, &a, "The helper says it can wait.");
    let thread = w.snapshot().session(&a)["thread"].clone();
    let p = peers(&w, &a);
    assert_eq!(p.len(), 2, "{thread}");
    assert_eq!((p[1]["from"].as_str(), p[1]["from_sid"].as_str(), p[1]["text"].as_str()), (Some("helper"), Some("b"), Some("It can wait.")), "{thread}");
    assert_eq!(p[0]["sent"], "answered", "{thread}");
    assert_eq!(p[0]["answered_ms"], p[1]["at_ms"], "answered when the answer came");
    let roles: Vec<&str> = thread.as_array().unwrap().iter().map(|e| e["role"].as_str().unwrap()).collect();
    assert_eq!(roles.iter().rev().take(3).collect::<Vec<_>>(), [&"agent", &"peer", &"peer"], "sent, its answer, then the reply: {roles:?}");
}

#[test]
fn only_the_latest_message_still_waiting_on_a_session_is_answered_by_it() {
    let w = World::new();
    w.session("b").in_project("loops").running_as(4242).prompt("go");
    w.hub().rename("b", "helper").unwrap();
    let a = running(&w, "ask the helper twice");
    for (id, text) in [("s1", "First?"), ("s2", "Second?")] {
        sends(&w, &a, id, "helper", text);
        comes_back(&w, &a, id, json!({ "success": true }));
    }
    writes_to(&w, &a, 4242, "Yes to the second.");
    turn_ends(&w, &a, "Done.");
    let states: Vec<String> = peers(&w, &a).iter().map(|e| format!("{} {}", e["text"].as_str().unwrap(), e["sent"].as_str().unwrap_or("-"))).collect();
    assert_eq!(states, ["First? waiting", "Second? answered", "Yes to the second. -"]);
}

#[test]
fn a_message_that_didnt_go_says_failed_and_why() {
    let w = World::new();
    let a = running(&w, "ask x");
    sends(&w, &a, "s1", "x", "Are you there?");
    comes_back(&w, &a, "s1", json!({ "success": false, "message": "No agent named 'x' is reachable." }));
    let p = peers(&w, &a);
    assert_eq!((p[0]["to"].as_str(), p[0].get("to_sid"), p[0]["sent"].as_str(), p[0]["why"].as_str()), (Some("x"), None, Some("failed"), Some("No agent named 'x' is reachable.")), "{p:?}");
}

#[test]
fn a_message_it_got_says_the_senders_name_in_cue_and_its_project() {
    let w = World::new();
    w.session("b").in_project("loops").running_as(4242).prompt("go");
    let a = running(&w, "lead");
    writes_to(&w, &a, 4242, "The loops are green.");
    turn_ends(&w, &a, "Good.");
    let project = w.snapshot().session("b")["project"].as_str().unwrap().to_string();
    assert!(!project.is_empty());
    let p = peers(&w, &a);
    assert_eq!((p[0]["from"].as_str(), p[0]["project"].as_str(), p[0]["from_sid"].as_str()), (Some("loops"), Some(project.as_str()), Some("b")), "by its folder's name while it has none in Cue: {p:?}");
    w.hub().rename("b", "loop keeper").unwrap();
    writes_to(&w, &a, 4242, "Still green.");
    turn_ends(&w, &a, "Good.");
    let p = peers(&w, &a);
    assert_eq!((p[1]["from"].as_str(), p[1]["project"].as_str()), (Some("loop keeper"), Some(project.as_str())), "by the name you gave it: {p:?}");
}

#[test]
fn a_message_to_main_or_its_own_teammate_is_no_other_sessions_and_isnt_noted() {
    let w = World::new();
    let a = running(&w, "lead a crew");
    w.hosted_says(&a, HostedEvent::ToolCall { id: "t1".into(), name: "Agent".into(), input: json!({ "name": "keeper", "description": "keep it", "prompt": "Keep the list.", "run_in_background": true }), agent: None });
    sends(&w, &a, "s1", "keeper", "Carry on.");
    sends(&w, &a, "s2", "main", "Done here.");
    sends(&w, &a, "s3", "a74648c287d6e1f9c", "And you.");
    sends(&w, &a, "s4", "*", "Everyone stop.");
    assert!(peers(&w, &a).is_empty(), "{:?}", peers(&w, &a));
}

#[test]
fn another_session_by_the_same_name_writing_back_doesnt_answer_a_message_sent_to_the_first() {
    let w = World::new();
    w.session("b").in_project("loops").running_as(4242).prompt("go");
    w.hub().rename("b", "helper").unwrap();
    w.session("c").in_project("helper").running_as(4343).prompt("go");
    let a = running(&w, "ask the helper");
    sends(&w, &a, "s1", "helper", "Can it wait?");
    comes_back(&w, &a, "s1", json!({ "success": true }));
    writes_to(&w, &a, 4343, "Not me.");
    turn_ends(&w, &a, "Hm.");
    let p = peers(&w, &a);
    assert_eq!((p[0]["to_sid"].as_str(), p[0]["sent"].as_str()), (Some("b"), Some("waiting")), "{p:?}");
    assert_eq!((p[1]["from"].as_str(), p[1]["from_sid"].as_str()), (Some("helper"), Some("c")), "{p:?}");
}

#[test]
fn a_message_still_sending_when_its_session_stops_says_failed() {
    let w = World::new();
    let a = running(&w, "ask x");
    sends(&w, &a, "s1", "x", "Are you there?");
    w.hosted_says(&a, HostedEvent::Exited { code: Some(1), during_turn: true, last_words: String::new() });
    w.settle();
    let p = peers(&w, &a);
    assert_eq!((p[0]["sent"].as_str(), p[0]["why"].as_str()), (Some("failed"), Some(crate::sessions::peers::NO_RESULT)), "{p:?}");
    comes_back(&w, &a, "s1", json!({ "success": true }));
    let p = peers(&w, &a);
    assert_eq!((p[0]["sent"].as_str(), p[0].get("why")), (Some("waiting"), None), "a result that comes after all still settles it: {p:?}");
}

#[test]
fn a_quick_answer_in_the_same_words_as_the_message_it_sent_is_kept_and_answers_it() {
    let w = World::new();
    w.session("b").in_project("loops").running_as(4242).prompt("go");
    w.hub().rename("b", "helper").unwrap();
    let a = running(&w, "tell the helper ok");
    sends(&w, &a, "s1", "helper", "ok");
    comes_back(&w, &a, "s1", json!({ "success": true }));
    writes_to(&w, &a, 4242, "ok");
    turn_ends(&w, &a, "Done.");
    let p = peers(&w, &a);
    assert_eq!(p.len(), 2, "{p:?}");
    assert_eq!((p[0]["to"].as_str(), p[0]["sent"].as_str()), (Some("helper"), Some("answered")), "{p:?}");
    assert_eq!((p[1]["from"].as_str(), p[1]["text"].as_str()), (Some("helper"), Some("ok")), "{p:?}");
}

/// Claude Code's answer to a SendMessage whose recipient's process doesn't run.
fn unreachable(to: &str) -> Value {
    json!({ "success": false, "message": format!("No agent named '{to}' is reachable.\nUse ListAgents to see who you can message.") })
}

/// A hosted session put to rest (rest.rs) after a turn that said "Done.": its id, by the name `name` in Cue.
fn resting(w: &World, name: &str) -> String {
    let sid = running(w, "go");
    turn_ends(w, &sid, "Done.");
    w.hub().rename(&sid, name).unwrap();
    w.settle();
    w.advance(31 * 60_000);
    w.tick(true);
    assert_eq!(w.hosted.closed(), vec![sid.clone()], "put to rest");
    assert!(w.hub().session_origin(&sid).unwrap().agent_pid.is_none());
    sid
}

#[test]
fn a_message_to_a_session_resting_in_cue_wakes_it_and_hands_it_over_from_the_sender_then_waits_for_its_answer() {
    let w = World::new();
    let b = resting(&w, "helper");
    let a = running(&w, "ask the helper");
    w.hub().rename(&a, "lead").unwrap();
    w.settle();
    let starts = w.hosted.launched().len();
    sends(&w, &a, "s1", "helper", "Can #452 wait about 20 min?");
    comes_back(&w, &a, "s1", unreachable("helper"));
    w.settle();
    // Started again on its conversation, and handed the message the way Claude Code hands one over.
    let l = w.hosted.launched();
    assert_eq!(l.len(), starts + 1, "woken");
    assert_eq!(l.last().map(|l| l.start.clone()), Some(crate::hosted::Start::Resume(b.clone())));
    let words = "Another Claude session sent a message:\n<cross-session-message from-name=\"lead\">\nCan #452 wait about 20 min?\n</cross-session-message>";
    assert_eq!(w.hosted.sent().last(), Some(&(b.clone(), words.to_string())), "from the name its Claude goes by");
    let p = peers(&w, &a);
    assert_eq!((p[0]["to_sid"].as_str(), p[0]["sent"].as_str(), p[0].get("why")), (Some(b.as_str()), Some("waiting"), None), "{p:?}");
    // In its chat: from the session that sent it, once, never as yours, and no prompt of yours.
    w.hosted_says(&b, HostedEvent::Taken { text: words.into() });
    Transcript::at(&log(&w, &b)).prompt(words);
    w.settle();
    let pid_b = w.hub().session_origin(&b).unwrap().agent_pid.unwrap();
    turn_ends(&w, &b, "It can wait.");
    let thread = w.snapshot().session(&b)["thread"].clone();
    let got: Vec<&Value> = thread.as_array().unwrap().iter().filter(|e| e["text"].as_str().is_some_and(|t| t.contains("#452"))).collect();
    assert_eq!(got.len(), 1, "once: {thread}");
    assert_eq!((got[0]["role"].as_str(), got[0]["from"].as_str(), got[0]["from_sid"].as_str(), got[0]["text"].as_str()), (Some("peer"), Some("lead"), Some(a.as_str()), Some("Can #452 wait about 20 min?")), "{thread}");
    assert!(!w.snapshot().session(&b)["prompt"].as_str().unwrap_or("").contains("cross-session-message"), "not the prompt of a turn of yours");
    // Its answer comes back: answered.
    writes_to(&w, &a, pid_b, "It can wait.");
    turn_ends(&w, &a, "The helper says it can wait.");
    let p = peers(&w, &a);
    assert_eq!(p[0]["sent"], "answered", "{p:?}");
}

#[test]
fn a_resting_session_that_wont_start_again_leaves_the_message_failed_saying_why() {
    let w = World::new();
    let _b = resting(&w, "helper");
    let a = running(&w, "ask the helper");
    let sent = w.hosted.sent().len();
    w.hosted.refuse("claude isn't there");
    sends(&w, &a, "s1", "helper", "Are you there?");
    comes_back(&w, &a, "s1", unreachable("helper"));
    w.settle();
    assert_eq!(w.hosted.sent().len(), sent, "nothing handed over");
    let p = peers(&w, &a);
    assert_eq!(p[0]["sent"], "failed", "{p:?}");
    assert!(p[0]["why"].as_str().unwrap().starts_with("It was resting and Cue couldn't start it again: "), "{p:?}");
}

#[test]
fn a_resting_session_woken_for_a_message_that_takes_nothing_is_closed_again_and_the_message_says_it_didnt_go() {
    let w = World::new();
    let b = resting(&w, "helper");
    let a = running(&w, "ask the helper");
    sends(&w, &a, "s1", "helper", "Are you there?");
    comes_back(&w, &a, "s1", unreachable("helper"));
    w.settle();
    assert!(w.hub().session_origin(&b).unwrap().agent_pid.is_some(), "woken");
    assert_eq!(peers(&w, &a)[0]["sent"], "waiting");
    // Not yet: a woken session has as long to take it as any wake.
    w.advance(crate::hub::hosted::WAKE_LIMIT_MS - 1000);
    assert_eq!(peers(&w, &a)[0]["sent"], "waiting");
    w.advance(2000);
    assert_eq!(w.hosted.closed(), vec![b.clone(), b.clone()], "its process closed again");
    assert!(w.hub().session_origin(&b).unwrap().agent_pid.is_none());
    let p = peers(&w, &a);
    assert_eq!((p[0]["sent"].as_str(), p[0]["why"].as_str()), (Some("failed"), Some("It was resting: Cue started it again, but it took nothing in 50s.")), "{p:?}");
    assert!(peers(&w, &b).iter().all(|e| e["text"] != "Are you there?"), "it never got it: {:?}", peers(&w, &b));
}

#[test]
fn a_resting_session_woken_for_a_message_that_exits_before_taking_it_leaves_the_message_failed() {
    let w = World::new();
    let b = resting(&w, "helper");
    let a = running(&w, "ask the helper");
    sends(&w, &a, "s1", "helper", "Are you there?");
    comes_back(&w, &a, "s1", unreachable("helper"));
    w.settle();
    assert_eq!(peers(&w, &a)[0]["sent"], "waiting");
    w.hosted.exits(&b);
    w.hosted_says(&b, HostedEvent::Exited { code: Some(1), during_turn: false, last_words: String::new() });
    w.settle();
    let p = peers(&w, &a);
    assert_eq!((p[0]["sent"].as_str(), p[0]["why"].as_str()), (Some("failed"), Some("It was resting: Cue started it again, but Claude Code exited (code 1) before taking it.")), "{p:?}");
    assert!(peers(&w, &b).iter().all(|e| e["text"] != "Are you there?"), "it never got it: {:?}", peers(&w, &b));
    // Its limit passing later changes nothing more.
    w.advance(crate::hub::hosted::WAKE_LIMIT_MS + 1000);
    assert_eq!(w.hosted.closed(), vec![b.clone()], "only the rest that came before");
}

#[test]
fn a_message_of_yours_sent_to_a_session_woken_for_another_ones_that_takes_nothing_says_it_didnt_wake() {
    let w = World::new();
    let b = resting(&w, "helper");
    let a = running(&w, "ask the helper");
    sends(&w, &a, "s1", "helper", "Are you there?");
    comes_back(&w, &a, "s1", unreachable("helper"));
    w.settle();
    w.send_to(&b, "and the docs?");
    w.advance(crate::hub::hosted::WAKE_LIMIT_MS + 1000);
    assert_eq!(w.hosted.closed(), vec![b.clone(), b.clone()], "closed again");
    let last = w.snapshot().last_yours(&b);
    assert_eq!((last["text"].as_str(), last["unsent"].as_bool(), last["no_wake"].as_bool()), (Some("and the docs?"), Some(true), Some(true)), "not left waiting on a process that's gone: {last}");
    assert_eq!(peers(&w, &a)[0]["sent"], "failed");
}

#[test]
fn two_sessions_messages_to_one_resting_session_both_say_they_didnt_go_when_it_exits_or_stalls_before_taking_them() {
    for exits in [true, false] {
        let w = World::new();
        let b = resting(&w, "helper");
        let a = running(&w, "ask the helper");
        let c = running(&w, "ask the helper too");
        let (starts, before) = (w.hosted.launched().len(), w.hosted.sent().iter().filter(|(s, _)| *s == b).count());
        sends(&w, &a, "s1", "helper", "Are you there?");
        sends(&w, &c, "s2", "helper", "And for me?");
        comes_back(&w, &a, "s1", unreachable("helper"));
        comes_back(&w, &c, "s2", unreachable("helper"));
        w.settle();
        let to_b: Vec<String> = w.hosted.sent().into_iter().filter(|(s, _)| *s == b).map(|(_, t)| t).skip(before).collect();
        assert_eq!(to_b.len(), 2, "both handed over: {to_b:?}");
        assert_eq!(w.hosted.launched().len(), starts + 1, "one wake");
        assert_eq!((peers(&w, &a)[0]["sent"].as_str(), peers(&w, &c)[0]["sent"].as_str()), (Some("waiting"), Some("waiting")));
        if exits {
            w.hosted.exits(&b);
            w.hosted_says(&b, HostedEvent::Exited { code: Some(1), during_turn: false, last_words: String::new() });
            w.settle();
        } else {
            w.advance(crate::hub::hosted::WAKE_LIMIT_MS + 1000);
        }
        for (sid, text) in [(&a, "Are you there?"), (&c, "And for me?")] {
            let p = peers(&w, sid);
            assert_eq!(p[0]["sent"], "failed", "exits {exits}: {p:?}");
            assert!(p[0]["why"].as_str().unwrap().starts_with("It was resting: Cue started it again, but "), "{p:?}");
            assert!(peers(&w, &b).iter().all(|e| e["text"] != text), "exits {exits}: it never got {text}: {:?}", peers(&w, &b));
        }
    }
}

#[test]
fn a_second_message_sent_while_the_session_is_still_waking_joins_that_wake_and_has_its_own_time_to_be_taken() {
    let w = World::new();
    let b = resting(&w, "helper");
    let a = running(&w, "ask the helper");
    let c = running(&w, "ask the helper too");
    let starts = w.hosted.launched().len();
    sends(&w, &a, "s1", "helper", "Are you there?");
    comes_back(&w, &a, "s1", unreachable("helper"));
    w.settle();
    assert!(w.hub().session_origin(&b).unwrap().agent_pid.is_some(), "woken");
    // Its process runs, but it hasn't taken the first yet: a message now still can't reach it, and joins the wake.
    w.advance(30_000);
    sends(&w, &c, "s2", "helper", "And for me?");
    comes_back(&w, &c, "s2", unreachable("helper"));
    w.settle();
    assert_eq!(w.hosted.launched().len(), starts + 1, "one wake");
    assert_eq!(peers(&w, &c)[0]["sent"], "waiting", "{:?}", peers(&w, &c));
    assert!(w.hosted.sent().iter().any(|(s, t)| *s == b && t.contains("And for me?")), "handed over");
    // The first's time is up; the second, handed over 30s later, still has its own.
    w.advance(crate::hub::hosted::WAKE_LIMIT_MS - 30_000 + 1000);
    assert_eq!(peers(&w, &a)[0]["sent"], "failed", "{:?}", peers(&w, &a));
    assert_eq!(peers(&w, &c)[0]["sent"], "waiting", "{:?}", peers(&w, &c));
    assert!(w.hub().session_origin(&b).unwrap().agent_pid.is_some(), "kept for the second");
    w.advance(30_000);
    let p = peers(&w, &c);
    assert_eq!((p[0]["sent"].as_str(), p[0]["why"].as_str()), (Some("failed"), Some("It was resting: Cue started it again, but it took nothing in 50s.")), "{p:?}");
    assert!(w.hub().session_origin(&b).unwrap().agent_pid.is_none(), "closed again");
    assert!(peers(&w, &b).iter().all(|e| e["text"] != "Are you there?" && e["text"] != "And for me?"), "{:?}", peers(&w, &b));
}

#[test]
fn one_hand_over_that_fails_leaves_the_other_messages_waiting_on_the_same_wake_settled_as_theirs() {
    // The first one handed over goes, the second fails: the first still waits on the wake, and settles with it.
    let w = World::new();
    let b = resting(&w, "helper");
    let a = running(&w, "ask the helper");
    let c = running(&w, "ask the helper too");
    sends(&w, &a, "s1", "helper", "Are you there?");
    sends(&w, &c, "s2", "helper", "And for me?");
    w.hosted.refuse_next_send("And for me?", "its pipe is closed");
    comes_back(&w, &a, "s1", unreachable("helper"));
    comes_back(&w, &c, "s2", unreachable("helper"));
    w.settle();
    assert_eq!(peers(&w, &c)[0]["why"], "It was resting and Cue couldn't hand it over: its pipe is closed");
    assert_eq!(peers(&w, &a)[0]["sent"], "waiting");
    w.advance(crate::hub::hosted::WAKE_LIMIT_MS + 1000);
    let p = peers(&w, &a);
    assert_eq!((p[0]["sent"].as_str(), p[0]["why"].as_str()), (Some("failed"), Some("It was resting: Cue started it again, but it took nothing in 50s.")), "{p:?}");
    assert_eq!(w.hosted.closed(), vec![b.clone(), b.clone()], "closed when the wake it waited on stalled");
    // One World at a time: the next takes the test lock this one holds.
    drop(w);

    // The only one waiting on the wake fails: nothing waits on it now, and the session isn't held awake for it.
    let w = World::new();
    let b = resting(&w, "helper");
    let a = running(&w, "ask the helper");
    w.hosted.refuse_next_send("Are you there?", "its pipe is closed");
    sends(&w, &a, "s1", "helper", "Are you there?");
    comes_back(&w, &a, "s1", unreachable("helper"));
    w.settle();
    assert_eq!(peers(&w, &a)[0]["why"], "It was resting and Cue couldn't hand it over: its pipe is closed");
    w.advance(31 * 60_000);
    w.tick(true);
    assert_eq!(w.hosted.closed(), vec![b.clone(), b.clone()], "put to rest again once idle");
}

#[test]
fn a_woken_session_that_takes_the_message_in_time_isnt_closed() {
    let w = World::new();
    let b = resting(&w, "helper");
    let a = running(&w, "ask the helper");
    sends(&w, &a, "s1", "helper", "Are you there?");
    comes_back(&w, &a, "s1", unreachable("helper"));
    w.settle();
    let words = w.hosted.sent().last().unwrap().1.clone();
    w.hosted_says(&b, HostedEvent::Taken { text: words });
    w.advance(crate::hub::hosted::WAKE_LIMIT_MS + 1000);
    assert_eq!(w.hosted.closed(), vec![b.clone()], "only the rest that came before");
    assert_eq!(peers(&w, &a)[0]["sent"], "waiting");
    assert_eq!(peers(&w, &b).iter().filter(|e| e["text"] == "Are you there?").count(), 1);
}

#[test]
fn a_message_to_a_resting_session_that_failed_for_another_reason_stays_failed_and_wakes_nothing() {
    let w = World::new();
    let b = resting(&w, "helper");
    let a = running(&w, "ask the helper");
    let (starts, sent) = (w.hosted.launched().len(), w.hosted.sent().len());
    sends(&w, &a, "s1", "helper", "Are you there?");
    comes_back(&w, &a, "s1", json!({ "success": false, "message": "Permission to use SendMessage was denied." }));
    w.settle();
    assert_eq!((w.hosted.launched().len(), w.hosted.sent().len()), (starts, sent), "not woken");
    let p = peers(&w, &a);
    assert_eq!((p[0]["to_sid"].as_str(), p[0]["sent"].as_str(), p[0]["why"].as_str()), (Some(b.as_str()), Some("failed"), Some("Permission to use SendMessage was denied.")), "{p:?}");
}

#[test]
fn a_message_to_a_name_two_sessions_go_by_wakes_neither() {
    let w = World::new();
    let _b = resting(&w, "helper");
    w.session("c").in_project("other").prompt("go").stop("Done.");
    w.hub().rename("c", "helper").unwrap();
    w.settle();
    let a = running(&w, "ask the helper");
    let (starts, sent) = (w.hosted.launched().len(), w.hosted.sent().len());
    sends(&w, &a, "s1", "helper", "Are you there?");
    comes_back(&w, &a, "s1", unreachable("helper"));
    w.settle();
    assert_eq!((w.hosted.launched().len(), w.hosted.sent().len()), (starts, sent), "which one was meant can't be told: neither woken");
    assert_eq!(peers(&w, &a)[0]["sent"], "failed");
}

#[test]
fn a_message_that_cant_reach_a_session_in_a_terminal_on_another_machine_or_codex_stays_failed() {
    let w = World::new();
    w.session("t").in_project("term").prompt("go").stop("Done.");
    w.session("m").hosted().on_machine("box").in_project("far").prompt("go").stop("Done.");
    w.session("c").codex().hosted().in_project("cdx").prompt("go").stop("Done.");
    for (sid, name) in [("t", "term"), ("m", "far"), ("c", "cdx")] {
        w.hub().rename(sid, name).unwrap();
    }
    w.settle();
    let a = running(&w, "ask around");
    let (starts, sent) = (w.hosted.launched().len(), w.hosted.sent().len());
    for (i, to) in ["term", "far", "cdx", "nobody"].iter().enumerate() {
        let id = format!("s{i}");
        sends(&w, &a, &id, to, "Are you there?");
        comes_back(&w, &a, &id, unreachable(to));
    }
    w.settle();
    assert_eq!((w.hosted.launched().len(), w.hosted.sent().len()), (starts, sent), "none woken or handed anything");
    let states: Vec<String> = peers(&w, &a).iter().map(|e| format!("{} {}", e["to"].as_str().unwrap(), e["sent"].as_str().unwrap())).collect();
    assert_eq!(states, ["term failed", "far failed", "cdx failed", "nobody failed"]);
    let to_sids: Vec<String> = peers(&w, &a).iter().map(|e| e["to_sid"].as_str().unwrap_or("").to_string()).collect();
    assert_eq!(to_sids, ["t", "m", "c", ""], "each known by its name, and still not woken");
}
