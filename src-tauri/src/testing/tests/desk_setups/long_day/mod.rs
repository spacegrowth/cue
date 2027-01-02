//! A long day on a Desk (#2128): made-up people, sessions and a lead, hours of it on a fast clock, everything that can
//! happen mixed by chance, and after each step the rules that must always hold (`rules.rs`). Each day comes from a number,
//! its seed: the same one plays the same day. One that breaks a rule is cut down to the fewest steps that still do
//! (`shrink.rs`). Tests only: nothing here is in the app. How to run it, and add a rule: docs/dev/long-day.md.

mod chance;
mod helpers;
mod known;
mod lead;
mod look;
mod play;
mod rules;
mod rules_tests;
mod shrink;
mod steps;
mod truth;

use play::{Play, PLACES};
use rules::Fault;
use steps::{read, written, Step};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// Days that broke a rule in the code before their item's fix.
const FOUND: &[(&str, &str)] = &[
    // A helper gone quiet was told about every minute.
    ("#2125", "here: file 1/0; helper 1/0; wait 0/25"),
    // A helper its session stopped went on being counted, and called stuck.
    ("#2125", "here: file 1/0; helper 1/0; helper-stops 1/0; wait 0/25"),
    // Told one helper looks stuck, a second gone quiet later: told of the first again, by name.
    ("#2125", "here: file 2/0; helper 2/9; wait 0/18; helper 2/22; wait 0/24; helper-stops 2/33; wait 0/34"),
    // The lead, its memory shortened, filed the same message's item again: done already, or in other words.
    ("#2127", "here: file 1/0; done 1/0; right 1/0; lead-compacts 0/1; wait 0/5"),
    ("#2127", "here: file 1/0; lead-compacts 0/2; wait 0/5"),
    // Cue restarted while a session waits on its helper: shown as stopped, both still going.
    ("#2174", "here: file 1/0; helper 1/0; restart 0/0; wait 0/6"),
    // Cue restarted with the lead's question open: the question gone, the lead shown as stopped.
    ("#2174", "here: lead-ask 0/0; restart 0/0; wait 0/6"),
    // Cue restarted: the lead told once more that the same item looks stuck.
    ("#2174", "here: file 1/0; wait 0/25; restart 0/0; wait 0/25"),
    // Cue restarted with a question of its own open in the lead's chat: the lead shown as stopped, then as working for
    // good once its memory was shortened.
    ("#2174", "box: file 3/0; file 4/0; done 4/0; right 4/0; wait 0/30; restart 0/0; lead-compacts 0/0; wait 0/10"),
    // Cue restarted while a machine is away: a session there shown as stopped, its item as working.
    ("#2174", "box: file 4/0; file 5/0; box-away 0/0; restart 0/0; wait 0/5"),
    // Paused and resumed with a message of yours unread: told of the pause once it's over.
    ("#2175", "here: file 1/0; permit 1/0; talk 1/0; allow 1/0; stop 0/0; go 0/0; done 1/0"),
    // An item's question answered with the Desk paused: asked still.
    ("#2175", "here: file 1/0; ask 1/0; stop 0/0; answer 1/0; wait 0/3"),
    // Resume pressed twice with the Desk paused: its session told twice.
    ("#2175", "box: file 3/0; file 4/0; ask 4/0; box-away 0/0; restart 0/0; answer 4/0; box-back 0/0; stop 0/0; start 4/0; start 4/0; go 0/0"),
    // You started a waiting item, and the lead, its memory shortened, said its old route again: stopped and back in line.
    ("#2197", "here: file 9/0; file 11/25; start 11/0; write 11/25; wait 0/12; lead-compacts 0/10; wait 0/20"),
    // Taken off its session on a machine on purpose, and started again with that away: it goes on there, not here without its work.
    ("#2194", "box: file 9/0; file 11/25; start 11/0; write 11/25; wait 0/12; reroute 11/25; box-away 0/0; start 11/0; wait 0/3"),
    // An item added with the lead's question to you open, or one of Cue's in its chat: new, with nobody and no word.
    ("#2181", "here: lead-ask 0/0; add 2/0; wait 0/20"),
    ("#2181", "box: file 3/0; file 4/0; done 4/0; right 4/0; wait 0/30; add 5/0; wait 0/20"),
    // Your answer held for the connection to a session on this Mac, and Cue restarted: never sent, never said.
    ("#2177", "here: file 1/0; ask 1/0; line-down 0/0; answer 1/0; restart 0/0; wait 0/70"),
    // Your answer held with the Desk paused, its session handed off before Resume: sent to the one handed off, lost.
    ("#2195", "here: file 1/0; ask 1/0; stop 0/0; answer 1/0; hands-off 1/0; go 0/0; wait 0/15"),
    // Sent back with every copy in use: your words went at once, and again once a copy was free.
    ("#2176", "here: file 2/0; done 2/0; file 4/0; file 6/0; file 8/0; back 2/0; done 4/0; quiet 2/0; wait 0/2"),
    // The same with the Desk paused and the connection down: twice as it resumed.
    ("#2176", "here: file 1/0; done 1/0; file 3/0; file 5/0; file 7/0; stop 0/0; line-down 0/0; back 1/0; wait 0/3; go 0/0; wait 0/2"),
    // The newest item dropped, and Cue restarted: the next one filed got its number.
    ("#2199", "here: file 1/0; drop 1/0; restart 0/0; file 2/0"),
    ("#2199", "here: file 1/0; file 2/0; drop 2/0; drop 1/0; restart 0/0; file 3/0"),
    ("#2199", "box: file 3/0; file 4/0; drop 4/0; restart 0/0; file 5/0"),
    // Taken off its session on a machine, and started again with that away: it began here without its work there.
    ("#2194", "box: file 9/0; file 11/25; start 11/0; write 11/25; wait 0/12; lead-compacts 0/10; box-away 0/0; start 11/0; wait 0/3"),
    // The same with Cue restarted meanwhile, then the machine back.
    ("#2194", "box: file 9/0; file 11/25; start 11/0; write 11/25; wait 0/12; lead-compacts 0/10; box-away 0/0; restart 0/0; start 11/0; wait 0/3; box-back 0/0; wait 0/5"),
    // Cue's copy of a session's log on a machine fell behind: each later DONE was read with the old one, whose commit
    // Cue looked for, and its session was asked again and again for the one it had just named.
    ("#2206", "box: file 3/0; file 4/0; done 4/0; log-stops 4/0; back 4/0; done 4/0; wait 0/15"),
    // Cue restarted with a machine away, and a message to a session at work there: said not to have woken, and its lead
    // told to hand its item to someone else.
    ("#2203", "box: file 3/0; file 4/0; box-away 0/0; restart 0/0; talk 4/0; wait 0/5; box-back 0/0; wait 0/6"),
    // A finished item asked for again, and the Desk resumed with the connection down: working, with nothing at work and
    // nothing said. The same with Cue restarted then.
    ("#2209", "box: add 14/31; done 14/15; again 14/31; stop 0/11; line-down 0/19; go 0/19; wait 0/27"),
    ("#2209", "box: add 14/31; done 14/15; again 14/31; stop 0/11; line-down 0/19; go 0/19; restart 0/0; wait 0/27"),
];

