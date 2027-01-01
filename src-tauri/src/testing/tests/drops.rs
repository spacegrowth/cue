//! No connection, every way it goes (#2126, the table in docs/reviews/connection-drops.md): what a session says while it
//! has none, and that it carries on by itself, once, when it's back. The network is a stand-in (testing/net.rs).

use super::hosted::{running, takes};
use super::hosted_agents::started_as;
use crate::hosted::HostedEvent;
use crate::logs::usage::Retry;
use crate::reach::Reach;
use crate::sessions::no_link::{CARRY_ON, TRIES};
use crate::testing::World;
use serde_json::{json, Value};

const MINUTE: u64 = 60_000;
const SAID: &str = "API Error: Unable to connect to API (ConnectionRefused)";

fn session(w: &World, sid: &str) -> Value {
    w.snapshot().session(sid).clone()
}

pub(super) fn doing(w: &World, sid: &str) -> String {
    session(w, sid)["doing"].as_str().unwrap_or_default().to_string()
}

/// `ms` go by, with Cue's tick each second of them (each five past the first two minutes: the same to what's tested).
pub(super) fn goes_by(w: &World, ms: u64) {
    let mut left = ms;
    while left > 0 {
        let step = if ms - left < 2 * MINUTE { 1000 } else { 5000 }.min(left);
        w.advance(step);
        left -= step;
        w.tick(left % 10_000 == 0);
        w.settle();
    }
}

/// Its agent can't connect, tries ten times and gives up, its turn ending as Claude ends one.
pub(super) fn gives_up(w: &World, sid: &str) {
    for n in [1, 10] {
        w.hosted_says(sid, HostedEvent::Retrying(Retry::new("unknown".into(), n, 10, 0, true, 0)));
    }
    fails(w, sid, "server_error", SAID);
}

pub(super) fn fails(w: &World, sid: &str, kind: &str, said: &str) {
    w.hosted_says(sid, HostedEvent::ApiError { error: kind.into(), text: said.into() });
    w.hosted_says(sid, HostedEvent::TurnEnded { text: said.into(), failed: true, cost_usd: 0.0, unprompted: false });
    w.settle();
}

fn ends(w: &World, sid: &str, text: &str) {
    w.hosted_says(sid, HostedEvent::TurnEnded { text: text.into(), failed: false, cost_usd: 0.0, unprompted: false });
    w.settle();
}

pub(super) fn sent(w: &World, sid: &str, text: &str) -> usize {
    w.hosted.sent().iter().filter(|(s, t)| s == sid && t == text).count()
}

/// Nothing of it asks for you: no card, no notification, no words of an error in its chat.
pub(super) fn quiet(w: &World, sid: &str) {
    assert!(w.snapshot().cards_of(sid).is_empty(), "{:?}", w.snapshot().cards_of(sid));
    assert!(w.notes.shown().is_empty(), "{:?}", w.notes.shown());
    let chat = w.snapshot().thread(sid);
    assert!(!chat.iter().any(|(_, t)| t.contains("Error") || t.contains("Stopped")), "{chat:?}");
}

#[test]
fn the_internet_gone_here_for_an_hour_every_session_waits_quietly_and_carries_on_once() {
    let w = World::new();
    let all: Vec<String> = (0..3).map(|n| running(&w, &format!("part {n}"))).collect();
    w.net.is("", Reach::Offline);
    for s in &all {
        gives_up(&w, s);
    }
    goes_by(&w, 25 * MINUTE);
    for s in &all {
        let r = session(&w, s);
        assert_eq!((r["doing"].as_str(), r["retry"]["label"].as_str()), (Some("This Mac is offline"), Some("This Mac is offline")), "{r}");
        assert!(r["stuck_ms"].as_u64().unwrap_or(0) == 0, "waiting, not stuck: {r}");
        quiet(&w, s);
    }
    w.net.is("", Reach::Up);
    goes_by(&w, 90_000);
    for s in &all {
        assert_eq!(sent(&w, s, CARRY_ON), 1);
        takes(&w, s, CARRY_ON);
        assert_eq!(doing(&w, s), "Thinking…");
        ends(&w, s, "All done.");
    }
    goes_by(&w, 60 * MINUTE);
    for s in &all {
        assert_eq!((w.snapshot().state(s), sent(&w, s, CARRY_ON)), ("waiting".to_string(), 1));
        assert_eq!(w.snapshot().cards_of(s).len(), 1, "its answer is yours");
    }
}

