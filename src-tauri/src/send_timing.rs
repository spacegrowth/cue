//! Each message send, step by step, and every connection to a cue-host that drops, for finding stuck sends: a
//! development aid, off unless this Mac turns it on (CUE_SEND_TIMING=1 in Cue's environment, or a file named
//! `send-timing` in Cue's own folder). Nothing in the window shows it and releases never turn it on. One line per send
//! (and per connection lost or back) in ~/Library/Logs/Cue/sends.log (Cue's own folder when CUE_HOME points
//! elsewhere), never the message's words. docs/dev/send-timing.md says how to read it.
//!
//! The steps, in the order they happened, each timed from the one before (#1331, with #1345/#1346's facts, #1347):
//! - pressed: Send in the window (its own clock; a send Cue makes itself has none)
//! - cue: Cue took it (the hub's send began)
//! - gate: its turn to type into that session (another message to it goes first)
//! - waiting: a resting session waits for a place to start (Cue starts a few at a time)
//! - starting: Cue is starting the session for it (again, after it ended before reading it)
//! - handed: typed into its terminal, or handed to a session that listens or is hosted
//! - connection: held for the connection to its machine, which is down
//! - received: its host has it
//! - stuck: the session isn't reading its input (#1361): its host said so, or it sat idle ~10 s without taking it
//! - restarted: Cue started that session again by itself, once it had been idle a while (#1361)
//! - delivered: all of it is in the session's input
//! - queued: handed to it mid-turn; it reads it at its next step
//! - taken: the session said it took it (its turn began)
//! - shown: your message, taken, drawn so in Cue's window (#1643): the line waits for the window to draw a state sent
//!   after it was taken, so a label that stays on "Delivered" or "Queued" after the session read it (a window slow to
//!   draw) shows here as the time from taken to shown. Only while the window says when it draws.
//!
//! A message Cue kept for a session's turn end (its first line says "(kept)") gets a line of its own when it goes,
//! starting `kept cue=+…`: how long it was kept, then its steps from there (#1643: those were never timed). A reply to
//! a session's finished turn (its card's reply box) is timed as any send (#1643: those were missing too).
//!
//! Only `cue` and `taken` happen to every send; the others when they do. A send slower than SLOW_MS ends with "SLOW:
//! stalled at <step>", the step that took longest (or "stalled before" the one it never reached). One still open after
//! GIVE_UP_MS is written then, as never taken; one that didn't go says why (`ended`).
//!
//! Every send to a session stays open until it ends (#1373): a second one begun meanwhile is kept beside it, oldest
//! first. A step goes on the message it's about (#2039: yours can pass one of Cue's still waiting its turn, and one
//! message can be said taken twice, so "the oldest that hasn't reached it" put them on the wrong line): one Cue itself
//! makes, on the send this thread is making (`MAKING`); one the session or its host reports, on the send with those
//! words. What happens to the session itself (it's started again, it isn't reading) goes to every one.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

/// A send slower than this, Send to taken, is marked SLOW.
const SLOW_MS: u64 = 3_000;
/// A send still open this long is written as never taken.
const GIVE_UP_MS: u64 = 60_000;
/// A taken message of yours the window hasn't drawn this long after is written as not drawn (a hidden window).
const SHOW_GIVE_UP_MS: u64 = 30_000;
/// How long a window's Send time waits for its send to begin.
const PRESS_KEPT_MS: u64 = 30_000;
/// How big sends.log gets before it becomes sends.log.1 (replacing the one there).
#[cfg_attr(test, allow(dead_code))] // tests write nothing (see `write`)
const CAP: u64 = 1 << 20;

/// The steps a send can reach, as the log names them.
const STEPS: [&str; 13] = ["pressed", "cue", "gate", "waiting", "starting", "handed", "connection", "received", "stuck", "restarted", "delivered", "queued", "taken"];
/// The steps that happen to the session, not one line of it: each send open to it reaches them (again, if it had).
const SESSION_STEPS: [&str; 3] = ["starting", "stuck", "restarted"];

/// One send under way: each step it reached (in order, wall ms), whose it is, and what came of it.
#[derive(Clone, Debug, Default, PartialEq)]
struct Send {
    at: Vec<(&'static str, u64)>,
    from: &'static str,
    /// Which send it is, and its words (to know it by; never written).
    id: u64,
    words: String,
    /// The hub's send returned (its answer: "sent", "kept", "failed").
    returned: Option<&'static str>,
}

impl Send {
    fn reached(&self, step: &str) -> bool {
        self.at.iter().any(|(s, _)| *s == step)
    }

