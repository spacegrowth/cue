//! How much longer each open Desk item has (#1748, #1756): the window's Items rows say it at their top right on one
//! line ("15–35 min left", "~15 min left", "~25 min to installed"), and the Items card when all are in.
//!
//! Worked out from how long the same things took on items finished on this Mac in the last `HISTORY_DAYS` (their
//! step stamps, desk/hub/core/steps.rs), never a session's guess, at no token cost:
//! - at work, within the usual time for its kind: the middle third or so (`NARROW`) of the finished items of its kind
//!   that had run as long as this one has, less the time so far (a range that moves on with it); a range whose far
//!   end is over twice its near one says little, so its middle alone is said then ("~40 min left");
//! - at work past that (the time `USUAL` of its kind finished in): from the step it's on now (picked up, building,
//!   tests), how long items took from that step to their DONE, given the time it's been on it, and never more than a
//!   usual one takes from that step (the few left for hours don't make one two hours in "~3h 46m left");
//! - after its DONE (#1779): only the steps still ahead of it, added up: its commit, the landing's checks, its
//!   Desk's batch wait (Install after, known to the minute) and the app's install. Never how long past items took
//!   from landing to yours to check: that history is mostly waits (installs held for hours, then all stamped at the
//!   next one), and its middle said "~4h 35m to installed" of an item a minute into its landing check.
//! Past everything history has, or with no history for the step: that step's typical time. Never nothing.
//!
//! Each estimate is an end time (ms), so the window counts down to it by itself; the hub shows its state again when
//! one runs out (`next_change`), and the estimate is made afresh then.

use crate::desk::hub::prelude::*;
use crate::desk::DeskItem;
use std::sync::Mutex;

const MIN: f64 = 60_000.0;
/// How far back finished items count.
const HISTORY_DAYS: u64 = 16;
/// How often the history is read again from the database.
const REFRESH_MS: u64 = 3_600_000;
/// The share of its kind's items that had finished by the time past which an item is re-estimated from its step.
const USUAL: f64 = 0.9;
/// The shares of the items that ran as long as this one has between which a range is said (the middle third or so).
const NARROW: (f64, f64) = (0.35, 0.65);
/// Fewer finished items than this and a kind's own history isn't used (every kind's together is).
const ENOUGH: usize = 10;
/// A step's typical length (minutes) with no history for it: picked up, building, tests, commit (to on main),
/// landing (to installed).
const TYPICAL: [f64; 5] = [5.0, 20.0, 10.0, 3.0, 30.0];
const COMMIT: usize = 3;
const LANDING: usize = 4;
const TO_CHECK: usize = 5;
/// A landing's checks, commit and push (minutes): about 2 on Cue (its window, build and code checks).
const LAND_CHECKS: f64 = 3.0;
/// The app's build, install and restart (minutes): about 2½ from a warm build.
const INSTALL: f64 = 4.0;

/// An item's Desk's batch after landing: when it runs by itself (ms), when one is waiting, and how long it waits
/// after its first item (Install after in How work lands).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Batch {
    pub(crate) due: Option<u64>,
    pub(crate) wait: u64,
}

/// How long things took on finished items (minutes, each list sorted).
#[derive(Default, Debug)]
pub(crate) struct History {
    /// By kind ("bug", "feature", "task", "mock"): picked up to DONE.
    total: HashMap<String, Vec<f64>>,
    /// Every kind's together: picked up to DONE.
    all: Vec<f64>,
    /// From reaching step k (picked up, building, tests) to DONE.
    to_done: [Vec<f64>; 3],
    /// Step k's own length, till the next step it reached.
    step: [Vec<f64>; 5],
    /// Each Desk's own, for when the whole Desk will be done (#2084, desk/hub/lead/desk_when.rs).
    pub(crate) desks: HashMap<String, crate::desk::hub::lead::desk_when::Took>,
}

/// What's left of an item, as end times (ms).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Left {
    /// At work within its usual time: done between `lo` and `hi`.
    Range { lo: u64, hi: u64 },
    /// At work past its usual time: done about `at`, from the step it's on.
    About { at: u64 },
    /// Said DONE: installed and yours to check about `at`.
    After { at: u64 },
}

