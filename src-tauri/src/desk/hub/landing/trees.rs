//! Each item in its own copy, landed as one squash (docs/desk-landing-design.md, step 6). As an item's holder starts
//! on it, Cue makes it a copy of its repository: a git worktree in `<main checkout>/.claude/worktrees/desk-<n>` on a
//! branch of its own (`desk/<item>`) from the main line, and tells the holder to work there. A repository has three
//! such copies at most; an item past that is queued until one is free. Cue's own repository's copies share its
//! `node_modules` and one build folder (`.claude/worktrees/desk-target`), so a build in one warms the others.
//!
//! At the item's DONE it joins the landing line, which lands one item at a time, oldest DONE first: everything in
//! its copy (committed there or not) is squashed into one commit on top of the main line, brought up to the main
//! line when it moved (a clash goes back to its holder), word-checked, and checked (the repository's check, when it
//! has one: Cue's loads its window from a clean copy). Only then is the main checkout's branch moved to it, a
//! fast-forward, never forced. The copy is removed once it landed. A dropped item's copy with work in it is kept
//! (moved to `kept-<item>`, its branch kept) and listed on its Desk; one with none is removed.
//!
//! Only an item whose holder works here in a repository's main checkout, on a branch, gets a copy: a session on
//! another machine, in a folder that isn't a repository, or already in a worktree of its own keeps working where it
//! is, and lands as before (desk/hub/landing/finish.rs). An item whose copy has nothing in it at DONE (its holder worked in
//! the main checkout after all) lands as before too.

use crate::desk::hub::core::desk::Effects;
use crate::desk::hub::landing::git::{git, git_said, word_in};
use crate::desk::hub::landing::finish::Claim;
use crate::desk::hub::landing::main_line::{in_progress, main_checkout};
use crate::desk::hub::landing::tree_files::*;
use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, ItemTree, KeptTree};

/// Where a repository's copies are, under its main checkout.
pub(crate) const TREES: &str = ".claude/worktrees";

/// The questions landing can stop on.
pub(crate) const CHECK_FAILED: &str = "Its check failed";

/// What an item waits in the landing line on while its session is mid-turn in its copy (#1369).
pub(crate) const AT_WORK: &str = "Its session is at work in its copy: it lands once that turn ends";
/// What an item waits on when its copy's files changed while it was landing: squashed again, with them.
pub(crate) const FILES_CHANGED: &str = "Its files changed as it was landing: it's squashed again";

/// What a holder is told of its item's copy; `tests`, its Desk's Tests setting (desk/lands.rs).
pub(crate) fn tree_line(t: &ItemTree, tests: &str) -> String {
    if t.keep {
        return crate::desk::hub::landing::named_copy::named_line(t);
    }
    if t.in_place {
        let line = if t.main_line.is_empty() { "the main line" } else { t.main_line.as_str() };
        return format!(
            "Work on its own branch {} in the project's own folder: {}. Cue put the folder on that branch for this item. \
             Change files only there, make no worktree of your own, don't switch branches, and don't merge \
             or push: at your DONE, Cue lands everything on it on {line} as one commit and puts the folder back on {line}.",
            t.branch, t.path
        ) + t.card_tests_line(tests);
    }
    format!(
        "Work in its own copy of the repository: {} (branch {}). Change files only there, never in the main checkout \
         or another folder, make no worktree of your own, stay on that branch, and don't merge or push: at your DONE, Cue lands \
         everything in it on {} as one commit. Cue stops an edit or git command outside it.",
        t.path, t.branch, if t.onto.is_empty() { "the main line".to_string() } else { format!("{} (never on main)", t.onto) }
    ) + t.card_tests_line(tests)
}

/// How a turn in the landing line went.
pub(super) enum Landed {
    /// On the main line, or stopped on a question: the line goes on.
    Done,
    /// Waits (the main checkout busy): the next item in the line goes first; the tick tries this one again.
    Wait,
    /// Waits for a hold another Desk took on files it changed (desk/hold_check.rs): the next goes first; tried again
    /// as soon as another item lands (the hold may have ended with it), or on the tick.
    Held,
}

impl Hub {
    /// Copies for `fx`'s items that just went to work: each item at work with a holder here gets its copy, its
    /// holder's message saying where it is. An item whose repository's copies are all in use is queued for one
    /// instead (its message held till then). Run as the Desk's changes are saved (desk/hub/core/desk.rs `desk_done`).
    pub(crate) fn desk_trees(&self, fx: &mut Effects) {
        // Dropped items' copies first: one with work is kept before its slot can go to another item.
        for it in std::mem::take(&mut fx.trees_gone) {
            self.desk_tree_dropped(it);
        }
        // Holders on another machine: told to work on a branch of their own there (desk/hub/landing/remote_item.rs).
        self.desk_remote_starts(fx);
        if fx.items.is_empty() {
            return;
        }
        let wanted = self.desk_trees_wanted(fx);
        for (id, folder, to, at_once, in_place) in wanted {
            let Some(main) = tree_repo(&folder) else { continue };
            // On a branch in the folder itself: switched there holding the landing line's claim, and never while the
            // folder is on another item's branch (one let go of that Cue couldn't put back yet). It waits for it then.
            let (guard, busy) = if in_place {
                match Claim::landing(self) {
                    Ok(g) => (g, crate::desk::hub::landing::in_place::folder_busy(self, &main)),
                    Err(()) => (None, true),
                }
            } else {
                (None, false)
            };
            let claimed = self.write(|st| claim_tree(st, &id, &main, at_once, in_place, busy));
            self.desk_tree_back(fx, &id, &to, &claimed);
            self.desk_tree_placed(fx, &id, &to, claimed);
            drop(guard);
        }
    }

    /// (item, the holder's folder, whom its message goes to, how many of its project's items have copies at once,
    /// whether it works on a branch in the project's own folder instead: one at a time). A project set to the shared
    /// folder, or to commit its work yourself, gets none (desk/lands.rs). One the lead gave a copy of another
    /// repository (COPY, #557) gets that, wherever its holder works.
    fn desk_trees_wanted(&self, fx: &Effects) -> Vec<(String, String, String, u32, bool)> {
        // (item, its project, the folder that decides, whom its message goes to, whether the lead gave it a copy). Read
        // under the store's lock; how each project lands is read after, with it let go (the folder may need a look).
        let asked: Vec<(String, String, String, String, bool)> = self.read(|st| {
            fx.items
                .iter()
                .filter_map(|id| {
                    // Work that lands on another machine (#1020) is set up there, as a machine's is.
                    let it = st.desk.item(id).filter(|i| i.state == "working" && i.tree.is_none() && i.remote.is_none())?;
                    let h = it.holder.as_ref()?;
                    let s = st.sessions.get(h.to()).filter(|s| s.origin.machine.is_empty() && !s.origin.cwd.is_empty())?;
                    // No code at all (its "done when" says so: a plan, a doc, mocks): no copy, nor a wait for one; it
                    // works where its holder is (#543). A copy the lead gave still goes.
                    if it.copy_on.is_none() && it.in_repo.is_none() && crate::desk::hub::landing::unlanded::rules_out_code(&it.done_when) {
                        return None;
                    }
                    // Routed to another repository (#635): a copy of it, by its project's settings, wherever its holder works.
                    Some(match (&it.copy_on, &it.in_repo) {
                        (Some(c), _) => (id.clone(), it.project.clone(), c.repo.clone(), h.to().to_string(), true),
                        (None, Some(r)) => (id.clone(), r.project.clone(), r.repo.clone(), h.to().to_string(), true),
                        (None, None) => (id.clone(), it.project.clone(), s.origin.cwd.clone(), h.to().to_string(), false),
                    })
                })
                .collect()
        });
        asked
            .into_iter()
            .filter_map(|(id, project, folder, to, given)| {
                let l = crate::desk::hub::answer::desk_lands(&project, &folder);
                if given {
                    return Some((id, folder, to, l.at_once.max(1), false));
                }
                match l.at {
                    "copy" => Some((id, folder, to, l.at_once, false)),
                    "branch" => Some((id, folder, to, 1, true)),
                    _ => None,
                }
            })
            .collect()
    }

