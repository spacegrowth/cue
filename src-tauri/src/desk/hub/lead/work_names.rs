//! Open Desk sessions still under the names Cue gave them before #1722 ("cue-1413"): renamed for their work, as a new
//! one is named, once. Their item's number goes on them, so "cue-1413" still reaches them, and a name you give one
//! later is kept.

use crate::hub::{Hub, Store};

impl Hub {
    /// Each open session still under its old Desk name, renamed for its item's work (`desk_session_name`), as a rename
    /// of yours would (its agent told too). Cheap when there are none: called on the activity tick.
    pub(crate) fn desk_name_old_sessions(&self) {
        self.desk_holders_follow();
        for (sid, project, id) in self.read(old_named) {
            // Its number first: from here on it's never looked at again, whatever happens to the rename.
            self.write(|st| st.sessions.set_item_no(&sid, &id));
            let name = self.desk_session_name(&project, &id);
            if let Err(e) = self.rename(&sid, &name) {
                eprintln!("cue: desk: couldn't rename {sid} for #{id}: {e}");
            }
            self.write(|st| st.sessions.cue_named(&sid));
        }
        self.desk_names_follow_items();
    }

    /// Each open Desk session put to another item (routed or given it) while it still goes by the name Cue gave it
    /// (#1776): that item's number goes on it and it's renamed for that item's work, as a new session for it would be,
    /// so its name matches the #number under it. One you or its agent renamed keeps its name.
    pub(crate) fn desk_names_follow_items(&self) {
        for (sid, project, id, mine) in self.read(moved_on) {
            self.write(|st| st.sessions.set_item_no(&sid, &id));
            // Its own name isn't in the way of its new one.
            let taken: Vec<String> = self.names_taken().into_iter().filter(|n| !n.eq_ignore_ascii_case(&mine)).collect();
            let (desk, title) = self.read(|st| (st.desk.name_of(&project).to_string(), st.desk.item(&id).map(|i| i.title.clone()).unwrap_or_default()));
            let name = crate::desk::session_name::name_for(&desk, &id, &title, &taken);
            if let Err(e) = self.rename(&sid, &name) {
                eprintln!("cue: desk: couldn't rename {sid} for #{id}: {e}");
            }
            self.write(|st| st.sessions.cue_named(&sid));
        }
    }
}

/// (session, its item's project, the item, the name it goes by) of each open Desk session at work on an item other
/// than its own (`Session::item_no`), no longer at work on that one, and still under the name Cue gave it: the one it
/// kept (`cue_name`), else, named before that was kept, one Cue gives its item (`session_name::cue_gave`).
pub(crate) fn moved_on(st: &Store) -> Vec<(String, String, String, String)> {
    fn working<'a>(st: &'a Store, sid: &'a str) -> impl Iterator<Item = &'a crate::desk::DeskItem> {
        st.desk.items.iter().filter(move |i| i.state == "working" && i.holder.as_ref().is_some_and(|h| h.kind != "crew" && h.sid == sid))
    }
    st.sessions
        .iter()
        .filter(|s| !s.item_no.is_empty() && !s.name.is_empty() && !s.you_named && st.desk.lead_of(&s.origin.session_id).is_none())
        .filter_map(|s| {
            let sid = s.origin.session_id.as_str();
            if working(st, sid).any(|i| i.id == s.item_no) {
                return None;
            }
            let on = working(st, sid).max_by_key(|i| i.updated)?;
            let cue = if s.cue_name.is_empty() {
                st.desk.item(&s.item_no).is_some_and(|it| crate::desk::session_name::cue_gave(st.desk.name_of(&it.project), &s.item_no, &it.title, &s.name))
            } else {
                s.name == s.cue_name
            };
            cue.then(|| (sid.to_string(), on.project.clone(), on.id.clone(), s.name.clone()))
        })
        .collect()
}

impl Hub {
    /// Session `sid` renamed (by you, or `desk_name_old_sessions`): every item it holds, held or is next for says its
    /// new name, so once it closes the Desk and its block still call it that, not the name it had when it took the item.
    /// The name cleared: the one it goes by now (Claude's, else its folder's).
    pub(crate) fn desk_holder_renamed(&self, sid: &str) {
        let fx = self.write(|st| {
            let mut fx = crate::desk::hub::core::desk::Effects::default();
            let Some(s) = st.sessions.get(sid) else { return fx };
            let (name, no) = (crate::desk::hub::core::desk::shown_name(s), s.item_no.clone());
            fx.items = holder_named(&mut st.desk.items, sid, &name, &no);
            fx
        });
        self.desk_done(fx);
    }

    /// Every open holder's name and item number on the items it holds or is next for, as it goes by now: a rename
    /// made some other way (its agent's own, one made before #1722's fix) is followed too. Cheap when all agree.
    pub(crate) fn desk_holders_follow(&self) {
        let stale: Vec<String> = self.read(|st| {
            let mut sids: Vec<String> = st.desk.items.iter().flat_map(|it| [it.holder.as_ref(), it.next_for.as_ref()]).flatten()
                .filter(|h| h.kind != "crew" && st.sessions.get(&h.sid).is_some_and(|s| h.name != crate::desk::hub::core::desk::shown_name(s) || h.item_no != s.item_no))
                .map(|h| h.sid.clone()).collect();
            sids.dedup();
            sids
        });
        for sid in stale {
            self.desk_holder_renamed(&sid);
        }
    }
}

/// Every item of `items` held (or next) by session `sid` under another name or number, given `name` and `no`: their
/// ids.
pub(crate) fn holder_named(items: &mut [crate::desk::DeskItem], sid: &str, name: &str, no: &str) -> Vec<String> {
    let mut ids = Vec::new();
    for it in items.iter_mut() {
        let mut changed = false;
        for h in [it.holder.as_mut(), it.next_for.as_mut()].into_iter().flatten() {
            if h.sid == sid && h.kind != "crew" && (h.name != name || h.item_no != no) {
                h.name = name.to_string();
                h.item_no = no.to_string();
                changed = true;
            }
        }
        if changed {
            ids.push(it.id.clone());
        }
    }
    ids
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