/// Mocks have a kind of their own here: a title starting "Mocks" or "Designs" (as the window says it).
pub(crate) fn kind_of(kind: &str, title: &str) -> String {
    let t = title.trim_start().to_ascii_lowercase();
    if ["mock", "design"].iter().any(|w| t.starts_with(w)) {
        return "mock".into();
    }
    if ["bug", "feature", "task"].contains(&kind) { kind.into() } else { "task".into() }
}

/// Minutes from `a` to `b` (ms), when both are stamped and in order.
fn took(a: u64, b: u64) -> Option<f64> {
    (a > 0 && b >= a).then(|| (b - a) as f64 / MIN)
}

impl History {
    /// From finished items' kind, title and first round's step stamps.
    pub(crate) fn from_rows(rows: &[(String, String, Vec<u64>)]) -> Self {
        let mut h = History::default();
        for (kind, title, s) in rows {
            let at = |k: usize| s.get(k).copied().unwrap_or(0);
            if let Some(m) = took(at(0), at(COMMIT)) {
                h.total.entry(kind_of(kind, title)).or_default().push(m);
                h.all.push(m);
            }
            for k in 0..COMMIT {
                h.to_done[k].extend(took(at(k), at(COMMIT)));
            }
            for k in 0..TO_CHECK {
                let next = (k + 1..=TO_CHECK).map(at).find(|t| *t > 0).unwrap_or(0);
                h.step[k].extend(took(at(k), next));
            }
        }
        let sort = |v: &mut Vec<f64>| v.sort_by(|a, b| a.total_cmp(b));
        h.total.values_mut().for_each(sort);
        sort(&mut h.all);
        h.to_done.iter_mut().chain(h.step.iter_mut()).for_each(sort);
        h
    }
}

/// The minutes by which share `p` (0–1) of `v` (sorted) had finished, between its points in straight lines.
fn at_share(v: &[f64], p: f64) -> f64 {
    let x = p.clamp(0.0, 1.0) * (v.len() - 1) as f64;
    let (i, f) = (x.floor() as usize, x.fract());
    v[i] + (v[(i + 1).min(v.len() - 1)] - v[i]) * f
}

/// The share of `v` (sorted) that had finished by `m` minutes.
fn share_by(v: &[f64], m: f64) -> f64 {
    v.partition_point(|x| *x <= m) as f64 / v.len() as f64
}

/// Of the times in `v` longer than `e` minutes (the ones that had gone that long), the middle one; None when none did.
fn median_past(v: &[f64], e: f64) -> Option<f64> {
    let past = &v[v.partition_point(|x| *x <= e)..];
    (!past.is_empty()).then(|| at_share(past, 0.5))
}

/// Step `k`'s typical length: the middle of its history, else `TYPICAL`.
fn typical(h: &History, k: usize) -> f64 {
    if h.step[k].is_empty() { TYPICAL[k] } else { at_share(&h.step[k], 0.5) }
}

/// When its current round of work began (ms): picked up, or building again after it was sent back; else when it was made.
pub(crate) fn work_from(it: &DeskItem) -> u64 {
    let at = |k: usize| it.steps.get(k).copied().unwrap_or(0);
    let from = if it.backs.is_empty() { if at(0) > 0 { at(0) } else { at(1) } } else { at(1) };
    if from > 0 { from } else { it.created * 1000 }
}

