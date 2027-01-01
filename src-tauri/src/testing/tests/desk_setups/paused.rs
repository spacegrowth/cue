//! Pausing and resuming the whole Desk in the middle of a day (#2175): each session is told what matches the Desk as
//! it is at that moment, once. Each test is the steps of one fault the long run found, in order.

use super::rig::{Day, Setup};
use crate::desk::hub::away::pause::PAUSE_WORDS;
use crate::hosted::{Ask, AskKind, HostedEvent};
use serde_json::json;

/// `id`'s holder asks leave to run `command` and waits on it: its card.
fn permits(d: &Day, id: &str, command: &str) -> String {
    let h = d.holder(id);
    d.takes(&h);
    d.w.hosted_says(&h, HostedEvent::Ask(Ask {
        request_id: "p1".into(), kind: AskKind::Permission, tool_name: "Bash".into(), input: json!({ "command": command }),
        suggestions: json!([]), agent_id: String::new(), tool_use_id: "t1".into(), server: String::new(), message: String::new(), form: serde_json::Value::Null,
    }));
    d.w.settle();
    d.w.snapshot().cards_of(&h).iter().find(|c| c["kind"] != "done").and_then(|c| c["id"].as_str()).expect("its card is open").to_string()
}

fn pause(d: &Day, on: bool) {
    assert!(d.w.hub().desk_pause_set(&d.project, on, ("You", ""), "").unwrap(), "{}: the Desk was already so", d.s.name);
    d.w.settle();
}

/// What `sid` was sent from its `from`th message on.
fn since(d: &Day, sid: &str, from: usize) -> Vec<String> {
    d.sent(sid).split_off(from.min(d.sent(sid).len()))
}

/// File, permit, talk, allow, pause, resume, done: the session that waited on a permission is never told the Desk
/// is paused once it's going again.
#[test]
fn a_session_is_never_told_to_stop_after_the_desk_is_going_again() {
    let d = Day::start(Setup::alone("Paused around a permission"));
    let id = d.files("Header jumps", None);
    let h = d.holder(&id);
    let card = permits(&d, &id, "npm run build");
    d.look("it asks leave");
    d.w.hub().send_to_session(&h, "Use the top bar", &[], false).unwrap();
    d.w.settle();
    d.w.answer(&card, json!({ "behavior": "allow" }));
    d.w.settle();
    d.look("you allowed it");
    pause(&d, true);
    d.look("the Desk paused");
    let at_resume = d.sent(&h).len();
    pause(&d, false);
    d.look("the Desk resumed");
    d.writes(&id, "page.txt", "top, fixed\nmiddle\nend\n");
    d.done(&id);
    super::day::lands(&d, &id, "Header jumps");
    d.look("landed");
    let after = since(&d, &h, at_resume);
    assert!(!after.iter().any(|t| t.contains(PAUSE_WORDS)), "{}: told to stop once the Desk is going again: {after:?}", d.s.name);
    assert!(after.iter().filter(|t| t.contains("The Desk is resumed")).count() <= 1, "{}: told to carry on once at most: {after:?}", d.s.name);
    assert_eq!(d.sent(&h).iter().filter(|t| t.contains("Use the top bar")).count(), 1, "{}: your words went once", d.s.name);
}

/// File, ask, pause, answer, wait 3: your answer on a paused Desk takes the question away at once, the item says
/// it waits for the Desk, and the answer reaches its session once, when the Desk resumes.
#[test]
fn a_question_answered_on_a_paused_desk_goes_away_at_once() {
    let d = Day::start(Setup::alone("Answered while paused"));
    let id = d.files("Header jumps", None);
    let h = d.holder(&id);
    let q = "Should the header stay on small screens too?";
    d.holder_says(&id, &format!("I found it.\n\n{q}"));
    d.is(&id, "needs_you", "its question waits on you");
    pause(&d, true);
    d.look("the Desk paused");
    d.act(&id, "note", "Yes, on small screens too");
    d.ticks(3);
    let it = d.it(&id);
    assert_eq!((it["state"].as_str(), it["paused"][1].as_str()), (Some("paused"), Some("the Desk is paused")), "{}: answered, it waits for the Desk: {it}", d.s.name);
    assert!(!it["latest"].as_str().unwrap_or("").contains(q) && it["asks"].is_null() && it["ask"].is_null(), "{}: the question is gone: {it}", d.s.name);
    assert!(!d.sent(&h).iter().any(|t| t.contains("Yes, on small screens too")), "{}: held till the Desk resumes", d.s.name);
    d.look("answered on a paused Desk");
    pause(&d, false);
    assert_eq!(d.sent(&h).iter().filter(|t| t.contains("Yes, on small screens too")).count(), 1, "{}: your answer went once", d.s.name);
    d.takes(&h);
    d.is(&id, "working", "at work once the Desk resumed");
    d.look("the Desk resumed");
}

