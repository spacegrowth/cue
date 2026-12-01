//! Where an item's work lands, picked on its page (#1190): main, as every item's does, or a branch you type. On a
//! branch it works in a copy on that branch (made from main when the branch is new) and at its DONE its work is
//! committed there and stays: nothing goes to main. It's the lead's COPY (desk/hub/landing/named_copy.rs) in the
//! Desk's own repository, said from the page, and it sticks to the item (sent back, it works on that branch again).
//!
//! Changed while it works: a copy made already has its branch renamed in place (its holder told), so nothing it did is
//! lost; back to main, that copy's branch becomes the item's own again and it lands on main as any copy does.

use crate::desk::hub::core::desk::{secs, Effects};
use crate::desk::hub::landing::git::{git, git_said};
use crate::desk::hub::landing::main_line::main_checkout;
use crate::desk::hub::landing::tree_files::rev;
use crate::desk::hub::prelude::*;
use crate::desk::hub::turn::route::By;
use crate::desk::{CopyOn, DeskItem};

/// Why item `it`'s landing place can't change now, in a sentence; None while it can.
fn cant_change(it: &DeskItem) -> Option<String> {
    let said = |what: &str| Some(format!("#{} {what}, so where it lands can't change now", it.id));
    match it.state.as_str() {
        "done" | "dropped" => said("is done"),
        "to_check" => said("has landed and is with you to check"),
        "finishing" => said("is already landing"),
        _ if it.remote.is_some() || it.on_machine.is_some() => said("works on another machine"),
        _ if it.tree.as_ref().is_some_and(|t| t.in_place) => said("works in the project's own folder"),
        _ if it.tree.as_ref().is_some_and(|t| !t.addon_of.is_empty()) || it.copy_on.as_ref().is_some_and(|c| !c.cue.is_empty()) => said("is the add-on's work, which lands on its own branch"),
        _ => None,
    }
}

/// `name` as a branch you can type here: git takes it (`git check-ref-format --branch`), it isn't the main line
/// (`main_line`) and isn't one of Cue's own item branches (`desk/…`). The name trimmed, or why not.
pub(crate) fn branch_ok(repo: &str, name: &str, main_line: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("type a branch name".into());
    }
    if name == main_line || name == "main" || name == "master" {
        return Err(format!("\"{name}\" is the main line: pick main instead"));
    }
    if name.starts_with("desk/") {
        return Err("names starting with desk/ are Cue's own: pick another".into());
    }
    if name.starts_with('-') || git("", repo, &[], &["check-ref-format", "--branch", name]).is_none() {
        return Err(format!("\"{name}\" isn't a name git takes for a branch"));
    }
    Ok(name.to_string())
}

impl Hub {
    /// You picked where item `id` lands on its page: `branch` "" for main, else that branch. Ok: the item as shown now;
    /// Err: why not, in a sentence.
    pub(crate) fn desk_item_branch(&self, id: &str, branch: &str) -> Result<DeskItem, String> {
        let id = self.read(|st| st.desk.canon(id));
        let it = self.read(|st| st.desk.item(&id).cloned()).ok_or_else(|| format!("there's no item #{id}"))?;
        if let Some(no) = cant_change(&it) {
            return Err(no);
        }
        // The repository it lands in: its copy's, the one the lead gave it, the one it was routed to, else its Desk's.
        let folder = it.tree.as_ref().map(|t| t.repo.clone()).or_else(|| it.copy_on.as_ref().map(|c| c.repo.clone())).or_else(|| it.in_repo.as_ref().map(|r| r.repo.clone())).or_else(|| self.desk_folder(&it.project)).unwrap_or_default();
        let Some((repo, main_line)) = main_checkout(&folder) else {
            return Err(format!("#{id}'s project isn't in a git repository, so it has no branches"));
        };
        let want = if branch.trim().is_empty() { String::new() } else { branch_ok(&repo, branch, &main_line)? };
        let now = now_ms();
        let mut fx = Effects::default();
        match it.tree.clone() {
            // Its copy is made: its branch renamed where it is, its work kept.
            Some(t) => {
                let to = if !want.is_empty() {
                    want.clone()
                } else if !t.keep {
                    return self.item_shown(&id).ok_or_else(|| "no such item".into());
                } else {
                    crate::desk::hub::landing::unlanded::own_branches(&id).into_iter().find(|b| rev(&repo, &format!("refs/heads/{b}")).is_none()).ok_or_else(|| format!("#{id}'s own branches are taken: take its copy back first"))?
                };
                if to == t.branch {
                    return self.item_shown(&id).ok_or_else(|| "no such item".into());
                }
                if rev(&repo, &format!("refs/heads/{to}")).is_some() {
                    return Err(format!("#{id} works in a copy on {} already, and a branch named {to} exists: pick a new name", t.branch));
                }
                git_said("", &t.path, &[], &["branch", "-m", &t.branch, &to]).map_err(|e| crate::desk::hub::landing::git::because(format!("git couldn't rename {}", t.branch), &e))?;
                let on = !want.is_empty();
                let told = self.write(|st| {
                    let i = st.desk.item_mut(&id)?;
                    let tr = i.tree.as_mut()?;
                    tr.branch = to.clone();
                    tr.keep = on;
                    i.copy_on = on.then(|| CopyOn { repo: repo.clone(), branch: to.clone(), cue: String::new(), picked: true });
                    i.updated = secs(now);
                    fx.items.push(id.clone());
                    (i.state == "working").then(|| i.holder.as_ref().map(|h| h.to().to_string())).flatten()
                });
                if let Some(to_sid) = told {
                    let words = if on {
                        format!("Desk item #{id}: its page now says it lands on branch {to}. Your copy at {} is on {to} now (its work kept). At your DONE, Cue commits everything in it on {to} and leaves it there: nothing goes to main.", t.path)
                    } else {
                        format!("Desk item #{id}: its page now says it lands on main again. Your copy at {} is on {to} now (its work kept). At your DONE, it lands on main as usual.", t.path)
                    };
                    fx.sends.push(crate::desk::hub::core::desk::kinded((to_sid, words), crate::sessions::Kind::Route));
                }
            }
            // No copy yet: on a branch, the copy it gets as it starts (now, when at work), as the lead's COPY gives one.
            None if !want.is_empty() => {
                let project = it.project.clone();
                let said = self.write(|st| {
                    let by = By { name: "You", sid: "" };
                    let r = crate::desk::hub::landing::named_copy::copy_said(st, &project, &by, &id, Ok((repo.clone(), String::new())), &want, "picked on its page", now, &mut fx);
                    if let Some(c) = st.desk.item_mut(&id).and_then(|i| i.copy_on.as_mut()) {
                        c.picked = true;
                    }
                    r
                });
                said?;
            }
            None => {
                self.write(|st| {
                    if let Some(i) = st.desk.item_mut(&id).filter(|i| i.copy_on.is_some()) {
                        i.copy_on = None;
                        i.updated = secs(now);
                        fx.items.push(id.clone());
                    }
                });
            }
        }
        self.desk_done(fx);
        self.changed();
        self.item_shown(&id).ok_or_else(|| "no such item".into())
    }
}
