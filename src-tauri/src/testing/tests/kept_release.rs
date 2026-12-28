//! A kept message always goes (#2039): on the tick once its session isn't busy, whatever event was missed; before
//! anything you send after it; after its session is parked and brought back, or Cue restarts. And a turn whose end
//! never reached Cue is noticed, so the session stops counting as busy, never one still at work.

use super::hosted::{running, turn_ends};
use crate::hosted::HostedEvent;
use crate::sessions::Kind;
use crate::testing::{Takes, Transcript, World};
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

const NOTE: &str = "Note from the Desk lead: use 8px, not 6.";
const FIRST: &str = "first: keep the old API";
const SECOND: &str = "second: and run the tests";

fn held(w: &World, sid: &str) -> String {
    w.snapshot().session(sid)["held"]["text"].as_str().unwrap_or_default().to_string()
}

/// `n` seconds of the watcher's ticks, as they run in the app.
fn ticks(w: &World, n: u64) {
    for i in 0..n {
        w.advance(1000);
        w.tick(i % 10 == 9);
    }
}

/// Its Stop hook handled, and none of its follow-up work (the kept message's release) run yet.
fn stop_unsettled(w: &World, sid: &str, reply: &str) {
    let mut msg = serde_json::to_value(w.hub().session_origin(sid).unwrap()).unwrap();
    msg["type"] = json!("event");
    msg["event"] = json!("stopped");
    msg["message"] = json!(reply);
    let _ = w.client().drive(msg);
}

fn typed(w: &World, sid: &str, words: &str) -> usize {
    w.terminal.typed(sid).iter().filter(|t| t.contains(words)).count()
}

fn handed(w: &World, sid: &str, words: &str) -> usize {
    w.hosted.sent().iter().filter(|(s, t)| s == sid && t.contains(words)).count()
}

fn log_of(w: &World, sid: &str) -> Transcript {
    Transcript::at(w.hub().session_origin(sid).unwrap().transcript_path)
}

#[test]
fn one_kept_while_the_session_asks_you_something_goes_once_you_answer() {
    let w = World::new();
    let a = w.session("a");
    a.prompt("go");
    w.hub().tell("a", NOTE, Kind::Note).unwrap();
    w.settle();
    // A background agent of it asks; its own turn ends with the question open.
    let ask = a.ask_question("Top or bottom?", &["Top", "Bottom"]);
    a.stop("Done.");
    ticks(&w, 5);
    assert_eq!((held(&w, "a").as_str(), typed(&w, "a", NOTE)), (NOTE, 0), "never typed into the question");
    w.answer(&ask.id, json!({"behavior": "allow", "answers": {"Top or bottom?": "Top"}}));
    ticks(&w, 30);
    assert_eq!(typed(&w, "a", NOTE), 1, "it goes, once, with no further turn: {}", w.snapshot().session("a"));
}

#[test]
fn one_whose_release_gave_up_behind_a_stuck_send_goes_once_that_is_over() {
    let w = World::new();
    let a = w.session("a");
    a.prompt("go");
    w.hub().tell("a", NOTE, Kind::Note).unwrap();
    w.settle();
    let release = Arc::new(AtomicBool::new(false));
    let hangs = release.clone();
    w.terminal.pane("a", move |p| p.takes = Takes::Hangs(hangs));
    let send = w.client().spawn(|c| c.send_to("a", "stop, do this instead", true));
    w.terminal.wait_hung();
    a.stop("Stopped.");
    assert_eq!(typed(&w, "a", NOTE), 0, "its release gave up behind the stuck typing");
    w.terminal.pane("a", |p| p.takes = Takes::Nothing);
    release.store(true, Ordering::SeqCst);
    send.join().unwrap();
    w.settle();
    ticks(&w, 30);
    assert_eq!(typed(&w, "a", NOTE), 1, "the tick sends it: {}", w.snapshot().session("a"));
}

