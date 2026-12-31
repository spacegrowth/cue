//! The words Cue opened each of an item's sessions with (#2088, desk/summary.rs): each brief, as the session gets it,
//! kept on its item as it's saved (`Hub::desk_save`), whatever sent it (a first start, a send-back to a fresh session,
//! a move, the queue), so its page can show them.

use crate::desk::hub::core::desk::{as_delivered, shown_name, Effects};
use crate::desk::hub::prelude::*;

/// Each item brief in `fx` (`crate::desk::handed_words`, found by its `brief_marker`) kept on its item, named by whom
/// it went to: the item's holder by its name when it's the one sent it, else the session. Each item given one is saved.
pub(crate) fn keep(st: &mut Store, fx: &mut Effects, now: u64) {
    let marker = crate::desk::brief_marker("");
    let marker = marker.trim_end_matches(':');
    let mut saved = Vec::new();
    for (to, text, _) in &fx.sends {
        let Some(at) = text.find(marker) else { continue };
        let Some(id) = crate::desk::parse::id_of(&text[at + marker.len()..]) else { continue };
        let id = st.desk.canon(&id);
        let session = st.sessions.get(to).map(shown_name).filter(|n| !n.is_empty());
        let Some(it) = st.desk.item_mut(&id) else { continue };
        let holder = it.holder.as_ref().filter(|h| h.to() == to).map(|h| h.name.clone()).filter(|n| !n.is_empty());
        it.briefed(&holder.or(session).unwrap_or_else(|| to.clone()), &as_delivered(text), now);
        saved.push(id);
    }
    for id in saved {
        if !fx.said.contains(&id) {
            fx.said.push(id);
        }
    }
}
