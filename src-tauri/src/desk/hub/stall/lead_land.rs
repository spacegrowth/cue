//! The Desk lead moving an item on to Landing itself (#1882): `LAND: #<id> | why: …` on an item still at work whose
//! session sits idle on it (stopped with no DONE, or saying it's finished in words), when its own copy holds committed
//! work and nothing uncommitted. It goes into the landing line as its holder's DONE would send it, where Cue's landing
//! check runs on it as on any other (a failure goes back to its session). Kept in the Desk's Decisions with Undo, which
//! puts it back at work with its session while it still waits in the line.
//!
//! Work on another machine (#2206): the last commit on its branch there, read as the lead says LAND, is the one fetched
//! and landed, as if its session's DONE had named it. Also for an item finishing that waits for its branch there, its
//! DONE having named an older commit. A commit in the lead's why is only words.

use crate::desk::hub::core::desk::{at_work, decide, By, Effects};
use crate::desk::hub::landing::git::git;
use crate::desk::hub::landing::remote_item::NO_BRANCH;
use crate::desk::hub::landing::tree_files::{rev, snapshot};
use crate::desk::hub::prelude::*;
use crate::desk::hub::stall::unstick::{on_main_of, shown_state, OnMain};
use crate::desk::{DeskItem, RemoteWork};

/// What a refused LAND starts with.
fn not(id: &str) -> String {
    format!("#{id} not moved to Landing")
}

/// The lead's LAND on item `id`, checked against what the store knows: at work, its session idle on it, with a copy
/// of its own here and no files its last turn left uncommitted. Its copy's commits are read off the store next
/// (`Hub::desk_lead_land`). Err: what the lead is told, with what it can do instead.
pub(crate) fn land(st: &Store, project: &str, by: &By, id: &str, why: &str) -> Result<OnMain, String> {
    let it = st.desk.item(id).ok_or_else(|| format!("{}: this Desk has no item #{id}", not(id)))?;
    if it.state != "working" && !waits_for_branch(it) {
        let was = shown_state(st, id);
        return Err(format!("{}: it's {was}. LAND is for an item at work whose session stopped on it with its work committed", not(id)));
    }
    if it.paused.is_some() {
        return Err(format!("{}: it's paused. RESUME: #{id} first, or let its session say DONE", not(id)));
    }
    let h = it.holder.as_ref().ok_or_else(|| format!("{}: nobody holds it. ROUTE it to a session", not(id)))?;
    if at_work(st, h) {
        return Err(format!("{}: {} is at work on it now. Wait for its turn to end; it may say DONE itself", not(id), h.name));
    }
    if it.tree.is_none() && it.remote.is_none() {
        return Err(format!("{}: it has no copy of its own, so Cue can't tell its work from other sessions' in that folder. ROUTE: #{id} -> {} | why: say DONE: #{id}", not(id), h.name));
    }
    if !it.loose.is_empty() {
        let files = crate::desk::hub::stall::stall::not_committed(&it.loose);
        return Err(format!("{}: {files}. ROUTE: #{id} -> {} | why: commit your work and say DONE: #{id}", not(id), h.name));
    }
    let o = on_main_of(st, project, by, id, "", why).ok_or_else(|| format!("{}: this Desk has no item #{id}", not(id)))?;
    Ok(OnMain { land: true, ..o })
}

/// Whether item `it`, finishing, waits for its branch on another machine: its DONE there named another commit, or Cue
/// gave up trying and stopped on that.
fn waits_for_branch(it: &DeskItem) -> bool {
    let waits = it.remote.as_ref().is_some_and(|r| r.wait.starts_with(NO_BRANCH));
    it.state == "finishing" && it.remote.is_some() && it.finish.as_ref().is_some_and(|f| (f.step == "commit" && waits) || (f.step == "remote" && !f.question.is_empty()))
}

/// The last commit on `r`'s branch on its machine, past the main line it started from. Err: why there's none to land.
fn last_there(r: &RemoteWork) -> Result<String, String> {
    let shown = crate::machines::display_name(&r.machine);
    let at = |range: &[&str]| git(&r.machine, &r.folder, &[], range).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let tip = format!("refs/heads/{}", r.branch);
    let head = at(&["rev-parse", "-q", "--verify", &tip]).ok_or_else(|| format!("Cue can't read its branch {} on {shown}", r.branch))?;
    let base = if r.base.is_empty() { format!("{}/{}", r.remote, r.onto) } else { r.base.clone() };
    if at(&["rev-list", "--count", &format!("{base}..{tip}")]).is_some_and(|n| n == "0") {
        return Err(format!("its branch {} on {shown} has no commits of its own yet", r.branch));
    }
    Ok(head)
}

/// Copy `path` (started from commit `base` of `repo`) has commits of its own and nothing uncommitted: Ok, else why not.
fn committed(path: &str, repo: &str, base: &str) -> Result<(), String> {
    let head = rev(path, "HEAD").ok_or("Cue can't read its copy")?;
    let work = snapshot(path);
    if work.is_none() || work != rev(path, "HEAD^{tree}") {
        return Err("its copy has changes that aren't committed".into());
    }
    if rev(repo, &format!("{base}^{{commit}}")).as_deref() == Some(head.as_str()) {
        return Err("its copy has no commits of its own yet".into());
    }
    Ok(())
}