#[test]
fn what_you_send_as_the_turn_ends_goes_after_the_kept_one() {
    let w = World::new().keeps_till_turn_end();
    let a = w.session("a");
    a.prompt("refactor the router");
    w.send_to("a", FIRST);
    stop_unsettled(&w, "a", "Router done.");
    // (Read off the hub: a snapshot runs the follow-up work.)
    let s = w.hub().session_record("a").unwrap();
    assert!(w.terminal.typed("a").is_empty() && s.state == "waiting" && s.held.is_some(), "the turn is over, the kept one not gone yet");
    let r = w.client().send_to("a", SECOND, false);
    w.settle();
    assert_eq!(w.terminal.typed("a").first().map(String::as_str), Some(FIRST), "the kept one is read first ({r})");
    // The second waits for the turn the first started, as your setting says, and goes when that ends.
    a.stop("API kept.");
    w.settle();
    assert_eq!(w.terminal.typed("a"), [FIRST, SECOND], "both, once each, in order");
}

#[test]
fn what_you_send_a_hosted_session_as_its_turn_ends_goes_after_the_kept_one() {
    let w = World::new().keeps_till_turn_end();
    let sid = running(&w, "go");
    w.send_to(&sid, FIRST);
    assert_eq!(held(&w, &sid), FIRST);
    // The release still waits to run as you send the next.
    w.hub().on_hosted(&w.hub().session_origin(&sid).unwrap(), 0.0, crate::hosted::HostedEvent::TurnEnded { text: "Done.".into(), failed: false, cost_usd: 0.0, unprompted: false });
    assert_eq!(handed(&w, &sid, FIRST), 0, "not gone yet");
    w.client().send_to(&sid, SECOND, false);
    w.settle();
    let sent: Vec<String> = w.hosted.sent().into_iter().filter(|(s, t)| *s == sid && t != "go").map(|(_, t)| t).collect();
    assert_eq!(sent, [FIRST, SECOND], "in the order you wrote them, once each");
}

#[test]
fn one_kept_goes_after_cue_restarts_with_its_session_at_its_prompt() {
    let mut w = World::new().keeps_till_turn_end();
    w.session("a").prompt("go");
    w.send_to("a", FIRST);
    stop_unsettled(&w, "a", "Done.");
    w.relaunch_cut();
    assert_eq!(held(&w, "a"), FIRST, "kept across the restart");
    ticks(&w, 10);
    assert_eq!(typed(&w, "a", FIRST), 1, "{}", w.snapshot().session("a"));
}

#[test]
fn one_kept_for_a_session_parked_and_brought_back_still_goes() {
    let w = World::new().keeps_till_turn_end();
    w.session("a").prompt("go");
    w.send_to("a", FIRST);
    let mut s = w.hub().session_record("a").unwrap();
    s.state = "waiting".into();
    let origin = s.origin.clone();
    w.hub().add_parked(s);
    w.hub().unparked(w.hub().parked("a").unwrap(), origin, "");
    assert_eq!(held(&w, "a"), FIRST, "still kept as it comes back");
    ticks(&w, 10);
    assert_eq!((typed(&w, "a", FIRST), held(&w, "a").as_str()), (1, ""), "and it goes, once");
}

#[test]
fn one_that_cant_go_is_tried_again_less_and_less_often_and_never_lost() {
    let w = World::new().keeps_till_turn_end();
    let a = w.session("a");
    a.prompt("go");
    w.send_to("a", FIRST);
    w.terminal.pane("a", |p| p.takes = Takes::Refuses("its pane is gone".into()));
    a.stop("Done.");
    ticks(&w, 120);
    let kept = w.snapshot().session("a")["held"].clone();
    let tries = kept["delivery"].as_array().unwrap().len();
    assert!((3..=8).contains(&tries), "{tries} tries in two minutes: {kept}");
    assert_eq!((kept["text"].as_str(), kept["unsent"].as_bool()), (Some(FIRST), Some(true)));
    w.terminal.pane("a", |p| p.takes = Takes::Prompt);
    ticks(&w, 300);
    assert_eq!((typed(&w, "a", FIRST), held(&w, "a").as_str()), (1, ""), "it goes once it can, once");
}

