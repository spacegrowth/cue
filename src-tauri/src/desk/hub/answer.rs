//! How an item lands, worked out once (#1333, step 1 of docs/reviews/desk-settings-review.md): as it says DONE, from
//! its Desk's settings then, saved on it (`DeskItem::landing`) and shown on its page. Its landing's steps read that
//! answer (`Hub::item_landing`, `Hub::item_check`), never the Desk's setting as it is by then, so a change to the
//! settings applies to items that finish afterwards, but for who merges an open pull request (`pr_how_now`, #2110).
//! An item that said DONE before answers were kept has none: its steps read the Desk's setting now, as they always did.
//!
//! This is the one door from landing to the Desk's settings (#1334, step 2 of the review): files under
//! desk/hub/landing/ never look a setting up themselves, nor name the main line, and `xtask check` fails the build if
//! one does. A step for an item that said DONE reads its answer (`item_*`, `*_in`); a step before any item has one
//! (making copies, placing work on machines, a whole Desk's batch or push) reads the Desk's setting now (`desk_*`).

use crate::desk::hub::prelude::*;
use crate::desk::lands::{Check, Lands, Place};
use crate::desk::{DeskItem, Landing};

/// The folder item `it`'s work goes into: its copy's repository (a copy of the add-on goes into the Cue it's built
/// into, #565), the repository it was routed to, its holder's folder here, else its Desk's (none for one on another
/// machine: a repository then, as the landing there reads it).
fn folder_of(st: &Store, it: &DeskItem) -> String {
    it.tree
        .as_ref()
        .map(|t| if t.addon_of.is_empty() { t.repo.clone() } else { t.addon_of.clone() })
        .or_else(|| it.in_repo.as_ref().map(|r| r.repo.clone()))
        .filter(|f| !f.is_empty())
        .unwrap_or_else(|| Some(crate::desk::hub::core::view::holder_folder(st, it)).filter(|f| !f.is_empty()).unwrap_or_else(|| crate::desk::hub::core::view::desk_folder(st, &it.project)))
}

/// Item `it`'s answer, from what Cue knows now (config is held in memory; the folder's facts are what Cue already
/// looked at, never the disk): safe under the store's lock. `now`: when (ms); `cue_seen`: its folder was just found on
/// disk to be the app's own source (`Hub::landing_settle`), whatever the facts looked at earlier say.
pub(crate) fn work_out(st: &Store, it: &DeskItem, now: u64, cue_seen: bool) -> Landing {
    let desk = crate::desk::hub::landing::other_repo::lands_project(it).to_string();
    let addon = it.tree.as_ref().is_some_and(|t| !t.addon_of.is_empty());
    let folder = folder_of(st, it);
    // The app's own source: as noted when its copy was made (its Tauri config looked at then), else the folder's facts.
    let app = cue_seen || addon || it.tree.as_ref().is_some_and(|t| t.card_tests) || crate::desk::lands::place_of(&folder) == Place::Cue;
    let place = if app { Place::Cue } else { crate::desk::lands::place_of(&folder) };
    let c = crate::config::load();
    let desk_set = crate::desk::lands::of_in(&c, &desk, place);
    let after = desk_set.for_way(&it.way);
    // A copy of the add-on is checked and landed in its own repository, as that repository's setting says; only what
    // runs after landing is the Cue's it's built into.
    let land_place = it.tree.as_ref().filter(|_| addon).map_or(place, |t| crate::desk::lands::place_of(&t.repo));
    let l = crate::desk::lands::of_in(&c, &desk, land_place).for_way(&it.way);
    let check = match crate::desk::lands::check_in_way(&c, &desk, land_place, &it.way) {
        Check::Steps(_) => "steps",
        Check::Repo => "repo",
        Check::Off => "off",
    };
    // Work on another machine lands here on the main line (desk/hub/landing/trees.rs `claim_tree`); on a Desk that
    // lands on another machine, on its branch for finished work there (#1746, lands_on.rs `landing_place_on`); by pull
    // request, into that branch wherever its holder is (#1841, remote_item.rs `remote_branch_by`).
    let machine = lands_on(st, &it.project);
    let onto = if it.remote.is_some() && machine.is_empty() && !crate::desk::lands::by_pr(l.how) { String::new() } else { crate::desk::lands::onto_of(&desk) };
    let updates_app = Some(crate::desk::lands::of_in(&c, &desk, Place::Cue).for_way(&it.way).updates_app());
    let mut a = Landing {
        desk,
        app,
        place: place.key().into(),
        at: l.at.into(),
        how: l.how.into(),
        onto,
        machine,
        way: desk_set.way_named(&it.way).to_string(),
        check: check.into(),
        check_steps: l.check_steps.clone(),
        after_steps: after.after_steps.clone(),
        after_when: after.after_when.into(),
        push: l.push.into(),
        check_first: l.check_first,
        updates_app,
        words: String::new(),
        at_ms: now,
    };
    // GitHub's merge queue (#1541): no steps after it here, and none of a check that doesn't run here (lands.rs
    // settle_ways), whatever steps are saved.
    if a.how == "merge_queue" {
        a.after_steps.clear();
        if a.check != "steps" {
            a.check_steps.clear();
        }
    }
    a.words = words(&a);
    a
}

