//! Watching: one SSH stream per machine, read a line at a time, and what runs when a machine is reached
//! or a new session shows up on it.

use super::events::{handle, log_raw};
use super::scripts::watch_script;
use super::setup::refresh_hook;
use crate::machines::{self, Machine};
use serde_json::Value;
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::process::Stdio;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

fn watchers() -> &'static Mutex<HashMap<String, Arc<std::sync::atomic::AtomicBool>>> {
    static W: OnceLock<Mutex<HashMap<String, Arc<std::sync::atomic::AtomicBool>>>> = OnceLock::new();
    W.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Watch every machine (at launch, and when one's added). One already watched is left alone.
pub fn watch_all() {
    // A watcher an earlier Cue left behind would take events away from this one: end them first.
    // Only ssh processes whose command carries the watcher's mark, nothing else that mentions it.
    machines::end_streams("# cue-watch");
    crate::machines::log_mirror::stop_strays();
    for m in machines::list() {
        watch(&m);
    }
}

pub fn watch(m: &Machine) {
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    {
        let mut w = crate::locking::lock(watchers(), "watchers");
        if w.contains_key(&m.name) {
            return;
        }
        w.insert(m.name.clone(), stop.clone());
    }
    let m = m.clone();
    std::thread::spawn(move || {
        keep_watching(&m.name, &stop, Duration::from_secs(15), || {
            let _ = stream(&m, &stop);
        })
    });
}

/// A machine's watcher: one `round` (a stream) after another until it's stopped, a `wait` between them
/// (down, asleep, offline, needs a login: tried again in a while, quietly, and at once when this Mac's network changes
/// or it wakes, #2126). A round that panics is said in the
/// log and the watcher goes on: the watchers map still says this machine is watched, so a watcher that ended
/// would never be started again and the machine's events would stop until Cue restarts.
fn keep_watching(name: &str, stop: &std::sync::atomic::AtomicBool, wait: Duration, mut round: impl FnMut()) {
    let stopped = || stop.load(std::sync::atomic::Ordering::Relaxed);
    while !stopped() {
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(&mut round)).is_err() {
            eprintln!("cue: watching machine {name} failed (it panicked): watching it again shortly");
        }
        let (until, network) = (std::time::Instant::now() + wait, crate::reach::changes());
        while !stopped() && crate::reach::changes() == network {
            let left = until.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                break;
            }
            std::thread::sleep(left.min(Duration::from_secs(1)));
        }
    }
}

/// The stream's ssh process, ended when the stream is done: also when handling a line panicked, so a watcher
/// that goes on after a panic doesn't leave the old stream running beside the new one.
struct Ended(std::process::Child);

