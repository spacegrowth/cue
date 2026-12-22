//! A Desk's identity and workspace. Existing project-keyed records remain valid Desk identities.

use crate::desk::hub::prelude::*;
use crate::desk::model::DeskSpace;

impl Hub {
    pub(crate) fn desk_name(&self, id: &str) -> String {
        self.read(|st| st.desk.name_of(id).to_string())
    }

    pub(crate) fn desk_claim_lead(&self, id: &str, sid: &str) -> Result<(), String> {
        self.write(|st| {
            let other = st.desk.lead_of(sid).or_else(|| st.desk.run.lead_claims.get(sid).cloned());
            if other.is_some_and(|other| other != id) {
                return Err("that session already runs or is joining another Desk as its lead".into());
            }
            st.desk.run.lead_claims.insert(sid.to_string(), id.to_string());
            Ok(())
        })
    }

    pub(crate) fn desk_put_space(&self, space: DeskSpace) -> Result<(), String> {
        self.desk_saving(|| -> Result<(), String> {
            crate::db::desk_put_space(&space)?;
            self.write(|st| { st.desk.spaces.insert(space.id.clone(), space); });
            Ok(())
        })?;
        self.changed();
        Ok(())
    }

    pub(crate) fn desk_rename(&self, id: &str, name: &str) -> Result<(), String> {
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if name.is_empty() || name.chars().count() > 80 {
            return Err("a Desk needs a name of 1–80 characters".into());
        }
        self.desk_saving(|| -> Result<(), String> {
            let mut space = self.read(|st| st.desk.spaces.get(id).cloned()).ok_or("no such Desk")?;
            space.name = name;
            crate::db::desk_put_space(&space)?;
            self.write(|st| { st.desk.spaces.insert(id.to_string(), space); });
            Ok(())
        })?;
        self.changed();
        Ok(())
    }
    /// Delete a Desk; its sessions and files remain untouched.
    pub(crate) fn desk_delete(&self, id: &str) -> Result<(), String> {
        self.desk_delete_selected(id, &[]).map(|_| ())
    }

    /// Atomically select only this Desk's unshared sessions while removing its records.
    pub(crate) fn desk_delete_selected(&self, id: &str, selected: &[String]) -> Result<Vec<String>, String> {
        let eligible = self.desk_saving(|| -> Result<Vec<String>, String> {
            let eligible = self.write(|st| {
                if !st.desk.spaces.contains_key(id) && !st.desk.lead.contains_key(id) && !st.desk.items.iter().any(|i| i.project == id) && !st.desk.members.contains_key(id) { return Err("no such Desk".to_string()); }
                if st.desk.run.starting.contains_key(id) || st.desk.items.iter().any(|i| i.project == id && st.desk.run.finish_claims.contains(&i.id)) {
                    return Err("The Desk is starting or finishing work. Try again when it finishes.".to_string());
                }
                let belongs = |desk: &str, sid: &str| st.desk.lead.get(desk).is_some_and(|l| l.sid == sid)
                    || st.desk.members.get(desk).is_some_and(|m| m.iter().any(|s| s == sid))
                    || st.desk.items.iter().any(|i| i.project == desk && i.state != "done" && i.holder.as_ref().is_some_and(|h| h.is(sid)));
                Ok(selected.iter().filter(|sid| belongs(id, sid) && !st.desk.spaces.keys().chain(st.desk.lead.keys()).chain(st.desk.members.keys()).chain(st.desk.items.iter().map(|i| &i.project)).any(|other| other != id && belongs(other, sid))).cloned().collect::<Vec<String>>())
            })?;
            // The database is written off the store's lock; the Desk's saves stay held throughout, so no other
            // save lands in between.
            crate::db::desk_delete(id)?;
            self.write(|st| {
                let ids: Vec<String> = st.desk.items.iter().filter(|i| i.project == id).map(|i| i.id.clone()).collect();
                st.desk.spaces.remove(id);
                st.desk.items.retain(|i| i.project != id);
                st.desk.decisions.retain(|d| d.project != id);
                st.desk.lead.remove(id);
                st.desk.members.remove(id);
                st.desk.feed.remove(id);
                st.desk.holds.retain(|h| h.desk != id);
                st.desk.bands.retain(|b| b.from != id && b.to != id);
                st.desk.run.lead_claims.retain(|_, desk| desk != id);
                for item in ids {
                    st.desk.run.done_told.remove(&item);
                    st.desk.run.nudged.remove(&item);
                    st.desk.run.left_said.remove(&item);
                    st.desk.run.sent_at.remove(&item);
                }
            });
            Ok(eligible)
        })?;
        // Its lead's changes kept for Undo (#1258) go with it.
        crate::desk::hub::lead::lands::undo_forget(id);
        self.changed();
        Ok(eligible)
    }

