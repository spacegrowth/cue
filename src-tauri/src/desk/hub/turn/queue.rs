//! The Desk's queue (#576): an item routed to a session busy with another waits with no holder, marked for that
//! session (`DeskItem::next_for`). It starts there once the session is free (its item got Looks right, or was
//! dropped or parked), or in a fresh session with a short hand-off once it has waited `WAIT_MS`.

use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, Holder};
use crate::desk::hub::core::desk::{Effects, NewStart, decide, rule_for, secs};

/// How long an item waits for the session it's next for before it goes to a fresh one.
pub(crate) const WAIT_MS: u64 = crate::desk::lands::limits::QUEUE_WAIT.default as u64 * 60_000;

/// Desk `desk`'s wait (ms): its Limits' "A queued item waits" (#1551), else `WAIT_MS`.
pub(crate) fn wait_ms(desk: &str) -> u64 {
    crate::desk::lands::limits::QUEUE_WAIT.ms(desk)
}

/// Whether `it` is held by `h` (the same session, or the same teammate).
fn holds(it: &DeskItem, h: &Holder) -> bool {
    it.holder.as_ref().is_some_and(|b| b.sid == h.sid && b.lead_sid == h.lead_sid)
}

/// An item other than `id` that keeps `h` busy: one it holds that isn't done or parked (at work, queued behind
/// another, stopped, paused, finishing or waiting for your check). Under #576 a session keeps its item until Looks
/// right. The one at work first.
pub(crate) fn busy_with(st: &Store, h: &Holder, id: &str) -> Option<String> {
    let open: Vec<&DeskItem> = st.desk.items.iter()
        .filter(|i| i.id != id && holds(i, h) && !matches!(i.state.as_str(), "done" | "held" | "new"))
        .collect();
    open.iter().find(|i| i.state == "working").or(open.first()).map(|i| i.id.clone())
}

/// The item keeping `h` busy when every one it holds (but `id`) only waits for your check (#1243): none at work,
/// queued, finishing or paused. None when it holds nothing or is at work on something.
pub(crate) fn only_checks(st: &Store, h: &Holder, id: &str) -> Option<String> {
    let open: Vec<&DeskItem> = st.desk.items.iter()
        .filter(|i| i.id != id && holds(i, h) && !matches!(i.state.as_str(), "done" | "held" | "new"))
        .collect();
    open.iter().all(|i| i.state == "to_check").then(|| open.first().map(|i| i.id.clone())).flatten()
}

/// The machine session `h` runs on, or ran on once closed ("" for this Mac).
fn machine_of_session(st: &Store, h: &Holder) -> String {
    st.sessions.get(h.to()).map(|s| s.origin.machine.clone())
        .or_else(|| st.ended.iter().rev().find(|(_, s)| s.origin.session_id == h.to()).map(|(_, s)| s.origin.machine.clone()))
        .unwrap_or_default()
}

/// Item `id`'s fresh session in place of `h`, the session it was for (#1240, #1243): it starts on `h`'s machine, not
/// wherever its Desk shares out new items. Where you or the lead chose for it, or another repository, wins; so does
/// the Desk's spread when Cue doesn't know its clone's folder on that machine.
fn fresh_where_session_is(st: &mut Store, id: &str, h: &Holder) {
    let m = machine_of_session(st, h);
    let Some(it) = st.desk.item(id).filter(|i| i.start_on.is_none() && i.on_machine.is_none() && i.in_repo.is_none()) else { return };
    let folder = if m.is_empty() {
        Some(String::new())
    } else {
        crate::desk::hub::landing::remote_place::desk_folder_on(st, &it.project, &m).or_else(|| crate::desk::hub::landing::lands_on::folder_on(st, &it.project, &m))
    };
    if let (Some(folder), Some(it)) = (folder, st.desk.item_mut(id)) {
        it.on_machine = Some(crate::desk::copies::OnMachine { machine: m, folder });
    }
}

