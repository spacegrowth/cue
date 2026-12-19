//! Pause and Park on a Desk item in any state (#365, #385, #1727), by you from its ⋯ menu or by its lead (PAUSE:,
//! RESUME:, PARK:, UNPARK:). Each keeps the item's copy, branch, holder and notes, and its Resume / Start / Unpark
//! puts it back where it was; items waiting on it (`after`) keep waiting.
//!
//! Pause, by state: at work, its holder stops at a clean point and keeps it; finishing, its landing stops at its next
//! safe point (desk/hub/away/pause.rs `landing_held`: before its commit, landing or install, never half way through);
//! to check, it's only marked; not started yet (new, queued, waiting for a copy), it goes off the queue (held, with
//! where it was in `parked_from`) so nothing starts it. Park takes any of those off the queue onto the parked shelf
//! (only you bring it back); one finishing mid-landing is parked as that landing reaches its next safe point.

use crate::desk::hub::core::desk::{at_work, kinded, rule_of, secs, Effects};
use crate::desk::hub::prelude::*;
use crate::desk::model::ParkedFrom;
use crate::desk::{DeskItem, Holder};
use crate::sessions::Kind;

/// What an item parked while its landing was under way is paused with, till it reaches a safe point and is parked.
pub(crate) const PARKING_WHY: &str = "parking at a safe point";

/// Whether finishing item `it` can leave its landing now (#1727): stopped on a question, or not begun on a step (its
/// commit not made, in the landing line, committed and waiting for main, or waiting for an install) with no run of
/// its landing holding it (its own, or the landing line's).
pub(crate) fn at_safe_point(st: &Store, it: &DeskItem) -> bool {
    let claims = &st.desk.run.finish_claims;
    let Some(f) = it.finish.as_ref() else { return true };
    let idle = f.question.is_empty() && matches!(f.step.as_str(), "commit" | "line" | "landing" | "queued");
    (idle || !f.question.is_empty()) && !claims.contains(&it.id) && !(claims.contains("landing") && it.tree.is_some())
}

/// The words to the holder of item `id` as it's parked (`park`) or paused while at work (`yours`: from the Desk).
pub(crate) fn stop_words(id: &str, h: &Holder, why: &str, yours: bool, park: bool) -> String {
    let why = if yours || why.trim().is_empty() { String::new() } else { format!(" ({})", why.trim().trim_end_matches('.')) };
    let by = if yours { "from the Desk" } else { "by the Desk lead" };
    let who = if h.kind == "crew" { format!("For your teammate {}: ", h.name) } else { String::new() };
    let (what, keep) = if park { ("parked", "Keep its copy and your notes: Cue tells you if it comes back.") } else { ("paused", "Keep it: Cue tells you when to resume.") };
    format!(
        "{who}Desk item #{id} is {what} {by}{why}. Stop at the next clean point: finish or undo the edit you're in so the files make sense, don't start anything new on it, write in a few lines where you are and what's next, and end your turn. {keep}"
    )
}

/// Tell item `id`'s holder `h` to stop (`park`: it's parked, else paused): at once when it's at work (a direct holder
/// reads it now; a teammate's lead as its turn ends). One not at work isn't sent anything: a message would wake it.
fn tell_stop(st: &Store, id: &str, h: &Holder, why: &str, yours: bool, park: bool, fx: &mut Effects) {
    // Parked while it asks you (#1782): its question or prompt stays open, for when Start brings it back; stopping its
    // turn would answer it.
    if !at_work(st, h) || (park && asks_you(st, id, h)) {
        return;
    }
    if h.kind != "crew" {
        fx.now.push(h.to().to_string());
    }
    fx.sends.push(kinded((h.to().to_string(), stop_words(id, h, why, yours, park)), Kind::Route));
}

/// Item `id`'s holder `h` waits on you (#1782): a question its turn ended on, or an open ask of its own (a prompt).
fn asks_you(st: &Store, id: &str, h: &Holder) -> bool {
    st.desk.item(id).is_some_and(|i| i.asks.is_some()) || crate::desk::hub::core::desk::ask_of(st, h).is_some()
}

