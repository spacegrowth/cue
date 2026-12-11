//! The Desk lead unsticking its Desk itself (#347): lines that close an item whose work is already on main (CLOSE),
//! take back a copy from a stuck or finished item (TAKE COPY), move an item up in the landing line (LAND FIRST) or
//! to the front of the line for a free copy (COPY FIRST, #572) and
//! start a waiting item now (START), and pause an item at work and resume it later (PAUSE, RESUME, #365), and drop one in any state (DROP, #544). Each is one of the item's Steps, shown on its Thread; what can't be done is told
//! to the lead with why.

use crate::desk::hub::core::desk::{at_work, decide, release, rule_of, secs, By, Effects, NewStart};
use crate::desk::hub::landing::tree_files::{remove, rev, snapshot, tree_repo};
use crate::desk::hub::prelude::*;

/// An item the lead said is on main already (CLOSE): closed once its commit is found on the main line of one of
/// `folders` (its repository, its holder's folder, the lead's).
pub(crate) struct OnMain {
    pub(crate) project: String,
    pub(crate) id: String,
    /// As the lead said it, or as the item has it; empty when neither has one: closed then only if it has no code to
    /// land (#549).
    pub(crate) commit: String,
    pub(crate) folders: Vec<String>,
    pub(crate) by: String,
    pub(crate) by_sid: String,
    pub(crate) why: String,
    /// The branch its copy was set to land on (#1190), looked on as well as the Desk's branch for finished work now.
    pub(crate) onto: String,
    /// When it last went to work (seconds; #1223): for the lead's DONE, a commit naming it on the line since then is
    /// its work landed by hand. 0: only `commit` is looked for (CLOSE).
    pub(crate) named_since: u64,
}

/// The lead's `what` ("close" | "take_copy" | "land_first" | "start") on item `id` of `project`. Err: what the lead
/// is told when it can't be done, and what it can do instead.
#[allow(clippy::too_many_arguments)]
pub(crate) fn unstick(st: &mut Store, project: &str, by: &By, what: &str, id: &str, commit: &str, why: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    let line = match what {
        "close" | "looks_right" => "not closed",
        "take_copy" => "copy not taken back",
        "land_first" => "not moved up",
        "copy_first" => "not moved up",
        "pause" => "not paused",
        "resume" => "not resumed",
        "hold" => "not parked",
        "unpark" => "not unparked",
        "drop" => "not dropped",
        _ => "not started",
    };
    // LAND FIRST may move up another Desk's item on the same code (#540; desk/across.rs).
    let ours = |p: &str| p == project || (what == "land_first" && crate::desk::across::same_code(st, project, p));
    let it = st.desk.item(id).filter(|i| ours(&i.project)).ok_or_else(|| format!("#{id} {line}: this Desk has no item #{id}"))?;
    // CLOSE on an item your pick closed already: nothing to do, nothing refused (#667).
    if it.state == "done" && what == "close" && !it.picked.is_empty() {
        return Ok(());
    }
    // DROP takes a done item off the list too (#544).
    if it.state == "done" && !matches!(what, "take_copy" | "drop") {
        return Err(format!("#{id} {line}: it's done already"));
    }
    match what {
        // With you to check, on your word (#957): closed as your Looks right closes it. A CLOSE not answering a
        // message of yours goes on as before (its commit looked for on main); LOOKS RIGHT needs your word.
        "close" | "looks_right" if it.state == "to_check" && (what == "looks_right" || yours_answered(st, by.sid).is_some()) => close_checked(st, project, by, id, why, now, fx),
        "close" => close(st, project, by, id, commit, why, fx),
        // Waiting for you to try it (#1483): landing it on main is yours to say, as closing one you check is.
        "looks_right" if crate::desk::hub::landing::try_first::waits_to_try(it) && yours_answered(st, by.sid).is_none() => Err(format!(
            "#{id} not landed: it's waiting for the user to try it, and only they say it looks right. Say LOOKS RIGHT when they tell you to, in the message you're answering, or ask them (ASK: #{id} | …)"
        )),
        "looks_right" => quotes_yours(st, by.sid, why).map_err(|e| format!("#{id} not landed: {e}")).and_then(|_| looks_right_early(st, id, fx)),
        "take_copy" => take_copy(st, project, by, id, why, now, fx),
        "land_first" => land_first(st, project, by, id, why, now, fx),
        "copy_first" => copy_first(st, project, by, id, why, now, fx),
        "pause" => pause(st, project, by, id, why, now, fx),
        "resume" => resume(st, project, by, id, why, now, fx),
        "hold" => hold(st, by.name, id, why, now, fx).map(|text| step(st, project, by, "hold", id, &text, why, now, fx)),
        "unpark" => unpark(st, project, by, id, why, now, fx),
        "drop" => drop_said(st, project, by, id, why, now, fx),
        _ => start(st, project, by, id, why, now, fx),
    }
}

/// Your words quoted in `why` (#1552) are in the message lead `sid`'s turn answers, when it answers one of yours (with
/// none, LOOKS RIGHT goes on the lead's own word, as before). Err: which quote isn't, and what Cue read.
fn quotes_yours(st: &Store, sid: &str, why: &str) -> Result<(), String> {
    let Some(mine) = yours_answered(st, sid) else { return Ok(()) };
    crate::desk::unpark_said::quote::real_quotes(why, &mine).map(|_| ()).map_err(|e| format!("{e}. Quote only their own words from the message you're answering"))
}

/// LOOKS RIGHT on an item still finishing (#957): closed once its finishing brings it to your check, as the lead's DONE
/// on one does; any other is refused with where it is.
fn looks_right_early(st: &mut Store, id: &str, fx: &mut Effects) -> Result<(), String> {
    let was = shown_state(st, id);
    // Waiting for the user to try it before it lands (#1483): landed now, as their Looks right does.
    if crate::desk::hub::landing::try_first::approve_in(st, id, fx) {
        return Ok(());
    }
    let it = st.desk.item_mut(id).ok_or_else(|| format!("#{id} not closed: this Desk has no item #{id}"))?;
    if it.state != "finishing" {
        return Err(format!("#{id} not closed: LOOKS RIGHT is for an item with the user to check, and it's {was}"));
    }
    it.close_on_check = true;
    fx.items.push(id.to_string());
    fx.closes.push(id.to_string());
    Ok(())
}