    /// Done with: taken, and the hub's send returned "sent"; or returned otherwise ("kept", "failed").
    fn done(&self) -> bool {
        match self.returned {
            Some("sent") => self.reached("taken"),
            Some(_) => true,
            None => false,
        }
    }
}

/// Which send a step is about.
enum Which<'a> {
    Id(u64),
    /// The one with these words: the oldest that hasn't reached the step.
    Words(&'a str),
    /// Not known: the oldest that hasn't reached it.
    Oldest,
}

thread_local! {
    /// The sends this thread is making (`begin` to `returned`), the session and id of each, innermost last: a kept
    /// message can go inside the send of the one after it.
    static MAKING: std::cell::RefCell<Vec<(String, u64)>> = const { std::cell::RefCell::new(vec![]) };
}

/// The send to `sid` this thread is making.
fn making(sid: &str) -> Option<u64> {
    MAKING.with(|m| m.borrow().iter().rev().find(|(s, _)| s == sid).map(|(_, id)| *id))
}

/// The one of `sends` with words `words`, the oldest `fits` says yes to: the very same words, else the same message as
/// an agent gives it back (a paste's spacing, its pictures' paths after it).
fn with_words(sends: &VecDeque<Send>, words: &str, fits: impl Fn(&Send) -> bool) -> Option<usize> {
    let got = crate::sessions::unwrap_pasted(words);
    if got.trim().is_empty() {
        return None;
    }
    let is = |same: &dyn Fn(&Send) -> bool| sends.iter().position(|s| same(s) && fits(s));
    let exact = |s: &Send| s.words.trim() == got.trim();
    // Said already, by the very words: not another that only starts alike.
    if sends.iter().any(exact) {
        return is(&exact);
    }
    is(&|s| crate::transcript::is_message(&got, &s.words))
}

#[derive(Default)]
struct Open {
    /// The last send's id.
    last_id: u64,
    /// Send pressed in the window, per session, waiting for its send to begin.
    pressed: HashMap<String, u64>,
    /// Every send open to each session, oldest first.
    sends: HashMap<String, VecDeque<Send>>,
    /// What each session's agent said it read lately (#1411): the words' hash and when, newest last.
    read: HashMap<String, VecDeque<(u64, u64)>>,
    /// Your sends taken and done, waiting for the window to draw them (`shown`), by session, oldest first.
    showing: Vec<(String, Send)>,
    /// When the last state went to the windows.
    state_sent: u64,
    /// Cue's window has said it drew a state: from then on your sends wait to be shown.
    window: bool,
    /// Tests only: how many times each session was said to read a message (#1535), logging on or off.
    #[cfg(test)]
    reads: HashMap<String, usize>,
    /// Tests only: what `reading` was told, by session.
    #[cfg(test)]
    reading: Vec<(String, String)>,
}

/// Tests only: what the send log was told of whether session `sid` reads its input.
#[cfg(test)]
pub fn reading_said(sid: &str) -> Vec<String> {
    with_open(|o| o.reading.iter().filter(|(s, _)| s == sid).map(|(_, w)| w.clone()).collect())
}

/// Whether session `sid` reads its input (hub/not_reading.rs): each question, its answer, and each restart or why there
/// was none, one line each. Written whether or not sends are timed (#2162): a few a day, and the only record of why a
/// session went quiet. In this Mac's own log, and nowhere else.
pub fn reading(sid: &str, what: &str) {
    eprintln!("cue: hosted session {sid}: {what}");
    #[cfg(test)]
    with_open(|o| o.reading.push((sid.to_string(), what.to_string())));
    write(&format!("{} {} reading: {}", stamp(now()), short(sid), what.replace('\n', " ")));
}

/// Tests only: how many messages session `sid` was said to read, as the send log counts them.
#[cfg(test)]
pub fn reads(sid: &str) -> usize {
    with_open(|o| o.reads.get(sid).copied().unwrap_or(0))
}

impl Open {
    /// The done sends to `sid`, taken out.
    fn take_done(&mut self, sid: &str) -> Vec<Send> {
        let Some(q) = self.sends.get_mut(sid) else { return vec![] };
        let (done, open): (VecDeque<Send>, VecDeque<Send>) = q.drain(..).partition(Send::done);
        *q = open;
        if q.is_empty() {
            self.sends.remove(sid);
        }
        done.into()
    }

    /// The done sends to `sid` to write now: yours, taken, wait instead for the window to draw them (`shown`) while
    /// it says when it draws.
    fn finished(&mut self, sid: &str) -> Vec<Send> {
        let done = self.take_done(sid);
        if !self.window {
            return done;
        }
        let (show, now): (Vec<Send>, Vec<Send>) = done.into_iter().partition(|s| s.from == "you" && s.reached("taken"));
        self.showing.extend(show.into_iter().map(|s| (sid.to_string(), s)));
        now
    }

    /// The window drew, at `t`, a state sent at `state_sent`: your sends taken by then are shown, taken out.
    fn shown(&mut self, t: u64) -> Vec<(String, Send)> {
        self.window = true;
        let sent = self.state_sent;
        let (shown, wait): (Vec<_>, Vec<_>) = std::mem::take(&mut self.showing).into_iter().partition(|(_, s)| taken_at(s) <= sent);
        self.showing = wait;
        shown.into_iter().map(|(id, mut s)| { s.at.push(("shown", t)); (id, s) }).collect()
    }

