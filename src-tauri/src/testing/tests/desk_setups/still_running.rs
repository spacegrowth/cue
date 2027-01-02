//! A session Cue can't tell runs is never said not to have woken (#2203). Cue restarted with the connection to its host
//! dropping: a session in the middle of a long test wasn't picked up yet, a message kept for it went all the same, and
//! Cue tried to start it. Its host said "already running", or Cue was still reconnecting: the message said it didn't
//! wake, and the lead was told to hand its item to someone else. The message waits for the connection instead, goes in
//! once, and the item stays. One that really won't start is still said so.

use super::machines::on_box;
use super::rig::{At, Day, Setup};
use crate::hosted::HostedEvent;
use crate::sessions::Kind;

const NOTE: &str = "Note from the Desk lead: use 8px, not 6.";
const YOURS: [&str; 2] = ["How far are you?", "And keep the old name."];
const RECONNECTING: &str = "Cue is reconnecting to cue-host";

/// Where the session runs: on box, or on this Mac.
fn day(machine: &str) -> Day {
    Day::start(if machine.is_empty() { Setup::alone("a long test here") } else { on_box("a long test on box", At::Sessions) })
}

/// An item whose session is mid-turn, running its test.
fn testing(d: &Day) -> (String, String) {
    let id = d.files("Header jumps", None);
    let h = d.holder(&id);
    d.takes(&h);
    (id, h)
}

fn away(d: &Day, machine: &str, away: bool) {
    match (machine.is_empty(), away) {
        (true, _) => d.w.hosted.machine_away("", away),
        (false, true) => d.goes_away(),
        (false, false) => d.comes_back(),
    }
}

/// Its host's answers to Cue's tries to start it from here on.
fn starts_say(d: &Day, sid: &str, why: &str) {
    d.w.hosted.refuse(&why.replace("{sid}", sid));
}

fn went(d: &Day, sid: &str, text: &str) -> usize {
    d.sent(sid).iter().filter(|t| t.contains(text)).count()
}

/// Nobody is told it didn't wake, its item is with it and at work, and no second one was started.
fn stays(d: &Day, id: &str, h: &str, what: &str) {
    let told: Vec<String> = d.sent(&d.lead()).into_iter().filter(|t| t.contains("didn't wake") || t.contains("ROUTE it")).collect();
    assert!(told.is_empty(), "{what}: the lead is told to move it: {told:?}");
    assert_eq!(d.holder(id), h, "{what}: {}", d.it(id));
    // With this Mac's own host not answering as Cue starts, its sessions show as stopped until it does.
    if what == "back" || !d.it(id)["remote"].is_null() {
        assert_eq!(d.state(id), "working", "{what}: {}", d.it(id));
    }
    let s = d.w.snapshot().session(h).clone();
    let wrong: Vec<_> = s["thread"].as_array().unwrap().iter().filter(|e| e["no_wake"] == true || (e["unsent"] == true && (e["text"] == NOTE || YOURS.iter().any(|y| e["text"] == *y)))).cloned().collect();
    assert!(wrong.is_empty(), "{what}: {wrong:?}");
    let starts = d.w.hosted.launched().iter().filter(|l| l.start.session_id() == h).count();
    assert_eq!(starts, 1, "{what}: never a second one beside it");
}

/// A note kept for a session mid-test, then Cue restarted while its host can't be asked what runs there, `why` being
/// what a try to start it gets. Back, the note goes once, at its turn's end.
fn kept_over_a_restart(machine: &str, why: &str) {
    let mut d = day(machine);
    let (id, h) = testing(&d);
    d.w.hub().tell(&h, NOTE, Kind::Note).unwrap();
    d.w.settle();
    assert_eq!(went(&d, &h, NOTE), 0, "kept: it's mid-turn");
    away(&d, machine, true);
    starts_say(&d, &h, why);
    d.relaunches();
    d.minutes(4);
    stays(&d, &id, &h, "while it can't be asked");
    assert_eq!(went(&d, &h, NOTE), 0);
    d.restart();
    d.minutes(4);
    stays(&d, &id, &h, "Cue restarted once more");
    away(&d, machine, false);
    d.w.hosted.accept();
    d.minutes(7);
    stays(&d, &id, &h, "back");
    d.holder_says(&id, "The test passed.");
    d.minutes(2);
    assert_eq!(went(&d, &h, NOTE), 1, "once: {:?}", d.sent(&h));
    d.minutes(10);
    assert_eq!(went(&d, &h, NOTE), 1);
    assert_eq!(d.holder(&id), h);
}

#[test]
fn a_session_on_box_mid_test_that_is_already_running_keeps_its_item_and_its_note() {
    kept_over_a_restart("box", "{sid} is already running");
}

#[test]
fn the_same_while_cue_is_reconnecting() {
    kept_over_a_restart("box", RECONNECTING);
}

#[test]
fn a_session_on_this_mac_that_is_already_running_keeps_its_item_and_its_note() {
    kept_over_a_restart("", "{sid} is already running");
}

