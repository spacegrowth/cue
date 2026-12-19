//! Cue's connection to cue-host (crates host/: the program that keeps hosted agents running across Cue restarts):
//! each request answered under its own id (one session's in the order they were sent; another session's never waits
//! behind them), and each attached session's records handed to its route as they come.
//! A connection that drops is made again (the host started again if it's gone), with a pause that grows from 1 s
//! to 30 s; `on_back` is told, so the sessions attach again after what they've read and send what was held for them
//! (remote.rs). A request that fails says whether the host refused it or it never got an answer (`Failed`). A link
//! to an older host (`existing`: one Cue lets finish what it runs, never starts) isn't made again.

use super::conn::{Conn, Dial};
use cue_host::proto::{Event, FromHost};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

/// How long a request waits for its answer (a close waits for its child: a few seconds at most).
const ANSWER_WITHIN: Duration = Duration::from_secs(20);

/// `ANSWER_WITHIN`, or this test thread's shorter one (`set_answer_within`).
fn answer_within() -> Duration {
    #[cfg(test)]
    if let Some(ms) = TEST_ANSWER.with(|w| w.get()) {
        return Duration::from_millis(ms);
    }
    ANSWER_WITHIN
}

/// Milliseconds on the real forward-only clock, the same on every thread (a test's fake clock is its own thread's):
/// when the host last said anything, against when a request was asked.
fn wall_mono() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64
}

#[cfg(test)]
thread_local! {
    static TEST_ANSWER: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

/// This test thread's requests wait `ms` for their answer, so a host that never answers is quick to test.
#[cfg(test)]
pub fn set_answer_within(ms: u64) {
    TEST_ANSWER.with(|w| w.set(Some(ms)));
}
/// Pauses between tries to reach a host that's gone.
const RETRY_FIRST: Duration = Duration::from_secs(1);
const RETRY_MOST: Duration = Duration::from_secs(30);

/// Where a session's records go: called on the connection's own thread, in order.
pub type Route = Arc<dyn Fn(Event) + Send + Sync>;

/// Why a request got no result.
#[derive(Debug, PartialEq)]
pub enum Failed {
    /// It didn't get there, or its answer didn't come back: the connection was down, dropped, or the host didn't
    /// answer in time. Whether the host acted on it isn't known.
    Unreachable(String),
    /// The host answered no.
    Refused(String),
}

impl std::fmt::Display for Failed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failed::Unreachable(e) | Failed::Refused(e) => f.write_str(e),
        }
    }
}

pub struct HostLink {
    /// Where the host is, and how a connection to it is made.
    dial: Dial,
    /// To the thread that writes the connection's lines, while there is one (`write_lines`). No request writes the
    /// connection itself: a write waits when the host is slow to read, and the lock a request held over it once kept
    /// every other session's requests behind it for minutes.
    out: Mutex<Option<Sender<String>>>,
    /// How many connections it has made.
    opened: AtomicU64,
    /// Ends the connection there is.
    end: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
    waiting: Mutex<HashMap<u64, Sender<Result<Value, Failed>>>>,
    routes: Mutex<HashMap<String, Route>>,
    next: AtomicU64,
    connected: AtomicBool,
    /// Making the connection again (one at a time).
    retrying: AtomicBool,
    /// Done with: a connection that drops isn't made again (Restart cue-host, or a host being let go).
    shut: AtomicBool,
    /// Told once a dropped connection is made again.
    on_back: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
    /// The host's key once it has taken it (host_key.rs), given again on each new connection.
    key: Mutex<Option<String>>,
    /// When the host last said anything (mono ms): an answer or a record (`unanswered`).
    heard: AtomicU64,
}

impl HostLink {
    /// A link to the host in `home` on this Mac, connected now (starting the host if it isn't running).
    pub fn connect(home: PathBuf, serve: Vec<String>) -> Result<Arc<HostLink>, String> {
        HostLink::over(Dial::Local { home, serve })
    }

