//! Routing a Desk item (desk/hub/core/desk.rs): route, note, give, start fresh, reopen, release what waits on it, and the
//! decisions made on the way.

use crate::desk::hub::prelude::*;
use crate::desk::{DeskDecision, DeskItem, Holder, OnMachine};
use crate::desk::hub::core::members::{added_to_desk, away_refuses, join, may_route};
use crate::desk::hub::core::desk::{Effects, NewStart, ask_of, at_work, holder_of, resolve, rule_for, secs};

/// When items waiting on item `it` start (#808): "landed" or "checked", by its Desk's setting (desk/lands.rs "waits").
pub(crate) fn waits_point(st: &Store, it: &DeskItem) -> &'static str {
    crate::desk::lands::lands_of(&it.project, &crate::desk::hub::core::view::holder_folder(st, it)).waits
}

/// Whether item `id` has landed: to check after its landing, its steps after landing done (#808), or its commit on
/// main and only its install left (#1215: waiting items started only once the app was installed, half an hour on or
/// more, though nothing of theirs needs that install). One to check with nothing to land (#1242: a check, mocks or a
/// plan, worked on another machine or on a Desk whose work you commit yourself) never lands: it counts as landed there.
pub(crate) fn landed(it: &DeskItem) -> bool {
    (it.state == "to_check" && (it.finish.as_ref().is_some_and(|f| f.step == "checked") || (it.finish.is_none() && it.mocks_only))) || on_main(it)
}

/// Whether finishing item `it`'s work is on main with only the app's install left: waiting for it, in it, or stopped
/// on it (its commit stays on main), or stopped on a step after landing.
pub(crate) fn on_main(it: &DeskItem) -> bool {
    use crate::desk::hub::landing::install::{installing, stopped_install};
    it.state == "finishing"
        && it.finish.as_ref().is_some_and(|f| !f.commit.is_empty() && !f.repo.is_empty() && (f.step == "queued" || installing(&f.step) || stopped_install(&f.step) || f.step == "after_failed"))
}

/// Whether what waits on item `id` may start: it's gone or done, or it has landed on a Desk whose waiting items start
/// once the one before lands (#808).
pub(crate) fn let_go(st: &Store, id: &str) -> bool {
    st.desk.item(id).is_none_or(|it| it.state == "done" || (landed(it) && waits_point(st, it) == "landed"))
}

/// Items queued after `id` start now, with no reason (why it was queued isn't why it starts): called once `id` is done
/// (Looks right, #576: a session keeps its item till then), or has landed where its Desk starts them then (#808,
/// act.rs `release_landed`), or leaves the queue (`hand_on`). One next for a session
/// waits for it from now (desk/hub/turn/queue.rs). While its Desk is paused (#366), nothing starts: they stay queued,
/// and Resume starts them.
pub(crate) fn release(st: &mut Store, id: &str, now: u64, fx: &mut Effects) {
    // Each waiter by its own Desk (#540: one on another Desk on the same code waits on it too): its rule, its lead,
    // and whether it's paused.
    let waiting: Vec<(String, String)> = st.desk.items.iter().filter(|i| i.after.as_deref() == Some(id) && i.state == "queued").map(|i| (i.id.clone(), i.project.clone())).collect();
    for (wid, project) in waiting {
        if crate::desk::hub::away::pause::is_paused(&project) {
            continue;
        }
        let rule = rule_for(st, &project, &wid);
        let lead = st.desk.lead.get(&project).cloned();
        // At once (#798): with no free slot where its session is, it waits there for one.
        let room = crate::desk::hub::turn::slots::free(st, &project, &wid);
        let Some(it) = st.desk.item_mut(&wid) else { continue };
        it.after = None;
        // Put after another for its session by the lead (#1243): it stays for that session, not a fresh one.
        it.chained = it.next_for.is_some();
        it.updated = secs(now);
        if !crate::desk::hub::turn::slots::hold_released(it, room, now) {
            start_released(it, &rule, lead.as_ref(), now, fx);
        }
        fx.items.push(it.id.clone());
    }
}

/// `release` for an item that's done or has landed: what it lets go kept on it (`released`), so Undo can hold back
/// those not started yet and a Send back can tell those at work (act.rs, #808).
pub(crate) fn release_kept(st: &mut Store, id: &str, now: u64, fx: &mut Effects) {
    let ids: Vec<String> = st.desk.items.iter().filter(|i| i.after.as_deref() == Some(id) && i.state == "queued" && !crate::desk::hub::away::pause::is_paused(&i.project)).map(|i| i.id.clone()).collect();
    if let Some(it) = st.desk.item_mut(id).filter(|_| !ids.is_empty()) {
        for w in ids {
            if !it.released.contains(&w) {
                it.released.push(w);
            }
        }
        fx.items.push(id.to_string());
    }
    release(st, id, now, fx);
}

/// Item `id` has landed (`landed`): on a Desk whose waiting items start then (#808), what waits on it starts now.
pub(crate) fn release_landed(st: &mut Store, id: &str, now: u64, fx: &mut Effects) {
    if st.desk.item(id).is_some_and(landed) && let_go(st, id) {
        release_kept(st, id, now, fx);
    }
}

/// Item `id` leaves the queue without being done (dropped), and it waited on `ahead`: what was queued after
/// it waits on `ahead` in its place while that one is still to be done (the queue keeps them off the same files, as
/// MERGE and Put before hand a wait on; a parked `ahead` still counts, #1727), else starts now (`release`).
pub(crate) fn hand_on(st: &mut Store, id: &str, ahead: Option<&str>, now: u64, fx: &mut Effects) {
    let open = ahead.filter(|a| *a != id).filter(|a| st.desk.item(a).is_some_and(|w| w.state != "done"));
    if let Some(a) = open {
        for it in st.desk.items.iter_mut().filter(|i| i.after.as_deref() == Some(id) && i.state == "queued") {
            it.after = Some(a.to_string());
            it.updated = secs(now);
            fx.items.push(it.id.clone());
        }
        return;
    }
    release(st, id, now, fx);
}

pub(crate) fn start_released(it: &mut DeskItem, rule: &str, lead: Option<&crate::desk::Lead>, now: u64, fx: &mut Effects) {
    // Next for a session (#576): it waits for that one from now, and the queue's sweep starts it.
    if it.holder.is_none() && it.next_for.is_some() {
        (it.state, it.queued_at) = ("queued".into(), now);
    } else if let Some(h) = &it.holder {
        it.state = "working".into();
        fx.sends.push(crate::desk::hub::core::desk::kinded((h.to().to_string(), crate::desk::handed_words(it, "", rule)), crate::sessions::Kind::Brief));
    } else {
        it.state = "new".into();
        let (by, by_sid) = lead.map_or(("Desk", ""), |l| (l.name.as_str(), l.sid.as_str()));
        fx.starts.push(NewStart { project: it.project.clone(), id: it.id.clone(), why: String::new(), by: by.into(), by_sid: by_sid.into() });
    }
}

/// Whether item `from` is `id`, or waits on it: directly, or through the items it waits on.
pub(crate) fn waits_on(st: &Store, from: &str, id: &str) -> bool {
    let mut at = Some(from.to_string());
    // Bounded by the item count: a chain longer than that has a loop of its own.
    for _ in 0..=st.desk.items.len() {
        let Some(a) = at else { return false };
        if a == id {
            return true;
        }
        at = st.desk.item(&a).and_then(|i| i.after.clone());
    }
    false
}

