//! The agent parity table's chat rows (#1714, tests/parity/chat.mjs): each feature written once and run on a hosted
//! Claude, Pi and Codex, each started as + New starts it. What each agent says back is what its driver makes of its own
//! lines (hosted/pi.rs, hosted/codex.rs: their own tests check that part): Claude ends a turn you stopped as an error,
//! Pi and Codex as a turn that ended.

use super::hosted_agents::started_as;
use crate::hosted::HostedEvent;
use crate::testing::World;

/// It takes the message Cue handed it: its turn is under way.
fn takes(w: &World, sid: &str, text: &str) {
    w.hosted_says(sid, HostedEvent::Taken { text: text.into() });
    w.settle();
}

/// Its turn ends having said `reply`. Codex reports no cost.
fn ends(w: &World, agent: &str, sid: &str, reply: &str) {
    let cost_usd = if agent == "codex" { 0.0 } else { 0.01 };
    w.hosted_says(sid, HostedEvent::TurnEnded { text: reply.into(), failed: false, cost_usd, unprompted: false });
    w.settle();
}

/// The turn you (or Cue, to send something now) stopped ends, as `agent` ends one.
fn ends_stopped(w: &World, agent: &str, sid: &str) {
    let ev = if agent == "claude" {
        HostedEvent::TurnEnded { text: "[ede_diagnostic] result_type=user stop_reason=tool_use".into(), failed: true, cost_usd: 0.0, unprompted: false }
    } else {
        HostedEvent::TurnEnded { text: String::new(), failed: false, cost_usd: 0.0, unprompted: false }
    };
    w.hosted_says(sid, ev);
    w.settle();
}

/// A hosted `agent` session at work on "long job": its id.
fn working(w: &World, agent: &str) -> String {
    let sid = started_as(w, agent);
    w.send_to(&sid, "long job");
    takes(w, &sid, "long job");
    assert_eq!(w.snapshot().state(&sid), "working", "{agent}");
    sid
}

fn sent_since(w: &World, before: usize) -> Vec<String> {
    w.hosted.sent()[before..].iter().map(|(_, t)| t.clone()).collect()
}

fn send_and_reply(agent: &str) {
    let w = World::new();
    let sid = started_as(&w, agent);
    w.send_to(&sid, "add a test");
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), "add a test".to_string())), "{agent}: handed to it");
    takes(&w, &sid, "add a test");
    let s = w.snapshot();
    assert_eq!(s.state(&sid), "working", "{agent}");
    assert_eq!(s.thread(&sid).iter().filter(|(r, t)| r == "you" && t == "add a test").count(), 1, "{agent}: one bubble: {:?}", s.thread(&sid));
    ends(&w, agent, &sid, "Added it.");
    let s = w.snapshot();
    assert_eq!(s.state(&sid), "waiting", "{agent}");
    assert_eq!(s.card(&sid)["message"], "Added it.", "{agent}: its reply");
}

#[test]
fn send_and_reply_on_claude() {
    send_and_reply("claude");
}
#[test]
fn send_and_reply_on_pi() {
    send_and_reply("pi");
}
#[test]
fn send_and_reply_on_codex() {
    send_and_reply("codex");
}

fn several_as_one_turn(agent: &str) {
    let w = World::new().keeps_till_turn_end();
    let sid = working(&w, agent);
    let before = w.hosted.sent().len();
    w.send_to(&sid, "keep the old API");
    w.send_to(&sid, "and run the tests");
    assert_eq!(w.snapshot().session(&sid)["held"]["text"], "keep the old API\n\nand run the tests", "{agent}");
    assert_eq!(w.hosted.sent().len(), before, "{agent}: nothing into the running turn");
    ends(&w, agent, &sid, "Done.");
    assert_eq!(sent_since(&w, before), ["keep the old API\n\nand run the tests"], "{agent}: the two go as one message, one turn");
}

#[test]
fn several_as_one_turn_on_claude() {
    several_as_one_turn("claude");
}
#[test]
fn several_as_one_turn_on_pi() {
    several_as_one_turn("pi");
}
#[test]
fn several_as_one_turn_on_codex() {
    several_as_one_turn("codex");
}

