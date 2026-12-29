//! One session cue-host runs, as Cue sees it (hosts.rs): its driver, which host it's on, the last record Cue handled
//! of it (`Cursor`, on disk), its records handled in order, and the lines on their way to it (`Pending`): each with
//! an id of Cue's, so one sent again after a dropped connection reaches the agent once (the host skips an id it has
//! written), held while the connection is being made again and sent, in order, once it's back.

use super::driver::{Driver, Logged, Sink};
use super::host_link::{Failed, HostLink};
use super::running::{Dropped, Report};
use cue_host::proto::{Event, What};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

/// How long a session's place is kept with nothing read: as long as the host keeps its log.
const FORGOTTEN: std::time::Duration = std::time::Duration::from_secs(30 * 24 * 3600);

/// The extension of this build's own copy of a session's place (`Cursor`).
const PLACE: &str = "place";

/// `report` as a driver's sink.
pub(super) fn sink(report: Report) -> Sink {
    let report: Arc<Report> = Arc::new(report);
    Arc::new(move |id, e| report(id, e))
}

/// A kept record as the driver reads it back; an exit isn't one (a run that ended is never caught up on).
pub(super) fn logged(w: What) -> Option<Logged> {
    match w {
        What::Out(l) => Some(Logged::Out(l)),
        What::Err(l) => Some(Logged::Err(l)),
        What::In(l) => Some(Logged::In(l)),
        What::Exited(_) | What::Delivered(_) | What::Note(_) => None,
    }
}

/// Why a request of Cue's own didn't go: the connection to the machine is down (it's made again by itself).
pub(super) const UNREACHABLE: &str = "Cue can't reach the machine right now (it keeps trying), so nothing was changed. Try again once its sessions answer";

/// How many of the latest messages' ids Cue remembers the words of, to say which one the host delivered.
const SENT_KEPT: usize = 256;

/// The words of each message of yours handed to a host, by Cue's id for it (newest last): its `Delivered` record
/// names only the id, and may come to a `Remote` made after the one that sent it (it started again).
static SENT: std::sync::Mutex<VecDeque<(String, String)>> = std::sync::Mutex::new(VecDeque::new());

fn sent_as(msg: &str, text: &str) {
    let mut all = crate::locking::lock(&SENT, "hosts: messages sent");
    if all.len() >= SENT_KEPT {
        all.pop_front();
    }
    all.push_back((msg.to_string(), text.to_string()));
}

fn sent_words(msg: &str) -> Option<String> {
    crate::locking::lock(&SENT, "hosts: messages sent").iter().find(|(m, _)| m == msg).map(|(_, t)| t.clone())
}

/// Something on its way to the host, under Cue's id for it: given again after a dropped connection, the host takes it
/// once.
struct Pending {
    msg: String,
    what: Going,
}

enum Going {
    /// A line to the agent, and the message of yours it carries, if any (said not taken should it never get there).
    Line { line: String, text: Option<String> },
    /// That it read a message (`Remote::took`), told until the host has it (#2039): said once and lost with the
    /// connection, the host handed that message to the session's next start, which read it a second time.
    Took(Option<String>),
}

impl Pending {
    /// The message of yours it carries.
    fn text(&self) -> Option<&str> {
        match &self.what {
            Going::Line { text, .. } => text.as_deref(),
            Going::Took(_) => None,
        }
    }

    fn is_line(&self) -> bool {
        matches!(self.what, Going::Line { .. })
    }

    /// The request that gives it to the host, for its session `id`. A message of yours goes with its words: the host
    /// keeps it in the session's inbox until it's read.
    fn request(&self, id: &str) -> Value {
        match &self.what {
            Going::Line { line, text: Some(t) } => json!({ "op": "write", "session": id, "line": line, "msg": self.msg, "text": t }),
            Going::Line { line, text: None } => json!({ "op": "write", "session": id, "line": line, "msg": self.msg }),
            Going::Took(text) => json!({ "op": "took", "session": id, "text": text, "msg": self.msg }),
        }
    }
}