    /// Going now (a copy, or none needed): your Send back kept while it waited goes with its message (#396).
    fn desk_tree_back(&self, fx: &mut Effects, id: &str, to: &str, claimed: &Option<Option<ItemTree>>) {
        if !matches!(claimed, Some(None)) {
            let back = self.write(|st| st.desk.item_mut(id).map(|i| std::mem::take(&mut i.back_waiting)).unwrap_or_default());
            if !back.is_empty() {
                match fx.sends.iter_mut().find(|(s, text, _)| *s == to && names_item(text, id)) {
                    Some((_, text, _)) => {
                        text.push_str("\n\n");
                        text.push_str(&back);
                    }
                    None => fx.sends.push(crate::desk::hub::core::desk::kinded((to.to_string(), back), crate::sessions::Kind::Route)),
                }
            }
        }
    }

    /// Item `id` as its claim went: its message waits for a copy, or says where its copy is.
    fn desk_tree_placed(&self, fx: &mut Effects, id: &str, to: &str, claimed: Option<Option<ItemTree>>) {
        match claimed {
            None => {}
            // None free: its message waits for its copy. The item's own words go then (`desk_trees_free`), and your
            // Send back's message with them: kept on it, as only it has your words (#396).
            Some(None) => {
                // Your words (a Send back, a question) and the lead's notes go now all the same (#567): its holder reads
                // them while it waits, told not to change files yet, and the lead hears your words at once.
                let now_ones = self.write(|st| words_now(st, fx, id, to));
                fx.sends.retain(|(s, text, _)| !(*s == to && names_item(text, id)) || now_ones.contains(text));
                let backs: Vec<String> = fx.backs.iter().filter(|(b, _)| *b == id).map(|(_, m)| m.clone()).collect();
                if !backs.is_empty() {
                    self.write(|st| {
                        if let Some(i) = st.desk.item_mut(id) {
                            i.back_waiting = std::iter::once(std::mem::take(&mut i.back_waiting)).chain(backs).filter(|m| !m.is_empty()).collect::<Vec<_>>().join("\n\n");
                        }
                    });
                }
            }
            Some(Some(t)) => self.desk_tree_made(fx, id, to, t),
        }
    }

    /// Item `id` claimed copy `t`: made (or its kept copy moved in, #608), and its holder's message says where; or,
    /// when that fails, it works in the shared folder, told so when the copy was asked for or held its work.
    fn desk_tree_made(&self, fx: &mut Effects, id: &str, to: &str, mut t: ItemTree) {
        // Picked up again (#608): its kept copy moves into the slot, on its own branch.
        let kept = self.read(|st| st.desk.item(id).and_then(|i| i.kept_copy.clone()));
        // Moved from another machine (#598): a plain copy starts from the work last pushed from there.
        let moved = if kept.is_none() && !t.in_place && !t.keep { self.write(|st| st.desk.item_mut(id).and_then(|i| i.pushed_before.take())) } else { None };
        let made = match &kept {
            // On a branch in the project's own folder: never a worktree moved there; its branch starts from the kept
            // copy's work instead (in_place.rs).
            _ if t.in_place => crate::desk::hub::landing::in_place::prepare_in_place_for(&mut t, id, kept.as_ref()),
            Some(k) => {
                t.branch = k.branch.clone();
                from_kept(&t, k)
            }
            None => {
                // Cut from its Desk's branch (#1190): that branch read from its remote first (#1222).
                if !t.onto.is_empty() && !t.keep {
                    self.fetch_line(&t.repo, &t.onto);
                }
                prepare(&mut t, id)
            }
        };
        match made {
            Ok((base, path)) => {
                // The copy the lead asked for (COPY): it hears it's made, as it hears when it can't be (#1126).
                if t.keep {
                    self.desk_tell_lead(fx, id, format!("Desk item #{id}: its copy of {} on branch {} is ready at {path}; its holder is told to work there.", t.repo, t.branch));
                }
                self.desk_tree_ready(fx, id, to, t, path, base, kept.is_some(), moved)
            }
            Err(e) => self.desk_tree_failed(fx, id, to, &t, kept.is_some(), &e),
        }
    }

    /// Item `id`'s copy `t` made at `path` from `base` (its kept copy moved back in, when `kept`; `moved`, its work
    /// pushed from another machine, carried in, #598): saved on the item, and its holder's message says where.
    #[allow(clippy::too_many_arguments)]
    fn desk_tree_ready(&self, fx: &mut Effects, id: &str, to: &str, mut t: ItemTree, path: String, base: String, kept: bool, moved: Option<crate::desk::RemoteWork>) {
        t.path = path;
        t.card_tests = crate::desk::hub::lead::checks::builds_this_cue(&t.repo);
        if t.in_place {
            t.main_line = crate::desk::hub::landing::in_place::recorded(&t.repo).map(|(_, m)| m).unwrap_or_default();
        }
        let (base, carried) = match &moved {
            Some(from) => {
                let (b, words) = crate::desk::hub::landing::remote_item::carry_moved(&t.repo, &t.path, &base, from, id);
                (b, Some(words))
            }
            None => (base, None),
        };
        // Its kept copy is its copy again: off the Kept copies list (one kept as it landed is listed, #1369).
        if kept {
            crate::db::desk_drop_kept(id);
            self.write(|st| st.desk.kept.retain(|x| x.id != id));
        }
        let it = self.write(|st| {
            let i = st.desk.item_mut(id)?;
            i.kept_copy = None;
            if let Some(it) = i.tree.as_mut() {
                (it.base, it.path, it.branch, it.main_line, it.card_tests) = (base.clone(), t.path.clone(), t.branch.clone(), t.main_line.clone(), t.card_tests);
                it.from_remote = t.from_remote;
            }
            Some(i.clone())
        });
        // Its sessions kept with the folder's record, for a let-go after it's gone from the Desk (in_place.rs).
        if let Some(it) = it.as_ref().filter(|_| t.in_place) {
            crate::desk::hub::landing::in_place::save_owners(&t.repo, it);
        }
        let tests = it.as_ref().map_or("all", |i| crate::desk::hub::answer::desk_tests(&i.project, &t.repo, t.card_tests));
        let mut line = tree_line(&t, tests);
        if kept {
            line.push_str(" It holds this item's work from before it was dropped: read it first (git status, git log).");
        }
        if let Some(w) = carried {
            line.push(' ');
            line.push_str(&w);
        }
        let mut told = false;
        for (_, text, _) in fx.sends.iter_mut().filter(|(s, text, _)| *s == to && names_item(text, id)) {
            told = true;
            if !text.contains(&t.path) {
                text.push('\n');
                text.push_str(&line);
            }
        }
        // Already at work with no message on it now (one an older Cue left at work in the main folder, given its copy
        // by START or COPY FIRST): told all the same, or it goes on changing the main folder (#653).
        if !told {
            let title = it.as_ref().map(|i| i.title.clone()).unwrap_or_default();
            fx.sends.push(crate::desk::hub::core::desk::kinded((to.to_string(), format!("Desk item #{id} ({title}): a copy of its repository is yours now. Move any work you've done for it so far into it, then carry on there.\n{line}")), crate::sessions::Kind::Route));
        }
    }