/// Two items on another machine, one asks, the machine goes away, Cue restarts, you answer, the machine is back, the
/// Desk pauses, Resume twice, the Desk resumes: Resume on a paused Desk shows the item waits for the Desk, and its
/// session is told to pick up once, as the Desk resumes.
#[test]
fn resume_on_a_paused_desk_waits_for_it_and_goes_once() {
    let mut d = Day::start(super::machines::on_box("Resume while paused", super::rig::At::Sessions));
    let (header, footer) = (d.files("Header jumps", None), d.files("Footer is cut off", None));
    d.writes(&header, "header.txt", "fixed\n");
    d.holder_says(&footer, "Which colour should it be?");
    d.is(&footer, "needs_you", "its question waits on you");
    d.goes_away();
    d.minutes(3);
    // No whole-Desk look from here: a restart while the machine is away tells the lead one notice twice, a fault of
    // its own, not of pausing.
    d.restart();
    d.minutes(2);
    d.act(&footer, "note", "Blue");
    d.comes_back();
    d.minutes(6);
    let h = d.holder(&footer);
    eprintln!("BACK {} | {}", d.state(&footer), d.it(&footer)["latest"]);
    pause(&d, true);
    let before = d.sent(&h).len();
    for press in 1..=2 {
        let shown = d.act(&footer, "start_now", "");
        assert_eq!((shown["state"].as_str(), shown["paused"][1].as_str()), (Some("paused"), Some("the Desk is paused")), "{}: Resume {press} shows it waits for the Desk: {shown}", d.s.name);
    }
    assert_eq!(d.sent(&h).len(), before, "{}: nothing goes while the Desk is paused", d.s.name);
    pause(&d, false);
    let after = since(&d, &h, before);
    assert_eq!(after.iter().filter(|t| t.contains("Pick up where you left off")).count(), 1, "{}: told to pick up once: {after:?}", d.s.name);
    assert!(!after.iter().any(|t| t.contains("The Desk is resumed")), "{}: not told to carry on as well: {after:?}", d.s.name);
    assert_ne!(d.state(&header), "needs_you", "{}", d.s.name);
}

/// File, pause, the session stops, the item's own Resume twice and its Pause, resume the Desk: on a paused Desk the
/// item's Resume shows it waits for the Desk, its Pause says it's paused already, and its session is told to carry on
/// once, as the Desk resumes, never told to stop after that.
#[test]
fn an_items_own_pause_and_resume_on_a_paused_desk_go_once() {
    let d = Day::start(Setup::alone("An item's Resume while paused"));
    let id = d.files("Header jumps", None);
    let h = d.holder(&id);
    d.takes(&h);
    pause(&d, true);
    d.holder_says(&id, "Stopped at the header.");
    d.is(&id, "paused", "the Desk's Pause stopped it");
    d.look("the Desk paused");
    let before = d.sent(&h).len();
    for press in 1..=2 {
        let shown = d.act(&id, "resume", "");
        assert_eq!((shown["state"].as_str(), shown["paused"][1].as_str()), (Some("paused"), Some("the Desk is paused")), "{}: Resume {press} shows it waits for the Desk: {shown}", d.s.name);
    }
    let again = d.w.hub().desk_item_act(&id, "pause", "").unwrap_err();
    assert!(again.contains("paused already"), "{}: {again}", d.s.name);
    assert_eq!(d.sent(&h).len(), before, "{}: nothing goes while the Desk is paused", d.s.name);
    d.look("its Resume pressed twice");
    pause(&d, false);
    let after = since(&d, &h, before);
    assert_eq!(after.iter().filter(|t| t.contains("resumed")).count(), 1, "{}: told to carry on once: {after:?}", d.s.name);
    assert!(!after.iter().any(|t| t.contains(PAUSE_WORDS)), "{}: {after:?}", d.s.name);
    d.takes(&h);
    d.is(&id, "working", "at work once the Desk resumed");
    d.look("the Desk resumed");
}