/// An id no other line of this Cue's has: this run's (its start, in nanoseconds) and a count.
fn next_msg() -> String {
    static RUN: std::sync::OnceLock<u128> = std::sync::OnceLock::new();
    static N: AtomicU64 = AtomicU64::new(0);
    let run = RUN.get_or_init(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
    format!("{run:x}-{}", N.fetch_add(1, Ordering::SeqCst))
}

/// One session the host runs.
pub(super) struct Remote {
    /// What the host knows it by: the id it was started under.
    pub(super) host_id: String,
    pub(super) driver: Driver,
    pub(super) link: Arc<HostLink>,
    cursor: Mutex<Cursor>,
    pub(super) running: AtomicBool,
    pub(super) pid: AtomicI32,
    /// Closed on purpose: its exit isn't reported (whoever closed it knows).
    pub(super) closing: AtomicBool,
    /// Its records, to its own thread.
    pub(super) queue: Mutex<Option<Sender<Event>>>,
    /// What isn't yet with the host, oldest first. Never held while something is on its way (#2039: a large message can
    /// take a while to cross, and Cancel, or the session's next record, waited it out).
    outbox: Mutex<VecDeque<Pending>>,
    /// A thread is sending what's in the outbox (`Sending`): one at a time, so it goes in the order it was given.
    sending: AtomicBool,
    /// Why each of the last few lines the host refused was, by its id: for whoever gave it, when another thread sent it.
    refused: Mutex<VecDeque<(String, String)>>,
}

/// The outbox's one sender, until dropped.
struct Sending<'a>(&'a AtomicBool);

impl Drop for Sending<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// What became of the outbox (`Remote::send_waiting`): the messages of yours the host took, in order, and, when it
/// refused a line (or won't be reached again), why, with the messages dropped.
#[derive(Default)]
struct Went {
    got: Vec<String>,
    refused: Option<(String, Vec<String>)>,
}

impl Remote {
    pub(super) fn new(host_id: &str, driver: Driver, link: Arc<HostLink>, seen: &Path) -> Remote {
        let cursor = Cursor { path: seen.join(format!("{host_id}.json")), session: host_id.to_string(), host: host_key(&link), seq: 0 };
        Remote { host_id: host_id.to_string(), driver, link, cursor: Mutex::new(cursor), running: AtomicBool::new(false), pid: AtomicI32::new(0), closing: AtomicBool::new(false), queue: Mutex::new(None), outbox: Mutex::default(), sending: AtomicBool::new(false), refused: Mutex::default() }
    }

    pub(super) fn seq(&self) -> u64 {
        crate::locking::lock(&self.cursor, "hosts: a session's cursor").seq
    }

    pub(super) fn set_cursor(&self, seq: u64) {
        crate::locking::lock(&self.cursor, "hosts: a session's cursor").set(seq);
    }

    /// Read up to `seq`, not kept yet: `named` keeps it (one write, so its place is never kept as 0 meanwhile).
    pub(super) fn read_to(&self, seq: u64) {
        crate::locking::lock(&self.cursor, "hosts: a session's cursor").seq = seq;
    }

    /// Known by the conversation's id now (Codex picks its own once it's open).
    pub(super) fn named(&self, session_id: &str) {
        let mut c = crate::locking::lock(&self.cursor, "hosts: a session's cursor");
        c.session = session_id.to_string();
        c.save();
        c.forget_others();
    }

    /// Its records after what's been read, from the host, as they come.
    pub(super) fn attach(&self) -> Result<(), Failed> {
        self.link.try_request(json!({ "op": "attach", "session": self.host_id, "after": self.seq() })).map(|_| ())
    }

    /// Lines of Cue's own (an answer, a stop, a reply to the agent) to the agent.
    pub(super) fn write_lines(&self, lines: &[String]) -> Result<(), String> {
        self.put(lines, None)
    }

    /// A request of Cue's own to the agent (an MCP server turned on or off, its list asked for): handed to the host
    /// now, or Err saying why not. Never held for a connection that's down, nor queued behind lines held for one: a
    /// switch flipped while the machine was out of reach must not flip it minutes later, and one asked for while
    /// held lines are sent waited behind them (the outbox) with nothing said (#1530).
    pub(super) fn write_now(&self, lines: &[String]) -> Result<(), String> {
        if !self.link.connected() {
            return Err(UNREACHABLE.into());
        }
        for line in lines {
            match self.link.try_request(json!({ "op": "write", "session": self.host_id, "line": line, "msg": next_msg() })) {
                Ok(_) => {}
                Err(Failed::Unreachable(_)) => return Err(UNREACHABLE.into()),
                Err(Failed::Refused(e)) => return Err(format!("the machine's cue-host refused it: {e}")),
            }
        }
        Ok(())
    }