    /// `words` to the lead of item `id`'s Desk, when it has one.
    fn desk_tell_lead(&self, fx: &mut Effects, id: &str, words: String) {
        if let Some(lead) = self.read(|st| st.desk.item(id).and_then(|i| st.desk.lead_sid(&i.project)).map(str::to_string)) {
            fx.sends.push(crate::desk::hub::core::desk::kinded((lead, words), crate::sessions::Kind::Route));
        }
    }

    /// Item `id`'s copy `t` couldn't be made (`e`): its holder works in the shared folder; told so, with its lead,
    /// when the copy was asked for, held its work (`kept`), or was its folder's own branch.
    fn desk_tree_failed(&self, fx: &mut Effects, id: &str, to: &str, t: &ItemTree, kept: bool, e: &str) {
        // Its holder works in the shared folder, as before.
        eprintln!("cue: desk: couldn't make #{id} its own copy: {e}");
        // One the lead asked for (COPY, #557), or its kept copy (#608): it and the holder are told, so the
        // work isn't done elsewhere unknowingly.
        if t.in_place {
            let words = format!("Desk item #{id}: Cue couldn't put {} on its own branch {}: {e}. It works in that folder as it is, on the branch it's on, and lands as a shared folder item does.", t.repo, t.branch);
            // In its holder's message on it, as where its branch is would be.
            match fx.sends.iter_mut().find(|(s, text, _)| *s == to && names_item(text, id)) {
                Some((_, text, _)) => {
                    text.push('\n');
                    text.push_str(&words);
                }
                None => fx.sends.push(crate::desk::hub::core::desk::kinded((to.to_string(), words.clone()), crate::sessions::Kind::Route)),
            }
            if let Some(lead) = self.read(|st| st.desk.item(id).and_then(|i| st.desk.lead_sid(&i.project)).map(str::to_string)) {
                fx.sends.push(crate::desk::hub::core::desk::kinded((lead, words), crate::sessions::Kind::Route));
            }
        } else if t.keep || kept || self.read(|st| st.desk.item(id).is_some_and(|i| i.in_repo.is_some())) {
            // Routed to another repository (#1126) too: its holder starts in that repository's main checkout, which
            // it mustn't change.
            let what = if kept { "move its kept copy back" } else { "make its copy" };
            let words = format!("Desk item #{id}: Cue couldn't {what} of {} on branch {}: {e}. Say where to work before changing files.", t.repo, t.branch);
            fx.sends.push(crate::desk::hub::core::desk::kinded((to.to_string(), words.clone()), crate::sessions::Kind::Route));
            if let Some(lead) = self.read(|st| st.desk.item(id).and_then(|i| st.desk.lead_sid(&i.project)).map(str::to_string)) {
                fx.sends.push(crate::desk::hub::core::desk::kinded((lead, words), crate::sessions::Kind::Route));
            }
        }
        // Not in line again: a copy that can't be made would be tried at every free one (#566). Nor queued for one,
        // nor given one past the count, at its next claim: it stays at work where its holder is (#653).
        self.write(|st| {
            if let Some(i) = st.desk.item_mut(id) {
                (i.tree, i.no_copy_wait, i.copy_failed) = (None, false, true);
            }
        });
    }

    /// A dropped item's copy: kept and listed when it has work in it, else removed (its slot free for the next).
    /// Only its own folder: one another item's copy is in now (a record left pointing there) is left alone, and so is
    /// its branch, which may hold its work (#558).
    fn desk_tree_dropped(&self, it: DeskItem) {
        // Picked up again (#608) and dropped before its kept copy moved back: listed as kept again, as it was.
        if let Some(mut k) = it.kept_copy.clone().filter(|_| it.tree.is_none()) {
            (k.at, k.item) = (now_ms(), Some(Box::new(DeskItem { state: "dropped".into(), kept_copy: None, ..it.clone() })));
            crate::db::desk_put_kept(&k);
            self.write(|st| {
                st.desk.kept.retain(|x| x.id != k.id);
                st.desk.kept.push(k);
            });
            return;
        }
        let Some(t) = it.tree.clone() else { return };
        // On a branch in the project's own folder: the folder back on the main line, its work kept on the branch.
        // Unless another session's changes are there too: then it stays, the lead told (in_place.rs).
        if t.in_place {
            if self.desk_in_place_let_go(&t.repo, &t.branch, Some(&it)) {
                let _ = self.desk_trees_free(&t.repo);
            }
            return;
        }
        let copies = self.read(|st| other_copies(&st.desk.items, &it.id));
        if let Some(why) = not_its_own(&copies, &t) {
            eprintln!("cue: desk: #{}'s copy record pointed at {}, left as it is: {why}", it.id, t.path);
        } else if t.keep {
            // A branch the lead named (#557): its work stays on it, the copy goes.
            self.desk_named_dropped(&it.id, &it.title, &t);
        } else if has_work(&t) {
            self.desk_keep_copy(&it, &t, "dropped");
        } else {
            remove(&t);
        }
        let _ = self.desk_trees_free(&t.repo);
    }

    /// Item `it`'s copy `t` set aside with its work, committed or not: moved to `kept-<id>` and listed under Kept
    /// copies, the item as it was then (`state`) on it. The kept copy, as listed.
    fn desk_keep_copy(&self, it: &DeskItem, t: &ItemTree, state: &str) -> KeptTree {
        let to = format!("{}/{TREES}/kept-{}", t.repo, it.id);
        unlink_shared(&t.path);
        let moved = git_said("", &t.repo, &[], &["worktree", "move", &t.path, &to]);
        let path = if moved.is_ok() { to } else { t.path.clone() };
        if let Err(e) = moved {
            eprintln!("cue: desk: #{}'s copy stays at {}: {e}", it.id, t.path);
        }
        // Fetched from another machine: its work is in the kept copy now.
        let _ = git("", &t.repo, &[], &["update-ref", "-d", &format!("refs/cue/remote/{}", it.id)]);
        let k = KeptTree { id: it.id.clone(), title: it.title.clone(), project: it.project.clone(), repo: t.repo.clone(), path, branch: t.branch.clone(), at: now_ms(), base: t.base.clone(), item: Some(Box::new(DeskItem { state: state.into(), tree: None, kept_copy: None, ..it.clone() })) };
        crate::db::desk_put_kept(&k);
        let listed = k.clone();
        self.write(|st| {
            st.desk.kept.retain(|x| x.id != k.id);
            st.desk.kept.push(k);
        });
        listed
    }

    /// Whether item `id`'s session is in the middle of a turn (#1369): its copy may be changing under a landing, which
    /// would take half its edits and remove the rest with the copy. Not an item on another machine: its copy here is
    /// Cue's own, fetched.
    pub(crate) fn desk_copy_in_use(&self, id: &str) -> bool {
        self.read(|st| st.desk.item(id).filter(|i| i.remote.is_none()).and_then(|i| i.holder.as_ref()).and_then(|h| st.sessions.get(h.to())).is_some_and(|s| s.state == "working"))
    }

    /// Item `id`'s copy `t`, landed as `work`, gone on from there as it landed (#1369): its session at work in it, or
    /// its files changed since. It waits in the line, and lands again with them once that turn is over.
    pub(crate) fn land_went_on(&self, id: &str, t: &ItemTree, work: &str) -> Option<Landed> {
        if self.desk_copy_in_use(id) {
            return Some(self.land_wait(id, AT_WORK));
        }
        (snapshot(&t.path).as_deref() != Some(work)).then(|| self.land_wait(id, FILES_CHANGED))
    }

