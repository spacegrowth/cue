//! The host: a socket only you can use, the sessions it runs, and the log each keeps. Clients (Cue on this Mac,
//! or `connect` over SSH for another) attach to sessions and get every record as it's kept; any number may be
//! connected, each sees everything, and none of them owns a child: the children run whether anyone's connected
//! or not.
//!
//! With no child running and no client connected for a while, it takes its socket away and exits; the next client
//! starts a new one (daemon.rs).

use crate::child::{Child, Said};
use crate::log::{self, Log};
use crate::proto::{Envelope, Event, FromHost, Hello, Record, Request, SessionInfo, What, VERSION};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// How long the host stays with nothing to do (no child running, no client connected).
pub const IDLE: Duration = Duration::from_secs(10 * 60);
/// A session's log nothing has been added to for this long is dropped when a host starts.
const FORGOTTEN: Duration = Duration::from_secs(30 * 24 * 3600);
/// How many of a session's last written messages are remembered, to refuse one sent again.
const MSGS_KEPT: usize = 100;
/// How long a session's process may be gone, while it still shows as running, before the host notes its exit itself:
/// time for its own threads to read its last lines and report it.
#[cfg(not(test))]
const DEAD_GRACE: Duration = Duration::from_secs(5);
#[cfg(test)]
const DEAD_GRACE: Duration = Duration::ZERO;

pub struct Host {
    home: PathBuf,
    sessions: Mutex<HashMap<String, Arc<Session>>>,
    clients: AtomicUsize,
    next_client: AtomicU64,
    /// When something last happened: a client came or went, a child exited.
    active: Mutex<Instant>,
    limit: u64,
    /// The files being copied to clients (`tail`), by client and the client's name for each: set to stop one.
    tails: Mutex<HashMap<(u64, String), Arc<AtomicBool>>>,
    /// The key a connection gives to start, write to, close or forget a session: the first one given. Kept in
    /// memory only, never on disk.
    key: Mutex<Option<String>>,
}

struct Session {
    id: String,
    dir: PathBuf,
    meta: Mutex<Value>,
    state: Mutex<State>,
    child: Mutex<Option<Arc<Child>>>,
}

struct State {
    log: Log,
    next_seq: u64,
    running: bool,
    pid: Option<i32>,
    code: Option<i32>,
    /// Its latest run's first record.
    run_first: u64,
    /// When its process was first seen gone while it still showed as running (settle_dead).
    dead_since: Option<Instant>,
    /// The clients attached, by their number, each with where its lines go.
    subs: Vec<(u64, Sender<String>)>,
    msgs: VecDeque<String>,
    /// The ids of Cue's last few "it read it" (`took`), so one told again counts once.
    told: VecDeque<String>,
    /// Messages of yours not yet read, oldest first (`Request::Write` with a text): kept across the child's exit, so
    /// the next start hands them over again; dropped once read (`took`) or when Cue closes the session.
    inbox: VecDeque<Kept>,
}

/// A message of yours in a session's inbox: Cue's id and label for it, the line itself, and whether all of it is in
/// the current child's input.
#[derive(Clone)]
struct Kept {
    msg: String,
    text: String,
    line: String,
    delivered: bool,
}