    /// Your message to the agent. Ok once it's with the host, or held until the connection is back.
    pub(super) fn send_message(&self, text: &str) -> Result<(), String> {
        self.put(&self.driver.message(text), Some(text))
    }

    /// Your message under id `id` (#2023), and whether it carries it. The host knows it by the same id (#2040), so
    /// taking it back lets go that one message there too (`drop_message`).
    pub(super) fn send_marked(&self, text: &str, id: &str) -> Result<bool, String> {
        let (lines, marked) = self.driver.message_marked(text, id);
        self.put_as(&lines, Some(text), Some(id)).map(|()| marked)
    }

    /// What Codex held for an overdue Compact, each with its words, so one the host refuses is said not taken.
    pub(super) fn compact_overdue(&self) -> Result<(), String> {
        self.driver.send_overdue(|line, text| self.put(&[line.to_string()], Some(text)))
    }

    pub(super) fn send_with_images(&self, text: &str, images: &[super::Image], model: Option<&str>) -> Result<(), String> {
        self.put(&self.driver.message_with_images(text, images, model), Some(text))
    }

    pub(super) fn send_with_model(&self, text: &str, model: &str) -> Result<(), String> {
        self.put(&self.driver.message_with_model(text, model), Some(text))
    }

    /// `lines` after any still waiting, then as many sent as can be. Err when the host refused them (or can't be
    /// reached and won't be again): what was waiting before them is said not taken, and these are the caller's to say.
    fn put(&self, lines: &[String], text: Option<&str>) -> Result<(), String> {
        self.put_as(lines, text, None)
    }

    /// The same, the first line under id `id` when given (the rest, if any, under ids of their own: the host skips an
    /// id it has written).
    fn put_as(&self, lines: &[String], text: Option<&str>, id: Option<&str>) -> Result<(), String> {
        let ids: Vec<String> = (0..lines.len()).map(|n| id.filter(|_| n == 0).map_or_else(next_msg, str::to_string)).collect();
        self.outbox().extend(ids.iter().zip(lines).map(|(msg, l)| Pending { msg: msg.clone(), what: Going::Line { line: l.clone(), text: text.map(str::to_string) } }));
        self.said(self.send_waiting(), text);
        // Another thread sends them, then: until they're with the host, held for the connection, or refused.
        while self.sending.load(Ordering::SeqCst) && self.outbox().iter().any(|p| ids.contains(&p.msg)) {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let mut refused = crate::locking::lock(&self.refused, "hosts: lines refused");
        match refused.iter().position(|(id, _)| ids.contains(id)).and_then(|i| refused.remove(i)) {
            Some((_, why)) => Err(why),
            None => Ok(()),
        }
    }

    /// What's waiting sent, now the connection is back: each message of yours with the host said received, any the
    /// host refuses said not taken.
    pub(super) fn flush(&self) {
        self.said(self.send_waiting(), None);
    }

    /// `went` said: earlier messages held for the connection went with this one (`mine`, its sender's to say).
    fn said(&self, went: Went, mine: Option<&str>) {
        self.received(went.got.into_iter().filter(|t| Some(t.as_str()) != mine));
        let Some((why, dropped)) = went.refused else { return };
        eprintln!("cue: couldn't hand {} what was waiting for it: {why}", self.host_id);
        self.not_taken(dropped.into_iter().filter(|t| Some(t.as_str()) != mine), &why);
    }

    fn outbox(&self) -> crate::locking::Guard<'_, VecDeque<Pending>> {
        crate::locking::lock(&self.outbox, "hosts: a session's outbox")
    }

