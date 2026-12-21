//! A Desk's limits (#1551): numbers Cue waits or stops on, each the Desk's own setting, saved with how work lands
//! (`project.lands.<desk>`), shown in its settings under Limits and in its lead's <desk> block. Each starts at the value
//! Cue always had. Readers: free disk a machine needs for a new session (desk/hub/landing/health.rs), how long a
//! queued item waits for its session (desk/hub/turn/queue.rs), the size from which a fresh session is cheaper (a cold
//! session takes no new work, desk/hub/lead/run.rs; a holder or the lead is compacted, hub/cache_tick.rs) and the
//! size a holder is compacted at whatever its cache (hub/cache_tick.rs), how many idle sessions stay open (hub/close_cold.rs), how long a quiet session takes to count as stuck (desk/hub/stall/stuck.rs), how long an item's
//! finishing may sit still before the lead is told and how long a step of a check or after landing may run (#1580:
//! desk/hub/lead/feed.rs, desk/lands.rs `caps_for`), the full run's
//! quiet wait and time limit on another machine (desk/hub/landing/full_run.rs), and when item copies' shared build
//! caches are cleared (desk/hub/landing/disk.rs).

use serde_json::{json, Map, Value};

/// One limit: saved under `key` as a whole number of `unit`, in `min..=max`, `by` a press of − or +.
#[derive(Debug)]
pub struct Limit {
    pub key: &'static str,
    /// Its row's name in Settings.
    pub label: &'static str,
    /// "GB", "minutes" or "k" (thousand tokens).
    pub unit: &'static str,
    pub default: u32,
    pub min: u32,
    pub max: u32,
    pub by: u32,
    /// Its row's line under it in Settings.
    pub help: &'static str,
    /// How the lead's block says it, `{}` the value with its unit.
    pub lead: &'static str,
}

pub const NEW_SESSION_DISK: Limit = Limit { key: "new_session_disk_gb", label: "Free disk for a new session", unit: "GB", default: 10, min: 1, max: 200, by: 5, help: "A machine with less free takes no new session; its items go to the next machine or wait.", lead: "no new session on a machine under {} free" };
pub const QUEUE_WAIT: Limit = Limit { key: "queue_wait_min", label: "A queued item waits", unit: "minutes", default: 20, min: 1, max: 240, by: 5, help: "For the busy session it's next for; then a fresh session takes it.", lead: "a queued item waits {} for its busy session, then goes to new" };
/// The size past which a fresh session is cheaper than waking an old one (#1291, #1853): its one value is read where a
/// cold session takes no new work (desk/hub/lead/run.rs, hub/close_cold.rs), where a holder or the lead is compacted
/// as its cache runs out, and where the lead is compacted whatever its cache (hub/cache_tick.rs desk_role).
pub const COLD_MAX: Limit = Limit { key: "cold_max_k", label: "A fresh session is cheaper from", unit: "k", default: 200, min: 50, max: 1000, by: 25, help: "From this size, waking a session costs more than starting a fresh one: one whose cache ran out takes no new work, one holding an item is compacted in place as its cache runs out, and the lead is compacted in place at once.", lead: "fresh session cheaper from {}" };
/// The size at which a session holding an item is compacted in place whatever its cache (#1291, hub/cache_tick.rs).
pub const COMPACT_AT: Limit = Limit { key: "compact_at_k", label: "A holder is compacted at", unit: "k", default: 400, min: 100, max: 2000, by: 25, help: "A session holding an item is compacted in place once it reaches this size, its cache warm or not.", lead: "holders compact at {}" };
/// Idle sessions a Desk keeps open (#1715): past it, the longest idle close (hub/close_cold.rs `over_cap`).
pub const IDLE_MAX: Limit = Limit { key: "idle_max", label: "Idle sessions kept open", unit: "sessions", default: 12, min: 3, max: 50, by: 1, help: "Past this many, the longest idle close by themselves (never one at work or asking you); an item to check keeps its place, and Send back reopens its session.", lead: "{} idle at most" };
pub const STUCK: Limit = Limit { key: "stuck_after_min", label: "Stuck after", unit: "minutes", default: 20, min: 5, max: 240, by: 5, help: "A session at work that writes nothing this long counts as stuck, and the lead is told.", lead: "a holder silent for {} is stuck" };
pub const LANDING_STUCK: Limit = Limit { key: "landing_stuck_min", label: "Finishing stuck after", unit: "minutes", default: 15, min: 5, max: 240, by: 5, help: "An item's finishing that hasn't moved this long, with no step of it running, counts as stuck, and the lead is told.", lead: "finishing still for {} with no step running is stuck" };
pub const STEP_CAP: Limit = Limit { key: "step_cap_min", label: "One step may run", unit: "minutes", default: 15, min: 1, max: 240, by: 5, help: "A step of a check or of what runs after landing that runs longer is stopped.", lead: "a check or after-landing step stops after {}" };
pub const STEPS_CAP: Limit = Limit { key: "steps_cap_min", label: "All its steps may run", unit: "minutes", default: 30, min: 1, max: 480, by: 5, help: "All of one check's, or one item's after-landing steps, together; past it the step running is stopped.", lead: "a run's steps stop after {} in all" };
pub const FULL_QUIET: Limit = Limit { key: "full_run_quiet_min", label: "All tests wait for quiet", unit: "minutes", default: 30, min: 0, max: 240, by: 5, help: "The run of every test waits up to this long for nothing to be building or installing, then runs anyway.", lead: "the full test run waits up to {} for quiet" };
pub const FULL_LIMIT: Limit = Limit { key: "full_run_limit_min", label: "All tests on another machine", unit: "minutes", default: 90, min: 15, max: 480, by: 15, help: "With no answer in this long, Cue stops waiting and runs them on this Mac.", lead: "a full run on another machine gets {}, then runs here" };
pub const COPIES_CAP: Limit = Limit { key: "copies_cap_gb", label: "Shared build files up to", unit: "GB", default: 30, min: 1, max: 500, by: 5, help: "A shared build cache bigger than this is cleared whole when nothing is building.", lead: "shared build caches over {} are cleared" };
pub const COPIES_LOW: Limit = Limit { key: "copies_low_gb", label: "Clear them when free is under", unit: "GB", default: 20, min: 1, max: 500, by: 5, help: "Under this free on a machine's disk, they're cleared whatever their size.", lead: "or any size under {} free" };