/// The look may be what can't get out (a proxy only agents know of): one goes now and then all the same, and rarely.
#[test]
fn down_for_ten_hours_few_are_sent_and_it_goes_on_at_once_when_its_back() {
    let w = World::new();
    let sid = running(&w, "go");
    w.net.is("", Reach::Offline);
    gives_up(&w, &sid);
    for _ in 0..60 {
        let was = sent(&w, &sid, CARRY_ON);
        goes_by(&w, 10 * MINUTE);
        if sent(&w, &sid, CARRY_ON) > was {
            takes(&w, &sid, CARRY_ON);
            gives_up(&w, &sid);
        }
    }
    let n = sent(&w, &sid, CARRY_ON);
    assert!((2..=5).contains(&n), "{n} in ten hours");
    quiet(&w, &sid);
    w.net.is("", Reach::Up);
    goes_by(&w, 75_000);
    assert_eq!(sent(&w, &sid, CARRY_ON), n + 1);
}

#[test]
fn one_look_at_the_network_for_all_who_wait_there_slower_and_slower() {
    let w = World::new();
    let all: Vec<String> = (0..4).map(|n| running(&w, &format!("part {n}"))).collect();
    w.net.is("", Reach::Offline);
    for s in &all {
        gives_up(&w, s);
    }
    goes_by(&w, 20 * MINUTE);
    let looks = w.net.looks().len();
    assert!((15..30).contains(&looks), "{looks} looks in 20 minutes for four sessions");
    for s in &all {
        w.interrupt(s);
    }
    goes_by(&w, 5 * MINUTE);
    assert!(w.net.looks().len() <= looks + 1, "nobody waits: nothing looked at");
}

#[test]
fn what_is_down_is_named_this_mac_the_service_or_that_machine() {
    let w = World::new();
    let sid = running(&w, "go");
    let retry = |n| HostedEvent::Retrying(Retry::new("unknown".into(), n, 10, 0, true, 0));
    w.hosted_says(&sid, retry(1));
    assert_eq!(doing(&w, &sid), "No connection · try 1 of 10", "until it's known");
    w.net.is("", Reach::NoService);
    goes_by(&w, 2000);
    assert_eq!(doing(&w, &sid), "Can't reach Claude · try 1 of 10");
    w.net.is("", Reach::Offline);
    w.hosted_says(&sid, retry(4));
    goes_by(&w, 30_000);
    assert_eq!(doing(&w, &sid), "This Mac is offline · try 4 of 10");
    let codex = started_as(&w, "codex");
    w.hosted_says(&codex, HostedEvent::TurnStarted);
    w.hosted_says(&codex, HostedEvent::Taken { text: "go".into() });
    w.net.is("", Reach::NoService);
    w.hosted_says(&codex, HostedEvent::Retrying(Retry::new("x".into(), 2, 5, 0, true, 0).by("Codex")));
    goes_by(&w, 2000);
    assert_eq!(doing(&w, &codex), "Can't reach Codex · try 2 of 5");
}

/// A drop that comes and goes: each time it's tried later, never a stream of messages to it.
#[test]
fn a_flapping_link_sends_few_carry_ons() {
    let w = World::new();
    let sid = running(&w, "go");
    w.net.is("", Reach::Offline);
    gives_up(&w, &sid);
    for _ in 0..30 {
        w.net.is("", Reach::Up);
        let was = sent(&w, &sid, CARRY_ON);
        goes_by(&w, MINUTE);
        if sent(&w, &sid, CARRY_ON) > was {
            w.hosted_says(&sid, HostedEvent::TurnStarted);
            w.net.is("", Reach::Offline);
            gives_up(&w, &sid);
        }
        w.net.is("", Reach::Offline);
        goes_by(&w, MINUTE);
    }
    let n = sent(&w, &sid, CARRY_ON);
    assert!((2..=10).contains(&n), "{n} in an hour");
    quiet(&w, &sid);
}

