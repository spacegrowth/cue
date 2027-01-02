//! Where a Desk item's new session starts (#597, #661, #711, #776, #798): this Mac or one of your machines, the folder
//! of the Desk's clone there, how many of its items each place takes at once, and the lead's `on:` on a route. Split
//! from remote_item.rs, which re-exports it, so callers name these as before.

use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, OnMachine};

/// Whether the lead's `on:` names this Mac (`on: this Mac`, `here`), not another machine.
fn this_mac(on: &str) -> bool {
    let on = on.trim().to_ascii_lowercase();
    ["this mac", "mac", "here", "local", "this machine"].contains(&on.as_str())
}

/// The folder of Desk `desk`'s clone on `machine`, if the Desk has used it (desk/machine_pref.rs, then what it knew
/// before that setting).
pub(crate) fn desk_folder_on(st: &Store, desk: &str, machine: &str) -> Option<String> {
    crate::desk::hub::answer::desk_machines(desk).folder(machine).map(str::to_string).or_else(|| st.desk.spaces.get(desk).and_then(|d| d.machine_folders.get(machine).cloned()))
}

/// The folder of repository `r`'s clone on `machine` (#1182), as a route to it there last named it (`in:`) or a session
/// of it last started there: kept per repository, apart from its Desk's own clone there.
pub(crate) fn repo_folder_on(r: &crate::desk::InRepo, machine: &str) -> Option<String> {
    crate::desk::hub::answer::desk_machines(&r.project).folder(machine).map(str::to_string)
}

/// Where a new session for item `it` starts (#597): None on this Mac, else the machine and its clone's folder there.
/// The lead's `on:` first, then where you chose for it, then where its work so far is (#2194), then where its Desk's
/// sessions start. Err: why it can't start
/// there (no folder known for that machine), as the item says.
pub(crate) fn start_place(st: &Store, it: &DeskItem) -> Result<Option<OnMachine>, String> {
    if let Some(o) = &it.on_machine {
        return Ok((!o.machine.is_empty()).then(|| o.clone()));
    }
    // Worked on a machine already (#2194): back to its work there.
    if let Some(o) = crate::desk::hub::landing::work_there::back_to(it) {
        return Ok((!o.machine.is_empty()).then_some(o));
    }
    // Routed to another repository and not sent to a machine by name (#1126, #1182): its checkout on this Mac, never a
    // machine its Desk spreads to, where the folder is a clone of the Desk's own repository.
    if it.in_repo.is_some() {
        return Ok(None);
    }
    let m = match (&it.start_on, st.desk.run.start_machine.get(&it.id)) {
        (Some(m), _) => m.clone(),
        // Starting already: where its start went.
        (None, Some(m)) => m.clone(),
        // Of them, only those that can do it (#1021): none can, and it starts where the Desk's work lands.
        (None, None) => spread_pick(st, &it.project, &crate::desk::hub::landing::fit::able(st, it, crate::desk::hub::answer::desk_machines(&it.project).spread())),
    };
    if m.is_empty() {
        return Ok(None);
    }
    // The landing machine an item no other place can do starts on (#1021): its folder as the Desk lands there too.
    let folder = desk_folder_on(st, &it.project, &m).or_else(|| crate::desk::hub::landing::lands_on::folder_on(st, &it.project, &m)).ok_or_else(|| format!("Cue doesn't know the folder of this repository's clone on {}", crate::machines::display_name(&m)))?;
    Ok(Some(OnMachine { machine: m, folder }))
}

impl DeskItem {
    /// Its holder `h` has closed and a fresh session takes it (Reopen, Send back): one that starts where `h` ran, not
    /// wherever the Desk's next new item would go (#2093), unless you or the lead named a place. That machine away, it
    /// waits for it, its row saying why. `h` is kept among those that held it.
    pub(crate) fn reopens_where_held(&mut self, h: &crate::desk::Holder) {
        self.remember_holder();
        if self.start_on.is_none() && self.on_machine.is_none() && self.in_repo.is_none() {
            self.start_on = Some(h.machine.clone());
        }
    }
}

