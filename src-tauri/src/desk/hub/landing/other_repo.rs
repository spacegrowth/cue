//! An item whose code lives in another repository on this Mac (#635). The lead says so on its route:
//! `ROUTE: #<id> -> new | repo: <folder or project> | why: …`. Cue then starts the new session in that repository (or,
//! routed to a session by name, gives that session a copy of it), makes the item's copy of that repository
//! (`<its main checkout>/.claude/worktrees/desk-<n>`, branch `desk/<id>`), and at its DONE lands it on that repository's
//! main line, as any item lands on its own (desk/hub/landing/trees.rs). Its landing follows that repository's project:
//! its check, how it lands and what runs after, and its never-commit words (not the Desk's own, #1576).
//!
//! Unlike COPY (desk/hub/landing/named_copy.rs), which keeps work on a branch the lead names, this lands on the main
//! line. With `| on: <machine> | in: <its clone there>` (#1182) its session starts in that clone, in a copy of its
//! own cut from this repository's main as sent there, and its work comes back here to land the same way
//! (desk/hub/landing/remote_item.rs); Cue keeps that clone's folder per machine for the repository's next item.

use crate::desk::hub::landing::main_line::{main_checkout, same_dir};
use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, InRepo};

/// What a reply's ROUTE lines with `repo:` name, found before the store is taken (it looks at the disk): each
/// repository as said and as found (its main checkout and project, or why not), and each routed item's copy now of
/// another repository than the one its line names (#1126).
#[derive(Default)]
pub(crate) struct Found {
    pub repos: Vec<(String, Result<InRepo, String>)>,
    /// (the item as the line names it, the repository as said): its copy now, of another repository.
    pub copies: Vec<(String, String, OldCopy)>,
}

/// An item's copy of one repository as its route names another (#1126): where it is, of which repository, and
/// whether it holds work (changed or new files, or commits), which a route must not leave behind unseen.
#[derive(Clone, Debug)]
pub(crate) struct OldCopy {
    pub repo: String,
    pub path: String,
    pub work: bool,
}

impl Found {
    /// Item `id`'s copy of another repository than `repo` (as said on its line), when it has one.
    fn copy_of(&self, id: &str, repo: &str) -> Option<&OldCopy> {
        self.copies.iter().find(|(i, r, _)| i == id && r == repo).map(|(_, _, c)| c)
    }
}

impl Hub {
    /// The repositories a reply's ROUTE lines name with `repo:`, each looked up (`repo_of`). Read before the store is
    /// taken: it looks at the disk.
    pub(crate) fn repos_routed(&self, text: &str) -> Found {
        let mut out = Found::default();
        for line in crate::desk::parse::lines(text) {
            if let crate::desk::parse::Line::Route { id, repo: Some(repo), .. } = line {
                if !out.repos.iter().any(|(r, _)| *r == repo) {
                    let found = self.repo_of(&repo);
                    out.repos.push((repo.clone(), found));
                }
                // The item's copy now (#1126): one of another repository goes, or the route is refused when it
                // holds work. `#new` is the reply's own new item: it has none.
                let Some(Ok(to)) = out.repos.iter().find(|(r, _)| *r == repo).map(|(_, f)| f.clone()) else { continue };
                let tree = (id != "new").then(|| self.read(|st| st.desk.item(&st.desk.canon(&id)).and_then(|i| i.tree.clone()))).flatten();
                if let Some(t) = tree.filter(|t| !same_dir(&t.repo, &to.repo)) {
                    let work = crate::desk::hub::landing::tree_files::has_work(&t) || t.keep;
                    out.copies.push((id, repo, OldCopy { repo: t.repo, path: t.path, work }));
                }
            }
        }
        out
    }

    /// The repository `said` names: a folder in it (its full path, or from ~), else a project Cue knows a folder of.
    fn repo_of(&self, said: &str) -> Result<InRepo, String> {
        if said.eq_ignore_ascii_case("add-on") || said.eq_ignore_ascii_case("addon") {
            return Err("the add-on's work goes on a branch of its own: COPY: #<id> | in: add-on | branch: <name>".into());
        }
        let folder = if let Some(rest) = said.strip_prefix("~/") {
            std::env::var("HOME").map(|h| format!("{h}/{rest}")).map_err(|_| "Cue can't read your home folder".to_string())?
        } else if said.starts_with('/') {
            said.to_string()
        } else {
            self.desk_folder(said).ok_or_else(|| format!("Cue knows no repository called {said}: name its folder (repo: <full path>)"))?
        };
        if !std::path::Path::new(&folder).is_dir() {
            return Err(format!("{folder} isn't a folder on this Mac"));
        }
        let (main, _) = main_checkout(&folder).ok_or_else(|| format!("{folder} isn't in a git repository"))?;
        let main = std::fs::canonicalize(&main).map(|p| p.to_string_lossy().into_owned()).unwrap_or(main);
        let project = crate::model::project_at(&main, "");
        Ok(InRepo { repo: main, project })
    }
}

