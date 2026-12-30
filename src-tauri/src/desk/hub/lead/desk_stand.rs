//! How an item stands for "tell me when these are done" (#2084, desk_done.rs) and for when they will be (desk_when.rs):
//! whether it can still move by itself, waits on you (and on which question, so each is said once), or is over.

use crate::desk::hub::away::pause::{is_paused, landing_held, DESK_PAUSED_WHY};
use crate::desk::hub::core::desk::shown;
use crate::desk::hub::core::dismiss::ask_key;
use crate::desk::hub::prelude::*;
use crate::desk::hub::turn::route::let_go;
use crate::desk::DeskItem;

/// How an item stands for "is it done?".
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Stand {
    /// It can still move by itself: at work, landing, or waiting to start.
    Runs,
    /// It moves only once you've done something; `resume`: only a Resume, its session gone or stopped.
    You { resume: bool },
    /// Nothing of it is left to run: with you to check, done, parked, or paused.
    Over,
}

impl Stand {
    pub(crate) fn yours(self) -> bool {
        matches!(self, Stand::You { .. })
    }
}

const YOU: Stand = Stand::You { resume: false };

/// How item `it` stands.
pub(crate) fn stand(st: &Store, it: &DeskItem) -> Stand {
    let mut past = vec![];
    stand_in(st, it, &mut past)
}

/// `stand`, `past` the items waiting on this one that led here (a circle is the lead's to cut: it still runs).
fn stand_in(st: &Store, it: &DeskItem, past: &mut Vec<String>) -> Stand {
    if matches!(it.state.as_str(), "done" | "dropped" | "held" | "to_check") {
        return Stand::Over;
    }
    if let Some((_, why)) = &it.paused {
        // Your Pause of the whole Desk isn't its end: it goes on once you resume it.
        return if why == DESK_PAUSED_WHY { YOU } else { Stand::Over };
    }
    if !pieces(st, it).is_empty() {
        return Stand::Over; // A feature that's only its pieces: they're counted.
    }
    match shown(st, it).state.as_str() {
        "needs_you" => return YOU,
        "needs_resume" => return Stand::You { resume: true },
        "paused" => return Stand::Over,
        _ => {}
    }
    match it.state.as_str() {
        "finishing" => {
            let you = crate::desk::hub::landing::try_first::waits_to_try(it) || it.finish.as_ref().is_some_and(|f| f.you) || landing_held(it);
            if you { YOU } else { Stand::Runs }
        }
        "new" | "queued" => to_start(st, it, past),
        _ => Stand::Runs,
    }
}

/// How item `it`, not started yet, stands: by the item it waits on, its Desk's Pause, its lead and its machine's items at once.
fn to_start(st: &Store, it: &DeskItem, past: &mut Vec<String>) -> Stand {
    use crate::desk::hub::turn::slots;
    if is_paused(&it.project) {
        return YOU;
    }
    if let Some(a) = before(st, it) {
        past.push(it.id.clone());
        let before = st.desk.item(a).filter(|a| !past.contains(&a.id)).map(|a| stand_in(st, a, past));
        return if before.is_none_or(|s| s == Stand::Runs) { Stand::Runs } else { YOU };
    }
    let nobody = it.holder.is_none() && it.next_for.is_none() && !st.desk.run.new_starts.contains(&it.id);
    if it.state == "new" && nobody && !crate::desk::hub::stall::stall::lead_live(st, &it.project) {
        return YOU;
    }
    let none_there = slots::waits(st, it) && crate::desk::hub::landing::remote_place::takes_none(st, &it.project, &slots::machine_of(st, it));
    if none_there { YOU } else { Stand::Runs }
}

/// The item queued item `it` still waits on, if any.
fn before<'a>(st: &Store, it: &'a DeskItem) -> Option<&'a str> {
    it.after.as_deref().filter(|a| it.state == "queued" && !let_go(st, a))
}

/// The pieces of feature `it` when it's only its pieces and one is still open; else none.
pub(crate) fn pieces<'a>(st: &'a Store, it: &DeskItem) -> Vec<&'a DeskItem> {
    if it.holder.is_some() || matches!(it.state.as_str(), "working" | "done" | "dropped" | "held" | "to_check") {
        return vec![];
    }
    let all: Vec<&DeskItem> = st.desk.items.iter().filter(|p| p.part_of == it.id && p.state != "dropped").collect();
    if all.iter().any(|p| p.state != "done") { all } else { vec![] }
}

/// What item `it`, which waits on you, waits for: the item that asks (itself, or one it can't start before) and that
/// question as a key that stays the same while it's the same one (core/dismiss.rs). "" when it's only your own Pause of
/// the Desk: you know.
pub(crate) fn question(st: &Store, it: &DeskItem) -> (String, String) {
    let mut at = it;
    let mut past = vec![];
    while let Some(next) = before(st, at).and_then(|a| st.desk.item(a)).filter(|a| !past.contains(&a.id)) {
        past.push(at.id.clone());
        at = next;
    }
    let out = shown(st, at);
    let asks = matches!(out.state.as_str(), "needs_you" | "needs_resume");
    if !asks && is_paused(&at.project) {
        return (at.id.clone(), String::new());
    }
    let key = match ask_key(st, at, &out) {
        k if k.is_empty() => format!("state:{}", at.state),
        k => k,
    };
    let resume = if out.state == "needs_resume" { "resume:" } else { "" };
    (at.id.clone(), format!("{}:{resume}{key}", at.id))
}

/// Whether question `key` (`question`) is on a card, or ends a session's turn: what the sound for a session that needs
/// you is for, where it's on.
pub(crate) fn on_a_card(key: &str) -> bool {
    key.split_once(':').is_some_and(|(_, k)| ["ask:", "asks:", "turn:"].iter().any(|w| k.starts_with(w)))
}
