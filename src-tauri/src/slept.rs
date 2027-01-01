//! How long a machine was awake (#1984): silence, for the stuck timers, is only time it was. While a machine sleeps
//! nothing on it writes, so on waking everything at work looked silent for as long as it had slept. Cue reads how long
//! this Mac has slept since it started (the kernel keeps two clocks: one that stops while it sleeps, one that doesn't)
//! once a second, and keeps each sleep it finds as a nap. Kept in `slept.json`, so a Cue restarted after a sleep
//! still knows of it.
//!
//! A session is judged by its own machine's sleep, never by this Mac's. Another machine says how long it has slept
//! each time Cue hears from it again (machines/hooks/watch.rs). While Cue can't hear from it, or only just does again (the copies
//! of its sessions' logs still catching up), nothing says whether its sessions are silent, so their time stands still.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

/// Less asleep than this between two looks is no nap (the two clocks read a moment apart, a busy Mac).
const NAP_MIN_MS: u64 = 2_000;
/// A wake shorter than this between two naps is part of the sleep: a Mac asleep wakes for a minute now and then to
/// look for mail, its screen dark and nothing really at work.
const BRIEF_WAKE_MS: u64 = 2 * 60_000;
/// Naps kept: the newest.
const NAPS_MAX: usize = 100;
/// A machine's beat comes every second: none for this long, and Cue isn't hearing from it.
const UNHEARD_MS: u64 = 60_000;
/// Heard from again for this long: its logs' copies are here too, and its sessions can be judged.
const SETTLED_MS: u64 = 2 * 60_000;

/// What a machine runs to say how long it has slept since it started (ms): its clock that goes on in sleep less the
/// one that stops (macOS, then Linux). Nothing where it has no perl: it's taken as awake.
pub(crate) const ASK: &str = r#"perl -MTime::HiRes=clock_gettime -e 'printf "%d\n", 1000 * ($^O eq "darwin" ? clock_gettime(4) - clock_gettime(8) : clock_gettime(7) - clock_gettime(1))' 2>/dev/null; true"#;

/// One machine's sleep as Cue has seen it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Naps {
    /// The last look (ms) and how long it had slept since it started then (ms). 0: never looked.
    at: u64,
    total: u64,
    /// Each sleep, from when till when (ms), oldest first.
    naps: Vec<(u64, u64)>,
}

impl Naps {
    /// A look at `now`: it has slept `total` ms since it started. Whether it slept since the last one. That nap ended
    /// just now, as far as Cue knows (a machine is looked at as it wakes).
    fn look(&mut self, now: u64, total: u64) -> bool {
        // Less than before: it restarted, so what it slept since isn't known.
        let slept = if self.at == 0 { 0 } else { total.saturating_sub(self.total) };
        let from = now.saturating_sub(slept).max(self.at);
        (self.at, self.total) = (now, total);
        if slept < NAP_MIN_MS {
            return false;
        }
        match self.naps.last_mut() {
            Some(last) if from.saturating_sub(last.1) < BRIEF_WAKE_MS => last.1 = now.max(last.1),
            _ => self.naps.push((from, now)),
        }
        let over = self.naps.len().saturating_sub(NAPS_MAX);
        self.naps.drain(..over);
        true
    }

    /// How long it was awake between `from` and `to`.
    fn awake(&self, from: u64, to: u64) -> u64 {
        let asleep: u64 = self.naps.iter().map(|(a, b)| (*b).min(to).saturating_sub((*a).max(from))).sum();
        to.saturating_sub(from).saturating_sub(asleep)
    }
}

/// When Cue hears from another machine: since when without a gap, the last beat, and the last one its sessions
/// could be judged at.
#[derive(Clone, Copy, Debug, Default)]
struct Heard {
    since: u64,
    last: u64,
    judged: u64,
}

/// Every machine's naps ("" this Mac) and beats, by `key`.
#[derive(Debug, Default)]
pub(crate) struct Seen {
    naps: HashMap<String, Naps>,
    heard: HashMap<String, Heard>,
    /// Naps changed since they were last saved, and since the window was last told.
    unsaved: bool,
}

