//! A machine still low on disk after Cue cleared what it may (#1996). What fills it then isn't Cue's to clear, and
//! nobody was told: the first word of it was "isn't taking work" (health.rs), once new sessions had stopped there.
//!
//! So after each look that cleared (disk.rs `desk_disk_place`), a machine with less free than its Desk's limit ("Clear
//! them when free is under") is said to that Desk's lead, with how much is free and what Cue cleared: once a day per
//! machine, across restarts too (the feed only knows a repeat till the lead has heard it, so when it was said is kept
//! in Cue's folder). While something builds or lands, the shared caches wait their turn: nothing is said until they
//! were cleared, or the disk has been low for `HOLD`. A machine that went off for its disk within the day was just
//! said to be; it isn't said again here till a day on. Never a message in your Inbox.

use crate::desk::feed::ChangeKind;
use crate::desk::hub::landing::copies::size_words;
use crate::desk::hub::landing::disk::{Place, Said, Seen};
use crate::desk::hub::landing::health::{off, shown, DISK};
use crate::desk::hub::prelude::*;
use std::collections::BTreeMap;

const DAY: u64 = 24 * 60 * 60 * 1000;
/// How long a Desk always at work may keep its caches from being cleared before a low disk is said all the same.
const HOLD: u64 = 3 * 60 * 60 * 1000;

fn file() -> std::path::PathBuf {
    crate::server::cue_dir().join("disk-low-said")
}

/// When each machine was last said to be low, as kept: `<ms> <machine>` a line, this Mac's with no name.
fn kept() -> BTreeMap<String, u64> {
    let text = std::fs::read_to_string(file()).unwrap_or_default();
    text.lines().filter_map(|l| l.split_once(' ')).filter_map(|(at, m)| Some((m.to_string(), at.parse().ok()?))).collect()
}

fn keep(machine: &str, now: u64) {
    let mut all = kept();
    all.insert(machine.to_string(), now);
    let text: String = all.iter().map(|(m, at)| format!("{at} {m}\n")).collect();
    if let Err(e) = std::fs::write(file(), text) {
        eprintln!("cue: desk: couldn't keep when a low disk was said: {e}");
    }
}

/// What the lead is told: `machine` has `free` KB free, under `low`, after Cue cleared what it may (`s` in this look,
/// else what `seen` has of the last day).
pub(crate) fn words(machine: &str, free: u64, low: u64, s: &Said, seen: &Seen, now: u64) -> String {
    let cleared = if s.freed() > 0 {
        format!("Cue cleared {} of build files there just now", size_words(s.freed()))
    } else if seen.cleared_kb > 0 && now.saturating_sub(seen.cleared_at) < DAY {
        format!("Cue last cleared {} there within the day, and found nothing more it may clear", size_words(seen.cleared_kb))
    } else {
        "Cue found nothing there it may clear".to_string()
    };
    let left = match s.size().saturating_sub(s.freed()) {
        // Under 1 GB: cargo's locks, a folder just used. Not what fills a disk.
        k if k < 1024 * 1024 => String::new(),
        k => format!(" ({} of build files stay for now: in use, or something is building)", size_words(k)),
    };
    format!(
        "{} is still low on disk: {} free, under this Desk's {}. {cleared}{left}; the rest isn't Cue's to clear. Find what fills it, tell the user in a line or two, and clear nothing without their yes. Said once a day; no INBOX line about it.",
        shown(machine),
        size_words(free),
        size_words(low)
    )
}

impl Hub {
    /// Place `p` was looked at with your yes (`s`), its shared caches cleared too when `trimmed`: its Desk's lead is
    /// told when it still has under `low` KB free.
    pub(crate) fn desk_disk_still_low(&self, p: &Place, s: &Said, low: u64, trimmed: bool) {
        let Some(free) = s.free_kb else { return };
        let now = now_ms();
        let last = kept().get(&p.machine).copied().unwrap_or(0);
        let told = self.write(|st| {
            let seen = st.desk.run.disk.entry(p.machine.clone()).or_default();
            if free >= low {
                seen.low_since = 0;
                return false;
            }
            if seen.low_since == 0 {
                seen.low_since = now;
            }
            let wait = !trimmed && now.saturating_sub(seen.low_since) < HOLD;
            if wait || now.saturating_sub(last.max(seen.low_said)) < DAY {
                return false;
            }
            let words = words(&p.machine, free, low, s, seen, now);
            let just_off = off(st, &p.machine).is_some_and(|o| o.kind == DISK && now.saturating_sub(o.since) < DAY);
            if just_off || st.desk.lead_sid(&p.desk).is_none() {
                return false;
            }
            st.desk.run.disk.entry(p.machine.clone()).or_default().low_said = now;
            crate::desk::feed::add(&mut st.desk.feed, &p.desk, "", ChangeKind::Machine, words, &format!("{}{}:{now}", crate::desk::feed::LOW_DISK, p.machine), now).is_some()
        });
        if told {
            keep(&p.machine, now);
            self.desk_feed_flush();
            self.later(0, |h| h.desk_feed_send());
        }
    }
}