    /// Landed item `id`'s copy `t` let go of: removed, unless its session went on in it after all (#1369), at work in
    /// it now or its files past what landed (`t.landed_work`). Then it's never removed: set aside as the item's kept
    /// copy, its edits as they are, which moves back in when the item gets a copy again. That kept copy.
    pub(crate) fn landed_copy_gone(&self, id: &str, t: &ItemTree) -> Option<KeptTree> {
        let changed = || !t.landed_work.is_empty() && snapshot(&t.path).as_deref() != Some(t.landed_work.as_str());
        let went_on = !t.in_place && !crate::desk::hub::landing::main_line::same_dir(&t.path, &t.repo) && std::path::Path::new(&t.path).exists() && (self.desk_copy_in_use(id) || changed());
        let it = self.read(|st| st.desk.item(id).cloned()).filter(|_| went_on);
        let Some(it) = it else {
            remove(t);
            return None;
        };
        eprintln!("cue: desk: #{id} landed, but its copy at {} went on past it: kept, not removed", t.path);
        Some(KeptTree { item: None, ..self.desk_keep_copy(&it, t, &it.state) })
    }

    /// Removes a dropped item's kept copy and its branch, and takes it off the list.
    pub(crate) fn desk_kept_remove(&self, id: &str) -> Result<(), String> {
        let k = self.read(|st| st.desk.kept.iter().find(|k| k.id == id).cloned()).ok_or("no such kept copy")?;
        let t = ItemTree { repo: k.repo.clone(), path: k.path.clone(), branch: k.branch.clone(), ..Default::default() };
        // Its folder is another item's copy now (#558): only its branch goes (git keeps one checked out there).
        let copies = self.read(|st| other_copies(&st.desk.items, id));
        match not_its_own(&copies, &t) {
            Some(why) => {
                eprintln!("cue: desk: #{id}'s kept copy at {} left as it is: {why}", t.path);
                let _ = git("", &t.repo, &[], &["branch", "-q", "-D", &t.branch]);
            }
            None => remove(&t),
        }
        crate::db::desk_drop_kept(id);
        self.write(|st| st.desk.kept.retain(|x| x.id != id));
        self.changed();
        Ok(())
    }

    /// One of `repo`'s copies is free: the top one you dragged up (#387), else the item queued longest for one, starts in it. Whether one started.
    pub(crate) fn desk_trees_free(&self, repo: &str) -> bool {
        let now = now_ms();
        // How many copies of it each project waiting for one may have at once, read before the store is taken.
        let projects: Vec<String> = self.read(|st| st.desk.items.iter().filter(|i| in_line(i) && i.tree_wait_repo == repo).map(|i| crate::desk::hub::landing::other_repo::lands_project(i).to_string()).collect());
        // A project set to a branch in the folder itself has one at a time, apart from the copies.
        // Nor while the folder is still on an item's branch nobody works on (put back by the tick first).
        let folder_off = crate::desk::hub::landing::in_place::folder_busy(self, repo);
        let at_once: HashMap<String, (u32, bool)> = projects.into_iter().map(|p| { let l = crate::desk::hub::answer::desk_lands(&p, repo); let n = if l.at == "branch" { (1, true) } else { (l.at_once, false) }; (p, n) }).collect();
        let fx = self.write(|st| {
            let mut fx = Effects::default();
            // The oldest waiting whose own project's pool (desk/lands.rs) has room among the repository's copies.
            // A remote item's copy here (made at its DONE, only to land it) takes none of them.
            let used = st.desk.items.iter().filter(|i| i.remote.is_none() && i.tree.as_ref().is_some_and(|t| t.repo == repo && !t.in_place)).count() as u32;
            let used_in_place = st.desk.items.iter().filter(|i| i.tree.as_ref().is_some_and(|t| t.repo == repo && t.in_place)).count() as u32;
            // Never one still queued after another item (#512): that one isn't done, so it waits on, copy or not.
            let mut waiting: Vec<&DeskItem> = st.desk.items.iter().filter(|i| in_line(i) && i.tree_wait_repo == repo).collect();
            // Your order first (#387), then the one queued longest.
            waiting.sort_by_key(|i| (i.queue_order.unwrap_or(u32::MAX), i.updated));
            let room = |i: &DeskItem| match at_once.get(crate::desk::hub::landing::other_repo::lands_project(i)).copied() {
                Some((n, true)) => used_in_place < n && !folder_off,
                Some((n, false)) => used < n,
                None => used < crate::desk::hub::answer::desk_lands_known(&i.project, repo).at_once,
            };
            let Some(id) = waiting.into_iter().find(|i| room(i)).map(|i| i.id.clone()) else { return fx };
            let rule = st.desk.item(&id).map(|i| crate::desk::hub::core::desk::rule_of(st, &i.project)).unwrap_or_default();
            let Some(it) = st.desk.item_mut(&id) else { return fx };
            // Already at work without one (started now with every copy in use, #566): told the copy is its now.
            let at_work = it.state == "working";
            (it.state, it.tree_wait, it.updated, it.queue_order) = ("working".into(), false, crate::desk::hub::core::desk::secs(now), None);
            it.tree_wait_repo.clear();
            if let Some(h) = &it.holder {
                let words = if at_work {
                    format!("Desk item #{id} ({}): a copy of its repository is free now, and it's yours. Move any work you've done for it so far into it, then carry on there.", it.title)
                } else {
                    // With the why it was routed with (#657: a lead's send back held for a copy went without it).
                    crate::desk::handed_words(it, &it.after_why, &rule)
                };
                fx.sends.push(crate::desk::hub::core::desk::kinded((h.to().to_string(), words), crate::sessions::Kind::Brief));
            }
            fx.items.push(id);
            fx
        });
        let started = !fx.items.is_empty();
        self.desk_done(fx);
        started
    }

    /// Items waiting for a copy of a repository with one free start (#340): a copy let go of by any way that
    /// doesn't hand it on left them waiting for good. Run by the finishing tick (~10 s), so one starts within a minute.
    pub(crate) fn desk_trees_catch_up(&self) {
        self.desk_trees_line_up();
        let mut repos: Vec<String> = self.read(|st| st.desk.items.iter().filter(|i| in_line(i)).map(|i| i.tree_wait_repo.clone()).collect());
        repos.sort();
        repos.dedup();
        for repo in repos {
            // One per free copy; bounded, as a started item that got no copy leaves it free for the next.
            for _ in 0..self.read(|st| st.desk.items.len()) {
                if !self.desk_trees_free(&repo) {
                    break;
                }
            }
        }
    }

    /// Items at work without a copy, started now with every copy in use (START, Start now), put in line for the next
    /// free one (#566): saved before they were, nothing ever gave them one. Only those whose holder would get a copy.
    fn desk_trees_line_up(&self) {
        let items: Vec<String> = self.read(|st| st.desk.items.iter().filter(|i| i.state == "working" && i.no_copy_wait && i.tree.is_none() && !i.tree_wait).map(|i| i.id.clone()).collect());
        if items.is_empty() {
            return;
        }
        let fx = Effects { items, ..Default::default() };
        for (id, folder, ..) in self.desk_trees_wanted(&fx) {
            let Some(main) = tree_repo(&folder) else { continue };
            self.write(|st| {
                if let Some(i) = st.desk.item_mut(&id).filter(|i| i.state == "working" && i.tree.is_none()) {
                    (i.tree_wait, i.tree_wait_repo) = (true, main);
                }
            });
        }
    }