/// A session Cue runs writes no `turn_duration` line (that's Claude Code in a terminal): its last reply says
/// `end_turn`, then the record of its Stop hooks.
fn hosted_reply_in_log(w: &World, sid: &str, hooks: bool) {
    let log = log_of(w, sid);
    log.final_reply("Done: header moved.");
    if hooks {
        log.entry(json!({"type": "system", "subtype": "stop_hook_summary", "preventedContinuation": false}));
    }
}

#[test]
fn a_hosted_turn_whose_end_never_came_is_noticed_and_what_was_kept_goes() {
    let w = World::new();
    let sid = running(&w, "move the header");
    w.advance(3000);
    w.hub().tell(&sid, NOTE, Kind::Note).unwrap();
    hosted_reply_in_log(&w, &sid, true);
    ticks(&w, 60);
    assert_eq!(w.snapshot().state(&sid), "working", "its end may still be on its way");
    ticks(&w, 60);
    assert_eq!(handed(&w, &sid, NOTE), 1, "{}", w.snapshot().session(&sid));
    assert!(w.snapshot().thread(&sid).iter().any(|(_, t)| t.contains("header moved")), "its reply is in its chat");
    assert!(w.hosted.closed().is_empty() && w.hosted.interrupted().is_empty(), "nothing was stopped");
}

#[test]
fn the_missed_end_coming_after_all_says_nothing_twice() {
    let w = World::new();
    let sid = running(&w, "move the header");
    w.advance(3000);
    hosted_reply_in_log(&w, &sid, true);
    ticks(&w, 120);
    assert_eq!(w.snapshot().state(&sid), "waiting");
    let card = w.snapshot().card(&sid)["id"].clone();
    turn_ends(&w, &sid, "Done: header moved.");
    let s = w.snapshot();
    assert_eq!(s.thread(&sid).iter().filter(|(_, t)| t.contains("header moved")).count(), 1, "{:?}", s.thread(&sid));
    assert_eq!(s.card(&sid)["id"], card, "the same card, no second word of it");
    // The next turn's end is its own, even in the same words.
    w.send_to(&sid, "again");
    w.turn_starts(&sid);
    turn_ends(&w, &sid, "Done: header moved.");
    assert_eq!(w.snapshot().state(&sid), "waiting");
}

/// A line of a finished turn that comes after its end (read again as the connection came back).
#[test]
fn a_late_line_of_a_finished_turn_doesnt_put_it_back_to_work() {
    let w = World::new();
    let sid = running(&w, "begin");
    turn_ends(&w, &sid, "Done.");
    w.hosted_says(&sid, HostedEvent::Said { text: "Done.".into(), agent: None });
    w.settle();
    assert_eq!(w.snapshot().state(&sid), "waiting", "nothing runs");
    // A background task that finished starts a turn of its own: that one is at work, at its first step.
    w.hosted_says(&sid, HostedEvent::TurnStarted);
    w.hosted_says(&sid, HostedEvent::Said { text: "The tests passed.".into(), agent: None });
    w.settle();
    assert_eq!(w.snapshot().state(&sid), "working");
}

/// The turn Cue ended by its log, then all of it at once: its last lines and its end.
#[test]
fn a_missed_end_that_comes_with_its_last_lines_says_nothing_twice() {
    let w = World::new();
    let sid = running(&w, "move the header");
    w.advance(3000);
    hosted_reply_in_log(&w, &sid, true);
    ticks(&w, 120);
    assert_eq!(w.snapshot().state(&sid), "waiting");
    w.hosted_says(&sid, HostedEvent::ToolResult { id: "t1".into(), output: json!("ok"), failed: false, agent: None });
    w.hosted_says(&sid, HostedEvent::Said { text: "Done: header moved.".into(), agent: None });
    turn_ends(&w, &sid, "Done: header moved.");
    let s = w.snapshot();
    assert_eq!(s.state(&sid), "waiting");
    assert_eq!(s.thread(&sid).iter().filter(|(_, t)| t.contains("header moved")).count(), 1, "{:?}", s.thread(&sid));
}