/// Item `o.id` moved to finishing on the lead's LAND, if it still may (`land`): a step its holder is told of, and a
/// call on the Desk's Decisions with Undo (act "land"). `there`: the commit on another machine it lands ("": none).
fn moved(st: &mut Store, o: &OnMain, there: &str, now: u64) -> Result<Effects, String> {
    let by = By { name: &o.by, sid: &o.by_sid };
    land(st, &o.project, &by, &o.id, &o.why)?;
    let mut fx = Effects::default();
    let it = st.desk.item_mut(&o.id).ok_or("gone")?;
    let holder = it.holder.clone().unwrap_or_default();
    crate::desk::hub::turn::heard::begin_finishing(it, o.by.clone(), now);
    if let Some(r) = it.remote.as_mut() {
        (r.said_branch, r.said_commit) = (r.branch.clone(), there.to_string());
        (r.wait, r.fails, r.tried_at, r.asked) = (String::new(), 0, 0, String::new());
    }
    let id = o.id.clone();
    fx.items.push(id.clone());
    fx.checked.push(id.clone());
    fx.land = true;
    crate::desk::hub::answer::save_on(st, &id, now);
    let words = format!("Desk item #{id}: the Desk lead moved it to Landing with the work committed in your copy ({}). Stop work on it; if Cue's landing check fails, it comes back to you.", o.why);
    fx.sends.push(crate::desk::hub::core::desk::kinded((holder.to().to_string(), words), crate::sessions::Kind::Route));
    decide(st, &o.project, Some(id.clone()), &o.by, &o.by_sid, &format!("Moved #{id} to Landing: its session had stopped on it with its work committed"), &o.why, now, &mut fx);
    if let Some(d) = st.desk.decisions.last_mut() {
        (d.call, d.act) = (true, "land".into());
    }
    Ok(fx)
}

/// Undo on decision `id` when it's the lead's LAND (act "land"): back at work with its session, while it still
/// waits in the landing line (not yet being merged or checked). None for any other decision.
fn land_undone(st: &mut Store, id: &str, now: u64) -> Option<Result<Effects, String>> {
    let d = st.desk.decisions.iter().find(|d| d.id == id && d.act == "land")?.clone();
    if d.undo != "can" {
        return Some(Err("already undone".into()));
    }
    let item = d.item_id.clone().unwrap_or_default();
    let claimed = st.desk.run.finish_claims.contains(&item);
    let Some(it) = st.desk.item_mut(&item) else { return Some(Err("its item is gone".into())) };
    let waits = it.finish.as_ref().is_some_and(|f| !f.question.is_empty() || matches!(f.step.as_str(), "commit" | "line"));
    if it.state != "finishing" || claimed || !waits {
        return Some(Err(format!("too late: #{item} is already landing or past it")));
    }
    (it.state, it.finish) = ("working".into(), None);
    if it.checks.last().is_some_and(|c| c.at / 1000 == d.at) {
        it.checks.pop();
    }
    it.updated = now / 1000;
    let holder = it.holder.clone().unwrap_or_default();
    let mut fx = Effects { items: vec![item.clone()], decisions: vec![id.to_string()], ..Default::default() };
    let words = format!("Desk item #{item} is back with you: the move to Landing was undone. Carry on, and say DONE: #{item} when it's finished.");
    fx.sends.push(crate::desk::hub::core::desk::kinded((holder.to().to_string(), words), crate::sessions::Kind::Route));
    if let Some(x) = st.desk.decisions.iter_mut().find(|x| x.id == id) {
        x.undo = "none".into();
    }
    decide(st, &d.project, Some(item.clone()), "You", "", &format!("Put #{item} back at work: undid the move to Landing"), "", now, &mut fx);
    if let Some(x) = st.desk.decisions.last_mut() {
        x.undo = "none".into();
    }
    Some(Ok(fx))
}

impl Hub {
    /// The lead's LAND on item `o.id`, its store checks passed (`land`): its copy's commits read off the store, then
    /// moved to Landing if nothing changed meanwhile. What can't be done is told to the lead.
    pub(crate) fn desk_lead_land(&self, o: OnMain) {
        let (t, r) = self.read(|st| st.desk.item(&o.id).map(|i| (i.tree.clone(), i.remote.clone()))).unwrap_or_default();
        let found = match r {
            Some(r) => last_there(&r),
            None => t.ok_or_else(|| "it no longer has a copy of its own".to_string()).and_then(|t| committed(&t.path, &t.repo, &t.base)).map(|_| String::new()),
        };
        let now = now_ms();
        let done = found.and_then(|there| self.write(|st| moved(st, &o, &there, now)).map_err(|e| e.trim_start_matches(&format!("{}: ", not(&o.id))).to_string()));
        match done {
            Ok(fx) => self.desk_done(fx),
            Err(e) => {
                let words = format!("Refused: {}: {e}. Route it back to its session (ROUTE: #{id} -> <session> | why: what's left), or route it on.", not(&o.id), id = o.id);
                let fx = Effects { sends: vec![crate::desk::hub::core::desk::kinded((o.by_sid.clone(), words), crate::sessions::Kind::Answer)], ..Default::default() };
                self.desk_done(fx);
            }
        }
    }

    /// Undo on decision `id` when it's the lead's LAND: Cue puts the item back at work itself. None for any other.
    pub(crate) fn desk_undo_land(&self, id: &str) -> Option<Result<String, String>> {
        let fx = self.write(|st| land_undone(st, id, now_ms()))?;
        Some(fx.map(|fx| {
            self.desk_done(fx);
            "Put it back at work with its session".to_string()
        }))
    }
}