    /// The landing line: items said DONE in their own copies landed one at a time, oldest DONE first (those the lead
    /// moved up, LAND FIRST, before them: the latest moved first). Whoever runs
    /// it takes everything waiting; an item that has to wait lets the next go first.
    pub(crate) fn desk_land_line(&self) {
        let Some(_claim) = Claim::take(self, "landing") else { return };
        // No run holds the line: an item left checking (Cue quit or crashed mid-check) is back in the line, in its place.
        let cut_short: Vec<String> = self.read(|st| st.desk.items.iter().filter(|i| i.state == "finishing" && i.tree.is_some() && i.finish.as_ref().is_some_and(|f| f.step == "checking")).map(|i| i.id.clone()).collect());
        for id in cut_short {
            self.finish_fin(&id, |f| f.step = "line".into());
        }
        let (mut later, mut held): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
        loop {
            let next = self.read(|st| {
                st.desk
                    .items
                    .iter()
                    .filter(|i| i.state == "finishing" && i.tree.is_some() && !later.contains(&i.id) && !held.contains(&i.id))
                    // Its Desk paused (#969): it waits in the line for Resume; one landing now finishes.
                    .filter(|i| !crate::desk::hub::away::pause::landing_held(i))
                    // A remote item at "commit" is still to be fetched (its copy here an older round's).
                    .filter_map(|i| i.finish.as_ref().filter(|f| f.step == "line" || (f.step == "commit" && i.remote.is_none())).map(|f| (f.first == 0, std::cmp::Reverse(f.first), f.at, i.id.clone())))
                    .min()
                    .map(|(_, _, _, id)| id)
            });
            let Some(id) = next else { break };
            match self.land(&id) {
                Landed::Wait => later.push(id),
                Landed::Held => held.push(id),
                // Out of the line: those waiting for a hold are tried again (it may have ended with this one).
                Landed::Done => held.clear(),
            }
        }
    }

    /// Item `id`'s turn in the landing line.
    fn land(&self, id: &str) -> Landed {
        let Some(it) = self.read(|st| st.desk.item(id).cloned()) else { return Landed::Done };
        let (Some(t), Some(fin)) = (it.tree.clone(), it.finish.clone()) else { return Landed::Done };
        // Its session mid-turn (#1369): its copy may be half edited. Landed once that turn ends, never mid-edit.
        if self.desk_copy_in_use(id) {
            return self.land_wait(id, AT_WORK);
        }
        // On a branch the lead named (#557): committed there, never on a main line.
        if t.keep {
            self.land_on_branch(id, &t);
            return Landed::Done;
        }
        // In place, landed already, its folder not back on the main line yet: only that is tried again.
        if t.in_place && !t.landed.is_empty() {
            return self.land_in_place_back(id, &t);
        }
        let Some((_, onto)) = main_checkout(&t.repo) else { return self.land_wait(id, "Cue can't read the main checkout") };
        if onto.is_empty() {
            return self.land_wait(id, "The main checkout isn't on a branch");
        }
        // Its Desk's branch for finished work as set now, not as it was when its copy was made (#1221).
        let t = self.land_follows_desk(id, &it, t);
        let onto = match self.land_line(id, &it, &t, onto) {
            Ok(onto) => onto,
            Err(landed) => return landed,
        };
        let Some(work) = snapshot(&t.path) else {
            self.finish_ask(id, "error", &format!("Cue can't read its copy at {}", t.path), "");
            return Landed::Done;
        };
        let Some(base) = crate::desk::hub::landing::tree_files::land_base(&t, id, &onto) else { return self.land_wait(id, "Cue can't read the main line") };
        if rev(&t.repo, &format!("{base}^{{tree}}")).as_deref() == Some(work.as_str()) {
            return self.land_nothing(id, &t);
        }
        // Files its holder changed in the main folder, not in its copy, are never left behind unsaid (#653).
        if let Some(landed) = self.land_main_left(id, &it, &t) {
            return landed;
        }
        if fin.step == "commit" {
            self.finish_step(id, "line");
        }
        // Another Desk holds a file it changed (#540): it waits in the line, nobody asked, till the hold lifts. It's
        // brought up to the main line as it is then, as every landing is (below).
        let files = crate::desk::hold_check::changed(&t.repo, &base, &work);
        // In the project's own folder, everything there is in its snapshot: another session's changes too. Never landed
        // as this item's, nor taken out of the folder: it waits, saying whose and which.
        if t.in_place {
            if let Some(theirs) = self.desk_folder_theirs(&it, &t.repo, &files) {
                return self.land_wait(id, &format!("{theirs} in the project's folder, not this item's work: it lands once those are committed or moved"));
            }
        }
        if let Some(why) = self.read(|st| crate::desk::hold_check::landing_wait(st, &it, &files)) {
            self.land_wait(id, &why);
            return Landed::Held;
        }
        self.land_titled(id, &it, &t, &onto, &base, &work)
    }

    /// Item `id`'s work landed under its title, once no word that never goes out is in that title.
    fn land_titled(&self, id: &str, it: &DeskItem, t: &ItemTree, onto: &str, base: &str, work: &str) -> Landed {
        let project = self.read(|st| st.desk.project_of(&it.project).to_string());
        // The same words as before a push (#650), and the other repository's when routed to one (#635).
        let words = crate::desk::hub::landing::other_repo::never_words(&project, it);
        let message = format!("{} (#{id})", it.title);
        if let Some(w) = words.iter().find(|w| message.to_lowercase().contains(&w.to_lowercase())) {
            self.finish_ask(id, "word", &format!("Not landed: \"{w}\" is in its title"), "");
            return Landed::Done;
        }
        self.land_tries(id, it, t, onto, base, work, &words, &message)
    }

    /// The line item `id` lands on: its Desk's finished work goes on another branch (#1190), made from `main` (the main
    /// checkout's branch) if new; else `main` itself. Waits when that branch can't be made ready.
    fn land_line(&self, id: &str, it: &DeskItem, t: &ItemTree, main: String) -> Result<String, Landed> {
        if t.onto.is_empty() || t.in_place || it.remote.is_some() {
            return Ok(main);
        }
        // Read from its remote first (#1222): the branch here, only behind it, is brought up to it.
        self.fetch_line(&t.repo, &t.onto);
        match crate::desk::hub::landing::item_branch::onto_ready(&t.repo, &t.onto, &main) {
            Ok(()) => Ok(t.onto.clone()),
            Err(e) => Err(self.land_wait(id, &e)),
        }
    }

