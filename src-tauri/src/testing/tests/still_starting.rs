//! A session that is only slow to get ready is never taken for one that stopped reading (#2162,
//! docs/reviews/session-not-reading.md): Claude Code answers nothing while its start hooks run, and a Mac dozing or
//! just awake is slow at everything. Started again, it began all over. And a message a restart didn't help says what's
//! known, with a choice, rather than start its session over and over.

use super::hosted::{running, started, turn_ends};
use crate::hosted::{HostedEvent, Up};
use crate::testing::World;

const MSG: &str = "move the header up";

/// A brand-new session whose start hook is running, `MSG` its first message, on this Mac or on machine `box`.
fn starting(w: &World, on_machine: bool) -> String {
    w.hosted.keep_inbox();
    w.hosted.slow_starts();
    let sid = if on_machine {
        let ssh = crate::testing::FakeSsh::new();
        ssh.host("box", crate::testing::RUNS_IT);
        crate::machines::add("box", "").unwrap();
        let dir = ssh.dir().join("app");
        std::fs::create_dir_all(&dir).unwrap();
        let opts = crate::ipc::StartOpts { hosted: true, perm: "auto".into(), machine: "box".into(), trust: true, ..Default::default() };
        let r = crate::ipc::start_session_with(w.hub(), "claude", &dir.to_string_lossy(), MSG, "far", &opts).unwrap();
        r["session_id"].as_str().unwrap().to_string()
    } else {
        started(w, MSG)
    };
    all_in(w, &sid, MSG);
    sid
}

fn all_in(w: &World, sid: &str, text: &str) {
    w.hosted_says(sid, HostedEvent::Delivered { text: text.into() });
}

/// Its start hooks done, `sid` answers for the first time.
fn comes_up(w: &World, sid: &str) {
    w.hosted.is_up(sid, Up::Up);
    w.hosted_says(sid, HostedEvent::Up);
}

/// A session up and at its prompt.
fn idle(w: &World) -> String {
    w.hosted.keep_inbox();
    let sid = running(w, "begin");
    w.hosted.is_up(&sid, Up::Up);
    turn_ends(w, &sid, "Done.");
    sid
}

fn sent(w: &World, sid: &str) -> Vec<String> {
    w.hosted.sent().into_iter().filter(|(s, _)| s == sid).map(|(_, t)| t).collect()
}

fn step(w: &World, sid: &str) -> String {
    w.snapshot().last_yours(sid)["step"].as_str().unwrap_or_default().to_string()
}

fn said(sid: &str) -> String {
    crate::send_timing::reading_said(sid).join("\n")
}

/// The four restarts of docs/reviews/session-not-reading.md, all of them this: a new session, its start hook slow.
#[test]
fn a_new_session_whose_start_hook_is_slow_is_never_started_again_here_or_on_a_machine() {
    for on_machine in [false, true] {
        let w = World::new();
        let sid = starting(&w, on_machine);
        // One of them took 17 minutes.
        w.advance(17 * 60_000);
        assert!(w.hosted.closed().is_empty(), "machine: {on_machine}: {}", said(&sid));
        assert_eq!(sent(&w, &sid), [MSG], "machine: {on_machine}: once");
        comes_up(&w, &sid);
        w.turn_starts(&sid);
        assert!(w.snapshot().last_yours(&sid)["pending"].is_null());
        assert_eq!(w.snapshot().state(&sid), "working");
    }
}

#[test]
fn its_message_says_starting_then_what_it_waits_for_then_delivered_once_its_up() {
    let w = World::new();
    let sid = starting(&w, false);
    assert_eq!(step(&w, &sid), "starting", "in its input, but not up yet");
    w.advance(45_000);
    assert_eq!(step(&w, &sid), "start_hook");
    // Its hooks are done, and it's still loading.
    w.hosted.is_up(&sid, Up::Starting { hook: false });
    w.advance(11_000);
    assert_eq!(step(&w, &sid), "still_starting");
    comes_up(&w, &sid);
    assert_eq!(step(&w, &sid), "delivered");
    assert!(w.hosted.closed().is_empty());
}

#[test]
fn messages_sent_while_it_starts_go_in_once_each_and_in_order() {
    for on_machine in [false, true] {
        let w = World::new();
        let sid = starting(&w, on_machine);
        for text in ["and the footer", "then the sidebar"] {
            w.advance(40_000);
            w.send_to(&sid, text);
            all_in(&w, &sid, text);
            assert!(["starting", "start_hook"].contains(&step(&w, &sid).as_str()), "{}", step(&w, &sid));
        }
        w.advance(120_000);
        comes_up(&w, &sid);
        assert_eq!(sent(&w, &sid), [MSG, "and the footer", "then the sidebar"]);
        for text in [MSG, "and the footer", "then the sidebar"] {
            w.hosted_says(&sid, HostedEvent::Taken { text: text.into() });
        }
        assert!(!w.hub().read(|st| st.sessions.has_unread(&sid)));
        assert!(w.hosted.closed().is_empty());
    }
}