/// Which of `list` (the machines Desk `project` spreads its new items over, #661, "" for this Mac) the next one starts
/// on: of those with room (#711), the one with the fewest of the Desk's items at work there, the first ticked on a tie.
/// With none of them free, the least busy all the same: the item waits for room there (`has_room`).
pub(crate) fn spread_pick(st: &Store, project: &str, list: &[String]) -> String {
    if list.len() < 2 {
        return list.first().cloned().unwrap_or_default();
    }
    let free: Vec<&String> = list.iter().filter(|m| has_room(st, project, m)).collect();
    let from: Vec<&String> = if free.is_empty() { list.iter().collect() } else { free };
    from.into_iter().min_by_key(|m| machine_load(st, project, m)).cloned().unwrap_or_default()
}

/// How many of Desk `project`'s slots on `machine` ("" for this Mac) are taken now (#661, #711). On this Mac, when
/// its items work in folders of their own: those folders held (an item keeps its own until it lands), the items
/// waiting in line for one, and those starting here. Anywhere else (another machine, or this Mac with its items in the
/// shared folder or on a branch, #798): its items at work there, not paused, finishing or with you to check, and those
/// starting there (desk/hub/turn/slots.rs).
pub(crate) fn machine_load(st: &Store, project: &str, machine: &str) -> usize {
    if !machine.is_empty() || !copies_here(st, project) {
        return crate::desk::hub::turn::slots::load(st, project, machine, "");
    }
    let starting = st.desk.run.start_machine.iter().filter(|(id, m)| m.as_str() == machine && st.desk.item(id).is_some_and(|i| i.project == project && i.holder.is_none())).count();
    {
        // The folders are its repository's, shared with any other Desk on it: those of every Desk count.
        // Its folder as git names it (`/private/var/…` for `/var/…`): a repository is the Desk's when it holds it.
        let folder = crate::desk::hub::core::view::desk_folder(st, project);
        // Read as written, never looked up with the store held: macOS's /var and /tmp are /private/….
        let plain = |p: &str| { let p = p.trim_end_matches('/'); p.strip_prefix("/private").filter(|r| ["/var/", "/tmp/", "/etc/"].iter().any(|d| r.starts_with(d))).unwrap_or(p).to_string() };
        let folder = plain(&folder);
        let mut repos: Vec<&str> = Vec::new();
        for i in st.desk.items.iter().filter(|i| i.project == project) {
            repos.extend(i.tree.as_ref().filter(|t| !t.in_place).map(|t| t.repo.as_str()));
            repos.extend(Some(i.tree_wait_repo.as_str()).filter(|r| !r.is_empty()));
        }
        let ours = |r: &str| !r.is_empty() && (repos.contains(&r) || { let r = plain(r); folder == r || folder.starts_with(&format!("{r}/")) });
        let open = |i: &&DeskItem| !matches!(i.state.as_str(), "done" | "dropped");
        let held = st.desk.items.iter().filter(open).filter(|i| i.remote.is_none() && !crate::desk::hub::landing::try_first::waits_to_try(i) && i.tree.as_ref().is_some_and(|t| !t.in_place && ours(&t.repo))).count();
        let waiting = st.desk.items.iter().filter(open).filter(|i| i.tree.is_none() && crate::desk::hub::landing::trees::in_line(i) && ours(&i.tree_wait_repo)).count();
        starting + held + waiting
    }
}

/// Whether Desk `project`'s items work in folders of their own on this Mac (How work lands: Own copy).
pub(crate) fn copies_here(st: &Store, project: &str) -> bool {
    let folder = crate::desk::hub::core::view::desk_folder(st, project);
    crate::desk::hub::answer::desk_lands_known(project, &folder).at == "copy"
}

/// The most of Desk `project`'s items at work on `machine` at once (#711): another machine's number in Desk settings;
/// this Mac's is its Items at once, however its items work there (#798: in the shared folder and on a branch too; in
/// copies of their own it's also the most copies held). Always a number now; kept an Option for its callers.
pub(crate) fn machine_cap(st: &Store, project: &str, machine: &str) -> Option<usize> {
    if !machine.is_empty() {
        return Some(crate::desk::hub::answer::desk_machines(project).at_once(machine) as usize);
    }
    let folder = crate::desk::hub::core::view::desk_folder(st, project);
    Some(crate::desk::hub::answer::desk_lands_known(project, &folder).at_once as usize)
}

/// Whether `machine` ("" for this Mac) takes none of Desk `project`'s new items (#1667): its items at once is 0. Those
/// at work there finish; a new one goes to another place ticked, or waits.
pub(crate) fn takes_none(st: &Store, project: &str, machine: &str) -> bool {
    machine_cap(st, project, machine) == Some(0)
}

