//! What you write to a session while its connection is down, then Cue restarts (#2177, the long test's fault 3: file,
//! ask, line down, answer, restart, wait 70): each message goes in once, in order, under the id its host knows it by,
//! or says plainly that it didn't, with Send again. Nothing Cue says goes twice. For a session on this Mac and on another
//! machine; several messages, and one with a file. Builds on #2126 (held for the connection) and #2162 (its steps).

use super::hosted::{running, takes};
use crate::hosted::HostedEvent;
use crate::ipc::{start_session_with, StartOpts};
use crate::testing::{FakeSsh, World, RUNS_IT};
use serde_json::{json, Value};

const MINUTE: u64 = 60_000;
const ASKED: &str = "Serif or sans for the footer?";

/// `ms` go by, Cue's ticks each second (a machine that answers again is heard from).
fn goes_by(w: &World, ms: u64) {
    for n in 0..ms / 1000 {
        w.advance(1000);
        w.hub().out_of_reach_tick();
        if n % 10 == 0 {
            w.tick(false);
        }
        w.settle();
    }
}

fn ends(w: &World, sid: &str, text: &str) {
    w.hosted_says(sid, HostedEvent::TurnEnded { text: text.into(), failed: false, cost_usd: 0.0, unprompted: false });
    w.settle();
}

/// A session kept by cue-host on `machine` ("" for this Mac) that asked you something and waits for your answer.
fn asks(w: &World, machine: &str) -> String {
    let sid = if machine.is_empty() {
        running(w, "go")
    } else {
        let opts = StartOpts { hosted: true, perm: "auto".into(), machine: machine.into(), trust: true, ..Default::default() };
        let r = start_session_with(w.hub(), "claude", &w.home().to_string_lossy(), "go", "", &opts).unwrap();
        let sid = r["session_id"].as_str().unwrap().to_string();
        takes(w, &sid, "go");
        sid
    };
    ends(w, &sid, ASKED);
    w.hosted.under_host(&sid);
    assert_eq!(w.snapshot().state(&sid), "waiting");
    sid
}

/// Your message saying `text` in its chat.
fn yours(w: &World, sid: &str, text: &str) -> Value {
    let s = w.snapshot().session(sid).clone();
    s["thread"].as_array().unwrap().iter().find(|e| e["role"] == "you" && e["text"].as_str().is_some_and(|t| t.starts_with(text))).cloned().unwrap_or_else(|| panic!("no {text:?}: {s}"))
}

/// Handed to its host after the restart: the words of each, in order, as sent under their ids.
fn handed_after(w: &World, sid: &str, before: usize) -> Vec<String> {
    w.hosted.marked().into_iter().skip(before).filter(|(s, _, _)| s == sid).map(|(_, t, _)| t).collect()
}

/// Each of `texts` went in once, in order, after the restart, and its bubble says its host has it; taken, it's settled.
fn each_goes_once(w: &World, sid: &str, texts: &[&str], before: usize) {
    let handed = handed_after(w, sid, before);
    let starts: Vec<&str> = texts.to_vec();
    assert_eq!(handed.len(), texts.len(), "each once: {handed:?}");
    for (got, want) in handed.iter().zip(&starts) {
        assert!(got.starts_with(want), "in order: {handed:?}");
    }
    for t in texts {
        let e = yours(w, sid, t);
        assert_eq!((e["pending"].as_bool(), e["step"].as_str(), e["unsent"].as_bool()), (Some(true), Some("received"), None), "{e}");
    }
    for t in &handed {
        w.hosted_says(sid, HostedEvent::Taken { text: t.clone() });
    }
    w.settle();
    for t in texts {
        let e = yours(w, sid, t);
        assert!(!e["pending"].as_bool().unwrap_or(false) && !e["unsent"].as_bool().unwrap_or(false), "settled: {e}");
    }
}

/// The steps: it asks, the line goes down, you answer (`write`), Cue restarts, 70 minutes go by with the line back.
fn answered_in_the_drop(machine: &str, write: impl Fn(&World, &str)) -> (World, String, usize, Option<FakeSsh>) {
    let mut w = World::new();
    let ssh = (!machine.is_empty()).then(|| {
        let ssh = FakeSsh::new();
        ssh.host(machine, RUNS_IT);
        crate::machines::add(machine, "").unwrap();
        ssh
    });
    let sid = asks(&w, machine);
    w.hosted.connection_down(true);
    write(&w, &sid);
    w.hosted.connection_down(false);
    let before = w.hosted.marked().len();
    w.relaunch();
    goes_by(&w, 70 * MINUTE);
    (w, sid, before, ssh)
}

#[test]
fn on_this_mac_your_answer_in_the_drop_goes_once_after_a_restart() {
    let (w, sid, before, _) = answered_in_the_drop("", |w, sid| {
        w.send_to(sid, "Sans");
        assert_eq!(yours(w, sid, "Sans")["step"], "connection");
    });
    each_goes_once(&w, &sid, &["Sans"], before);
}

#[test]
fn on_this_mac_several_answers_and_a_file_go_once_each_in_order() {
    let (w, sid, before, _) = answered_in_the_drop("", |w, sid| {
        w.send_to(sid, "Sans");
        let image = json!([{ "name": "shot.png", "mime": "image/png", "data": "data:image/png;base64,AAAA" }]);
        w.drive(json!({ "type": "send_to", "session_id": sid, "text": "like this one", "images": image }));
        w.settle();
        w.send_to(sid, "and bold");
    });
    each_goes_once(&w, &sid, &["Sans", "like this one", "and bold"], before);
    let with = handed_after(&w, &sid, before).into_iter().find(|t| t.starts_with("like this one")).unwrap();
    assert!(with.contains(".png"), "its file goes with it: {with}");
}