/// At work: a range while within its kind's usual time, else from the step it's on.
fn at_work(h: &History, it: &DeskItem, now: u64) -> Left {
    let from = work_from(it);
    let gone = now.saturating_sub(from) as f64 / MIN;
    let own = h.total.get(&kind_of(&it.kind, &it.title)).filter(|v| v.len() >= ENOUGH);
    let v = own.map(Vec::as_slice).unwrap_or(&h.all);
    if v.len() >= ENOUGH && gone < at_share(v, USUAL) {
        let f = share_by(v, gone);
        let end = |q: f64| from + (at_share(v, f + (1.0 - f) * q) * MIN) as u64;
        let (lo, mid, hi) = (end(NARROW.0).max(now), end(0.5).max(now), end(NARROW.1).max(now));
        // A range says something only while it's narrow: its far end over twice its near one, the middle alone.
        return if hi - now > 2 * (lo - now) { Left::About { at: mid } } else { Left::Range { lo, hi } };
    }
    // The step it's on: the furthest of picked up, building, tests it reached this round.
    let k = (0..COMMIT).rev().find(|&k| it.steps.get(k).is_some_and(|t| *t >= from && *t > 0)).unwrap_or(0);
    let since = it.steps.get(k).copied().filter(|t| *t > 0).unwrap_or(from);
    Left::About { at: from_step(&h.to_done[k], since, now, typical(h, k)) }
}

/// Done about when, from a step reached at `since`: the middle of the items that took longer than it has so far from
/// that step (`v`); past all of them, `step` minutes from now.
fn from_step(v: &[f64], since: u64, now: u64, step: f64) -> u64 {
    let e = now.saturating_sub(since) as f64 / MIN;
    // The few that ran for hours (left overnight, waiting on someone) say little about this one: never more left
    // than a usual one takes from that step in all.
    let usual = if v.is_empty() { step } else { at_share(v, 0.5) };
    match median_past(v, e) {
        Some(m) => now + ((m - e).min(usual).max(1.0) * MIN) as u64,
        None => now + (step.min(usual) * MIN) as u64,
    }
}

/// Said DONE: installed and yours to check about when, the steps still ahead of it added up (#1779), each at least a
/// minute while it's on it: in an install, the rest of it; waiting in its Desk's batch, till that runs, then the
/// install; not on main yet, its commit and the landing's checks, then the batch it joins (the one waiting, when that
/// runs after it's on main; else one of its own) and the install.
fn after_done(h: &History, it: &DeskItem, now: u64, b: Batch) -> Left {
    let at = |k: usize| it.steps.get(k).copied().unwrap_or(0);
    let f = it.finish.as_ref();
    let (step, step_at) = f.map_or(("", now), |f| (f.step.as_str(), f.at));
    let ms = |m: f64| (m * MIN) as u64;
    let left = |from: u64, m: f64| (from + ms(m)).max(now + ms(1.0));
    let end = if crate::desk::hub::landing::install::installing(step) {
        left(step_at, INSTALL)
    } else if step == "queued" {
        b.due.unwrap_or(step_at + b.wait).max(now) + ms(INSTALL)
    } else {
        let on_main = if at(LANDING) > 0 {
            left(at(LANDING), LAND_CHECKS)
        } else {
            let done = if at(COMMIT) > 0 { at(COMMIT) } else { step_at };
            left(done, typical(h, COMMIT).min(TYPICAL[COMMIT]) + LAND_CHECKS)
        };
        b.due.filter(|d| *d >= on_main).unwrap_or(on_main + b.wait) + ms(INSTALL)
    };
    Left::After { at: end.max(now) }
}

/// Item `it`'s Desk's batch, from the batch times (`steps_queue::steps_due`) and its Desk's wait.
fn batch_of(due: &serde_json::Map<String, Value>, it: &DeskItem) -> Batch {
    if !matches!(it.state.as_str(), "finishing" | "to_check") {
        return Batch::default();
    }
    Batch { due: due.get(&it.project).and_then(Value::as_u64), wait: crate::desk::lands::wait::wait_ms(&it.project) }
}

/// What's left of item `it` at `now`, its Desk's batch `b`; None for one that isn't moving on its own (new, queued,
/// waiting on you, paused, checked, done).
pub(crate) fn estimate(h: &History, it: &DeskItem, now: u64, b: Batch) -> Option<Left> {
    match it.state.as_str() {
        "working" => Some(at_work(h, it, now)),
        "finishing" => Some(after_done(h, it, now, b)),
        "to_check" if it.finish.as_ref().is_some_and(|f| f.step != "checked") => Some(after_done(h, it, now, b)),
        _ => None,
    }
}