    /// A link to the host `dial` reaches, connected now.
    pub fn over(dial: Dial) -> Result<Arc<HostLink>, String> {
        let link = Arc::new(HostLink { dial, out: Mutex::new(None), opened: AtomicU64::new(0), end: Mutex::new(None), waiting: Mutex::default(), routes: Mutex::default(), next: AtomicU64::new(1), connected: AtomicBool::new(false), retrying: AtomicBool::new(false), shut: AtomicBool::new(false), on_back: Mutex::new(None), key: Mutex::new(None), heard: AtomicU64::new(0) });
        link.open().map_err(|e| format!("couldn't reach cue-host: {e}"))?;
        Ok(link)
    }

    /// A link to a host already running in `home`, never starting one, and not made again once it drops.
    pub fn existing(home: PathBuf) -> Result<Arc<HostLink>, String> {
        HostLink::connect(home, vec![])
    }

    /// Where the host it reaches lives.
    pub fn home(&self) -> &std::path::Path {
        self.dial.home()
    }

    /// Done with it: the connection closed, and not made again.
    pub fn shut(&self) {
        self.shut.store(true, Ordering::SeqCst);
        self.end_connection();
    }

    fn end_connection(&self) {
        if let Some(end) = crate::locking::lock(&self.end, "cue-host link: end").as_ref() {
            end();
        }
    }

    /// Who to tell when a dropped connection is back.
    pub fn on_back(&self, f: impl Fn() + Send + Sync + 'static) {
        *crate::locking::lock(&self.on_back, "cue-host link: on back") = Some(Box::new(f));
    }

    pub fn connected(&self) -> bool {
        self.connected.load(Ordering::SeqCst)
    }

    /// Whether a dropped connection is made again: not for one Cue is done with, nor for an older host's.
    pub fn comes_back(&self) -> bool {
        self.dial.comes_back() && !self.shut.load(Ordering::SeqCst)
    }

    /// The connection dropped as a network drop would drop it (and made again, unless it's done with).
    #[cfg(test)]
    pub fn drop_connection(&self) {
        self.end_connection();
    }

    fn open(self: &Arc<Self>) -> std::io::Result<()> {
        let Conn { read: input, write, end } = self.dial.open()?;
        let (lines, to_write) = channel::<String>();
        *crate::locking::lock(&self.out, "cue-host link: out") = Some(lines);
        *crate::locking::lock(&self.end, "cue-host link: end") = Some(end);
        self.connected.store(true, Ordering::SeqCst);
        let me = Arc::downgrade(self);
        let nth = self.opened.fetch_add(1, Ordering::SeqCst) + 1;
        std::thread::spawn(move || write_lines(me, nth, write, to_write));
        let me = Arc::downgrade(self);
        std::thread::spawn(move || read(me, input));
        self.give_key();
        // Dropped while the key was given: not back yet.
        if !self.connected() {
            return Err(std::io::Error::other("the connection dropped as it was made"));
        }
        Ok(())
    }

    /// The host's key given on this connection, so the host takes Cue's starts, writes, closes and forgets: the one
    /// kept for it, or, for a host with none yet, a new one that claims it. A host from before keys doesn't know the
    /// request and takes everything as before. One that refuses Cue's key refuses those requests too: said loudly.
    fn give_key(&self) {
        let home = self.home().display().to_string();
        let keyed = match self.try_request(json!({ "op": "hello", "version": cue_host::proto::VERSION })) {
            Ok(h) => h["keyed"].as_bool() == Some(true),
            Err(e) => {
                eprintln!("cue: cue-host at {home} didn't say hello ({e})");
                return;
            }
        };
        let held = crate::locking::lock(&self.key, "cue-host link: key").clone();
        let kept = || held.clone().or_else(|| super::host_key::load(&home));
        let (key, fresh) = if keyed {
            match kept() {
                Some(k) => (k, false),
                None => {
                    eprintln!("cue: cue-host at {home} won't take Cue's key: something else claimed it (Cue has none for it); it can't start, write to or close sessions there");
                    return;
                }
            }
        } else {
            (super::host_key::new_key(), true)
        };
        match self.try_request(json!({ "op": "key", "key": key })) {
            Ok(_) => self.took(&home, key, fresh),
            // From before keys: it takes everything without one.
            Err(Failed::Refused(e)) if e.starts_with("not a request") => {}
            Err(Failed::Refused(e)) => {
                // Claimed meanwhile by another connection of Cue's own: the key it kept.
                let ours = if fresh { kept().filter(|k| self.try_request(json!({ "op": "key", "key": k })).is_ok()) } else { None };
                match ours {
                    Some(k) => self.took(&home, k, false),
                    None => eprintln!("cue: cue-host at {home} won't take Cue's key: something else claimed it ({e}); it can't start, write to or close sessions there"),
                }
            }
            Err(Failed::Unreachable(e)) => eprintln!("cue: couldn't give cue-host at {home} its key ({e})"),
        }
    }