#[test]
fn the_same_on_this_mac_while_cue_is_reconnecting() {
    kept_over_a_restart("", RECONNECTING);
}

/// You write to it twice meanwhile: each waits for the connection, over another restart too, and goes once, in order.
fn yours_wait_their_turn(machine: &str, restart_meanwhile: bool) {
    let mut d = day(machine);
    let (id, h) = testing(&d);
    away(&d, machine, true);
    starts_say(&d, &h, "{sid} is already running");
    d.relaunches();
    d.ticks(3);
    for t in YOURS {
        assert_ne!(d.w.send_to(&h, t)["ok"], false, "taken");
    }
    d.minutes(3);
    stays(&d, &id, &h, "two of yours wait");
    for t in YOURS {
        let s = d.w.snapshot().session(&h).clone();
        let e = s["thread"].as_array().unwrap().iter().find(|e| e["text"] == t).cloned().unwrap_or_else(|| panic!("{t:?} is in its chat: {s}"));
        assert_eq!((e["pending"].as_bool(), e["step"].as_str()), (Some(true), Some("connection")), "{e}");
    }
    if restart_meanwhile {
        d.restart();
        d.minutes(2);
        stays(&d, &id, &h, "two of yours wait over a restart");
    }
    away(&d, machine, false);
    d.w.hosted.accept();
    d.minutes(8);
    stays(&d, &id, &h, "back");
    let got: Vec<String> = d.sent(&h).into_iter().filter(|t| YOURS.contains(&t.as_str())).collect();
    assert_eq!(got, YOURS, "each once, in order");
}

#[test]
fn several_of_yours_to_a_session_on_box_wait_and_go_once_each_in_order() {
    yours_wait_their_turn("box", false);
}

#[test]
fn the_same_with_cue_restarted_once_more_meanwhile() {
    yours_wait_their_turn("box", true);
}

#[test]
fn several_of_yours_to_a_session_on_this_mac_wait_and_go_once_each_in_order() {
    yours_wait_their_turn("", false);
}

/// The connection drops as a resting session is started for your message: it waits, and starts once that's back.
#[test]
fn a_resting_session_is_started_for_your_message_once_the_connection_is_back() {
    for machine in ["box", ""] {
        let d = day(machine);
        let (id, h) = testing(&d);
        d.holder_says(&id, "Halfway.");
        d.w.hosted.exits(&h);
        d.w.hosted_says(&h, HostedEvent::Exited { code: Some(0), during_turn: false, last_words: String::new() });
        starts_say(&d, &h, RECONNECTING);
        for t in YOURS {
            d.w.send_to(&h, t);
        }
        d.minutes(3);
        stays(&d, &id, &h, "waiting to be started");
        d.w.hosted.accept();
        d.minutes(6);
        let got: Vec<String> = d.sent(&h).into_iter().filter(|t| YOURS.contains(&t.as_str())).collect();
        assert_eq!(got, YOURS, "each once, in order");
        assert_eq!(d.w.hosted.launched().iter().filter(|l| l.start.session_id() == h).count(), 2, "started again once");
    }
}

/// Cancelled while it waits: out of the chat, and never sent.
#[test]
fn one_cancelled_while_it_waits_never_goes() {
    let d = day("box");
    let (id, h) = testing(&d);
    d.holder_says(&id, "Halfway.");
    d.w.hosted.exits(&h);
    d.w.hosted_says(&h, HostedEvent::Exited { code: Some(0), during_turn: false, last_words: String::new() });
    starts_say(&d, &h, RECONNECTING);
    for t in YOURS {
        d.w.send_to(&h, t);
    }
    assert_eq!(d.w.hub().cancel_send(&h, YOURS[0], "").unwrap().text, YOURS[0]);
    d.w.hosted.accept();
    d.minutes(6);
    assert_eq!((went(&d, &h, YOURS[0]), went(&d, &h, YOURS[1])), (0, 1));
}

/// One that really won't start, known once the connection is back: its message says so, and the lead hears it.
#[test]
fn one_that_really_wont_start_is_still_said_so() {
    let d = day("box");
    let (id, h) = testing(&d);
    d.w.hosted.exits(&h);
    d.w.hosted_says(&h, HostedEvent::Exited { code: Some(1), during_turn: true, last_words: String::new() });
    starts_say(&d, &h, RECONNECTING);
    d.w.send_to(&h, YOURS[0]);
    d.minutes(2);
    stays(&d, &id, &h, "while it can't be asked");
    starts_say(&d, &h, "Claude Code exited: connection refused");
    d.minutes(8);
    let last = d.w.snapshot().last_yours(&h).clone();
    assert_eq!((last["unsent"].as_bool(), last["no_wake"].as_bool()), (Some(true), Some(true)), "{last}");
    assert!(d.sent(&d.lead()).iter().any(|t| t.contains("didn't wake for the last message sent to it")), "{:?}", d.sent(&d.lead()));
}