/// The same words sent three times are three messages: each goes in, none is lost, none doubled.
#[test]
fn the_same_words_sent_three_times_go_in_three_times() {
    let w = World::new();
    let sid = starting(&w, false);
    for _ in 0..2 {
        w.advance(30_000);
        w.send_to(&sid, MSG);
        all_in(&w, &sid, MSG);
    }
    comes_up(&w, &sid);
    w.advance(5_000);
    assert_eq!(sent(&w, &sid), [MSG, MSG, MSG]);
    for _ in 0..3 {
        w.hosted_says(&sid, HostedEvent::Taken { text: MSG.into() });
    }
    assert!(!w.hub().read(|st| st.sessions.has_unread(&sid)));
}

/// A message too long to go in while nothing reads: its host says so, and that's no sign it isn't reading either.
#[test]
fn a_long_message_that_doesnt_go_in_while_it_starts_is_never_called_not_reading() {
    let w = World::new();
    w.hosted.keep_inbox();
    w.hosted.slow_starts();
    let sid = started(&w, MSG);
    w.hosted_says(&sid, HostedEvent::NotReading);
    w.advance(5 * 60_000);
    assert_eq!(step(&w, &sid), "start_hook");
    assert!(w.hosted.closed().is_empty(), "{}", said(&sid));
    comes_up(&w, &sid);
    assert_eq!(step(&w, &sid), "received", "on its way in");
}

/// Cancel on a message a starting session has in its input: not said to be out while the session may yet read it.
#[test]
fn a_message_taken_back_while_it_starts_is_settled_once_its_up() {
    let w = World::new();
    let sid = starting(&w, false);
    w.hosted.answers_control("cancel_async_message", Err("no answer in 20 s".into()));
    let id = w.snapshot().last_yours(&sid)["msg_id"].as_str().unwrap().to_string();
    let _ = w.hub().cancel_send(&sid, MSG, &id);
    w.advance(5 * 60_000);
    assert!(w.snapshot().last_yours(&sid)["pending"].as_bool().unwrap_or(false), "{}", w.snapshot().last_yours(&sid));
    w.hosted.answers_control("cancel_async_message", Ok(serde_json::json!({ "cancelled": true })));
    comes_up(&w, &sid);
    w.advance(11_000);
    assert!(w.snapshot().last_yours(&sid)["pending"].is_null());
}

/// Up, then quiet: that one isn't reading, and is asked and started again as before, once.
#[test]
fn one_that_comes_up_and_goes_quiet_is_started_again_once_then_its_message_offers_a_choice() {
    for on_machine in [false, true] {
        let w = World::new();
        let sid = starting(&w, on_machine);
        w.advance(60_000);
        comes_up(&w, &sid);
        w.advance(45_000);
        assert_eq!(w.hosted.closed().len(), 1, "{}", said(&sid));
        // The new process starts slowly too: waited for.
        w.advance(5 * 60_000);
        assert_eq!(w.hosted.closed().len(), 1, "{}", said(&sid));
        // It comes up, and goes quiet again.
        comes_up(&w, &sid);
        all_in(&w, &sid, MSG);
        w.advance(60 * 60_000);
        assert_eq!(w.hosted.closed().len(), 1, "never twice for one message: {}", said(&sid));
        assert_eq!(sent(&w, &sid), [MSG, MSG], "once to each process");
        assert_eq!(step(&w, &sid), "stuck");
        assert!(said(&sid).contains("started again for it once already"), "{}", said(&sid));
        // The choice: started again, by you.
        w.hub().send_slow_again(&sid).unwrap();
        assert_eq!((w.hosted.closed().len(), sent(&w, &sid).len()), (2, 3));
    }
}