/// The ROUTE of item `id` to `to` naming `repo` (looked up in `found`): what to set on the item once the route is made,
/// or why it's refused, as the lead is told. With `on:` it starts in that repository's clone on the machine (#1182).
/// `said`: the item as the line names it (its number then, or "new"). Ok also says the item's copy of another
/// repository that the route lets go (#1126), when it has one with nothing in it.
pub(crate) fn route_repo(st: &Store, id: &str, said: &str, to: &str, repo: &str, found: &Found) -> Result<(InRepo, Option<OldCopy>), String> {
    let named = found.repos.iter().find(|(r, _)| r == repo).map(|(_, f)| f.clone()).unwrap_or_else(|| Err("Cue didn't look it up".into()));
    let r = named.map_err(|e| format!("Refused: repo: {repo}: {e}. #{id} wasn't routed."))?;
    // You chose another machine for it (#1126): its new session would start in that machine's clone of the Desk's
    // repository, not this one.
    if let Some(m) = st.desk.item(id).and_then(|i| i.start_on.clone()).filter(|m| !m.is_empty() && to.eq_ignore_ascii_case("new")) {
        return Err(format!("Refused: the user chose to start #{id} on {}, and repo: {} is a repository on this Mac. #{id} wasn't routed; ask the user to start it on this Mac first.", crate::machines::display_name(&m), r.repo));
    }
    if !to.eq_ignore_ascii_case("new") && !to.eq_ignore_ascii_case("me") {
        let there = st.sessions.iter().find(|s| crate::desk::hub::core::desk::goes_by(st, s, to)).map(|s| s.origin.machine.clone());
        if there.is_some_and(|m| !m.is_empty()) {
            return Err(format!("Refused: {to} runs on another machine, and repo: is a repository on this Mac. #{id} wasn't routed; route it to a session here, or to new."));
        }
    }
    if st.desk.item(id).is_some_and(|i| i.copy_on.is_some()) {
        return Err(format!("Refused: #{id} already has a copy on a branch the lead named (COPY), so it can't land on {}'s main line too. #{id} wasn't routed.", r.repo));
    }
    // Its copy now is of another repository (#1126): its holder would be told to work there while it starts in this
    // one. One with work in it is refused, so that work isn't left behind; an empty one is let go once it's routed.
    let old = found.copy_of(said, repo).cloned().filter(|_| st.desk.item(id).is_some_and(|i| i.tree.is_some()));
    if let Some(c) = old.as_ref().filter(|c| c.work) {
        return Err(format!("Refused: #{id} works in its copy of {} ({}), which has work in it, and repo: {} is another repository. #{id} wasn't routed: let it finish there, or take its copy back first (TAKE COPY: #{id} | why: …) and route it again.", c.repo, c.path, r.repo));
    }
    Ok((r, old))
}

/// The project whose landing settings item `it`'s landing follows (desk/lands.rs): its repository's, when it was routed
/// to another (#635), else its Desk's.
pub(crate) fn lands_project(it: &DeskItem) -> &str {
    it.in_repo.as_ref().map_or(it.project.as_str(), |r| r.project.as_str())
}

/// How many copies item `id`, given a copy of `repo` (COPY, or routed to another repository), may have at once: its
/// own Desk's setting, as its row says (#1946: it read the repository's project's, never set), at least one. Call
/// with no lock held.
pub(crate) fn given_at_once(hub: &Hub, id: &str, repo: &str) -> u32 {
    let desk = hub.read(|st| st.desk.item(id).map(|i| i.project.clone())).unwrap_or_default();
    crate::desk::hub::answer::desk_lands(&desk, repo).at_once.max(1)
}

/// The words item `it`'s landing is checked for (desk/hub/landing/push_check.rs): those of the repository it lands in.
/// Its Desk's project's (`project`), or, routed to another repository, only that repository's project's (#1576): the
/// Desk's words keep the Desk's own repository clean, and a public Desk's include your private projects' names, so an
/// item landing in one of those private repositories was refused for naming that repository in its own files.
pub(crate) fn never_words(project: &str, it: &DeskItem) -> Vec<String> {
    crate::desk::hub::landing::push_check::words_for(it.in_repo.as_ref().map_or(project, |r| r.project.as_str()))
}

#[cfg(test)]
#[path = "other_repo_tests.rs"]
mod tests;