/// CLOSE: what git is asked is asked a moment later, off the store (`Hub::desk_close_on_main`).
fn close(st: &mut Store, project: &str, by: &By, id: &str, commit: &str, why: &str, fx: &mut Effects) -> Result<(), String> {
    let it = st.desk.item(id).ok_or_else(|| format!("#{id} not closed: this Desk has no item #{id}"))?;
    let fin = it.finish.as_ref();
    // Marked running its steps after landing with no run going (Cue restarted, #1580): nothing's under way to wait for.
    let lost = crate::desk::hub::landing::steps_queue::run_lost(it, now_ms());
    if st.desk.run.finish_claims.contains(id) || (!lost && fin.is_some_and(|f| it.state == "finishing" && f.question.is_empty() && matches!(f.step.as_str(), "building" | "installing" | "starting"))) {
        // An item of options its holder is still finishing (#667): never refused; closed once it's at your check.
        if crate::desk::hub::turn::pick::has_options(it) {
            if let Some(it) = st.desk.item_mut(id) {
                it.close_on_check = true;
            }
            fx.items.push(id.to_string());
            return Ok(());
        }
        return Err(format!("#{id} not closed: it's being committed or installed right now; wait for that to end"));
    }
    let o = if stopped_holder(st, id) { stopped_close(st, project, by, id, commit, why) } else { on_main_of(st, project, by, id, commit, why) };
    let o = o.ok_or_else(|| format!("#{id} not closed: this Desk has no item #{id}"))?;
    fx.on_main.push(o);
    Ok(())
}

/// Item `id` still at work with a session that stopped on it with no DONE (#1244): its stop told to the lead, its
/// session idle since it last went to it, or its session gone. The lead may close it (DONE, CLOSE), drop it or route
/// it on without that session's word.
pub(crate) fn stopped_holder(st: &Store, id: &str) -> bool {
    let Some(it) = st.desk.item(id).filter(|i| i.state == "working") else { return false };
    let Some(h) = it.holder.as_ref().filter(|h| h.lead_sid.is_empty() && !at_work(st, h)) else { return false };
    it.stop.is_some_and(|(u, _)| u == it.updated) || st.sessions.get(&h.sid).is_none() || crate::desk::hub::stall::stall::stalled(st, it, h).is_some()
}

/// Where Cue looks for stopped item `id`'s work as the lead closes it (#1244): as CLOSE looks, and also for a commit
/// naming it made since it went to work, as its holder's own commit would be.
pub(crate) fn stopped_close(st: &Store, project: &str, by: &By, id: &str, commit: &str, why: &str) -> Option<OnMain> {
    let it = st.desk.item(id)?;
    let since = it.reopened.map(|(ms, _)| ms / 1000).unwrap_or(0).max(it.created);
    on_main_of(st, project, by, id, commit, why).map(|o| OnMain { named_since: since.max(1), ..o })
}

/// What the lead can do instead with item `id`, whose session stopped on it (#1244), when Cue can't close it.
fn stopped_ways(id: &str) -> String {
    format!(" Its session stopped on it: name the commit (CLOSE: #{id} | commit: <sha> | why: …), route it on (ROUTE: #{id} -> <session or new> | why: what's left), or drop it (DROP: #{id} | why: …).")
}

/// Where Cue looks for item `id`'s work as it closes it (CLOSE, or the lead's DONE on one stuck landing: #1223): the
/// commit said (`commit`) or the one it has, and the folders whose repositories it may be in.
pub(crate) fn on_main_of(st: &Store, project: &str, by: &By, id: &str, commit: &str, why: &str) -> Option<OnMain> {
    let it = st.desk.item(id)?;
    let fin = it.finish.as_ref();
    let commit = [commit.to_string(), fin.map(|f| f.commit.clone()).unwrap_or_default(), it.commit.split_whitespace().next().unwrap_or("").to_string()]
        .into_iter()
        .chain(it.commit_in.iter().map(|(_, c)| c.clone()))
        .find(|c| !c.is_empty())
        // None: it may have no code at all (mocks, a doc, #549), which `Hub::desk_close_on_main` checks.
        .unwrap_or_default();
    let session_folder = |sid: &str| st.sessions.get(sid).filter(|s| s.origin.machine.is_empty()).map(|s| s.origin.cwd.clone());
    let mut folders: Vec<String> = [fin.map(|f| f.repo.clone()), it.tree.as_ref().map(|t| t.repo.clone()), Some(it.tree_wait_repo.clone())].into_iter().flatten().collect();
    folders.extend(it.commit_in.iter().map(|(f, _)| f.clone()));
    folders.extend(it.holder.as_ref().and_then(|h| session_folder(h.to())));
    folders.extend(session_folder(by.sid));
    folders.retain(|f| !f.is_empty());
    folders.dedup();
    let onto = it.tree.as_ref().map(|t| t.onto.clone()).unwrap_or_default();
    Some(OnMain { project: project.into(), id: id.into(), commit, folders, by: by.name.into(), by_sid: by.sid.into(), why: why.into(), onto, named_since: 0 })
}

