//! #2046: a session on an older build's cue-host on a machine, its connection dropped while its agent works. Such a
//! drop says nothing of the host there: it's made again, the session waits for it (reconnecting, with what you sent
//! kept), and nothing starts a second agent beside the one at work. Only when the machine says that host is gone is
//! the session said to have stopped. The older host is a stand-in on this Mac (a cue-host in this process, in a
//! folder of its own), reached through the tests' ssh (testing::FakeSsh) as `cue-host connect --only-running` would
//! reach it there; nothing reaches a real machine.

use super::hosts_tests::{echo, host, init, report, result, serve_on, spec, until_event};
use super::older_builds;
use super::running::Hosted;
use super::{HostedEvent, Start};
use crate::testing::{until, FakeClaude, FakeSsh, World};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

/// The machine: it lists one older build's folder, reaches that build's host (the stand-in on `sock`) unless the
/// file `gone` is there, says whether that host still runs by the same file, and does nothing for anything else.
fn machine(sock: &Path, gone: &Path) -> String {
    format!(
        r#"sock='{}'; gone='{}'
case "$1" in
  *"rm -rf"*) exit 0 ;;
  *"ls -d host/b-"*) printf 'host/b-00000000000000aa\nbin/b-00000000000000aa\n' ;;
  *"connect --only-running"*)
    [ -f "$gone" ] && {{ echo "no cue-host runs there" >&2; exit 1; }}
    exec perl -MIO::Socket::UNIX -e 'my $s = IO::Socket::UNIX->new(Peer => $ARGV[0]) or die "no host: $!\n"; my $k = fork; if (!$k) {{ while (sysread($s, my $b, 65536)) {{ syswrite(STDOUT, $b) }} exit 0 }} while (sysread(STDIN, my $b, 65536)) {{ syswrite($s, $b) }} kill "TERM", $k; exit 0' "$sock" ;;
  *host-runs*) if [ -f "$gone" ]; then echo host-gone; else echo host-runs; fi ;;
  *) exit 0 ;;
esac
"#,
        sock.display(),
        gone.display()
    )
}

/// The stand-in older host, serving in `dir`.
fn older_host(dir: &Path) -> PathBuf {
    let sock = dir.join("host.sock");
    serve_on(dir, &sock);
    sock
}

fn exited(seen: &[HostedEvent]) -> bool {
    seen.iter().any(|e| matches!(e, HostedEvent::Exited { .. }))
}

fn drain_events(rx: &Receiver<HostedEvent>) -> Vec<HostedEvent> {
    rx.try_iter().collect()
}

#[test]
fn a_dropped_link_to_an_older_host_on_a_machine_keeps_its_working_session_and_what_you_sent_until_it_is_back() {
    let _w = World::new();
    let ssh = FakeSsh::new();
    let p = host("olddrop");
    let sock = older_host(&p.home.parent().unwrap().join("m"));
    ssh.host("oldbox", &machine(&sock, &ssh.dir().join("gone")));
    let older = older_builds::find_there("oldbox", "oldbox", cue_host::proto::BUILD).unwrap();
    assert_eq!(older.len(), 1, "the older build's host there is found");
    let link = older[0].link.clone();
    let hosts = super::hosts_tests::cue_coming_back(&p);
    hosts.keep_older(older);
    let start = Start::fresh();
    let sid = start.session_id().to_string();
    let fake = FakeClaude::new().wait_for("go").say(init(&sid)).say(echo("go")).wait_for("kept").say(echo("kept")).say(result("done"));
    let (r, rx) = report();
    hosts.start_on(&link, &spec(&fake, start), r).unwrap();
    hosts.send(&sid, "go").unwrap();
    until_event(&rx, |e| matches!(e, HostedEvent::Taken { .. }));
    // The line to the machine drops while the agent works, and stays down a while.
    ssh.unplug("oldbox");
    link.drop_connection();
    until("the link is down", || !link.connected());
    assert_eq!(hosts.drain_now(), 1, "the older host is kept while it can't be asked");
    let seen = drain_events(&rx);
    assert!(!exited(&seen), "not said to have stopped: {seen:?}");
    assert!(hosts.running(&sid), "taken as running, so nothing starts a second agent under its id");
    hosts.send(&sid, "kept").expect("held for the link, not refused");
    assert!(!Hosted::connected(&hosts, &sid), "shown as reconnecting");
    assert!(hosts.holding(&sid), "what you sent is kept");
    // The line is back: the link is made again, and what was kept goes, once.
    ssh.host("oldbox", &machine(&sock, &ssh.dir().join("gone")));
    until("the link is back", || link.connected());
    let rest = until_event(&rx, |e| matches!(e, HostedEvent::TurnEnded { .. }));
    assert!(!exited(&rest), "{rest:?}");
    assert_eq!(fake.heard().iter().filter(|v| v["message"]["content"] == "kept").count(), 1, "what was kept got there once");
    assert!(hosts.running(&sid));
    hosts.close(&sid);
}