#[test]
fn on_another_machine_your_answer_in_the_drop_goes_once_after_a_restart() {
    let (w, sid, before, _ssh) = answered_in_the_drop("box", |w, sid| {
        w.send_to(sid, "Sans");
        w.send_to(sid, "and bold");
    });
    each_goes_once(&w, &sid, &["Sans", "and bold"], before);
}

/// Its agent ended while Cue was down: nothing is there to take it, and its bubble says so with Send again, once.
#[test]
fn an_answer_whose_session_ended_meanwhile_says_it_didnt_go() {
    let mut w = World::new();
    let sid = asks(&w, "");
    w.hosted.connection_down(true);
    w.send_to(&sid, "Sans");
    w.hosted.connection_down(false);
    let before = w.hosted.marked().len();
    w.hosted.says_unheard(&sid, vec![], true);
    w.relaunch();
    goes_by(&w, 70 * MINUTE);
    assert!(handed_after(&w, &sid, before).is_empty());
    let e = yours(&w, &sid, "Sans");
    assert_eq!((e["pending"].as_bool().unwrap_or(false), e["unsent"].as_bool()), (false, Some(true)), "says it didn't go: {e}");
}

/// This Mac's cue-host doesn't answer as Cue starts: nothing can take it, so it says it didn't go, not on its way for good.
#[test]
fn an_answer_whose_host_doesnt_answer_after_the_restart_says_it_didnt_go() {
    let mut w = World::new();
    let sid = asks(&w, "");
    w.hosted.connection_down(true);
    w.send_to(&sid, "Sans");
    w.hosted.connection_down(false);
    w.hosted.machine_away("", true);
    w.relaunch();
    goes_by(&w, 70 * MINUTE);
    let e = yours(&w, &sid, "Sans");
    assert_eq!((e["pending"].as_bool().unwrap_or(false), e["unsent"].as_bool()), (false, Some(true)), "says it didn't go: {e}");
}

/// This Mac's internet gone instead: your answer is taken, its agent can't get through, and Cue restarts before or
/// after it gives up. Your answer isn't left on its way, and once the internet is back it's sent on once, nothing twice.
#[test]
fn with_this_macs_internet_gone_your_answer_is_taken_and_it_carries_on_once_after_a_restart() {
    use super::drops::{fails, gives_up, sent};
    use crate::logs::usage::Retry;
    use crate::reach::Reach;
    use crate::sessions::no_link::CARRY_ON;
    for gave_up_first in [true, false] {
        let mut w = World::new();
        let sid = asks(&w, "");
        w.net.is("", Reach::Offline);
        w.send_to(&sid, "Sans");
        takes(&w, &sid, "Sans");
        w.turn_starts(&sid);
        w.hosted_says(&sid, HostedEvent::Retrying(Retry::new("unknown".into(), 1, 10, 0, true, 0)));
        if gave_up_first {
            gives_up(&w, &sid);
        } else {
            w.hosted.mid_turn(&sid, true);
        }
        w.relaunch();
        if !gave_up_first {
            fails(&w, &sid, "server_error", "API Error: Unable to connect to API (ConnectionRefused)");
        }
        goes_by(&w, 70 * MINUTE);
        let e = yours(&w, &sid, "Sans");
        assert!(!e["pending"].as_bool().unwrap_or(false) && !e["unsent"].as_bool().unwrap_or(false), "taken: {e}");
        assert_eq!(w.snapshot().state(&sid), "working", "waits for the connection: {}", w.snapshot().session(&sid));
        assert!(w.snapshot().cards_of(&sid).is_empty(), "{:?}", w.snapshot().cards_of(&sid));
        w.net.is("", Reach::Up);
        goes_by(&w, 3 * MINUTE);
        assert_eq!(sent(&w, &sid, CARRY_ON), 1, "gave up first: {gave_up_first}");
        assert_eq!(w.hosted.sent().iter().filter(|(s, t)| *s == sid && t == "Sans").count(), 1, "{:?}", w.hosted.sent());
    }
}

/// A line of Cue's own held in the drop (here a Desk's note to its lead) goes once after the restart, never twice.
#[test]
fn what_cue_said_in_the_drop_goes_once_after_a_restart() {
    let (w, sid, before, _) = answered_in_the_drop("", |w, sid| {
        w.hub().send_saved(sid, "Cue: the header item landed.", vec![], false, crate::sessions::Said::Cue(crate::sessions::Kind::Nudge)).unwrap();
        w.settle();
        w.send_to(sid, "Sans");
    });
    let handed = handed_after(&w, &sid, before);
    assert_eq!(handed.iter().filter(|t| t.contains("the header item landed")).count(), 1, "{handed:?}");
    assert_eq!(w.hosted.sent().iter().filter(|(s, t)| *s == sid && t.contains("the header item landed")).count(), 2, "once before the restart (held), once after: {:?}", w.hosted.sent());
    assert_eq!(handed.iter().filter(|t| t.as_str() == "Sans").count(), 1, "{handed:?}");
}
