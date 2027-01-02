//! A host that never answers while its connection stays up (#1790): a message Cue writes then got no answer and was
//! held "for the connection" for good, as only a dropped connection sent what was held again, and this one never
//! dropped. Now a request the host never read (no answer to it, nor to one after it) ends the connection, it's made
//! again, and what was held goes.
//! A real host (in this process) behind a relay of the test's own that can swallow what Cue writes, and the stand-in
//! Claude (testing::FakeClaude).

use super::host_link::set_answer_within;
use super::hosts_tests::{cue_coming_back, echo, heard_times, init, place, report, result, serve_on, spec, until_logged};
use super::running::Hosted;
use super::Start;
use crate::testing::{until, FakeClaude};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// What the test does to the relay's connections: while `swallow` is set what Cue writes is dropped (the host never
/// sees it, so never answers), with the connection left up. What the host says always goes on to Cue.
#[derive(Clone, Default)]
struct Relay {
    swallow: Arc<AtomicBool>,
}

impl Relay {
    /// A relay at `at` to the host on `to`.
    fn at(at: &Path, to: &Path) -> Relay {
        let relay = Relay::default();
        let listener = UnixListener::bind(at).unwrap();
        let (to, me) = (to.to_path_buf(), relay.clone());
        std::thread::spawn(move || {
            for cue in listener.incoming().flatten() {
                let Ok(host) = UnixStream::connect(&to) else { continue };
                let (mut to_host, back, mut to_cue) = (host.try_clone().unwrap(), host, cue.try_clone().unwrap());
                let ahead = me.clone();
                std::thread::spawn(move || {
                    let mut lines = BufReader::new(cue);
                    let mut line = String::new();
                    while lines.read_line(&mut line).is_ok_and(|n| n > 0) {
                        if !ahead.swallow.load(Ordering::SeqCst) && to_host.write_all(line.as_bytes()).is_err() {
                            break;
                        }
                        line.clear();
                    }
                    let _ = to_host.shutdown(std::net::Shutdown::Both);
                });
                std::thread::spawn(move || {
                    let mut back = back;
                    let _ = std::io::copy(&mut back, &mut to_cue);
                    let _ = to_cue.shutdown(std::net::Shutdown::Both);
                });
            }
        });
        relay
    }
}

/// A host in a place of its own, behind a relay: the place, Cue's hosted sessions through it, and the relay.
fn behind_relay(name: &str) -> (super::hosts_tests::Place, Arc<super::hosts::Hosts>, Relay) {
    let p = place(name);
    std::fs::create_dir_all(&p.home).unwrap();
    let real = p.home.join("real.sock");
    serve_on(&p.home, &real);
    let relay = Relay::at(&p.home.join("host.sock"), &real);
    let hosts = Arc::new(cue_coming_back(&p));
    (p, hosts, relay)
}

/// "go", held while it wasn't answered, gets there once what Cue writes gets through again: made again on its own.
fn gets_there_once(hosts: &super::hosts::Hosts, relay: &Relay, fake: &FakeClaude, sid: &str) {
    assert!(hosts.holding(sid), "held: no answer came");
    assert_eq!(heard_times(fake, "go"), 0, "not there");
    relay.swallow.store(false, Ordering::SeqCst);
    until("the held message gets there", || heard_times(fake, "go") == 1);
    until("nothing held now", || !hosts.holding(sid));
    assert!(hosts.connected(), "connected again");
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(heard_times(fake, "go"), 1, "once");
    hosts.close(sid);
}

#[test]
fn a_message_the_host_never_answers_gets_there_once_its_connection_is_made_again() {
    let (_p, hosts, relay) = behind_relay("mute");
    let start = Start::fresh();
    let sid = start.session_id().to_string();
    let fake = FakeClaude::new().wait_for("go").say(init(&sid)).say(echo("go")).say(result("done"));
    let (r, _rx) = report();
    hosts.start(&spec(&fake, start), r).unwrap();
    // The host goes quiet with the connection up: the message's write is never answered.
    set_answer_within(500);
    relay.swallow.store(true, Ordering::SeqCst);
    hosts.send(&sid, "go").expect("held, not refused");
    gets_there_once(&hosts, &relay, &fake, &sid);
}