#[test]
fn a_service_that_keeps_failing_is_waited_out_and_given_up_on_after_a_while() {
    let w = World::new();
    let sid = running(&w, "go");
    let over = "API Error: 529 Overloaded";
    fails(&w, &sid, "overloaded", over);
    assert_eq!(doing(&w, &sid), "Claude is overloaded");
    quiet(&w, &sid);
    goes_by(&w, 50_000);
    assert_eq!(sent(&w, &sid, CARRY_ON), 0, "it's given a minute");
    for n in 1..=TRIES {
        goes_by(&w, 16 * MINUTE);
        assert_eq!(sent(&w, &sid, CARRY_ON), n as usize);
        w.hosted_says(&sid, HostedEvent::TurnStarted);
        fails(&w, &sid, "overloaded", over);
    }
    goes_by(&w, 16 * MINUTE);
    assert_eq!(w.snapshot().state(&sid), "waiting", "yours now");
    assert_eq!(w.snapshot().thread(&sid).last().unwrap().1, "Stopped trying · Claude is overloaded");
    goes_by(&w, 60 * MINUTE);
    assert_eq!(sent(&w, &sid, CARRY_ON), TRIES as usize);
}

#[test]
fn a_failure_of_its_own_still_ends_its_turn() {
    for (kind, said) in [("invalid_request", "API Error: 400 messages: bad"), ("authentication_failed", "Please run /login")] {
        let w = World::new();
        let sid = running(&w, "go");
        fails(&w, &sid, kind, said);
        assert_eq!(w.snapshot().state(&sid), "waiting", "{kind}");
    }
}

#[test]
fn stop_while_it_waits_ends_it_and_nothing_is_sent_when_its_back() {
    let w = World::new();
    let sid = running(&w, "fix the footer");
    w.net.is("", Reach::Offline);
    gives_up(&w, &sid);
    w.interrupt(&sid);
    assert!(w.hosted.interrupted().is_empty(), "no turn runs in it to stop");
    let s = session(&w, &sid);
    assert_eq!((s["state"].as_str(), s["retry"].is_null(), s["no_link"].is_null()), (Some("stopped"), true, true), "{s}");
    w.net.is("", Reach::Up);
    goes_by(&w, 40 * MINUTE);
    assert_eq!(sent(&w, &sid, CARRY_ON), 0);
}

#[test]
fn a_message_you_write_while_it_waits_goes_to_it_and_is_what_it_goes_on_with() {
    let w = World::new();
    let sid = running(&w, "fix the footer");
    w.net.is("", Reach::Offline);
    gives_up(&w, &sid);
    w.send_to(&sid, "and the header");
    w.turn_starts(&sid);
    w.net.is("", Reach::Up);
    goes_by(&w, MINUTE);
    assert_eq!((sent(&w, &sid, "and the header"), sent(&w, &sid, CARRY_ON)), (1, 0), "it's at yours: nothing more");
    ends(&w, &sid, "Both done.");
    assert_eq!(w.snapshot().state(&sid), "waiting");
}

#[test]
fn cue_restarted_while_it_waits_still_carries_it_on_once() {
    let mut w = World::new();
    let sid = running(&w, "go");
    w.net.is("", Reach::Offline);
    gives_up(&w, &sid);
    w.relaunch();
    goes_by(&w, 2 * MINUTE);
    let s = session(&w, &sid);
    assert_eq!((s["state"].as_str(), s["doing"].as_str()), (Some("working"), Some("This Mac is offline")), "{s}");
    assert!(s["cut_by_restart"].is_null(), "no turn was cut: {s}");
    w.net.is("", Reach::Up);
    goes_by(&w, 2 * MINUTE);
    let told = w.hosted.launched().iter().skip(1).count() + sent(&w, &sid, CARRY_ON);
    assert!(told >= 1, "{:?} {:?}", w.hosted.launched(), w.hosted.sent());
    assert!(sent(&w, &sid, CARRY_ON) <= 1);
}

/// On another network, or awake again, it's tried at once rather than after the pause that had grown.
#[test]
fn a_change_of_network_or_waking_looks_again_at_once() {
    let w = World::new();
    w.net.moves_to("10.0.0.2");
    let sid = running(&w, "go");
    w.net.is("", Reach::Offline);
    gives_up(&w, &sid);
    goes_by(&w, 10 * MINUTE);
    w.net.is("", Reach::Up);
    w.net.moves_to("10.9.9.9");
    goes_by(&w, 8000);
    assert_eq!(sent(&w, &sid, CARRY_ON), 1);
}