    /// Your sends taken over SHOW_GIVE_UP_MS before `t` and still not drawn, taken out.
    fn not_shown(&mut self, t: u64) -> Vec<(String, Send)> {
        let (old, wait): (Vec<_>, Vec<_>) = std::mem::take(&mut self.showing).into_iter().partition(|(_, s)| t.saturating_sub(taken_at(s)) >= SHOW_GIVE_UP_MS);
        self.showing = wait;
        old
    }
}

/// When send `s` was taken (its last step if it wasn't).
fn taken_at(s: &Send) -> u64 {
    s.at.iter().find(|(n, _)| *n == "taken").or(s.at.last()).map_or(0, |(_, at)| *at)
}

static OPEN: Mutex<Option<Open>> = Mutex::new(None);

fn with_open<T>(f: impl FnOnce(&mut Open) -> T) -> T {
    let mut open = crate::locking::lock(&OPEN, "send timing");
    f(open.get_or_insert_with(Open::default))
}

/// Whether timing is on: the environment variable, or the file in Cue's own folder. Looked at each send, so the file
/// turns it on or off without a restart.
pub fn on() -> bool {
    #[cfg(test)]
    return false;
    #[cfg(not(test))]
    on_with(std::env::var("CUE_SEND_TIMING").ok().as_deref(), crate::server::cue_dir().join("send-timing").exists())
}

fn on_with(env: Option<&str>, file: bool) -> bool {
    matches!(env, Some(v) if !v.is_empty() && v != "0") || file
}

fn now() -> u64 {
    crate::clock::now_ms()
}

/// Send was pressed in the window at `ms` (its clock) for a message to `sid`.
pub fn pressed(sid: &str, ms: u64) {
    if on() {
        with_open(|o| o.pressed.insert(sid.to_string(), ms));
    }
}

/// The hub began a send of `words` to `sid`, on this thread till `returned`; `from`: "you" or "cue". One to it still
/// open stays open beside it.
pub fn begin(sid: &str, from: &'static str, words: &str) {
    if !on() {
        return;
    }
    let t = now();
    let (stale, id) = with_open(|o| (begin_in(o, sid, from, words, t), o.last_id));
    MAKING.with(|m| m.borrow_mut().push((sid.to_string(), id)));
    for (id, s) in stale {
        write(&line(&id, &s, t, Some("never taken")));
    }
    watch();
}

/// A send to `sid` begun at `t`, after those open to it; the sends open too long, taken out.
fn begin_in(o: &mut Open, sid: &str, from: &'static str, words: &str, t: u64) -> Vec<(String, Send)> {
    let pressed = o.pressed.remove(sid).filter(|p| t.saturating_sub(*p) < PRESS_KEPT_MS && from == "you");
    o.last_id += 1;
    let mut s = Send { from, id: o.last_id, words: words.to_string(), ..Send::default() };
    s.at.extend(pressed.map(|p| ("pressed", p)));
    s.at.push(("cue", t));
    o.sends.entry(sid.to_string()).or_default().push_back(s);
    give_up(o, t)
}

/// The sends open longer than GIVE_UP_MS, taken out.
fn give_up(o: &mut Open, t: u64) -> Vec<(String, Send)> {
    let began = |s: &Send| s.at.iter().find(|(n, _)| *n == "cue").map_or(t, |(_, at)| *at);
    let mut old = vec![];
    o.sends.retain(|id, q| {
        let (gone, open): (VecDeque<Send>, VecDeque<Send>) = q.drain(..).partition(|s| t.saturating_sub(began(s)) >= GIVE_UP_MS);
        old.extend(gone.into_iter().map(|s| (id.clone(), s)));
        *q = open;
        !q.is_empty()
    });
    old
}

/// The send to `sid` this thread is making reached step `step` (one of STEPS), or, for one that happens to the session
/// (SESSION_STEPS), every one not taken. A step it's at already isn't noted again; one it comes back to
/// (started again after ending, say) is. Taken, with the hub's send returned, it's written.
pub fn step(sid: &str, step: &str) {
    step_on(sid, step, making(sid).map_or(Which::Oldest, Which::Id));
}

/// The send of `words` to `sid` reached step `step`, as its session or its host says.
pub fn step_of(sid: &str, step: &str, words: &str) {
    step_on(sid, step, if words.trim().is_empty() { Which::Oldest } else { Which::Words(words) });
}

fn step_on(sid: &str, step: &str, which: Which) {
    if !on() {
        return;
    }
    let t = now();
    for s in with_open(|o| step_in(o, sid, step, which, t)) {
        write(&line(sid, &s, t, None));
    }
}

/// `step` noted at `t` (see `step`); the sends it finished, taken out.
fn step_in(o: &mut Open, sid: &str, step: &str, which: Which, t: u64) -> Vec<Send> {
    let Some(name) = STEPS.iter().find(|s| **s == step) else { return vec![] };
    let Some(q) = o.sends.get_mut(sid) else { return vec![] };
    let fits = |s: &Send| !s.reached("taken") && !s.reached(name);
    if SESSION_STEPS.contains(name) {
        for s in q.iter_mut().filter(|s| !s.reached("taken")) {
            if s.at.last().map(|(n, _)| n) != Some(name) {
                s.at.push((name, t));
            }
        }
    } else if let Some(i) = match which {
        Which::Id(id) => q.iter().position(|s| s.id == id && fits(s)),
        Which::Words(w) => with_words(q, w, fits),
        // One still waiting its turn here can't have been taken.
        Which::Oldest => q.iter().position(|s| fits(s) && (*name != "taken" || s.reached("handed") || s.returned.is_some())),
    } {
        q[i].at.push((name, t));
    }
    o.finished(sid)
}

/// A state is on its way to the windows (hub/redraw.rs): a message taken by now is in it.
pub fn state_sent() {
    if on() {
        with_open(|o| o.state_sent = now());
    }
}

/// Cue's window drew the last state it was sent: your messages taken before it went are written, shown.
pub fn drawn() {
    if !on() {
        return;
    }
    let t = now();
    for (id, s) in with_open(|o| o.shown(t)) {
        write(&line(&id, &s, t, None));
    }
}

/// A message Cue kept for `sid` since `kept_at` goes now; `from`: "you" or "cue". Timed as `begin`, its line
/// starting with how long it was kept.
pub fn begin_kept(sid: &str, from: &'static str, words: &str, kept_at: u64) {
    if !on() {
        return;
    }
    let t = now();
    let (stale, id) = with_open(|o| {
        let stale = begin_in(o, sid, from, words, t);
        if let Some(s) = o.sends.get_mut(sid).and_then(|q| q.back_mut()) {
            s.at.insert(0, ("kept", kept_at.min(t)));
        }
        (stale, o.last_id)
    });
    MAKING.with(|m| m.borrow_mut().push((sid.to_string(), id)));
    for (id, s) in stale {
        write(&line(&id, &s, t, Some("never taken")));
    }
    watch();
}

/// Every send to `sid` still open won't be taken (`why`: it didn't wake, it was stopped, its agent exited…): written
/// now. One it took already isn't this: it's written as taken.
pub fn ended(sid: &str, why: &str) {
    if !on() {
        return;
    }
    let t = now();
    for s in with_open(|o| o.sends.remove(sid)).into_iter().flatten() {
        write(&line(sid, &s, t, (!s.reached("taken")).then_some(why)));
    }
}

/// The send of `words` to `sid` won't be taken (`why`: its host refused it): written now. The others stay open.
pub fn ended_one(sid: &str, words: &str, why: &str) {
    if !on() {
        return;
    }
    let t = now();
    if let Some(s) = with_open(|o| end_one(o, sid, words)) {
        write(&line(sid, &s, t, Some(why)));
    }
}

/// The send of `words` to `sid` not taken (the newest, when none has them), taken out.
fn end_one(o: &mut Open, sid: &str, words: &str) -> Option<Send> {
    let q = o.sends.get_mut(sid)?;
    let open = |s: &Send| !s.reached("taken");
    let i = with_words(q, words, open).or_else(|| q.iter().rposition(open))?;
    let s = q.remove(i);
    if q.is_empty() {
        o.sends.remove(sid);
    }
    s
}

/// The hub's send to `sid` returned with `answer`. Kept in Cue for the turn's end, or failed, it's written now; sent,
/// it waits for the session to take it (written then, or after GIVE_UP_MS).
pub fn returned(sid: &str, answer: &Result<String, String>) {
    let id = making(sid);
    MAKING.with(|m| {
        let mut m = m.borrow_mut();
        if let Some(i) = m.iter().rposition(|(s, _)| s == sid) {
            m.remove(i);
        }
    });
    if !on() {
        return;
    }
    let how = match answer {
        Err(_) => "failed",
        // A notice to a resting session (quiet.rs) is "held" for its next start.
        Ok(a) if a.starts_with("kept") || a.starts_with("held") => "kept",
        Ok(_) => "sent",
    };
    let t = now();
    for s in with_open(|o| returned_in(o, sid, id, how)) {
        write(&line(sid, &s, t, None));
    }
}

/// Send `id` to `sid` returned `how`; the sends that finished, taken out.
fn returned_in(o: &mut Open, sid: &str, id: Option<u64>, how: &'static str) -> Vec<Send> {
    let Some(s) = o.sends.get_mut(sid).and_then(|q| q.iter_mut().find(|s| Some(s.id) == id)) else { return vec![] };
    s.returned = Some(how);
    o.finished(sid)
}

/// Session `sid`'s host noted `note` in its record (#1411: "a line of N bytes to its input isn't all in…", "…went in
/// after N ms", "…didn't go in"): one line, so a watcher over this log sees what the host's record alone shows, with
/// the time, whatever Cue made of the message.
pub fn host_note(sid: &str, note: &str) {
    if on() {
        write(&format!("{} {} host: {}", stamp(now()), short(sid), note.replace('\n', " ")));
    }
}

/// Words shorter than this are said twice on purpose ("yes"): reading them again isn't "read again".
const READ_AGAIN_CHARS: usize = 20;
/// How long words a session read are kept to see whether it reads them again.
const READ_AGAIN_MS: u64 = 10 * 60_000;
/// The most kept per session.
const READ_KEPT: usize = 20;

/// Session `sid`'s agent says it read `text` (its stream's own echo, once per message it reads). The same words read
/// again within READ_AGAIN_MS are one line, "read again": a message that went in twice (#1411).
pub fn read(sid: &str, text: &str) {
    #[cfg(test)]
    with_open(|o| *o.reads.entry(sid.to_string()).or_default() += 1);
    if !on() {
        return;
    }
    let t = now();
    if with_open(|o| read_in(o, sid, text, t)) {
        write(&format!("{} {} read again: the same message, {} characters, went in a second time", stamp(t), short(sid), text.trim().chars().count()));
    }
}

/// `read` at `t`: whether it read those words already.
fn read_in(o: &mut Open, sid: &str, text: &str, t: u64) -> bool {
    let words = text.trim();
    if words.chars().count() < READ_AGAIN_CHARS {
        return false;
    }
    let h = {
        use std::hash::{Hash, Hasher};
        let mut s = std::collections::hash_map::DefaultHasher::new();
        words.hash(&mut s);
        s.finish()
    };
    let q = o.read.entry(sid.to_string()).or_default();
    q.retain(|(_, at)| t.saturating_sub(*at) < READ_AGAIN_MS);
    let again = q.iter().any(|(x, _)| *x == h);
    q.push_back((h, t));
    while q.len() > READ_KEPT {
        q.pop_front();
    }
    again
}

/// A line of its own, with the time: something about a connection that isn't one send's step (#1790: a host that
/// never read a request, its connection made again).
pub fn note(what: &str) {
    if on() {
        write(&format!("{} {what}", stamp(now())));
    }
}

/// The connection to the cue-host `to` names ("this Mac", or a machine's) dropped (`why`): one line, whether or not a
/// send is under way. `ConnectionDown::back` writes when it's made again.
pub fn connection_lost(to: &str, why: &str) -> ConnectionDown {
    let since = now();
    if on() {
        write(&format!("{} connection lost: cue-host on {to} ({why})", stamp(since)));
    }
    ConnectionDown { to: to.to_string(), since, tries: 0 }
}

/// A dropped connection being made again: how long it's been down and how many tries it took.
pub struct ConnectionDown {
    to: String,
    since: u64,
    tries: u32,
}

impl ConnectionDown {
    /// One more try that didn't connect.
    pub fn failed_try(&mut self) {
        self.tries += 1;
    }