/// When item `it`, said DONE, will be installed (ms); None for one that hasn't.
pub(crate) fn end_of(st: &Store, it: &DeskItem, now: u64) -> Option<u64> {
    let due = crate::desk::hub::landing::steps_queue::steps_due(st);
    match estimate(&history(), it, now, batch_of(&due, it))? {
        Left::After { at } => Some(at),
        _ => None,
    }
}

/// From an item landing on Desk `desk` to its being installed (minutes): its batch's wait, then the install.
pub(crate) fn install_tail(desk: &str) -> f64 {
    crate::desk::lands::wait::wait_ms(desk) as f64 / MIN + INSTALL
}

/// When the estimate runs out and is made afresh (ms).
fn redo_at(h: &History, it: &DeskItem, l: Left) -> u64 {
    match l {
        Left::Range { hi, .. } => {
            let own = h.total.get(&kind_of(&it.kind, &it.title)).filter(|v| v.len() >= ENOUGH);
            let v = own.map(Vec::as_slice).unwrap_or(&h.all);
            let past = if v.is_empty() { hi } else { work_from(it) + (at_share(v, USUAL) * MIN) as u64 };
            hi.min(past)
        }
        Left::About { at } | Left::After { at } => at,
    }
}

/// The history the estimates use, read from the database at most once an hour (by `refresh`).
struct Kept {
    read_at: u64,
    reading: bool,
    history: Option<Arc<History>>,
}
static KEPT: Mutex<Kept> = Mutex::new(Kept { read_at: 0, reading: false, history: None });

/// The history as last read; none yet: every step at its typical time.
pub(crate) fn history() -> Arc<History> {
    let kept = crate::locking::lock(&KEPT, "time_left").history.clone();
    kept.unwrap_or_default()
}

/// Reads the history again when it's older than `REFRESH_MS`, on a thread of its own: called as the window's state is
/// built, with the store let go.
pub(crate) fn refresh(now: u64) {
    {
        let mut k = crate::locking::lock(&KEPT, "time_left");
        if k.reading || (k.read_at > 0 && now.saturating_sub(k.read_at) < REFRESH_MS) {
            return;
        }
        k.reading = true;
    }
    std::thread::spawn(move || {
        let rows = crate::db::desk_step_history(now.saturating_sub(HISTORY_DAYS * 86_400_000));
        let desks = crate::desk::hub::lead::desk_when::took_by_desk(&rows);
        let rows: Vec<_> = rows.into_iter().map(|(_, kind, title, steps)| (kind, title, steps)).collect();
        let h = Arc::new(History { desks, ..History::from_rows(&rows) });
        let mut k = crate::locking::lock(&KEPT, "time_left");
        *k = Kept { read_at: now, reading: false, history: Some(h) };
    });
}

/// Desk `p`'s open items' estimates for the window: { id: { look: "range", lo_at, hi_at } | { look: "about", at } |
/// { look: "after", at } }.
pub(crate) fn view(st: &Store, p: &str, now: u64) -> Value {
    let h = history();
    let due = crate::desk::hub::landing::steps_queue::steps_due(st);
    let map: serde_json::Map<String, Value> = st
        .desk
        .items
        .iter()
        .filter(|i| i.project == p)
        .filter_map(|i| estimate(&h, i, now, batch_of(&due, i)).map(|l| (i.id.clone(), shown(l))))
        .collect();
    Value::Object(map)
}

fn shown(l: Left) -> Value {
    match l {
        Left::Range { lo, hi } => json!({ "look": "range", "lo_at": lo, "hi_at": hi }),
        Left::About { at } => json!({ "look": "about", "at": at }),
        Left::After { at } => json!({ "look": "after", "at": at }),
    }
}