/// Every limit, in Settings' order.
pub const ALL: [&Limit; 13] = [&NEW_SESSION_DISK, &QUEUE_WAIT, &COLD_MAX, &COMPACT_AT, &IDLE_MAX, &STUCK, &LANDING_STUCK, &STEP_CAP, &STEPS_CAP, &FULL_QUIET, &FULL_LIMIT, &COPIES_CAP, &COPIES_LOW];

impl Limit {
    /// The number in `v`, when it's in range.
    pub fn read(&self, v: &Value) -> Option<u32> {
        v.as_u64().filter(|n| (self.min as u64..=self.max as u64).contains(n)).map(|n| n as u32)
    }

    /// Desk `desk`'s value in config `c`: what it saved, else the default.
    pub fn in_config(&self, c: &Value, desk: &str) -> u32 {
        super::stored(c, desk).and_then(|s| s.get(self.key)).and_then(|v| self.read(v)).unwrap_or(self.default)
    }

    /// Desk `desk`'s value now.
    pub fn of(&self, desk: &str) -> u32 {
        self.in_config(&crate::config::load(), desk)
    }

    /// Desk `desk`'s value now, minutes in ms.
    pub fn ms(&self, desk: &str) -> u64 {
        self.of(desk) as u64 * 60_000
    }

    /// Desk `desk`'s value now, GB in KB.
    pub fn kb(&self, desk: &str) -> u64 {
        self.of(desk) as u64 * 1024 * 1024
    }

    /// Desk `desk`'s value now, thousands of tokens in tokens.
    pub fn tokens(&self, desk: &str) -> u64 {
        self.of(desk) as u64 * 1000
    }

    /// `n` with its unit: "10 GB", "20 minutes", "200k".
    pub fn said(&self, n: u32) -> String {
        match self.unit {
            "k" => format!("{n}k"),
            "minutes" if n == 1 => "1 minute".into(),
            u => format!("{n} {u}"),
        }
    }
}

/// The limit saved under `key`, if it's one.
pub fn by_key(key: &str) -> Option<&'static Limit> {
    ALL.into_iter().find(|l| l.key == key)
}

/// Each limit's value for Desk `desk` in config `c`, for Settings' `set`.
pub fn values_in(c: &Value, desk: &str) -> Map<String, Value> {
    ALL.iter().map(|l| (l.key.to_string(), json!(l.in_config(c, desk)))).collect()
}

/// What Settings draws each row from.
pub fn view() -> Vec<Value> {
    ALL.iter().map(|l| json!({ "key": l.key, "label": l.label, "unit": l.unit, "default": l.default, "min": l.min, "max": l.max, "by": l.by, "help": l.help })).collect()
}

/// `save`'s limits into `out`, each not there yet: as `value` gives it (in range, else why not), else kept as `saved`
/// has it, so a save from the lead or an older window keeps them.
pub fn to_save(value: &Value, saved: Option<&Value>, out: &mut Map<String, Value>) -> Result<(), String> {
    for l in ALL {
        if out.contains_key(l.key) {
            continue;
        }
        let n = match value.get(l.key) {
            Some(v) => Some(l.read(v).ok_or(format!("{} is {} to {}", l.label, l.said(l.min), l.said(l.max)))?),
            None => saved.and_then(|s| s.get(l.key)).and_then(|v| l.read(v)),
        };
        if let Some(n) = n {
            out.insert(l.key.into(), json!(n));
        }
    }
    Ok(())
}

/// The lead's block line: the limits Desk `desk` uses in config `c`.
pub fn lead_line_in(c: &Value, desk: &str) -> String {
    // Minutes as "min": the block is read every turn, and a busy Desk's must stay short (desk_block.rs).
    let short = |l: &Limit, n: u32| if l.unit == "minutes" { format!("{n} min") } else { l.said(n) };
    let parts: Vec<String> = ALL.iter().map(|l| l.lead.replace("{}", &short(l, l.in_config(c, desk)))).collect();
    format!("Limits (yours: LANDS: limit <name> -> <n>): {}.\n", parts.join("; "))
}