    /// It's made again: written with how long it was down.
    pub fn back(self) {
        if on() {
            write(&connection_back(&self, now()));
        }
    }
}

fn connection_back(d: &ConnectionDown, t: u64) -> String {
    format!("{} connection back: cue-host on {} after {}ms down, {} failed tries", stamp(t), d.to, t.saturating_sub(d.since), d.tries)
}

/// Once on, a thread looks every few seconds for sends that never ended, so one stuck for good is written too.
fn watch() {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        let _ = std::thread::Builder::new().name("send-timing".into()).spawn(|| loop {
            std::thread::sleep(std::time::Duration::from_secs(5));
            let t = now();
            for (id, s) in with_open(|o| give_up(o, t)) {
                write(&line(&id, &s, t, Some("never taken")));
            }
            for (id, s) in with_open(|o| o.not_shown(t)) {
                write(&line(&id, &s, t, Some("the window didn't draw it taken")));
            }
        });
    });
}

/// The step a send stalled on: the one it never reached after the last it did (`unfinished`), else the longest.
fn stalled(s: &Send, unfinished: bool) -> Option<(&'static str, u64)> {
    if unfinished {
        let last = s.at.last()?.0;
        let next = match last {
            "taken" => return None,
            "pressed" => "cue",
            "cue" => "gate",
            "gate" | "waiting" | "starting" => "handed",
            _ => "taken",
        };
        return Some((next, 0));
    }
    // Kept for its turn's end is waiting on purpose (its first line said so), not a stall.
    s.at.windows(2).filter(|w| w[0].0 != "kept").map(|w| (w[1].0, w[1].1.saturating_sub(w[0].1))).max_by_key(|(_, ms)| *ms)
}