    /// This thread the outbox's sender; None when another is.
    fn sender(&self) -> Option<Sending<'_>> {
        (!self.sending.swap(true, Ordering::SeqCst)).then(|| Sending(&self.sending))
    }

    /// Whether lines for it are held for a connection that is down (#1346): a message given it now waits with them.
    pub(super) fn holding(&self) -> bool {
        self.outbox().iter().any(Pending::is_line)
    }

    /// Whether anything waits to go to its host.
    pub(super) fn waiting(&self) -> bool {
        !self.outbox().is_empty()
    }

    /// Your message `text` (under id `id`, "" for none), held for the connection, taken out so it's never sent again (#1790: you cancelled it).
    /// True when it was held. One whose write got no answer may have reached the host after all: that one Cue can't
    /// take back, only stop sending.
    pub(super) fn cancel(&self, text: &str, id: &str) -> bool {
        // As the hub handed it: its pictures' paths after the words.
        let (text, after) = (text.trim(), format!("{} /", text.trim()));
        // The one crossing now is past taking back.
        let crossing = if self.sending.load(Ordering::SeqCst) && self.link.connected() { self.outbox().front().map(|p| p.msg.clone()) } else { None };
        let is_it = |p: &Pending| Some(&p.msg) != crossing.as_ref() && ((!id.is_empty() && p.msg == id) || (!text.is_empty() && p.text().map(str::trim).is_some_and(|t| t == text || t.starts_with(&after))));
        let mut out = self.outbox();
        let n = out.len();
        out.retain(|p| !is_it(p));
        out.len() < n
    }

    /// Messages of yours now with the host, said so with the outbox let go.
    fn received(&self, texts: impl IntoIterator<Item = String>) {
        for t in texts {
            self.driver.received(&t);
        }
    }

    /// No line waiting goes any more (its agent stopped, or its host lost it): each message of yours in them said not
    /// taken. What it read is still told: its host would hand it to the next start.
    pub(super) fn drop_pending(&self, why: &str) {
        let dropped = drop_lines(&mut self.outbox());
        self.not_taken(dropped, why);
    }

    /// Reported with the outbox let go: whoever hears it may send again.
    fn not_taken(&self, texts: impl IntoIterator<Item = String>, why: &str) {
        for t in texts {
            self.driver.not_taken(&t, why);
        }
    }

    /// What's waiting, sent in order: all of it with the host now, or held for a connection that's coming back (the first
    /// sent again then, under the same id: if it got there before, the host skips it). Nothing when another thread is
    /// sending: that one takes what was added meanwhile too.
    fn send_waiting(&self) -> Went {
        let mut went = Went::default();
        while let Some(_sending) = self.sender() {
            if !self.send_each(&mut went) {
                return went;
            }
            drop(_sending);
            // Added as this one finished, its giver seeing a sender at work.
            if self.outbox().is_empty() {
                return went;
            }
        }
        went
    }

    /// The outbox, one after another, until it's empty (true) or one can't go (false).
    fn send_each(&self, went: &mut Went) -> bool {
        loop {
            let (msg, line, text, req) = match self.outbox().front() {
                Some(p) => (p.msg.clone(), p.is_line(), p.text().map(str::to_string), p.request(&self.host_id)),
                None => return true,
            };
            if let Some(t) = &text {
                sent_as(&msg, t);
            }
            let said = self.link.try_request(req);
            let mut out = self.outbox();
            match said {
                Err(Failed::Unreachable(e)) if self.link.comes_back() => {
                    eprintln!("cue: {} line(s) for {} held until cue-host is back ({e})", out.len(), self.host_id);
                    return false;
                }
                Err(e) if line => {
                    let why = e.to_string();
                    let mut refused = crate::locking::lock(&self.refused, "hosts: lines refused");
                    refused.extend(out.iter().filter(|p| p.is_line()).map(|p| (p.msg.clone(), why.clone())));
                    let over = refused.len().saturating_sub(SENT_KEPT);
                    refused.drain(..over);
                    went.refused = Some((why, drop_lines(&mut out)));
                }
                said => {
                    if let Err(e) = said {
                        eprintln!("cue: couldn't tell cue-host {} read a message: {e}", self.host_id);
                    }
                    // Unless it was taken out meanwhile (its agent stopped).
                    if out.front().is_some_and(|p| p.msg == msg) {
                        out.pop_front();
                    }
                    went.got.extend(text);
                }
            }
        }
    }

    /// Your message under id `id` out of the host's inbox (`Hosted::drop_message`).
    pub(super) fn drop_message(&self, id: &str) -> Dropped {
        match self.link.try_request(json!({ "op": "drop", "session": self.host_id, "msg": id })) {
            Ok(v) if v["dropped"] == true => Dropped::Out { handed: v["handed"] != false },
            Ok(_) => Dropped::NotThere,
            Err(e) => {
                eprintln!("cue: cue-host couldn't drop a message taken back from {}: {e}", self.host_id);
                Dropped::Cant
            }
        }
    }

    /// Messages it read: the host lets them go from its inbox (`Hosted::took`), told again until it has.
    pub(super) fn took(&self, text: Option<&str>) {
        self.outbox().push_back(Pending { msg: next_msg(), what: Going::Took(text.map(str::to_string)) });
        self.flush();
    }

    /// Whether its host has heard of every message it read, told now if not: its next start is handed what the host
    /// takes for unread.
    pub(super) fn told_what_it_read(&self) -> bool {
        if self.outbox().iter().all(Pending::is_line) {
            return true;
        }
        // Another thread sending: it tells them itself, or lets go.
        let Some(_sending) = std::iter::repeat_with(|| self.sender().or_else(|| { std::thread::sleep(std::time::Duration::from_millis(20)); None })).take(1000).flatten().next() else { return false };
        let told: Vec<(String, Value)> = self.outbox().iter().filter(|p| !p.is_line()).map(|p| (p.msg.clone(), p.request(&self.host_id))).collect();
        for (msg, req) in told {
            if matches!(self.link.try_request(req), Err(Failed::Unreachable(_))) {
                return false;
            }
            self.outbox().retain(|p| p.msg != msg);
        }
        true
    }

    /// Closed in its host: the messages it held that weren't all in the agent's input yet, gone with it (#1373; none
    /// from a host from before it said).
    pub(super) fn close(&self) -> Vec<String> {
        self.closing.store(true, Ordering::SeqCst);
        match self.link.request(json!({ "op": "close", "session": self.host_id })) {
            Ok(v) => dropped(&v),
            Err(e) => {
                eprintln!("cue: couldn't close {} in cue-host: {e}", self.host_id);
                vec![]
            }
        }
    }

    /// Set right by what its host says of it now (#1206). Its exit can be missed: a host that lost records numbers
    /// the ones after at or below where Cue has read, so Cue passes them over, its `Exited` among them, and the
    /// session stays running here while the host has it ended (every message refused). A host that has fewer
    /// records than Cue has read gets Cue's place set back to its last, so what it keeps next isn't passed over too.
    /// Once Cue has read all it has and it isn't running there, it's said to have exited, as its record would have.
    /// True when that was so.
    pub(super) fn match_host(&self, info: &cue_host::proto::SessionInfo) -> bool {
        if info.last_seq < self.seq() {
            eprintln!("cue: cue-host has {}'s records to {} only, Cue had read to {}: read from there", self.host_id, info.last_seq, self.seq());
            self.set_cursor(info.last_seq);
        }
        // Records not handled yet: its exit, if it's there, is on its way.
        if info.running || self.seq() < info.last_seq || !self.running.swap(false, Ordering::SeqCst) {
            return false;
        }
        eprintln!("cue: {} isn't running in cue-host, but its exit never reached Cue: said now", self.host_id);
        if !self.closing.load(Ordering::SeqCst) {
            self.driver.exited(info.code);
        }
        true
    }

    /// One record, once: its line made sense of (and any reply written), Cue's own line read back, its exit said.
    /// One whose handling panics (#1207) is said in the log and passed over: the session's records go on, and its
    /// place moves past it, so a Cue that starts again doesn't read it again and stop there each time.
    pub(super) fn handle(&self, e: Event) {
        let record = match e {
            Event::Gap { from } => {
                if self.seq() + 1 < from {
                    eprintln!("cue: cue-host no longer has {}'s records before {from}", self.host_id);
                    self.set_cursor(from - 1);
                }
                return;
            }
            Event::Record { record } => record,
            // A file copy's (tails.rs), never a session's.
            Event::Tail { .. } => return,
        };
        if record.seq <= self.seq() {
            return;
        }
        let seq = record.seq;
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.take_record(seq, record.what))).is_err() {
            eprintln!("cue: record {seq} of {} couldn't be handled (it panicked): passed over", self.host_id);
        }
        self.set_cursor(seq);
    }

    fn take_record(&self, seq: u64, what: What) {
        match what {
            What::Out(line) => {
                let replies = self.driver.read_as(&line, &record_id(&host_key(&self.link), seq, &line));
                if let Err(e) = self.write_lines(&replies) {
                    eprintln!("cue: couldn't reply to {}: {e}", self.host_id);
                }
            }
            What::Err(line) => self.driver.error_line(line),
            What::In(line) => self.driver.wrote(&line),
            What::Delivered(msg) => match sent_words(&msg) {
                Some(text) => self.driver.delivered(&text),
                None => eprintln!("cue: cue-host delivered {msg} to {}, a message Cue no longer knows", self.host_id),
            },
            What::Note(n) => {
                eprintln!("cue: cue-host on {}: {n}", self.host_id);
                crate::send_timing::host_note(&self.host_id, &n);
                if not_reading_note(&n) {
                    self.driver.not_reading();
                }
            }
            What::Exited(code) => {
                self.running.store(false, Ordering::SeqCst);
                if !self.closing.load(Ordering::SeqCst) {
                    self.driver.exited(code);
                }
            }
        }
    }
}