    /// The host took `key`: held for the next connection, and kept for the next Cue when it's new.
    fn took(&self, home: &str, key: String, fresh: bool) {
        if fresh {
            if let Err(e) = super::host_key::store(home, &key) {
                eprintln!("cue: couldn't keep the key for cue-host at {home} ({e}): a Cue started again won't reach its sessions");
            }
        }
        *crate::locking::lock(&self.key, "cue-host link: key") = Some(key);
    }

    /// `op`, answered: its result, or why not (the host's refusal, or no connection).
    pub fn request(&self, op: Value) -> Result<Value, String> {
        self.try_request(op).map_err(|e| e.to_string())
    }

    /// `request`, saying whether the host refused it or it never got an answer.
    pub fn try_request(&self, op: Value) -> Result<Value, Failed> {
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = channel();
        crate::locking::lock(&self.waiting, "cue-host link: waiting").insert(id, tx);
        let mut req = op;
        req["id"] = json!(id);
        // Handed to the connection's writer, never written here: this returns at once however slow the host reads.
        let sent = {
            let out = crate::locking::lock(&self.out, "cue-host link: out");
            match out.as_ref() {
                Some(lines) => lines.send(req.to_string()).map_err(|_| "Cue is reconnecting to cue-host".to_string()),
                None => Err("Cue is reconnecting to cue-host".to_string()),
            }
        };
        if let Err(e) = sent {
            crate::locking::lock(&self.waiting, "cue-host link: waiting").remove(&id);
            return Err(Failed::Unreachable(e));
        }
        let (nth, asked) = (self.opened.load(Ordering::SeqCst), wall_mono());
        match rx.recv_timeout(answer_within()) {
            Ok(answer) => answer,
            Err(_) => {
                crate::locking::lock(&self.waiting, "cue-host link: waiting").remove(&id);
                self.unanswered(nth, asked);
                Err(Failed::Unreachable("cue-host didn't answer".to_string()))
            }
        }
    }

    /// A request on connection `nth`, asked at `asked` (mono ms), got no answer in its time (#1790). The host said
    /// nothing at all since (no answer, no record): the connection is stuck though it looks up, so it's ended and made
    /// again, and what was held for it goes once it's back (`on_back`). Left as it was, a message held for it said
    /// "Waiting for the connection" for good: only a drop brings it back, and a stuck connection never drops.
    /// A host that talks meanwhile is only slow with this one: left alone.
    fn unanswered(&self, nth: u64, asked: u64) {
        let silent = self.heard.load(Ordering::SeqCst) < asked;
        if !silent || !self.connected() || self.opened.load(Ordering::SeqCst) != nth || !self.comes_back() {
            return;
        }
        eprintln!("cue: cue-host at {} said nothing for {} s: its connection is made again", self.home().display(), answer_within().as_secs());
        crate::send_timing::note(&format!("no answer: cue-host on {} said nothing for {} ms, so its connection is made again", self.dial.label(), answer_within().as_millis()));
        self.end_connection();
    }

    /// Records for host session `session` go to `route` from now on.
    pub fn route(&self, session: &str, route: Route) {
        crate::locking::lock(&self.routes, "cue-host link: routes").insert(session.to_string(), route);
    }

    pub fn unroute(&self, session: &str) {
        crate::locking::lock(&self.routes, "cue-host link: routes").remove(session);
    }