/// A decision noted on `project`'s Desk: one that can be undone.
#[allow(clippy::too_many_arguments)]
pub(crate) fn decide(st: &mut Store, project: &str, item: Option<String>, by: &str, sid: &str, text: &str, why: &str, now: u64, fx: &mut Effects) {
    let id = st.desk.decision_id(now);
    st.desk.decisions.push(DeskDecision { id: id.clone(), project: project.into(), item_id: item, by: by.into(), sid: sid.into(), text: text.into(), why: why.into(), at: secs(now), undo: "can".into(), kept: false, call: false, minor: false, delivery: None, act: String::new(), asked: String::new(), draft: None, change: String::new() });
    fx.decisions.push(id);
}

/// A judgment call (a DECIDED line) noted on `project`'s Desk: `decide`, shown in its Decisions list unless it's
/// housekeeping (`minor`) or dispatch work (DeskDecision::sort_call; `lead`: the Desk lead's, else its holder's).
#[allow(clippy::too_many_arguments)]
pub(crate) fn decide_call(st: &mut Store, project: &str, item: Option<String>, by: &str, sid: &str, (text, why, minor): (&str, &str, bool), lead: bool, now: u64, fx: &mut Effects) {
    // Said again in a later reply: already on the list (#420).
    if st.desk.decisions.iter().any(|d| d.same_call(project, item.as_deref(), sid, text)) {
        return;
    }
    decide(st, project, item, by, sid, text, why, now, fx);
    if let Some(d) = st.desk.decisions.last_mut() {
        d.call = true;
        d.minor = minor;
        d.sort_call(lead);
    }
}

/// Why item `id` can't wait on item `a`, as the lead is told ("#a, which …"); None when it can. Not after an item
/// that's unknown or over, nor one that (through those it waits on) waits on this one: both would wait forever.
/// The item then starts now.
fn after_refused(st: &Store, a: &str, id: &str) -> Option<String> {
    // Another Desk's item on the same code is fine (#540); one on other code isn't.
    if st.desk.item(a).zip(st.desk.item(id)).is_some_and(|(a, i)| !crate::desk::across::same_code(st, &a.project, &i.project)) {
        return Some(format!("#{a}, which is on a Desk on other code"));
    }
    if a == id {
        return Some(format!("#{a}, itself"));
    }
    if waits_on(st, a, id) {
        return Some(format!("#{a}, which waits on it"));
    }
    match st.desk.item(a) {
        None => Some(format!("#{a}, which isn't an item")),
        Some(w) if w.state == "done" => Some(format!("#{a}, which is already done")),
        Some(_) => None,
    }
}

/// Who the lead is (its name and session), for what it decides.
pub(crate) struct By<'a> {
    pub(crate) name: &'a str,
    pub(crate) sid: &'a str,
}

/// Item `id` to the session named `to` ("new": one Cue starts for it), now or after another item, as the lead asked.
/// What the lead is told of it (#248): "Taken: …" and "Asked: …" (neither sent after its turn: the user's card asks), or
/// "Refused: …" with the reason and what it can do instead. None
/// when Cue tells it another way: a name no session goes by, or an `after` or a reopen refused (with its next message,
/// from the Desk block); a new session that can't start (at once, from desk/hub/lead/run.rs).
#[allow(clippy::too_many_arguments)]
pub(crate) fn route(st: &mut Store, project: &str, by: &By, id: &str, to: &str, after: Option<String>, why: &str, now: u64, fx: &mut Effects) -> Option<String> {
    route_placed(st, project, by, id, to, after, why, false, now, fx)
}

/// `route`, `elsewhere` when the lead's route to new names another place (machine, folder or repository) than where
/// the item's session runs (#1259): a session Cue just started for it in the wrong place is moved then, not kept.
#[allow(clippy::too_many_arguments)]
pub(crate) fn route_placed(st: &mut Store, project: &str, by: &By, id: &str, to: &str, after: Option<String>, why: &str, elsewhere: bool, now: u64, fx: &mut Effects) -> Option<String> {
    let rule = rule_for(st, project, id);
    if let Some(no) = unroutable(st, project, id) {
        return Some(no);
    }
    let fresh = to.eq_ignore_ascii_case("new") || to.eq_ignore_ascii_case("me");
    // Its holder by the name or id its item saved, though not on the Desk's routes list (#784): left, or another Desk's.
    let holder = if fresh { None } else { resolve(st, project, to).or_else(|| saved_holder(st, id, to)) };
    let to_new = fresh || holder.as_ref().is_some_and(|h| h.sid == by.sid && h.lead_sid.is_empty());
    if let Some(no) = holder.as_ref().filter(|_| !to_new).and_then(|h| built_refusal(st, id, h).or_else(|| away_refuses(st, project, by, id, h))) {
        return Some(no);
    }
    let after = after.filter(|a| still_waits(st, a, holder.as_ref().filter(|_| !to_new)));
    // Finishing (its commit and install): the lead may take it off its finish only once it stopped on a question;
    // while its commit or install is under way, it's refused before anything else (the user isn't asked either).
    // A route back to its holder with a why is never dropped (#338): the why goes to it as a note, the item as it is.
    if let Some(no) = route_under_way(st, project, by, id, holder.as_ref(), why, now, fx) {
        return Some(no);
    }
    // A session not on the Desk (#1747): the lead adds it itself, listed in the Decisions with Undo, and the route goes on.
    if let Some(h) = holder.as_ref().filter(|h| !to_new && !may_route(st, project, h, id)) {
        added_to_desk(st, project, by, id, h, why, now, fx);
    }
    // With you to check, its session gone (#784): a send can't wake it, so a new session takes it with its work.
    if let Some(h) = left_holder(st, id, holder.as_ref(), to.eq_ignore_ascii_case("new")) {
        let left = format!("{} has left the Desk", h.name);
        return reopen_fresh(st, project, by, id, &h, &left, why, now, fx);
    }
    // With you to check, to new because you asked in the message this turn answers (#957): a new session takes it
    // with its holder's work, as your Send back to a fresh session does.
    if let Some(h) = asked_fresh(st, by.sid, id, to) {
        return reopen_fresh(st, project, by, id, &h, "you asked for a new session", why, now, fx);
    }
    let finishing = st.desk.item(id).is_some_and(|i| i.state == "finishing");
    let unfinished = finishing && (to_new || holder.is_some());
    if unfinished {
        // To the lead itself ("me", its own name): a new session, so nobody holds it till that starts.
        if let Err(no) = unfinish(st, id, holder.as_ref().filter(|_| !to_new), why, now) {
            return Some(no);
        }
        // Taken off its finish by the lead (#779): its card says the lead sent it back, not you.
        if let Some(c) = st.desk.item_mut(id).and_then(|i| i.checks.last_mut()) {
            c.back_by = by.name.to_string();
        }
    }
    if to_new {
        if let Some(taken) = fresh_already(st, id, elsewhere && to.eq_ignore_ascii_case("new"), now, fx) {
            return Some(taken);
        }
        if to.eq_ignore_ascii_case("new") {
            move_off(st, by, id, why, now, fx);
        }
        return start_fresh(st, project, by, id, after, why, now, fx);
    }
    if let Some(said) = holder.as_ref().and_then(|h| not_now(st, project, by, id, h, after.clone(), unfinished, why, now, fx)) {
        return said;
    }
    route_to_holder(st, project, by, id, to, holder, after, unfinished, &rule, why, now, fx)
}

/// A review of a repeat (#1405) goes to a session that built none of what it reviews: what the lead is told when `h`
/// built it; None when it may take it.
fn built_refusal(st: &Store, id: &str, h: &Holder) -> Option<String> {
    let it = st.desk.item(id)?;
    let of = crate::desk::one_cause::built_it(it, h.to()).or_else(|| crate::desk::one_cause::built_it(it, &h.sid))?;
    Some(format!("Refused: #{id} reviews why #{of}'s fix didn't hold, and {} worked on #{of}; a session that built none of it takes it: ROUTE: #{id} -> new", h.name))
}

