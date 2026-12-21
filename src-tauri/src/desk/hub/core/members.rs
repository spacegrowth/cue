//! A Desk's own list of sessions: the ones its lead routes to without asking you (and new). You add and remove them
//! (a session's ⋯ menu, Add to Desk on the left); a session given an item joins, as does a lead. A ROUTE to another
//! session of the project puts it on the Desk at once (#1747), listed in the Decisions with Undo, except while Away
//! keeps that for you (#1851: refused); a card that asked you first, from before, still works: yes puts it on the Desk
//! and makes the route.

use crate::desk::hub::core::desk::{route, shown_name, By, Effects};
use crate::desk::hub::prelude::*;
use crate::desk::Holder;

/// A lead routed item `item` to session `sid` (`name`), which isn't on the Desk, on a card that asked you first, as
/// builds before #1747 opened one: a yes puts it on the Desk and makes the route (`desk_answered`). Cue opens no new
/// ones, but such a card keeps what to route and outlives a restart, so its answer still works.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct UseAsk {
    pub(crate) lead: String,
    pub(crate) project: String,
    pub(crate) sid: String,
    pub(crate) name: String,
    pub(crate) item: String,
    pub(crate) to: String,
    #[serde(default)]
    pub(crate) after: Option<String>,
    #[serde(default)]
    pub(crate) why: String,
}

/// Whether `project`'s lead may route to holder `h` without asking you: a session on the Desk, the lead itself (or
/// its crew), or the one holding item `id` now.
pub(crate) fn may_route(st: &Store, project: &str, h: &Holder, id: &str) -> bool {
    let to = h.to();
    st.desk.on_desk(project, to) || st.desk.lead_sid(project) == Some(to) || st.desk.item(id).and_then(|i| i.holder.as_ref()).is_some_and(|b| b.to() == to)
}

/// Session `sid` on `project`'s Desk from now (saved once the change is done).
pub(crate) fn join(st: &mut Store, project: &str, sid: &str, fx: &mut Effects) {
    if st.desk.join(project, sid) {
        fx.joined.push((project.to_string(), sid.to_string()));
    }
}

/// The lead routed item `id` to holder `h`, a session not on `project`'s Desk (#1747): it joins the Desk now, without
/// asking you, and the Desk's Decisions list it with Undo (`desk_undo_member`), which takes it back off.
#[allow(clippy::too_many_arguments)]
pub(crate) fn added_to_desk(st: &mut Store, project: &str, by: &By, id: &str, h: &Holder, why: &str, now: u64, fx: &mut Effects) {
    let sid = h.to().to_string();
    let name = st.sessions.get(&sid).map(shown_name).unwrap_or_else(|| h.name.clone());
    join(st, project, &sid, fx);
    crate::desk::hub::turn::route::decide(st, project, Some(id.to_string()), by.name, by.sid, &format!("Added {name} to the Desk for #{id}"), why, now, fx);
    if let Some(d) = st.desk.decisions.last_mut() {
        (d.call, d.act, d.change) = (true, MEMBER_ACT.into(), sid);
    }
}

/// The lead's route of item `id` to holder `h`, a session not on `project`'s Desk, refused while Away is in force with
/// its "Pulling in a session that isn't on the Desk" rule off (#1851): that stays the owner's. None when it may go on.
pub(crate) fn away_refuses(st: &Store, project: &str, by: &By, id: &str, h: &Holder) -> Option<String> {
    let lead = st.desk.lead_sid(project) == Some(by.sid);
    (lead && !may_route(st, project, h, id) && crate::desk::hub::away::away::away_keeps(st, project, "outside")).then(|| {
        format!("Refused: #{id} can't go to {}: it isn't on the Desk, and while the owner is away pulling in a session stays theirs (Away rules). You can route it to a session on the Desk or to new, or leave it until they're back.", h.name)
    })
}

/// A decision's `act` when it's a session the lead added to the Desk (#1747); its `change` is that session.
const MEMBER_ACT: &str = "member";

/// Session IDs with retained assignments on this Desk, including completed and reassigned items.
pub(crate) fn work_history(st: &Store, project: &str) -> std::collections::BTreeSet<String> {
    st.desk.items.iter().filter(|i| i.project == project).flat_map(|i| {
        i.former_holders.iter().map(String::as_str).chain(i.holder.as_ref().map(Holder::to))
    }).filter(|sid| !sid.is_empty()).map(str::to_string).collect()
}