/// Its agent ending before it reads starts it again once, not each time for the same message.
#[test]
fn an_agent_that_keeps_ending_is_started_again_once_for_a_message() {
    let w = World::new();
    let sid = idle(&w);
    w.send_to(&sid, MSG);
    w.send_to(&sid, "and the footer");
    let launches = w.hosted.launched().len();
    let ends = || {
        w.hosted.exits(&sid);
        w.hosted_says(&sid, HostedEvent::Exited { code: Some(1), during_turn: false, last_words: String::new() });
        w.settle();
    };
    ends();
    assert_eq!(w.hosted.launched().len(), launches + 1);
    // It reads the first, and ends again before the second.
    w.hosted_says(&sid, HostedEvent::Taken { text: MSG.into() });
    ends();
    assert_eq!(w.hosted.launched().len(), launches + 1, "not a second time for the one it was started for");
    let last = w.snapshot().last_yours(&sid).clone();
    assert_eq!((last["text"].as_str(), last["unsent"].as_bool()), (Some("and the footer"), Some(true)), "{last}");
}

/// 2027-01-01 03:12 and 03:31: asked, and the Mac dozed during the 20 s.
#[test]
fn a_mac_that_sleeps_while_its_answer_is_waited_for_starts_nothing_again() {
    for (awake_before, asleep) in [(18_000, 20_000), (23_000, 20_000)] {
        let w = World::new();
        let sid = idle(&w);
        w.tick(false);
        w.send_to(&sid, MSG);
        all_in(&w, &sid, MSG);
        w.advance(awake_before);
        w.sleep_mac(asleep);
        // Awake 45 s at a time, as it dozes, slow at everything.
        for _ in 0..5 {
            w.advance(45_000);
            assert!(w.hosted.closed().is_empty(), "{}", said(&sid));
            w.sleep_mac(asleep);
        }
        // Awake for good, and still nothing: it isn't reading.
        w.advance(4 * 60_000);
        assert_eq!(w.hosted.closed().len(), 1, "{}", said(&sid));
    }
}

/// Kept in the log on this Mac, for finding out why: nothing else holds it once the process is gone.
#[test]
fn what_it_was_doing_is_kept_when_it_goes_quiet() {
    let w = World::new();
    let sid = idle(&w);
    w.hosted.was_doing("up; last said result 12 s ago; on its error output: cannot reach the sign-in");
    w.send_to(&sid, MSG);
    all_in(&w, &sid, MSG);
    w.advance(45_000);
    assert!(said(&sid).contains("what it was doing: up; last said result 12 s ago; on its error output: cannot reach the sign-in"), "{}", said(&sid));
}

/// Claude's service or its sign-in not answering: Claude Code reads its input all the same, so it's never started again.
#[test]
fn a_session_whose_service_doesnt_answer_is_left_to_its_own_tries() {
    let w = World::new();
    let sid = idle(&w);
    w.send_to(&sid, MSG);
    w.turn_starts(&sid);
    w.hosted_says(&sid, HostedEvent::Retrying(crate::logs::usage::Retry::new("unknown".into(), 1, 10, 0, true, 0)));
    w.send_to(&sid, "and the footer");
    w.advance(20 * 60_000);
    assert!(w.hosted.closed().is_empty(), "{}", said(&sid));
    assert_eq!(sent(&w, &sid).iter().filter(|t| *t == MSG || *t == "and the footer").count(), 2);
}

/// Waiting for its connection it shows as at work with no turn under way (#2126): one that answers Cue is left alone, one
/// that answers nothing is looked at like any other.
#[test]
fn one_waiting_for_its_connection_is_asked_like_an_idle_one() {
    for answers in [true, false] {
        let w = World::new();
        let sid = idle(&w);
        w.send_to(&sid, "first");
        w.turn_starts(&sid);
        w.net.is("", crate::reach::Reach::Offline);
        super::drops::gives_up(&w, &sid);
        assert!(w.hub().read(|st| st.sessions.get(&sid).is_some_and(|s| s.waits_for_link())));
        w.send_to(&sid, MSG);
        all_in(&w, &sid, MSG);
        w.advance(25_000);
        assert_eq!(w.hosted.asked_reading(&sid), 1, "no turn is under way: asked");
        if answers {
            w.hosted.answers_reading(&sid);
        }
        w.advance(60_000);
        assert_eq!(w.hosted.closed().len(), usize::from(!answers), "{}", said(&sid));
    }
}

#[test]
fn each_of_the_same_words_says_it_isnt_answering() {
    let w = World::new();
    let sid = starting(&w, false);
    w.send_to(&sid, MSG);
    all_in(&w, &sid, MSG);
    comes_up(&w, &sid);
    w.advance(45_000);
    comes_up(&w, &sid);
    w.advance(60_000);
    let yours: Vec<_> = w.snapshot().session(&sid)["thread"].as_array().unwrap().iter().filter(|e| e["role"] == "you").map(|e| e["step"].clone()).collect();
    assert_eq!(yours, ["stuck", "stuck"]);
    assert_eq!(w.hosted.closed().len(), 1);
}