/// Item `id` off the queue as it is (#1727): where it was kept in `parked_from`, held, nobody holding it now, so
/// nothing starts it or counts it at work. A session it was queued for (not started) is told it's off its list.
fn shelve(st: &mut Store, id: &str, what: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    let it = st.desk.item_mut(id).ok_or("gone")?;
    if let Some(h) = it.holder.clone().filter(|_| matches!(it.state.as_str(), "new" | "queued")) {
        let who = if h.kind == "crew" { format!("For your teammate {}: ", h.name) } else { String::new() };
        let back = if what == "parked" { "Cue tells you if it comes back" } else { "Cue tells you when it's resumed" };
        fx.sends.push(kinded((h.to().to_string(), format!("{who}Desk item #{id} ({}) is {what}: it's off your list. Don't start it; {back}.", it.title)), Kind::Route));
    }
    it.remember_holder();
    let paused = it.paused.take().filter(|p| p.1 != PARKING_WHY);
    let from = ParkedFrom {
        state: std::mem::take(&mut it.state),
        holder: it.holder.take(),
        after: it.after.take(),
        after_why: std::mem::take(&mut it.after_why),
        next_for: it.next_for.take(),
        tree_wait: std::mem::take(&mut it.tree_wait),
        no_copy_wait: std::mem::take(&mut it.no_copy_wait),
        tree_wait_repo: std::mem::take(&mut it.tree_wait_repo),
        crew: std::mem::take(&mut it.crew),
        paused,
    };
    // Paused before it started (or parked again): where it was first is where it goes back to.
    if it.parked_from.is_none() {
        it.parked_from = Some(from);
    }
    (it.state, it.moved_from, it.queued_at, it.park_due) = ("held".into(), None, 0, None);
    it.start_failed.clear();
    it.route_failed.clear();
    it.updated = secs(now);
    st.desk.run.nudged.remove(id);
    fx.items.push(id.to_string());
    Ok(())
}

/// PARK (#385, #391, #1727), by you or by the lead as you asked: item `id`, in any state but done, is parked: off the
/// queue, nobody holding it, and neither Cue nor the lead starts it till you press Start (`unhold`). One at work is
/// told to stop at a clean point; one mid-landing is parked once that landing reaches a safe point. Ok: its Step's words.
pub(crate) fn hold(st: &mut Store, by: &str, id: &str, why: &str, now: u64, fx: &mut Effects) -> Result<String, String> {
    let was = crate::desk::hub::stall::unstick::shown_state(st, id);
    let it = st.desk.item(id).ok_or_else(|| format!("#{id} not parked: there's no item #{id}"))?;
    match it.state.as_str() {
        "held" if it.held.is_some() => return Err(format!("#{id} not parked: it's parked already")),
        "done" => return Err(format!("#{id} not parked: it's done already ({was})")),
        _ if it.park_due.is_some() => return Err(format!("#{id} not parked: it's being parked already, at its landing's next safe point")),
        _ => {}
    }
    let held = Some((secs(now), by.to_string(), why.trim().to_string()));
    if it.state == "finishing" && !at_safe_point(st, it) {
        let it = st.desk.item_mut(id).ok_or("gone")?;
        it.park_due = held;
        if it.paused.is_none() {
            it.paused = Some((secs(now), PARKING_WHY.into()));
        }
        it.updated = secs(now);
        fx.items.push(id.to_string());
        return Ok(format!("Parking #{id}: its landing stops at its next safe point"));
    }
    if let Some(h) = it.holder.clone().filter(|_| it.state == "working") {
        tell_stop(st, id, &h, why, by == "You", true, fx);
    }
    shelve(st, id, "parked", now, fx)?;
    if let Some(it) = st.desk.item_mut(id) {
        it.held = held;
    }
    Ok(format!("Parked #{id}"))
}

/// Item `id`, parked while its landing was under way, parked now if that landing is at a safe point, or has left
/// finishing (to check, sent back to work); its mark let go if it's done or gone. True when it was parked now.
pub(crate) fn park_when_safe(st: &mut Store, id: &str, now: u64, fx: &mut Effects) -> bool {
    let Some(it) = st.desk.item(id).filter(|i| i.park_due.is_some()) else { return false };
    if matches!(it.state.as_str(), "done" | "held") {
        if let Some(i) = st.desk.item_mut(id) {
            i.park_due = None;
            fx.items.push(id.to_string());
        }
        return false;
    }
    if it.state == "finishing" && !at_safe_point(st, it) {
        return false;
    }
    let held = it.park_due.clone();
    if let Some(h) = it.holder.clone().filter(|_| it.state == "working") {
        tell_stop(st, id, &h, held.as_ref().map_or("", |p| p.2.as_str()), held.as_ref().is_some_and(|p| p.1 == "You"), true, fx);
    }
    if shelve(st, id, "parked", now, fx).is_err() {
        return false;
    }
    if let Some(i) = st.desk.item_mut(id) {
        i.held = held;
    }
    true
}

