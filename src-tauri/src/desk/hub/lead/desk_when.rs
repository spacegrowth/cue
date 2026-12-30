//! When a set of items, or the whole Desk, will be done (#2084), as a rough range for its lead to answer "when will you be done?" with:
//! never a session's guess, and "can't tell" with too little to go on.
//!
//! Worked out from how long this Desk's own finished items took, by kind, from the step each open one is on (picked up,
//! building, tests) till it landed: each item at work is taken to go on as one of those that had already gone as long
//! as it has, each one waiting starts once a place is free on its machine (that machine's items at once) and the item
//! it waits on has landed, and the Desk is done when the last one is. That's run `RUNS` times, a finished item picked
//! at random each time (the same picks for the same Desk), and the range said is where the middle `SHARE` of them end,
//! the install after the last one added. Tried on this Desk's own past weeks by `how_often_the_range_was_right`.
//! A set is taken out of the same runs: the others on the Desk still take the places it needs.
//! Not counted, and named: what waits on you, and an item that has run longer than any lately.

use crate::desk::hub::core::time_left::{self, kind_of, work_from};
use crate::desk::hub::lead::desk_stand::{pieces, stand, Stand};
use crate::desk::hub::prelude::*;
use crate::desk::DeskItem;

const MIN: f64 = 60_000.0;
/// Fewer finished items than this on a Desk: can't tell. The same for a kind: every kind's together stands in.
const ENOUGH: usize = 10;
/// At least this many finished items must have gone on longer than an open one has, or it has outrun them all.
const LEFT: usize = 3;
/// A finished item that took longer than this sat waiting (overnight, on you) more than it was worked on: not counted.
const SAT: f64 = 12.0 * 60.0;
const RUNS: usize = 200;
/// The shares of the runs between which the range is said.
const SHARE: (f64, f64) = (0.15, 0.85);

/// How long one Desk's finished items took (minutes, sorted): from reaching step k (picked up, building, tests) till landed.
#[derive(Default, Debug, Clone)]
pub(crate) struct Took {
    kinds: HashMap<String, [Vec<f64>; 3]>,
    all: [Vec<f64>; 3],
}

impl Took {
    /// How many finished items it has.
    fn len(&self) -> usize {
        self.all[0].len()
    }

    /// One finished item: its kind and first round's step stamps (desk/hub/core/steps.rs).
    fn add(&mut self, kind: String, steps: &[u64]) {
        let at = |k: usize| steps.get(k).copied().unwrap_or(0);
        let landed = if at(4) > 0 { at(4) } else { at(3) };
        if at(0) == 0 || landed < at(0) || (landed - at(0)) as f64 / MIN >= SAT {
            return;
        }
        let own = self.kinds.entry(kind).or_default();
        for k in 0..3 {
            if at(k) > 0 && landed >= at(k) {
                let m = (landed - at(k)) as f64 / MIN;
                own[k].push(m);
                self.all[k].push(m);
            }
        }
    }

    fn sorted(mut self) -> Self {
        self.kinds.values_mut().chain([&mut self.all]).flatten().for_each(|v| v.sort_by(f64::total_cmp));
        self
    }

    /// The times items of `kind` that had gone `gone` minutes since step `k` took from there: that kind's when there
    /// are enough of them, else every kind's. None: it has outrun them.
    fn past(&self, kind: &str, k: usize, gone: f64) -> Option<&[f64]> {
        let own = self.kinds.get(kind).map(|s| &s[k]).filter(|v| v.len() >= ENOUGH);
        own.into_iter().chain([&self.all[k], &self.all[0]]).find_map(|v| {
            let past = &v[v.partition_point(|m| *m <= gone)..];
            (past.len() >= LEFT).then_some(past)
        })
    }
}

/// Each Desk's `Took`, from finished items' Desk, kind, title and first round's step stamps.
pub(crate) fn took_by_desk(rows: &[(String, String, String, Vec<u64>)]) -> HashMap<String, Took> {
    let mut out: HashMap<String, Took> = HashMap::new();
    for (desk, kind, title, steps) in rows {
        out.entry(desk.clone()).or_default().add(kind_of(kind, title), steps);
    }
    out.into_iter().map(|(d, t)| (d, t.sorted())).collect()
}

