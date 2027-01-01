//! A new session started for a Desk item (desk/hub/lead/run.rs `desk_start_new`): whether it still goes, the place it
//! claims, waiting for room, and the item given to it or said as not started. Moved out of run.rs as it was.

use crate::desk::hub::prelude::*;

/// Whether new start `s` still goes: its item is on its Desk, not done, and waits on nothing.
pub(crate) fn start_ready(st: &Store, s: &crate::desk::hub::core::desk::NewStart) -> bool {
    st.desk.item(&s.id).is_some_and(|i| i.project == s.project && i.state != "done" && i.after.is_none())
}

/// Where new start `s` goes (`start_place`), claimed for it in the same step. A machine with its number of the Desk's
/// items at work already (#711, Desk settings): it waits for room there, with the Effects of that wait (Some), and
/// doesn't start now.
pub(super) fn claim_place(st: &mut Store, s: &crate::desk::hub::core::desk::NewStart) -> (Result<Option<crate::desk::copies::OnMachine>, String>, Option<crate::desk::hub::core::desk::Effects>) {
    let place = st.desk.item(&s.id).map(|i| crate::desk::hub::landing::remote_item::start_place(st, i)).unwrap_or(Ok(None));
    // Every slot taken where it would start (#798, that machine's at once): it waits for one. Your own Start now
    // asked first already (#712).
    let at = place.as_ref().ok().map(|p| p.as_ref().map(|o| o.machine.clone()).unwrap_or_default());
    // A machine taking no work now (#1398), or none of this Desk's new items (#1667: items at once 0), yours or the
    // lead's pick too: it waits for it, its row saying why.
    if at.as_deref().is_some_and(|m| crate::desk::hub::landing::health::off(st, m).is_some() || crate::desk::hub::landing::remote_item::takes_none(st, &s.project, m)) {
        let mut fx = crate::desk::hub::core::desk::Effects::default();
        st.desk.run.new_starts.remove(&s.id);
        if start_ready(st, s) {
            room_wait(st, s, now_ms(), &mut fx);
        }
        return (place, Some(fx));
    }
    if s.by != "You" && at.is_some_and(|m| !crate::desk::hub::turn::slots::free_on(st, &s.project, &m, &s.id)) {
        let mut fx = crate::desk::hub::core::desk::Effects::default();
        st.desk.run.new_starts.remove(&s.id);
        if start_ready(st, s) {
            room_wait(st, s, now_ms(), &mut fx);
            if let Some(it) = st.desk.item_mut(&s.id).filter(|i| i.room_wait) {
                it.slot_wait = true;
            }
        }
        return (place, Some(fx));
    }
    if let Ok(p) = &place {
        let m = p.as_ref().map(|o| o.machine.clone()).unwrap_or_default();
        let slot = st.desk.item(&s.id).is_some_and(|i| crate::desk::hub::landing::remote_item::takes_slot(i, &m));
        if slot && !crate::desk::hub::landing::remote_item::has_room(st, &s.project, &m) {
            let mut fx = crate::desk::hub::core::desk::Effects::default();
            st.desk.run.new_starts.remove(&s.id);
            if start_ready(st, s) {
                room_wait(st, s, now_ms(), &mut fx);
            }
            return (place, Some(fx));
        }
        st.desk.run.start_machine.insert(s.id.clone(), m);
    }
    (place, None)
}

