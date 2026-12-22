//! The typing gate's turns and a message's delivery (hub/send.rs).

use super::*;

/// Wait (up to 10s) until `n` messages wait in the gate's line: a test spawns the next only once the one before
/// has queued, not after a fixed time a loaded run can outlast (#1695).
fn line_holds(gate: &Gate, n: usize) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while gate.in_line(|l| l.len()) != n {
        assert!(std::time::Instant::now() < end, "{n} waiting in line");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn a_message_waits_its_turn_but_not_for_good() {
    let gate = std::sync::Arc::new(Gate::default());
    assert!(wait_turn(&gate, true).is_ok(), "free: at once");
    // Held 300ms by the one before: it gets its turn, not before that one let go. It asks only once the one
    // before has the turn (#1690: a 50ms head start lost the race under load, and it found the gate free).
    let (g2, (has_it, took)) = (gate.clone(), std::sync::mpsc::channel());
    let held = std::thread::spawn(move || { let _g = wait_turn(&g2, true).unwrap(); has_it.send(std::time::Instant::now()).unwrap(); std::thread::sleep(std::time::Duration::from_millis(300)); });
    let held_since = took.recv().unwrap();
    assert!(wait_turn(&gate, true).is_ok());
    assert!(held_since.elapsed() >= std::time::Duration::from_millis(300), "it waited until the one before let go");
    held.join().unwrap();
}

/// #1125: messages waiting for the gate get it in the order they came, never the one that looked first after it
/// was let go; and while any waits, a try that never waits (turn_if_free) doesn't slip in ahead of them.
#[test]
fn messages_waiting_their_turn_go_in_the_order_they_came() {
    let gate = std::sync::Arc::new(Gate::default());
    let order = std::sync::Arc::new(Mutex::new(Vec::new()));
    let first = wait_turn(&gate, true).unwrap();
    // Each holds its turn until the test lets it go, and the next comes only once the one before is in line
    // (#1695: fixed 40ms and 20ms waits, and a loaded run could see them all done before it looked).
    let (mut waiting, mut go) = (vec![], vec![]);
    for n in 0..6 {
        let (g, o, (let_go, held)) = (gate.clone(), order.clone(), std::sync::mpsc::channel::<()>());
        waiting.push(std::thread::spawn(move || {
            let _turn = wait_turn(&g, true).unwrap();
            o.lock().unwrap().push(n);
            let _ = held.recv();
        }));
        go.push(let_go);
        line_holds(&gate, n + 1);
    }
    drop(first);
    // The first in line has it; the rest still wait: no try slips in ahead of them, even with the gate let go.
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while order.lock().unwrap().is_empty() {
        assert!(std::time::Instant::now() < end, "the first in line gets its turn");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(turn_if_free(&gate).is_none(), "others wait: no slipping in");
    let lone = Gate::default();
    lone.in_line(|l| l.push_back((99, true)));
    assert!(turn_if_free(&lone).is_none(), "one waiting, the gate itself free: still no slipping in");
    for (t, let_go) in waiting.into_iter().zip(go) {
        drop(let_go);
        t.join().unwrap();
    }
    assert_eq!(*order.lock().unwrap(), [0, 1, 2, 3, 4, 5]);
    assert!(turn_if_free(&gate).is_some(), "free again once all went");
}

/// #1344: a message of yours waiting goes ahead of Cue's waiting, and yours keep their order among themselves.
#[test]
fn yours_go_ahead_of_cues_waiting() {
    let gate = std::sync::Arc::new(Gate::default());
    let order = std::sync::Arc::new(Mutex::new(Vec::new()));
    let first = wait_turn(&gate, true).unwrap();
    let mut waiting = vec![];
    // Each comes once the one before is in line (#1695: not a fixed 40ms).
    for (i, (n, yours)) in [("cue1", false), ("cue2", false), ("you1", true), ("cue3", false), ("you2", true)].into_iter().enumerate() {
        let (g, o) = (gate.clone(), order.clone());
        waiting.push(std::thread::spawn(move || {
            let _turn = wait_turn(&g, yours).unwrap();
            o.lock().unwrap().push(n);
        }));
        line_holds(&gate, i + 1);
    }
    drop(first);
    for t in waiting {
        t.join().unwrap();
    }
    assert_eq!(*order.lock().unwrap(), ["you1", "you2", "cue1", "cue2", "cue3"]);
}

/// #1344: a message behind one that is starting its session again waits on, past TURN_WAIT; behind one that
/// isn't, it fails as before. Both threads read one frozen fake clock, which the holder moves past TURN_WAIT.
#[test]
fn a_message_behind_a_start_waits_on() {
    let held_for = |starting: bool| {
        let gate = std::sync::Arc::new(Gate::default());
        let fake = crate::clock::fake::Fake::frozen(1_000_000);
        let (g2, f2) = (gate.clone(), fake.clone());
        let (held, release) = std::sync::mpsc::channel::<()>();
        let (answered, its_answer) = std::sync::mpsc::channel::<()>();
        // The clock moves only once the message is in line (its wait began on the clock as it was); behind a
        // stuck one, the turn is held until the message has its answer (#1695: a fixed 50ms, then 300ms, and a
        // loaded run asked late, or got the turn as it was let go).
        let holder = std::thread::spawn(move || {
            let _turn = wait_turn(&g2, true).unwrap();
            let _starting = starting.then(|| g2.starting());
            held.send(()).unwrap();
            line_holds(&g2, 1);
            f2.advance(TURN_WAIT_MS + 15_000);
            if starting {
                std::thread::sleep(std::time::Duration::from_millis(300));
            } else {
                let _ = its_answer.recv_timeout(std::time::Duration::from_secs(60));
            }
        });
        release.recv().unwrap();
        fake.install();
        let got = wait_turn(&gate, true).is_ok();
        let _ = answered.send(());
        let waited = mono_ms();
        crate::clock::fake::Fake::uninstall();
        holder.join().unwrap();
        assert!(!gate.starting.load(std::sync::atomic::Ordering::SeqCst), "no longer starting once dropped");
        (got, waited)
    };
    let (got, waited) = held_for(true);
    assert!(got && waited > TURN_WAIT_MS, "waited {waited}ms and got its turn");
    assert!(!held_for(false).0, "behind a stuck one (not starting) it still fails");
}

#[test]
fn a_log_is_read_only_where_it_is_on_this_mac() {
    let here = Origin { harness: "claude".into(), transcript_path: "/Users/me/.claude/projects/x/a.jsonl".into(), ..Default::default() };
    assert_eq!(log_here(&here), Some("/Users/me/.claude/projects/x/a.jsonl"));
    let mirrored = crate::server::cue_dir().join("machines").join("box").join("a.jsonl").to_string_lossy().into_owned();
    let on_machine = Origin { machine: "box".into(), transcript_path: mirrored.clone(), ..here.clone() };
    assert_eq!(log_here(&on_machine), Some(mirrored.as_str()), "a machine's log, copied here");
    let remote = Origin { machine: "box".into(), transcript_path: "/home/me/.claude/projects/x/a.jsonl".into(), ..here.clone() };
    assert_eq!(log_here(&remote), None, "the machine's own path: never touched from here");
    assert_eq!(log_here(&Origin { harness: "pi".into(), ..here.clone() }), None);
    assert_eq!(log_here(&Origin { transcript_path: String::new(), ..here }), None);
    assert_eq!(command_before(&remote, "/compact"), None);
}

#[test]
fn the_delivery_record_starts_with_where_it_was_typed() {
    assert_eq!(delivery_step("tmux pane %3", true), "typed via tmux pane %3; taken: it started a turn");
    assert_eq!(delivery_step("iTerm session", false), "typed via iTerm session");
}

#[test]
fn a_message_sent_while_it_works_is_kept_in_cue_until_taken_back() {
    let dir = std::env::temp_dir().join(format!("cue-held-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let _g = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::env::set_var("CUE_HOME", &dir);
    crate::db::reset();
    // Settings → Chat: kept till its turn ends (#1868: else it goes in at its next step).
    crate::config::set("send.busy", serde_json::json!("turn")).unwrap();
    // No terminal to type into: anything typed would fail, so a pass means nothing was typed.
    let origin = Origin { session_id: "s5".into(), harness: "claude".into(), ..Default::default() };
    let hub = Hub::new(None);
    hub.event(origin, "active", "refactor the router".into(), vec![], "");
    assert!(hub.send_to_session("s5", "also keep the old session", &[], false).unwrap().starts_with("kept in Cue"));
    hub.send_to_session("s5", "and run the tests", &[], false).unwrap();
    let held = |h: &Hub| h.read(|st| st.sessions.held("s5"));
    assert_eq!(held(&hub).map(|e| e.text), Some("also keep the old session\n\nand run the tests".into()), "one kept message, the second after the first");
    assert!(hub.read(|st| st.sessions.thread("s5")).iter().all(|e| e.role != "you" || e.text == "refactor the router"), "not in the chat as sent");
    // Esc / Edit: back to you, and nothing kept any more.
    assert_eq!(hub.unhold("s5").map(|e| e.text), Some("also keep the old session\n\nand run the tests".into()));
    assert!(held(&hub).is_none() && hub.unhold("s5").is_none());
    std::env::remove_var("CUE_HOME");
    let _ = std::fs::remove_dir_all(&dir);
}