/// One item left to run, as the range is worked out from it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Job {
    id: String,
    kind: String,
    /// At work: the step it's on and the minutes since it reached it. None: waiting to start.
    on: Option<(usize, f64)>,
    /// Said DONE: installed in this many minutes. It takes no place any more.
    landing: Option<f64>,
    /// The item it waits on.
    after: Option<String>,
    machine: String,
}

/// When the Desk will be done.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum When {
    /// In between `lo` and `hi` minutes; `outrun`: items at work longer than any lately, not counted.
    Range { lo: f64, hi: f64, outrun: Vec<String> },
    /// Too little to go on: `had` finished items.
    CantTell { had: usize },
    /// Every item still at work has outrun any lately.
    Outrun(Vec<String>),
    /// Nothing is left to run.
    Nothing,
}

/// A small random number source (xorshift) from a fixed start, so the same Desk gives the same range.
struct Rng(u64);
impl Rng {
    fn next(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

/// When those of `jobs` (every one on the Desk, the waiting ones in the order they start) that are `of` the set asked
/// about are all in, by how long items took (`t`), with `cap` places on each machine, and `tail` minutes of install
/// after the last lands.
pub(crate) fn when(jobs: &[Job], of: &dyn Fn(&str) -> bool, t: &Took, cap: &dyn Fn(&str) -> usize, tail: f64) -> When {
    let asked = || jobs.iter().filter(|j| of(&j.id));
    if asked().next().is_none() {
        return When::Nothing;
    }
    let landing = asked().filter_map(|j| j.landing).fold(0.0, f64::max);
    if asked().all(|j| j.landing.is_some()) {
        return When::Range { lo: landing, hi: landing, outrun: vec![] };
    }
    if t.len() < ENOUGH {
        return When::CantTell { had: t.len() };
    }
    let gone = |j: &Job| j.on.unwrap_or((0, 0.0));
    let outrun: Vec<String> = jobs.iter().filter(|j| j.on.is_some() && t.past(&j.kind, gone(j).0, gone(j).1).is_none()).map(|j| j.id.clone()).collect();
    let jobs: Vec<&Job> = jobs.iter().filter(|j| !outrun.contains(&j.id)).collect();
    let outrun: Vec<String> = outrun.into_iter().filter(|i| of(i)).collect();
    if !jobs.iter().any(|j| of(&j.id)) {
        return When::Outrun(outrun);
    }
    let mut r = Rng(0x9e37_79b9_7f4a_7c15);
    let mut ends: Vec<f64> = (0..RUNS).map(|_| one_run(&jobs, of, t, cap, tail, &mut r).max(landing)).collect();
    ends.sort_by(f64::total_cmp);
    let at = |p: f64| ends[((RUNS as f64 * p) as usize).min(RUNS - 1)];
    When::Range { lo: at(SHARE.0), hi: at(SHARE.1), outrun }
}

/// One run through: minutes till the last of `jobs` that is `of` the set is installed, each taking as long as a finished item picked at random.
fn one_run(jobs: &[&Job], of: &dyn Fn(&str) -> bool, t: &Took, cap: &dyn Fn(&str) -> usize, tail: f64, r: &mut Rng) -> f64 {
    let mut takes = |j: &Job| {
        let (k, gone) = j.on.unwrap_or((0, 0.0));
        t.past(&j.kind, k, gone).map_or(0.0, |v| v[r.next(v.len())] - gone)
    };
    let mut ends: HashMap<&str, f64> = HashMap::new();
    // When each place on a machine is free: those taken now as their items land, the rest at once.
    let mut places: HashMap<&str, Vec<f64>> = HashMap::new();
    for j in jobs {
        let on = places.entry(&j.machine).or_default();
        if let Some(m) = j.landing {
            ends.insert(&j.id, m);
        } else if j.on.is_some() {
            let e = takes(j);
            ends.insert(&j.id, e);
            on.push(e);
        }
    }
    for (m, on) in &mut places {
        let free = cap(m).max(1).saturating_sub(on.len());
        on.extend(std::iter::repeat_n(0.0, free));
    }
    let mut waiting: Vec<&&Job> = jobs.iter().filter(|j| j.on.is_none() && j.landing.is_none()).collect();
    while !waiting.is_empty() {
        // The next whose item before it has an end; a circle, or one after an item not counted: the first as it is.
        let next = waiting.iter().position(|j| j.after.as_deref().is_none_or(|a| ends.contains_key(a) || !jobs.iter().any(|x| x.id == a))).unwrap_or(0);
        let j = waiting.remove(next);
        let ready = j.after.as_deref().and_then(|a| ends.get(a)).copied().unwrap_or(0.0);
        let Some(place) = places.get_mut(j.machine.as_str()).and_then(|on| on.iter_mut().min_by(|a, b| a.total_cmp(b))) else { continue };
        let e = place.max(ready) + takes(j);
        *place = e;
        ends.insert(&j.id, e);
    }
    jobs.iter().filter(|j| of(&j.id)).map(|j| ends.get(j.id.as_str()).copied().unwrap_or(0.0) + if j.landing.is_some() { 0.0 } else { tail }).fold(0.0, f64::max)
}

/// Item `it` as a job at `now`, `end` its estimate once it said DONE.
fn job(it: &DeskItem, end: Option<u64>, machine: String, now: u64) -> Job {
    let mins = |from: u64| now.saturating_sub(from) as f64 / MIN;
    let on = (it.state == "working").then(|| {
        let from = work_from(it);
        let k = (0..3).rev().find(|&k| it.steps.get(k).is_some_and(|t| *t >= from && *t > 0)).unwrap_or(0);
        (k, mins(it.steps.get(k).copied().filter(|t| *t > 0).unwrap_or(from)))
    });
    let landing = end.map(|e| e.saturating_sub(now) as f64 / MIN);
    Job { id: it.id.clone(), kind: kind_of(&it.kind, &it.title), on, landing, after: it.after.clone(), machine }
}

/// What the block with message `text` says of when `desk`, the items you ask about and each set you're waiting for will be
/// done: worked out now when you ask, or when its lead asked for the whole block (SHOW: desk); else "" (a time in every
/// block would change them all).
pub(crate) fn note(st: &Store, desk: &str, text: &str, now: u64) -> String {
    let whole = st.desk.run.blocks.get(desk).is_some_and(|s| s.full_next);
    if !whole && !crate::desk::notify_desk::asks_when(text) {
        return String::new();
    }
    let ids = crate::desk::notify_ask::ids_in(text);
    let mut out = if whole || line_of(st, desk, &ids, now).is_empty() { line(st, desk, None, now) } else { line_of(st, desk, &ids, now) };
    for set in super::desk_done::sets(desk).iter().filter(|s| **s != ids) {
        out.push('\n');
        out.push_str(&line_of(st, desk, set, now));
    }
    format!("\n{}\n", out.trim_end())
}

/// When items `ids` of `desk` will be done, in one line; "" when none of them is an open item of it.
pub(crate) fn line_of(st: &Store, desk: &str, ids: &[String], now: u64) -> String {
    let mut of: Vec<String> = vec![];
    for it in ids.iter().filter_map(|i| st.desk.item(&st.desk.canon(i))).filter(|i| i.project == desk) {
        // A feature that's only its pieces is done as they are.
        let parts = pieces(st, it);
        of.extend(if parts.is_empty() { vec![it.id.clone()] } else { parts.iter().map(|p| p.id.clone()).collect() });
    }
    of.retain(|i| st.desk.item(i).is_some_and(|it| stand(st, it) != Stand::Over));
    if of.is_empty() { String::new() } else { line(st, desk, Some(&of), now) }
}

/// How Desk `desk`, or its items `of`, stand and when they will be done, in one line.
fn line(st: &Store, desk: &str, of: Option<&[String]>, now: u64) -> String {
    use crate::desk::hub::turn::{act::queue_key, slots};
    let mut open: Vec<(&DeskItem, Stand)> = st.desk.items.iter().filter(|i| i.project == desk).map(|i| (i, stand(st, i))).collect();
    open.sort_by_key(|(i, _)| queue_key(i));
    let asked = |id: &str| of.is_none_or(|of| of.iter().any(|i| i == id));
    let waits_on_you: Vec<String> = open.iter().filter(|(i, s)| s.yours() && asked(&i.id)).map(|(i, _)| i.id.clone()).collect();
    // One that starts only once you've checked the item before it is as much yours as that check.
    let after_check = |i: &DeskItem| i.after.as_deref().and_then(|a| st.desk.item(a)).is_some_and(|a| i.state == "queued" && crate::desk::hub::turn::route::waits_point(st, a) != "landed");
    let (later, runs): (Vec<&DeskItem>, Vec<&DeskItem>) = open.iter().filter(|(_, s)| *s == Stand::Runs).map(|(i, _)| *i).partition(|i| after_check(i));
    let h = time_left::history();
    let jobs: Vec<Job> = runs.iter().map(|i| job(i, if i.state == "working" { None } else { time_left::end_of(st, i, now) }, slots::machine_of(st, i), now)).collect();
    let cap = |m: &str| crate::desk::hub::landing::remote_place::machine_cap(st, desk, m).unwrap_or(usize::MAX / 2).min(64);
    let none = Took::default();
    let took = h.desks.get(desk).unwrap_or(&none);
    let w = when(&jobs, &asked, took, &cap, time_left::install_tail(desk));
    let jobs: Vec<Job> = jobs.into_iter().filter(|j| asked(&j.id)).collect();
    let what = of.map_or_else(|| "the Desk".to_string(), refs);
    let mut out = format!("When {what} will be done: {}", words(&w, &jobs, took.len(), now));
    if !waits_on_you.is_empty() {
        out.push_str(&format!(" Not counted, they wait on the user: {}.", refs(&waits_on_you)));
    }
    if later.iter().any(|i| asked(&i.id)) {
        let ids: Vec<String> = later.iter().filter(|i| asked(&i.id)).map(|i| i.id.clone()).collect();
        out.push_str(&format!(" Not counted, they start only once the user has checked the item before: {}.", refs(&ids)));
    }
    out
}

/// `w` in words: a range from now with its clock times, and what it's worked out from.
fn words(w: &When, jobs: &[Job], had: usize, now: u64) -> String {
    let n = |f: &dyn Fn(&Job) -> bool| jobs.iter().filter(|j| f(j)).count();
    let left = format!("{} at work, {} landing, {} waiting to start", n(&|j| j.on.is_some()), n(&|j| j.landing.is_some()), n(&|j| j.on.is_none() && j.landing.is_none()));
    match w {
        When::Nothing => "nothing is left to run.".into(),
        When::CantTell { had } => format!("can't tell ({left}): only {had} of this Desk's items finished lately, too few to go on. Say so; don't guess."),
        When::Outrun(ids) => format!("can't tell ({left}): {} ran longer than any lately. Say so; don't guess.", refs(ids)),
        When::Range { lo, hi, outrun } => {
            let (a, b) = (rounded(*lo, false), rounded(*hi, true));
            let clock = |m: u64| crate::desk::hub::turn::queue::clock(now + m * 60_000);
            let (span, at) = if a == b { (said(b), format!("around {}", clock(b))) } else { (format!("{} to {}", said(a), said(b)), format!("{} to {}", clock(a), clock(b))) };
            let at = if b >= 24 * 60 { String::new() } else { format!(" ({at})") };
            let but = if outrun.is_empty() { String::new() } else { format!(" Not counted, longer at work than any lately: {}.", refs(outrun)) };
            format!("about {span} from now{at}, installs included; {left}. Rough, from {had} of this Desk's finished items: give it as a range, never a promise.{but}")
        }
    }
}

/// "#4, #7".
pub(crate) fn refs(ids: &[String]) -> String {
    ids.iter().map(|i| format!("#{i}")).collect::<Vec<_>>().join(", ")
}

/// Rounded outward, so a range never claims too much: by 5 minutes under an hour, 15 under four, else by the hour.
fn rounded(m: f64, up: bool) -> u64 {
    let s = if m < 60.0 { 5.0 } else if m < 240.0 { 15.0 } else { 60.0 };
    let r = if up { (m / s).ceil() * s } else { (m / s).floor() * s };
    (r as u64).max(if up { 5 } else { 1 })
}

/// "40 min", "2h 15m", "9h".
fn said(m: u64) -> String {
    match (m / 60, m % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h}h"),
        (h, m) => format!("{h}h {m}m"),
    }
}

#[cfg(test)]
#[path = "desk_when_tests.rs"]
mod tests;
