//! A day that breaks a rule, cut down: pieces of it are left out, halves first and single steps last, as long as what's
//! left still breaks the same rule.

use super::rules::Fault;
use super::steps::Step;
use std::time::{Duration, Instant};

/// The fewest steps found within `most` that still break `f`'s rule, and how they break it.
pub(super) fn shortest(place: &str, steps: Vec<Step>, f: Fault, most: Duration) -> (Vec<Step>, Fault) {
    let t0 = Instant::now();
    fewest(steps, f, &mut |s| {
        if t0.elapsed() >= most {
            return None;
        }
        super::replayed(place, s).fault
    })
}

/// `steps` with pieces out for which `breaks` still says the same rule's broken.
fn fewest(mut steps: Vec<Step>, mut f: Fault, breaks: &mut dyn FnMut(&[Step]) -> Option<Fault>) -> (Vec<Step>, Fault) {
    let mut size = steps.len() / 2;
    while size > 0 {
        let (mut at, mut cut) = (0, false);
        while at < steps.len() {
            let less: Vec<Step> = steps.iter().enumerate().filter(|(i, _)| *i < at || *i >= at + size).map(|(_, s)| *s).collect();
            match breaks(&less).filter(|g| g.rule == f.rule) {
                Some(g) => (steps, f, cut) = (less, g, true),
                None => at += size,
            }
        }
        // Single steps are tried again as long as one came out: what it needed may be gone too.
        if size > 1 || !cut {
            size /= 2;
        }
    }
    (steps, f)
}

#[test]
fn a_failing_day_is_cut_to_the_steps_that_matter() {
    use super::steps::What;
    let step = |on| Step { what: What::Done, on, with: 0 };
    let day: Vec<Step> = (0..60).map(step).collect();
    let f = |on: usize| Fault { rule: "r", about: String::new(), words: on.to_string() };
    // Broken by 7 and 41 together, and only in that order.
    let mut tries = 0;
    let (short, _) = fewest(day, f(0), &mut |s| {
        tries += 1;
        let at = |n: usize| s.iter().position(|x| x.on == n);
        at(7).zip(at(41)).filter(|(a, b)| a < b).map(|_| f(1))
    });
    assert_eq!(short, [step(7), step(41)]);
    assert!(tries < 120, "{tries} tries");
}