/// How a day went: what was played, the new fault that ended it, and the known ones it met on the way, by item.
struct Went {
    steps: Vec<Step>,
    fault: Option<Fault>,
    known: BTreeMap<&'static str, String>,
    minutes: u64,
    /// Where everything stood after each step: the same seed gives the same.
    trace: Vec<String>,
}

/// A day at `place`, each step what `next` says until it says none: it ends at the first new fault.
fn played(place: &str, next: &mut dyn FnMut(&Play) -> Option<Step>) -> Went {
    let mut went = Went { steps: vec![], fault: None, known: BTreeMap::new(), minutes: 0, trace: vec![] };
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut p = Play::start(place);
        while let Some(step) = next(&p) {
            went.steps.push(step);
            p.step(step);
            went.minutes = p.minute();
            went.trace.push(p.stands());
            for f in p.broken() {
                match known::item(&f) {
                    Some(item) => drop(went.known.entry(item).or_insert(f.words)),
                    None => went.fault = went.fault.take().or(Some(f)),
                }
            }
            if went.fault.is_some() {
                return;
            }
        }
    }));
    if let Err(e) = run {
        let words = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
        went.fault = Some(Fault { rule: "it broke", about: String::new(), words });
    }
    went
}

fn replayed(place: &str, steps: &[Step]) -> Went {
    let mut left = steps.iter();
    played(place, &mut |_| left.next().copied())
}

/// The day `seed` makes, `steps` long.
fn day_of(seed: u64, steps: usize) -> (&'static str, Went) {
    let place = PLACES[seed as usize % PLACES.len()];
    let mut c = chance::Chance::new(seed, steps);
    (place, played(place, &mut |p| c.next(p)))
}