/// TAKE COPY: its copy goes (kept, with its branch, when it has work in it), so the item waiting longest for one starts.
/// One at work, or still finishing, keeps it. An item back from work (stuck, or stopped on a question) is new again,
/// for the lead to route.
fn take_copy(st: &mut Store, project: &str, by: &By, id: &str, why: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    let busy = crate::desk::hub::landing::finish::under_way(st, id);
    let it = st.desk.item(id).ok_or_else(|| format!("#{id} copy not taken back: this Desk has no item #{id}"))?;
    let Some(t) = it.tree.clone() else { return Err(format!("#{id} copy not taken back: it has no copy of its own")) };
    // Waiting for the user to try it (#1483): not in the line, so not moved up either; their Send back frees it.
    if crate::desk::hub::landing::try_first::waits_to_try(it) {
        return Err(format!("#{id} copy not taken back: it is {}. The user's Looks right lands it; their Send back returns it to its session", crate::desk::hub::landing::try_first::lead_words(it)));
    }
    if let Some(busy) = busy.or_else(|| (it.state == "finishing" && it.finish.as_ref().is_some_and(|f| f.question.is_empty())).then(|| "is in the landing line".to_string())) {
        return Err(format!("#{id} copy not taken back: it {busy}. You can move it up (LAND FIRST: #{id} | why: …) or wait for it"));
    }
    if let Some(h) = it.holder.as_ref().filter(|h| it.state == "working" && at_work(st, h)) {
        return Err(format!("#{id} copy not taken back: {} is at work in it now. You can tell it to stop first (NOTE: #{id} | …), or wait", h.name));
    }
    fx.trees_gone.push(it.clone());
    let it = st.desk.item_mut(id).ok_or("gone")?;
    it.tree = None;
    let back = matches!(it.state.as_str(), "working" | "queued" | "finishing");
    if back {
        if let Some(h) = it.holder.take() {
            fx.sends.push(crate::desk::hub::core::desk::kinded((h.to().to_string(), format!("Desk item #{id}: the Desk lead took back its copy ({}). Its work, if any, is kept on branch {}. Stop work on it until it's routed to you again.", t.path, t.branch)), crate::sessions::Kind::Route));
        }
        (it.state, it.after, it.finish, it.tree_wait) = ("new".into(), None, None, false);
        it.paused = None;
        it.tree_wait_repo.clear();
    }
    it.updated = secs(now);
    fx.items.push(id.to_string());
    let text = if back { format!("Took back #{id}'s copy; it's new again, its work kept on {}", t.branch) } else { format!("Took back #{id}'s copy") };
    step(st, project, by, "take_copy", id, &text, why, now, fx);
    Ok(())
}

/// LAND FIRST: an item in the landing line lands next, before those the lead didn't move up. One still being worked
/// on (#1397) is marked to land next once it finishes (`DeskItem::land_next`).
fn land_first(st: &mut Store, project: &str, by: &By, id: &str, why: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    let was = shown_state(st, id);
    let it = st.desk.item_mut(id).ok_or_else(|| format!("#{id} not moved up: this Desk has no item #{id}"))?;
    if matches!(it.state.as_str(), "new" | "queued" | "working") {
        it.land_next = now;
        it.updated = secs(now);
        let of = it.project.clone();
        fx.items.push(id.to_string());
        let text = format!("Marked #{id} to land next when it finishes");
        if of != project {
            let mine = st.desk.name_of(project).to_string();
            step(st, &of, by, "land_first", id, &format!("{mine}'s lead marked #{id} to land next when it finishes"), why, now, fx);
            return Ok(());
        }
        step(st, project, by, "land_first", id, &text, why, now, fx);
        return Ok(());
    }
    let in_line = it.state == "finishing" && it.tree.is_some();
    let Some(f) = it.finish.as_mut().filter(|f| in_line && matches!(f.step.as_str(), "commit" | "line")) else {
        return Err(format!("#{id} not moved up: it isn't waiting in the landing line, and isn't being worked on either (it's {was}). LAND FIRST moves up an item in the landing line, or marks one still being worked on to land next"));
    };
    f.first = now;
    it.updated = secs(now);
    let of = it.project.clone();
    fx.items.push(id.to_string());
    fx.land = true;
    // Another Desk's item (#540): the step on its own Desk, where its Thread shows it, and the move noted on both.
    if of != project {
        let (mine, theirs) = (st.desk.name_of(project).to_string(), st.desk.name_of(&of).to_string());
        step(st, &of, by, "land_first", id, &format!("{mine}'s lead moved #{id} up in the landing line"), why, now, fx);
        crate::desk::hub::turn::route::decide_call(st, project, None, by.name, by.sid, (&format!("Moved {theirs} #{id} up in the landing line"), why, false), true, now, fx);
        return Ok(());
    }
    step(st, project, by, "land_first", id, &format!("Moved #{id} up in the landing line"), why, now, fx);
    Ok(())
}

/// COPY FIRST (#572): an item in line for a free copy of its repository goes to the front of that line, so it gets the
/// next copy that frees. It takes the top of its Desk's queue order (#387), as a drag to the top does; those you placed
/// keep their order below it.
fn copy_first(st: &mut Store, project: &str, by: &By, id: &str, why: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    let was = shown_state(st, id);
    let it = st.desk.item(id).ok_or_else(|| format!("#{id} not moved up: this Desk has no item #{id}"))?;
    if !crate::desk::hub::landing::trees::in_line(it) {
        let after = it.after.as_ref().filter(|_| it.tree_wait).map(|a| format!(". It waits on #{a} first: START: #{id} | why: … starts it now"));
        return Err(format!("#{id} not moved up: it isn't waiting for a free copy (it's {was}){}", after.unwrap_or_default()));
    }
    let placed: Vec<String> = st.desk.items.iter().filter(|i| i.project == project && i.id != id && i.queue_order.is_some()).map(|i| i.id.clone()).collect();
    for x in placed {
        if let Some(i) = st.desk.item_mut(&x) {
            i.queue_order = i.queue_order.map(|q| q.saturating_add(1));
            fx.items.push(x);
        }
    }
    let it = st.desk.item_mut(id).ok_or("gone")?;
    it.queue_order = Some(1);
    it.updated = secs(now);
    fx.items.push(id.to_string());
    step(st, project, by, "copy_first", id, &format!("Moved #{id} to the front of the line for a free copy"), why, now, fx);
    Ok(())
}

