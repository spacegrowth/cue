//! Every message in the Desk lead's chat stays whole and in place (#1762): a reply is kept as the agent wrote it,
//! however long, in its thread, Cue's log and after a restart; the same reply reported twice keeps its longer copy;
//! and who a reply answers (the chat's or Activity's, sessions/answers.rs) is decided the same way whatever happens
//! mid-turn (a compaction, Cue restarting, a turn its own background work woke), so the window, which draws a working
//! turn by that same rule (desk/runs.js dkTurnLeft), never shows one in the chat and then moves it out.

use super::desk::ends;
use super::desk_pi::desk_of;
use crate::hosted::{Agent, HostedEvent};
use crate::testing::World;
use serde_json::{json, Value};

/// A Short + full reply far longer than Cue's old 6,000-character cut, ending in words only its end has.
fn long_reply() -> String {
    let para = "The tick counts a retry as busy while its timer is set, so a lost retry never runs again until Cue restarts.\n";
    format!("A lost retry never runs again.\nThe fix is one line.\n<!-- full reply -->\n{}\nTHE VERY END of the full reply.", para.repeat(150))
}

/// Message `e` is `long`, every character of it (said briefly when it isn't: how long it is and how it ends).
fn whole(e: &Value, long: &str, why: &str) {
    let t = e["text"].as_str().unwrap_or("");
    let tail: String = t.chars().rev().take(40).collect::<Vec<_>>().into_iter().rev().collect();
    assert!(t == long.trim(), "{why}: {} of {} characters, ending {tail:?}", t.chars().count(), long.trim().chars().count());
}

/// Session `sid`'s thread as the window gets it.
fn thread(w: &World, sid: &str) -> Vec<Value> {
    w.snapshot().session(sid)["thread"].as_array().cloned().unwrap_or_default()
}

/// Its reply that starts with `head`.
fn reply(w: &World, sid: &str, head: &str) -> Value {
    let t = thread(w, sid);
    t.iter().rev().find(|e| e["role"] == "agent" && e["text"].as_str().unwrap_or("").starts_with(head)).cloned().unwrap_or_else(|| panic!("no reply {head}: {t:?}"))
}

#[test]
fn a_long_lead_reply_stays_whole_in_its_chat_its_log_and_after_a_restart_for_claude_codex_and_pi() {
    for agent in [Agent::Claude, Agent::Codex, Agent::Pi] {
        let mut w = World::new();
        let (project, lead) = desk_of(&w, agent);
        crate::ipc::desk_send_with(w.hub(), &project, "why does the retry stall?").unwrap();
        w.settle();
        w.turn_starts(&lead);
        let long = long_reply();
        assert!(long.chars().count() > 15_000);
        ends(&w, &lead, &long);
        let r = reply(&w, &lead, "A lost retry");
        whole(&r, &long, &format!("{agent:?}: in its thread, never cut with …"));
        assert_eq!(r["answers"], "you", "{agent:?}: an answer to you is the chat's");
        w.settle();
        let log = crate::db::session_log(&lead);
        let logged = log.iter().find(|e| e["role"] == "agent" && e["text"].as_str().unwrap_or("").starts_with("A lost retry")).cloned().unwrap_or_default();
        whole(&logged, &long, &format!("{agent:?}: in Cue's log, which Earlier messages reads"));
        w.relaunch();
        let r = reply(&w, &lead, "A lost retry");
        whole(&r, &long, &format!("{agent:?}: after Cue restarts"));
        assert_eq!(r["answers"], "you", "{agent:?}: its stamp kept");
    }
}

#[test]
fn the_same_reply_reported_twice_keeps_its_longer_copy() {
    let w = World::new();
    let a = w.session("a");
    a.prompt("why?");
    let long = long_reply();
    let first: String = long.chars().take(5000).collect();
    // Its first report cut short (an older client, or one read before the agent finished writing), then the whole one.
    w.hub().write(|st| st.sessions.note("a", "agent", &format!("{first}…"), 50));
    w.advance(2000);
    w.hub().write(|st| st.sessions.note("a", "agent", &long, 50));
    let replies: Vec<Value> = thread(&w, "a").into_iter().filter(|e| e["role"] == "agent").collect();
    assert_eq!(replies.len(), 1, "one reply, not two: {replies:?}");
    whole(&replies[0], &long, "the longer copy, never the cut one");
    // And the other way round: a shorter copy after the whole one changes nothing.
    w.advance(2000);
    w.hub().write(|st| st.sessions.note("a", "agent", &format!("{first}…"), 50));
    whole(&reply(&w, "a", "A lost retry"), &long, "never shrinks to the shorter copy");
}