/// Whether an item routed to `to` (None: a new session) after item `a` waits on it. Not when `a` is already past where
/// what waits on it starts (#1256: landed, or to check with nothing to land, where its Desk starts them then): nothing
/// more will let it go, so it goes now. One done is refused (`after_refused`). Routed to `a`'s own session it still
/// waits for it there, till Looks right (#576, #1243).
fn still_waits(st: &Store, a: &str, to: Option<&Holder>) -> bool {
    let its_session = |w: &DeskItem| w.holder.as_ref().zip(to).is_some_and(|(x, h)| x.sid == h.sid && x.lead_sid == h.lead_sid);
    !st.desk.item(a).is_some_and(|w| w.state != "done" && !its_session(w) && let_go(st, a))
}

/// Routed to holder `h`, item `id` doesn't go to it now: it waits (`waits_instead`), or `h` holds it already and waits
/// on the user's answer to a question it asked (#1397): nothing reaches it till that's answered (a send to it then
/// fails), so the route is refused, the item as it is, rather than taken and lost. What the lead is told; None when
/// it goes on to `h` now.
#[allow(clippy::too_many_arguments)]
fn not_now(st: &mut Store, project: &str, by: &By, id: &str, h: &Holder, after: Option<String>, unfinished: bool, why: &str, now: u64, fx: &mut Effects) -> Option<Option<String>> {
    if let Some(waits) = waits_instead(st, project, by, id, h, after, unfinished, why, now, fx) {
        return Some(waits);
    }
    asking_refusal(st, id, h).map(Some)
}

/// Routed to holder `h`, item `id` waits instead of going to it now: in the queue behind its work (#576), or for a
/// free slot on its machine (#798). What the lead is told then; none when it goes on to `h` now.
#[allow(clippy::too_many_arguments)]
fn waits_instead(st: &mut Store, project: &str, by: &By, id: &str, h: &Holder, after: Option<String>, unfinished: bool, why: &str, now: u64, fx: &mut Effects) -> Option<Option<String>> {
    // One item per session (#576), at work or waiting for your check: to a session busy with another, or after another
    // item, or behind items already waiting for it (a paused Desk's), it waits in the queue with no holder, next for
    // that session. One it holds already stays as it is.
    if queues(st, h, id) {
        let refused = after.as_deref().and_then(|a| after_refused(st, a, id)).unwrap_or_default();
        let waits = after.clone().filter(|_| refused.is_empty());
        let ahead = crate::desk::hub::turn::queue::ahead_for(st, h, id);
        // Its session only waits for your check (#1243): a fresh session takes it now, with a hand-off, not in 20 minutes.
        if let Some(x) = crate::desk::hub::turn::queue::only_checks(st, h, id).filter(|_| waits.is_none() && !ahead) {
            return Some(Some(crate::desk::hub::turn::queue::fresh_instead(st, project, by, id, h, &x, refused, why, now, fx)));
        }
        let q = crate::desk::hub::turn::queue::busy_with(st, h, id).is_some() || ahead;
        if waits.is_some() || q {
            return Some(crate::desk::hub::turn::queue::queue_for(st, project, by, id, h, waits, refused, why, now, fx));
        }
    }
    // At once (#798): an item not begun yet, routed while every slot on its session's machine is taken, waits for
    // one with that session (not sent yet). One already at work, finishing or with you to check goes as it did.
    if after.is_none() && !unfinished {
        let begins = st.desk.item(id).is_some_and(|i| matches!(i.state.as_str(), "new" | "queued") && !crate::desk::hub::turn::slots::takes(st, i));
        let m = crate::desk::hub::turn::slots::holder_machine(st, h);
        if begins && !crate::desk::hub::turn::slots::free_on(st, project, &m, id) && may_route(st, project, h, id) {
            return Some(crate::desk::hub::turn::slots::hold_for(st, project, (by.name, by.sid), id, h, why, now, fx));
        }
    }
    None
}

/// Item `id`'s holder, when `to` names it (as `goes_by` does, #1722, or by its id's first 6+ characters) and no session
/// on the Desk's routes list goes by `to` (#784): the lead can still send it back to the session that did it.
fn saved_holder(st: &Store, id: &str, to: &str) -> Option<Holder> {
    let want = to.trim().trim_start_matches('@').to_lowercase();
    let sid = want.strip_prefix("sid:").unwrap_or(&want).trim();
    let (it, h) = st.desk.item(id).and_then(|it| Some((it, it.holder.clone()?)))?;
    let by = |d: &str| crate::desk::session_name::names(d, &h.name, &h.item_no, &want);
    ((sid.len() >= 6 && h.sid.to_lowercase().starts_with(sid)) || by(st.desk.name_of(&it.project)) || by(st.desk.project_of(&it.project))).then_some(h)
}

/// Item `id`'s holder when it's with you to check (#784), it has no copy of its own here, its session is gone (closed,
/// or no longer in Cue, so no send wakes it), and the route is to that holder or to new: what Send back does then
/// (act.rs `to_fresh_session`), the lead may do too.
fn left_holder(st: &Store, id: &str, to: Option<&Holder>, to_new: bool) -> Option<Holder> {
    let it = st.desk.item(id).filter(|i| reopens(i) && i.tree.is_none())?;
    let h = it.holder.clone().filter(|h| st.sessions.get(h.to()).is_none())?;
    (to_new || to.is_some_and(|t| t.sid == h.sid && t.lead_sid == h.lead_sid)).then_some(h)
}

/// Item `id`'s holder when it's with you to check, the route is to new, and the lead's turn answers a message of
/// yours (#957): you asked for it to go to a new session.
fn asked_fresh(st: &Store, lsid: &str, id: &str, to: &str) -> Option<Holder> {
    let it = st.desk.item(id).filter(|i| to.eq_ignore_ascii_case("new") && reopens(i))?;
    let h = it.holder.clone()?;
    crate::desk::hub::stall::unstick::yours_answered(st, lsid).map(|_| h)
}

/// Item `id`, with you to check, sent back by the lead to a new session (#784: its holder `h` has left; #957: you
/// asked), `left` saying which: reopened for a new session, as your Send back does, with a hand-off naming the work so
/// far and the lead's why. Its work on another machine carries on there (#598: the new session starts from what was
/// pushed). What the lead is told.
#[allow(clippy::too_many_arguments)]
fn reopen_fresh(st: &mut Store, project: &str, by: &By, id: &str, h: &Holder, left: &str, why: &str, now: u64, fx: &mut Effects) -> Option<String> {
    if why.trim().is_empty() {
        return Some(format!("Refused: #{id} is with the user to check ({left}). To send it back, give a why (what's left to do), and a new session takes it with {0}'s work: ROUTE: #{id} -> new | why: …", h.name));
    }
    let left = left.to_string();
    let it = st.desk.item_mut(id)?;
    let hand = crate::desk::hub::turn::act::reopen_handoff(it, h, &left, why, "the Desk lead's");
    it.sent_back_from(h, "", why, now);
    (it.moved_from, it.reopen_note) = (Some(h.clone()), hand);
    (it.holder, it.state, it.after, it.next_for) = (None, "new".into(), None, None);
    (it.done_at, it.finish, it.close_on_check, it.check, it.asked) = (None, None, false, None, None);
    it.crew.clear();
    it.next.clear();
    it.after_why = why.to_string();
    it.route_failed.clear();
    it.reopen_refused.clear();
    it.mark_reopened();
    if let Some(c) = it.checks.last_mut() {
        (c.back, c.back_by) = (why.trim().to_string(), by.name.to_string());
    }
    it.updated = secs(now);
    fx.items.push(id.into());
    decide(st, project, Some(id.into()), by.name, by.sid, &format!("Sent #{id} back to a new session: {left}"), why, now, fx);
    if let Some(d) = st.desk.decisions.last_mut() {
        d.act = "send_back".into();
    }
    fx.starts.push(NewStart { project: project.into(), id: id.into(), why: format!("sent back by the lead; {left}, so a new session takes it"), by: by.name.into(), by_sid: by.sid.into() });
    Some(format!("Taken: #{id} to a new session with {}'s work ({left}; Cue is starting it).", h.name))
}