    /// Item `id`'s work (`work`, from `base`) brought up to main line `onto` as it is, word-checked, made its commit,
    /// checked, and landed: tried again when the main line moved meanwhile, three times at most.
    #[allow(clippy::too_many_arguments)]
    fn land_tries(&self, id: &str, it: &DeskItem, t: &ItemTree, onto: &str, base: &str, work: &str, words: &[String], message: &str) -> Landed {
        let tip = match self.land_merge_tip(id, it, t, base, work, words) { Ok(tip) => tip, Err(landed) => return landed };
        for _ in 0..3 {
            let Some(main) = rev(&t.repo, onto) else { return self.land_wait(id, "Cue can't read the main line") };
            let merged = match self.land_merged(id, it, t, onto, base, &main, work) {
                Ok(merged) => merged,
                Err(landed) => return landed,
            };
            // Cue's code inventory as exactly this tree makes it, in the same commit (#1281). Not for one in the
            // project's own folder: going back to main keeps that folder's files as they are, its old inventory then
            // an uncommitted change there.
            let merged = if t.in_place { merged } else { crate::desk::hub::landing::inventory::fresh_tree(&t.repo, &merged).unwrap_or(merged) };
            let diff = git("", &t.repo, &[], &["diff", "-U0", "--no-color", "--no-ext-diff", "--no-textconv", &main, &merged]).unwrap_or_default();
            if let Some((w, at)) = word_in(&diff, words) {
                self.finish_ask(id, "word", &format!("Not landed: \"{w}\" is in {at}"), "");
                return Landed::Done;
            }
            let Some(squash) = crate::desk::hub::landing::merge_land::land_commit(&t.repo, &merged, &main, tip.as_deref(), message) else {
                return self.land_wait(id, "git couldn't make its commit");
            };
            if let Some(landed) = self.land_check(id, it, t, &merged, &squash) {
                return landed;
            }
            // The main line moved while it was checked: brought up to it again.
            if rev(&t.repo, onto).as_deref() != Some(main.as_str()) {
                continue;
            }
            if t.in_place {
                return self.land_in_place(id, t, onto, &main, &squash, work);
            }
            // Onto its Desk's branch (#1190), when the main checkout isn't on it: moved there, main untouched.
            if !t.onto.is_empty() && onto == t.onto && main_checkout(&t.repo).is_none_or(|(_, b)| b != t.onto) {
                return self.land_on_desk_branch(id, t, &main, &squash, work);
            }
            return self.land_onto(id, it, t, onto, &main, &squash, message, work);
        }
        self.land_wait(id, "The main line kept moving")
    }

    /// Nothing in item `id`'s copy `t`: its holder worked where it was. That's landed as before; the copy goes.
    fn land_nothing(&self, id: &str, t: &ItemTree) -> Landed {
        remove(t);
        self.write(|st| {
            if let Some(i) = st.desk.item_mut(id) {
                i.tree = None;
            }
        });
        let _ = self.desk_trees_free(&t.repo);
        // Committed where it was, as an item without a copy is (that path takes it at "commit").
        self.finish_fin(id, |f| (f.step, f.wait) = ("commit".into(), String::new()));
        self.desk_finish_shared(id);
        Landed::Done
    }

    /// Item `id`'s work (the tree `work`, from `base`) brought up to the main line at `main`: the merged tree, or how
    /// its turn ended (a clash asks its holder; git failing waits).
    #[allow(clippy::too_many_arguments)]
    fn land_merged(&self, id: &str, it: &DeskItem, t: &ItemTree, onto: &str, base: &str, main: &str, work: &str) -> Result<String, Landed> {
        if main == base {
            return Ok(work.to_string());
        }
        let Some(c) = git("", &t.repo, &[], &["commit-tree", work, "-p", base, "-m", "desk work"]).map(|c| c.trim().to_string()) else {
            return Err(self.land_wait(id, "git couldn't make its commit"));
        };
        let filters = crate::safe_git::no_repo_filters("", &t.repo);
        let tried = crate::safe_git::run("", &t.repo, &filters, &["merge-tree", "--write-tree", "--name-only", "--merge-base", base, main, &c]);
        let Ok((out, code)) = tried else { return Err(self.land_wait(id, "git couldn't bring it up to the main line")) };
        if code != 0 {
            let files: Vec<&str> = out.lines().skip(1).take_while(|l| !l.is_empty()).collect();
            let q = match &it.remote {
                // Worked from its Desk's latest main as sent to that machine: brought up to date there as this goes
                // (#1159), so that's what it merges, never the shared remote's (not pushed to since #1020).
                Some(r) if !r.base.is_empty() => format!(
                    "Its work clashes with {onto} in {}: on {}, in {}, merge {} into {} (Cue brings it up to {onto} first), settle the clash there, commit it, and say {}",
                    files.join(", "),
                    crate::machines::display_name(&r.machine),
                    r.folder,
                    r.base,
                    r.branch,
                    crate::desk::hub::landing::remote_item::done_form(r, &it.id)
                ),
                // Worked on another machine: settled there, on its branch (desk/hub/landing/remote_item.rs).
                Some(r) => format!(
                    "Its work clashes with {onto} in {}: on {}, in {}, fetch {} and merge {}/{} into {}, settle the clash there, commit it, and say {}",
                    files.join(", "),
                    crate::machines::display_name(&r.machine),
                    r.folder,
                    r.remote,
                    r.remote,
                    r.onto,
                    r.branch,
                    crate::desk::hub::landing::remote_item::done_form(r, &it.id)
                ),
                None => format!(
                    "Its work clashes with {onto} in {}: in {}, merge {onto} into {}, settle the clash there, and say DONE again",
                    files.join(", "),
                    t.path,
                    t.branch
                ),
            };
            self.finish_clash(it, &q);
            return Err(Landed::Done);
        }
        Ok(out.lines().next().unwrap_or("").trim().to_string())
    }

    /// Item `id`, checked on the main line as it still is: landed on it (`squash`), or its pull request opened.
    #[allow(clippy::too_many_arguments)]
    fn land_onto(&self, id: &str, it: &DeskItem, t: &ItemTree, onto: &str, main: &str, squash: &str, message: &str, work: &str) -> Landed {
        // Dropped or sent back while it was checked: not landed.
        if !self.read(|st| still_landing(st.desk.item(id), &t.path)) {
            return Landed::Done;
        }
        // Its session went on in its copy while it was checked (#1369): landed again with that, once its turn ends.
        if let Some(landed) = self.land_went_on(id, t, work) {
            return landed;
        }
        // Its project lands by pull request: checked, its branch pushed and a pull request opened; it lands when that's
        // merged (desk/hub/landing/pr.rs). Main isn't touched here.
        // As its answer at DONE says (#1334).
        if self.item_landing(id, crate::desk::hub::landing::other_repo::lands_project(it), &t.repo, &it.way).how == "pr" {
            self.desk_open_pr(it, t, onto, squash, message);
            return Landed::Done;
        }
        if let Some(what) = in_progress(&t.repo) {
            return self.land_wait(id, &format!("The main checkout is in the middle of {what}"));
        }
        // Others' unsaved edits in the main checkout stay as they are, the item's changes merged into them (#350).
        if let Err(why) = crate::desk::hub::landing::land_keep::fast_forward_keeping_edits(&t.repo, main, squash) {
            return self.land_wait(id, &crate::desk::hub::landing::git::because(format!("git wouldn't move {onto} in the main checkout"), &why));
        }
        let short = git("", &t.repo, &[], &["rev-parse", "--short", squash]).map(|s| s.trim().to_string()).unwrap_or_default();
        self.finish_landed(id, &ItemTree { landed_work: work.to_string(), ..t.clone() }, &short);
        Landed::Done
    }

    /// Item `id`, on its own branch in the project's own folder, checked on the main line as it still is: the main
    /// line moved to `squash` (only if still at `main`), then the folder put back on it, its files as it has them now,
    /// and the branch deleted. Its files changed since they were squashed (`work`): it waits, nothing moved.
    fn land_in_place(&self, id: &str, t: &ItemTree, onto: &str, main: &str, squash: &str, work: &str) -> Landed {
        if !self.read(|st| still_landing(st.desk.item(id), &t.path)) {
            return Landed::Done;
        }
        if let Some(what) = in_progress(&t.repo) {
            return self.land_wait(id, &format!("The project's folder is in the middle of {what}"));
        }
        if let Some(landed) = self.land_went_on(id, t, work) {
            return landed;
        }
        if let Err(why) = crate::desk::hub::landing::in_place::move_main(&t.repo, onto, main, squash) {
            return self.land_wait(id, &crate::desk::hub::landing::git::because(format!("git wouldn't move {onto}"), &why));
        }
        // On the main line now: kept on it, so a folder that can't go back yet is all that's tried again.
        let t = ItemTree { landed: squash.to_string(), landed_work: work.to_string(), ..t.clone() };
        self.write(|st| {
            if let Some(tr) = st.desk.item_mut(id).and_then(|i| i.tree.as_mut()) {
                (tr.landed, tr.landed_work) = (t.landed.clone(), t.landed_work.clone());
            }
        });
        self.land_in_place_back(id, &t)
    }