    /// The connection dropped: every request waiting is told, and it's made again until it's back.
    fn lost(self: &Arc<Self>) {
        self.connected.store(false, Ordering::SeqCst);
        crate::locking::lock(&self.out, "cue-host link: out").take();
        // Whatever is left of it ended (ssh to a machine that stopped answering, say).
        self.end_connection();
        let waiting: Vec<_> = crate::locking::lock(&self.waiting, "cue-host link: waiting").drain().map(|(_, tx)| tx).collect();
        for tx in waiting {
            let _ = tx.send(Err(Failed::Unreachable("Cue lost its connection to cue-host".into())));
        }
        // In the send log (development only, #1347): when it dropped, unless Cue let it go, and when it's back.
        let shut = self.shut.load(Ordering::SeqCst);
        let mut down = (!shut).then(|| crate::send_timing::connection_lost(&self.dial.label(), if self.comes_back() { "made again" } else { "not made again" }));
        // Done with, or an older host Cue only lets finish: not made again (its sessions are let go: hosts.rs drain).
        if !self.comes_back() {
            return;
        }
        if self.retrying.swap(true, Ordering::SeqCst) {
            return;
        }
        let me = Arc::downgrade(self);
        std::thread::spawn(move || {
            let mut pause = RETRY_FIRST;
            loop {
                std::thread::sleep(pause);
                let Some(link) = me.upgrade() else { return };
                match link.open() {
                    Ok(()) => {
                        link.retrying.store(false, Ordering::SeqCst);
                        eprintln!("cue: reconnected to cue-host");
                        if let Some(d) = down.take() {
                            d.back();
                        }
                        if let Some(f) = crate::locking::lock(&link.on_back, "cue-host link: on back").as_ref() {
                            f();
                        }
                        return;
                    }
                    Err(e) => {
                        if let Some(d) = down.as_mut() {
                            d.failed_try();
                        }
                        eprintln!("cue: cue-host still unreachable ({e}); trying again in {}s", pause.as_secs());
                    }
                }
                pause = (pause * 2).min(RETRY_MOST);
            }
        });
    }
}

/// Each request's line written to the connection, in the order they were handed over, until the connection is let go
/// (`lost` drops the sender) or a write fails. A failed write ends the connection, so its reader sees the end and
/// every request waiting is told (`lost`), instead of each waiting out its own time.
/// `nth`: which of the link's connections this one is; one made since is never ended for this one's failure.
fn write_lines(link: Weak<HostLink>, nth: u64, mut write: Box<dyn Write + Send>, lines: Receiver<String>) {
    for line in lines {
        if writeln!(write, "{line}").and_then(|()| write.flush()).is_err() {
            if let Some(l) = link.upgrade().filter(|l| l.opened.load(Ordering::SeqCst) == nth) {
                l.end_connection();
            }
            return;
        }
    }
}

/// The connection's lines until it ends: answers to their requests, records to their sessions' routes.
fn read(link: Weak<HostLink>, input: Box<dyn Read + Send>) {
    let mut reader = BufReader::new(input);
    let mut buf = Vec::new();
    while reader.read_until(b'\n', &mut buf).is_ok_and(|n| n > 0) {
        let Some(l) = link.upgrade() else { return };
        l.heard.store(wall_mono(), Ordering::SeqCst);
        match serde_json::from_slice::<FromHost>(&buf) {
            Ok(FromHost::Response { id, ok, result, error }) => {
                if let Some(tx) = crate::locking::lock(&l.waiting, "cue-host link: waiting").remove(&id) {
                    let _ = tx.send(if ok { Ok(result) } else { Err(Failed::Refused(error.unwrap_or_else(|| "cue-host refused".into()))) });
                }
            }
            Ok(FromHost::Event { session, event }) => {
                let route = crate::locking::lock(&l.routes, "cue-host link: routes").get(&session).cloned();
                if let Some(r) = route {
                    r(event);
                }
            }
            Err(e) => eprintln!("cue: a line from cue-host Cue can't read ({e})"),
        }
        buf.clear();
    }
    if let Some(l) = link.upgrade() {
        eprintln!("cue: lost cue-host");
        l.lost();
    }
}