impl Seen {
    fn look(&mut self, key: &str, now: u64, total: u64) {
        let n = self.naps.entry(key.to_string()).or_default();
        let first = n.at == 0;
        self.unsaved |= n.look(now, total) || (first && !key.is_empty());
    }

    /// A beat of machine `key` at `now`: whether Cue hears from it again, after a while without.
    fn beat(&mut self, key: &str, now: u64) -> bool {
        let h = self.heard.entry(key.to_string()).or_default();
        let again = now.saturating_sub(h.last) >= UNHEARD_MS;
        if again {
            h.since = now;
        }
        h.last = now;
        if now.saturating_sub(h.since) >= SETTLED_MS {
            h.judged = now;
        }
        again
    }

    fn awake(&self, key: &str, from: u64, now: u64) -> u64 {
        // One Cue never watched is judged by the time alone.
        let to = match self.heard.get(key) {
            Some(h) if now.saturating_sub(h.last) >= UNHEARD_MS || h.last.saturating_sub(h.since) < SETTLED_MS => h.judged.min(now),
            _ => now,
        };
        self.naps.get(key).map_or(to.saturating_sub(from), |n| n.awake(from, to))
    }
}

static SEEN: std::sync::Mutex<Option<Seen>> = std::sync::Mutex::new(None);

/// `f` on what's kept, with this Mac's sleep looked at just now.
fn with<T>(f: impl FnOnce(&mut Seen) -> T) -> T {
    let (now, total) = (crate::clock::now_ms(), slept_ms());
    let run = |s: &mut Seen| {
        if let Some(total) = total {
            s.look("", now, total);
        }
        f(s)
    };
    #[cfg(test)]
    if let Some(seen) = crate::clock::fake::seen() {
        let mut s = crate::locking::lock(&seen, "slept");
        return run(&mut s);
    }
    let mut s = crate::locking::lock(&SEEN, "slept");
    run(s.get_or_insert_with(Seen::default))
}

fn file() -> std::path::PathBuf {
    crate::server::cue_dir().join("slept.json")
}