impl Hub {
    /// Session `sid` on `project`'s Desk (`on`) or off it, as you said (a session's menu, or Add to Desk). One added must
    /// be a live session of the project; one that has ended can still be taken off.
    pub(crate) fn desk_set_member(&self, project: &str, sid: &str, on: bool) -> Result<(), String> {
        let of = self.read(|st| st.sessions.get(sid).map(|s| s.project.clone()));
        match of {
            // One that has ended can still be taken off.
            None if !on => {}
            None => return Err("no such session".into()),
            Some(p) if p != self.read(|st| st.desk.project_of(project).to_string()) => return Err(format!("that session isn't of {project}")),
            Some(_) => {}
        }
        let removed_lead = self.desk_saving(|| -> Result<bool, String> {
            let (changed, removed_lead) = self.write(|st| {
                if project.starts_with("desk-") && !st.desk.spaces.contains_key(project) { return Err("no such Desk".to_string()); }
                if !on && work_history(st, project).contains(sid) {
                    return Err("This session has work history on this Desk.".into());
                }
                let removed_lead = !on && st.desk.lead_sid(project) == Some(sid);
                if removed_lead {
                    if st.desk.run.starting.contains_key(project) {
                        return Err("the Dispatcher is changing. Try again when it is ready.".into());
                    }
                    st.desk.lead.remove(project);
                }
                // You took it off: no longer the Desk's at all, so the Board shows it again (#921).
                let forgot = !on && st.desk.worked.get_mut(project).is_some_and(|w| w.remove(sid));
                let changed = if on { st.desk.join(project, sid) } else { st.desk.leave(project, sid) || forgot };
                Ok((changed, removed_lead))
            })?;
            if removed_lead {
                crate::db::desk_drop_lead(project);
            }
            match (changed, on) {
                (false, _) => {}
                (true, true) => crate::db::desk_put_member(project, sid, now_ms()),
                (true, false) => crate::db::desk_drop_member(project, sid),
            }
            Ok(removed_lead)
        })?;
        if removed_lead && self.session_origin(sid).is_some() {
            let words = format!("You no longer run {}'s Desk. Keep on with the items you hold.", self.desk_name(project));
            if let Err(e) = self.tell(sid, &words, crate::sessions::Kind::Desk) {
                eprintln!("cue: desk: {project}'s last lead wasn't told it was removed: {e}");
            }
        }
        self.changed();
        Ok(())
    }

    /// You answered route `u`'s card (`allowed`: not dismissed): yes ("Yes, add it to the Desk") puts the session on
    /// the Desk and makes the route; anything else leaves the item as it was. What the lead is told.
    pub(crate) fn desk_use_answered(&self, u: &UseAsk, allowed: bool, answer: &str) -> String {
        if allowed && answer.trim().to_lowercase().starts_with("yes") {
            return self.desk_use(u);
        }
        format!("Cue asked the user before routing #{} to {}, which isn't on the Desk. The answer: {answer}. #{} stays as it was.", u.item, u.name, u.item)
    }

    /// You said yes to the lead's route of an item to a session not on the Desk: it joins, and the route is made as the
    /// lead asked. What the lead is told: the route's own answer when it couldn't be made (#248: the item done since,
    /// its finish under way, …), so it never hears a route worked that didn't.
    fn desk_use(&self, u: &UseAsk) -> String {
        let now = now_ms();
        let (fx, said) = self.write(|st| {
            let mut fx = Effects::default();
            if !st.desk.item(&u.item).is_some_and(|i| i.project == u.project && i.state != "done") {
                return (fx, Some(format!("Refused: #{} is done or gone. You can add a new ITEM for what's left.", u.item)));
            }
            join(st, &u.project, &u.sid, &mut fx);
            let name = st.desk.lead.get(&u.project).filter(|l| l.sid == u.lead).map(|l| l.name.clone()).or_else(|| st.sessions.get(&u.lead).map(shown_name)).unwrap_or_default();
            let said = route(st, &u.project, &By { name: &name, sid: &u.lead }, &u.item, &u.to, u.after.clone(), &u.why, now, &mut fx);
            (fx, said)
        });
        self.desk_done(fx);
        match said.filter(|s| !s.starts_with("Taken:")) {
            Some(no) => format!("The user said yes, but Cue couldn't route #{} to {}. {no}", u.item, u.name),
            None => format!("The user said yes: {} is on the Desk now, and Cue routed #{} to it as you asked.", u.name, u.item),
        }
    }