fn set(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

fn number(name: &str, or: u64) -> u64 {
    set(name).map_or(or, |v| v.parse().unwrap_or_else(|_| panic!("{name} isn't a number: {v}")))
}

/// Day `seed` played and said; when it breaks a rule, what to send on: its seed, and the fewest steps that still do.
fn check(seed: u64, steps: usize) -> Option<String> {
    let t0 = Instant::now();
    let (place, went) = day_of(seed, steps);
    println!("day {seed} ({place}): {} steps, {} h {} min of Desk time in {} s", went.steps.len(), went.minutes / 60, went.minutes % 60, t0.elapsed().as_secs());
    for (item, words) in &went.known {
        println!("  known, {item}: {words}");
    }
    let f = went.fault?;
    println!("  BROKEN: {}: {}\n  making it shorter…", f.rule, f.words);
    let (short, f) = shrink::shortest(place, went.steps, f, Duration::from_secs(number("CUE_DAY_SHRINK_SECS", 300)));
    let said = format!("day {seed}: {}: {}\n  {} steps: {}", f.rule, f.words, short.len(), written(place, &short));
    println!("  {said}");
    Some(said)
}

fn all_hold(broken: Vec<String>) {
    assert!(broken.is_empty(), "{} day(s) broke a rule. Play one again with CUE_DAY_PLAY=\"<its steps>\" (docs/dev/long-day.md):\n{}", broken.len(), broken.join("\n"));
}

/// The short run: a fixed day at each place.
#[test]
fn a_long_day_holds_on_this_mac() {
    all_hold(check(3, 50).into_iter().collect());
}

#[test]
fn a_long_day_holds_with_a_check() {
    all_hold(check(1, 50).into_iter().collect());
}

#[test]
fn a_long_day_holds_with_another_machine() {
    all_hold(check(2, 30).into_iter().collect());
}

#[test]
fn the_same_seed_plays_the_same_day() {
    let [(_, a), (_, b)] = [day_of(6, 25), day_of(6, 25)];
    assert_eq!(a.steps, b.steps);
    assert_eq!(a.trace, b.trace);
    assert_ne!(a.steps, day_of(9, 25).1.steps, "another seed is another day");
}

/// The days that found what was fixed since, cut to their shortest: each played again, and holds.
#[test]
fn what_it_found_before_stays_fixed() {
    let broken = FOUND.iter().filter_map(|(item, day)| {
        let (place, steps) = read(day).unwrap();
        replayed(&place, &steps).fault.map(|f| format!("{item}: {}: {}\n  {day}", f.rule, f.words))
    });
    all_hold(broken.collect());
}

/// The long run (scripts/test-long-day.sh): days with new seeds for CUE_DAY_MINUTES, or those in CUE_DAY_SEEDS, or the one
/// written in CUE_DAY_PLAY.
#[test]
#[ignore = "the long run: scripts/test-long-day.sh [minutes]"]
fn long_run() {
    if let Some(day) = set("CUE_DAY_PLAY") {
        let (place, steps) = read(&day).unwrap();
        let went = replayed(&place, &steps);
        for (s, t) in went.steps.iter().zip(&went.trace) {
            println!("{s}: {t}");
        }
        println!("known: {:?}", went.known);
        let Some(f) = went.fault else { return };
        let (short, f) = match set("CUE_DAY_SHRINK_SECS") {
            Some(_) => shrink::shortest(&place, went.steps, f, Duration::from_secs(number("CUE_DAY_SHRINK_SECS", 300))),
            None => (went.steps, f),
        };
        return all_hold(vec![format!("{}: {}\n  {} steps: {}", f.rule, f.words, short.len(), written(&place, &short))]);
    }
    let steps = number("CUE_DAY_STEPS", 200) as usize;
    if let Some(seeds) = set("CUE_DAY_SEEDS") {
        return all_hold(seeds.split(',').filter_map(|s| check(s.trim().parse().unwrap(), steps)).collect());
    }
    for (item, day) in known::OPEN {
        let (place, steps) = read(day).unwrap();
        let there = replayed(&place, &steps).known.contains_key(item);
        println!("{}: {item}\n  {day}", if there { "known, still there" } else { "known, and GONE (whoever fixed it takes it out of known.rs, and puts its day in FOUND)" });
    }
    let (t0, most) = (Instant::now(), Duration::from_secs(60 * number("CUE_DAY_MINUTES", 20)));
    let first = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let mut broken = vec![];
    for seed in first.. {
        if t0.elapsed() >= most {
            break;
        }
        broken.extend(check(seed, steps));
    }
    all_hold(broken);
}