/// Item `id` finishing with its commit or install under way: refused, or (back to its holder, with a why) noted.
#[allow(clippy::too_many_arguments)]
fn route_under_way(st: &mut Store, project: &str, by: &By, id: &str, holder: Option<&Holder>, why: &str, now: u64, fx: &mut Effects) -> Option<String> {
    let busy = crate::desk::hub::landing::finish::under_way(st, id)?;
    let held = st.desk.item(id).and_then(|i| i.holder.clone());
    let back = held.filter(|b| holder.is_some_and(|h| h.sid == b.sid && h.lead_sid == b.lead_sid));
    // Back to its holder with a why while it only waits for an install that hasn't started (#1420): taken off it as
    // any finishing item is, back to work, its install waiting for its next DONE. Never a note that leaves it waiting
    // to install while its session works on it.
    let waits = !st.desk.run.finish_claims.contains(id) && st.desk.item(id).is_some_and(crate::desk::hub::landing::install_back::waits_to_install);
    if waits && back.is_some() && !why.trim().is_empty() {
        return None;
    }
    if let Some(b) = back.filter(|_| !why.trim().is_empty()) {
        return Some(match note(st, project, by, id, why, now, fx) {
            Ok(()) => format!("Noted: #{id} {busy}, so it stays as it is; your why went to {} as a note.", b.name),
            Err(no) => no,
        });
    }
    Some(format!("Refused: #{id} {busy}. You can wait for it, tell its holder something (NOTE: #{id} | …), or ask the user (ASK: #{id} | …)."))
}

/// Item `it` is to check, or at work only to answer your question on it while it was (#627): routing it back to its
/// holder reopens it.
fn reopens(it: &DeskItem) -> bool {
    it.state == "to_check" || it.asked.as_ref().is_some_and(|(was, _)| was == "to_check")
}

/// Item `id` to `holder` (none: no session goes by `to`), now or after another item: held by it and sent, or the
/// same route said again, or a reopen refused.
#[allow(clippy::too_many_arguments)]
fn route_to_holder(st: &mut Store, project: &str, by: &By, id: &str, to: &str, holder: Option<Holder>, after: Option<String>, unfinished: bool, rule: &str, why: &str, now: u64, fx: &mut Effects) -> Option<String> {
    let refused = after.as_deref().and_then(|a| after_refused(st, a, id)).unwrap_or_default();
    let waits = after.filter(|_| refused.is_empty());
    // Its holder on it now (mid-turn, or asking you): a route to it again is a turn repeating itself. Not on it (its
    // turn cut off by a crash or a quit, the item still "working"): the route sends it again.
    let busy = holder.as_ref().is_some_and(|h| at_work(st, h) || ask_of(st, h).is_some());
    // With you to check: routing it reopens it (back to work, sent again).
    let Some(h) = holder else {
        no_such_session(st, project, id, to, now, fx);
        return None;
    };
    let it = st.desk.item_mut(id)?;
    let reopen = reopens(it);
    let before = it.holder.clone();
    let same = before.as_ref().is_some_and(|b| b.sid == h.sid && b.lead_sid == h.lead_sid);
    // The same route said again (a later turn repeating itself): nothing to do. Sent back to its holder at work with
    // a new why (what's left, a correction): it's sent that, and its Steps show it.
    let unchanged = !unfinished && match &waits {
        Some(a) => it.state == "queued" && it.after.as_deref() == Some(a.as_str()),
        None => it.state == "working" && busy && why.trim().eq_ignore_ascii_case(it.after_why.trim()),
    };
    if same && unchanged {
        // Though an `after` refused is still news to the lead (it meant this one to wait).
        if !refused.is_empty() && it.after_refused != refused {
            it.after_refused = refused;
            fx.items.push(it.id.clone());
        }
        return Some(taken(id, &h.name, waits.as_deref()));
    }
    if let Some(no) = reopen.then(|| reopen_refused(it, before.as_ref(), same && waits.is_none(), why, now, fx)).flatten() {
        return Some(no);
    }
    let was_working = it.state == "working" && !unfinished;
    // Moved from a holder at work on it: that one stops.
    if let Some(b) = before.filter(|_| !same && it.state == "working") {
        tell_moved(&b, moved_words(&b, it, &h), fx);
    }
    fx.items.push(it.id.clone());
    if reopen && same && !unfinished { it.moved("sent_back", &h.name, &h.name, why, now) } // Sent back by the lead, kept (#2088).
    held_by(it, &h, refused, waits.clone(), why, now);
    // Sent back by the lead (#779): its card says so, not that you did.
    if reopen {
        it.mark_reopened();
        if let Some(c) = it.checks.last_mut() {
            c.back_by = by.name.to_string();
        }
    }
    let words = waits.is_none().then(|| crate::desk::handed_words(it, why, rule));
    let text = routed_text(id, &h.name, waits.as_deref(), (reopen || unfinished) && same, same && was_working);
    decide(st, project, Some(id.to_string()), by.name, by.sid, &text, why, now, fx);
    // Back to the session that had it, with what's left (#374): one of the lead's own moves.
    let back = same && waits.is_none() && (reopen || unfinished || was_working);
    routed_out(st, id, h.to(), words, back.then_some(why), now, fx);
    Some(taken(id, &h.name, waits.as_deref()))
}

/// Item `it`, to check, routed back (`to_it`: to its holder `before`, going now) with `why`, refused (`reopen_refusal`):
/// kept on it, and what the lead is told now, with the turn's other answers (#1397), not only in its next Desk block.
fn reopen_refused(it: &mut DeskItem, before: Option<&Holder>, to_it: bool, why: &str, now: u64, fx: &mut Effects) -> Option<String> {
    let note = reopen_refusal(it, before, to_it, why)?;
    if it.reopen_refused != note {
        it.reopen_refused = note.clone();
        it.updated = secs(now);
        fx.items.push(it.id.clone());
    }
    Some(format!("Refused: Cue didn't reopen #{}: {note}.", it.id))
}

/// A route of item `id` to `h`, its holder, refused while `h` waits on the user's answer to a question it asked (its
/// card open, #1397): what the lead is told. None when `h` doesn't hold it, or isn't asking.
fn asking_refusal(st: &Store, id: &str, h: &Holder) -> Option<String> {
    let it = st.desk.item(id)?;
    let held = it.holder.as_ref().is_some_and(|b| b.sid == h.sid && b.lead_sid == h.lead_sid);
    let card = ask_of(st, h).filter(|_| held)?;
    let q = crate::desk::hub::core::desk::ask_view(card)["text"].as_str().unwrap_or_default().trim().to_string();
    let name = &h.name;
    Some(format!("Refused: #{id} is already with {name}, and {name} is waiting on the user's answer to its question (\"{q}\"): nothing reaches it until that's answered. You can ask the user to answer it (ASK: #{id} | …), or route #{id} to new to start it over (ROUTE: #{id} -> new | why: …)."))
}