    /// Item `id`, in place, its work on the main line as `t.landed`: finished once its folder is back on the main line
    /// (its branch gone). Till then it waits in the line, saying why, and the tick tries again.
    fn land_in_place_back(&self, id: &str, t: &ItemTree) -> Landed {
        let line = main_checkout(&t.repo).map(|(_, b)| b).filter(|b| !b.is_empty()).unwrap_or_else(|| "the main line".into());
        match self.desk_in_place_back(id, t) {
            Err(why) => return self.land_wait(id, &format!("It's on {line}, but the folder couldn't go back to {line}: {why}")),
            // Changes its sessions made after it landed: kept on its branch, its holder and the lead told where.
            Ok(Some(words)) => {
                let to: Vec<String> = self.read(|st| {
                    let it = st.desk.item(id);
                    it.and_then(|i| i.holder.as_ref()).map(|h| h.to().to_string()).into_iter().chain(it.and_then(|i| st.desk.lead_sid(&i.project)).map(str::to_string)).collect()
                });
                self.desk_done(Effects { sends: to.into_iter().map(|s| (s, words.clone(), crate::sessions::Kind::Route)).collect(), ..Default::default() });
            }
            Ok(None) => {}
        }
        let short = git("", &t.repo, &[], &["rev-parse", "--short", &t.landed]).map(|s| s.trim().to_string()).unwrap_or_default();
        self.finish_landed(id, t, &short);
        Landed::Done
    }

    /// Item `id` waits in the landing line on `why` (said on it; nobody asked).
    pub(super) fn land_wait(&self, id: &str, why: &str) -> Landed {
        let same = self.read(|st| st.desk.item(id).and_then(|i| i.finish.as_ref()).is_some_and(|f| f.step == "line" && f.wait == why));
        if !same {
            let why = why.to_string();
            self.finish_fin(id, |f| (f.step, f.wait) = ("line".into(), why));
        }
        Landed::Wait
    }

    /// Item `it` goes back to its holder with `question` (a clash, a failed check), its copy kept for the fix.
    pub(super) fn desk_land_back(&self, it: &DeskItem, question: &str, step: &str, log: &str) {
        self.finish_failed(it, question, step, log);
    }

    /// Item `id` landed as `short` on `t`'s main line: its copy removed (the next queued item starts in its
    /// place), what waited on it started, then installed or to check as any finished item.
    pub(crate) fn finish_landed(&self, id: &str, t: &ItemTree, short: &str) {
        let made = vec![(t.repo.clone(), short.to_string())];
        self.save_made(id, &made);
        // Its helpers' copies whose work is on the main line now go too; any other is moved out of its copy (#376).
        self.desk_clear_helpers(id, &t.repo, (!t.in_place).then_some(t.path.as_str()));
        // Never removed with edits its session made past what landed (#1369): kept, back in its next copy.
        let kept = self.landed_copy_gone(id, t);
        self.write(|st| {
            if let Some(i) = st.desk.item_mut(id) {
                i.tree = None;
                if kept.is_some() {
                    i.kept_copy = kept;
                }
                if let Some(f) = i.finish.as_mut() {
                    f.wait = String::new();
                }
            }
        });
        let _ = self.desk_trees_free(&t.repo);
        self.desk_finished(id, "landed");
        self.finish_after(id, std::slice::from_ref(&t.repo));
        clear_build_folders(&t.repo);
    }
}

/// Item `i` in line for a free copy of `tree_wait_repo`: queued for one (and not after another item, #512), or at
/// work without one till then (#566).
pub(crate) fn in_line(i: &DeskItem) -> bool {
    i.tree_wait && i.after.is_none() && (i.state == "queued" || (i.state == "working" && i.tree.is_none()))
}

/// Item `it`, at work or queued, in line for a free copy (#633): how its row says so, with the items using its
/// repository's copies now. Its holder's turn ending then isn't a stop: it waits for the copy, and is woken once one is its.
pub(crate) fn copy_wait_line(st: &Store, it: &DeskItem) -> String {
    let mut by: Vec<&DeskItem> = st.desk.items.iter().filter(|i| i.tree.as_ref().is_some_and(|t| t.repo == it.tree_wait_repo)).collect();
    by.sort_by_key(|i| (i.id.parse::<u64>().unwrap_or(u64::MAX), i.id.clone()));
    let by: Vec<String> = by.iter().map(|i| format!("#{}", i.id)).collect();
    match by.is_empty() {
        true => "Waiting for a free copy of its repository on This Mac".into(),
        false => format!("Waiting for a free copy of its repository on This Mac (in use by {})", by.join(", ")),
    }
}

/// What an item of `project` queued for one of `repo`'s copies waits on, as the Desk lead's summary says it (#340).
pub(crate) fn copy_wait(st: &Store, project: &str, repo: &str) -> String {
    let mut held: Vec<String> = st.desk.items.iter().filter(|i| i.tree.as_ref().is_some_and(|t| t.repo == repo)).map(|i| format!("#{}", i.id)).collect();
    held.sort();
    let at_once = crate::desk::hub::answer::desk_lands_known(project, repo).at_once;
    format!(
        "waiting for a free copy of its repository on this Mac ({} of {at_once} held, by {}): it starts by itself once one lands or is dropped, or on a new session on another machine ticked for this Desk once one has room",
        held.len(),
        if held.is_empty() { "none".to_string() } else { held.join(", ") }
    )
}

/// Item `id` just queued for a copy (`claim_tree` found none free), held by session `to`: the messages in `fx.sends`
/// that carry someone's words on it (your Send back or question, the lead's note: steps in `fx.went`) still go now
/// (#567), each told it waits for a copy, so nobody's words sit unseen in the line. Your words wake its lead too.
/// The messages that go, as they now read.
fn words_now(st: &mut Store, fx: &mut Effects, id: &str, to: &str) -> Vec<String> {
    let Some(it) = st.desk.item(id) else { return Vec::new() };
    let (project, title, repo) = (it.project.clone(), it.title.clone(), it.tree_wait_repo.clone());
    let wait = format!("\nIt waits for a free copy of {repo}: every copy is in use. Don't change any files until Cue sends you where its copy is; reading, planning and answering now are fine.");
    let steps: Vec<String> = fx.went.iter().filter(|(_, s, i)| s == to && i == id).map(|(step, ..)| step.clone()).collect();
    let mut now_ones = Vec::new();
    let mut yours = Vec::new();
    for d in st.desk.decisions.iter_mut().filter(|d| steps.contains(&d.id)) {
        let Some(del) = d.delivery.as_mut() else { continue };
        let Some((_, text, _)) = fx.sends.iter_mut().find(|(s, text, _)| s == to && *text == del.text) else { continue };
        if !text.contains(&wait) {
            text.push_str(&wait);
        }
        del.text = text.clone();
        now_ones.push(text.clone());
        if d.by == "You" {
            yours.push((d.id.clone(), d.why.clone(), d.text.clone()));
        }
    }
    for (step, why, words) in yours {
        let row = format!(
            "#{id} ({title}): the user's words, {why}: \"{}\". It waits for a free copy of {repo} (every copy is in use); Cue sent its holder the words now, told not to change files until its copy is ready. If it can't wait, free a copy or start it now.",
            words.trim()
        );
        if crate::desk::hub::lead::feed::note(st, &project, id, crate::desk::feed::ChangeKind::WordsWait, row, &step, now_ms()) {
            fx.items.push(id.to_string());
        }
    }
    now_ones
}

