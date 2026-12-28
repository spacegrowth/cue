//! A connection to cue-host that works, only slowly, or that lost an answer (#2039): the wait for an answer starts once
//! the request is written, so a large message still crossing is never cut off; and "it read it" is told to the host
//! again until the host has it, so a message already read isn't handed to the session's next start.
//! A real host (in this process) behind a relay of the test's own.

use super::host_link::set_answer_within;
use super::hosts_tests::{cue_coming_back, echo, heard_times, init, place, report, result, serve_on, spec, Place};
use super::running::Hosted;
use super::{Hosts, Start};
use crate::testing::{until, FakeClaude};
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// While `trickle` is set what Cue writes crosses 512 bytes each 10 ms (50 KB a second at most); while `mute`, what the
/// host says is lost. `made`: connections Cue made.
#[derive(Clone, Default)]
struct Relay {
    trickle: Arc<AtomicBool>,
    mute: Arc<AtomicBool>,
    made: Arc<AtomicUsize>,
}

impl Relay {
    fn at(at: &Path, to: &Path) -> Relay {
        let relay = Relay::default();
        let listener = UnixListener::bind(at).unwrap();
        let (to, me) = (to.to_path_buf(), relay.clone());
        std::thread::spawn(move || {
            for cue in listener.incoming().flatten() {
                let Ok(host) = UnixStream::connect(&to) else { continue };
                me.made.fetch_add(1, Ordering::SeqCst);
                let (host2, cue2) = (host.try_clone().unwrap(), cue.try_clone().unwrap());
                let (ahead, behind) = (me.clone(), me.clone());
                std::thread::spawn(move || pass(cue, host, |_| {
                    if ahead.trickle.load(Ordering::SeqCst) {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    true
                }));
                std::thread::spawn(move || pass(host2, cue2, |_| !behind.mute.load(Ordering::SeqCst)));
            }
        });
        relay
    }
}

/// What `from` says, on to `to` in pieces, each only when `lets` says so.
fn pass(mut from: UnixStream, mut to: UnixStream, lets: impl Fn(usize) -> bool) {
    let mut buf = [0u8; 512];
    while let Ok(n) = from.read(&mut buf) {
        if n == 0 || (lets(n) && to.write_all(&buf[..n]).is_err()) {
            break;
        }
    }
    let _ = to.shutdown(std::net::Shutdown::Both);
}

fn behind(name: &str) -> (Place, Arc<Hosts>, Relay) {
    let p = place(name);
    std::fs::create_dir_all(&p.home).unwrap();
    let real = p.home.join("real.sock");
    serve_on(&p.home, &real);
    let relay = Relay::at(&p.home.join("host.sock"), &real);
    let hosts = Arc::new(cue_coming_back(&p));
    (p, hosts, relay)
}

#[test]
fn a_large_message_still_crossing_a_slow_line_isnt_cut_off_and_gets_there_once() {
    let (_p, hosts, relay) = behind("slowbig");
    let start = Start::fresh();
    let sid = start.session_id().to_string();
    // About 120 KB (its line, and its words again for the inbox): over 2.4 s to cross, against a wait of 1 s.
    let big = format!("go {}", "x".repeat(60_000));
    let fake = FakeClaude::new().wait_for("go").say(init(&sid)).say(echo("go")).say(result("done"));
    let (r, _rx) = report();
    hosts.start(&spec(&fake, start), r).unwrap();
    let made = relay.made.load(Ordering::SeqCst);
    set_answer_within(1000);
    relay.trickle.store(true, Ordering::SeqCst);
    hosts.send(&sid, &big).expect("sent");
    assert!(!hosts.holding(&sid), "all of it went, not held for a connection taken for dead");
    until("it gets there", || heard_times(&fake, &big) >= 1);
    until("answered: nothing of it is held", || !hosts.holding(&sid));
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(heard_times(&fake, &big), 1, "once");
    assert_eq!(relay.made.load(Ordering::SeqCst), made, "on the one connection");
    hosts.close(&sid);
}

/// Session `sid` started, with `text` handed to it and read.
fn read_one(hosts: &Hosts, sid: &str, start: Start, text: &str) -> FakeClaude {
    let fake = FakeClaude::new().wait_for(text).say(init(sid)).say(echo(text)).say(result("done"));
    let (r, _rx) = report();
    hosts.start(&spec(&fake, start), r).unwrap();
    hosts.send(sid, text).expect("sent");
    until("it read it", || heard_times(&fake, text) == 1);
    fake
}

#[test]
fn it_read_it_is_told_again_once_the_connection_is_back() {
    let (_p, hosts, relay) = behind("tookdown");
    let start = Start::fresh();
    let sid = start.session_id().to_string();
    let _fake = read_one(&hosts, &sid, start, "first message");
    // The connection drops as Cue says it was read.
    let made = relay.made.load(Ordering::SeqCst);
    hosts.drop_connection();
    until("dropped", || !hosts.connected());
    hosts.took(&sid, Some("first message"));
    assert!(!hosts.holding(&sid), "no message of yours waits for the connection");
    until("made again", || relay.made.load(Ordering::SeqCst) > made && hosts.connected());
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(hosts.empty_inbox(&sid), 0, "told again: nothing it read is left for its next start");
    hosts.close(&sid);
}

#[test]
fn it_read_it_told_twice_never_lets_go_of_a_message_not_read_yet() {
    let (_p, hosts, relay) = behind("tooktwice");
    let start = Start::fresh();
    let sid = start.session_id().to_string();
    let _fake = read_one(&hosts, &sid, start, "first message");
    hosts.send(&sid, "second message").expect("sent");
    // The host hears that the first was read, but its answer is lost: Cue tells it again once the connection is back.
    set_answer_within(300);
    let made = relay.made.load(Ordering::SeqCst);
    relay.mute.store(true, Ordering::SeqCst);
    hosts.took(&sid, Some("first message"));
    relay.mute.store(false, Ordering::SeqCst);
    until("made again", || relay.made.load(Ordering::SeqCst) > made && hosts.connected());
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(hosts.empty_inbox(&sid), 1, "the second, not read, is still there for a next start");
    hosts.close(&sid);
}

/// Asked on the input its messages go in by, a session's answer comes back as it says it; it isn't asked at all while
/// the connection is down.
#[test]
fn whether_it_reads_its_input_is_asked_on_that_input_and_never_over_a_connection_thats_down() {
    let (_p, hosts, relay) = behind("askreading");
    let start = Start::fresh();
    let sid = start.session_id().to_string();
    let fake = FakeClaude::new().answer_control("mcp_status", 0, serde_json::json!({ "mcpServers": [] }));
    let (r, _rx) = report();
    hosts.start(&spec(&fake, start), r).unwrap();
    let answer = Hosted::ask_reading(&*hosts, &sid).expect("asked");
    assert!(answer.recv_timeout(Duration::from_secs(10)).expect("answered").is_ok());
    let made = relay.made.load(Ordering::SeqCst);
    hosts.drop_connection();
    until("dropped", || !Hosted::connected(&*hosts, &sid));
    assert!(Hosted::ask_reading(&*hosts, &sid).is_err());
    until("made again", || relay.made.load(Ordering::SeqCst) > made && Hosted::connected(&*hosts, &sid));
    hosts.close(&sid);
}