/// PAUSE (#365, #1727): item `id` stops where it is, in any state but done or parked, and keeps its place: at work,
/// its holder is told to stop at a clean point (`pause_words`); finishing, its landing holds at its next safe point;
/// to check, it's marked; not started, it's taken off the queue so nothing starts it. While paused, its holder isn't
/// asked "Done?" and the lead isn't told it stopped.
pub(crate) fn pause(st: &mut Store, id: &str, why: &str, yours: bool, now: u64, fx: &mut Effects) -> Result<(), String> {
    let it = st.desk.item(id).ok_or_else(|| format!("#{id} not paused: this Desk has no item #{id}"))?;
    if it.paused.is_some() && it.park_due.is_none() {
        return Err(format!("#{id} not paused: it's paused already. RESUME: #{id} | why: … starts it again"));
    }
    let (state, holder) = (it.state.clone(), it.holder.clone());
    match state.as_str() {
        "done" => return Err(format!("#{id} not paused: it's done already")),
        "held" => return Err(format!("#{id} not paused: it's parked: only the user's Start brings it back")),
        "new" | "queued" => shelve(st, id, "paused", now, fx)?,
        "working" => {
            if let Some(h) = holder {
                tell_stop(st, id, &h, why, yours, false, fx);
            }
        }
        _ => {}
    }
    let it = st.desk.item_mut(id).ok_or("gone")?;
    it.paused = Some((secs(now), why.trim().to_string()));
    // Paused as it was being parked: paused only, its park called off.
    it.park_due = None;
    it.updated = secs(now);
    st.desk.run.nudged.remove(id);
    fx.items.push(id.to_string());
    Ok(())
}

/// RESUME (#365, #1727): a paused item carries on from where it was: its holder at work told to pick up where it
/// stopped, a landing goes back into its line, one paused before it started goes back to waiting (`restore`).
pub(crate) fn resume(st: &mut Store, id: &str, why: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    let was = crate::desk::hub::stall::unstick::shown_state(st, id);
    let it = st.desk.item(id).ok_or_else(|| format!("#{id} not resumed: this Desk has no item #{id}"))?;
    if it.paused.is_none() || (it.state == "held" && it.held.is_some()) {
        return Err(format!("#{id} not resumed: it isn't paused (it's {was})"));
    }
    if it.state == "held" {
        return restore(st, id, now, fx);
    }
    let it = st.desk.item_mut(id).ok_or("gone")?;
    (it.paused, it.park_due, it.updated) = (None, None, secs(now));
    if let Some(h) = it.holder.clone().filter(|_| it.state == "working") {
        let why = if why.trim().is_empty() { String::new() } else { format!(" ({})", why.trim().trim_end_matches('.')) };
        let who = if h.kind == "crew" { format!("For your teammate {}: ", h.name) } else { String::new() };
        fx.sends.push(kinded((h.to().to_string(), format!("{who}Desk item #{id} is resumed{why}: carry on from where you stopped. Say DONE: #{id} on a line of its own when it's done.\n{}", crate::desk::check_words(id))), Kind::Route));
    }
    // A landing held at a safe point: the line runs now.
    fx.land |= it.state == "finishing";
    fx.items.push(id.to_string());
    Ok(())
}

/// Where held item `it` goes back to as it's unparked (#1727), for its step and the lead: "new again, to route",
/// "back to work", "back in the queue", "back in the landing line", "back with you to check".
pub(crate) fn back_words(it: &DeskItem) -> &'static str {
    match it.parked_from.as_ref().map(|f| f.state.as_str()) {
        Some("working") => "it's back at work with its session",
        Some("queued") => "it's back in the queue where it was",
        Some("finishing") => "it's back in the landing line where it stopped",
        Some("to_check") => "it's back with you to check",
        _ => "it's new again, to route",
    }
}

/// Start on a parked item (#385, yours only), or the lead's UNPARK on your word: back where it was as it was parked
/// (#1727), or new again, for its lead to route, when an older Cue parked it with nothing kept.
pub(crate) fn unhold(st: &mut Store, id: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    if st.desk.item(id).is_none_or(|i| i.state != "held") {
        return Err("it isn't parked".into());
    }
    restore(st, id, now, fx)
}