/// The soonest an open item's estimate runs out, so the window's state is shown again then (hub next_change).
pub(crate) fn next_change(st: &Store, now: u64) -> Option<u64> {
    let h = history();
    let due = crate::desk::hub::landing::steps_queue::steps_due(st);
    st.desk.items.iter().filter_map(|i| estimate(&h, i, now, batch_of(&due, i)).map(|l| redo_at(&h, i, l))).filter(|t| *t > now).min()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_800_000_000_000;
    const M: u64 = 60_000;

    /// Twenty finished bugs taking 10, 12, … 48 minutes picked up to DONE, each 5 minutes picked up to building and
    /// tests starting 10 before DONE; 30 minutes from DONE to yours to check, its landing 2 in.
    fn history() -> History {
        let rows: Vec<_> = (0..20u64)
            .map(|n| {
                let t = 1_000 * M + n * 1_000 * M;
                let d = t + (10 + 2 * n) * M;
                ("bug".to_string(), "A fix".to_string(), vec![t, t + 5 * M, d - 10 * M, d, d + 2 * M, d + 30 * M])
            })
            .collect();
        History::from_rows(&rows)
    }

    fn working(mins: u64, steps: Vec<u64>) -> DeskItem {
        let mut s = steps;
        if s.is_empty() {
            s = vec![NOW - mins * M, 0, 0, 0, 0, 0];
        }
        DeskItem { kind: "bug".into(), title: "Something".into(), state: "working".into(), steps: s, ..Default::default() }
    }

    #[test]
    fn within_its_usual_time_a_range_of_the_ones_that_ran_as_long() {
        let h = history();
        let Some(Left::Range { lo, hi }) = estimate(&h, &working(4, vec![]), NOW, Batch::default()) else { panic!("a range") };
        // None had finished at 4 minutes: the middle third or so of all twenty, 23.3 to 34.7 minutes, less the 4 gone.
        assert_eq!((lo - NOW) / M, 19);
        assert_eq!((hi - NOW) / M, 30);
        // 30 minutes in, only those over 30 count: it moves on with the item.
        let Some(Left::Range { lo, hi }) = estimate(&h, &working(30, vec![]), NOW, Batch::default()) else { panic!("a range") };
        assert!(lo > NOW && (hi - NOW) / M <= 14, "{lo} {hi}");
        // 43 minutes in, 1.3 to 3 minutes: the far end over twice the near one, so the middle alone (about 2).
        let Some(Left::About { at }) = estimate(&h, &working(43, vec![]), NOW, Batch::default()) else { panic!("the middle alone") };
        assert_eq!((at - NOW) / M, 2);
    }

    #[test]
    fn the_few_that_ran_for_hours_never_make_it_hours_more() {
        // From tests, sixteen were done in 10 minutes and four sat for 400. On tests for 100 minutes: only those four
        // went that long (300 more), but a usual one takes 10 from there, so 10, not five hours.
        let v: Vec<f64> = (0..20).map(|n| if n < 16 { 10.0 } else { 400.0 }).collect();
        assert_eq!(from_step(&v, NOW - 100 * M, NOW, 10.0), NOW + 10 * M);
    }

    #[test]
    fn past_its_usual_time_it_is_re_estimated_from_the_step_it_is_on() {
        let h = history();
        // 50 minutes in (past the 9 in 10 who were done by 44), on tests for the last 4: items were done 10 minutes
        // after their tests started, so about 6 minutes from now. Never "running long".
        let it = working(50, vec![NOW - 50 * M, NOW - 45 * M, NOW - 4 * M, 0, 0, 0]);
        assert_eq!(estimate(&h, &it, NOW, Batch::default()), Some(Left::About { at: NOW + 6 * M }));
        // On tests for longer than any item ever was: the step's typical time from now (10 minutes).
        let it = working(80, vec![NOW - 80 * M, NOW - 75 * M, NOW - 20 * M, 0, 0, 0]);
        assert_eq!(estimate(&h, &it, NOW, Batch::default()), Some(Left::About { at: NOW + 10 * M }));
        // No history at all: still a time, the step's typical one (building, 20 minutes).
        let it = working(50, vec![NOW - 50 * M, NOW - 49 * M, 0, 0, 0, 0]);
        assert_eq!(estimate(&History::default(), &it, NOW, Batch::default()), Some(Left::About { at: NOW + 20 * M }));
        // And the window's state is shown again when that runs out.
        assert_eq!(redo_at(&h, &it, Left::About { at: NOW + 6 * M }), NOW + 6 * M);
    }

    fn finishing(steps: Vec<u64>, step: &str, at: u64) -> DeskItem {
        let mut it = working(0, steps);
        it.state = "finishing".into();
        it.finish = Some(crate::desk::Finish { step: step.into(), at, ..Default::default() });
        it
    }

    /// Minutes from `now` to an After's end.
    fn after_mins(l: Option<Left>, now: u64) -> u64 {
        let Some(Left::After { at }) = l else { panic!("a time to installed: {l:?}") };
        (at - now) / M
    }

    #[test]
    fn a_landing_item_counts_only_the_steps_ahead_of_it() {
        // #1774 (2026-12-19), a minute into its landing check, said "~4h 35m to installed": the middle of how long
        // this Mac's finished items took from landing to yours to check (274.5 minutes over 314 items, most of it
        // installs held for hours). Such a history, and its real stamps: its checks (3), the Desk's 5-minute batch
        // wait, the install (4): 10 minutes, not hours.
        let rows: Vec<_> = (0..20u64).map(|n| {
            let t = n * 1_000 * M + 1_000 * M;
            ("bug".to_string(), "A fix".to_string(), vec![t, t + 5 * M, t + 20 * M, 0, t + 30 * M, t + 30 * M + 274 * M + 30_000])
        }).collect();
        let h = History::from_rows(&rows);
        let (landing, now) = (1_797_690_033_238, 1_797_690_096_325);
        let it = finishing(vec![1_797_686_445_723, 1_797_687_746_044, 1_797_689_556_523, 0, landing, 0], "landing", landing);
        let five = Batch { due: None, wait: 5 * M };
        assert_eq!(after_mins(estimate(&h, &it, now, five), now), 10);
        // A batch already waiting that runs after it's on main: it goes in that one (4 minutes, then the install).
        assert_eq!(after_mins(estimate(&h, &it, now, Batch { due: Some(now + 4 * M), ..five }), now), 8);
        // One that runs before it's on main: it waits for a batch of its own.
        assert_eq!(after_mins(estimate(&h, &it, now, Batch { due: Some(now + M), ..five }), now), 10);
        // Waiting in its batch, due in 4: then the install.
        let queued = finishing(it.steps.clone(), "queued", now - M);
        assert_eq!(after_mins(estimate(&h, &queued, now, Batch { due: Some(now + 4 * M), ..five }), now), 8);
        // Its batch past due (an install under way holds it): the install alone.
        assert_eq!(after_mins(estimate(&h, &queued, now, Batch { due: Some(now - M), ..five }), now), 4);
        // A minute into its install: the rest of it; past its usual time, a minute more.
        assert_eq!(after_mins(estimate(&h, &finishing(it.steps.clone(), "building", now - M), now, five), now), 3);
        assert_eq!(after_mins(estimate(&h, &finishing(it.steps.clone(), "building", now - 20 * M), now, five), now), 1);
    }

    #[test]
    fn after_done_before_landing_its_commit_then_the_rest() {
        // Said DONE just now, not yet committed: the commit (2 minutes in this history), the checks (3), no batch
        // wait (0 minutes set), the install (4).
        let it = finishing(vec![NOW - 40 * M, NOW - 39 * M, NOW - 20 * M, 0, 0, 0], "commit", NOW);
        assert_eq!(after_mins(estimate(&history(), &it, NOW, Batch::default()), NOW), 9);
    }

    #[test]
    fn nothing_said_for_what_is_not_moving() {
        let h = history();
        for state in ["new", "queued", "needs_you", "paused", "done"] {
            let mut it = working(5, vec![]);
            it.state = state.into();
            assert_eq!(estimate(&h, &it, NOW, Batch::default()), None, "{state}");
        }
    }
}