#[test]
fn a_turn_that_takes_in_nothing_new_answers_as_the_turn_before_it() {
    let w = World::new();
    let a = w.session("a");
    // A turn on Cue's notice: Activity's. Its background work then wakes it with nothing new: Activity's too, the
    // same as the window draws that turn while it works (nothing new taken: as the reply before went).
    let notice = "#4 (Header) finished: it's ready for your check.";
    w.hub().cue_says(notice, crate::sessions::Kind::Desk);
    a.prompt(notice).stop("Good, #4 is ready.");
    w.advance(1000);
    a.stop("Its crew member reported: the header test passes.");
    assert_eq!(reply(&w, "a", "Its crew member")["answers"], "cue", "goes as the turn before: Activity's");
    // A turn on your message, then one its background work woke: the chat's, both.
    w.advance(1000);
    a.prompt("what's left?").stop("Only #5.");
    w.advance(1000);
    a.stop("The agent I started finished: #5 is small.");
    assert_eq!(reply(&w, "a", "Only #5.")["answers"], "you");
    assert_eq!(reply(&w, "a", "The agent I started")["answers"], "you", "goes as the turn before: the chat's");
}

#[test]
fn a_reply_after_a_compaction_mid_turn_is_whole_and_answers_you() {
    let w = World::new();
    let a = w.session("a");
    a.prompt("go through every open item");
    a.compacting();
    w.advance(30_000);
    let long = long_reply();
    a.stop(&long);
    let r = reply(&w, "a", "A lost retry");
    whole(&r, &long, "whole");
    assert_eq!((r["answers"].clone(), r["took"].as_array().map(Vec::len)), (json!("you"), Some(1)), "your message's answer: the chat's");
}

#[test]
fn a_reply_that_ends_after_cue_restarts_mid_turn_is_whole_and_answers_you() {
    let mut w = World::new();
    let a = w.session("a");
    a.prompt("why does the retry stall?");
    w.advance(1000);
    // Cue restarts (an install) while it's still writing.
    w.relaunch();
    let long = long_reply();
    w.session("a").stop(&long);
    let r = reply(&w, "a", "A lost retry");
    whole(&r, &long, "whole");
    assert_eq!(r["answers"], "you", "answers your message from before the restart");
    let mine: Vec<Value> = thread(&w, "a").into_iter().filter(|e| e["role"] == "you").collect();
    assert_eq!(mine.len(), 1, "your message once, still there: {mine:?}");
}

#[test]
fn a_hosted_leads_reply_to_cues_notice_and_then_to_you_each_stay_whole_where_they_go() {
    let w = World::new();
    let (project, lead) = desk_of(&w, Agent::Codex);
    // A reply to you, then one of only Desk lines on Cue's notice: each kept as written, each stamped once.
    crate::ipc::desk_send_with(w.hub(), &project, "what's open?").unwrap();
    w.settle();
    w.turn_starts(&lead);
    ends(&w, &lead, "Nothing open.\n<!-- full reply -->\nThe Desk has no items yet.");
    let first = reply(&w, &lead, "Nothing open.");
    assert_eq!((first["answers"].as_str(), first["text"].as_str()), (Some("you"), Some("Nothing open.\n<!-- full reply -->\nThe Desk has no items yet.")));
    w.hosted_says(&lead, HostedEvent::TurnEnded { text: "Nothing open.\n<!-- full reply -->\nThe Desk has no items yet.".into(), failed: false, cost_usd: 0.0, unprompted: true });
    w.settle();
    let same: Vec<Value> = thread(&w, &lead).into_iter().filter(|e| e["role"] == "agent" && e["text"].as_str().unwrap_or("").starts_with("Nothing open.")).collect();
    assert_eq!(same.len(), 1, "the same answer at a second end is one reply: {same:?}");
    assert_eq!(same[0]["answers"], "you", "its stamp kept, never moved to Activity");
}

#[test]
fn a_new_desks_first_reply_keeps_its_hello_so_the_window_keeps_it_in_the_chat() {
    let w = World::new();
    let (project, lead) = desk_of(&w, Agent::Claude);
    // The window shows the hello till the lead's first reply is in, then that reply in its place (desk/page.js
    // deskHelloRowHtml). Its turn took only Cue's start message, so it's stamped as answering Cue, which alone would
    // send it to Activity and leave nothing where the hello was: the window keeps it in the chat while the Desk still
    // has its hello (desk/runs.js dkHelloReply), so the hub keeps that hello past the first reply.
    let first = reply(&w, &lead, "I run the Desk now.");
    assert_eq!(first["answers"], "cue", "its turn took Cue's message alone: {first}");
    let hello = super::desk::desk(&w, &project)["hello"].as_str().unwrap_or("").to_string();
    assert!(hello.starts_with("Hi, I'm setting up"), "the hello kept after the first reply: {hello:?}");
}