/// Item `id` routed to `h`, which only waits for your check on item `x` (#1243): a fresh session takes it at once,
/// on `h`'s machine, with a hand-off naming what `h` knows, instead of queuing for 20 minutes. A holder at work on it
/// stops, as for the queue. What the lead is told.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fresh_instead(st: &mut Store, project: &str, by: &crate::desk::hub::turn::route::By, id: &str, h: &Holder, x: &str, refused: String, why: &str, now: u64, fx: &mut Effects) -> String {
    queue_for(st, project, by, id, h, None, refused, why, now, fx);
    let Some(it) = st.desk.item(id) else { return format!("#{id} not found") };
    let handoff = handoff(st, it, h, &format!("it only waits for the user's check on #{x}"));
    let why = [it.after_why.trim(), handoff.as_str()].iter().filter(|w| !w.is_empty()).copied().collect::<Vec<_>>().join("\n\n");
    fresh_where_session_is(st, id, h);
    let Some(it) = st.desk.item_mut(id) else { return format!("#{id} not found") };
    (it.next_for, it.after, it.state, it.updated) = (None, None, "new".into(), secs(now));
    fx.items.push(id.to_string());
    fx.starts.push(NewStart { project: project.into(), id: id.into(), why, by: by.name.into(), by_sid: by.sid.into() });
    format!("Started: #{id} goes to a fresh session now, with a hand-off from {0}: {0} only waits for the user's check on #{x}, so it isn't kept waiting.", h.name)
}

/// Whether an item other than `id` already waits in the queue for `h` with nothing ahead of it: `h` takes that one
/// first. Only for a moment on a running Desk (the sweep starts it); a paused Desk's for as long as it's paused.
pub(crate) fn ahead_for(st: &Store, h: &Holder, id: &str) -> bool {
    st.desk.items.iter().any(|i| {
        i.id != id && i.state == "queued" && i.holder.is_none() && i.after.is_none()
            && i.next_for.as_ref().is_some_and(|n| n.sid == h.sid && n.lead_sid == h.lead_sid)
    })
}

/// When item `it` goes to a fresh session if the one it's next for stays busy: only while it waits for that session
/// (no item ahead of it), and its Desk isn't paused.
pub(crate) fn fresh_at(it: &DeskItem) -> Option<u64> {
    let waiting = it.state == "queued" && it.holder.is_none() && it.after.is_none() && it.next_for.is_some();
    (waiting && !crate::desk::hub::away::pause::is_paused(&it.project)).then_some(it.queued_at + wait_ms(&it.project))
}

/// "14:20": local time at `ms`.
pub(crate) fn clock(ms: u64) -> String {
    let tm = crate::logs::usage::local_tm(ms / 1000);
    format!("{:02}:{:02}", tm.tm_hour, tm.tm_min)
}