/// ⌘↵ while it works: its turn is stopped, and the message goes the moment that turn ends, once.
fn send_now_while_it_works(agent: &str) {
    let w = World::new();
    let sid = working(&w, agent);
    let before = w.hosted.sent().len();
    let said = w.send_now(&sid, "stop and do this");
    assert!(said.to_string().contains("goes the moment that turn ends"), "{agent}: {said}");
    assert_eq!(w.hosted.interrupted(), [sid.clone()], "{agent}: its turn is stopped");
    assert_eq!(w.hosted.sent().len(), before, "{agent}: nothing into the turn being stopped");
    ends_stopped(&w, agent, &sid);
    assert_eq!(sent_since(&w, before), ["stop and do this"], "{agent}: it goes as the stopped turn ends");
    takes(&w, &sid, "stop and do this");
    let s = w.snapshot();
    assert_eq!(s.state(&sid), "working", "{agent}");
    assert!(s.session(&sid)["held"].is_null(), "{agent}");
    assert!(s.cards_of(&sid).is_empty(), "{agent}: Cue's own stop is no card: {:?}", s.cards_of(&sid));
}

#[test]
fn send_now_while_it_works_on_claude() {
    send_now_while_it_works("claude");
}
#[test]
fn send_now_while_it_works_on_pi() {
    send_now_while_it_works("pi");
}
#[test]
fn send_now_while_it_works_on_codex() {
    send_now_while_it_works("codex");
}

/// #1868: sent mid-turn it's handed over at once, queued: the agent reads it at its next step, not after the turn's
/// every step. It goes once, and its turn's end sends nothing more.
fn mid_turn_goes_in_at_its_next_step(agent: &str) {
    let w = World::new();
    let sid = working(&w, agent);
    let before = w.hosted.sent().len();
    w.send_to(&sid, "also check the docs");
    assert_eq!(sent_since(&w, before), ["also check the docs"], "{agent}: handed over mid-turn");
    let s = w.snapshot();
    assert!(s.session(&sid)["held"].is_null(), "{agent}: not kept in Cue: {}", s.session(&sid));
    assert_eq!(s.session(&sid)["queued"]["text"], "also check the docs", "{agent}: queued, read at its next step");
    takes(&w, &sid, "also check the docs");
    ends(&w, agent, &sid, "Done, docs too.");
    assert_eq!(sent_since(&w, before), ["also check the docs"], "{agent}: once");
}

#[test]
fn mid_turn_goes_in_at_its_next_step_on_claude() {
    mid_turn_goes_in_at_its_next_step("claude");
}
#[test]
fn mid_turn_goes_in_at_its_next_step_on_pi() {
    mid_turn_goes_in_at_its_next_step("pi");
}
#[test]
fn mid_turn_goes_in_at_its_next_step_on_codex() {
    mid_turn_goes_in_at_its_next_step("codex");
}

/// Sent mid-turn with Settings → Chat set to keep it till the turn ends: kept in Cue, taken back to the box (Esc, Edit),
/// changed, and sent again it goes once, as changed.
fn kept_edited_taken_back(agent: &str) {
    let w = World::new().keeps_till_turn_end();
    let sid = working(&w, agent);
    let before = w.hosted.sent().len();
    w.send_to(&sid, "never mind");
    assert_eq!(w.snapshot().session(&sid)["held"]["text"], "never mind", "{agent}: kept, in view");
    assert_eq!(w.hub().unhold(&sid).map(|e| e.text).as_deref(), Some("never mind"), "{agent}: taken back");
    assert!(w.snapshot().session(&sid)["held"].is_null(), "{agent}");
    w.send_to(&sid, "only the docs");
    ends(&w, agent, &sid, "Done.");
    assert_eq!(sent_since(&w, before), ["only the docs"], "{agent}: what was taken back never went; the changed one did");
}

#[test]
fn kept_edited_taken_back_on_claude() {
    kept_edited_taken_back("claude");
}
#[test]
fn kept_edited_taken_back_on_pi() {
    kept_edited_taken_back("pi");
}
#[test]
fn kept_edited_taken_back_on_codex() {
    kept_edited_taken_back("codex");
}

fn stop(agent: &str) {
    let w = World::new();
    let sid = working(&w, agent);
    w.ask(serde_json::json!({ "type": "interrupt", "session_id": sid }));
    assert_eq!(w.hosted.interrupted(), [sid.clone()], "{agent}");
    assert!(w.terminal.keys(&sid).is_empty(), "{agent}: no key pressed");
    ends_stopped(&w, agent, &sid);
    let s = w.snapshot();
    assert_eq!(s.state(&sid), "stopped", "{agent}");
    assert!(s.cards_of(&sid).is_empty(), "{agent}: a stop is no failure: {:?}", s.cards_of(&sid));
}

#[test]
fn stop_on_claude() {
    stop("claude");
}
#[test]
fn stop_on_pi() {
    stop("pi");
}
#[test]
fn stop_on_codex() {
    stop("codex");
}