/// What names record `seq` of the host at `host`, its line `line`, for good: the same each time it's read, by any build
/// (FNV-1a, whose sums don't change from one Rust to the next). With the line, since a host set up afresh in the same
/// place counts from 1 again.
fn record_id(host: &str, seq: u64, line: &str) -> String {
    let sum = line.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{host}|{seq}|{sum:016x}")
}

/// Whether a host's note says the agent isn't reading its input (cue-host's server.rs, `Said::Slow`): hosts from
/// #1345 on write it in these words, so an older host on another machine is understood too.
fn not_reading_note(note: &str) -> bool {
    note.ends_with("it isn't reading its input")
}

/// The messages of yours among `lines`, each once.
fn texts(lines: impl Iterator<Item = Pending>) -> Vec<String> {
    let mut seen: Vec<String> = vec![];
    for t in lines.filter_map(|p| p.text().map(str::to_string)) {
        if !seen.contains(&t) {
            seen.push(t);
        }
    }
    seen
}

/// The lines in `out` taken out, what's told of messages read left in: the messages of yours among them.
fn drop_lines(out: &mut VecDeque<Pending>) -> Vec<String> {
    let (lines, told): (VecDeque<Pending>, VecDeque<Pending>) = out.drain(..).partition(Pending::is_line);
    *out = told;
    texts(lines.into_iter())
}

