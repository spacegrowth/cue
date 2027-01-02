//! The Desk resumed with the connection to its sessions down (#2209): what tells a session to carry on waits for the
//! connection, and its item says so, never just "working" with nothing at work. Once the connection is back the item
//! goes on by itself, told once. The steps are the long day's: added, done, asked for again, paused, the connection
//! down, resumed.

use super::machines::on_box;
use super::rig::{At, Day, Setup};
use crate::hosted::HostedEvent;

const CARRY_ON: &str = "The Desk is resumed: carry on with";

fn pause(d: &Day, on: bool) {
    assert!(d.w.hub().desk_pause_set(&d.project, on, ("You", ""), "").unwrap());
    d.w.settle();
}

fn told(d: &Day, sid: &str) -> usize {
    d.sent(sid).iter().filter(|t| t.contains(CARRY_ON)).count()
}

fn waiting(d: &Day, id: &str) -> String {
    d.it(id)["waiting"].as_str().unwrap_or("").to_string()
}

/// `n` minutes of Cue's ticks.
fn minutes(d: &Day, n: usize) {
    match d.on_box {
        Some(_) => d.minutes(n),
        None => (0..n * 2).for_each(|_| {
            d.w.advance(30_000);
            d.ticks(1);
        }),
    }
}

/// The connection is back, and the host says it has what was held for it.
fn back(d: &Day, sid: &str) {
    d.w.hosted.connection_down(false);
    for text in d.sent(sid).into_iter().filter(|t| t.contains(CARRY_ON)) {
        d.w.hosted_says(sid, HostedEvent::Received { text });
    }
    d.w.settle();
}

/// A finished item asked for again, then the Desk paused, the connection dropped and the Desk resumed: the item and
/// the session now at work on it.
fn resumed_offline(s: Setup) -> (Day, String, String) {
    let d = Day::start(s);
    let id = d.files("Header jumps", None);
    d.writes(&id, "header.txt", "fixed\n");
    d.done(&id);
    minutes(&d, 2);
    d.is(&id, "to_check", "it landed");
    d.you_tell_lead("The header jumps again, please look once more", "ITEM: bug | Header jumps | done when: it's right\nROUTE: #new -> new | why: next");
    d.trusts_box();
    d.is(&id, "working", "asked for again");
    let h = d.holder(&id);
    d.takes(&h);
    pause(&d, true);
    d.says(&h, "Stopped here; the rest is next.");
    d.is(&id, "paused", "the Desk's Pause stopped it");
    assert_eq!(waiting(&d, &id), "", "paused is all it says");
    d.w.hosted.connection_down(true);
    pause(&d, false);
    (d, id, h)
}

fn says_why(d: &Day, id: &str, what: &str) {
    d.is(id, "working", what);
    assert!(waiting(d, id).contains("once the connection is back"), "{}: {what}: it says what it waits for: {}", d.s.name, d.it(id));
}

fn goes_on(d: &Day, id: &str, h: &str) {
    assert_eq!(told(d, h), 1, "{}: told to carry on once: {:?}", d.s.name, d.sent(h));
    d.takes(h);
    d.is(id, "working", "at work again");
    assert_eq!(waiting(d, id), "", "{}: nothing left to wait for", d.s.name);
    d.writes(id, "header.txt", "fixed again\n");
    d.done(id);
    minutes(d, 2);
    // On another machine its branch goes on from before its work went in as one commit, so the same line clashes with
    // that: told so, it starts from main there, as it's asked to, and says it's done again.
    if d.sent(h).iter().any(|t| t.contains("Its work clashes with main")) {
        d.takes(h);
        d.git(&d.place(id), &["reset", "-q", "--hard", &d.newest(id)]);
        d.writes(id, "header.txt", "fixed again\n");
        d.done(id);
        minutes(d, 2);
    }
    d.is(id, "to_check", "finished and landed again");
}

fn says_why_then_goes_on(s: Setup) {
    let (d, id, h) = resumed_offline(s);
    says_why(&d, &id, "just resumed");
    minutes(&d, 35);
    says_why(&d, &id, "half an hour on");
    back(&d, &h);
    assert_eq!(waiting(&d, &id), "", "{}: the connection is back", d.s.name);
    goes_on(&d, &id, &h);
}

#[test]
fn on_this_mac_it_says_what_it_waits_for_and_goes_on_by_itself() {
    says_why_then_goes_on(Setup::alone("Resumed offline here"));
}

#[test]
fn on_another_machine_it_says_what_it_waits_for_and_goes_on_by_itself() {
    says_why_then_goes_on(on_box("Resumed offline on box", At::Sessions));
}

/// Cue quits while it waits, and opens with the connection back: the session is told once, and goes on.
fn over_a_restart(s: Setup) {
    let (mut d, id, h) = resumed_offline(s);
    minutes(&d, 3);
    says_why(&d, &id, "before the restart");
    let before = d.w.hosted.marked().len();
    d.w.hosted.connection_down(false);
    d.restart();
    minutes(&d, 2);
    let handed: Vec<String> = d.w.hosted.marked().into_iter().skip(before).filter(|(s, t, _)| *s == h && t.contains(CARRY_ON)).map(|(_, t, _)| t).collect();
    assert_eq!(handed.len(), 1, "{}: handed over once after the restart: {handed:?}", d.s.name);
    assert_eq!(waiting(&d, &id), "", "{}: the connection is back: {}", d.s.name, d.it(&id));
    d.takes(&h);
    d.is(&id, "working", "at work again after the restart");
}

#[test]
fn on_this_mac_it_goes_on_after_a_cue_restart() {
    over_a_restart(Setup::alone("Resumed offline here, restarted"));
}

#[test]
fn on_another_machine_it_goes_on_after_a_cue_restart() {
    over_a_restart(on_box("Resumed offline on box, restarted", At::Sessions));
}

/// A session in the middle of its turn goes on with it: a message held for it doesn't make its item say it waits.
#[test]
fn a_session_at_work_isnt_said_to_wait() {
    let d = Day::start(Setup::alone("Written to offline, at work"));
    let id = d.files("Header jumps", None);
    let h = d.holder(&id);
    d.takes(&h);
    d.w.hosted.connection_down(true);
    d.w.send_to(&h, "How far are you?");
    d.is(&id, "working", "mid-turn");
    assert_eq!(waiting(&d, &id), "", "{}", d.it(&id));
}