/// Item `id` routed to `h`, which is busy (or after item `waits`): it waits in the queue with no holder, marked for
/// `h`. A holder at work on it stops. What the lead is told.
#[allow(clippy::too_many_arguments)]
pub(crate) fn queue_for(st: &mut Store, project: &str, by: &crate::desk::hub::turn::route::By, id: &str, h: &Holder, waits: Option<String>, refused: String, why: &str, now: u64, fx: &mut Effects) -> Option<String> {
    let busy = busy_with(st, h, id);
    let it = st.desk.item_mut(id)?;
    let same = it.state == "queued" && it.holder.is_none() && it.after == waits && it.next_for.as_ref().is_some_and(|n| n.sid == h.sid && n.lead_sid == h.lead_sid);
    if !same {
        if let Some(b) = it.holder.clone() {
            if it.state == "working" {
                let crew = if b.kind == "crew" { format!("For your teammate {}: ", b.name) } else { String::new() };
                let words = format!("{crew}Desk item #{} ({}) has moved to {}: stop work on it.{}", it.id, it.title, h.name, crate::desk::hub::turn::route::stopped_words(&b));
                crate::desk::hub::turn::route::tell_moved(&b, (b.to().to_string(), words), fx);
            }
            it.remember_holder();
            it.moved_from = Some(b);
        }
        (it.holder, it.state, it.paused, it.done_at) = (None, "queued".into(), None, None);
        it.crew.clear();
        (it.next_for, it.queued_at, it.after) = (Some(h.clone()), now, waits.clone());
        it.chained = false;
        (it.tree_wait, it.no_copy_wait) = (false, false);
        it.tree_wait_repo.clear();
        it.after_why = why.to_string();
        it.route_failed.clear();
        it.start_failed.clear();
        it.reopen_refused.clear();
        it.after_refused = refused;
        it.updated = secs(now);
        fx.items.push(id.to_string());
        let text = match &waits {
            Some(a) => format!("Queued #{id} after #{a}, next for {}", h.name),
            None => format!("Queued #{id}, next for {}", h.name),
        };
        decide(st, project, Some(id.to_string()), by.name, by.sid, &text, why, now, fx);
    }
    // The same route said again (a later turn repeating itself): nothing new to tell.
    if same {
        return Some(format!("Taken: #{id}, queued for {}.", h.name));
    }
    let at = st.desk.item(id).map_or(now, |i| i.queued_at) + wait_ms(project);
    let mins = wait_ms(project) / 60_000;
    // When it starts after the one before (#808): that one landed, or its Looks right, as its Desk is set.
    let point = |a: &str| if st.desk.item(a).is_some_and(|i| crate::desk::hub::turn::route::waits_point(st, i) == "checked") { "gets Looks right" } else { "lands" };
    Some(match (&waits, busy) {
        (Some(a), _) => format!("Queued: #{id} is next for {0}, after #{a} {1}; then it goes to {0} if it's free, else to a fresh session once {0} has stayed busy {mins} minutes.", h.name, point(a)),
        (None, Some(x)) => format!("Queued: #{id} is next for {0} (busy with #{x}); it goes to a fresh session at {1} if {0} is still busy.", h.name, clock(at)),
        (None, None) => format!("Queued: #{id} is next for {0}; it goes to a fresh session at {1} if {0} is busy then.", h.name, clock(at)),
    })
}

/// Whether session `h` closed while Cue ran: its items go to a fresh session at once, not after `WAIT_MS`. One not
/// yet seen since Cue started (sessions still loading) isn't taken for closed.
fn closed(st: &Store, h: &Holder) -> bool {
    st.sessions.get(h.to()).is_none() && st.ended.iter().any(|(_, s)| s.origin.session_id == h.to())
}

/// Why item `it`, next for `h`, goes to a fresh session now; None while it waits on. `WAIT_MS` waited, `h` closed, or
/// `h` only waits for your check (#1243; not one sent back to `h` itself, nor one the lead put after another for `h`:
/// both go to `h` once it's free).
fn fresh_because(st: &Store, it: &DeskItem, h: &Holder, alive: bool, now: u64) -> Option<String> {
    if !alive && closed(st, h) {
        return Some("it closed".into());
    }
    if let Some(x) = only_checks(st, h, &it.id).filter(|_| alive && it.back_message.is_empty() && !it.chained) {
        return Some(format!("it only waits for the user's check on #{x}"));
    }
    let wait = wait_ms(&it.project);
    (now >= it.queued_at + wait).then(|| if alive { format!("it was busy for {} minutes", wait / 60_000) } else { "it closed".into() })
}