    /// Once after start (#1869): each Desk on this Mac whose saved project isn't its folder's (made while its
    /// repository's lookup was out, a folder put in a project above the repository took it) gets its folder's.
    /// Off the store's lock, each folder looked up first; one whose lookup doesn't come back is left as it is.
    pub(crate) fn desk_settle_projects(&self) {
        let spaces: Vec<DeskSpace> = self.read(|st| st.desk.spaces.values().cloned().collect());
        for space in spaces {
            let Some(project) = settled_project(&space, crate::model::project_at_known) else { continue };
            eprintln!("cue: desk: {} ({}) is of {project}, not {}: its folder's project", space.name, space.id, space.project);
            let now = self.read(|st| st.desk.spaces.get(&space.id).cloned());
            if let Some(now) = now.filter(|n| n.project == space.project) {
                if let Err(e) = self.desk_put_space(DeskSpace { project, ..now }) {
                    eprintln!("cue: desk: couldn't put {}'s project right: {e}", space.id);
                }
            }
        }
    }

    pub(crate) fn desk_session_shared(&self, sid: &str) -> bool {
        self.read(|st| st.desk.lead.values().any(|l| l.sid == sid) || st.desk.members.values().any(|m| m.iter().any(|s| s == sid)) || st.desk.items.iter().any(|i| i.state != "done" && i.holder.as_ref().is_some_and(|h| h.is(sid))))
    }

}

/// The project Desk `space` should have, when it isn't the one it has: its folder's (`project_of`, the folder's
/// repository looked up first; None when that lookup doesn't come back). Only for a Desk on this Mac with a folder
/// still there: another machine's folder is never looked at here.
fn settled_project(space: &DeskSpace, project_of: impl Fn(&str) -> Option<String>) -> Option<String> {
    if !space.machine.is_empty() || space.folder.is_empty() || !std::path::Path::new(&space.folder).is_dir() {
        return None;
    }
    project_of(&space.folder).filter(|p| !p.is_empty() && *p != space.project)
}

/// The saved Desks' projects put right once, on a thread of their own (`desk_settle_projects`).
pub(crate) fn settle_projects_later(hub: &std::sync::Arc<Hub>) {
    let hub = hub.clone();
    std::thread::spawn(move || hub.desk_settle_projects());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn space(folder: &str, project: &str, machine: &str) -> DeskSpace {
        DeskSpace { id: "desk-1".into(), name: "web-desk".into(), project: project.into(), folder: folder.into(), machine: machine.into(), ..Default::default() }
    }

    #[test]
    fn a_desk_whose_saved_project_isnt_its_folders_gets_its_folders() {
        let here = std::env::temp_dir().to_string_lossy().to_string();
        assert_eq!(settled_project(&space(&here, "other-app", ""), |_| Some("web-app".into())), Some("web-app".into()));
        assert_eq!(settled_project(&space(&here, "web-app", ""), |_| Some("web-app".into())), None, "already right");
        assert_eq!(settled_project(&space(&here, "other-app", ""), |_| None), None, "its folder unread: left as it is");
        assert_eq!(settled_project(&space(&here, "other-app", "build-box"), |_| Some("web-app".into())), None, "another machine's folder: never looked at here");
        assert_eq!(settled_project(&space("/no/such/folder", "other-app", ""), |_| Some("web-app".into())), None, "a folder gone: left as it is");
    }
}