fn read(path: &Path) -> HashMap<String, Naps> {
    std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// At start, before the first look: the naps an earlier Cue kept. Read with no lock held, and never later: the times
/// are asked for under the hub's store.
pub(crate) fn load() {
    let kept = read(&file());
    let mut s = crate::locking::lock(&SEEN, "slept");
    s.get_or_insert_with(Seen::default).naps.extend(kept);
}

fn save(path: &Path, naps: &HashMap<String, Naps>) {
    let next = path.with_extension("json.next");
    let text = serde_json::to_vec(naps).unwrap_or_default();
    if let Err(e) = std::fs::write(&next, text).and_then(|()| std::fs::rename(&next, path)) {
        eprintln!("cue: couldn't save when the machines slept: {e}");
    }
}

/// Each second's look (server::tick): whether a machine's sleep was found since the last one (saved; the window shows
/// times worked out from it).
pub(crate) fn note() -> bool {
    let found = with(|s| std::mem::take(&mut s.unsaved).then(|| s.naps.clone()));
    let Some(naps) = found else { return false };
    if !cfg!(test) {
        save(&file(), &naps);
    }
    true
}

/// A machine as it's kept here: its name as its logs' folder is called (`log_mirror::dir_name`).
fn key(machine: &str) -> String {
    crate::machines::log_mirror::dir_name(machine)
}

/// A beat from `machine`: whether Cue hears from it again after a while without (it's asked how long it slept).
pub(crate) fn heard(machine: &str) -> bool {
    let (k, now) = (key(machine), crate::clock::now_ms());
    with(|s| s.beat(&k, now))
}

/// Ask `machine` how long it has slept, and keep it. Waits on the machine: never with a lock held.
pub(crate) fn ask(m: &crate::machines::Machine) {
    if let Ok(said) = crate::machines::run(&m.host, ASK) {
        told(&m.name, &said);
    }
}

/// `machine` answered `ASK` with `said` (its last line, after what a login shell may print).
pub(crate) fn told(machine: &str, said: &str) {
    let Some(total) = said.lines().rev().find_map(|l| l.trim().parse::<u64>().ok()) else { return };
    let (k, now) = (key(machine), crate::clock::now_ms());
    with(|s| s.look(&k, now, total));
}

/// How long `machine` ("" this Mac) was awake between `from` and `now` (ms): how long something on it that last moved
/// at `from` has been silent.
pub(crate) fn awake_ms(machine: &str, from: u64, now: u64) -> u64 {
    let k = key(machine);
    with(|s| s.awake(&k, from, now))
}

/// Whether `machine` ("" this Mac) slept and has been awake only briefly since: awake for a minute between two sleeps,
/// its screen dark, it's slow at everything, and what's silent on it says nothing yet (#2162).
pub(crate) fn dozing(machine: &str, now: u64) -> bool {
    let k = key(machine);
    with(|s| s.naps.get(&k).and_then(|n| n.naps.last()).is_some_and(|(_, end)| now.saturating_sub(*end) < BRIEF_WAKE_MS))
}

/// The same for what log `path` tells of: one copied from another machine is that machine's.
pub(crate) fn awake_ms_of(path: &str, from: u64, now: u64) -> u64 {
    awake_ms(&machine_of(path), from, now)
}

/// The machine log `path` was copied from ("" one of this Mac's own), as it's kept here.
fn machine_of(path: &str) -> String {
    let there = Path::new(path).strip_prefix(crate::server::cue_dir().join("machines")).ok();
    there.and_then(|p| p.components().next()).map(|c| c.as_os_str().to_string_lossy().into_owned()).unwrap_or_default()
}

/// How long this machine has slept since it started (ms); None where that can't be read.
pub(crate) fn slept_ms() -> Option<u64> {
    #[cfg(test)]
    if let Some(ms) = crate::clock::fake::slept_ms() {
        return Some(ms);
    }
    #[cfg(target_os = "macos")]
    {
        #[repr(C)]
        struct Timebase {
            numer: u32,
            denom: u32,
        }
        extern "C" {
            fn mach_continuous_time() -> u64;
            fn mach_absolute_time() -> u64;
            fn mach_timebase_info(info: *mut Timebase) -> i32;
        }
        let mut tb = Timebase { numer: 0, denom: 0 };
        // SAFETY: plain reads of the kernel's clocks into a struct this function owns.
        let (ok, cont, abs) = unsafe { (mach_timebase_info(&mut tb), mach_continuous_time(), mach_absolute_time()) };
        if ok != 0 || tb.denom == 0 {
            return None;
        }
        let ns = (cont.saturating_sub(abs) as u128) * tb.numer as u128 / tb.denom as u128;
        Some((ns / 1_000_000) as u64)
    }
    #[cfg(target_os = "linux")]
    {
        let read = |clock: libc::clockid_t| {
            let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
            // SAFETY: a plain read of a kernel clock into a struct this closure owns.
            (unsafe { libc::clock_gettime(clock, &mut ts) } == 0).then(|| ts.tv_sec as u64 * 1000 + ts.tv_nsec as u64 / 1_000_000)
        };
        Some(read(libc::CLOCK_BOOTTIME)?.saturating_sub(read(libc::CLOCK_MONOTONIC)?))
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: u64 = 60_000;
    /// When the tests' time starts (any time after 1970).
    const T: u64 = 1_000_000_000;

    #[test]
    fn only_time_awake_counts_and_a_brief_wake_is_part_of_the_sleep() {
        let mut n = Naps::default();
        assert!(!n.look(T, 7 * MIN), "what it slept before the first look isn't known");
        assert!(!n.look(T + 10 * MIN, 7 * MIN));
        // Eight hours asleep, a dark minute awake, an hour more.
        assert!(n.look(T + 490 * MIN, 487 * MIN) && n.look(T + 551 * MIN, 547 * MIN));
        assert_eq!(n.naps, [(T + 10 * MIN, T + 551 * MIN)]);
        assert_eq!(n.awake(T, T + 556 * MIN), 15 * MIN, "ten before it, five after");
        assert_eq!(n.awake(T + 552 * MIN, T + 556 * MIN), 4 * MIN, "all since");
        assert_eq!(n.awake(T + 100 * MIN, T + 200 * MIN), 0);
        // Restarted: its count starts again, and nothing is taken for sleep.
        assert!(!n.look(T + 600 * MIN, 0));
        assert_eq!(n.awake(T + 551 * MIN, T + 600 * MIN), 49 * MIN);
    }

    #[test]
    fn another_machines_sessions_go_by_its_own_sleep_once_it_has_been_heard_from_a_while() {
        // Awake all along, or asleep for 100 minutes of it.
        for (slept, silent) in [(0, 485 * MIN), (100 * MIN, 385 * MIN)] {
            goes_by_its_own_sleep(slept, silent);
        }
    }

    fn goes_by_its_own_sleep(slept: u64, silent: u64) {
        let mut s = Seen::default();
        let beats = |s: &mut Seen, from: u64, to: u64| (from..=to).step_by(1000).fold(false, |a, t| s.beat("box", t) || a);
        assert_eq!(s.awake("box", T, T + 30 * MIN), 30 * MIN, "one never watched");
        s.look("", T, 0);
        s.look("box", T, 0);
        assert!(beats(&mut s, T, T + 10 * MIN));
        // This Mac sleeps for eight hours: box isn't heard from, then is again.
        s.look("", T + 490 * MIN, 480 * MIN);
        assert_eq!(s.awake("", T + 10 * MIN, T + 491 * MIN), MIN);
        assert_eq!(s.awake("box", T + 8 * MIN, T + 490 * MIN), 2 * MIN, "nothing says it's silent");
        assert!(beats(&mut s, T + 490 * MIN, T + 491 * MIN), "heard from again");
        assert_eq!(s.awake("box", T + 8 * MIN, T + 491 * MIN), 2 * MIN, "its logs may still be on their way");
        s.look("box", T + 491 * MIN, slept);
        assert!(!beats(&mut s, T + 491 * MIN, T + 493 * MIN));
        assert_eq!(s.awake("box", T + 8 * MIN, T + 493 * MIN), silent, "silent, less what it slept itself");
    }

    #[test]
    fn naps_outlive_a_restart_of_cue() {
        let path = std::env::temp_dir().join(format!("cue-slept-{}.json", std::process::id()));
        let mut s = Seen::default();
        s.look("", T, 0);
        s.look("", T + 60 * MIN, 50 * MIN);
        save(&path, &s.naps);
        let again = Seen { naps: read(&path), ..Default::default() };
        std::fs::remove_file(&path).unwrap();
        assert_eq!(again.awake("", T, T + 61 * MIN), 11 * MIN);
        assert!(read(&path).is_empty(), "none kept yet");
    }

    #[test]
    fn a_copied_log_is_its_machines() {
        let _turn = crate::db::test_turn();
        let copy = crate::server::cue_dir().join("machines/box/s1/subagents/agent-a.jsonl");
        assert_eq!((machine_of(&copy.to_string_lossy()).as_str(), machine_of("/w/s1.jsonl").as_str()), ("box", ""));
    }

    #[test]
    fn this_machine_says_how_long_it_has_slept_and_the_question_asked_of_others_says_the_same() {
        let a = slept_ms();
        if cfg!(any(target_os = "macos", target_os = "linux")) {
            assert!(a.is_some());
            assert!(slept_ms() >= a, "it only grows");
        }
        let said = std::process::Command::new("/bin/sh").arg("-c").arg(ASK).output().unwrap();
        // No perl: it says nothing.
        if let (Ok(ms), Some(a)) = (String::from_utf8_lossy(&said.stdout).trim().parse::<u64>(), a) {
            assert!(ms.abs_diff(a) < 60_000, "{ms} and {a}");
        }
    }
}