#[test]
fn a_terminal_session_waits_too_and_its_carry_on_is_typed_once() {
    let w = World::new();
    let a = w.session("loc").claude();
    a.prompt("fix the footer");
    a.transcript().prompt("fix the footer");
    w.net.is("", Reach::Offline);
    let error = json!({ "type": "assistant", "isApiErrorMessage": true, "error": "server_error", "isSidechain": false,
        "timestamp": crate::testing::transcript::iso(crate::model::now_ms()), "message": { "model": "<synthetic>", "content": [{ "type": "text", "text": SAID }] } });
    a.transcript().entry(error);
    a.failed("server_error", SAID);
    goes_by(&w, 3 * MINUTE);
    assert_eq!(doing(&w, "loc"), "This Mac is offline");
    quiet(&w, "loc");
    w.net.is("", Reach::Up);
    goes_by(&w, 90_000);
    assert_eq!(w.terminal.typed("loc"), [CARRY_ON]);
    assert_eq!(w.snapshot().state("loc"), "working");
    a.stop("The footer stays put.");
    goes_by(&w, 30 * MINUTE);
    assert_eq!(w.terminal.typed("loc").len(), 1);
    assert_eq!(w.snapshot().cards_of("loc").len(), 1);
}

/// Claude Code leaves an MCP server failed once its few tries didn't get through: reconnected with the connection, one
/// that waits for a sign-in left alone.
#[test]
fn mcp_servers_that_went_with_the_connection_are_reconnected_when_its_back() {
    let w = World::new();
    let (sid, idle) = (running(&w, "go"), running(&w, "hello"));
    ends(&w, &idle, "Hi.");
    w.hosted.answers_control("mcp_status", Ok(json!({ "mcpServers": [{ "name": "docs", "status": "failed" }, { "name": "mail", "status": "needs-auth" }, { "name": "files", "status": "connected" }] })));
    w.net.is("", Reach::Offline);
    gives_up(&w, &sid);
    goes_by(&w, 5 * MINUTE);
    let again = |s: &str| w.hosted.controls().into_iter().filter(|(x, c)| x == s && c["subtype"] == "mcp_reconnect").map(|(_, c)| c["serverName"].as_str().unwrap_or_default().to_string()).collect::<Vec<_>>();
    assert!(again(&sid).is_empty() && again(&idle).is_empty());
    w.net.is("", Reach::Up);
    goes_by(&w, 90_000);
    assert_eq!((again(&sid), again(&idle)), (vec!["docs".to_string()], vec!["docs".to_string()]));
}

/// Out of usage and offline at once: the reset's carry-on meets no connection, waits for it, and goes on once.
#[test]
fn a_limit_that_resets_with_no_connection_carries_on_when_its_back() {
    let w = World::new();
    let sid = running(&w, "do it all");
    fails(&w, &sid, "rate_limit", "You've hit your session limit · resets 4:10am (America/Los_Angeles)");
    assert_eq!(w.snapshot().state(&sid), "limited");
    w.net.is("", Reach::Offline);
    w.advance(25 * 60 * MINUTE);
    w.tick(true);
    takes(&w, &sid, crate::sessions::send_at::CARRY_ON);
    gives_up(&w, &sid);
    assert_eq!(doing(&w, &sid), "No connection");
    goes_by(&w, 10 * MINUTE);
    assert_eq!(doing(&w, &sid), "This Mac is offline");
    w.net.is("", Reach::Up);
    goes_by(&w, 75_000);
    assert_eq!((sent(&w, &sid, crate::sessions::send_at::CARRY_ON), sent(&w, &sid, CARRY_ON)), (1, 1));
}

/// Nothing of its background agents comes through while there's no connection: they aren't stuck, nobody is told so,
/// and once it's back they get a whole quiet spell to go on in.
#[test]
fn background_agents_silent_for_want_of_a_connection_arent_called_stuck() {
    let w = World::new();
    w.net.is("", Reach::Offline);
    let (h, ..) = super::helper_told::waits_on(&w, &[("a1", "Find the header", false)]);
    let told = |w: &World| w.hosted.sent().iter().filter(|(s, t)| *s == h && t.contains("looks stuck")).count();
    goes_by(&w, 60 * MINUTE);
    let s = session(&w, &h);
    assert_eq!((told(&w), s["helpers_stuck_ms"].as_u64().unwrap_or(0)), (0, 0), "{s}");
    w.net.is("", Reach::Up);
    goes_by(&w, 10 * MINUTE);
    assert_eq!(told(&w), 0, "they only now go on");
    goes_by(&w, 30 * MINUTE);
    assert_eq!(told(&w), 1, "silent with the way open: stuck after all");
}