/// Item `id`'s answer worked out now (`now`, ms) and saved on it, as it says DONE.
pub(crate) fn save_on(st: &mut Store, id: &str, now: u64) {
    let Some(a) = st.desk.item(id).map(|it| work_out(st, it, now, false)) else { return };
    if let Some(it) = st.desk.item_mut(id) {
        it.landing = Some(a);
    }
}

/// Answer `a` as the Desk's setting it was: the parts it saved, the check and steps after landing of the way it
/// lands by, that way only.
pub(crate) fn lands_of(a: &Landing) -> Lands {
    let mut l = crate::desk::lands::defaults(Place::of_key(&a.place));
    for (part, key) in [("where", &a.at), ("how", &a.how), ("after_when", &a.after_when), ("push", &a.push)] {
        l.set_named(part, key);
    }
    (l.check, l.check_steps) = if a.check_steps.is_empty() { ("none", vec![]) } else { ("command", a.check_steps.clone()) };
    (l.after, l.after_steps) = if a.after_steps.is_empty() { ("nothing", vec![]) } else { ("command", a.after_steps.clone()) };
    (l.ways, l.way_name, l.way_default) = (vec![], a.way.clone(), a.way.clone());
    l.check_first = a.check_first;
    l
}

/// Answer `a`'s check.
pub(crate) fn check_of(a: &Landing) -> Check {
    match a.check.as_str() {
        "steps" if !a.check_steps.is_empty() => Check::Steps(a.check_steps.clone()),
        "repo" => Check::Repo,
        _ => Check::Off,
    }
}

/// What the item's page says of answer `a`: how it's checked, that it waits for you before it lands (#1483), where it
/// goes and what runs then, and the machine when it isn't this Mac.
pub(crate) fn words(a: &Landing) -> String {
    let l = lands_of(a);
    let first = if a.check_first { " It waits for you: you check it before it lands." } else { "" };
    let mut out = format!("{}{first} {}", crate::desk::plain::check_line(&l), crate::desk::plain::goes_line(&l, &a.onto));
    if !a.machine.is_empty() {
        out.push_str(&format!(" On {}.", crate::machines::display_name(&a.machine)));
    }
    out
}

impl Hub {
    /// Item `id`'s answer worked out now and saved on it (its DONE, or a retry): what its landing reads from here on.
    pub(crate) fn landing_work_out(&self, id: &str) {
        let now = now_ms();
        self.write(|st| save_on(st, id, now));
        self.landing_settle(id);
    }

    /// Item `id`'s answer, worked out under the store's lock from the folder's facts Cue had then, made sure of now
    /// with no lock held (its finishing begins here): a folder the facts don't know as the app's own source, found on
    /// disk to be it, is worked out again as that, at the moment it was.
    pub(crate) fn landing_settle(&self, id: &str) {
        // Only a folder on this Mac: one on another machine is never looked at here.
        let here = |i: &DeskItem| i.remote.is_none() && i.on_machine.as_ref().is_none_or(|m| m.machine.is_empty());
        let Some((folder, at)) = self.read(|st| st.desk.item(id).filter(|i| here(i)).and_then(|i| i.landing.as_ref().filter(|a| !a.app).map(|a| (folder_of(st, i), a.at_ms)))) else { return };
        if folder.is_empty() || !crate::desk::hub::lead::checks::builds_this_cue(&folder) {
            return;
        }
        self.write(|st| {
            let Some(a) = st.desk.item(id).map(|it| work_out(st, it, at, true)) else { return };
            if let Some(it) = st.desk.item_mut(id) {
                it.landing = Some(a);
            }
        });
    }