/// A stop that ends no turn of its own (it stopped a compaction, or landed as the turn finished): the next turn to end
/// is a finished one, its reply shown, not taken for the stopped one.
fn a_stop_that_ended_no_turn_leaves_the_next_one_finished(agent: &str) {
    let w = World::new();
    let sid = working(&w, agent);
    w.hosted_says(&sid, HostedEvent::Compacting { done: false });
    w.ask(serde_json::json!({ "type": "interrupt", "session_id": sid }));
    assert_eq!(w.hosted.interrupted(), [sid.clone()], "{agent}");
    w.hosted_says(&sid, HostedEvent::CompactStopped);
    w.settle();
    w.send_to(&sid, "carry on");
    takes(&w, &sid, "carry on");
    ends(&w, agent, &sid, "Carried on.");
    let s = w.snapshot();
    assert_eq!((s.state(&sid).as_str(), s.card(&sid)["message"].as_str()), ("waiting", Some("Carried on.")), "{agent}");
    // Stopped just as its turn ended by itself: no end comes for the stop; the next turn starts, and ends finished.
    w.send_to(&sid, "and the tests");
    takes(&w, &sid, "and the tests");
    w.ask(serde_json::json!({ "type": "interrupt", "session_id": sid }));
    assert_eq!(w.hosted.interrupted().len(), 2, "{agent}");
    w.send_to(&sid, "and the docs");
    w.hosted_says(&sid, HostedEvent::TurnStarted);
    takes(&w, &sid, "and the docs");
    ends(&w, agent, &sid, "Docs done.");
    let s = w.snapshot();
    assert_eq!((s.state(&sid).as_str(), s.card(&sid)["message"].as_str()), ("waiting", Some("Docs done.")), "{agent}");
}

#[test]
fn a_stop_that_ended_no_turn_leaves_the_next_one_finished_on_pi() {
    a_stop_that_ended_no_turn_leaves_the_next_one_finished("pi");
}
#[test]
fn a_stop_that_ended_no_turn_leaves_the_next_one_finished_on_codex() {
    a_stop_that_ended_no_turn_leaves_the_next_one_finished("codex");
}

fn a_picture_reaches_it(agent: &str) {
    let w = World::new();
    let sid = started_as(&w, agent);
    let png = w.home().join("shot.png");
    std::fs::write(&png, [0x89, b'P', b'N', b'G']).unwrap();
    let saved = vec![crate::uploads::Saved { path: png.to_string_lossy().into_owned(), mime: "image/png".into() }];
    w.hub().send_saved(&sid, "what's wrong here?", saved, false, crate::sessions::Said::You).unwrap();
    w.settle();
    if agent == "claude" {
        // Claude Code takes a picture by its path: it opens the file itself (Read shows it to the model as a picture).
        assert!(w.hosted.images().is_empty(), "{:?}", w.hosted.images());
    } else {
        assert_eq!(w.hosted.images(), vec![(sid.clone(), vec!["image/png".to_string()])], "{agent}: a picture, not only a path");
    }
    let png = png.to_string_lossy().into_owned();
    assert!(w.hosted.sent().last().is_some_and(|(_, t)| t.starts_with("what's wrong here?") && t.contains(&png)), "{agent}: its path in the words: {:?}", w.hosted.sent());
}

#[test]
fn a_picture_reaches_it_on_claude() {
    a_picture_reaches_it("claude");
}

/// A CSV you attach (#2014) goes by its path in the words to every agent, never as picture content (Pi and Codex
/// take only pictures that way).
#[test]
fn a_csv_reaches_each_agent_by_its_path() {
    for agent in ["claude", "codex", "pi"] {
        let w = World::new();
        let sid = started_as(&w, agent);
        let csv = w.home().join("sales.csv");
        std::fs::write(&csv, "a,b\n1,2\n").unwrap();
        let saved = vec![crate::uploads::Saved { path: csv.to_string_lossy().into_owned(), mime: "text/csv".into() }];
        w.hub().send_saved(&sid, "sum column b", saved, false, crate::sessions::Said::You).unwrap();
        w.settle();
        assert!(w.hosted.images().is_empty(), "{agent}: {:?}", w.hosted.images());
        let csv = csv.to_string_lossy().into_owned();
        assert!(w.hosted.sent().last().is_some_and(|(_, t)| t.starts_with("sum column b") && t.contains(&csv)), "{agent}: {:?}", w.hosted.sent());
    }
}