/// One client's requests still to answer, by the session each is about (`Host::in_lane`): a session is in it while
/// one of its requests is being answered, with those that came after it.
type Lanes = Arc<Mutex<HashMap<String, VecDeque<Envelope>>>>;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Host {
    /// The host for `home`, with the sessions an earlier host there left (each ended with it, if it was running).
    pub fn new(home: &Path, limit: u64) -> Arc<Host> {
        let host = Arc::new(Host { home: home.to_path_buf(), sessions: Mutex::default(), clients: AtomicUsize::new(0), next_client: AtomicU64::new(1), active: Mutex::new(Instant::now()), limit, tails: Mutex::default(), key: Mutex::new(None) });
        host.load();
        host
    }

    fn sessions_dir(&self) -> PathBuf {
        self.home.join("sessions")
    }

    fn load(&self) {
        let Ok(dirs) = std::fs::read_dir(self.sessions_dir()) else { return };
        for d in dirs.flatten() {
            // A session nothing has happened in for a month: its log goes (Cue forgot it long ago).
            let quiet = std::fs::metadata(d.path().join("log.jsonl")).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age > FORGOTTEN);
            if quiet {
                let _ = std::fs::remove_dir_all(d.path());
                continue;
            }
            let id = d.file_name().to_string_lossy().into_owned();
            let meta: Value = std::fs::read(d.path().join("meta.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
            let Ok(s) = Session::open(&id, &d.path(), meta, self.limit) else { continue };
            // A child that was running when its host went went with it: its log says so.
            let ended = log::read_all(&d.path()).last().is_none_or(|r| matches!(r.what, What::Exited(_)));
            if !ended {
                s.append(What::Exited(None));
            }
            lock(&self.sessions).insert(id, Arc::new(s));
        }
    }

    fn session(&self, id: &str) -> Result<Arc<Session>, String> {
        lock(&self.sessions).get(id).cloned().ok_or_else(|| format!("no session {id} here"))
    }

    fn touch(&self) {
        *lock(&self.active) = Instant::now();
    }

    /// Each session still showing as running whose process has been gone a while: its exit noted now. Its own exit
    /// normally comes from the threads reading it (child.rs); if those ever die first, nothing else would, and the host
    /// would keep it running for good, refusing to start it again.
    fn settle_dead(&self) {
        let all: Vec<Arc<Session>> = lock(&self.sessions).values().cloned().collect();
        for s in all {
            s.settle_if_dead();
        }
    }

    /// Whether it has nothing to do and hasn't for `idle`.
    fn idle_for(&self, idle: Duration) -> bool {
        self.settle_dead();
        self.clients.load(Ordering::SeqCst) == 0 && !lock(&self.sessions).values().any(|s| lock(&s.state).running) && lock(&self.active).elapsed() >= idle
    }

    /// One request, answered: what goes back to the client. `client`/`to` say where its attached sessions' records go;
    /// `authed`: whether this connection has given the host's key.
    pub fn handle(self: &Arc<Self>, e: Envelope, client: u64, to: &Sender<String>, authed: &AtomicBool) -> FromHost {
        let id = e.id;
        match self.apply(e.req, client, to, authed) {
            Ok(v) => FromHost::ok(id, v),
            Err(why) => FromHost::err(id, why),
        }
    }

    /// A request about a session, answered on that session's own lane: after the client's earlier requests for the
    /// same session, in the order they came, and beside every other session's. One that takes long (a close waits
    /// out its child's graces, an attach reads a long log back) holds up only its own session: answered one after
    /// another on the client's single thread, a hundred closes once kept every other session's messages waiting for
    /// minutes. The lane's thread lives only while it has something to answer.
    fn in_lane(self: &Arc<Self>, lanes: &Lanes, e: Envelope, client: u64, to: &Sender<String>, authed: &Arc<AtomicBool>) {
        let session = e.req.session().unwrap_or_default().to_string();
        let first = {
            let mut all = lock(lanes);
            if let Some(waiting) = all.get_mut(&session) {
                waiting.push_back(e);
                return;
            }
            all.insert(session.clone(), VecDeque::new());
            e
        };
        let (host, lanes, to, authed) = (self.clone(), lanes.clone(), to.clone(), authed.clone());
        std::thread::spawn(move || {
            let mut next = Some(first);
            while let Some(e) = next {
                let id = e.id;
                // One that can't be handled (a panic) is said so, and the lane goes on: left there, it would hold
                // every later request for its session for good.
                let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| host.handle(e, client, &to, &authed))).unwrap_or_else(|_| FromHost::err(id, "cue-host couldn't handle that request"));
                let _ = to.send(answer.line());
                let mut all = lock(&lanes);
                next = all.get_mut(&session).and_then(VecDeque::pop_front);
                if next.is_none() {
                    all.remove(&session);
                }
            }
        });
    }

    fn apply(self: &Arc<Self>, req: Request, client: u64, to: &Sender<String>, authed: &AtomicBool) -> Result<Value, String> {
        // Only Cue, which holds the key, may change what runs or what it's told.
        let changes = matches!(req, Request::Start { .. } | Request::Write { .. } | Request::Took { .. } | Request::Drop { .. } | Request::Close { .. } | Request::Forget { .. });
        if changes && !authed.load(Ordering::SeqCst) {
            return Err("refused: only Cue may start, write to, close or forget a session".into());
        }
        match req {
            Request::Key { key } => {
                authed.store(self.take_key(&key, client)?, Ordering::SeqCst);
                Ok(Value::Null)
            }
            Request::Hello { .. } => Ok(serde_json::to_value(self.hello()).unwrap_or_default()),
            Request::Start { session, argv, env, cwd, meta, inherit } => {
                let env = if inherit { inherited(&env) } else { env };
                self.start(&session, &argv, &env, &cwd, meta).map(|(pid, after)| json!({ "pid": pid, "after": after }))
            }
            Request::Write { session, line, msg, text } => self.session(&session)?.write(&line, msg, text).map(|wrote| json!({ "written": wrote })),
            Request::Took { session, text, msg } => Ok(json!({ "read": self.session(&session)?.took(text.as_deref(), msg) })),
            Request::Drop { session, msg } => {
                let (dropped, handed) = self.session(&session)?.drop_msg(&msg);
                Ok(json!({ "dropped": dropped, "handed": handed }))
            }
            Request::Attach { session, after } => {
                self.session(&session)?.attach(after, client, to.clone());
                Ok(Value::Null)
            }
            Request::Read { session, after, upto } => Ok(serde_json::to_value(self.session(&session)?.read(after, upto)).unwrap_or_default()),
            Request::Detach { session } => {
                self.session(&session)?.detach(client);
                Ok(Value::Null)
            }
            Request::Close { session } => Ok(json!({ "dropped": self.session(&session)?.close() })),
            Request::Tail { tail, path, from } => {
                let stop = Arc::new(AtomicBool::new(false));
                if let Some(was) = lock(&self.tails).insert((client, tail.clone()), stop.clone()) {
                    was.store(true, Ordering::SeqCst);
                }
                crate::tail::follow(tail, path, from, to.clone(), stop);
                Ok(Value::Null)
            }
            Request::Untail { tail } => {
                if let Some(stop) = lock(&self.tails).remove(&(client, tail)) {
                    stop.store(true, Ordering::SeqCst);
                }
                Ok(Value::Null)
            }
            Request::Forget { session } => {
                let s = lock(&self.sessions).remove(&session);
                if let Some(s) = s {
                    s.close();
                    let _ = std::fs::remove_dir_all(&s.dir);
                }
                Ok(Value::Null)
            }
        }
    }

    pub fn hello(&self) -> Hello {
        let mut sessions: Vec<SessionInfo> = lock(&self.sessions).values().map(|s| s.info()).collect();
        sessions.sort_by(|a, b| a.session.cmp(&b.session));
        Hello { version: VERSION, build: crate::proto::BUILD.to_string(), pid: std::process::id() as i32, sessions, keyed: lock(&self.key).is_some() }
    }

    /// `key` given by client `client`: the first one claims this host; after that only the same one is taken.
    fn take_key(&self, key: &str, client: u64) -> Result<bool, String> {
        if key.is_empty() {
            return Err("an empty key isn't a key".into());
        }
        let mut held = lock(&self.key);
        match held.as_deref() {
            None => {
                *held = Some(key.to_string());
                Ok(true)
            }
            Some(k) if same_bytes(k.as_bytes(), key.as_bytes()) => Ok(true),
            Some(_) => {
                crate::note!("cue-host: refused a key that isn't this host's (client {client})");
                Err("that isn't this host's key".into())
            }
        }
    }

    /// A child for `id`: refused while one runs under that id; one that has run before carries its log on. Its pid,
    /// and the last record before it (attach after that for what it says).
    fn start(self: &Arc<Self>, id: &str, argv: &[String], env: &[(String, String)], cwd: &str, meta: Value) -> Result<(i32, u64), String> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            return Err(format!("“{id}” isn't a session id"));
        }
        let s = {
            let mut all = lock(&self.sessions);
            if let Some(s) = all.get(id) {
                if lock(&s.state).running {
                    return Err(format!("{id} is already running"));
                }
                s.clone()
            } else {
                let dir = self.sessions_dir().join(id);
                let s = Arc::new(Session::open(id, &dir, meta.clone(), self.limit).map_err(|e| format!("couldn't keep its log: {e}"))?);
                all.insert(id.to_string(), s.clone());
                s
            }
        };
        *lock(&s.meta) = meta.clone();
        let _ = std::fs::write(s.dir.join("meta.json"), meta.to_string());
        // Marked running before it can say anything, so its first lines and its exit find it so.
        let mut st = lock(&s.state);
        st.running = true;
        st.code = None;
        st.run_first = st.next_seq;
        st.dead_since = None;
        let run = st.run_first;
        let after = st.next_seq - 1;
        drop(st);
        let (said_to, host) = (s.clone(), Arc::downgrade(self));
        let thin = Mutex::new(crate::partial::Thin::default());
        let child = Child::start(argv, env, cwd, move |said| match said {
            Said::Out(l) => {
                let keep = lock(&thin).keep(&l, std::time::Instant::now());
                if keep {
                    said_to.append(What::Out(l));
                }
            }
            Said::Err(l) => said_to.append(What::Err(l)),
            Said::Slow { bytes } => {
                crate::note!("cue-host: {}: a line of {bytes} bytes to its input isn't all in after {} ms", said_to.id, crate::child::WRITE_WAIT.as_millis());
                said_to.append(What::Note(format!("a line of {bytes} bytes to its input isn't all in after {} ms: it isn't reading its input", crate::child::WRITE_WAIT.as_millis())));
            }
            Said::Exited(code) => {
                said_to.exited_run(run, code);
                if let Some(h) = host.upgrade() {
                    h.touch();
                }
            }
        });
        match child {
            Ok(c) => {
                let pid = c.pid;
                // Kept only while it runs: one that exited at once has already been put away (exited()).
                let mut st = lock(&s.state);
                if st.running {
                    st.pid = Some(pid);
                    let c = Arc::new(c);
                    *lock(&s.child) = Some(c.clone());
                    // What its last run didn't read (it exited first), or what came while it wasn't running: handed
                    // to this one, in order, before anything written from now on.
                    let kept: Vec<Kept> = st.inbox.iter_mut().map(|k| {
                        k.delivered = false;
                        k.clone()
                    }).collect();
                    drop(st);
                    if !kept.is_empty() {
                        s.append(What::Note(format!("{} message(s) it hadn't read handed to it as it starts", kept.len())));
                    }
                    for k in kept {
                        s.hand(&c, &k.line, Some(k.msg), None);
                    }
                }
                Ok((pid, after))
            }
            Err(e) => {
                lock(&s.state).running = false;
                Err(format!("couldn't start it: {e}"))
            }
        }
    }

    /// Serve on `listener` until idle for `idle`: then its socket at `sock` is taken away and this returns.
    pub fn serve(self: &Arc<Self>, listener: UnixListener, sock: &Path, idle: Duration) {
        use std::os::fd::AsRawFd;
        // Not blocking: between connections it looks every second whether it's time to go.
        if listener.set_nonblocking(true).is_err() {
            return;
        }
        loop {
            if self.idle_for(idle) {
                // The socket first: a client coming now finds none and starts a new host.
                let _ = std::fs::remove_file(sock);
                return;
            }
            match listener.accept() {
                Ok((stream, _)) => {
                    // A connection takes the listener's non-blocking on some systems: its own reads block.
                    if stream.set_nonblocking(false).is_err() || !same_user(&stream) {
                        crate::note!("cue-host: refused a connection (not this user, or unusable)");
                        continue;
                    }
                    let host = self.clone();
                    std::thread::spawn(move || host.client(stream));
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    let mut p = libc::pollfd { fd: listener.as_raw_fd(), events: libc::POLLIN, revents: 0 };
                    // SAFETY: poll on one descriptor this process holds, for up to a second.
                    unsafe { libc::poll(&mut p, 1, 1000) };
                }
                Err(e) => {
                    crate::note!("cue-host: accept failed: {e}");
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        }
    }

    /// One client: its requests for each session answered in order (`in_lane`), those about the host itself as they
    /// are read; its attached sessions' records sent as they come.
    pub fn client(self: &Arc<Self>, stream: UnixStream) {
        let n = self.next_client.fetch_add(1, Ordering::SeqCst);
        self.clients.fetch_add(1, Ordering::SeqCst);
        self.touch();
        let (to, lines) = channel::<String>();
        if let Ok(mut out) = stream.try_clone() {
            std::thread::spawn(move || {
                for mut l in lines {
                    l.push('\n');
                    if out.write_all(l.as_bytes()).is_err() {
                        break;
                    }
                }
            });
        }
        let mut reader = BufReader::new(stream);
        let mut buf = Vec::new();
        // Whether this connection has given the host's key.
        let authed = Arc::new(AtomicBool::new(false));
        let lanes: Lanes = Arc::default();
        while reader.read_until(b'\n', &mut buf).is_ok_and(|n| n > 0) {
            let answer = match serde_json::from_slice::<Envelope>(&buf) {
                Ok(e) if e.req.session().is_some() => {
                    self.in_lane(&lanes, e, n, &to, &authed);
                    buf.clear();
                    continue;
                }
                Ok(e) => self.handle(e, n, &to, &authed),
                Err(e) => FromHost::err(serde_json::from_slice::<Value>(&buf).ok().and_then(|v| v["id"].as_u64()).unwrap_or(0), format!("not a request: {e}")),
            };
            buf.clear();
            if to.send(answer.line()).is_err() {
                break;
            }
        }
        for s in lock(&self.sessions).values() {
            s.detach(n);
        }
        lock(&self.tails).retain(|(c, _), stop| {
            if *c == n {
                stop.store(true, Ordering::SeqCst);
            }
            *c != n
        });
        self.clients.fetch_sub(1, Ordering::SeqCst);
        self.touch();
    }
}

impl Session {
    fn open(id: &str, dir: &Path, meta: Value, limit: u64) -> std::io::Result<Session> {
        let log = Log::open(dir, limit)?;
        let next_seq = log.last().map_or(1, |l| l + 1);
        let records = log.records();
        let code = records.last().and_then(|r| if let What::Exited(c) = r.what { c } else { None });
        let state = State { log, next_seq, running: false, pid: None, code, run_first: run_first(&records), dead_since: None, subs: vec![], msgs: VecDeque::new(), told: VecDeque::new(), inbox: VecDeque::new() };
        Ok(Session { id: id.to_string(), dir: dir.to_path_buf(), meta: Mutex::new(meta), state: Mutex::new(state), child: Mutex::new(None) })
    }

    fn info(&self) -> SessionInfo {
        let st = lock(&self.state);
        SessionInfo { session: self.id.clone(), running: st.running, pid: st.pid.filter(|_| st.running), code: st.code, first_seq: st.log.first().unwrap_or(st.next_seq), last_seq: st.next_seq - 1, run_first: st.run_first, meta: lock(&self.meta).clone() }
    }

    /// The next record: numbered, kept, and sent to every client attached. If the disk won't take it, the log holds
    /// it and writes it with the next record (the clients get it now either way).
    fn append(&self, what: What) {
        let mut st = lock(&self.state);
        let record = Record { seq: st.next_seq, what };
        st.next_seq += 1;
        if let Err(e) = st.log.append(&record) {
            crate::note!("cue-host: couldn't write {}'s record {} yet, held to write later: {e}", self.id, record.seq);
        }
        let line = FromHost::Event { session: self.id.clone(), event: Event::Record { record } }.line();
        st.subs.retain(|(_, to)| to.send(line.clone()).is_ok());
    }

    /// Run `run`'s exit, from its own threads: not if that run's exit was already noted (settle_if_dead) or a newer
    /// run has started since.
    fn exited_run(&self, run: u64, code: Option<i32>) {
        let current = {
            let st = lock(&self.state);
            st.running && st.run_first == run
        };
        if current {
            self.exited(code);
        }
    }

    /// Still running to the host, but its process gone for DEAD_GRACE: its exit noted (its reading threads never did).
    fn settle_if_dead(&self) {
        let gone = {
            let mut st = lock(&self.state);
            let Some(pid) = st.pid.filter(|_| st.running) else { return };
            // SAFETY: signal 0 only asks whether the process is there.
            let alive = unsafe { libc::kill(pid, 0) } == 0 || std::io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH);
            if alive {
                st.dead_since = None;
                return;
            }
            let since = *st.dead_since.get_or_insert_with(Instant::now);
            since.elapsed() >= DEAD_GRACE
        };
        if gone {
            crate::note!("cue-host: {}'s process is gone but its exit never came; noted now", self.id);
            self.exited(None);
        }
    }

    fn exited(&self, code: Option<i32>) {
        self.append(What::Exited(code));
        let mut st = lock(&self.state);
        st.running = false;
        st.pid = None;
        st.code = code;
        drop(st);
        lock(&self.child).take();
    }

    /// `line` to its child, queued behind what it hasn't read yet: Ok(true) once the host has it (received). A `msg`
    /// written before isn't written again: Ok(false). With `text` it's a message of yours, kept in the inbox: one for
    /// a session not running waits there for its next start. Its `In` record (and `Delivered`, for a message) is
    /// kept once all of it is in the child's input, not before (#1349).
    fn write(self: &Arc<Self>, line: &str, msg: Option<String>, text: Option<String>) -> Result<bool, String> {
        let mut st = lock(&self.state);
        if msg.as_ref().is_some_and(|m| !first_time(&mut st.msgs, m)) {
            return Ok(false);
        }
        let child = lock(&self.child).clone().filter(|_| st.running);
        let kept = match text {
            Some(text) => {
                let msg = msg.clone().unwrap_or_else(|| format!("host-{}", st.next_seq));
                st.inbox.push_back(Kept { msg: msg.clone(), text, line: line.to_string(), delivered: false });
                Some(msg)
            }
            None => None,
        };
        drop(st);
        let Some(child) = child else {
            return match kept {
                Some(_) => Ok(true),
                None => Err(format!("{} isn't running", self.id)),
            };
        };
        // Answered once it's in, or after WRITE_WAIT at most (it waits its turn in the child's input meanwhile): a line
        // that goes in at once has its record kept before the answer, as Cue reading the log back after a restart
        // expects (an answer it gave is in the log before anything after it).
        let (went, wait) = std::sync::mpsc::channel();
        if !self.hand(&child, line, kept.clone(), Some(went)) && kept.is_none() {
            return Err("it isn't taking input: its input is closed".into());
        }
        if let Ok(Err(e)) = wait.recv_timeout(crate::child::WRITE_WAIT) {
            if kept.is_none() {
                return Err(format!("it isn't taking input: {e}"));
            }
        }
        Ok(true)
    }

    /// `line` to `child` (`msg`: the inbox message it is): once all of it is in, its `In` record, the message marked
    /// delivered with its `Delivered` record, and, if that took past WRITE_WAIT, a note of how long. One that failed is
    /// noted; a message stays in the inbox for the next start. False when the child's input is already closed.
    /// `went` hears how it went, once its records are kept.
    fn hand(self: &Arc<Self>, child: &Child, line: &str, msg: Option<String>, went: Option<Sender<Result<(), String>>>) -> bool {
        let (me, owned) = (Arc::downgrade(self), line.to_string());
        let done: crate::child::Done = Box::new(move |r, took| {
            let Some(me) = me.upgrade() else { return };
            let said = r.as_ref().map(|_| ()).map_err(|e| e.to_string());
            match r {
                Ok(()) => {
                    me.append(What::In(owned));
                    if took >= crate::child::WRITE_WAIT {
                        me.append(What::Note(format!("a line to its input went in after {} ms", took.as_millis())));
                    }
                    if let Some(m) = msg {
                        let known = {
                            let mut st = lock(&me.state);
                            st.inbox.iter_mut().find(|k| k.msg == m).map(|k| k.delivered = true).is_some()
                        };
                        if known {
                            me.append(What::Delivered(m));
                        }
                    }
                }
                Err(e) => me.append(What::Note(format!("a line to its input didn't go in: {e}"))),
            }
            if let Some(w) = went {
                let _ = w.send(said);
            }
        });
        child.write(line, done).is_ok()
    }

    /// Messages read (`Request::Took`): the first delivered one labelled `text` and those before it, or the oldest
    /// delivered when none is; None: the whole inbox. How many went. `msg` told before: none.
    fn took(&self, text: Option<&str>, msg: Option<String>) -> usize {
        let mut st = lock(&self.state);
        if msg.as_ref().is_some_and(|m| !first_time(&mut st.told, m)) {
            return 0;
        }
        let Some(text) = text else {
            let n = st.inbox.len();
            st.inbox.clear();
            return n;
        };
        let text = text.trim();
        let upto = st.inbox.iter().position(|k| k.delivered && k.text.trim() == text).or_else(|| st.inbox.iter().position(|k| k.delivered));
        let Some(i) = upto else { return 0 };
        // A message written as several lines is one: they all go with it.
        let mut end = i;
        while st.inbox.get(end + 1).is_some_and(|k| k.delivered && k.text == st.inbox[i].text) {
            end += 1;
        }
        st.inbox.drain(..=end).count()
    }

    /// Message `msg` out of the inbox (`Request::Drop`): whether it was there, and whether a child runs (it was handed
    /// it as it started, or as it was written).
    fn drop_msg(&self, msg: &str) -> (bool, bool) {
        let mut st = lock(&self.state);
        let n = st.inbox.len();
        st.inbox.retain(|k| k.msg != msg);
        (st.inbox.len() < n, st.running)
    }

    /// Everything after `after`, then what comes: under the state's lock, so nothing is missed or sent twice.
    fn attach(&self, after: u64, client: u64, to: Sender<String>) {
        let mut st = lock(&self.state);
        st.subs.retain(|(c, _)| *c != client);
        let first = st.log.first().unwrap_or(st.next_seq);
        if first > after + 1 {
            let _ = to.send(FromHost::Event { session: self.id.clone(), event: Event::Gap { from: first } }.line());
        }
        for record in st.log.records().into_iter().filter(|r| r.seq > after) {
            let _ = to.send(FromHost::Event { session: self.id.clone(), event: Event::Record { record } }.line());
        }
        st.subs.push((client, to));
    }

    /// The records after `after` up to `upto`.
    fn read(&self, after: u64, upto: u64) -> Vec<Record> {
        lock(&self.state).log.records().into_iter().filter(|r| r.seq > after && r.seq <= upto).collect()
    }

    fn detach(&self, client: u64) {
        lock(&self.state).subs.retain(|(c, _)| *c != client);
    }

    /// Closed by Cue: a child running goes, and what's in its inbox with it. The messages of those not all in its input
    /// yet (stuck behind a line it wasn't reading, say) are returned, by `text`, oldest first: they never reached it,
    /// and Cue says so with Send again unless it sends them again itself (#1373), whatever it remembers of them (it may
    /// have started again since they were sent). Not running, the inbox stays (nothing returned): Cue closes what it
    /// had before every start, and a start hands over what's waiting; it lets the inbox go itself (`took` with no
    /// text) when it says those messages didn't go.
    fn close(&self) -> Vec<String> {
        let child = lock(&self.child).clone();
        let mut dropped = vec![];
        if child.is_some() {
            let mut st = lock(&self.state);
            for k in st.inbox.drain(..).filter(|k| !k.delivered) {
                // A message written as several lines is one.
                if dropped.last() != Some(&k.text) {
                    dropped.push(k.text);
                }
            }
        }
        if let Some(c) = child {
            c.close();
        }
        dropped
    }
}