/// START: a queued item starts now, not waiting for the item it was after, nor for a free copy (one past its
/// project's count when none is free, #653). Nobody holds it: a new session starts on it.
fn start(st: &mut Store, project: &str, by: &By, id: &str, why: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    let rule = rule_of(st, project);
    let lead = st.desk.lead.get(project).cloned();
    let was = shown_state(st, id);
    let it = st.desk.item_mut(id).ok_or_else(|| format!("#{id} not started: this Desk has no item #{id}"))?;
    if it.state == "held" {
        return Err(format!("#{id} not started: the user parked it. Only they start it (its Start button); you can ask them (ASK: #{id} | …)"));
    }
    // At work already, only waiting for a free copy (#566): it can't start sooner than it has, so START moves it to the
    // front of that line (#634), as COPY FIRST does, instead of being refused as "working".
    if it.state == "working" && crate::desk::hub::landing::trees::in_line(it) {
        return copy_first(st, project, by, id, why, now, fx);
    }
    if it.state != "queued" {
        return Err(format!("#{id} not started: it isn't waiting (it's {was}). A new item starts with a ROUTE"));
    }
    let copy = it.tree_wait;
    // Next for a session (#576): it starts there if that one's free, else in a fresh session with a hand-off.
    if it.holder.is_none() && it.next_for.is_some() {
        let (name, sid) = lead.as_ref().map_or(("Desk".to_string(), String::new()), |l| (l.name.clone(), l.sid.clone()));
        crate::desk::hub::turn::queue::start_next_now(st, project, id, why, (&name, &sid), now, fx);
        step(st, project, by, "start", id, &format!("Started #{id} now"), why, now, fx);
        return Ok(());
    }
    // Not for a copy either, whatever it waited on: one queued after another item that finds every copy in use when
    // it starts works where its holder is, not queued again (#548).
    (it.after, it.tree_wait, it.no_copy_wait, it.updated) = (None, false, true, secs(now));
    it.tree_wait_repo.clear();
    it.after_why = why.to_string();
    if let Some(h) = it.holder.clone() {
        it.state = "working".into();
        fx.sends.push(crate::desk::hub::core::desk::kinded((h.to().to_string(), crate::desk::handed_words(it, why, &rule)), crate::sessions::Kind::Brief));
    } else {
        it.state = "new".into();
        let (name, sid) = lead.as_ref().map_or(("Desk", ""), |l| (l.name.as_str(), l.sid.as_str()));
        fx.starts.push(NewStart { project: project.into(), id: id.into(), why: why.into(), by: name.into(), by_sid: sid.into() });
    }
    fx.items.push(id.to_string());
    let text = if copy { format!("Started #{id} now, without waiting for a copy") } else { format!("Started #{id} now") };
    step(st, project, by, "start", id, &text, why, now, fx);
    Ok(())
}

/// PAUSE (#365): an item at work stops at a clean point and keeps its place, e.g. to save tokens for an urgent one.
/// Its holder keeps it (and its copy), and is told to stop once the step it's in leaves the files sound, note where
/// it is, and end its turn; one not at work now isn't sent anything (a message would wake it). While it's paused its
/// holder isn't asked "Done?" and the lead isn't told it stopped.
fn pause(st: &mut Store, project: &str, by: &By, id: &str, why: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    let was = shown_state(st, id);
    let it = st.desk.item(id).ok_or_else(|| format!("#{id} not paused: this Desk has no item #{id}"))?;
    if it.state != "working" || it.holder.is_none() {
        return Err(format!("#{id} not paused: only an item at work can be paused (it's {was})"));
    }
    if it.paused.is_some() {
        return Err(format!("#{id} not paused: it's paused already. RESUME: #{id} | why: … starts it again"));
    }
    let h = it.holder.clone().ok_or("no holder")?;
    let busy = at_work(st, &h);
    let it = st.desk.item_mut(id).ok_or("gone")?;
    it.paused = Some((secs(now), why.trim().to_string()));
    it.updated = secs(now);
    if busy {
        // Now, not after its turn: a direct holder reads it at once; a teammate's lead gets it when its turn ends.
        if h.kind != "crew" {
            fx.now.push(h.to().to_string());
        }
        fx.sends.push(crate::desk::hub::core::desk::kinded((h.to().to_string(), pause_words(id, &h, why, by.sid.is_empty())), crate::sessions::Kind::Route));
    }
    st.desk.run.nudged.remove(id);
    fx.items.push(id.to_string());
    step(st, project, by, "pause", id, &format!("Paused #{id}"), why, now, fx);
    Ok(())
}

/// What a holder at work on item `id` is told as the lead pauses it, or as you do from its ⋯ menu (`yours`, #982).
pub(crate) fn pause_words(id: &str, h: &crate::desk::Holder, why: &str, yours: bool) -> String {
    let why = if yours { String::new() } else if why.trim().is_empty() { String::new() } else { format!(" ({})", why.trim().trim_end_matches('.')) };
    let by = if yours { "from the Desk" } else { "by the Desk lead" };
    let who = if h.kind == "crew" { format!("For your teammate {}: ", h.name) } else { String::new() };
    format!(
        "{who}Desk item #{id} is paused {by}{why}. Stop at the next clean point: finish or undo the edit you're in so the files make sense, don't start anything new on it, write in a few lines where you are and what's next, and end your turn. Keep it: Cue tells you when to resume."
    )
}

/// RESUME (#365): a paused item carries on. Its holder is told to pick up where it stopped.
fn resume(st: &mut Store, project: &str, by: &By, id: &str, why: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    let was = shown_state(st, id);
    let it = st.desk.item_mut(id).ok_or_else(|| format!("#{id} not resumed: this Desk has no item #{id}"))?;
    if it.paused.is_none() || it.state != "working" {
        return Err(format!("#{id} not resumed: it isn't paused (it's {was})"));
    }
    it.paused = None;
    it.updated = secs(now);
    if let Some(h) = it.holder.clone() {
        let why = if why.trim().is_empty() { String::new() } else { format!(" ({})", why.trim().trim_end_matches('.')) };
        let who = if h.kind == "crew" { format!("For your teammate {}: ", h.name) } else { String::new() };
        fx.sends.push(crate::desk::hub::core::desk::kinded((h.to().to_string(), format!("{who}Desk item #{id} is resumed{why}: carry on from where you stopped. Say DONE: #{id} on a line of its own when it's done.\n{}", crate::desk::check_words(id))), crate::sessions::Kind::Route));
    }
    fx.items.push(id.to_string());
    step(st, project, by, "resume", id, &format!("Resumed #{id}"), why, now, fx);
    Ok(())
}

