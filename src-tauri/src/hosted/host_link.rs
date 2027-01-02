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
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::{Duration, Instant};

/// How long a request waits for its answer, from when all of it is written (a close waits for its child: a few seconds
/// at most). Until then, how long the connection may take nothing at all (#2039: counted from when it was asked, a large
/// message on a slow line was cut off partway, each time, and a request behind it given up before it was written).
const ANSWER_WITHIN: Duration = Duration::from_secs(20);

/// `ANSWER_WITHIN`, or this test thread's shorter one (`set_answer_within`).
fn answer_within() -> Duration {
    #[cfg(test)]
    if let Some(ms) = TEST_ANSWER.with(|w| w.get()) {
        return Duration::from_millis(ms);
    }
    ANSWER_WITHIN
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
/// Why a request couldn't be asked: its connection is down and being made again, or dropped before the answer came.
const RECONNECTING: &str = "Cue is reconnecting to cue-host";
const LOST: &str = "Cue lost its connection to cue-host";

/// Whether `why`, from starting a session again, leaves open that it's running (#2203): its host says it is, or couldn't
/// be asked (Cue is still reconnecting, its machine doesn't answer). Not its agent's own last words, whatever they say.
pub(crate) fn may_still_run(why: &str) -> bool {
    !why.contains(" exited: ") && (why.ends_with(" is already running") || why.contains(RECONNECTING) || why.contains(LOST) || crate::machines::listing::out_of_reach(why))
}

/// How much of a line is written at a time.
const PIECE: usize = 4096;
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
    out: Mutex<Option<Sender<Line>>>,
    /// When the connection last took any of what's written to it.
    moved: Mutex<Instant>,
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
    /// The newest request the host has answered (`unanswered`): it reads a connection's lines in order, so an answer
    /// to a request proves every earlier one reached it.
    answered: AtomicU64,
}

/// A request's line on its way to the connection's writer, and when all of it was written.
struct Line {
    text: String,
    written: Arc<OnceLock<Instant>>,
}

impl HostLink {
    /// A link to the host in `home` on this Mac, connected now (starting the host if it isn't running).
    pub fn connect(home: PathBuf, serve: Vec<String>) -> Result<Arc<HostLink>, String> {
        HostLink::over(Dial::Local { home, serve })
    }

    /// A link to the host `dial` reaches, connected now.
    pub fn over(dial: Dial) -> Result<Arc<HostLink>, String> {
        let link = Arc::new(HostLink { dial, out: Mutex::new(None), moved: Mutex::new(Instant::now()), opened: AtomicU64::new(0), end: Mutex::new(None), waiting: Mutex::default(), routes: Mutex::default(), next: AtomicU64::new(1), connected: AtomicBool::new(false), retrying: AtomicBool::new(false), shut: AtomicBool::new(false), on_back: Mutex::new(None), key: Mutex::new(None), answered: AtomicU64::new(0) });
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
        let (lines, to_write) = channel::<Line>();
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
        let (asked, written) = (Instant::now(), Arc::new(OnceLock::new()));
        // Handed to the connection's writer, never written here: this returns at once however slow the host reads.
        let sent = {
            let out = crate::locking::lock(&self.out, "cue-host link: out");
            match out.as_ref() {
                Some(lines) => lines.send(Line { text: req.to_string(), written: written.clone() }).map_err(|_| RECONNECTING.to_string()),
                None => Err(RECONNECTING.to_string()),
            }
        };
        if let Err(e) = sent {
            crate::locking::lock(&self.waiting, "cue-host link: waiting").remove(&id);
            return Err(Failed::Unreachable(e));
        }
        let nth = self.opened.load(Ordering::SeqCst);
        while let Some(left) = answer_within().checked_sub(self.waiting_since(asked, &written).elapsed()) {
            match rx.recv_timeout(left) {
                Ok(answer) => return answer,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        crate::locking::lock(&self.waiting, "cue-host link: waiting").remove(&id);
        self.unanswered(id, nth);
        Err(Failed::Unreachable("cue-host didn't answer".to_string()))
    }

    /// Since when a request `asked` then waits on the host: from when all of it was `written`, or, while it or what's
    /// ahead of it is still being written, from when the connection last took anything. Written isn't there yet: the end
    /// of it still crosses, held on the way, so a slow line gets as long again as the writing took (none on a quick one).
    fn waiting_since(&self, asked: Instant, written: &OnceLock<Instant>) -> Instant {
        match written.get() {
            Some(at) => *at + at.saturating_duration_since(asked),
            None => asked.max(*crate::locking::lock(&self.moved, "cue-host link: moved")),
        }
    }

    /// Request `id`, on connection `nth`, got no answer in its time (#1790). Nothing shows the host ever read it (no
    /// answer to it or to any request after it): the connection is stuck though it looks up, so it's ended and made
    /// again, and what was held for it goes once it's back (`on_back`). Left as it was, a message held for it said
    /// "Waiting for the connection" for good: only a drop brings it back, and a stuck connection never drops.
    /// A later request answered means the host read this one too and is only slow with it: left alone. Records and
    /// answers to earlier requests prove nothing of the kind: they come back the other way, and an answer asked for
    /// before this one can arrive just after it was asked (it did under load, and the message stayed held).
    fn unanswered(&self, id: u64, nth: u64) {
        let read_it = self.answered.load(Ordering::SeqCst) > id;
        if read_it || !self.connected() || self.opened.load(Ordering::SeqCst) != nth || !self.comes_back() {
            return;
        }
        eprintln!("cue: cue-host at {} didn't answer in {} ms: its connection is made again", self.home().display(), answer_within().as_millis());
        crate::send_timing::note(&format!("no answer: cue-host on {} didn't answer in {} ms, so its connection is made again", self.dial.label(), answer_within().as_millis()));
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
            let _ = tx.send(Err(Failed::Unreachable(LOST.into())));
        }
        // In the send log (development only, #1347): when it dropped, unless Cue let it go, and when it's back.
        let shut = self.shut.load(Ordering::SeqCst);
        let mut down = (!shut).then(|| crate::send_timing::connection_lost(&self.dial.label(), if self.comes_back() { "made again" } else { "not made again" }));
        // Done with, or an older host on this Mac Cue only lets finish: not made again (its sessions are let go:
        // hosts.rs drain). An older host on a machine is made again: a drop there says nothing of the host (#2046).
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
                // At once when this Mac's network changes or it wakes (#2126), and from the shortest pause again.
                if crate::reach::pause(pause) {
                    pause = RETRY_FIRST;
                }
                let Some(link) = me.upgrade() else { return };
                // Let go meanwhile (an older host found gone: hosts.rs drain): not made again.
                if !link.comes_back() {
                    link.retrying.store(false, Ordering::SeqCst);
                    return;
                }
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
fn write_lines(link: Weak<HostLink>, nth: u64, mut write: Box<dyn Write + Send>, lines: Receiver<Line>) {
    for Line { mut text, written } in lines {
        text.push('\n');
        // In pieces, so a large line on a slow connection is seen to move (`waiting_since`).
        let sent = text.as_bytes().chunks(PIECE).try_for_each(|piece| {
            write.write_all(piece)?;
            if let Some(l) = link.upgrade() {
                *crate::locking::lock(&l.moved, "cue-host link: moved") = Instant::now();
            }
            Ok(())
        });
        let sent = sent.and_then(|()| write.flush());
        let _ = written.set(Instant::now());
        if sent.is_err() {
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
        match serde_json::from_slice::<FromHost>(&buf) {
            Ok(FromHost::Response { id, ok, result, error }) => {
                l.answered.fetch_max(id, Ordering::SeqCst);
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