/// Item `id`'s words (`words`, when it goes now) to session `to`, the route just noted. Sent back with the lead's
/// words (`back`): the step is a send back with its delivery (#657), so it goes now even when the item has to wait for
/// a free copy (desk/hub/landing/back_words.rs `words_now`), and its page shows it as sent.
fn routed_out(st: &mut Store, id: &str, to: &str, words: Option<String>, back: Option<&str>, now: u64, fx: &mut Effects) {
    if back.is_some() {
        if let Some(d) = st.desk.decisions.last_mut() {
            d.act = "send_back".into();
        }
    }
    match words {
        Some(w) if back.is_some_and(|why| !why.trim().is_empty()) => send_step(st, id, to, w, now, fx),
        Some(w) => fx.sends.push(crate::desk::hub::core::desk::kinded((to.to_string(), w), crate::sessions::Kind::Brief)),
        None => {}
    }
}

/// Whether a route of item `id` to `h` goes through the queue (#576): an item not yet at work there, nor with you
/// to check or finishing (those stay with their holder).
fn queues(st: &Store, h: &Holder, id: &str) -> bool {
    st.desk.item(id).is_some_and(|i| {
        let theirs = i.holder.as_ref().is_some_and(|b| b.sid == h.sid && b.lead_sid == h.lead_sid);
        !theirs && matches!(i.state.as_str(), "new" | "queued" | "working")
    })
}

/// The lead's note on item `id` of `project` (NOTE:, or a route back to its holder while its finish is under way),
/// sent to whoever holds it, at any stage (#338): at work, queued, finishing, in the landing line or with you to check.
/// The item stays as it is; the note is one of its Steps, shown on its Thread, with how it was delivered.
/// An item on another Desk than the lead's (`from`) takes it too (#714): kept on that item, on its own Desk, and its
/// holder told which Desk's lead it's from.
/// Err: what the lead is told when there's no one to send it to.
pub(crate) fn note(st: &mut Store, from: &str, by: &By, id: &str, words: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    let words = words.trim();
    let it = st.desk.item(id).ok_or_else(|| format!("#{id} note not sent: no Desk has an item #{id}"))?;
    let project = it.project.clone();
    // Nobody holds it yet (#1225): routed to a new session in this same reply, queued, or not routed yet. Kept on
    // it, and sent to whoever takes it once it does (deliver_kept_notes).
    let Some(h) = it.holder.clone() else { return keep_note(st, from, by, id, words) };
    // Done (#1415): its holder finished it; a note now would only start it again on finished work (an old turn of the
    // lead's read again sent one days later). Refused as one nobody holds is.
    if it.state == "done" {
        return Err(format!("#{id} note not sent: it's done. To have more done on it, add a new item."));
    }
    // The same words to the same holder, its turn not ended since (#1147): it has them already, unanswered.
    let sent_key = format!("{}|{id}", h.to());
    let going = st.desk.run.notes_going.values().any(|(k, w, _)| *k == sent_key && w == words);
    if going || st.desk.run.notes_sent.get(&sent_key).is_some_and(|w| w.trim() == words) {
        return Err(format!("#{id} note not sent again: already sent to {}; it hasn't answered yet.", h.name));
    }
    let stage = match it.state.as_str() {
        "finishing" => match it.finish.as_ref().map(|f| f.step.as_str()) {
            Some("landing") => ", in the landing line",
            _ => ", finishing",
        },
        "to_check" => ", with the user to check",
        "queued" => ", queued",
        _ => "",
    };
    let crew = if h.kind == "crew" { format!("For your teammate {}: ", h.name) } else { String::new() };
    let lead = if from == project { "the Desk lead".to_string() } else { format!("the lead of the {} Desk", st.desk.name_of(from)) };
    let mut message = format!("{crew}Note from {lead} on Desk item #{id} ({}{stage}): {words}", it.title);
    if it.state == "to_check" {
        message.push_str(&format!("\n{}", crate::desk::not_done_words(id)));
    }
    // Waiting for a free copy (#1510): its holder may have nothing else from Cue yet, so it's told to wait for it.
    if crate::desk::hub::landing::trees::in_line(it) {
        message.push_str(&crate::desk::hub::landing::back_words::wait_words(&it.tree_wait_repo));
    }
    decide(st, &project, Some(id.to_string()), by.name, by.sid, words, &format!("note to {}", h.name), now, fx);
    if let Some(step) = st.desk.decisions.last_mut() {
        step.undo = "none".into();
    }
    send_step(st, id, h.to(), message, now, fx);
    // Taken as sent, and what its holder asked you as answered, only once it went (`note_went`, #1582).
    if let Some(step) = st.desk.decisions.last() {
        st.desk.run.notes_going.insert(step.id.clone(), (sent_key, words.to_string(), id.to_string()));
    }
    // Its holder's TO LEAD lines on it to this lead are answered now (#1172): their bands say so.
    crate::desk::tell::lead_answered(st, from, &h, id, words, now, fx);
    // From another Desk's lead (#1123): a band on this item's Desk too, till you dismiss it.
    if from != project {
        let p = st.desk.project_of(from).to_string();
        crate::desk::tell::note_band(st, from, &p, by.name, by.sid, &project, id, words, now, fx);
    }
    Ok(())
}

/// How the lead's notes sent as `steps` went (`went`: "sent", "kept" or "failed: …", Hub::desk_went): `note_went` for
/// each. The items whose asks they answered, to save.
pub(crate) fn notes_went(st: &mut Store, steps: &[String], went: &str) -> Vec<DeskItem> {
    let ids: Vec<String> = steps.iter().filter_map(|s| note_went(st, s, went)).collect();
    ids.iter().filter_map(|id| st.desk.item(id).cloned()).collect()
}

/// How the lead's note sent as step `step` went, #1582: once it went it's taken as sent (the same words aren't sent
/// again till its holder's turn ends), and once it reached its holder what that holder asked you is answered by it
/// (#559). Failed, it can be sent again. The item whose ask it cleared.
fn note_went(st: &mut Store, step: &str, went: &str) -> Option<String> {
    let (key, words, id) = st.desk.run.notes_going.remove(step)?;
    if went.starts_with("failed") {
        return None;
    }
    st.desk.run.notes_sent.insert(key, words);
    if went != "sent" {
        return None;
    }
    st.desk.item_mut(&id).and_then(|i| i.asks.take()).map(|_| id)
}

/// The lead's note on item `id`, which nobody holds yet (#1225): kept for whoever takes it. The same words kept
/// already are kept once. Err: it's done, so nobody will take it.
fn keep_note(st: &mut Store, from: &str, by: &By, id: &str, words: &str) -> Result<(), String> {
    let it = st.desk.item_mut(id).ok_or_else(|| format!("#{id} note not sent: no Desk has an item #{id}"))?;
    if it.state == "done" {
        return Err(format!("#{id} note not sent: it's done and nobody holds it"));
    }
    if !it.notes_waiting.iter().any(|n| n.words.trim() == words) {
        it.notes_waiting.push(crate::desk::model::KeptNote { from: from.to_string(), by_name: by.name.to_string(), by_sid: by.sid.to_string(), words: words.to_string(), step: String::new() });
    }
    Ok(())
}

/// The notes kept on items nobody held (#1225), sent now to whoever holds each: the session started for it, the one
/// it was routed or given to, or the one it was queued for once it starts there. Run after every Desk change
/// (desk/hub/turn/queue.rs `sweep`), so a note follows the brief its holder was just sent.
pub(crate) fn deliver_kept_notes(st: &mut Store, now: u64, fx: &mut Effects) {
    let due: Vec<(String, Vec<crate::desk::model::KeptNote>)> = st.desk.items.iter_mut()
        .filter(|i| i.holder.is_some() && !i.notes_waiting.is_empty())
        .map(|i| (i.id.clone(), std::mem::take(&mut i.notes_waiting)))
        .collect();
    for (id, notes) in due {
        for n in notes {
            // Yours, from its chat (#1260): to its holder as a note from you, on the step marked waiting till now.
            if !n.step.is_empty() {
                crate::desk::hub::turn::whose::deliver_yours(st, &id, &n, now, fx);
                continue;
            }
            let by = By { name: &n.by_name, sid: &n.by_sid };
            // Refused only when its holder has these words already: nothing more to send.
            let _ = note(st, &n.from, &by, &id, &n.words, now, fx);
        }
        fx.items.push(id);
    }
}