/// Which host a mark is for: where it lives (a build's folder on this Mac, or on a machine). Each host numbers a
/// session's records on its own, so a place read on one host is no measure of another's (#1383).
pub(super) fn host_key(link: &HostLink) -> String {
    link.home().display().to_string()
}

/// Where Cue last read a session to, as kept: the host's id for it, the last record read, and the host it was read
/// on (None for a mark kept before marks said, #1383).
#[derive(Debug, Clone)]
pub(super) struct Mark {
    pub host_id: String,
    pub seq: u64,
    pub host: Option<String>,
}

impl Mark {
    /// Whether it was read on the host at `key`.
    pub(super) fn on(&self, key: &str) -> bool {
        self.host.as_deref() == Some(key)
    }
}

/// The last record Cue handled of a session the host runs, kept on disk with the conversation's id and the host it
/// was read on, so a Cue that starts again knows where it was, and on which host. Written as each record is handled
/// (a small file, rewritten whole). Twice: `<id>.json`, which every build of Cue reads, and `<id>.place`, which only
/// builds from #2073 on know. An older build opened by mistake writes its own place over the first, with no host in it
/// and maybe from another host's count: taken for this host's, it had the lead's whole run carried out a second time.
/// The second says where this host was really read to (`Cursor::mark`).
pub(super) struct Cursor {
    path: PathBuf,
    /// The conversation's id (what Cue knows it by).
    session: String,
    /// The host this place was read on (`host_key`).
    host: String,
    seq: u64,
}

impl Cursor {
    fn set(&mut self, seq: u64) {
        self.seq = seq;
        self.save();
    }