    /// How item `id` lands: its saved answer; with none (said DONE before answers were kept), Desk `project`'s
    /// setting now for `folder`, on `way`.
    pub(crate) fn item_landing(&self, id: &str, project: &str, folder: &str, way: &str) -> Lands {
        match self.read(|st| st.desk.item(id).and_then(|i| i.landing.clone())) {
            Some(a) => lands_of(&a),
            None => crate::desk::lands::lands_of_way(project, folder, way),
        }
    }

    /// Who merges item `id`'s open pull request, its saved answer saying `saved` (#2110): between a person ("pr") and
    /// Cue once its checks pass ("pr_auto"), the setting now of the Desk whose settings it lands by, so a change covers
    /// pull requests already in review, both ways; any other answer, or a Desk now set to land another way, `saved`.
    /// The rest of its answer (its way, its check, its steps after landing) stays as saved.
    pub(crate) fn pr_how_now(&self, id: &str, saved: &'static str) -> &'static str {
        if !matches!(saved, "pr" | "pr_auto") {
            return saved;
        }
        let Some((desk, place)) = self.read(|st| st.desk.item(id).and_then(|i| i.landing.as_ref().map(|a| (a.desk.clone(), a.place.clone())))) else { return saved };
        match crate::desk::lands::of_in(&crate::config::load(), &desk, Place::of_key(&place)).how {
            now @ ("pr" | "pr_auto") => now,
            _ => saved,
        }
    }

    /// Item `id`'s check: its saved answer's; with none, as `item_landing` says.
    pub(crate) fn item_check(&self, id: &str, project: &str, folder: &str, way: &str) -> Check {
        match self.read(|st| st.desk.item(id).and_then(|i| i.landing.clone())) {
            Some(a) => check_of(&a),
            None => crate::desk::lands::check_of_way(project, folder, way),
        }
    }

    /// Whether you check item `id` before it lands (#1483): its saved answer's; with none, as `item_landing` says.
    /// Read by the landing's wait for your Looks right (desk/hub/landing/try_first.rs).
    pub(crate) fn item_check_first(&self, id: &str, project: &str, folder: &str, way: &str) -> bool {
        match self.read(|st| st.desk.item(id).and_then(|i| i.landing.as_ref().map(|a| a.check_first))) {
            Some(first) => first,
            None => crate::desk::lands::lands_of_way(project, folder, way).check_first,
        }
    }

    /// Whether item `id`'s steps after landing update the app (the app's build, install and restart among them), its
    /// work landed in the app's own source (the caller looked on disk): its saved answer's; with none, Desk
    /// `project`'s setting now on the app's source, on `way`.
    pub(crate) fn item_updates_app(&self, id: &str, project: &str, way: &str) -> bool {
        match self.read(|st| st.desk.item(id).and_then(|i| i.landing.clone())) {
            Some(Landing { updates_app: Some(u), .. }) => u,
            Some(a) => a.app && lands_of(&a).updates_app(),
            None => crate::desk::lands::app_source_lands(project).for_way(way).updates_app(),
        }
    }

    /// The line item `id` lands on ("" for main): its saved answer's; with none, Desk `project`'s now.
    pub(crate) fn item_onto(&self, id: &str, project: &str) -> String {
        match self.read(|st| st.desk.item(id).and_then(|i| i.landing.as_ref().map(|a| a.onto.clone()))) {
            Some(onto) => onto,
            None => crate::desk::lands::onto_of(project),
        }
    }

    /// The machine item `id` lands on ("" for this Mac): its saved answer's; with none, Desk `project`'s now.
    pub(crate) fn item_machine(&self, id: &str, project: &str) -> String {
        self.read(|st| st.desk.item(id).map_or_else(|| lands_on(st, project), |i| machine_in(st, i)))
    }

    /// Where item `id` of Desk `desk` lands: the machine its answer names, the project's folder there and its main line.
    pub(crate) fn item_landing_place(&self, id: &str, desk: &str) -> Result<crate::desk::hub::landing::lands_on::Place, String> {
        let machine = self.item_machine(id, desk);
        self.landing_place_on(desk, &machine)
    }
}

/// Item `it`'s answer as the Desk's setting it was (`lands_of`); with none, its Desk's setting now for `folder` on its
/// way, from what's known of the folder (never a wait): safe under the store's lock.
pub(crate) fn lands_in(it: &DeskItem, folder: &str) -> Lands {
    match &it.landing {
        Some(a) => lands_of(a),
        None => crate::desk::lands::lands_known(crate::desk::hub::landing::other_repo::lands_project(it), folder).for_way(&it.way),
    }
}

/// `lands_in`, a folder not looked at yet looked at first (a short wait, once): call with no lock held.
pub(crate) fn lands_for(it: &DeskItem, folder: &str) -> Lands {
    if it.landing.is_none() {
        crate::logs::repos::first_look(folder);
    }
    lands_in(it, folder)
}

/// The line item `it` lands on ("" for main): its answer's; with none, its Desk's branch for finished work now.
pub(crate) fn onto_in(it: &DeskItem) -> String {
    match &it.landing {
        Some(a) => a.onto.clone(),
        None => crate::desk::lands::onto_of(crate::desk::hub::landing::other_repo::lands_project(it)),
    }
}

/// The machine item `it` lands on ("" for this Mac): its answer's; with none, its Desk's now.
pub(crate) fn machine_in(st: &Store, it: &DeskItem) -> String {
    match &it.landing {
        Some(a) => a.machine.clone(),
        None => lands_on(st, &it.project),
    }
}

// Before an item has its answer (its copy made, its machine picked), or for a whole Desk at once (a batch of steps,
// a push, the full test run): the Desk's setting as it is now.

/// The machine Desk `desk`'s work lands on now ("" for this Mac): yours, when it's still one Cue has, else its folder's.
pub(crate) fn lands_on(st: &Store, desk: &str) -> String {
    let picked = crate::desk::machine_pref::of(desk).lands_on.filter(|m| m.is_empty() || crate::machines::get(m).is_some());
    picked.unwrap_or_else(|| crate::desk::hub::landing::lands_on::default_lands_on(st, desk))
}

/// How Desk `project`'s work lands now, its items in `folder` (`lands::lands_of`: may wait a moment on a folder not
/// looked at yet, so no lock held).
pub(crate) fn desk_lands(project: &str, folder: &str) -> Lands {
    crate::desk::lands::lands_of(project, folder)
}

/// `desk_lands` from what's known of `folder` now, never waiting: under the store's lock.
pub(crate) fn desk_lands_known(project: &str, folder: &str) -> Lands {
    crate::desk::lands::lands_known(project, folder)
}

/// `desk_lands` as an item on `way` would land by it.
pub(crate) fn desk_lands_way(project: &str, folder: &str, way: &str) -> Lands {
    crate::desk::lands::lands_of_way(project, folder, way)
}

/// What Desk `project`'s sessions test, an item working in `folder` (`cue`: a copy of the app's own source).
pub(crate) fn desk_tests(project: &str, folder: &str, cue: bool) -> &'static str {
    crate::desk::lands::tests_of(project, folder, cue)
}

/// Desk `project`'s branch for finished work now ("" for main): where a new copy is cut from.
pub(crate) fn desk_onto(project: &str) -> String {
    crate::desk::lands::onto_of(project)
}

/// The machine Desk `project`'s full test run goes on ("" for this one).
pub(crate) fn desk_full_run_on(project: &str) -> String {
    crate::desk::lands::full_run_on(project)
}

/// Desk `desk`'s machines as set now: where its items start, how many at once there, its folders on each.
pub(crate) fn desk_machines(desk: &str) -> crate::desk::machine_pref::Pref {
    crate::desk::machine_pref::of(desk)
}