/// The step just noted (the last decision) goes to session `to` as `message`, about item `id`: kept on it as its
/// delivery, "sending" till Cue has handed it over (`Hub::desk_went` notes how that went, #437).
pub(crate) fn send_step(st: &mut Store, id: &str, to: &str, message: String, now: u64, fx: &mut Effects) {
    if let Some(step) = st.desk.decisions.last_mut() {
        step.delivery = Some(crate::desk::model::DeskDelivery { session_id: to.to_string(), text: message.clone(), at_ms: now, went: "sending".into(), cue: false });
        fx.went.push((step.id.clone(), to.to_string(), id.to_string()));
    }
    fx.sends.push(crate::desk::hub::core::desk::kinded((to.to_string(), message), crate::sessions::Kind::Note));
}

/// "Taken: #12 to web." (after `waits`, when it's queued): what the lead is told of a route made (#248).
fn taken(id: &str, name: &str, waits: Option<&str>) -> String {
    match waits {
        Some(a) => format!("Taken: #{id} to {name}, after #{a}."),
        None => format!("Taken: #{id} to {name}."),
    }
}

/// Why the lead can't route item `id` at all, as it's told (#248): Cue has no such open item, it's another Desk's, or
/// it's done. None: it can (the rest is `route`'s).
fn unroutable(st: &Store, project: &str, id: &str) -> Option<String> {
    match st.desk.item(id) {
        None => Some(format!("Refused: #{id} isn't an open item on this Desk. You can route an item the Desk block lists, or add it first with ITEM:.")),
        Some(i) if i.project != project => Some(format!("Refused: #{id} belongs to another Desk. You can route only this Desk's items.")),
        Some(i) if i.state == "held" => Some(format!("Refused: #{id} is parked: the user starts it themselves (its Start button). You can ask them (ASK: #{id} | …).")),
        Some(i) if i.state == "done" => Some(format!("Refused: #{id} is done. You can ask the user to reopen it (ASK: #{id} | …), or add a new ITEM for what's left.")),
        _ => None,
    }
}

/// The lead's route of finishing item `id` (#248), to holder `h` (None: a new session): once it stopped on a question
/// (a word, a clash, a long wait, a failed install), its finish is let go and it's back at work: sent back to its
/// holder (with a why: what to fix), or handed on. Nothing of the finish is left to refer to it: no commit is being
/// made, and it's out of the install line (`under_way`); commits it made stay, as Send back leaves them.
/// Err: what the lead is told when it can't: it's sent back to its holder with no why (`route` refuses one whose
/// finish is under way before this).
fn unfinish(st: &mut Store, id: &str, h: Option<&Holder>, why: &str, now: u64) -> Result<(), String> {
    let it = st.desk.item_mut(id).ok_or_else(|| format!("Refused: #{id} isn't an open item on this Desk."))?;
    let question = it.finish.as_ref().map(|f| f.question.clone()).unwrap_or_default();
    let back = h.filter(|h| it.holder.as_ref().is_some_and(|b| b.sid == h.sid && b.lead_sid == h.lead_sid));
    if let Some(b) = back.filter(|_| why.trim().is_empty()) {
        let name = &b.name;
        return Err(format!("Refused: #{id} stopped while finishing ({question}), and sending it back to {name} needs a why. You can send it back with one (ROUTE: #{id} -> {name} | why: what to fix), hand it to another session, or ask the user (ASK: #{id} | …)."));
    }
    // Kept on the DONE it answers, as Send back keeps yours: its card says why it went back.
    let said = if why.trim().is_empty() { question } else { why.trim().to_string() };
    if let Some(c) = it.checks.last_mut() { c.back = said.clone(); }
    (it.state, it.done_at, it.finish) = ("working".into(), None, None);
    it.check = None;
    if let Some(b) = back { it.moved("sent_back", &b.name, &b.name, &said, now) } // Back to its holder, kept (#2088).
    // To a new session: nobody holds it till it starts (start_fresh takes only an item nobody holds).
    if h.is_none() {
        it.moved_on("sent_back", "", &said, now);
        it.moved_from = it.holder.clone();
        (it.holder, it.state) = (None, "new".into());
        it.crew.clear();
    }
    it.updated = secs(now);
    Ok(())
}

/// How long after Cue started a session for an item a route of it to new still finds it there (unless that
/// session's first turn has ended): past it, the lead may move it on (one stuck in its first turn, say).
const JUST_STARTED_MS: u64 = 10 * 60_000;

/// Item `id` has a new session already, or one on its way (#656): Cue is starting one for it (from this turn's
/// lines, or one before), or the session it holds is the one Cue started for it, in its first turn and its first `JUST_STARTED_MS`. A
/// route to new then starts no second session and moves nothing: what the lead is told. (It read as waiting in a Desk
/// block made while the session was starting, and #655 ended up at work in two.) `elsewhere`: the route names another
/// place than where that session runs (#1259): it started in the wrong place, so it's moved (`move_off` stops its turn).
fn fresh_already(st: &Store, id: &str, elsewhere: bool, now: u64, fx: &Effects) -> Option<String> {
    if st.desk.run.new_starts.contains(id) || fx.starts.iter().any(|s| s.id == id) {
        return Some(format!("Refused: #{id} has a new session starting for it already; Cue starts no second one. Nothing to do: it is on its way."));
    }
    let it = st.desk.item(id)?;
    let just = st.desk.run.started_for.get(id).filter(|(_, at)| now.saturating_sub(*at) < JUST_STARTED_MS);
    let h = it.holder.as_ref().filter(|h| !elsewhere && just.is_some_and(|(sid, _)| *sid == h.sid) && it.state == "working")?;
    Some(format!("Refused: #{id} is in a new session already: {}, which Cue started for it just now; it stays there. To move it, route it to new with where it should be instead (on: a machine, in: a folder, or repo:).", h.name))
}

/// Whether a route to new of item `id` names another place than where its session runs now (#1259): another
/// repository than the one it works in, another machine, or a folder its session isn't in (`set`: the place the
/// route gives, from `route_on`). Only by the names Cue has: nothing on another machine is looked up here.
pub(crate) fn names_elsewhere(st: &Store, id: &str, set: Option<&OnMachine>, repo: Option<&crate::desk::InRepo>) -> bool {
    let Some(it) = st.desk.item(id) else { return false };
    if repo.is_some_and(|r| it.in_repo.as_ref() != Some(r)) {
        return true;
    }
    let Some(o) = set else { return false };
    let Some(s) = it.holder.as_ref().and_then(|h| st.sessions.get(h.to())) else { return it.on_machine.as_ref() != Some(o) };
    let folder = o.folder.trim_end_matches('/');
    let inside = |cwd: &str| cwd.trim_end_matches('/') == folder || cwd.starts_with(&format!("{folder}/"));
    s.origin.machine != o.machine || (!folder.is_empty() && !inside(&s.origin.cwd))
}