/// Its Stop hook ran for minutes (tests, say), then sent it back to work: it's at work again, and its new reply is said.
#[test]
fn a_turn_ended_by_its_log_that_goes_on_after_all_is_at_work_again() {
    let w = World::new();
    let sid = running(&w, "move the header");
    w.advance(3000);
    hosted_reply_in_log(&w, &sid, false);
    ticks(&w, 120);
    assert_eq!(w.snapshot().state(&sid), "waiting");
    w.hosted_says(&sid, HostedEvent::ToolCall { id: "t2".into(), name: "Bash".into(), input: json!({"command": "cargo test"}), agent: None });
    w.settle();
    assert_eq!(w.snapshot().state(&sid), "working");
    turn_ends(&w, &sid, "Fixed the test too.");
    let s = w.snapshot();
    assert_eq!(s.state(&sid), "waiting");
    assert!(s.thread(&sid).iter().any(|(_, t)| t.contains("Fixed the test too")), "{:?}", s.thread(&sid));
}

#[test]
fn what_you_send_with_resume_goes_after_the_one_still_kept() {
    let w = World::new().keeps_till_turn_end();
    let sid = running(&w, "go");
    w.send_to(&sid, FIRST);
    let mut s = w.hub().session_record(&sid).unwrap();
    s.state = "waiting".into();
    w.hosted.exits(&sid);
    w.hub().add_parked(s);
    crate::ipc::resume_parked_session(w.hub(), &sid, SECOND).unwrap();
    w.settle();
    let sent: Vec<String> = w.hosted.sent().into_iter().filter(|(s, t)| *s == sid && t != "go").map(|(_, t)| t).collect();
    assert_eq!(sent, [FIRST, SECOND]);
}

#[test]
fn with_no_stop_hooks_to_go_by_the_missed_end_is_noticed_too() {
    let w = World::new();
    let sid = running(&w, "move the header");
    w.advance(3000);
    hosted_reply_in_log(&w, &sid, false);
    ticks(&w, 60);
    assert_eq!(w.snapshot().state(&sid), "working", "its Stop hooks may still be running");
    ticks(&w, 60);
    assert_eq!(w.snapshot().state(&sid), "waiting");
}

#[test]
fn a_session_still_at_work_is_never_taken_for_done() {
    for what in ["a long command", "sent back by a Stop hook", "thinking on your next message", "a message it is about to read"] {
        let w = World::new();
        let sid = running(&w, "go");
        w.advance(3000);
        let log = log_of(&w, &sid);
        match what {
            "a long command" => {
                log.assistant("Running the tests.").tool_use("t1", "Bash", json!({"command": "cargo test"}));
            }
            "sent back by a Stop hook" => {
                hosted_reply_in_log(&w, &sid, true);
                log.entry(json!({"type": "user", "isMeta": true, "message": {"content": "Stop hook feedback:\nrun the tests"}}));
            }
            "thinking on your next message" => {
                hosted_reply_in_log(&w, &sid, true);
                log.prompt("and the footer?");
            }
            _ => {
                hosted_reply_in_log(&w, &sid, true);
                log.entry(json!({"type": "queue-operation", "operation": "enqueue", "content": "and the footer?"}));
            }
        }
        ticks(&w, 200);
        assert_eq!(w.snapshot().state(&sid), "working", "{what}");
    }
}

/// The turn before is over in its log, and this one has written nothing yet (a slow start): that end isn't this turn's.
#[test]
fn the_end_of_the_turn_before_is_never_taken_for_this_ones() {
    let w = World::new();
    let sid = running(&w, "go");
    hosted_reply_in_log(&w, &sid, true);
    turn_ends(&w, &sid, "Done: header moved.");
    w.advance(5000);
    w.send_to(&sid, "next");
    w.turn_starts(&sid);
    assert_eq!(w.snapshot().state(&sid), "working");
    ticks(&w, 200);
    assert_eq!(w.snapshot().state(&sid), "working");
}