/// Items in the queue for a session: each starts in that session once it's free (one item per freed session, in
/// queue order), or in a fresh session once it has waited `WAIT_MS`. A paused Desk's wait.
pub(crate) fn sweep(st: &mut Store, now: u64, fx: &mut Effects) {
    crate::desk::hub::turn::slots::sweep(st, now, fx);
    machine_sweep(st, now, fx);
    let mut waiting: Vec<(u32, u64, String)> = st.desk.items.iter()
        .filter(|i| i.state == "queued" && i.holder.is_none() && i.after.is_none() && i.next_for.is_some())
        .map(|i| (i.queue_order.unwrap_or(u32::MAX), i.queued_at, i.id.clone())).collect();
    if waiting.is_empty() {
        return;
    }
    waiting.sort();
    let mut taken: Vec<String> = Vec::new();
    for (_, _, id) in waiting {
        let Some(it) = st.desk.item(&id) else { continue };
        let (project, h) = (it.project.clone(), it.next_for.clone().unwrap_or_default());
        // At once (#798): with no free slot where its session is, it waits on, for that session or a fresh one alike.
        if crate::desk::hub::away::pause::is_paused(&project) || !crate::desk::hub::turn::slots::free(st, &project, &id) {
            continue;
        }
        let alive = st.sessions.get(h.to()).is_some();
        if alive && !taken.contains(&h.to().to_string()) && busy_with(st, &h, &id).is_none() {
            taken.push(h.to().to_string());
            start_in(st, &project, &id, &h, now, fx);
        } else if let Some(because) = fresh_because(st, it, &h, alive, now) {
            let handoff = handoff(st, it, &h, &because);
            let why = [it.after_why.trim(), handoff.as_str()].iter().filter(|w| !w.is_empty()).copied().collect::<Vec<_>>().join("\n\n");
            let lead = st.desk.lead.get(&project).cloned();
            fresh_where_session_is(st, &id, &h);
            let Some(it) = st.desk.item_mut(&id) else { continue };
            (it.next_for, it.state, it.updated) = (None, "new".into(), secs(now));
            fx.items.push(id.clone());
            let (by, by_sid) = lead.as_ref().map_or(("Desk", ""), |l| (l.name.as_str(), l.sid.as_str()));
            fx.starts.push(NewStart { project, id, why, by: by.into(), by_sid: by_sid.into() });
        }
    }
}

/// Items waiting for room (#711, `DeskItem::room_wait`): each starts as soon as one of the places it may start has
/// fewer of its Desk's items at work than its number in Desk settings, in your order then the one waiting longest.
/// Where is picked then, not when it was queued (#776): whichever place has room, so it never sits behind a busy one
/// while another is free. One taken by other means meanwhile (routed to a session) stops waiting. A paused Desk's wait.
pub(crate) fn machine_sweep(st: &mut Store, now: u64, fx: &mut Effects) {
    use crate::desk::hub::landing::remote_item::{machine_cap, machine_load, start_places, start_place};
    move_off_full_mac(st, now, fx);
    room_waits_tidied(st);
    let mut waiting: Vec<(u32, u64, String)> = st.desk.items.iter()
        .filter(|i| i.room_wait && !st.desk.run.new_starts.contains(&i.id))
        .map(|i| (i.queue_order.unwrap_or(u32::MAX), i.queued_at, i.id.clone())).collect();
    if waiting.is_empty() {
        return;
    }
    waiting.sort();
    // Starts sent off in this sweep, by project and machine: each takes room there before its session claims it.
    let mut sent: Vec<(String, String)> = Vec::new();
    for (_, _, id) in waiting {
        let Some(it) = st.desk.item(&id) else { continue };
        let project = it.project.clone();
        if crate::desk::hub::away::pause::is_paused(&project) {
            continue;
        }
        let mine = |m: &str| sent.iter().filter(|(p, x)| *p == project && x == m).count();
        // A free slot there (#798: its items at work, every machine and this Mac alike), and on this Mac, when it takes
        // one, a free folder of its own too (#711: one that doesn't starts there and waits in line for a folder).
        // And room under the machine's limit for every Desk's items (#1830), counting every Desk's starts sent off here.
        let sent_all = |m: &str| sent.iter().filter(|(_, x)| x == m).count();
        let slot = |m: &str| machine_cap(st, &project, m).is_none_or(|n| crate::desk::hub::turn::slots::load(st, &project, m, &id) + mine(m) < n) && crate::desk::hub::turn::all_desks::room_plus(st, m, &id, sent_all(m));
        // Never a machine taking no work now (#1398), nor one without Pi for a Pi item (#1700): it waits for it.
        let room = |m: &str| slot(m) && crate::desk::hub::landing::no_pi::off_for(st, it, m).is_none() && (!crate::desk::hub::landing::remote_item::takes_slot(it, m) || machine_cap(st, &project, m).is_none_or(|n| machine_load(st, &project, m) + mine(m) < n));
        let places = start_places(st, it);
        // A place named for it that can't be used (no folder known there): it starts, and its start says why.
        let place = match start_place(st, it) {
            Ok(_) => places.iter().filter(|m| room(m)).min_by_key(|m| machine_load(st, &project, m) + mine(m)).cloned(),
            Err(_) => Some(String::new()),
        };
        // Waiting for a slot (as its row says), or only for a folder.
        let no_slot = place.is_none() && !places.iter().any(|m| slot(m));
        let Some(m) = place else {
            if let Some(it) = st.desk.item_mut(&id).filter(|i| i.slot_wait != no_slot) {
                it.slot_wait = no_slot;
                fx.items.push(id.clone());
            }
            continue;
        };
        sent.push((project.clone(), m));
        let lead = st.desk.lead.get(&project).cloned();
        let Some(it) = st.desk.item_mut(&id) else { continue };
        let why = it.after_why.clone();
        (it.room_wait, it.slot_wait, it.state, it.updated) = (false, false, "new".into(), secs(now));
        fx.items.push(id.clone());
        let (by, by_sid) = lead.as_ref().map_or(("Desk", ""), |l| (l.name.as_str(), l.sid.as_str()));
        fx.starts.push(NewStart { project, id, why, by: by.into(), by_sid: by_sid.into() });
    }
}

