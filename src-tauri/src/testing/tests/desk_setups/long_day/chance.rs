//! A day by chance: each next step picked from those that can happen as things stand, by a seeded dice.

use super::play::Play;
use super::steps::{Step, KINDS};
use crate::testing::soak::Dice;

/// The most items open at once: a day goes on with what it has rather than piling up more.
const OPEN: usize = 6;

pub(super) struct Chance {
    dice: Dice,
    left: usize,
    /// The number the next thing you ask for gets.
    next: usize,
}

impl Chance {
    pub(super) fn new(seed: u64, steps: usize) -> Chance {
        let mut dice = Dice::new(seed.wrapping_add(1));
        // Seeds near each other start alike: thrown a few times first.
        for _ in 0..8 {
            dice.below(2);
        }
        Chance { dice, left: steps, next: 1 }
    }

    pub(super) fn next(&mut self, p: &Play) -> Option<Step> {
        self.left = self.left.checked_sub(1)?;
        let open: Vec<usize> = p.t.wishes.keys().copied().filter(|n| !matches!(p.state(*n).as_str(), "" | "done")).collect();
        let all: Vec<usize> = p.t.wishes.keys().copied().collect();
        // What can happen, each kind but those only written out once, about an item it can happen to.
        let mut may = Vec::new();
        for k in KINDS.iter().filter(|k| k.weight > 0) {
            let with = self.dice.below(40);
            let mut step = Step { what: k.what, on: 0, with };
            if k.item {
                // An open one mostly; a done one now and then.
                let from = if open.is_empty() || self.dice.below(6) == 0 { &all } else { &open };
                let start = self.dice.below(from.len().max(1));
                let Some(n) = (0..from.len()).map(|i| from[(start + i) % from.len()]).find(|n| p.may(Step { on: *n, ..step })) else { continue };
                step.on = n;
            } else if matches!(k.name, "file" | "two" | "add") {
                if open.len() >= OPEN {
                    continue;
                }
                step.on = self.next;
            }
            if p.may(step) {
                may.push((step, k.weight));
            }
        }
        let mut at = self.dice.below(may.iter().map(|(_, w)| w).sum());
        let (step, _) = *may.iter().find(|(_, w)| {
            let here = at < *w;
            at = at.saturating_sub(*w);
            here
        })?;
        self.next += match step.kind().name { "file" | "add" => 1, "two" => 2, _ => 0 };
        Some(step)
    }
}