/// A record of the session's comes in just after "go" was asked, and no answer after. A record is no sign the host
/// read "go" (only an answer to it, or to a request after it, is), so the connection is made again all the same.
/// Any line after the asking once kept the connection as it was, and "go" held for good: under load in the full run,
/// the record of the start's own write came a moment after the test's message was asked (the release run's failure:
/// the host sends a session's records and its answers from threads of their own, so a record can trail its answer).
#[test]
fn a_message_the_host_never_answers_gets_there_though_its_session_says_something_after_it() {
    let (p, hosts, relay) = behind_relay("late");
    let start = Start::fresh();
    let sid = start.session_id().to_string();
    let fake = FakeClaude::new().wait_for("ready").pause_ms(150).complain("still here").wait_for("go").say(init(&sid)).say(echo("go")).say(result("done"));
    let (r, _rx) = report();
    hosts.start(&spec(&fake, start), r).unwrap();
    hosts.send(&sid, "ready").expect("ready goes");
    until_logged(&p, &sid, "ready");
    set_answer_within(500);
    relay.swallow.store(true, Ordering::SeqCst);
    hosts.send(&sid, "go").expect("held, not refused");
    until_logged(&p, &sid, "still here");
    gets_there_once(&hosts, &relay, &fake, &sid);
}

/// Cue started again with its host not answering just then (#2203): a session at work there isn't taken for one that
/// stopped and started a second time. A try to start it says it may be running; once the host answers, it's found.
#[test]
fn a_running_session_whose_host_cant_be_asked_is_never_started_again_and_is_found_once_it_can() {
    let (p, before, relay) = behind_relay("asked");
    let start = Start::fresh();
    let sid = start.session_id().to_string();
    let fake = FakeClaude::new().wait_for("go").say(init(&sid)).say(echo("go")).wait_for("and then").say(result("done"));
    let (r, _rx) = report();
    let first = spec(&fake, start);
    before.start(&first, r).unwrap();
    before.send(&sid, "go").unwrap();
    until("it works", || heard_times(&fake, "go") == 1);
    before.close_all();
    drop(before);
    let hosts = cue_coming_back(&p);
    assert!(!hosts.running(&sid), "not picked up yet");
    let again = || super::Spec { start: Start::Resume(sid.clone()), ..first.clone() };
    set_answer_within(300);
    relay.swallow.store(true, Ordering::SeqCst);
    for _ in 0..2 {
        let (r, _rx) = report();
        let why = hosts.start(&again(), r).expect_err("its host can't be asked");
        assert!(super::may_still_run(&why), "{why}");
    }
    relay.swallow.store(false, Ordering::SeqCst);
    until("its host is asked again", || {
        let (r, _rx) = report();
        hosts.start(&again(), r).map_err(|why| assert!(super::may_still_run(&why), "{why}")).is_ok()
    });
    assert!(hosts.in_turn(&sid), "the one at work, as it was");
    hosts.send(&sid, "and then").unwrap();
    until("it goes to that one", || heard_times(&fake, "and then") == 1);
    hosts.close(&sid);
}

/// What a failed start says tells a session that may be running from one that won't start.
#[test]
fn a_start_that_failed_says_whether_the_session_may_be_running() {
    let may = ["3e2c-71fb is already running", "Cue is reconnecting to cue-host", "Cue lost its connection to cue-host", "cue-host didn't answer", "cue-host on box didn't answer (Cue is reconnecting to cue-host)"];
    for why in may {
        assert!(super::may_still_run(why), "{why}");
    }
    for why in ["claude: not found", "Claude Code exited: connection refused", "Too many open files (os error 24)", "/srv/app isn't a folder there"] {
        assert!(!super::may_still_run(why), "{why}");
    }
}
