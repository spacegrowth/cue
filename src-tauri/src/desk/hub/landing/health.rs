//! Machines that can't take work (#1398). A machine whose disk is nearly full, that didn't answer when Cue asked it
//! what it has (desk/hub/landing/fit.rs), or whose last new session failed to start, takes no new session: its Desks'
//! new items go to the next place their settings allow, or wait for it and say why (`room_words`, the item's
//! `machine_off`). It's asked again every `RECHECK` while it's off, and takes work again by itself once it answers
//! with room (or a session starts there). Each Desk that sends items to it, or lands there, is told once when it goes
//! off and once when it's back: a row of its change feed, which its lead hears. Nothing is ever deleted to make room.

use crate::desk::hub::landing::lands_on::lands_on;
use crate::desk::hub::prelude::*;
use crate::desk::feed::ChangeKind;

/// Free space under which a machine takes no new session, in GB, unless its Desks say otherwise (Limits, #1551): a
/// build of an item's copy takes several.
pub(crate) const DISK_LIMIT_GB: u64 = crate::desk::lands::limits::NEW_SESSION_DISK.default as u64;
/// How often a machine that's off is asked again, so it comes back by itself.
pub(crate) const RECHECK: u64 = 60 * 1000;

/// Why a machine takes no new session now.
#[derive(Clone, Debug, PartialEq)]
pub struct Off {
    /// What's wrong, one of `DISK`, `ANSWER`, `START`: a change of only the words (the free space) isn't said again.
    pub kind: &'static str,
    /// In plain words: "only 0.1 GB free (it needs 10 GB)".
    pub why: String,
    /// When it went off (ms).
    pub since: u64,
    /// When it was last asked again (ms, `due`).
    pub asked: u64,
}

pub(crate) const DISK: &str = "disk";
pub(crate) const ANSWER: &str = "answer";
pub(crate) const START: &str = "start";

/// Why `machine` ("" for this Mac) takes no new session now, or None: it may.
pub(crate) fn off<'a>(st: &'a Store, machine: &str) -> Option<&'a Off> {
    st.desk.run.machine_off.get(machine)
}

/// The name a place goes by in what's said.
pub(crate) fn shown(machine: &str) -> String {
    if machine.is_empty() { "this Mac".to_string() } else { crate::machines::display_name(machine) }
}

/// "box isn't taking work: only 0.1 GB free (it needs 10 GB)".
pub(crate) fn words(machine: &str, o: &Off) -> String {
    format!("{} isn't taking work: {}", shown(machine), o.why)
}

/// Free space `kb` on a machine that needs `need_gb`, as why it's off, or None: there's room.
pub(crate) fn disk_why(kb: u64, need_gb: u64) -> Option<String> {
    let gb = kb as f64 / (1024.0 * 1024.0);
    (gb < need_gb as f64).then(|| format!("only {gb:.1} GB free on its disk (a new session there needs {need_gb} GB)"))
}

/// The free space `machine` needs for a new session (GB): the most any Desk sending work there asks (Limits, #1551),
/// else the default. The machine is off or on for all its Desks at once.
pub(crate) fn disk_need(st: &Store, machine: &str) -> u64 {
    desks_on(st, machine).iter().map(|d| crate::desk::lands::limits::NEW_SESSION_DISK.of(d) as u64).max().unwrap_or(DISK_LIMIT_GB)
}

/// The Desks that start new items on `machine`, land there, or whose lead runs there (#1719).
fn desks_on(st: &Store, machine: &str) -> Vec<String> {
    let mut all: Vec<&String> = st.desk.spaces.keys().chain(st.desk.lead.keys()).collect();
    all.sort();
    all.dedup();
    let leads_there = |d: &str| !machine.is_empty() && crate::desk::hub::lead::lead_place::lead_machine(st, d) == machine;
    all.into_iter().filter(|d| crate::desk::hub::answer::desk_machines(d).spread().iter().any(|m| m == machine) || lands_on(st, d) == machine || leads_there(d)).cloned().collect()
}

