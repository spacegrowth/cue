//! How long each message send took, step by step, for finding stuck sends: a development aid, off unless this Mac
//! turns it on (CUE_SEND_TIMING=1 in Cue's environment, or a file named `send-timing` in Cue's own folder). Nothing in
//! the window shows it and releases never turn it on. One line per send in ~/Library/Logs/Cue/sends.log (Cue's own
//! folder when CUE_HOME points elsewhere), never the message's words. docs/dev/send-timing.md says how to read it.
//!
//! The steps, each timed from the one before:
//! - pressed: Send in the window (its own clock; a send Cue makes itself has none)
//! - cue: Cue took it (the hub's send began)
//! - gate: its turn to type into that session (another message to it goes first)
//! - handed: typed into its terminal, or handed to a session that listens or is hosted
//! - stuck: a hosted session's host said it isn't reading its input (#1361); only when that happened
//! - restarted: Cue started that session again by itself, once it had been idle a while (#1361); only when it did
//! - taken: the session said it took it (its turn began)
//!
//! A send slower than SLOW_MS ends with "SLOW: stalled at <step>", the step that took longest (or the one it never
//! reached). One still open after GIVE_UP_MS is written then, as never taken.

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

/// The steps in order, as the log names them.
const STEPS: [&str; 7] = ["pressed", "cue", "gate", "handed", "stuck", "restarted", "taken"];
/// Where "taken" is in STEPS: the send's end.
const TAKEN: usize = STEPS.len() - 1;
/// Where "handed" is: the steps after it until taken happen only sometimes, so one never reached is "taken".
const HANDED: usize = 3;

/// One send under way: when it reached each step (wall ms), whose it is, and what came of it.
#[derive(Clone, Debug, Default, PartialEq)]
struct Send {
    at: [Option<u64>; STEPS.len()],
    from: &'static str,
    /// The hub's send returned (its answer: "sent", "kept", "failed").
    returned: Option<&'static str>,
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
        s.at[0] = pressed;
        s.at[1] = Some(t);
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
    let old: Vec<String> = o.sends.iter().filter(|(_, s)| t.saturating_sub(s.at[1].unwrap_or(t)) >= GIVE_UP_MS).map(|(id, _)| id.clone()).collect();
    old.into_iter().filter_map(|id| o.sends.remove(&id).map(|s| (id, s))).collect()
}

/// The send to `sid` reached step `step` ("gate", "handed", "taken"). Taken, with the hub's send returned, it's written.
pub fn step(sid: &str, step: &str) {
    if !on() {
        return;
    }
    let Some(i) = STEPS.iter().position(|s| *s == step) else { return };
    let t = now();
    let done = with_open(|o| {
        let s = o.sends.get_mut(sid)?;
        if s.at[i].is_none() {
            s.at[i] = Some(t);
        }
        (s.at[TAKEN].is_some() && s.returned.is_some()).then(|| o.sends.remove(sid)).flatten()
    });
    if let Some(s) = done {
        write(&line(sid, &s, t, None));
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
        (how != "sent" || s.at[TAKEN].is_some()).then(|| o.sends.remove(sid)).flatten()
    });
    if let Some(s) = done {
        write(&line(sid, &s, t, None));
    }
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
    let reached: Vec<(usize, u64)> = s.at.iter().enumerate().filter_map(|(i, t)| t.map(|t| (i, t))).collect();
    if unfinished {
        let last = reached.last()?;
        let next = if last.0 >= HANDED { TAKEN } else { last.0 + 1 };
        return STEPS.get(next).filter(|_| last.0 < TAKEN).map(|n| (*n, 0));
    }
    reached.windows(2).map(|w| (STEPS[w[1].0], w[1].1.saturating_sub(w[0].1))).max_by_key(|(_, ms)| *ms)
}