    fn save(&self) {
        let body = json!({ "session": self.session, "seq": self.seq, "host": self.host }).to_string();
        let tmp = self.path.with_extension("tmp");
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        for path in [&self.path.with_extension(PLACE), &self.path] {
            if std::fs::write(&tmp, &body).and_then(|()| std::fs::rename(&tmp, path)).is_err() {
                eprintln!("cue: couldn't keep where {} was read to", self.session);
            }
        }
    }

    /// What's kept in `path` (a `.json` file of `dir`), as (conversation, mark). One with no host in it, beside a place
    /// of this build's own, was written by an older Cue since: the host is the one the place says, and it was read at
    /// least to there. Never less: an old turn is never carried out twice.
    fn mark(path: &Path) -> Option<(String, Mark)> {
        let host_id = path.file_stem()?.to_string_lossy().into_owned();
        let read = |p: &Path| -> Option<(String, Mark)> {
            let v: Value = serde_json::from_slice(&std::fs::read(p).ok()?).ok()?;
            Some((v["session"].as_str()?.to_string(), Mark { host_id: host_id.clone(), seq: v["seq"].as_u64().unwrap_or(0), host: v["host"].as_str().map(str::to_string) }))
        };
        let (session, mut m) = read(path)?;
        if m.host.is_none() {
            if let Some((_, own)) = read(&path.with_extension(PLACE)).filter(|(s, _)| *s == session) {
                m = Mark { seq: own.seq.max(m.seq), ..own };
            }
        }
        Some((session, m))
    }

    /// Those in `dir` not written for a month (as the host drops a session's log: host/server.rs FORGOTTEN).
    pub(super) fn prune(dir: &Path) {
        let Ok(files) = std::fs::read_dir(dir) else { return };
        for f in files.flatten() {
            let old = f.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age > FORGOTTEN);
            if old {
                let _ = std::fs::remove_file(f.path());
            }
        }
    }

    /// The host's id for conversation `session` and the last record read, from what's kept in `dir`.
    /// More than one can claim it: a Codex session is started under an id of Cue's and named once Codex picks its
    /// own, so resumed later (under that own id) it has a second, and the first's run is over. The one under the
    /// conversation's own id wins, then the one written last.
    pub(super) fn find(dir: &Path, session: &str) -> Option<Mark> {
        Self::claiming(dir, session)
            .into_iter()
            .max_by_key(|(m, written)| (m.host_id == session, *written))
            .map(|(m, _)| m)
    }

    /// Every file in `dir` that claims conversation `session`: its mark, and when it was written.
    fn claiming(dir: &Path, session: &str) -> Vec<(Mark, std::time::SystemTime)> {
        let Ok(files) = std::fs::read_dir(dir) else { return vec![] };
        files
            .flatten()
            .filter(|f| f.path().extension().is_some_and(|e| e == "json"))
            .filter_map(|f| {
                let written = f.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                Self::mark(&f.path()).filter(|(s, _)| s == session).map(|(_, m)| (m, written))
            })
            .collect()
    }

    /// The others that claim this one's conversation, dropped: its run under them is over (one conversation runs
    /// once), and left there one could be found instead of this one.
    fn forget_others(&self) {
        let (Some(dir), Some(own)) = (self.path.parent(), self.path.file_stem()) else { return };
        let own = own.to_string_lossy();
        for (m, _) in Self::claiming(dir, &self.session).into_iter().filter(|(m, _)| m.host_id != own) {
            for ext in ["json", PLACE] {
                let _ = std::fs::remove_file(dir.join(format!("{}.{ext}", m.host_id)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    /// The host's own words for a line that isn't going in are read as "not reading"; its other notes aren't (#1361).
    #[test]
    fn the_hosts_not_reading_note_is_known() {
        assert!(super::not_reading_note("a line of 40829 bytes to its input isn't all in after 500 ms: it isn't reading its input"));
        assert!(!super::not_reading_note("a line to its input went in after 2100 ms"));
        assert!(!super::not_reading_note("1 message(s) it hadn't read handed to it as it starts"));
    }
}

/// The messages a host's answer to `close` says went with the agent, not all in its input yet.
fn dropped(answer: &serde_json::Value) -> Vec<String> {
    answer["dropped"].as_array().map(|a| a.iter().filter_map(|t| t.as_str().map(str::to_string)).collect()).unwrap_or_default()
}