/// PARK (#385, #391), by you or by the lead as you asked: item `id`, not at work, is parked: nobody holds it,
/// it waits on nothing, and neither Cue nor the lead starts it till you press Start (`unhold`). A session it was
/// queued for is told it's off its list. Ok: its Step's words.
pub(crate) fn hold(st: &mut Store, by: &str, id: &str, why: &str, now: u64, fx: &mut Effects) -> Result<String, String> {
    let was = shown_state(st, id);
    let it = st.desk.item_mut(id).ok_or_else(|| format!("#{id} not parked: there's no item #{id}"))?;
    match it.state.as_str() {
        "held" => return Err(format!("#{id} not parked: it's parked already")),
        "new" | "queued" => {}
        _ => return Err(format!("#{id} not parked: only an item nobody is at work on can be parked (it's {was}). PAUSE: #{id} stops one at work")),
    }
    if let Some(h) = it.holder.clone() {
        let who = if h.kind == "crew" { format!("For your teammate {}: ", h.name) } else { String::new() };
        fx.sends.push(crate::desk::hub::core::desk::kinded((h.to().to_string(), format!("{who}Desk item #{id} ({}) is parked: it's off your list. Don't start it; Cue tells you if it comes back.", it.title)), crate::sessions::Kind::Route));
        it.remember_holder();
    }
    let ahead = it.after.take();
    (it.state, it.holder, it.moved_from) = ("held".into(), None, None);
    (it.next_for, it.queued_at) = (None, 0);
    (it.tree_wait, it.no_copy_wait) = (false, false);
    it.tree_wait_repo.clear();
    it.after_why.clear();
    it.crew.clear();
    it.start_failed.clear();
    it.route_failed.clear();
    it.held = Some((secs(now), by.to_string(), why.trim().to_string()));
    it.updated = secs(now);
    st.desk.run.nudged.remove(id);
    fx.items.push(id.to_string());
    // Never started by Cue (#385), so nothing waits on it: what did waits on what it waited on, or starts now.
    crate::desk::hub::turn::route::hand_on(st, id, ahead.as_deref(), now, fx);
    Ok(format!("Parked #{id}"))
}

/// Start on a parked item (#385, yours only): no longer parked, new, its lead told of it to route as any new item.
pub(crate) fn unhold(st: &mut Store, id: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    let has_lead = st.desk.item(id).is_some_and(|i| st.desk.lead_sid(&i.project).is_some());
    let it = st.desk.item_mut(id).ok_or("no such item")?;
    if it.state != "held" {
        return Err("it isn't parked".into());
    }
    (it.state, it.held, it.updated) = ("new".into(), None, secs(now));
    if has_lead {
        fx.news.push((it.project.clone(), id.to_string()));
    }
    fx.items.push(id.to_string());
    Ok(())
}

/// UNPARK (#499): a parked item back to be routed as any new item, only when the message the lead's turn answers is
/// yours (sent from the Desk) and asks for it back, in your own words (desk/unpark_said.rs, #853). Parking stays yours: the lead never unparks one on its own.
fn unpark(st: &mut Store, project: &str, by: &By, id: &str, why: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    let was = shown_state(st, id);
    if st.desk.item(id).is_none_or(|i| i.state != "held") {
        return Err(format!("#{id} not unparked: it isn't parked (it's {was})"));
    }
    let text = if you_asked(st, by.sid, id) {
        format!("Unparked #{id}, as you asked: it's new again, to route")
    } else {
        // Your words quoted in its line (#1552): "put them back in queue, finish all 6" covers every parked step.
        let title = st.desk.item(id).map(|i| i.title.clone()).unwrap_or_default();
        let read = match yours_answered(st, by.sid) {
            Some(mine) => crate::desk::unpark_said::quote::quoted_ask(why, &mine, id, &title),
            None => Err("it answers Cue's words, not a message of theirs".into()),
        };
        match read {
            Ok(q) => format!("Unparked #{id} on your words {}: it's new again, to route", quoted(&q)),
            Err(e) => return Err(format!(
                "#{id} not unparked: the user didn't ask for it in the message you're answering ({e}). Only they unpark an item: they press its Start, or ask you to in their message. When they did, quote their words that ask for it: UNPARK: #{id} | why: “<their words>”. If you think they want it back but didn't say so, ask them: ASK: #{id} | Unpark #{id}? (their yes brings it back)"
            )),
        }
    };
    unhold(st, id, now, fx)?;
    step(st, project, by, "unpark", id, &text, why, now, fx);
    Ok(())
}

/// Your yes to lead `lsid`'s question `question`, when it asks you whether to unpark one parked item of its Desk
/// ("Unpark #810?", #1401): that item new again, as your Start makes it, a step on it saying it was your yes. The item
/// and what to do next; None when the question isn't one of those.
pub(crate) fn unpark_on_your_yes(st: &mut Store, lsid: &str, question: &str, now: u64) -> Option<(String, Effects)> {
    let project = st.desk.lead_of(lsid)?;
    let parked: Vec<String> = st.desk.items.iter().filter(|i| i.state == "held").map(|i| i.id.clone()).collect();
    let id = parked.iter().find(|id| st.desk.item(id).is_some_and(|i| i.project == project) && crate::desk::unpark_said::asked_to_unpark(question, id, &parked))?.clone();
    let mut fx = Effects::default();
    unhold(st, &id, now, &mut fx).ok()?;
    let you = By { name: "You", sid: "" };
    step(st, &project, &you, "unpark", &id, &format!("Unparked #{id} on your yes to {}", quoted(question)), "", now, &mut fx);
    Some((id, fx))
}

/// DROP (#544): item `id` gone in whatever state it's in, as its Drop in the window does: whoever holds it or has it
/// queued is told to stop or never start it, its copy goes (kept when it holds work), what waited on it is handed on.
/// A step on the Desk says it was dropped, not done, and why; a DROP with no why is refused.
fn drop_said(st: &mut Store, project: &str, by: &By, id: &str, why: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    if why.trim().is_empty() {
        return Err(format!("#{id} not dropped: say why, as DROP: #{id} | why: <reason>"));
    }
    let title = st.desk.item(id).map(|i| i.title.clone()).unwrap_or_default();
    crate::desk::hub::turn::act::drop_as_asked(st, id, now, fx);
    step(st, project, by, "drop", id, &format!("Dropped #{id} ({title})"), why, now, fx);
    Ok(())
}

