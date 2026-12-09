//! A Desk that lands by pull request works from its line as the remote has it, not as this machine has it (#1540, step 3
//! of the plan for landing through GitHub): an item's copy (or its branch in the project's own folder) is cut from the
//! remote's main, or its Desk's branch for finished work, fetched as it starts; at DONE its work is brought up to that
//! line fetched again and squashed onto it, so its pull request never carries a commit the remote doesn't have. When
//! that fetch fails, or the remote hasn't the line, it waits in the landing line saying why, never landed on stale work.
//! A project with no remote starts and lands as before (its pull request then says there's nowhere to push).
//!
//! The pull request's base is the line's own name (`main`, or the Desk's branch); merged, the line here is brought up to
//! it when it's only behind (pr.rs `bring_onto_main`), and an item on a branch in the project's own folder has its
//! folder put back on its main line then (`pr_merged_in_place`).

use crate::desk::hub::landing::git::{because, git};
use crate::desk::hub::landing::main_line::main_checkout;
use crate::desk::hub::landing::remote_item::remote_of;
use crate::desk::hub::landing::tree_files::rev;
use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, ItemTree};

/// Line `onto` as the landing line names it for a pull request (`<remote>/<branch>`): the branch's own name, the pull
/// request's base. A local line's name is its own.
pub(crate) fn pr_base(repo: &str, onto: &str) -> String {
    let remotes = git("", repo, &[], &["remote"]).unwrap_or_default();
    remotes.lines().map(str::trim).filter(|r| !r.is_empty()).find_map(|r| onto.strip_prefix(&format!("{r}/")).filter(|_| rev(repo, &format!("refs/remotes/{onto}")).is_some())).unwrap_or(onto).to_string()
}

impl Hub {
    /// Whether item `it` lands by pull request from copy `t` (its answer at DONE first, #1334): not one on another
    /// machine, of the add-on, or on a branch the lead named.
    pub(crate) fn lands_by_pr(&self, it: &DeskItem, t: &ItemTree) -> bool {
        it.remote.is_none() && t.addon_of.is_empty() && !t.keep && crate::desk::lands::by_pr(self.item_landing(&it.id, crate::desk::hub::landing::other_repo::lands_project(it), &t.repo, &it.way).how)
    }

    /// Whether item `it` lands through GitHub's merge queue from copy `t` (#1541, pr_queue.rs): by pull request, its
    /// Desk set to "GitHub's merge queue".
    pub(crate) fn lands_by_queue(&self, it: &DeskItem, t: &ItemTree) -> bool {
        self.lands_by_pr(it, t) && self.item_landing(&it.id, crate::desk::hub::landing::other_repo::lands_project(it), &t.repo, &it.way).how == "merge_queue"
    }

    /// The line item `it`'s copy `t` comes from and lands on: its Desk's branch for finished work, else the main line.
    fn pr_line_name(t: &ItemTree) -> String {
        if t.onto.is_empty() { main_checkout(&t.repo).map(|(_, b)| b).unwrap_or_default() } else { t.onto.clone() }
    }

    /// Copy `t` of item `id` about to be made: when it lands by pull request, cut from its line as the remote has it,
    /// fetched now (`t.start`). The fetch failing, it starts from the line as last fetched from there, which the
    /// remote had too; never fetched, or no remote, from the line here as before (its landing says why it waits).
    pub(crate) fn pr_start(&self, id: &str, t: &mut ItemTree) {
        let Some(it) = self.read(|st| st.desk.item(id).cloned()) else { return };
        if !self.lands_by_pr(&it, t) {
            return;
        }
        let line = Self::pr_line_name(t);
        let Some(remote) = remote_of("", &t.repo, &line).filter(|_| !line.is_empty()) else { return };
        if let Err(e) = self.fetch_line_said(&t.repo, &line) {
            eprintln!("cue: desk: #{id} starts from {remote}/{line} as last fetched: {e}");
        }
        if let Some(start) = rev(&t.repo, &format!("refs/remotes/{remote}/{line}")) {
            t.start = start;
            t.from_remote = true;
        }
    }

    /// The line a pull-request item's work lands on, as the landing line names it: `<remote>/<line>`, fetched now. Its
    /// remote not answering, or without the line: why it waits. No remote: the line here (`main`).
    pub(crate) fn pr_land_line(&self, t: &ItemTree, main: String) -> Result<String, String> {
        let line = if t.onto.is_empty() { main } else { t.onto.clone() };
        let Some(remote) = remote_of("", &t.repo, &line) else { return Ok(line) };
        self.fetch_line_said(&t.repo, &line).map_err(|e| because(format!("Cue couldn't read {line} from {remote}, and a pull request starts from it as {remote} has it"), &e))?;
        if rev(&t.repo, &format!("refs/remotes/{remote}/{line}")).is_none() {
            return Err(format!("{line} isn't on {remote}: a pull request goes onto it as {remote} has it, so it lands once {line} is pushed there"));
        }
        Ok(format!("{remote}/{line}"))
    }

    /// Item `id`'s pull request merged as `oid` onto `base`, its work on its own branch in the project's own folder
    /// (`t`): `base` here brought up to the merge when it's only behind it (its ref only: the folder is on the item's
    /// branch), then the folder put back on its main line as any landing in place is, and the item landed. A folder
    /// that can't go back yet waits, saying why, and is tried again at the next look.
    pub(crate) fn pr_merged_in_place(&self, id: &str, t: &ItemTree, base: &str, oid: &str) {
        let _ = self.fetch_line_said(&t.repo, base);
        let local = format!("refs/heads/{base}");
        if let Some(ours) = rev(&t.repo, &local).filter(|o| o != oid) {
            if matches!(crate::safe_git::run("", &t.repo, &[], &["merge-base", "--is-ancestor", &ours, oid]), Ok((_, 0))) {
                let _ = crate::desk::hub::landing::in_place::move_main(&t.repo, base, &ours, oid);
            }
        }
        let t = ItemTree { landed: oid.to_string(), ..t.clone() };
        match self.desk_in_place_back(id, &t) {
            Err(why) => return self.pr_wait(id, &format!("Merged; the project's folder couldn't go back to {base}: {why}")),
            Ok(Some(words)) => self.in_place_told(id, &words),
            Ok(None) => {}
        }
        self.write(|st| st.desk.run.pr_looked.remove(id));
        let short = git("", &t.repo, &[], &["rev-parse", "--short", oid]).map(|s| s.trim().to_string()).unwrap_or_default();
        self.finish_landed(id, &t, &short);
    }
}
