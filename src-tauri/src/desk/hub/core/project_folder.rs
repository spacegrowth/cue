//! The project folder a Desk is saved with, put right in its settings (#1987). New Desk opens on your last folder, so a
//! Desk named for one project could be started on another's; everything read from the folder (its suggested build
//! folders, its copies, what runs after landing, Ask me before) was then the other project's. Changing it moves
//! nothing: the Desk keeps its items, chats and settings, and an item with a copy or a repository of its own lands
//! where it was going. Undo is the same change back.

use crate::desk::hub::prelude::*;
use crate::desk::model::DeskSpace;

impl Hub {
    /// Desk `id`'s folder on this Mac set to `folder` ("~/" for your home), its project with it. Returns the folder
    /// before and now. Looks at the disk: never with the store held.
    pub(crate) fn desk_set_folder(&self, id: &str, folder: &str) -> Result<serde_json::Value, String> {
        let dir = crate::desk::hub::lead::folder_here(folder)?;
        let project = crate::model::project_at_known(&dir).ok_or_else(|| format!("Cue couldn't read {dir}'s repository in time: try again"))?;
        let before = self.desk_saving(|| -> Result<DeskSpace, String> {
            let before = self.read(|st| {
                let space = st.desk.spaces.get(id).cloned().ok_or("This Desk has no folder of its own to change.")?;
                if !space.machine.is_empty() {
                    return Err(format!("This Desk's folder is on {}: only one on this Mac can be changed here.", crate::machines::display_name(&space.machine)));
                }
                if st.desk.run.starting.contains_key(id) || st.desk.items.iter().any(|i| i.project == id && st.desk.run.finish_claims.contains(&i.id)) {
                    return Err("The Desk is starting or landing work. Try again when it finishes.".to_string());
                }
                Ok(space)
            })?;
            let now = DeskSpace { project: project.clone(), folder: dir.clone(), ..before.clone() };
            crate::db::desk_put_space(&now)?;
            self.write(|st| { st.desk.spaces.insert(id.to_string(), now); });
            Ok(before)
        })?;
        // Ask me before is the project's: one never asked keeps what this Desk asked, not the shorter default.
        if before.project != project && !crate::desk::one_way::asked_in(&crate::config::load(), &project) {
            let kinds: Vec<String> = crate::desk::one_way::kinds(&before.project).into_iter().map(str::to_string).collect();
            if let Err(e) = crate::desk::one_way::answer(&project, &kinds) {
                eprintln!("cue: desk: {id}'s Ask me before wasn't carried over to {project}: {e}");
            }
        }
        self.changed();
        Ok(serde_json::json!({ "before": before.folder, "folder": dir }))
    }
}

/// The repository most of Desk `desk`'s items were routed to, when it isn't the Desk's folder: the folder its settings
/// offer. "" when there's none. From memory only: read with the store held.
pub(crate) fn seems(st: &Store, desk: &str) -> String {
    let folder = crate::desk::hub::core::view::desk_folder(st, desk);
    if folder.is_empty() || !st.desk.spaces.contains_key(desk) {
        return String::new();
    }
    let mut all = 0;
    let mut by: std::collections::BTreeMap<&str, usize> = Default::default();
    for it in st.desk.items.iter().filter(|i| i.project == desk) {
        all += 1;
        if let Some(r) = it.in_repo.as_ref().filter(|r| !r.repo.is_empty()) {
            *by.entry(r.repo.as_str()).or_default() += 1;
        }
    }
    let Some((repo, n)) = by.into_iter().max_by_key(|(_, n)| *n) else { return String::new() };
    let own = crate::logs::repos::repo_root(&folder).map(|r| r.to_string_lossy().into_owned()).unwrap_or(folder);
    if n * 2 > all && n > 1 && repo.trim_end_matches('/') != own.trim_end_matches('/') { repo.to_string() } else { String::new() }
}
