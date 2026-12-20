//! One limit per machine across all Desks (#1830): each Desk keeps its own "items at once" on a machine
//! (desk/hub/turn/slots.rs, #798), and above it each machine, this Mac too, has one number for every Desk's items at
//! work there together, so two busy Desks never pile more onto a machine than it takes. You set it in Cue's Machines
//! window, on each machine's page (`machines.at_once` in Cue's settings: machine -> number, "" for this Mac); not set,
//! it's the highest number any Desk has there now (`default_for`).
//!
//! Counted as the Desk's own slots count (`slots::takes`): items at work there, not paused, and new sessions being
//! started there, of every Desk. An item over it waits ("waiting for room on this Mac (all Desks)") and they start in
//! the order they began waiting, whichever Desk they're on: a free place goes to an item only when no item that has
//! waited longer for that machine (and has room in its own Desk) is still waiting (`room_plus`). Within one Desk its
//! own order (your drag order, then the longest waiting) stands; a Desk's line is as old as the oldest item in it.

use crate::desk::hub::prelude::*;
use crate::desk::hub::turn::slots;
use crate::desk::DeskItem;
use serde_json::{json, Value};
use std::collections::HashMap;

/// The numbers you can set for a machine: 0 starts no new item there (those at work finish).
pub(crate) const RANGE: (u32, u32) = (0, 20);

/// The number you set for `machine` ("" for this Mac) in config `c`, if you set one.
pub(crate) fn saved_in(c: &Value, machine: &str) -> Option<u32> {
    c.pointer("/machines/at_once").and_then(|m| m.get(machine)).and_then(Value::as_u64).map(|n| n.min(RANGE.1 as u64) as u32)
}

/// `machines.at_once` as the window saves it, checked: machine -> number, each a name Cue could have ("" for this Mac).
pub(crate) fn checked(value: &Value) -> Result<Value, String> {
    let map = value.as_object().ok_or("items at once on each machine is machine: number")?;
    let mut out = serde_json::Map::new();
    for (m, n) in map {
        if !m.is_empty() && !crate::machines::valid_host(m) {
            return Err(format!("{m} isn't a machine's name"));
        }
        let n = n.as_u64().filter(|n| (RANGE.0 as u64..=RANGE.1 as u64).contains(n)).ok_or(format!("items at once on a machine is {} to {}", RANGE.0, RANGE.1))?;
        out.insert(m.clone(), json!(n));
    }
    Ok(Value::Object(out))
}

/// The Desks open now: those Cue holds and those with items, closed ones left out.
fn desks(st: &Store) -> Vec<String> {
    let mut all: Vec<String> = st.desk.spaces.keys().cloned().chain(st.desk.items.iter().map(|i| i.project.clone())).collect();
    all.sort();
    all.dedup();
    all.retain(|d| !crate::desk::hub::core::close::is_closed(d));
    all
}

/// The number for `machine` when you haven't set one: the highest "items at once" a Desk has there now (this Mac:
/// every Desk's Items at once; another machine: the Desks that start items there or set a number for it).
pub(crate) fn default_for(st: &Store, machine: &str) -> u32 {
    let ds = desks(st);
    let each = ds.iter().filter_map(|d| {
        if machine.is_empty() {
            return crate::desk::hub::landing::remote_item::machine_cap(st, d, "").map(|n| n as u32);
        }
        let p = crate::desk::machine_pref::of(d);
        (p.at_once.contains_key(machine) || p.spread().iter().any(|m| m == machine)).then(|| p.at_once(machine))
    });
    each.max().unwrap_or(crate::desk::machine_pref::AT_ONCE_DEFAULT)
}

/// The most items of all Desks at work on `machine` at once: yours, else `default_for`.
pub(crate) fn limit(st: &Store, machine: &str) -> usize {
    saved_in(&crate::config::load(), machine).unwrap_or_else(|| default_for(st, machine)) as usize
}

/// How many items of every Desk are at work on `machine` now (as each Desk's slots count), item `but` left out.
pub(crate) fn at_work(st: &Store, machine: &str, but: &str) -> usize {
    st.desk.items.iter().filter(|i| i.id != but && slots::takes(st, i) && slots::machine_of(st, i) == machine).count()
}

/// Item `i` waiting to start on `machine`: routed to a session there and held for a free slot, or with no session
/// yet and `machine` one of the places it may start. Not one waiting on something else first (another item, its
/// session to be free), nor one whose Desk is paused or that can't run there (Pi not there).
fn waits_on(st: &Store, i: &DeskItem, machine: &str) -> bool {
    if i.state != "queued" || i.after.is_some() || slots::takes(st, i) || crate::desk::hub::away::pause::is_paused(&i.project) {
        return false;
    }
    let here = match &i.holder {
        Some(h) => i.slot_wait && slots::holder_machine(st, h) == machine,
        None => i.room_wait && i.next_for.is_none() && crate::desk::hub::landing::remote_item::start_places(st, i).iter().any(|m| m == machine),
    };
    here && crate::desk::hub::landing::no_pi::off_for(st, i, machine).is_none()
}

/// The order items waiting for `machine` start in, as keys (smaller first): a Desk's line is as old as the oldest
/// item in it from that point on, then the Desk, then its own order (your order, then the longest waiting).
type Key = (u64, String, u32, u64, String);
fn keys(waiting: &[&DeskItem]) -> HashMap<String, Key> {
    let own = |i: &DeskItem| (i.queue_order.unwrap_or(u32::MAX), i.queued_at, i.id.clone());
    let mut by_desk: HashMap<&str, Vec<&DeskItem>> = HashMap::new();
    for i in waiting {
        by_desk.entry(i.project.as_str()).or_default().push(i);
    }
    let mut out = HashMap::new();
    for (desk, mut line) in by_desk {
        line.sort_by_key(|i| own(i));
        // From the back: each item's line is as old as the oldest at or after it, so a Desk's order never turns over.
        let mut oldest = u64::MAX;
        for i in line.iter().rev() {
            oldest = oldest.min(i.queued_at);
            let (o, q, id) = own(i);
            out.insert(i.id.clone(), (oldest, desk.to_string(), o, q, id));
        }
    }
    out
}