/// Before the room sweep: an older save's named machine read as waiting for room, and one taken by other means
/// meanwhile (routed, started, put after another) no longer waiting.
fn room_waits_tidied(st: &mut Store) {
    for it in st.desk.items.iter_mut() {
        // A save from before #776 named the machine: only that it waits is kept.
        if !it.machine_wait.is_empty() {
            it.machine_wait.clear();
            it.room_wait = true;
        }
        if it.room_wait && (it.holder.is_some() || it.state != "queued" || it.next_for.is_some() || it.after.is_some()) {
            it.room_wait = false;
        }
    }
}

/// Items given to a session on this Mac and waiting in line for a folder of their own there, not begun (#711): with a
/// machine ticked for the Desk that has room, each goes to a new session there instead (its session told to leave
/// it), one per free slot. One you chose to start on this Mac, or sent back with your words, stays in line; so does one
/// given to its session by name (#1240: the lead's ROUTE to it, or your Give), which waits there for a folder.
fn move_off_full_mac(st: &mut Store, now: u64, fx: &mut Effects) {
    use crate::desk::hub::landing::remote_item::{has_room, machine_cap, machine_load};
    let mut line: Vec<(u32, u64, String)> = st.desk.items.iter()
        .filter(|i| i.state == "queued" && i.tree.is_none() && i.remote.is_none() && crate::desk::hub::landing::trees::in_line(i) && i.back_waiting.is_empty())
        .filter(|i| !i.named && i.start_on.is_none() && i.on_machine.is_none() && i.in_repo.is_none() && i.copy_on.is_none())
        .filter(|i| i.holder.as_ref().is_some_and(|h| h.kind == "session" && st.sessions.get(h.to()).is_some_and(|s| s.origin.machine.is_empty())))
        .map(|i| (i.queue_order.unwrap_or(u32::MAX), i.updated, i.id.clone())).collect();
    line.sort();
    let mut sent: Vec<(String, String)> = Vec::new();
    for (_, _, id) in line {
        let Some(it) = st.desk.item(&id) else { continue };
        let project = it.project.clone();
        if crate::desk::hub::away::pause::is_paused(&project) {
            continue;
        }
        // Only to a machine that can do it (#1021).
        let ticked = crate::desk::hub::landing::fit::able(st, it, crate::desk::machine_pref::of(&project).spread());
        let room = |st: &Store, m: &String| {
            let mine = sent.iter().filter(|(p, x)| *p == project && x == m).count();
            let all = sent.iter().filter(|(_, x)| x == m).count();
            has_room(st, &project, m) && machine_cap(st, &project, m).is_none_or(|n| machine_load(st, &project, m) + mine < n) && crate::desk::hub::turn::all_desks::room_plus(st, m, &id, all)
        };
        let Some(m) = ticked.iter().filter(|m| !m.is_empty()).find(|m| room(st, m)).cloned() else { continue };
        sent.push((project.clone(), m.clone()));
        let lead = st.desk.lead.get(&project).cloned();
        let name = crate::machines::display_name(&m);
        let Some(it) = st.desk.item_mut(&id) else { continue };
        if let Some(h) = it.holder.clone() {
            fx.sends.push(crate::desk::hub::core::desk::kinded((h.to().to_string(), format!("Desk item #{} ({}) has moved to a new session on {name}, which has room: this Mac's folders are all in use. Leave it; don't start on it.", it.id, it.title)), crate::sessions::Kind::Route));
            it.remember_holder();
            it.moved_from = Some(h);
        }
        (it.holder, it.state, it.updated) = (None, "new".into(), secs(now));
        (it.tree_wait, it.no_copy_wait) = (false, false);
        it.tree_wait_repo.clear();
        let why = [it.after_why.trim(), &format!("Moved to {name}: this Mac's folders for this Desk were all in use.")].iter().filter(|w| !w.is_empty()).copied().collect::<Vec<_>>().join("\n\n");
        fx.items.push(id.clone());
        let (by, by_sid) = lead.as_ref().map_or(("Desk", ""), |l| (l.name.as_str(), l.sid.as_str()));
        fx.starts.push(NewStart { project, id, why, by: by.into(), by_sid: by_sid.into() });
    }
}

