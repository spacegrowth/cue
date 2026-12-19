//! Open Desk sessions still under the names Cue gave them before #1722 ("cue-1413"): renamed for their work, as a new
//! one is named, once. Their item's number goes on them, so "cue-1413" still reaches them, and a name you give one
//! later is kept.

use crate::hub::{Hub, Store};

impl Hub {
    /// Each open session still under its old Desk name, renamed for its item's work (`desk_session_name`), as a rename
    /// of yours would (its agent told too). Cheap when there are none: called on the activity tick.
    pub(crate) fn desk_name_old_sessions(&self) {
        for (sid, project, id) in self.read(old_named) {
            // Its number first: from here on it's never looked at again, whatever happens to the rename.
            self.write(|st| st.sessions.set_item_no(&sid, &id));
            let name = self.desk_session_name(&project, &id);
            if let Err(e) = self.rename(&sid, &name) {
                eprintln!("cue: desk: couldn't rename {sid} for #{id}: {e}");
            }
        }
    }
}

/// (session, Desk, item) of each open session going by the name Cue gave it for a Desk item before #1722
/// ("<desk>-<n>", "<desk>-<n>-2"), with no item number on it yet: that item still on the Desk, and of its project.
pub(crate) fn old_named(st: &Store) -> Vec<(String, String, String)> {
    st.sessions
        .iter()
        .filter(|s| s.item_no.is_empty() && !s.name.is_empty())
        .filter_map(|s| {
            numbers_in(&s.name).into_iter().find_map(|id| {
                let it = st.desk.item(id)?;
                let own = crate::desk::session_name::old_number(st.desk.name_of(&it.project), &s.name) == Some(id);
                (own && st.desk.project_of(&it.project) == s.project).then(|| (s.origin.session_id.clone(), it.project.clone(), id.to_string()))
            })
        })
        .collect()
}

/// Each number an old name may end in, after a "-" that only digits and dashes follow: a Desk's own name may have
/// some too ("app-2-1413-2" → "2", "1413").
fn numbers_in(name: &str) -> Vec<&str> {
    name.char_indices()
        .filter(|&(i, c)| c == '-' && name[i + 1..].starts_with(|d: char| d.is_ascii_digit()) && name[i + 1..].chars().all(|d| d.is_ascii_digit() || d == '-'))
        .map(|(i, _)| name[i + 1..].split('-').next().unwrap_or_default())
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_numbers_in_an_old_name() {
        assert_eq!(super::numbers_in("cue-1413"), ["1413"]);
        assert_eq!(super::numbers_in("cue-mini-1413-2"), ["1413", "2"]);
        assert_eq!(super::numbers_in("app-17-1413"), ["17", "1413"]);
        assert!(super::numbers_in("cue-lead").is_empty());
        assert!(super::numbers_in("Pi MCP servers 1413").is_empty());
    }
}
