//! How an item lands, worked out once (#1333, step 1 of docs/reviews/desk-settings-review.md): as it says DONE, from
//! its Desk's settings then, saved on it (`DeskItem::landing`) and shown on its page. Its landing's steps read that
//! answer (`Hub::item_landing`, `Hub::item_check`), never the Desk's setting as it is by then, so a change to the
//! settings applies to items that finish afterwards. An item that said DONE before answers were kept has none: its
//! steps read the Desk's setting now, as they always did.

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
    // Work on another machine lands there on its main line (desk/hub/landing/trees.rs `claim_tree`).
    let onto = if it.remote.is_some() { String::new() } else { crate::desk::lands::onto_of(&desk) };
    let machine = crate::desk::hub::landing::lands_on::lands_on(st, &it.project);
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
        words: String::new(),
        at_ms: now,
    };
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

/// What the item's page says of answer `a`: how it's checked, where it goes and what runs then, and the machine
/// when it isn't this Mac.
fn words(a: &Landing) -> String {
    let l = lands_of(a);
    let mut out = format!("{} {}", crate::desk::plain::check_line(&l), crate::desk::plain::goes_line(&l, &a.onto));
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

    /// Item `id`'s check: its saved answer's; with none, as `item_landing` says.
    pub(crate) fn item_check(&self, id: &str, project: &str, folder: &str, way: &str) -> Check {
        match self.read(|st| st.desk.item(id).and_then(|i| i.landing.clone())) {
            Some(a) => check_of(&a),
            None => crate::desk::lands::check_of_way(project, folder, way),
        }
    }

    /// Whether item `id`'s steps after landing update the app (the app's build, install and restart among them): its
    /// saved answer's; with none, Desk `project`'s setting now on the app's source, on `way`.
    pub(crate) fn item_updates_app(&self, id: &str, project: &str, way: &str) -> bool {
        match self.read(|st| st.desk.item(id).and_then(|i| i.landing.clone())) {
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
}