/// Why `machine` takes no new item of Desk `project`, in words for an item's row: its health (#1398), or its items at
/// once at 0 (#1667), or, for a Pi item, Pi not there (#1700). None when it may take one.
fn off_why(st: &Store, it: &DeskItem, machine: &str) -> Option<String> {
    if let Some(w) = crate::desk::hub::landing::no_pi::off_for(st, it, machine) {
        return Some(w);
    }
    let on = if machine.is_empty() { THIS_MAC.to_string() } else { crate::machines::display_name(machine) };
    takes_none(st, &it.project, machine).then(|| format!("{on} takes no new items (its items at once is 0 in Desk settings)"))
}

/// This Mac, as a place an item waits for room on is named.
pub(crate) const THIS_MAC: &str = "This Mac";

/// Where item `it`'s new session may start, as it leaves the queue (#776; "" for this Mac): the place you or the lead
/// named for it, or where its start already went; else every place its Desk spreads its items over that can do it
/// (#1021), in the order ticked.
pub(crate) fn start_places(st: &Store, it: &DeskItem) -> Vec<String> {
    if let Some(o) = &it.on_machine {
        return vec![o.machine.clone()];
    }
    if let Some(o) = crate::desk::hub::landing::work_there::back_to(it) {
        return vec![o.machine];
    }
    // Its repository's checkout on this Mac, as `start_place` has it.
    if it.in_repo.is_some() {
        return vec![String::new()];
    }
    if let Some(m) = it.start_on.as_ref().or_else(|| st.desk.run.start_machine.get(&it.id)) {
        return vec![m.clone()];
    }
    crate::desk::hub::landing::fit::able(st, it, crate::desk::hub::answer::desk_machines(&it.project).spread())
}

/// Item `it`, waiting for room, said where (#776): "box", "box or This Mac".
pub(crate) fn room_words(st: &Store, it: &DeskItem) -> String {
    let names: Vec<String> = start_places(st, it).iter().map(|m| if m.is_empty() { THIS_MAC.to_string() } else { crate::machines::display_name(m) }).collect();
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} or {last}", rest.join(", ")),
        _ => names.join(""),
    }
}

/// Whether item `it` waits for a slot on `machine` before its session starts there. On this Mac only while its Desk
/// has another machine ticked to go to (else its session starts and waits in line for a folder there, as before), and
/// only one that works in a folder of its own (not a plan or doc, not routed to another repository, not started now
/// to work where its session is).
pub(crate) fn takes_slot(it: &DeskItem, machine: &str) -> bool {
    if !machine.is_empty() {
        return true;
    }
    let elsewhere = crate::desk::hub::answer::desk_machines(&it.project).spread().iter().any(|m| !m.is_empty());
    elsewhere && !(it.no_copy_wait || it.in_repo.is_some() || (it.copy_on.is_none() && crate::desk::hub::landing::no_code::rules_out(it)))
}

/// Whether one more of Desk `project`'s items may start on `machine` (#711): fewer than its number are at work there.
pub(crate) fn has_room(st: &Store, project: &str, machine: &str) -> bool {
    // A machine taking no work now (#1398) has none, however few are at work there.
    crate::desk::hub::landing::health::off(st, machine).is_none() && machine_cap(st, project, machine).is_none_or(|n| machine_load(st, project, machine) < n)
}

/// Item `it`, waiting to start, when every place it may start takes no work now (#1398): why, in words for its row
/// ("box isn't taking work: only 0.1 GB free…"). "" when one of them may take it.
pub(crate) fn off_words(st: &Store, it: &DeskItem) -> String {
    let places = start_places(st, it);
    // Taking no work, or none of this Desk's new items (#1667: items at once 0).
    let offs: Vec<String> = places.iter().filter_map(|m| off_why(st, it, m)).collect();
    if places.is_empty() || offs.len() < places.len() {
        return String::new();
    }
    let there = crate::desk::hub::landing::work_there::waits_for(it).map_or("", |_| "; its work so far is there");
    format!("{}{there}", offs.join("; "))
}