/// One log line for send `s` to `sid`, written at `t`; `ended`: why it ended unfinished.
fn line(sid: &str, s: &Send, t: u64, ended: Option<&str>) -> String {
    let first = s.at.first().map_or(t, |a| a.1);
    let last = s.at.last().map_or(t, |a| a.1);
    let total = if ended.is_some() { t } else { last }.saturating_sub(first);
    let mut out = format!("{} {} from={} total={total}ms", stamp(first), short(sid), s.from);
    let mut prev: Option<u64> = None;
    for (name, at) in &s.at {
        match prev {
            Some(p) => out.push_str(&format!(" {name}=+{}ms", at.saturating_sub(p))),
            None => out.push_str(&format!(" {name}")),
        }
        prev = Some(*at);
    }
    match (s.returned, ended) {
        (_, Some(why)) => out.push_str(&format!(" ({why})")),
        (Some("sent"), _) | (None, _) => {}
        (Some(how), _) => out.push_str(&format!(" ({how})")),
    }
    let unfinished = ended.is_some();
    // Slow is from when it went: the time it was kept for its turn's end doesn't count.
    let went = if s.at.first().map(|a| a.0) == Some("kept") { s.at.get(1).map_or(first, |a| a.1) } else { first };
    if if ended.is_some() { t } else { last }.saturating_sub(went) > SLOW_MS || unfinished {
        if let Some((at, ms)) = stalled(s, unfinished) {
            if unfinished {
                out.push_str(&format!(" SLOW: stalled before {at}"));
            } else {
                out.push_str(&format!(" SLOW: stalled at {at} ({ms}ms)"));
            }
        }
    }
    out
}

/// The session's id as far as the log needs it.
fn short(sid: &str) -> &str {
    sid.get(..8).unwrap_or(sid)
}

/// `ms` as this Mac's local time ("2026-12-05 10:11:12.345").
pub(crate) fn stamp(ms: u64) -> String {
    let secs = (ms / 1000) as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&secs, &mut tm) };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec, ms % 1000)
}

#[cfg_attr(test, allow(dead_code))] // tests write nothing (see `write`)
fn path(file: &str) -> std::path::PathBuf {
    match std::env::var_os("CUE_HOME") {
        Some(_) => crate::server::cue_dir().join(file),
        None => std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Library/Logs/Cue").join(file),
    }
}

/// Add `line` to sends.log, keeping it under CAP (plus the one before). By the way's asks go here too (btw.rs).
pub(crate) fn write(line: &str) {
    write_in("sends.log", line);
}