/// Whether item `id` may take a place on `machine` now: fewer than its limit at work there, counting `extra` starts
/// sent off but not counted yet, and the places left not all due to items that have waited longer (each Desk's only
/// up to the room it has there itself).
pub(crate) fn room_plus(st: &Store, machine: &str, id: &str, extra: usize) -> bool {
    if st.desk.item(id).is_some_and(|i| slots::takes(st, i)) {
        return true;
    }
    let limit = limit(st, machine);
    let used = at_work(st, machine, id) + extra;
    if used >= limit {
        return false;
    }
    let waiting: Vec<&DeskItem> = st.desk.items.iter().filter(|i| waits_on(st, i, machine)).collect();
    if waiting.is_empty() {
        return true;
    }
    let keys = keys(&waiting);
    let mine = keys.get(id);
    let mut ahead: HashMap<&str, usize> = HashMap::new();
    for i in waiting.iter().filter(|i| i.id != id && mine.is_none_or(|k| keys.get(&i.id).is_some_and(|o| o < k))) {
        *ahead.entry(i.project.as_str()).or_default() += 1;
    }
    let due: usize = ahead.into_iter().map(|(d, n)| n.min(desk_room(st, d, machine))).sum();
    used + due < limit
}

/// `room_plus` with nothing sent off yet.
pub(crate) fn room(st: &Store, machine: &str, id: &str) -> bool {
    room_plus(st, machine, id, 0)
}

/// How many more of Desk `desk`'s items its own number lets start on `machine` now.
fn desk_room(st: &Store, desk: &str, machine: &str) -> usize {
    crate::desk::hub::landing::remote_item::machine_cap(st, desk, machine).map_or(usize::MAX, |n| n.saturating_sub(slots::load(st, desk, machine, "")))
}

/// The machine's name as an item's row says it ("This Mac", "box").
fn shown(machine: &str) -> String {
    if machine.is_empty() { crate::desk::hub::landing::remote_item::THIS_MAC.to_string() } else { crate::machines::display_name(machine) }
}

/// Where item `it` waits for room across all Desks, its row's words: "This Mac" when the place it would start has
/// room in its own Desk but not under the machine's limit; "" when that isn't what holds it.
pub(crate) fn blocked_on(st: &Store, it: &DeskItem) -> String {
    blocked_machine(st, it).map(|m| shown(&m)).unwrap_or_default()
}

/// The machine ("" for this Mac) whose limit for every Desk's items holds item `it` (`blocked_on`), if one does.
pub(crate) fn blocked_machine(st: &Store, it: &DeskItem) -> Option<String> {
    if it.state != "queued" || it.after.is_some() || slots::takes(st, it) {
        return None;
    }
    let places: Vec<String> = match &it.holder {
        Some(h) if it.slot_wait => vec![slots::holder_machine(st, h)],
        None if it.room_wait && it.next_for.is_none() => crate::desk::hub::landing::remote_item::start_places(st, it),
        _ => return None,
    };
    let own = |m: &str| crate::desk::hub::landing::remote_item::machine_cap(st, &it.project, m).is_none_or(|n| n > 0 && slots::load(st, &it.project, m, &it.id) < n);
    // Any place it could start now: it isn't held by the limit.
    if places.iter().any(|m| own(m) && room(st, m, &it.id)) {
        return None;
    }
    places.into_iter().find(|m| own(m))
}

/// The machines' limits as Cue's Machines window shows them: this Mac first, then each machine Cue has.
pub(crate) fn view(st: &Store) -> Value {
    let c = crate::config::load();
    let names: Vec<String> = std::iter::once(String::new()).chain(crate::machines::list().into_iter().map(|m| m.name)).collect();
    let rows: Vec<Value> = names
        .iter()
        .map(|m| {
            let default = default_for(st, m);
            let set = saved_in(&c, m);
            json!({ "machine": m, "n": set.unwrap_or(default), "set": set.is_some(), "default": default, "at_work": at_work(st, m, ""), "min": RANGE.0, "max": RANGE.1 })
        })
        .collect();
    Value::Array(rows)
}

/// The lead's line on the limits of the places Desk `desk` starts items on (its <desk> block).
pub(crate) fn lead_line(st: &Store, desk: &str) -> String {
    // This Mac, the machines it starts items on, and any other its items are at work or held on (routed by name).
    let mut places = vec![String::new()];
    places.extend(crate::desk::machine_pref::of(desk).spread());
    places.extend(st.desk.items.iter().filter(|i| i.project == desk && i.holder.is_some() && (slots::takes(st, i) || i.slot_wait)).map(|i| slots::machine_of(st, i)));
    let mut seen = std::collections::HashSet::new();
    places.retain(|m| seen.insert(m.clone()));
    let each: Vec<String> = places
        .iter()
        .filter(|m| m.is_empty() || crate::machines::get(m).is_some())
        .map(|m| format!("{} {} ({} at work)", if m.is_empty() { "this Mac".to_string() } else { crate::machines::display_name(m) }, limit(st, m), at_work(st, m, "")))
        .collect();
    // Short: it's in every block; what it means is in the machines skill.
    format!("All Desks at once: {}.\n", each.join(", "))
}