/// Your message from the Desk that lead `sid`'s turn answers, as you wrote it; None when it answers Cue's words, not
/// yours (#957: closing an item with you to check, on your word). Since #1534 also a turn on a direct chain from your
/// word: one that took in Cue's message carrying the tag of a request of yours to this same lead (`direct_words`).
pub(crate) fn yours_answered(st: &Store, sid: &str) -> Option<String> {
    let prompt = st.sessions.get(sid).map(|s| s.prompt.clone())?;
    your_desk_words(st, sid, &prompt).or_else(|| direct_words(st, sid))
}

/// Your words to lead `sid` from the Desk that `text` (a prompt, or your message in its thread) begins with.
pub(crate) fn your_desk_words(st: &Store, sid: &str, text: &str) -> Option<String> {
    let words = text.split_once("</desk>").map_or(text, |(_, w)| w).trim();
    st.desk.run.yours.get(sid).and_then(|y| y.iter().rev().find(|m| !m.is_empty() && words.starts_with(m.as_str()))).cloned()
}

/// The words of the request of yours lead `sid`'s latest reply serves by a direct chain (#1534), newest first: a tag
/// its turn took in that you opened with this lead itself, either a message of yours from the Desk in its thread (the
/// tag is its `at_ms`) or your answer Cue passed to it (`open_direct`). Cue's direct answers to the lead's own lines
/// carry the tag on unchanged, so a SHOW, a refusal or an ASK sent back keeps the chain; a tag opened with another
/// session is never one of this lead's.
fn direct_words(st: &Store, sid: &str) -> Option<String> {
    let thread = &st.sessions.get(sid)?.thread;
    let opened = st.desk.run.direct.get(sid);
    st.sessions.reply_reqs(sid).iter().rev().find_map(|tag| {
        let answer = opened.and_then(|d| d.iter().find(|(t, _)| t == tag)).map(|(_, w)| w.clone());
        answer.or_else(|| thread.iter().find(|e| e.at_ms == *tag && e.role == "you" && !e.cue).and_then(|e| your_desk_words(st, sid, &e.text)))
    })
}

/// Your answer `words` Cue passes to session `sid` opened request `tag` (#1534): a direct one, so the lead's turns on
/// its chain act on your word. The last few kept.
pub(crate) fn open_direct(st: &mut Store, sid: &str, tag: u64, words: &str) {
    let d = st.desk.run.direct.entry(sid.to_string()).or_default();
    d.push((tag, words.trim().to_string()));
    if d.len() > 8 {
        d.remove(0);
    }
}

/// Your words `w` as an item's step quotes them: one line, cut short past 200 characters.
pub(crate) fn quoted(w: &str) -> String {
    let one = w.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = one.chars().take(200).collect();
    if cut.len() < one.len() { format!("“{cut}…”") } else { format!("“{cut}”") }
}

/// The lead closed item `id`, with you to check, on your word (#957: CLOSE or LOOKS RIGHT while its turn answers your
/// message): closed as your Looks right closes it, a step on the item quoting what you said. Without a message of
/// yours it's refused: closing an item you check is yours to say.
fn close_checked(st: &mut Store, project: &str, by: &By, id: &str, why: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    let Some(said) = yours_answered(st, by.sid) else {
        return Err(format!("#{id} not closed: it's with the user to check, and only they close it. Close it when they tell you to, in the message you're answering (DONE: #{id}), or ask them (ASK: #{id} | …)"));
    };
    // Your words quoted in its line must be yours, from that message (#1552).
    let said = crate::desk::unpark_said::quote::real_quotes(why, &said)
        .map_err(|e| format!("#{id} not closed: {e}. Quote only their own words from the message you're answering"))?
        .into_iter()
        .next()
        .unwrap_or(said);
    if let Some(it) = st.desk.item_mut(id) {
        it.close_on_check = true;
    }
    fx.items.push(id.to_string());
    fx.closes.push(id.to_string());
    step(st, project, by, "close", id, &format!("Closed #{id} on your word: {}", quoted(&said)), why, now, fx);
    Ok(())
}

/// Whether lead `sid`'s turn answers a message of yours from the Desk that names item `id` ("#12", or "12" alone).
fn you_asked(st: &Store, sid: &str, id: &str) -> bool {
    let Some(prompt) = st.sessions.get(sid).map(|s| s.prompt.clone()) else { return false };
    let words = prompt.split_once("</desk>").map_or(prompt.as_str(), |(_, w)| w).trim();
    let Some(mine) = yours_answered(st, sid) else {
        return false;
    };
    let mine = &mine;
    // The lead's reply before your message, for "unpark it" (#853): the last of its replies ahead of your message.
    let thread = st.sessions.thread(sid);
    let at = thread.iter().rposition(|e| e.role == "you" && e.text.contains(mine.as_str()));
    let before = at.and_then(|i| thread[..i].iter().rev().find(|e| e.role == "agent")).map(|e| e.text.as_str());
    let parked: Vec<String> = st.desk.items.iter().filter(|i| i.state == "held").map(|i| i.id.clone()).collect();
    crate::desk::unpark_said::asks_to_unpark(words, id, before, &parked)
}

/// Item `id`'s state as the lead is told it.
pub(crate) fn shown_state(st: &Store, id: &str) -> String {
    st.desk.item(id).map_or("gone".into(), |i| match i.state.as_str() {
        "to_check" => "with the user to check".into(),
        _ if crate::desk::hub::landing::try_first::waits_to_try(i) => crate::desk::hub::landing::try_first::lead_words(i),
        "finishing" => i.finish.as_ref().map_or("finishing".into(), |f| format!("finishing: {}", f.step)),
        "working" if i.paused.is_some() => "paused".into(),
        "held" => "parked".into(),
        s => s.into(),
    })
}

/// The lead's unsticking (`what`, as `unstick` takes it), one of item `id`'s Steps: nothing to undo.
#[allow(clippy::too_many_arguments)]
fn step(st: &mut Store, project: &str, by: &By, what: &str, id: &str, text: &str, why: &str, now: u64, fx: &mut Effects) {
    decide(st, project, Some(id.to_string()), by.name, by.sid, text, why, now, fx);
    if let Some(d) = st.desk.decisions.last_mut() {
        d.undo = "none".into();
        d.act = what.into();
    }
}