/// Item `id`, next for a session, started now (Start now, or the lead's START), not waiting for anything: in that
/// session if it's free, else in a fresh session with the hand-off. False when it isn't next for a session.
pub(crate) fn start_next_now(st: &mut Store, project: &str, id: &str, why: &str, by: (&str, &str), now: u64, fx: &mut Effects) -> bool {
    let Some(it) = st.desk.item(id).filter(|i| i.holder.is_none()) else { return false };
    let Some(h) = it.next_for.clone() else { return false };
    let alive = st.sessions.get(h.to()).is_some();
    if alive && busy_with(st, &h, id).is_none() {
        if let Some(it) = st.desk.item_mut(id) {
            it.after = None;
            if !why.trim().is_empty() {
                it.after_why = why.to_string();
            }
        }
        start_in(st, project, id, &h, now, fx);
        return true;
    }
    let handoff = handoff(st, it, &h, if alive { "it was busy when the item was started now" } else { "it closed" });
    let why = [why.trim(), handoff.as_str()].iter().filter(|w| !w.is_empty()).copied().collect::<Vec<_>>().join("\n\n");
    fresh_where_session_is(st, id, &h);
    let Some(it) = st.desk.item_mut(id) else { return false };
    (it.next_for, it.after, it.state, it.updated) = (None, None, "new".into(), secs(now));
    // Started now: with every copy in use it works where its session is, in line for the next free one (#548).
    (it.tree_wait, it.no_copy_wait) = (false, true);
    it.tree_wait_repo.clear();
    fx.items.push(id.to_string());
    fx.starts.push(NewStart { project: project.into(), id: id.into(), why, by: by.0.into(), by_sid: by.1.into() });
    true
}