/// Where item `it`, waiting its turn, would go past its Desk's limit on items at once if started now (#712): one
/// waiting for a free folder of its own on this Mac with every one of the Desk's in use, or for room on a machine
/// with its number at work. None when it waits for nothing of the kind, or there's room now.
pub(crate) fn start_full(st: &Store, it: &DeskItem) -> Option<crate::desk::StartFull> {
    if it.state != "queued" {
        return None;
    }
    use crate::desk::hub::turn::slots;
    // Waiting for a free slot where it goes (#798): your Start now asks first, as for a folder or a machine.
    let slot = slots::waits(st, it);
    let machine = if slot {
        slots::machine_of(st, it)
    } else if it.tree_wait && it.holder.is_some() {
        String::new()
    } else if it.holder.is_none() && it.room_wait {
        // Where it would start now (#776): a place with room if any has, else the least busy.
        start_place(st, it).ok().flatten().map(|o| o.machine).unwrap_or_default()
    } else {
        return None;
    };
    // Taking no work (#1398, #2117): that's why it waits, as its row says, not its number at work.
    if crate::desk::hub::landing::health::off(st, &machine).is_some() {
        return None;
    }
    let n = machine_cap(st, &it.project, &machine)?;
    let full = if slot {
        !slots::free_on(st, &it.project, &machine, &it.id)
    } else if it.tree_wait && !it.tree_wait_repo.is_empty() {
        // Its slots as the copies count them (desk/hub/landing/trees.rs `claim_tree`): every one of them taken.
        let used: Vec<u32> = st.desk.items.iter().filter_map(|i| i.tree.as_ref()).filter(|t| t.repo == it.tree_wait_repo && !t.in_place).map(|t| t.slot).collect();
        // Copies held by items waiting for you to try them aren't counted (#1483).
        (1..=n as u32 + crate::desk::hub::landing::try_first::trying(st, &it.tree_wait_repo)).all(|k| used.contains(&k))
    } else {
        !has_room(st, &it.project, &machine) || !slots::free_on(st, &it.project, &machine, &it.id)
    };
    let on = if machine.is_empty() { THIS_MAC.to_string() } else { crate::machines::display_name(&machine) };
    let max = if machine.is_empty() { crate::desk::lands::AT_ONCE.1 } else { crate::desk::machine_pref::AT_ONCE.1 };
    full.then_some(crate::desk::StartFull { machine, on, n: n as u32, max })
}

/// What Start now says when it would go past the limit (#712).
pub(crate) fn start_full_words(f: &crate::desk::StartFull) -> String {
    if f.n == 0 {
        return format!("{} takes no new items: its items at once is 0. Raise that number in Desk settings to start it there, or let it wait", f.on);
    }
    format!("{} already has {} of this Desk's items working at once, the most it takes. Raise that number to start it now, or let it wait its turn", f.on, f.n)
}

/// Err when session `to` is on a machine, in a folder another open item's work is in (#679): both would commit in one
/// folder, and one's work would land under the other's name.
fn folder_free(st: &Store, id: &str, to: &str) -> Result<(), String> {
    if let Some((m, cwd)) = st.sessions.iter().find(|s| crate::desk::hub::core::desk::goes_by(st, s, to)).map(|s| (s.origin.machine.clone(), s.origin.cwd.clone())).filter(|(m, _)| !m.is_empty()) {
        let other = st.desk.items.iter().find(|i| i.id != id && matches!(i.state.as_str(), "working" | "finishing") && i.remote.as_ref().is_some_and(|r| r.machine == m && r.folder == cwd));
        if let Some(o) = other {
            return Err(format!(
                "Refused: {to} works in {cwd} on {}, where #{} is being worked, so #{id} wasn't routed: two items in one folder mix their work. Route it to new (it gets a copy of its own there), or wait until #{} is done.",
                crate::machines::display_name(&m),
                o.id,
                o.id
            ));
        }
    }
    Ok(())
}