/// Item `id`'s copy of `main`, in a slot free of the `at_once` its project allows: Some(Some) claimed, Some(None) none
/// free (it's queued for one), None nothing to claim (not at work, or has one). One started now (START, Start now)
/// with every copy in use gets one past the count (#653).
/// `in_place`: on a branch in `main` itself, one item at a time (slot 0, apart from the copies' slots).
/// `busy`: the folder can't take it now (on an item's branch, or a landing under way): it waits as for a copy.
fn claim_tree(st: &mut Store, id: &str, main: &str, at_once: u32, in_place: bool, busy: bool) -> Option<Option<ItemTree>> {
    let used: Vec<u32> = st.desk.items.iter().filter_map(|i| i.tree.as_ref()).filter(|t| t.repo == main && !t.in_place).map(|t| t.slot).collect();
    let folder_taken = busy || st.desk.items.iter().any(|i| i.id != id && i.tree.as_ref().is_some_and(|t| t.repo == main && t.in_place));
    // Its copy taken back earlier (TAKE COPY, #347) is kept on its branch: this one's is another.
    let again = if st.desk.kept.iter().any(|k| k.id == id) { "-again" } else { "" };
    // The branch its Desk's finished work goes on (#1190): config is read from memory, fine under the store's lock.
    let desk_onto = st.desk.item(id).filter(|i| i.remote.is_none()).map(|i| crate::desk::hub::answer::desk_onto(crate::desk::hub::landing::other_repo::lands_project(i))).unwrap_or_default();
    let it = st.desk.item_mut(id).filter(|i| i.state == "working" && i.tree.is_none())?;
    // A branch the lead named (COPY, #557): that one, kept.
    let (branch, keep, addon_of) = match &it.copy_on {
        Some(c) => (c.branch.clone(), true, c.cue.clone()),
        None => (format!("desk/{id}{again}"), false, String::new()),
    };
    let free = if in_place && !keep { (!folder_taken).then_some(0) } else { (1..=at_once).find(|n| !used.contains(n)) };
    // Started now by the lead or you (START, Start now) with every copy in use: a copy of its own all the same, past
    // the project's count, never the main folder (#653: #598's, #624's and #625's holders worked there, unguarded, and
    // their landings left edits behind in it). Not on a branch in the folder itself: that would put it in another
    // item's files; it waits for the folder.
    // Not once its copy couldn't be made: it works where its holder is then (below).
    let free = free.or_else(|| (it.no_copy_wait && !it.copy_failed && !(in_place && !keep)).then(|| (at_once.max(1) + 1..).find(|n| !used.contains(n)).unwrap_or(u32::MAX)));
    match free {
        Some(n) => {
            let in_place = in_place && !keep;
            let (path, branch) = if in_place { (main.to_string(), format!("desk/{id}")) } else { (format!("{main}/{TREES}/desk-{n}"), branch) };
            let onto = if keep || in_place { String::new() } else { desk_onto };
            let t = ItemTree { repo: main.to_string(), path, branch, base: String::new(), slot: n, keep, addon_of, in_place, main_line: String::new(), landed: String::new(), landed_work: String::new(), card_tests: false, onto, line_changed: false, from_remote: false };
            it.tree = Some(t.clone());
            it.copy_failed = false;
            // Started another way (Start it now, or freed by its `after`) while it waited for a copy: that wait is over.
            it.tree_wait = false;
            it.tree_wait_repo.clear();
            Some(Some(t))
        }
        // At work already, its copy not to be made (its branch is out in a worktree of its holder's, say): it goes on
        // where its holder is, not queued again, nor in line (#566). Not on a branch in the folder itself: that would
        // put it in another item's files. It waits for the folder.
        None if it.copy_failed && !(in_place && !keep) => None,
        None => {
            (it.state, it.tree_wait, it.tree_wait_repo) = ("queued".into(), true, main.to_string());
            Some(None)
        }
    }
}

#[cfg(test)]
impl Hub {
    /// `repo`'s copies `slots` taken by items of another Desk (a test's), as if they were at work.
    pub(crate) fn desk_hold_copies(&self, repo: &str, slots: &[u32]) {
        self.write(|st| {
            for n in slots {
                let tree = ItemTree { repo: repo.to_string(), path: format!("{repo}/{TREES}/held-{n}"), branch: format!("held/{n}"), base: String::new(), slot: *n, keep: false, addon_of: String::new(), in_place: false, main_line: String::new(), landed: String::new(), landed_work: String::new(), card_tests: false, onto: String::new(), line_changed: false, from_remote: false };
                st.desk.items.push(DeskItem { id: format!("held{n}"), project: "elsewhere".into(), state: "working".into(), tree: Some(tree), ..Default::default() });
            }
        });
    }

    /// Item `id` as if Cue stopped while its check ran.
    pub(crate) fn desk_cut_check_short(&self, id: &str) {
        self.desk_set_step(id, "checking");
    }

    /// Item `id` at finishing step `step` as saved (an older Cue's, say), its `at` kept.
    pub(crate) fn desk_set_step(&self, id: &str, step: &str) {
        self.finish_fin(id, |f| f.step = step.into());
    }

    /// An item of another Desk queued since long ago for one of `repo`'s copies.
    pub(crate) fn desk_queue_for(&self, repo: &str) {
        self.write(|st| {
            let it = DeskItem { id: "waits-elsewhere".into(), project: "elsewhere".into(), state: "queued".into(), tree_wait: true, tree_wait_repo: repo.to_string(), ..Default::default() };
            st.desk.items.push(it);
        });
    }

    /// Item `id` as an older Cue saved one started now with every copy in use: at work, no copy (any it has now goes),
    /// not in line for one (#566).
    pub(crate) fn desk_out_of_copy_line(&self, id: &str) {
        let had = self.write(|st| {
            let i = st.desk.item_mut(id)?;
            (i.tree_wait, i.no_copy_wait) = (false, true);
            i.tree_wait_repo.clear();
            i.tree.take()
        });
        if let Some(t) = had {
            remove(&t);
        }
    }

    /// Item `id` as a Cue before #653 left one started now with every copy in use: at work where its holder is, no
    /// copy of its own (any it has now goes), in line for the next free one of `repo` (#566).
    pub(crate) fn desk_at_work_without_copy(&self, id: &str, repo: &str) {
        let had = self.write(|st| {
            let i = st.desk.item_mut(id)?;
            (i.tree_wait, i.no_copy_wait, i.tree_wait_repo) = (true, true, repo.to_string());
            i.tree.take()
        });
        if let Some(t) = had {
            remove(&t);
        }
    }

    /// The finishing tick, as on Cue's next start.
    pub(crate) fn desk_tick_now(&self) {
        self.desk_finish_tick();
    }

    /// The copy held as `slot` let go (its item done elsewhere): the next item waiting for one starts.
    /// A copy held by `desk_hold_copies` let go of without handing it to a waiting item (as when Start it now gets there first).
    pub(crate) fn desk_let_go_copy_quietly(&self, slot: u32) {
        self.write(|st| st.desk.items.retain(|i| i.id != format!("held{slot}")));
    }

    pub(crate) fn desk_let_go_copy(&self, repo: &str, slot: u32) {
        self.write(|st| st.desk.items.retain(|i| i.id != format!("held{slot}")));
        let _ = self.desk_trees_free(repo);
    }
}