/// Item `id` starts in `h`, the session it was next for, now free: held by it, at work, and sent it.
fn start_in(st: &mut Store, project: &str, id: &str, h: &Holder, now: u64, fx: &mut Effects) {
    let rule = rule_for(st, project, id);
    let lead = st.desk.lead.get(project).cloned();
    let h = crate::desk::hub::core::desk::holder_of(st, &h.sid).filter(|_| h.lead_sid.is_empty()).unwrap_or_else(|| h.clone());
    let Some(it) = st.desk.item_mut(id) else { return };
    let (why, refused) = (it.after_why.clone(), it.after_refused.clone());
    // Reopened while it was busy: back to it now with your words, as a new piece of its chat (#577).
    let back = std::mem::take(&mut it.back_message);
    let back = (!back.is_empty() && it.moved_from.as_ref().is_some_and(|m| m.sid == h.sid && m.lead_sid == h.lead_sid)).then_some(back);
    crate::desk::hub::turn::route::held_by(it, &h, refused, None, &why, now);
    match back {
        Some(message) => {
            it.held_by(&h.sid, now);
            fx.backs.push((id.to_string(), message.clone()));
            fx.sends.push(crate::desk::hub::core::desk::kinded((h.to().to_string(), message), crate::sessions::Kind::Brief));
        }
        None => fx.sends.push(crate::desk::hub::core::desk::kinded((h.to().to_string(), crate::desk::handed_words(it, "", &rule)), crate::sessions::Kind::Brief)),
    }
    fx.items.push(id.to_string());
    let (by, by_sid) = lead.as_ref().map_or(("Desk", ""), |l| (l.name.as_str(), l.sid.as_str()));
    decide(st, project, Some(id.to_string()), by, by_sid, &format!("Started #{id} in {}, free now", h.name), "", now, fx);
    if let Some(d) = st.desk.decisions.last_mut() {
        d.undo = "none".into();
    }
}

/// What a fresh session is told of item `it`, which was next for `h` and came to it instead (`because`: why): why it
/// came to it, and the files `h` touched for its items, to read first.
fn handoff(st: &Store, it: &DeskItem, h: &Holder, because: &str) -> String {
    let mut out = format!("Hand-off: #{} was next for {}, which knows this area, but {because}, so the item came to you.", it.id, h.name);
    let mut files: Vec<String> = Vec::new();
    let theirs = |i: &DeskItem| holds(i, h) || i.held_before.iter().any(|(by, _, _)| *by == h.sid);
    for i in st.desk.items.iter().filter(|i| i.project == it.project && theirs(i)) {
        let shown = crate::desk::hub::core::view::shown(st, i);
        for f in i.files.iter().chain(shown.files.iter()) {
            if !files.contains(f) {
                files.push(f.clone());
            }
        }
    }
    if !files.is_empty() {
        files.truncate(30);
        out.push_str(&format!(" Files {} touched for its items, to read first: {}.", h.name, files.join(", ")));
    }
    out
}

impl Hub {
    /// The queue's sweep on its own (a wait run out with nothing else happening), its follow-up done as any change's.
    pub(crate) fn desk_queue_tick(&self) {
        let now = crate::clock::now_ms();
        let fx = self.write(|st| {
            if st.desk.run.queue_timer <= now {
                st.desk.run.queue_timer = 0;
            }
            let mut fx = Effects::default();
            sweep(st, now, &mut fx);
            fx
        });
        self.desk_done(fx);
    }

    /// The sweep before a change's follow-up, and the next wait to run out kept in time: a sweep is due then.
    pub(crate) fn desk_queue_sweep(&self, fx: &mut Effects) {
        let now = crate::clock::now_ms();
        let due = self.write(|st| {
            sweep(st, now, fx);
            // Notes the lead said before anyone held their items go to their holders now (#1225): after the sweep, so
            // an item it just started takes them too.
            crate::desk::hub::turn::route::deliver_kept_notes(st, now, fx);
            let next = st.desk.items.iter().filter_map(fresh_at).filter(|at| *at > now).min()?;
            let timer = st.desk.run.queue_timer;
            if timer > now && timer <= next {
                return None;
            }
            st.desk.run.queue_timer = next;
            Some(next)
        });
        if let Some(at) = due {
            self.later(at - now, |h| h.desk_queue_tick());
        }
    }
}

#[cfg(test)]
impl Hub {
    /// Item `id`'s files as its holder's work left them, nothing else changed: for a hand-off to name.
    pub(crate) fn desk_put_files(&self, id: &str, files: &[&str]) {
        self.write(|st| {
            if let Some(it) = st.desk.item_mut(id) {
                it.files = files.iter().map(|f| f.to_string()).collect();
            }
        });
    }
}