    /// Undo on decision `id` when it's a session the lead added to the Desk (#1747): it's taken back off the Desk's list,
    /// and the lead told. An item it holds stays with it. None for any other decision.
    pub(crate) fn desk_undo_member(&self, id: &str) -> Option<Result<String, String>> {
        let (desk, sid, undo, lead, text) = self.read(|st| st.desk.decisions.iter().find(|d| d.id == id && d.act == MEMBER_ACT).map(|d| (d.project.clone(), d.change.clone(), d.undo.clone(), d.sid.clone(), d.text.clone())))?;
        if undo != "can" {
            return Some(Err("already undone".into()));
        }
        let left = self.write(|st| {
            st.desk.decisions.iter_mut().filter(|d| d.id == id).for_each(|d| d.undo = "asked".into());
            st.desk.leave(&desk, &sid)
        });
        if left {
            crate::db::desk_drop_member(&desk, &sid);
        }
        self.desk_done(Effects { decisions: vec![id.to_string()], ..Default::default() });
        self.changed();
        let words = format!("The user undid: {text}. It's off the Desk's list again: don't route to it unless they ask. An item it holds stays with it; route that elsewhere if it shouldn't.");
        if let Err(e) = self.tell(&lead, &words, crate::sessions::Kind::Saved) {
            eprintln!("cue: desk: the lead wasn't told a session was taken back off its Desk: {e}");
        }
        Some(Ok("Taken back off the Desk".into()))
    }
}

/// How long a finished item keeps its holder among the sessions with work, and how long a session on a Desk stays on it
/// idle with no item before Cue takes it off (#363): a day.
pub(crate) const WORK_FRESH_MS: u64 = 24 * 60 * 60_000;

/// Whether session `s` is doing something now: at work, asking you, or with a message waiting to go in.
fn busy(s: &crate::sessions::Session) -> bool {
    !matches!(s.state.as_str(), "" | "idle" | "waiting" | "stopped") || s.compacting_ms > 0 || s.queued.is_some() || s.held.is_some()
}

/// The sessions of Desk `project` that have work (#363), the ones its lists show: its lead, a session holding an item
/// not done or one whose item was done in the last day, and one on the Desk that's busy now. Every other session of
/// the project folds into one "older" line in those lists.
pub(crate) fn with_work(st: &Store, project: &str, now: u64) -> std::collections::BTreeSet<String> {
    let since = crate::desk::hub::core::desk::secs(now.saturating_sub(WORK_FRESH_MS));
    let mut out: std::collections::BTreeSet<String> = st.desk.items.iter()
        .filter(|i| i.project == project && (i.state != "done" || i.done_at.unwrap_or(i.updated) >= since))
        .filter_map(|i| i.holder.as_ref().map(|h| h.to().to_string()))
        .filter(|sid| !sid.is_empty())
        .collect();
    out.extend(st.desk.lead_sid(project).map(str::to_string));
    for sid in st.desk.members.get(project).into_iter().flatten() {
        if st.sessions.get(sid).is_some_and(busy) {
            out.insert(sid.clone());
        }
    }
    out
}

/// The sessions to take off their Desks now (#363): on one, not its lead, closed (stopped) a day, holding no item and
/// with none done in the last day. Taken off without asking you; a route to one again asks first, as for any session
/// not on the Desk. A live one idle a day stays (#485): the Desk's Older group offers to close it, and once closed it
/// comes off a day later.
pub(crate) fn idle_a_day(st: &Store, now: u64) -> Vec<(String, String)> {
    let mut out = vec![];
    for (project, sids) in &st.desk.members {
        let work = with_work(st, project, now);
        for sid in sids {
            let Some(s) = st.sessions.get(sid) else { continue };
            if !work.contains(sid) && s.state == "stopped" && now.saturating_sub(s.since_ms) >= WORK_FRESH_MS {
                out.push((project.clone(), sid.clone()));
            }
        }
    }
    out
}

impl Hub {
    /// Take off their Desks the sessions idle for a day with no item (`idle_a_day`), saved; part of the ~10 s tick.
    pub(crate) fn desk_retire_idle(&self) {
        let now = now_ms();
        let gone = self.write(|st| {
            let gone = idle_a_day(st, now);
            for (project, sid) in &gone {
                st.desk.leave(project, sid);
            }
            gone
        });
        if gone.is_empty() {
            return;
        }
        // Off the list its lead routes to, still the Desk's: the Board keeps it off (#921).
        for (project, sid) in &gone {
            crate::db::desk_retire_member(project, sid);
        }
        self.changed();
    }
}
