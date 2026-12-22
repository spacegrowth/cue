//! STOP: #<id>, from a lead (#1912): the turn of the session holding the item is stopped at once, as your Stop (Esc)
//! does. The item stays with it, its work is kept, and a message kept for it till its turn ended goes right after.

use super::*;

/// The lead said to stop item `id`'s session: that session goes in `fx.stops`, stopped a moment later. Refused (no
/// such item on Desk `project`, nobody holding it, a crew member's, its session gone or not at work): what the lead
/// is told.
pub(super) fn stop_said(st: &Store, project: &str, id: &str, fx: &mut Effects) -> Option<String> {
    let id = &st.desk.canon(id);
    let no = |why: String| Some(format!("Refused: STOP: #{id}: {why}"));
    let Some(it) = st.desk.item(id).filter(|i| i.project == project) else {
        return no(format!("this Desk has no item #{id}."));
    };
    let Some(h) = it.holder.as_ref() else {
        return no(format!("nobody holds #{id}, so there's no session to stop."));
    };
    if h.kind == "crew" {
        return no(format!("#{id} is with a crew member, not a session: stop it with CREW STOP."));
    }
    let Some(s) = st.sessions.get(&h.sid) else {
        return no(format!("{}, the session that held #{id}, is gone.", h.name));
    };
    if matches!(s.state.as_str(), "" | "idle" | "waiting" | "stopped" | "ended") && s.queued.is_none() && s.held.is_none() {
        return Some(format!("STOP: #{id}: nothing to stop: {} isn't in a turn (it's at its prompt).", h.name));
    }
    if !fx.stops.contains(&h.sid) {
        fx.stops.push(h.sid.clone());
    }
    None
}

impl Hub {
    /// `desk_done`'s RENAME: and STOP: lines (#1849, #1912), each done a moment later, off the store's lock: a rename
    /// as ✎ does (it may type /rename into a terminal; an agent that doesn't take it gets the chat's rename notice),
    /// a stop as your Stop does (Esc into a terminal; a message kept for it till its turn ended goes right after).
    pub(crate) fn desk_renames_and_stops(&self, renames: Vec<(String, String)>, stops: Vec<String>) {
        for (sid, name) in renames {
            self.later(0, move |h| {
                if let Err(e) = h.rename(&sid, &name) {
                    eprintln!("cue: desk: the lead's rename of {sid}: {e}");
                }
            });
        }
        for sid in stops {
            self.later(0, move |h| {
                if let Err(e) = h.interrupt_noted(&sid, "⏹ the Desk lead stopped it") {
                    eprintln!("cue: desk: the lead's stop of {sid}: {e}");
                }
            });
        }
    }
}