/// Whether Cue's id `m` is new to `seen` (the last few it gave), remembered from now on.
fn first_time(seen: &mut VecDeque<String>, m: &str) -> bool {
    if seen.iter().any(|s| s == m) {
        return false;
    }
    if seen.len() == MSGS_KEPT {
        seen.pop_front();
    }
    seen.push_back(m.to_string());
    true
}

/// Where the latest run in `records` began: the record after the last exit before its end (the first, if none).
fn run_first(records: &[Record]) -> u64 {
    let ended_before = records.iter().rev().skip(1).find(|r| matches!(r.what, What::Exited(_)));
    ended_before.map_or_else(|| records.first().map_or(1, |r| r.seq), |r| r.seq + 1)
}

/// Whether `a` and `b` are the same, taking as long whatever their first difference.
fn same_bytes(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

/// Whether the other end of `s` is this user.
fn same_user(s: &UnixStream) -> bool {
    use std::os::fd::AsRawFd;
    let fd = s.as_raw_fd();
    // SAFETY: plain calls on a socket this process holds, into locals.
    let uid = unsafe {
        #[cfg(target_os = "linux")]
        {
            let mut cred: libc::ucred = std::mem::zeroed();
            let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
            if libc::getsockopt(fd, libc::SOL_SOCKET, libc::SO_PEERCRED, &mut cred as *mut _ as *mut libc::c_void, &mut len) != 0 {
                return false;
            }
            cred.uid
        }
        #[cfg(not(target_os = "linux"))]
        {
            let (mut uid, mut gid) = (0, 0);
            if libc::getpeereid(fd, &mut uid, &mut gid) != 0 {
                return false;
            }
            uid
        }
    };
    // SAFETY: getuid has no failure.
    uid == unsafe { libc::getuid() }
}

/// The host's own environment with `given` over it.
fn inherited(given: &[(String, String)]) -> Vec<(String, String)> {
    std::env::vars().filter(|(k, _)| !given.iter().any(|(g, _)| g == k)).chain(given.iter().cloned()).collect()
}

#[cfg(test)]
mod settle_tests {
    use super::*;

    /// A session left "running" after its process is gone (its reading threads died: a full disk did that) gets its
    /// exit noted by the host's own sweep, so it can be started again; a late exit from that run is ignored.
    #[test]
    fn a_running_session_whose_process_is_gone_is_settled() {
        let dir = std::env::temp_dir().join(format!("cue-host-settle-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let s = Session::open("s1", &dir, Value::Null, 1 << 20).unwrap();
        // A process that has come and gone (reaped): its pid is no longer there.
        let mut gone = std::process::Command::new("true").spawn().unwrap();
        let pid = gone.id() as i32;
        gone.wait().unwrap();
        {
            let mut st = lock(&s.state);
            st.running = true;
            st.pid = Some(pid);
            st.run_first = st.next_seq;
        }
        let run = lock(&s.state).run_first;
        s.settle_if_dead();
        assert!(!lock(&s.state).running, "settled: no longer running");
        let exits = || s.state.lock().unwrap().log.records().iter().filter(|r| matches!(r.what, What::Exited(_))).count();
        assert_eq!(exits(), 1);
        // Its own threads reporting the same run's exit late: not a second exit.
        s.exited_run(run, Some(0));
        assert_eq!(exits(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
