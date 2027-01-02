//! Where an item's work so far is, once nobody holds it (#2194). An item worked on another machine and taken off its
//! session keeps where that was (`DeskItem::remote`): its copy there may hold work Cue never fetched. So a new session
//! for it starts there again, in the same folder, not wherever the Desk's next new item would go; with that machine
//! away it waits for it, its row saying why (remote_place.rs `off_words`). You or the lead may name another place all
//! the same: then its lead and its new session are told what stays behind. Nothing there is ever touched for that.

use crate::desk::hub::core::desk::Effects;
use crate::desk::hub::landing::remote_item::{is_own_copy_there, is_remote_copy, pushed_when};
use crate::desk::hub::landing::tree_files::remove;
use crate::desk::hub::landing::trees::TREES;
use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, OnMachine, RemoteWork};

/// Where a new session for `it` goes back to its work: the machine ("" for this Mac) and its clone's folder there. None:
/// it has none on a machine, or you or the lead named another place for it.
pub(crate) fn back_to(it: &DeskItem) -> Option<OnMachine> {
    let r = it.remote.as_ref().filter(|r| !r.folder.is_empty())?;
    let named = it.on_machine.as_ref().map(|o| &o.machine).or(it.start_on.as_ref());
    if named.is_some_and(|m| *m != r.machine) {
        return None;
    }
    let folder = r.folder.trim_end_matches('/');
    let clone = if is_own_copy_there(folder, &it.id) { folder.strip_suffix(&format!("/{TREES}/desk-{}", it.id)).unwrap_or(folder) } else { folder };
    Some(OnMachine { machine: r.machine.clone(), folder: clone.to_string() })
}

/// The folder item `id`'s work is in on `machine` when that's the clone itself, not a copy of its own: its branch is out
/// there, so no copy can be made on it, and a new session goes on there. None while another item is worked there.
pub(crate) fn in_the_clone(st: &Store, id: &str, machine: &str) -> Option<String> {
    let r = st.desk.item(id)?.remote.as_ref().filter(|r| r.machine == machine && !is_own_copy_there(&r.folder, id))?;
    let same = |x: &RemoteWork| x.machine == r.machine && x.folder == r.folder;
    let taken = st.desk.items.iter().any(|i| i.id != id && matches!(i.state.as_str(), "working" | "finishing") && i.remote.as_ref().is_some_and(same));
    (!taken).then(|| r.folder.clone())
}

/// The machine `it` waits for, queued with nobody on it, because its work is there.
pub(crate) fn waits_for(it: &DeskItem) -> Option<String> {
    let waits = it.state == "queued" && it.holder.is_none() && it.room_wait;
    back_to(it).filter(|o| waits && !o.machine.is_empty()).map(|o| o.machine)
}

/// What `it`'s lead is told beside its wait: why it's for that machine only, and how to start it elsewhere.
pub(crate) fn lead_words(it: &DeskItem) -> String {
    waits_for(it).map(|m| {
        let on = crate::machines::display_name(&m);
        format!("; its work so far is on {on}, so it starts there again (to start it elsewhere without what Cue hasn't fetched, only on the owner's word: ROUTE: #{} -> new | on: <this Mac or another machine>)", it.id)
    }).unwrap_or_default()
}

/// Item `it` goes on with another holder than where its work `r` is: its lead told what comes along and what stays.
fn note_left(st: &mut Store, it: &DeskItem, r: &RemoteWork, now: u64) {
    if r.machine.is_empty() {
        return;
    }
    let on = crate::machines::display_name(&r.machine);
    let what = if r.pushed_at > 0 && !r.sha.is_empty() {
        format!("goes on with what was done on {on} as Cue last fetched it, {}. Anything newer", pushed_when(r.pushed_at))
    } else {
        format!("goes on without what was done on {on}: none of it reached Cue. It")
    };
    let words = format!("#{} ({}) {what} stays there, in {}, as it is. Tell the owner.", it.id, it.title, r.folder);
    let key = format!("left:{}:{}:{now}", r.machine, r.folder);
    crate::desk::hub::lead::feed::note(st, &it.project, &it.id, crate::desk::feed::ChangeKind::Machine, words, &key, now);
}

/// Item `id`'s new holder told, with its brief in `fx`, that its work `r` on another machine never reached Cue. (Work
/// that did is carried over and said then: remote_item.rs `carry_moved`, `remote_line`.)
pub(crate) fn brief_left(st: &Store, id: &str, r: &RemoteWork, fx: &mut Effects) {
    let Some(to) = st.desk.item(id).and_then(|i| i.holder.as_ref()).map(|h| h.to().to_string()) else { return };
    if r.machine.is_empty() || r.pushed_at > 0 {
        return;
    }
    let marker = crate::desk::brief_marker(id);
    if let Some((_, text, _)) = fx.sends.iter_mut().find(|(s, text, _)| *s == to && text.contains(&marker)) {
        text.push_str(&format!(
            "\n#{id} was worked on {on} before. None of what was done there reached Cue, so you start without it. It stays on {on}, in {} on {}; say so in your answer.",
            r.folder,
            r.branch,
            on = crate::machines::display_name(&r.machine),
        ));
    }
}

impl Hub {
    /// Item `id`'s remote work forgotten (its holder moved), its lead told what stays there (#2194): its copy here of
    /// that work goes, and what was fetched. The work let go.
    pub(super) fn remote_drop(&self, id: &str) -> Option<RemoteWork> {
        let old = self.desk_saving(|| {
            let it = self.write(|st| {
                let i = st.desk.item_mut(id).filter(|i| i.remote.is_some())?;
                // Work pushed from there: its next holder starts from it (#598), its fetched commit kept here for that.
                let r = i.remote.take()?;
                if r.pushed_at > 0 && !r.sha.is_empty() {
                    i.pushed_before = Some(r.clone());
                }
                let t = i.tree.take_if(|t| is_remote_copy(t, id));
                let i = i.clone();
                note_left(st, &i, &r, now_ms());
                Some((st.desk.item(id).cloned().unwrap_or(i), t, r))
            });
            if let Some((i, _, _)) = &it {
                crate::db::desk_put_item(i);
            }
            it
        });
        let (_, t, r) = old?;
        if let Some(t) = t {
            remove(&t);
        }
        self.later(0, |h| h.desk_feed_send());
        self.changed();
        Some(r)
    }
}