impl Drop for Ended {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Stop watching a machine (it was removed).
pub fn unwatch(name: &str) {
    if let Some(stop) = crate::locking::lock(watchers(), "watchers").remove(name) {
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    set_disk_full(name, false);
}

/// What runs each time a machine is reached again (Cue started, or it came back from a reboot or a
/// dropped line): given the machine's name, on the watcher's own thread.
static ON_REACHED: OnceLock<Box<dyn Fn(&str) + Send + Sync>> = OnceLock::new();

pub fn on_reached(f: impl Fn(&str) + Send + Sync + 'static) {
    let _ = ON_REACHED.set(Box::new(f));
}

/// What runs each time a machine is heard from after a while without: Cue started, this Mac or the machine slept, a
/// dropped line. Given the machine, on a thread of its own.
static ON_HEARD: OnceLock<Box<dyn Fn(&Machine) + Send + Sync>> = OnceLock::new();

pub fn on_heard(f: impl Fn(&Machine) + Send + Sync + 'static) {
    let _ = ON_HEARD.set(Box::new(f));
}

/// Machines whose watcher said their disk is full (#1716), by name: kept through a dropped stream, until a beat
/// writes its stamp again.
fn full_disks() -> &'static Mutex<std::collections::BTreeSet<String>> {
    static F: OnceLock<Mutex<std::collections::BTreeSet<String>>> = OnceLock::new();
    F.get_or_init(Default::default)
}

/// What runs when a machine's disk becomes full or has space again (the window redrawn).
static ON_DISK: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

pub fn on_disk(f: impl Fn() + Send + Sync + 'static) {
    let _ = ON_DISK.set(Box::new(f));
}

/// The machines whose disk is full now, for the window (it says so on each).
pub fn disk_full() -> Vec<String> {
    crate::locking::lock(full_disks(), "full disks").iter().cloned().collect()
}

pub(crate) fn set_disk_full(name: &str, full: bool) {
    let changed = {
        let mut f = crate::locking::lock(full_disks(), "full disks");
        if full { f.insert(name.to_string()) } else { f.remove(name) }
    };
    if changed {
        if full {
            log_raw(name, "its disk is full: Cue's files there can't be written");
        }
        if let Some(f) = ON_DISK.get() {
            f();
        }
    }
}

/// One SSH stream: runs until the connection drops or the machine is removed.
pub(crate) fn stream(m: &Machine, stop: &std::sync::atomic::AtomicBool) -> Result<(), String> {
    refresh_hook(m);
    let mut child = Ended(machines::stream_command(&m.host, &watch_script()).stdout(Stdio::piped()).spawn().map_err(|e| e.to_string())?);
    let out = child.0.stdout.take().ok_or("no output")?;
    let mut reached = false;
    // The watcher said "@@full" since the last beat: its stamp couldn't be written.
    let mut full = false;
    let mut reader = BufReader::new(out);
    loop {
        if stop.load(std::sync::atomic::Ordering::Relaxed) {
            break;
        }
        let line = match capped_line(&mut reader, MAX_LINE) {
            Ok(Some(Some(l))) => l,
            // Too long to be an event: dropped, and said so in the log.
            Ok(Some(None)) => {
                log_raw(&m.name, "(a line over the size limit)");
                continue;
            }
            // The stream ended, or the line dropped.
            Ok(None) | Err(_) => break,
        };
        if line == "@@full" {
            full = true;
            set_disk_full(&m.name, true);
            continue;
        }
        if line == "@@hb" {
            set_disk_full(&m.name, std::mem::take(&mut full));
            if crate::slept::heard(&m.name) {
                if let Some(f) = ON_HEARD.get() {
                    let m = m.clone();
                    std::thread::spawn(move || f(&m));
                }
            }
            // It's alive. The first beat of a stream: the machine is reached (again), and the events
            // queued there while Cue wasn't watching (an agent that ended meanwhile) are handled already:
            // what's rebuilt on reaching it goes by what they left.
            if !reached {
                reached = true;
                machines::forget(&m.host);
                if let Some(f) = ON_REACHED.get() {
                    let name = m.name.clone();
                    std::thread::spawn(move || f(&name));
                }
            }
            continue;
        }
        match parse(&line) {
            Some((id, ev)) => handle(m, &id, ev),
            // An event Cue couldn't read: in the log, so it isn't lost without a trace.
            None if line.starts_with("@@") => log_raw(&m.name, &line),
            None => {}
        }
    }
    drop(child);
    Ok(())
}

/// The most a line from a machine may hold (an event is a few KB; a transcript's largest tool result is
/// well under this). Past it, the rest of the line is read and thrown away as it comes, so a machine
/// that never sends a newline can't make Cue keep growing.
const MAX_LINE: usize = 1024 * 1024;

/// The next line from `r`, without its newline: Ok(Some(Some(line))), or Ok(Some(None)) for a line over
/// `max` bytes (skipped whole), or Ok(None) at the end of the stream. Memory never goes past `max`.
pub(crate) fn capped_line(r: &mut impl BufRead, max: usize) -> std::io::Result<Option<Option<String>>> {
    let mut buf = Vec::new();
    let mut over = false;
    loop {
        let chunk = r.fill_buf()?;
        if chunk.is_empty() {
            // The end: a last line without its newline still counts, nothing at all doesn't.
            return Ok(if buf.is_empty() && !over { None } else if over { Some(None) } else { Some(Some(String::from_utf8_lossy(&buf).into_owned())) });
        }
        let (take, done) = match chunk.iter().position(|b| *b == b'\n') {
            Some(i) => (i + 1, true),
            None => (chunk.len(), false),
        };
        if !over {
            let keep = take - usize::from(done);
            if buf.len() + keep > max {
                over = true;
                buf = Vec::new();
            } else {
                buf.extend_from_slice(&chunk[..keep]);
            }
        }
        r.consume(take);
        if done {
            if buf.last() == Some(&b'\r') {
                buf.pop();
            }
            return Ok(Some(if over { None } else { Some(String::from_utf8_lossy(&buf).into_owned()) }));
        }
    }
}

/// "@@<id> <json>" -> (id, event).
pub(super) fn parse(line: &str) -> Option<(String, Value)> {
    let (id, json) = line.strip_prefix("@@")?.split_once(' ')?;
    if !id.chars().all(|c| c.is_ascii_digit() || c == '-') {
        return None;
    }
    Some((id.to_string(), serde_json::from_str(json).ok()?))
}

#[cfg(test)]
mod keep_watching_tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// A round that panics doesn't end the machine's watcher (#1208): it watches again after its wait.
    #[test]
    fn a_round_that_panics_is_followed_by_the_next() {
        let stop = AtomicBool::new(false);
        let mut rounds = 0;
        keep_watching("test", &stop, Duration::from_millis(10), || {
            rounds += 1;
            if rounds == 1 {
                panic!("a stream that panics (test)");
            }
            stop.store(true, Ordering::Relaxed);
        });
        assert_eq!(rounds, 2, "watched again after the panic, then stopped");
    }
}