/// The lead routed item `id` to a new session while another session (or a teammate) holds it, at work or queued
/// (#364): it moves off that holder, which is told to stop when at work on it, and nobody holds it till the new session
/// starts (start_fresh). The holder is kept (`moved_from`) so the new session is sent its hand-off note. An item the
/// lead itself holds, with the user to check, finishing or done is left to start_fresh and unfinish; so is the route it
/// was given said again (the same why: a later turn repeating itself, which starts nothing).
fn move_off(st: &mut Store, by: &By, id: &str, why: &str, now: u64, fx: &mut Effects) {
    let Some(it) = st.desk.item_mut(id) else { return };
    let Some(b) = it.holder.clone().filter(|b| !(b.sid == by.sid && b.lead_sid.is_empty())) else { return };
    if !matches!(it.state.as_str(), "new" | "queued" | "working") || why.trim().eq_ignore_ascii_case(it.after_why.trim()) {
        return;
    }
    if it.state == "working" {
        let to = Holder { kind: "session".into(), sid: String::new(), name: "a new session".into(), ..Default::default() };
        tell_moved(&b, moved_words(&b, it, &to), fx);
    }
    it.moved_on("moved", "", why, now);
    it.moved_from = Some(b);
    (it.holder, it.state, it.after) = (None, "new".into(), None);
    it.crew.clear();
    it.updated = secs(now);
    fx.items.push(id.to_string());
}

/// `it` held by `h` from now, at work (or queued after `waits`), as the lead routed it.
pub(crate) fn held_by(it: &mut DeskItem, h: &Holder, refused: String, waits: Option<String>, why: &str, now: u64) {
    it.updated = secs(now);
    it.route_failed.clear();
    it.start_failed.clear();
    it.reopen_refused.clear();
    it.after_refused = refused;
    if it.holder.as_ref().is_some_and(|old| old.to() != h.to()) {
        it.moved_on("moved", &h.name, why, now);
    }
    it.holder = Some(h.clone());
    // To this session by name (#1240): it stays with it.
    it.named = true;
    it.chained = false;
    (it.moved_from, it.next_for, it.queued_at) = (None, None, 0);
    it.reopen_note.clear();
    it.back_message.clear();
    it.crew.clear();
    // Routed or given (again): no longer paused (#365).
    it.paused = None;
    // Routed while its holder answered your question on it (#627): it's moved on, so that answer's end no longer puts
    // it back where it was.
    it.asked = None;
    it.after_why = why.to_string();
    it.done_at = None;
    it.state = if waits.is_some() { "queued" } else { "working" }.into();
    // Queued after another item, it no longer waits for a copy (#512): it asks for one again once that item is done.
    if waits.is_some() {
        it.tree_wait = false;
        it.tree_wait_repo.clear();
    }
    it.after = waits;
}

/// What a route did, as its decision says it: queued, reopened, sent again or routed.
fn routed_text(id: &str, name: &str, waits: Option<&str>, reopened: bool, again: bool) -> String {
    match waits {
        Some(a) => format!("Queued #{id} after #{a} for {name}"),
        None if reopened => format!("Reopened #{id} for {name}"),
        None if again => format!("Sent #{id} to {name} again"),
        None => format!("Routed #{id} to {name}"),
    }
}

/// The lead routed `it` to `to`, a name no session of the project goes by: it stays as it is, and the lead is told.
fn no_such_session(st: &mut Store, project: &str, id: &str, to: &str, now: u64, fx: &mut Effects) {
    let Some(it) = st.desk.item_mut(id) else { return };
    it.updated = secs(now);
    it.route_failed = to.to_string();
    fx.items.push(it.id.clone());
    // A row of its Desk's change feed, saved with the item.
    let words = format!("Your route of #{id} ({}) to \"{to}\" found no session by that name. ROUTE it to a session by name, or to new.", it.title);
    crate::desk::hub::lead::feed::raise(st, project, id, crate::desk::feed::ChangeKind::RouteFailed, words, &format!("route:{to}"), now);
}

/// No session fits ("new"), or the lead naming itself, which only hands work out: a new session of the project takes
/// item `id` (desk_start_new). Only one nobody else holds, so the same line said again doesn't start another.
/// What the lead is told (`route`).
#[allow(clippy::too_many_arguments)]
fn start_fresh(st: &mut Store, project: &str, by: &By, id: &str, after: Option<String>, why: &str, now: u64, fx: &mut Effects) -> Option<String> {
    let free = |i: &DeskItem| i.project == project && matches!(i.state.as_str(), "new" | "queued" | "working") && i.holder.as_ref().is_none_or(|h| h.sid == by.sid);
    let refused = after.as_deref().and_then(|a| after_refused(st, a, id)).unwrap_or_default();
    let it = st.desk.item_mut(id)?;
    if !free(it) {
        return Some(match (&it.holder, it.state.as_str()) {
            (Some(h), "to_check") => format!("Refused: #{id} is with the user to check. You can send it back to {0} with what's left (ROUTE: #{id} -> {0} | why: …), send it to a new session when the user asks for one in the message you're answering, or ask the user (ASK: #{id} | …).", h.name),
            (Some(h), _) => format!("Refused: #{id} is held by {0}, and -> new only starts a session for an item nobody holds. You can route it to another session by name, or send it back to {0} with a why.", h.name),
            (None, state) => format!("Refused: #{id} is {}. You can ask the user (ASK: #{id} | …).", state.replace('_', " ")),
        });
    }
    let was_next = it.next_for.take().is_some();
    if let Some(after) = after.filter(|_| refused.is_empty()) {
        if it.state == "queued" && it.after.as_ref() == Some(&after) && it.holder.is_none() && !was_next {
            return Some(format!("Taken: #{id} to a new session, after #{after}."));
        }
        it.holder = None;
        it.crew.clear();
        it.state = "queued".into();
        it.after = Some(after.clone());
        (it.tree_wait, it.no_copy_wait) = (false, false);
        it.tree_wait_repo.clear();
        it.after_why = why.to_string();
        it.route_failed.clear();
        it.start_failed.clear();
        it.after_refused.clear();
        it.updated = secs(now);
        fx.items.push(id.into());
        decide(st, project, Some(id.into()), by.name, by.sid, &format!("Queued #{id} after #{after} for a new session"), why, now, fx);
        Some(format!("Taken: #{id} to a new session, after #{after}."))
    } else {
        it.after = None;
        it.after_refused = refused;
        fx.items.push(id.into());
        fx.starts.push(NewStart { project: project.into(), id: id.into(), why: why.into(), by: by.name.into(), by_sid: by.sid.into() });
        Some(format!("Taken: #{id} to a new session (Cue is starting it)."))
    }
}

/// Why item `it`, with you to check, isn't reopened by a route to its holder `before` (`to_it`: to that holder, now):
/// only its holder takes it back (sending it elsewhere, or after another, is yours), and only for a new reason (the
/// route it was given, said again by a later turn, isn't a reopen). None: it's reopened.
fn reopen_refusal(it: &DeskItem, before: Option<&Holder>, to_it: bool, why: &str) -> Option<String> {
    let held = before.map(|b| b.name.clone()).unwrap_or_default();
    let id = &it.id;
    if !to_it {
        Some(format!("it's with the user to check; Cue reopens it only for {held}, now (ROUTE: #{id} -> {held} | why: what's left)"))
    } else if why.trim().eq_ignore_ascii_case(it.after_why.trim()) {
        Some(format!("that ROUTE is the one {held} was given before; to send it back, give a new why (what's left to do)"))
    } else {
        None
    }
}

/// What holder `b`, at work on `it`, is told when it moves to `to`: (its session, the words).
fn moved_words(b: &Holder, it: &DeskItem, to: &Holder) -> (String, String) {
    let crew = if b.kind == "crew" { format!("For your teammate {}: ", b.name) } else { String::new() };
    (b.to().to_string(), format!("{crew}Desk item #{} ({}) has moved to {}: stop work on it.{}", it.id, it.title, to.name, stopped_words(b)))
}