/// Add `line` to log `file` beside sends.log, kept to the same size.
pub(crate) fn write_in(file: &str, line: &str) {
    #[cfg(test)]
    {
        let _ = (file, line);
    }
    #[cfg(not(test))]
    {
        use std::io::Write;
        let p = path(file);
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if std::fs::metadata(&p).map(|m| m.len() > CAP).unwrap_or(false) {
            let _ = std::fs::rename(&p, p.with_extension("log.1"));
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
            let _ = writeln!(f, "{line}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A send that reached `at`'s steps, in that order, and returned "sent".
    fn send(at: &[(&'static str, u64)]) -> Send {
        Send { at: at.to_vec(), from: "you", returned: Some("sent"), ..Send::default() }
    }

    // One send at a time to a session, or steps told in order: each on the oldest it can be.
    fn begin_in(o: &mut Open, sid: &str, from: &'static str, t: u64) -> Vec<(String, Send)> {
        super::begin_in(o, sid, from, "", t)
    }

    fn step_in(o: &mut Open, sid: &str, step: &str, t: u64) -> Vec<Send> {
        super::step_in(o, sid, step, Which::Oldest, t)
    }

    fn returned_in(o: &mut Open, sid: &str, how: &'static str) -> Vec<Send> {
        let id = o.sends.get(sid).and_then(|q| q.iter().find(|s| s.returned.is_none())).map(|s| s.id);
        super::returned_in(o, sid, id, how)
    }

    fn end_newest(o: &mut Open, sid: &str) -> Option<Send> {
        end_one(o, sid, "")
    }

    #[test]
    fn a_session_cue_started_again_for_not_reading_says_so_in_its_line() {
        let s = send(&[("pressed", 0), ("cue", 10), ("gate", 10), ("handed", 600), ("stuck", 1100), ("restarted", 21_100), ("taken", 23_200)]);
        let l = line("s1", &s, 23_200, None);
        assert!(l.ends_with("handed=+590ms stuck=+500ms restarted=+20000ms taken=+2100ms SLOW: stalled at restarted (20000ms)"), "{l}");
        // Stuck and never taken: it's taken it never reached, not the restart.
        let s = send(&[("cue", 0), ("gate", 0), ("handed", 100), ("stuck", 600)]);
        assert!(line("s1", &s, 60_000, Some("never taken")).ends_with("SLOW: stalled before taken"));
    }

    #[test]
    fn a_hosted_send_logs_each_fact_its_host_reports_in_the_order_they_came() {
        // Resting: waits for a place, is started, its host has it, all of it is in, then it's read.
        let s = send(&[("cue", 0), ("gate", 1), ("waiting", 2), ("starting", 4002), ("handed", 5500), ("received", 5510), ("delivered", 5600), ("taken", 7000)]);
        let l = line("s1", &s, 7000, None);
        assert!(l.ends_with("cue gate=+1ms waiting=+1ms starting=+4000ms handed=+1498ms received=+10ms delivered=+90ms taken=+1400ms SLOW: stalled at starting (4000ms)"), "{l}");
        // Its host can say delivered before Cue hears received: logged as they came, not re-ordered.
        let s = send(&[("cue", 0), ("gate", 0), ("handed", 10), ("delivered", 20), ("received", 30), ("taken", 40)]);
        assert!(line("s1", &s, 40, None).ends_with("handed=+10ms delivered=+10ms received=+10ms taken=+10ms"));
    }

    #[test]
    fn a_send_held_for_a_dropped_connection_shows_the_wait() {
        let s = send(&[("cue", 0), ("gate", 0), ("handed", 50), ("connection", 60), ("received", 40_060), ("delivered", 40_100), ("taken", 41_000)]);
        assert!(line("s1", &s, 41_000, None).ends_with("connection=+10ms received=+40000ms delivered=+40ms taken=+900ms SLOW: stalled at received (40000ms)"));
    }

    #[test]
    fn a_send_that_didnt_wake_says_why_and_where_it_stopped() {
        let s = send(&[("cue", 0), ("gate", 0), ("starting", 10)]);
        let l = line("s1", &s, 9000, Some("didn't wake: it wouldn't start"));
        assert!(l.ends_with("total=9000ms cue gate=+0ms starting=+10ms (didn't wake: it wouldn't start) SLOW: stalled before handed"), "{l}");
    }

    #[test]
    fn a_connection_back_says_how_long_it_was_down() {
        let d = ConnectionDown { to: "this Mac".into(), since: 1000, tries: 3 };
        assert!(connection_back(&d, 16_000).ends_with("connection back: cue-host on this Mac after 15000ms down, 3 failed tries"));
    }

    #[test]
    fn off_unless_the_variable_or_the_file_says_on() {
        assert!(!on_with(None, false));
        assert!(!on_with(Some(""), false));
        assert!(!on_with(Some("0"), false));
        assert!(on_with(Some("1"), false));
        assert!(on_with(None, true));
        // Tests never turn it on, whatever this Mac says.
        assert!(!on());
    }

    #[test]
    fn a_quick_send_is_one_line_of_steps_with_no_slow_mark() {
        let l = line("abcdef123456", &send(&[("pressed", 1000), ("cue", 1010), ("gate", 1010), ("handed", 1200), ("taken", 1500)]), 1500, None);
        assert!(l.ends_with("abcdef12 from=you total=500ms pressed cue=+10ms gate=+0ms handed=+190ms taken=+300ms"), "{l}");
    }

    #[test]
    fn a_slow_send_names_the_step_that_took_longest() {
        let l = line("s1", &send(&[("pressed", 0), ("cue", 5), ("gate", 4005), ("handed", 4100), ("taken", 4300)]), 4300, None);
        assert!(l.ends_with("total=4300ms pressed cue=+5ms gate=+4000ms handed=+95ms taken=+200ms SLOW: stalled at gate (4000ms)"), "{l}");
    }

    #[test]
    fn a_send_never_taken_names_the_step_it_never_reached() {
        let l = line("s1", &send(&[("cue", 0), ("gate", 0), ("handed", 100)]), 60_000, Some("never taken"));
        assert!(l.ends_with("total=60000ms cue gate=+0ms handed=+100ms (never taken) SLOW: stalled before taken"), "{l}");
    }

    #[test]
    fn a_kept_or_failed_send_says_so() {
        let mut s = send(&[("cue", 0), ("gate", 0)]);
        s.returned = Some("kept");
        assert!(line("s1", &s, 10, None).ends_with("cue gate=+0ms (kept)"));
        s.from = "cue";
        s.returned = Some("failed");
        assert!(line("s1", &s, 10, None).contains("from=cue total=0ms cue gate=+0ms (failed)"));
    }

    #[test]
    fn a_second_send_to_a_session_leaves_the_first_open_and_each_keeps_its_own_steps() {
        let mut o = Open::default();
        assert!(begin_in(&mut o, "s1", "cue", 0).is_empty());
        assert!(step_in(&mut o, "s1", "gate", 0).is_empty());
        assert!(step_in(&mut o, "s1", "handed", 10).is_empty());
        assert!(returned_in(&mut o, "s1", "sent").is_empty());
        step_in(&mut o, "s1", "received", 20);
        // A second send while the first is still on its way: nothing is written out, both stay open.
        assert!(begin_in(&mut o, "s1", "you", 1000).is_empty());
        assert_eq!(o.sends["s1"].len(), 2);
        step_in(&mut o, "s1", "gate", 1000);
        step_in(&mut o, "s1", "handed", 1010);
        assert!(returned_in(&mut o, "s1", "sent").is_empty());
        // Its host has the second too: it's the second's step, the first had it already.
        step_in(&mut o, "s1", "received", 1020);
        // The session isn't reading: both are stuck.
        step_in(&mut o, "s1", "stuck", 1500);
        let names = |s: &Send| s.at.iter().map(|(n, _)| *n).collect::<Vec<_>>();
        assert_eq!(names(&o.sends["s1"][0]), ["cue", "gate", "handed", "received", "stuck"]);
        assert_eq!(names(&o.sends["s1"][1]), ["cue", "gate", "handed", "received", "stuck"]);
        // Read in order: the first is taken and written as taken, the second stays open until it is too.
        let done = step_in(&mut o, "s1", "taken", 2000);
        assert_eq!(done.len(), 1);
        assert_eq!(done[0].from, "cue");
        assert!(!line("s1", &done[0], 2000, None).contains("another send"));
        let done = step_in(&mut o, "s1", "taken", 2100);
        assert_eq!((done.len(), done[0].from), (1, "you"));
        assert!(!o.sends.contains_key("s1"));
    }

    #[test]
    fn one_send_refused_ends_only_itself() {
        let mut o = Open::default();
        begin_in(&mut o, "s1", "cue", 0);
        returned_in(&mut o, "s1", "sent");
        begin_in(&mut o, "s1", "you", 10);
        let refused = end_newest(&mut o, "s1").unwrap();
        assert_eq!(refused.from, "you");
        assert_eq!(o.sends["s1"].len(), 1, "the one before it is still on its way");
        assert_eq!(o.sends["s1"][0].from, "cue");
    }

    #[test]
    fn the_same_words_read_twice_by_a_session_are_read_again_but_short_ones_and_old_ones_are_not() {
        let mut o = Open::default();
        let long = "Desk item #1 (task): the same brief, long enough to count";
        assert!(!read_in(&mut o, "s1", long, 0), "first read");
        assert!(read_in(&mut o, "s1", &format!("  {long}\n"), 5_000), "read again");
        assert!(!read_in(&mut o, "s2", long, 5_000), "another session's is its own");
        assert!(!read_in(&mut o, "s1", "yes", 0) && !read_in(&mut o, "s1", "yes", 1), "a short one is said twice on purpose");
        assert!(!read_in(&mut o, "s1", long, 5_000 + READ_AGAIN_MS), "long after, it's a new message");
    }

    /// Your send to `sid`, begun at `t0` and taken at `taken`, the hub's send returned "sent".
    fn taken_send(o: &mut Open, sid: &str, t0: u64, taken: u64) -> Vec<Send> {
        begin_in(o, sid, "you", t0);
        step_in(o, sid, "gate", t0);
        step_in(o, sid, "handed", t0 + 1);
        returned_in(o, sid, "sent");
        step_in(o, sid, "taken", taken)
    }

    #[test]
    fn your_message_taken_waits_for_the_window_to_draw_it_and_says_how_long_that_took() {
        // #1643: the session took it 60 ms on, the window drew it 4 s after that: the label lagged, not the lead.
        let mut o = Open::default();
        assert!(o.shown(0).is_empty(), "the window says it draws");
        assert!(taken_send(&mut o, "s1", 1000, 1060).is_empty(), "taken, not written: it waits to be shown");
        o.state_sent = 1000;
        assert!(o.shown(2000).is_empty(), "a state sent before it was taken doesn't show it");
        o.state_sent = 5000;
        let shown = o.shown(5060);
        assert_eq!(shown.len(), 1);
        let l = line(&shown[0].0, &shown[0].1, 5060, None);
        assert!(l.ends_with("from=you total=4060ms cue gate=+0ms handed=+1ms taken=+59ms shown=+4000ms SLOW: stalled at shown (4000ms)"), "{l}");
        assert!(o.showing.is_empty());
    }

    #[test]
    fn cues_own_sends_and_sends_before_the_window_draws_are_written_at_taken() {
        let mut o = Open::default();
        assert_eq!(taken_send(&mut o, "s1", 0, 50).len(), 1, "no window has said it draws: written as before");
        o.shown(0);
        begin_in(&mut o, "s1", "cue", 100);
        returned_in(&mut o, "s1", "sent");
        assert_eq!(step_in(&mut o, "s1", "taken", 150).len(), 1, "Cue's own: nothing of yours to show");
    }

    #[test]
    fn a_taken_message_the_window_never_draws_is_written_after_a_while() {
        let mut o = Open::default();
        o.shown(0);
        taken_send(&mut o, "s1", 1000, 1100);
        assert!(o.not_shown(1100 + SHOW_GIVE_UP_MS - 1).is_empty());
        let old = o.not_shown(1100 + SHOW_GIVE_UP_MS);
        assert_eq!(old.len(), 1);
        let l = line(&old[0].0, &old[0].1, 1100 + SHOW_GIVE_UP_MS, Some("the window didn't draw it taken"));
        assert!(l.contains("taken=+99ms (the window didn't draw it taken)"), "{l}");
    }

    #[test]
    fn a_kept_message_says_how_long_it_was_kept_and_isnt_slow_for_it() {
        // Kept 12 s for the lead's turn to end, then in and taken at once.
        let mut s = send(&[("kept", 0), ("cue", 12_000), ("gate", 12_000), ("handed", 12_010), ("taken", 12_100)]);
        let l = line("s1", &s, 12_100, None);
        assert!(l.ends_with("from=you total=12100ms kept cue=+12000ms gate=+0ms handed=+10ms taken=+90ms"), "{l}");
        // Slow after it went: named by its own steps, never by the keeping.
        s.at.push(("shown", 16_100));
        assert!(line("s1", &s, 16_100, None).ends_with("SLOW: stalled at shown (4000ms)"));
    }

    #[test]
    fn sends_open_too_long_are_given_up() {
        let mut o = Open::default();
        o.sends.insert("old".into(), VecDeque::from([send(&[("cue", 0)])]));
        o.sends.insert("new".into(), VecDeque::from([send(&[("cue", 50_000)])]));
        o.sends.insert("both".into(), VecDeque::from([send(&[("cue", 0)]), send(&[("cue", 50_000)])]));
        let mut gone: Vec<String> = give_up(&mut o, GIVE_UP_MS).into_iter().map(|(id, _)| id).collect();
        gone.sort();
        assert_eq!(gone, vec!["both".to_string(), "old".to_string()]);
        assert!(o.sends.contains_key("new"));
        assert_eq!(o.sends["both"].len(), 1, "only the old one of the two");
    }

    /// A send of `words` begun at `t`: its id.
    fn begun(o: &mut Open, from: &'static str, words: &str, t: u64) -> u64 {
        super::begin_in(o, "s", from, words, t);
        o.last_id
    }

    fn on_send(o: &mut Open, id: u64, step: &str, t: u64) -> Vec<Send> {
        super::step_in(o, "s", step, Which::Id(id), t)
    }

    fn on_words(o: &mut Open, words: &str, step: &str, t: u64) -> Vec<Send> {
        super::step_in(o, "s", step, Which::Words(words), t)
    }

    #[test]
    fn one_message_said_taken_twice_doesnt_mark_the_next_one_waiting() {
        let mut o = Open::default();
        let yours = begun(&mut o, "you", "fix the header", 1_000);
        on_send(&mut o, yours, "gate", 1_001);
        on_send(&mut o, yours, "handed", 1_005);
        super::returned_in(&mut o, "s", Some(yours), "sent");
        let cues = begun(&mut o, "cue", "Note: use 8px", 1_010);
        // Yours is taken: said at the turn's start, and again by its prompt.
        assert_eq!(on_words(&mut o, "fix the header", "taken", 1_044).len(), 1);
        assert!(on_words(&mut o, "fix the header", "taken", 1_044).is_empty());
        let kept = super::returned_in(&mut o, "s", Some(cues), "kept");
        let l = line("s", &kept[0], 1_050, None);
        assert!(l.ends_with("from=cue total=0ms cue (kept)"), "never taken, only kept: {l}");
    }

    #[test]
    fn a_send_that_passes_another_at_the_gate_keeps_its_own_steps_and_answer() {
        let mut o = Open::default();
        // Cue's message begins and waits its turn at the gate; yours begins after it and goes ahead of it (#1344).
        let cues = begun(&mut o, "cue", "Note: use 8px", 1_000);
        let yours = begun(&mut o, "you", "fix the header", 1_002);
        on_send(&mut o, yours, "gate", 1_003);
        on_send(&mut o, yours, "handed", 1_010);
        super::returned_in(&mut o, "s", Some(yours), "sent");
        on_words(&mut o, "fix the header", "received", 1_012);
        let names = |s: &Send| s.at.iter().map(|(n, _)| *n).collect::<Vec<_>>();
        let (cue, you) = (&o.sends["s"][0], &o.sends["s"][1]);
        assert_eq!((names(cue), cue.returned), (vec!["cue"], None), "still waiting");
        assert_eq!((names(you), you.returned), (vec!["cue", "gate", "handed", "received"], Some("sent")));
        on_send(&mut o, cues, "gate", 1_020);
        assert_eq!(on_words(&mut o, "fix the header /tmp/shot.png", "taken", 1_044)[0].from, "you", "as the agent gives it back, its picture after it");
        assert_eq!(o.sends["s"].len(), 1);
    }

    #[test]
    fn a_message_that_only_starts_like_another_isnt_taken_for_it() {
        let mut o = Open::default();
        begun(&mut o, "you", "go", 0);
        let long = begun(&mut o, "you", "go on with the footer", 10);
        on_words(&mut o, "go on with the footer", "delivered", 20);
        assert!(!o.sends["s"][0].reached("delivered") && o.sends["s"][1].id == long && o.sends["s"][1].reached("delivered"));
        // The one refused is the one that ends.
        assert_eq!(end_one(&mut o, "s", "go").unwrap().words, "go");
    }
}