/// `machine` is off for `now_off` (kind, why), or back (None). When that changes (not only its words), each of its
/// Desks gets one row saying so. Whether anything was said.
pub(crate) fn set(st: &mut Store, machine: &str, now_off: Option<(&'static str, String)>, now: u64) -> bool {
    let was = st.desk.run.machine_off.get(machine).map(|o| o.kind);
    // Cue's own Inbox message for it put in step (machine_inbox.rs, #1855): the first word of it since Cue started,
    // or a change.
    let first = st.desk.run.machine_heard.insert(machine.to_string());
    st.desk.run.machine_inbox_due |= first || now_off.as_ref().map(|(k, _)| *k) != was;
    let words = match (&now_off, was) {
        (None, None) => return false,
        (None, Some(k)) => {
            st.desk.run.machine_off.remove(machine);
            let inbox = if crate::desk::hub::landing::machine_inbox::to_inbox(k) { " Cue archives its message in the user's Inbox itself." } else { "" };
            format!("{} is taking work again: new sessions may start there.{inbox}", shown(machine))
        }
        (Some((kind, why)), w) => {
            let (since, asked) = match st.desk.run.machine_off.get(machine) {
                Some(o) if w == Some(*kind) => (o.since, o.asked),
                Some(o) => (now, o.asked),
                None => (now, now),
            };
            let o = Off { kind, why: why.clone(), since, asked };
            let same = w == Some(*kind);
            let inbox = if crate::desk::hub::landing::machine_inbox::to_inbox(kind) { format!(" {}", crate::desk::hub::landing::machine_inbox::LEAD_WORDS) } else { String::new() };
            let said = format!("{}. New sessions go to the next machine this Desk's settings allow, or wait for it; it's asked again every minute and takes work again by itself.{inbox}", words(machine, &o));
            st.desk.run.machine_off.insert(machine.to_string(), o);
            if same {
                return false;
            }
            said
        }
    };
    let key = format!("health:{machine}:{}:{now}", now_off.as_ref().map_or("back", |(k, _)| k));
    let mut told = false;
    for d in desks_on(st, machine) {
        told |= crate::desk::feed::add(&mut st.desk.feed, &d, "", ChangeKind::Machine, words.clone(), &key, now).is_some();
    }
    told
}

/// What a machine said to Cue's ask (`free_kb`: its free space, when it said), as whether it's off: a disk under the
/// limit is; a machine off only for not answering, or for a failed start, is back once it answers with room.
pub(crate) fn answered(st: &mut Store, machine: &str, free_kb: Option<u64>, now: u64) -> bool {
    let need = disk_need(st, machine);
    match free_kb.and_then(|kb| disk_why(kb, need)) {
        Some(why) => set(st, machine, Some((DISK, why)), now),
        None => set(st, machine, None, now),
    }
}

/// `machine` didn't answer Cue's ask (`e`, why). This Mac always answers.
pub(crate) fn no_answer(st: &mut Store, machine: &str, e: &str, now: u64) -> bool {
    if machine.is_empty() {
        return false;
    }
    let e = e.trim();
    let why = if e.is_empty() { "it didn't answer".to_string() } else { format!("it didn't answer ({e})") };
    set(st, machine, Some((ANSWER, why)), now)
}

/// A new session failed to start on `machine` (`e`, why), or started (None).
pub(crate) fn started(st: &mut Store, machine: &str, failed: Option<&str>, now: u64) -> bool {
    if machine.is_empty() {
        return false;
    }
    match failed {
        Some(e) => set(st, machine, Some((START, format!("its last new session failed to start ({})", e.trim()))), now),
        // Started: off for a failed start or no answer goes; a full disk stays until it's asked again.
        None if off(st, machine).is_some_and(|o| o.kind != DISK) => set(st, machine, None, now),
        None => false,
    }
}

/// The machines off now that are due to be asked again, each with a Desk to ask it for: marked as asked now, so a
/// tick meanwhile doesn't ask twice.
pub(crate) fn due(st: &mut Store, now: u64) -> Vec<(String, String)> {
    let ms: Vec<String> = st.desk.run.machine_off.iter().filter(|(_, o)| now.saturating_sub(o.asked) > RECHECK).map(|(m, _)| m.clone()).collect();
    let mut out = Vec::new();
    for m in ms {
        let desk = desks_on(st, &m).into_iter().next();
        match desk {
            Some(d) => {
                if let Some(o) = st.desk.run.machine_off.get_mut(&m) {
                    o.asked = now;
                }
                out.push((m, d));
            }
            // No Desk sends work there any more: nothing waits on it.
            None => _ = st.desk.run.machine_off.remove(&m),
        }
    }
    out
}

impl Hub {
    /// Rows `set` added to the Desks' feeds go out now.
    pub(crate) fn desk_health_said(&self) {
        self.desk_machine_inbox();
        self.desk_feed_flush();
        self.later(0, |h| h.desk_feed_send());
    }

    /// From the finishing tick: each machine taking no work is asked again once a minute, off the tick's thread
    /// (asking takes up to 20 seconds); it takes work again by itself once it answers with room.
    pub(crate) fn desk_health_tick(&self) {
        let now = now_ms();
        // A failed start's change (lead/new_start.rs) goes out with this tick.
        self.desk_machine_inbox();
        for (m, desk) in self.write(|st| due(st, now)) {
            self.later(0, move |h| h.desk_learn_fit(&desk, Some(&m), true));
        }
        // Leads on other machines (#1719): their machine asked, a stand-in started here or handed back.
        self.desk_lead_place_tick();
    }
}