/// Item `id`, held (parked, or paused before it started), back where `parked_from` says it was: its holder, what it
/// waited on, its landing; paused again if it was. New when nothing was kept.
fn restore(st: &mut Store, id: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    let has_lead = st.desk.item(id).is_some_and(|i| st.desk.lead_sid(&i.project).is_some());
    let rule = st.desk.item(id).map(|i| rule_of(st, &i.project)).unwrap_or_default();
    let ahead_gone = st.desk.item(id).and_then(|i| i.parked_from.as_ref()).and_then(|f| f.after.clone()).is_some_and(|a| crate::desk::hub::turn::route::let_go(st, &a));
    let lead = st.desk.item(id).and_then(|i| st.desk.lead.get(&i.project).cloned());
    let project = st.desk.item(id).map(|i| i.project.clone()).unwrap_or_default();
    let room = crate::desk::hub::turn::slots::free(st, &project, id);
    // Parked while it asked you (#1782): back waiting on you with that question, its session not told to carry on.
    let asking = st.desk.item(id).and_then(|i| i.parked_from.as_ref()).and_then(|f| f.holder.as_ref()).is_some_and(|h| asks_you(st, id, h));
    let it = st.desk.item_mut(id).ok_or("no such item")?;
    let from = it.parked_from.take().unwrap_or_else(|| ParkedFrom { state: "new".into(), ..Default::default() });
    (it.held, it.paused, it.park_due, it.updated) = (None, from.paused.clone(), None, secs(now));
    (it.holder, it.after, it.after_why, it.next_for) = (from.holder.clone(), from.after.clone(), from.after_why.clone(), from.next_for.clone());
    (it.tree_wait, it.no_copy_wait, it.tree_wait_repo, it.crew) = (from.tree_wait, from.no_copy_wait, from.tree_wait_repo.clone(), from.crew.clone());
    it.state = from.state.clone();
    fx.items.push(id.to_string());
    match from.state.as_str() {
        "new" if has_lead && it.holder.is_none() => fx.news.push((it.project.clone(), id.to_string())),
        "queued" => {
            it.queued_at = now;
            // What it waited on finished while it was off the queue: it starts now, as that finishing would have.
            // As `release` starts it: with no free slot where its session is, it waits there for one.
            if ahead_gone {
                it.after = None;
                if !crate::desk::hub::turn::slots::hold_released(it, room, now) {
                    crate::desk::hub::turn::route::start_released(it, &rule, lead.as_ref(), now, fx);
                }
            } else if let Some(h) = it.holder.clone() {
                let who = if h.kind == "crew" { format!("For your teammate {}: ", h.name) } else { String::new() };
                fx.sends.push(kinded((h.to().to_string(), format!("{who}Desk item #{id} ({}) is back on your list: Cue hands it to you when it's due.", it.title)), Kind::Route));
            }
        }
        "working" if it.paused.is_none() && !asking => {
            if let Some(h) = it.holder.clone() {
                let who = if h.kind == "crew" { format!("For your teammate {}: ", h.name) } else { String::new() };
                fx.sends.push(kinded((h.to().to_string(), format!("{who}Desk item #{id} ({}) is back: carry on from where you stopped. Say DONE: #{id} on a line of its own when it's done.\n{}", it.title, crate::desk::check_words(id))), Kind::Route));
            }
        }
        // Its landing goes back into the line where it stopped.
        "finishing" => fx.land = true,
        _ => {}
    }
    Ok(())
}

impl Hub {
    /// Items parked mid-landing (#1727): each parked once its landing is at a safe point, a step on it saying so.
    /// From the finishing tick (desk/hub/landing/finish.rs).
    pub(crate) fn desk_park_due_tick(&self) {
        if !self.read(|st| st.desk.items.iter().any(|i| i.park_due.is_some())) {
            return;
        }
        let now = now_ms();
        let fx = self.write(|st| {
            let mut fx = Effects::default();
            let due: Vec<(String, String, String, String)> = st.desk.items.iter().filter_map(|i| i.park_due.as_ref().map(|p| (i.id.clone(), i.project.clone(), p.1.clone(), p.2.clone()))).collect();
            for (id, project, by, why) in due {
                if park_when_safe(st, &id, now, &mut fx) {
                    crate::desk::hub::core::desk::decide(st, &project, Some(id.clone()), &by, "", &format!("Parked #{id}: its landing stopped at a safe point"), &why, now, &mut fx);
                    if let Some(d) = st.desk.decisions.last_mut() {
                        (d.undo, d.act) = ("none".into(), "hold".into());
                    }
                }
            }
            fx
        });
        if !fx.items.is_empty() {
            self.desk_done(fx);
        }
    }
}