/// What a holder whose turn Cue stopped for a move is told after "stop work on it" (#1241); nothing for a teammate.
pub(crate) fn stopped_words(b: &Holder) -> &'static str {
    if b.kind == "crew" { "" } else { " Cue stopped your turn for this: leave its files as they are and don't go on with it." }
}

/// Holder `b`, at work on an item that moved off it, is sent `words` (to, text) saying so (#1241): now, its turn
/// stopped first, so it never works on alongside the session that has it now. A teammate's lead isn't stopped (that
/// would stop its other teammates too); it hears when its turn ends, as before.
pub(crate) fn tell_moved(b: &Holder, words: (String, String), fx: &mut Effects) {
    if b.kind != "crew" && !fx.now.iter().any(|s| s == b.to()) {
        fx.now.push(b.to().to_string());
    }
    fx.sends.push(crate::desk::hub::core::desk::kinded(words, crate::sessions::Kind::Route));
}

/// You gave item `id` to live session `sid` (of its project): it holds it now, at work on it, and is sent it.
/// Noted as your decision (nothing to undo: give it to another).
pub(crate) fn give(st: &mut Store, id: &str, sid: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    // Given by hand: you override one item per session (#576), so a busy session takes it as another item.
    give_by(st, id, sid, ("You", "", ""), now, fx)
}

/// `give`, as `by` (name, session, why) decided: the lead, for a session started for it.
pub(crate) fn give_by(st: &mut Store, id: &str, sid: &str, by: (&str, &str, &str), now: u64, fx: &mut Effects) -> Result<(), String> {
    give_to(st, id, sid, by, false, now, fx)
}

/// `give_by` to `sid`, a session Cue just started for the item in the Desk's own folder (desk_start_new): it's the
/// Desk's whatever project its folder's repository is named for (a folder you put in the project, say).
/// `handoff`: the hand-off of the holder it moved off (#364, `handoff_words`), sent with it ("" for none).
pub(crate) fn give_started(st: &mut Store, id: &str, sid: &str, by: (&str, &str, &str), handoff: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    give_to(st, id, sid, by, true, now, fx)?;
    if let Some(sent) = fx.sends.iter_mut().rev().find(|(to, _, _)| to == sid).filter(|_| !handoff.trim().is_empty()) {
        sent.1.push_str("\n\n");
        sent.1.push_str(handoff.trim());
    }
    Ok(())
}

/// What a new session is told of the holder item `it` moved off when the lead routed it to new (#364): its hand-off
/// note (`note`: its path as its log names it, "" when Cue saw none written), else its last reply (`last`).
pub(crate) fn handoff_words(it: &DeskItem, note: &str, last: &str) -> String {
    let Some(b) = it.moved_from.as_ref() else { return String::new() };
    let who = if b.kind == "crew" { format!("teammate {}", b.name) } else { b.name.clone() };
    // Reopened to a fresh session (#577): what was done and your words, said at the reopen.
    let mut out = if it.reopen_note.is_empty() { format!("Hand-off: #{} was with {who} before you, and the Desk lead moved it to you.", it.id) } else { it.reopen_note.clone() };
    if !note.trim().is_empty() {
        out.push_str(&format!(" Read its hand-off note at {} first. Check it against git status and the files it names, then carry on from its next step.", note.trim()));
    } else {
        // Its session closed: its last reply on the item, as Cue kept it.
        let kept = it.said.iter().rev().find(|s| s.sid.is_empty() || s.sid == b.sid).map(|s| s.text.as_str()).unwrap_or_default();
        let last = if last.trim().is_empty() { kept } else { last };
        let last: String = last.trim().chars().take(1500).collect();
        if !last.is_empty() {
            out.push_str(&format!(" It left no hand-off note Cue saw; its last reply:\n\n{}", last.lines().map(|l| format!("> {l}")).collect::<Vec<_>>().join("\n")));
        }
        out.push_str("\nCheck git status and the files it names before you carry on.");
    }
    out
}

fn give_to(st: &mut Store, id: &str, sid: &str, by: (&str, &str, &str), started: bool, now: u64, fx: &mut Effects) -> Result<(), String> {
    let h = holder_of(st, sid).ok_or("that session isn't open")?;
    let project = st.sessions.get(sid).map(|s| s.project.clone()).unwrap_or_default();
    let scope = st.desk.item(id).ok_or("no such item")?.project.clone();
    let workspace = st.desk.project_of(&scope).to_string();
    let rule = rule_for(st, &scope, id);
    if st.desk.lead_of(sid).is_some_and(|id| id != scope) {
        return Err("that session runs another Desk".into());
    }
    let it = st.desk.item_mut(id).ok_or("no such item")?;
    if workspace != project && !started {
        return Err(format!("{} isn't a session of {}", h.name, workspace));
    }
    if it.state == "done" {
        return Err("it's done".into());
    }
    // Parked (#385): only you start it (your Give, or Start); never the lead or a session Cue started.
    if it.state == "held" && by.0 != "You" {
        return Err("it's parked".into());
    }
    (it.held, it.asks) = (None, None);
    if let Some(b) = it.holder.clone().filter(|b| it.state == "working" && !(b.sid == h.sid && b.lead_sid.is_empty())) {
        tell_moved(&b, moved_words(&b, it, &h), fx);
    }
    if it.holder.as_ref().is_some_and(|old| old.to() != h.to()) {
        it.moved_on("moved", &h.name, by.2, now);
    }
    it.holder = Some(h.clone());
    // Your Give names its session (#1240); a session Cue started for it doesn't.
    it.named = !started;
    (it.moved_from, it.next_for, it.queued_at) = (None, None, 0);
    it.reopen_note.clear();
    it.back_message.clear();
    it.crew.clear();
    // Routed or given (again): no longer paused (#365).
    it.paused = None;
    it.state = "working".into();
    it.after = None;
    it.after_why.clear();
    it.route_failed.clear();
    it.start_failed.clear();
    // A new session started for the lead's route keeps why Cue couldn't queue it: the lead hasn't heard yet.
    if !started {
        it.after_refused.clear();
    }
    it.done_at = None;
    it.updated = secs(now);
    it.after_why = by.2.to_string();
    fx.sends.push(crate::desk::hub::core::desk::kinded((sid.to_string(), crate::desk::handed_words(it, by.2, &rule)), crate::sessions::Kind::Brief));
    fx.items.push(id.to_string());
    let text = if by.1.is_empty() { format!("Gave #{id} to {}", h.name) } else { format!("Started {} for #{id}", h.name) };
    // Given an item, by you or as a new session for it: on the Desk from now.
    join(st, &scope, sid, fx);
    decide(st, &scope, Some(id.to_string()), by.0, by.1, &text, by.2, now, fx);
    if let Some(d) = st.desk.decisions.last_mut() {
        d.undo = "none".into();
    }
    Ok(())
}

/// The holder item `it` moved off (#364, `moved_from`), as its hand-off is looked up: its session (None for a teammate,
/// which writes no note of its own), when its stint on the item began (ms, 0: not known), and its last reply.
pub(crate) fn moved_from_of(st: &Store, it: &DeskItem) -> Option<(Option<String>, u64, String)> {
    let b = it.moved_from.as_ref()?;
    let from = it.held_from.as_ref().filter(|(by, _)| *by == b.sid).map(|(_, at)| *at)
        .or_else(|| it.held_before.iter().rev().find(|(by, _, _)| *by == b.sid).map(|(_, at, _)| *at))
        .unwrap_or(0);
    let last = st.sessions.get(b.to()).filter(|_| b.kind != "crew").and_then(|s| s.thread.iter().rev().find(|e| e.role == "agent")).map(|e| e.text.clone()).unwrap_or_default();
    Some(((b.kind != "crew").then(|| b.sid.clone()), from, last))
}