/// One log line for send `s` to `sid`, written at `t`; `ended`: why it ended unfinished.
fn line(sid: &str, s: &Send, t: u64, ended: Option<&str>) -> String {
    let first = s.at.iter().flatten().next().copied().unwrap_or(t);
    let last = s.at.iter().flatten().last().copied().unwrap_or(t);
    let total = if ended.is_some() { t } else { last }.saturating_sub(first);
    let mut out = format!("{} {} from={} total={total}ms", stamp(first), short(sid), s.from);
    let mut prev: Option<u64> = None;
    for (i, at) in s.at.iter().enumerate() {
        if let Some(at) = at {
            match prev {
                Some(p) => out.push_str(&format!(" {}=+{}ms", STEPS[i], at.saturating_sub(p))),
                None => out.push_str(&format!(" {}", STEPS[i])),
            }
            prev = Some(*at);
        }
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

    /// A send by its five usual steps (pressed, cue, gate, handed, taken): never stuck or started again.
    fn send(at: [Option<u64>; 5]) -> Send {
        let [p, c, g, h, t] = at;
        Send { at: [p, c, g, h, None, None, t], from: "you", returned: Some("sent") }
    }

    #[test]
    fn a_session_cue_started_again_for_not_reading_says_so_in_its_line() {
        let s = Send { at: [Some(0), Some(10), Some(10), Some(600), Some(1100), Some(21_100), Some(23_200)], from: "you", returned: Some("sent") };
        let l = line("s1", &s, 23_200, None);
        assert!(l.ends_with("handed=+590ms stuck=+500ms restarted=+20000ms taken=+2100ms SLOW: stalled at restarted (20000ms)"), "{l}");
        // Stuck and never taken: it's taken it never reached, not the restart.
        let s = Send { at: [None, Some(0), Some(0), Some(100), Some(600), None, None], from: "you", returned: Some("sent") };
        assert!(line("s1", &s, 60_000, Some("never taken")).ends_with("SLOW: stalled before taken"));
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
        let l = line("abcdef123456", &send([Some(1000), Some(1010), Some(1010), Some(1200), Some(1500)]), 1500, None);
        assert!(l.ends_with("abcdef12 from=you total=500ms pressed cue=+10ms gate=+0ms handed=+190ms taken=+300ms"), "{l}");
    }

    #[test]
    fn a_slow_send_names_the_step_that_took_longest() {
        let l = line("s1", &send([Some(0), Some(5), Some(4005), Some(4100), Some(4300)]), 4300, None);
        assert!(l.ends_with("total=4300ms pressed cue=+5ms gate=+4000ms handed=+95ms taken=+200ms SLOW: stalled at gate (4000ms)"), "{l}");
    }

    #[test]
    fn a_send_never_taken_names_the_step_it_never_reached() {
        let l = line("s1", &send([None, Some(0), Some(0), Some(100), None]), 60_000, Some("never taken"));
        assert!(l.ends_with("total=60000ms cue gate=+0ms handed=+100ms (never taken) SLOW: stalled before taken"), "{l}");
    }

    #[test]
    fn a_kept_or_failed_send_says_so() {
        let mut s = send([None, Some(0), Some(0), None, None]);
        s.returned = Some("kept");
        assert!(line("s1", &s, 10, None).ends_with("cue gate=+0ms (kept)"));
        s.from = "cue";
        s.returned = Some("failed");
        assert!(line("s1", &s, 10, None).contains("from=cue total=0ms cue gate=+0ms (failed)"));
    }

    #[test]
    fn sends_open_too_long_are_given_up() {
        let mut o = Open::default();
        o.sends.insert("old".into(), send([None, Some(0), None, None, None]));
        o.sends.insert("new".into(), send([None, Some(50_000), None, None, None]));
        let gone: Vec<String> = give_up(&mut o, GIVE_UP_MS).into_iter().map(|(id, _)| id).collect();
        assert_eq!(gone, vec!["old".to_string()]);
        assert!(o.sends.contains_key("new"));
    }
}