impl Hub {
    /// Your `answer` to lead `lsid`'s ASK `question` (#1401): a yes to its "Unpark #810?" brings that item back at once,
    /// as your Start would. What to add to the lead's answer: that Cue unparked it, or nothing.
    pub(crate) fn desk_unpark_on_yes(&self, lsid: &str, question: &str, answer: &str) -> String {
        if !crate::desk::unpark_said::is_yes(answer) {
            return String::new();
        }
        let Some((id, fx)) = self.write(|st| unpark_on_your_yes(st, lsid, question, now_ms())) else { return String::new() };
        self.desk_done(fx);
        format!("\nCue unparked #{id} on that yes: it's new again, so route it as any new item.")
    }

    /// CLOSE's item closed once its commit is on the main line, as Looks right closes one; its copy goes (kept when
    /// it holds work that isn't on main). Not found there: the lead is told where Cue looked.
    pub(crate) fn desk_close_on_main(&self, o: OnMain) {
        // Its session stopped on it (#1244): a commit naming it, made since it went to work, holds its work too.
        let lines = desk_lines(self, &o);
        if let Some((repo, branch, full, tip)) = named_on_line(&o, &lines).filter(|_| o.commit.is_empty() || commit_on_main(&o, &lines).is_err()) {
            return self.desk_close_found(o, repo, branch, full, tip);
        }
        if o.commit.is_empty() {
            return self.desk_close_no_code(o);
        }
        let (repo, branch, full, tip) = match commit_on_main(&o, &lines) {
            Ok(found) => found,
            Err(not) => {
                let where_ = if !not.is_empty() { not.join("; ") } else { "Cue found no repository to look in".to_string() };
                let on = if lines.is_empty() { "main".to_string() } else { format!("main or {}", lines.join(" or ")) };
                let more = if o.named_since > 0 { stopped_ways(&o.id) } else { String::new() };
                let fx = Effects { sends: vec![crate::desk::hub::core::desk::kinded((o.by_sid.clone(), format!("Desk item #{} not closed: {where_}. Say the commit on {on} that holds its work: CLOSE: #{} | commit: <sha> | why: …{more}", o.id, o.id)), crate::sessions::Kind::Answer)], ..Default::default() };
                self.desk_done(fx);
                return;
            }
        };
        self.desk_close_found(o, repo, branch, full, tip);
    }

    /// The lead's DONE on item `id`, stopped as it lands (#1223): closed, as CLOSE closes one, when its work is on
    /// the main line or its Desk's branch for finished work already (its commit, or a commit naming it made since it
    /// went to work: landed by hand), instead of its landing tried again. False: not found there.
    pub(crate) fn desk_done_landed(&self, id: &str) -> bool {
        let o = self.read(|st| {
            let it = st.desk.item(id)?;
            let project = it.project.clone();
            let sid = st.desk.lead_sid(&project).unwrap_or_default().to_string();
            let name = st.sessions.get(&sid).map(crate::desk::hub::core::desk::shown_name).or_else(|| st.desk.lead.get(&project).map(|l| l.name.clone())).unwrap_or_default();
            let since = it.reopened.map(|(ms, _)| ms / 1000).unwrap_or(0).max(it.created);
            let by = By { name: &name, sid: &sid };
            on_main_of(st, &project, &by, id, "", "its work is landed already").map(|o| OnMain { named_since: since.max(1), ..o })
        });
        let Some(o) = o else { return false };
        let lines = desk_lines(self, &o);
        let found = commit_on_main(&o, &lines).ok().or_else(|| named_on_line(&o, &lines));
        let Some((repo, branch, full, tip)) = found else { return false };
        self.desk_close_found(o, repo, branch, full, tip);
        true
    }

    /// Item `o.id` closed, its work found on `branch` of `repo` as commit `full` (`tip`: the branch's tip).
    fn desk_close_found(&self, o: OnMain, repo: String, branch: String, full: String, tip: String) {
        let short: String = full.chars().take(7).collect();
        // Its copy: removed when everything in it is on main (nothing kept would be lost), else kept and listed.
        let copy = self.read(|st| st.desk.item(&o.id).and_then(|i| i.tree.clone()));
        let spent = copy.as_ref().is_some_and(|t| {
            let head = rev(&t.path, "HEAD");
            let clean = snapshot(&t.path).is_some_and(|w| head.as_ref().and_then(|h| rev(&t.path, &format!("{h}^{{tree}}"))).as_deref() == Some(w.as_str()));
            clean && head.is_some_and(|h| crate::self_install::is_ancestor(&t.repo, &h, &tip))
        });
        // Removed before it's let go of: a free slot may go to another item at once.
        if let Some(t) = copy.as_ref().filter(|_| spent) {
            remove(t);
        }
        let now = now_ms();
        let fx = self.write(|st| closed_on_main(st, &o, spent, &repo, &branch, &short, now));
        let Some(fx) = fx else { return };
        self.desk_done(fx);
        if let Some(t) = copy.filter(|_| spent) {
            let _ = self.desk_trees_free(&t.repo);
        }
    }
    /// CLOSE on an item with no commit: closed when it has no code to land (mocks, a doc, a plan: #549), as Looks
    /// right closes one; else the lead is asked for the commit that holds its work.
    fn desk_close_no_code(&self, o: OnMain) {
        let it = self.read(|st| st.desk.item(&o.id).filter(|i| i.project == o.project && i.state != "done").cloned());
        let Some(it) = it else { return };
        if !self.desk_no_code(&it) {
            let id = &o.id;
            let more = if o.named_since > 0 { stopped_ways(id) } else { String::new() };
            let fx = Effects { sends: vec![crate::desk::hub::core::desk::kinded((o.by_sid.clone(), format!("Desk item #{id} not closed: Cue doesn't know which commit holds its work. Say it: CLOSE: #{id} | commit: <sha> | why: …{more}")), crate::sessions::Kind::Answer)], ..Default::default() };
            self.desk_done(fx);
            return;
        }
        let now = now_ms();
        let fx = self.write(|st| {
            let mut fx = Effects::default();
            let it = st.desk.item_mut(&o.id).filter(|i| i.project == o.project && i.state != "done")?;
            let was = it.state.clone();
            // Its copy goes, kept with its branch should anything be left in it.
            if it.tree.is_some() {
                fx.trees_gone.push(it.clone());
                it.tree = None;
            }
            (it.state, it.paused, it.after, it.close_on_check, it.finish, it.reopened) = ("done".into(), None, None, false, None, None);
            (it.tree_wait, it.no_copy_wait) = (false, false);
            it.tree_wait_repo.clear();
            (it.done_at, it.updated) = (Some(secs(now)), secs(now));
            if let Some(h) = it.holder.as_ref().filter(|_| matches!(was.as_str(), "working" | "queued" | "finishing")) {
                fx.sends.push(crate::desk::hub::core::desk::kinded((h.to().to_string(), format!("Desk item #{} is closed: it had no code to land. Stop work on it.", o.id)), crate::sessions::Kind::Route));
            }
            fx.items.push(o.id.clone());
            release(st, &o.id, now, &mut fx);
            let by = By { name: &o.by, sid: &o.by_sid };
            step(st, &o.project, &by, "close", &o.id, &format!("Closed #{}: no code to land", o.id), &o.why, now, &mut fx);
            Some(fx)
        });
        if let Some(fx) = fx {
            self.desk_done(fx);
        }
    }
}

