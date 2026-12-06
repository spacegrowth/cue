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
//!
//! Only `cue` and `taken` happen to every send; the others when they do. A send slower than SLOW_MS ends with "SLOW:
//! stalled at <step>", the step that took longest (or "stalled before" the one it never reached). One still open after
//! GIVE_UP_MS is written then, as never taken; one that didn't go says why (`ended`).

use std::collections::HashMap;
use std::sync::Mutex;

/// A send slower than this, Send to taken, is marked SLOW.
const SLOW_MS: u64 = 3_000;
/// A send still open this long is written as never taken.
const GIVE_UP_MS: u64 = 60_000;
/// How long a window's Send time waits for its send to begin.
const PRESS_KEPT_MS: u64 = 30_000;
/// How big sends.log gets before it becomes sends.log.1 (replacing the one there).
#[cfg_attr(test, allow(dead_code))] // tests write nothing (see `write`)
const CAP: u64 = 1 << 20;

/// The steps a send can reach, as the log names them.
const STEPS: [&str; 13] = ["pressed", "cue", "gate", "waiting", "starting", "handed", "connection", "received", "stuck", "restarted", "delivered", "queued", "taken"];

/// One send under way: each step it reached (in order, wall ms), whose it is, and what came of it.
#[derive(Clone, Debug, Default, PartialEq)]
struct Send {
    at: Vec<(&'static str, u64)>,
    from: &'static str,
    /// The hub's send returned (its answer: "sent", "kept", "failed").
    returned: Option<&'static str>,
}

impl Send {
    fn reached(&self, step: &str) -> bool {
        self.at.iter().any(|(s, _)| *s == step)
    }
}

#[derive(Default)]
struct Open {
    /// Send pressed in the window, per session, waiting for its send to begin.
    pressed: HashMap<String, u64>,
    sends: HashMap<String, Send>,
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

/// The hub began a send to `sid`; `from`: "you" or "cue". A send to it still open is written first.
pub fn begin(sid: &str, from: &'static str) {
    if !on() {
        return;
    }
    let t = now();
    let (earlier, stale) = with_open(|o| {
        let pressed = o.pressed.remove(sid).filter(|p| t.saturating_sub(*p) < PRESS_KEPT_MS && from == "you");
        let mut s = Send { from, ..Send::default() };
        s.at.extend(pressed.map(|p| ("pressed", p)));
        s.at.push(("cue", t));
        let earlier = o.sends.insert(sid.to_string(), s);
        (earlier, give_up(o, t))
    });
    if let Some(e) = earlier {
        write(&line(sid, &e, t, Some("another send to it began")));
    }
    for (id, s) in stale {
        write(&line(&id, &s, t, Some("never taken")));
    }
    watch();
}

/// The sends open longer than GIVE_UP_MS, taken out.
fn give_up(o: &mut Open, t: u64) -> Vec<(String, Send)> {
    let began = |s: &Send| s.at.iter().find(|(n, _)| *n == "cue").map_or(t, |(_, at)| *at);
    let old: Vec<String> = o.sends.iter().filter(|(_, s)| t.saturating_sub(began(s)) >= GIVE_UP_MS).map(|(id, _)| id.clone()).collect();
    old.into_iter().filter_map(|id| o.sends.remove(&id).map(|s| (id, s))).collect()
}

/// The send to `sid` reached step `step` (one of STEPS). A step it's at already isn't noted again; one it comes back to
/// (started again after ending, say) is. Taken, with the hub's send returned, it's written.
pub fn step(sid: &str, step: &str) {
    if !on() {
        return;
    }
    let Some(name) = STEPS.iter().find(|s| **s == step) else { return };
    let t = now();
    let done = with_open(|o| {
        let s = o.sends.get_mut(sid)?;
        if s.reached("taken") {
            return None;
        }
        if s.at.last().map(|(n, _)| n) != Some(name) {
            s.at.push((name, t));
        }
        (*name == "taken" && s.returned.is_some()).then(|| o.sends.remove(sid)).flatten()
    });
    if let Some(s) = done {
        write(&line(sid, &s, t, None));
    }
}

/// The send to `sid` won't be taken (`why`: it didn't wake, it was stopped, its host refused it…): written now. One
/// it took already isn't this: it's written as taken.
pub fn ended(sid: &str, why: &str) {
    if !on() {
        return;
    }
    let t = now();
    if let Some(s) = with_open(|o| o.sends.remove(sid)) {
        write(&line(sid, &s, t, (!s.reached("taken")).then_some(why)));
    }
}

/// The hub's send to `sid` returned with `answer`. Kept in Cue for the turn's end, or failed, it's written now; sent,
/// it waits for the session to take it (written then, or after GIVE_UP_MS).
pub fn returned(sid: &str, answer: &Result<String, String>) {
    if !on() {
        return;
    }
    let how = match answer {
        Err(_) => "failed",
        Ok(a) if a.starts_with("kept") => "kept",
        Ok(_) => "sent",
    };
    let t = now();
    let done = with_open(|o| {
        let s = o.sends.get_mut(sid)?;
        s.returned = Some(how);
        (how != "sent" || s.reached("taken")).then(|| o.sends.remove(sid)).flatten()
    });
    if let Some(s) = done {
        write(&line(sid, &s, t, None));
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
    s.at.windows(2).map(|w| (w[1].0, w[1].1.saturating_sub(w[0].1))).max_by_key(|(_, ms)| *ms)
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
    if total > SLOW_MS || unfinished {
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
fn stamp(ms: u64) -> String {
    let secs = (ms / 1000) as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&secs, &mut tm) };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec, ms % 1000)
}

#[cfg_attr(test, allow(dead_code))] // tests write nothing (see `write`)
fn path() -> std::path::PathBuf {
    match std::env::var_os("CUE_HOME") {
        Some(_) => crate::server::cue_dir().join("sends.log"),
        None => std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Library/Logs/Cue/sends.log"),
    }
}

/// Add `line` to sends.log, keeping it under CAP (plus the one before).
fn write(line: &str) {
    #[cfg(test)]
    {
        let _ = line;
    }
    #[cfg(not(test))]
    {
        use std::io::Write;
        let p = path();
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
        Send { at: at.to_vec(), from: "you", returned: Some("sent") }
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
    fn sends_open_too_long_are_given_up() {
        let mut o = Open::default();
        o.sends.insert("old".into(), send(&[("cue", 0)]));
        o.sends.insert("new".into(), send(&[("cue", 50_000)]));
        let gone: Vec<String> = give_up(&mut o, GIVE_UP_MS).into_iter().map(|(id, _)| id).collect();
        assert_eq!(gone, vec!["old".to_string()]);
        assert!(o.sends.contains_key("new"));
    }
}