/// Cue updated while the machine was away (#2122): its older host isn't taken for none, so it's looked for again and found.
#[test]
fn an_older_host_on_a_machine_that_doesnt_answer_yet_is_found_once_it_does() {
    let _w = World::new();
    let ssh = FakeSsh::new();
    let p = host("oldlate");
    let sock = older_host(&p.home.parent().unwrap().join("m"));
    ssh.host("latebox", &machine(&sock, &ssh.dir().join("gone")));
    crate::machines::add("latebox", "").unwrap();
    ssh.unplug("latebox");
    let on = super::on_machines::OnMachines::default();
    assert!(on.older("latebox").is_err(), "nobody knows what runs there");
    ssh.host("latebox", &machine(&sock, &ssh.dir().join("gone")));
    assert_eq!(on.older("latebox").map(|o| o.len()), Ok(1));
    assert_eq!(on.older("latebox").map(|o| o.len()), Ok(0), "once found, it's kept: not looked for again");
}

#[test]
fn an_older_host_the_machine_says_is_gone_has_its_session_said_stopped_and_a_new_start_is_safe() {
    let _w = World::new();
    let ssh = FakeSsh::new();
    let p = host("oldgone");
    let sock = older_host(&p.home.parent().unwrap().join("m"));
    let gone = ssh.dir().join("gone");
    ssh.host("oldbox", &machine(&sock, &gone));
    let older = older_builds::find_there("oldbox", "oldbox", cue_host::proto::BUILD).unwrap();
    let link = older[0].link.clone();
    let hosts = super::hosts_tests::cue_coming_back(&p);
    hosts.keep_older(older);
    let start = Start::fresh();
    let sid = start.session_id().to_string();
    let fake = FakeClaude::new().wait_for("go").say(init(&sid)).say(echo("go")).wait_for("never");
    let (r, rx) = report();
    hosts.start_on(&link, &spec(&fake, start), r).unwrap();
    hosts.send(&sid, "go").unwrap();
    until_event(&rx, |e| matches!(e, HostedEvent::Taken { .. }));
    // Its host there is gone (the machine answers, and says so).
    std::fs::write(&gone, "").unwrap();
    link.drop_connection();
    until("the link is down", || !link.connected());
    hosts.send(&sid, "lost").expect("held for the link");
    assert_eq!(hosts.drain_now(), 0, "the gone host is let go");
    let seen = until_event(&rx, |e| matches!(e, HostedEvent::Exited { .. }));
    assert!(seen.iter().any(|e| matches!(e, HostedEvent::NotTaken { text, .. } if text == "lost")), "what was held is said not taken: {seen:?}");
    assert!(!hosts.running(&sid), "shown as stopped: your next message starts it again");
    assert!(!hosts.keeps_inbox(&sid), "no older host holds it any more: a new start goes to this build's host");
    // The stand-in's agent, ended here (a real host that's gone took it with it).
    let left = super::host_link::HostLink::existing(sock.parent().unwrap().to_path_buf()).unwrap();
    let _ = left.request(serde_json::json!({ "op": "close", "session": sid }));
    left.shut();
}