/// The branches besides the main line that item `o`'s finished work goes on (#1190, #1223): the one its answer at
/// DONE named (#1334; with none, its Desk's branch for finished work as set now), and the one its copy was set to land
/// on when that's another (`unlanded::lines_of`).
pub(crate) fn desk_lines(h: &Hub, o: &OnMain) -> Vec<String> {
    let desk = h.read(|st| st.desk.item(&o.id).map(crate::desk::hub::answer::onto_in)).unwrap_or_else(|| crate::desk::hub::answer::desk_onto(&o.project));
    crate::desk::hub::landing::unlanded::lines_of([desk.as_str(), o.onto.as_str()])
}

/// CLOSE's commit, looked for on the main line of each repository its folders are in, and on its Desk's branch for
/// finished work there (`lines`, #1223): (repository, branch, full commit, branch tip), or where Cue looked and why
/// it isn't there.
fn commit_on_main(o: &OnMain, lines: &[String]) -> Result<(String, String, String, String), Vec<String>> {
    let mut not = Vec::new();
    if o.commit.is_empty() {
        return Err(not);
    }
    let mut repos: Vec<String> = o.folders.iter().filter_map(|f| tree_repo(f)).collect();
    repos.dedup();
    for repo in &repos {
        let tips = crate::desk::hub::landing::unlanded::line_tips(repo, lines);
        if tips.is_empty() {
            continue;
        }
        let Some(full) = rev(repo, &format!("{}^{{commit}}", o.commit)) else {
            not.push(format!("{repo} has no commit {}", o.commit));
            continue;
        };
        if let Some((branch, tip)) = crate::desk::hub::landing::unlanded::landed_on(repo, &full, lines) {
            return Ok((repo.clone(), branch, full, tip));
        }
        let mut names: Vec<&str> = tips.iter().map(|(b, _)| b.as_str()).collect();
        names.dedup();
        not.push(format!("{} isn't on {} in {repo}", o.commit, names.join(" or ")));
    }
    Err(not)
}

/// For the lead's DONE (#1223): the latest commit naming item `o.id` (#830, not #8300) on a line of a repository
/// its folders are in, made since it went to work (`o.named_since`): its work landed there by hand.
fn named_on_line(o: &OnMain, lines: &[String]) -> Option<(String, String, String, String)> {
    if o.named_since == 0 {
        return None;
    }
    let mut repos: Vec<String> = o.folders.iter().filter_map(|f| tree_repo(f)).collect();
    repos.dedup();
    let grep = format!("--grep=#{}([^0-9]|$)", o.id);
    let since = format!("--since=@{}", o.named_since);
    for repo in &repos {
        for (branch, tip) in crate::desk::hub::landing::unlanded::line_tips(repo, lines) {
            let found = crate::desk::hub::landing::git::git("", repo, &[], &["log", "-1", "-E", "--format=%H", &grep, &since, &tip, "--"]);
            if let Some(full) = found.map(|f| f.trim().to_string()).filter(|f| !f.is_empty()) {
                return Some((repo.clone(), branch, full, tip));
            }
        }
    }
    None
}

/// CLOSE's item closed in the store, its work on `branch` of `repo` as commit `short` (its copy let go: listed as kept
/// unless `spent`); its holder told to stop. None when it isn't open in that project.
fn closed_on_main(st: &mut Store, o: &OnMain, spent: bool, repo: &str, branch: &str, short: &str, now: u64) -> Option<Effects> {
    let mut fx = Effects::default();
    let it = st.desk.item_mut(&o.id).filter(|i| i.project == o.project && i.state != "done")?;
    let was = it.state.clone();
    if let Some(t) = it.tree.take() {
        if !spent {
            let mut gone = it.clone();
            gone.tree = Some(t);
            fx.trees_gone.push(gone);
        }
    }
    it.state = "done".into();
    it.paused = None;
    (it.after, it.close_on_check, it.finish, it.tree_wait, it.no_copy_wait) = (None, false, None, false, false);
    it.tree_wait_repo.clear();
    it.done_at = Some(secs(now));
    it.updated = secs(now);
    if it.commit.is_empty() {
        it.commit = short.to_string();
        it.commit_in = vec![(repo.to_string(), short.to_string())];
    }
    if let Some(h) = it.holder.as_ref().filter(|_| matches!(was.as_str(), "working" | "queued")) {
        fx.sends.push(crate::desk::hub::core::desk::kinded((h.to().to_string(), format!("Desk item #{} is closed: its work is already on {branch} ({short}). Stop work on it.", o.id)), crate::sessions::Kind::Route));
    }
    fx.items.push(o.id.clone());
    release(st, &o.id, now, &mut fx);
    let by = By { name: &o.by, sid: &o.by_sid };
    step(st, &o.project, &by, "close", &o.id, &format!("Closed #{}: its work is on {branch} ({short})", o.id), &o.why, now, &mut fx);
    Some(fx)
}