/// New start `s`'s item given to its started session `sid` (on `model`, with the hand-off `note` and `last` words of
/// the holder it moved off), or said as not started. `gone`: it didn't start and its machine doesn't answer (why,
/// health.rs `gone_since`): it waits for the machine instead (#2118).
pub(super) fn new_start_given(st: &mut Store, s: &crate::desk::hub::core::desk::NewStart, sid: Result<String, String>, gone: Option<String>, model: &str, (note, last): (&str, &str), now: u64) -> crate::desk::hub::core::desk::Effects {
    let mut fx = crate::desk::hub::core::desk::Effects::default();
    // Held by its session from here (or not started): the claim goes in the same step, so the item never
    // reads as neither (#656).
    st.desk.run.new_starts.remove(&s.id);
    let machine = st.desk.run.start_machine.remove(&s.id).unwrap_or_default();
    if let Some(e) = gone {
        crate::desk::hub::landing::health::no_answer(st, &machine, &e, now);
        if start_ready(st, s) {
            room_wait(st, s, now, &mut fx);
        }
        return fx;
    }
    // A Pi item on a machine without Pi (#1700): only Pi items skip it, and this one starts elsewhere or waits.
    if let Err(e) = &sid {
        if crate::desk::hub::landing::no_pi::failed_start(st, s, &machine, e, now, &mut fx) {
            return fx;
        }
    }
    if sid.is_ok() {
        let agent = st.desk.item(&s.id).and_then(|i| crate::desk::hub::landing::no_pi::agent_of(st, i));
        crate::desk::hub::landing::no_pi::started(st, agent, &machine);
    }
    // Whether the machine took it (#1398): a failed start takes it off new work till it answers again. Its rows go
    // out with the feed's tick, as a failed start's own does.
    crate::desk::hub::landing::health::started(st, &machine, sid.as_ref().err().map(String::as_str), now);
    if !start_ready(st, s) { return fx; }
    // Kept off a place that can't do it (#1021): the lead hears why, unless its route said so.
    if crate::desk::hub::landing::fit::start_note(st, &s.id, now) {
        fx.items.push(s.id.clone());
    }
    let handoff = st.desk.item(&s.id).map(|it| crate::desk::hub::core::desk::handoff_words(it, note, last)).unwrap_or_default();
    if let (Ok(_), Some(it)) = (&sid, st.desk.item_mut(&s.id)) {
        it.model = if model.is_empty() { crate::desk::model_pick::DEFAULT.into() } else { model.to_string() };
    }
    // Its item's number on it for good (#1722), before it holds the item, so its holder keeps it too: beside its name,
    // and its old "<desk>-<n>" still reaches it, closed or open.
    if let Ok(sid) = &sid {
        st.sessions.set_item_no(sid, &s.id);
        st.sessions.cue_named(sid);
    }
    let given = sid.and_then(|sid| crate::desk::hub::core::desk::give_started(st, &s.id, &sid, (&s.by, &s.by_sid, &s.why), &handoff, now, &mut fx).map(|_| sid));
    match given {
        // Until its first turn ends, a route of the item to new finds it in this one (#656).
        Ok(sid) => _ = st.desk.run.started_for.insert(s.id.clone(), (sid, now)),
        Err(e) => start_failed(st, s, &e, now, &mut fx),
    }
    fx
}

/// New start `s` can't go anywhere now: each place it may start has its number of the Desk's items at work (#711), or
/// takes no work (#1398), or went away as it started (#2118).
/// The item waits queued with no holder and no machine, with the why it was started with, and starts by itself on
/// whichever place has room first (desk/hub/turn/queue.rs `machine_sweep`, #776).
pub(crate) fn room_wait(st: &mut Store, s: &crate::desk::hub::core::desk::NewStart, now: u64, fx: &mut crate::desk::hub::core::desk::Effects) {
    let Some(it) = st.desk.item_mut(&s.id) else { return };
    if it.holder.is_some() {
        return;
    }
    let again = it.room_wait && it.state == "queued";
    (it.state, it.room_wait, it.next_for, it.after) = ("queued".into(), true, None, None);
    it.machine_wait.clear();
    if !s.why.trim().is_empty() {
        it.after_why = s.why.clone();
    }
    it.start_failed.clear();
    if !again {
        it.queued_at = now;
        it.updated = crate::desk::hub::core::desk::secs(now);
    }
    fx.items.push(s.id.clone());
}

/// Cue couldn't start a session for item `s.id` (`e`, why): it shows "couldn't start" with a retry, and the Desk's
/// lead is told now, not with your next message (it may be a while).
pub(crate) fn start_failed(st: &mut Store, s: &crate::desk::hub::core::desk::NewStart, e: &str, now: u64, fx: &mut crate::desk::hub::core::desk::Effects) {
    let Some(it) = st.desk.item_mut(&s.id) else { return };
    it.start_failed = e.to_string();
    it.updated = crate::desk::hub::core::desk::secs(now);
    let words = format!("Cue couldn't start a new session for #{} ({}): {e}. It's still {}; ROUTE it to a session, or to new to try again.", it.id, it.title, it.state.replace('_', " "));
    let key = format!("start:{}", it.updated);
    fx.items.push(s.id.clone());
    // A row of its Desk's change feed, saved with the item.
    crate::desk::hub::lead::feed::raise(st, &s.project, &s.id, crate::desk::feed::ChangeKind::RouteFailed, words, &key, now);
}