/// The lead's `on:` and `in:` on a ROUTE of item `id` to `to`: where a new session for it starts, set on the item once
/// the route is made (Some: what to set; a route to new without `on:` starts it where you chose, else where the Desk's
/// sessions start; `on: this Mac` here). Your choice on the item wins, and a Desk's first item on a machine waits for
/// you: the lead asks you, then gives the folder there (`in:`). Err: why it's refused, as the lead is told.
/// `repo`: the repository it works in when that's another than the Desk's (#1182: this route's `repo:`, else the
/// item's): on a machine, the folder is that repository's clone there, never the Desk's.
#[allow(clippy::too_many_arguments)]
pub(crate) fn route_on(st: &Store, project: &str, id: &str, to: &str, on: Option<&str>, in_dir: Option<&str>, repo: Option<&crate::desk::InRepo>) -> Result<Option<Option<OnMachine>>, String> {
    let Some(it) = st.desk.item(id).filter(|i| i.project == project) else { return Ok(None) };
    let fresh = to.eq_ignore_ascii_case("new");
    let pick = it.start_on.as_deref();
    let pick_shown = |p: &str| if p.is_empty() { "this Mac".to_string() } else { crate::machines::display_name(p) };
    if !fresh {
        folder_free(st, id, to)?;
    }
    let Some(on) = on else {
        // To a session already at work: it has to be where you chose.
        if let (false, Some(p)) = (fresh, pick) {
            let there = st.sessions.iter().find(|s| crate::desk::hub::core::desk::goes_by(st, s, to)).map(|s| s.origin.machine.clone());
            if there.is_some_and(|m| m != p) {
                return Err(format!("Refused: the user chose to start #{id} on {}, and {to} isn't there, so #{id} wasn't routed. Route it to a session there, or to new.", pick_shown(p)));
            }
        }
        return Ok(fresh.then_some(None));
    };
    if !fresh {
        return Err(format!("Refused: on: starts a new session on a machine, so it goes with -> new. To give #{id} to a session already on a machine, route it to that session by name."));
    }
    let machines = crate::machines::list();
    let named = |m: &crate::machines::Machine| [m.name.clone(), m.label.clone(), crate::machines::short_name(&m.name)].iter().any(|n| !n.is_empty() && n.eq_ignore_ascii_case(on));
    let found = if this_mac(on) { None } else { machines.iter().find(|m| named(m)) };
    let target = found.map(|m| m.name.as_str()).unwrap_or("");
    if let Some(p) = pick.filter(|p| *p != target && (found.is_some() || this_mac(on))) {
        return Err(format!("Refused: the user chose to start #{id} on {}, so it wasn't routed elsewhere. Route it again without on:.", pick_shown(p)));
    }
    if this_mac(on) {
        return Ok(Some(Some(OnMachine::default())));
    }
    let Some(m) = found else {
        let known: Vec<String> = machines.iter().map(|m| crate::machines::display_name(&m.name)).collect();
        let known = if known.is_empty() { "none yet (the user adds one in + New → Machine)".to_string() } else { known.join(", ") };
        return Err(format!("Refused: Cue has no machine called {on}, so #{id} wasn't routed. Its machines: {known}. Route it again with one of them, or without on: to start it on this Mac."));
    };
    let shown = crate::machines::display_name(&m.name);
    let known = match repo {
        Some(r) => repo_folder_on(r, &m.name),
        None => desk_folder_on(st, project, &m.name),
    };
    let given = in_dir.map(|f| f.trim().trim_end_matches('/').to_string()).filter(|f| !f.is_empty());
    // Another repository with no clone known there (#1182): the lead names it; the Desk's own folder there is another
    // repository's.
    if let (Some(r), None, None) = (repo, &known, &given) {
        return Err(format!("Refused: #{id} works in {}, and Cue doesn't know where its clone is on {shown} (the Desk's folder there is another repository's), so #{id} wasn't routed. Route it again with | on: {shown} | in: <the folder of {}'s clone there>; if it isn't there yet, Cue downloads it into that folder first.", r.repo, r.project));
    }
    // The Desk's first item there: you're asked first, and you say where its clone is.
    if known.is_none() && given.is_none() {
        return Err(format!("Refused: this Desk hasn't used {shown} yet, so #{id} wasn't routed. Ask the user first (ASK: #{id} | Start it on {shown}, in <the folder of this repository's clone there>? If the project isn't there yet, Cue downloads it into that folder first. | Yes | No, this Mac). Once they say yes, route it again with | on: {shown} | in: <folder there>."));
    }
    let Some(folder) = given.or(known) else { unreachable!() };
    if !folder.starts_with('/') && !folder.starts_with('~') {
        return Err(format!("Refused: in: needs the folder's full path on the machine (it was {folder}), so #{id} wasn't routed."));
    }
    Ok(Some(Some(OnMachine { machine: m.name.clone(), folder })))
}
