//! What carries on across a restart of Cue as it was (#2174). Cue's own questions: a Desk lead's ASK, or Cue's Yes / No
//! card on its behalf, is nobody's process waiting, so it stays open to answer once Cue is back, and the lead that
//! asked still shows as asking you, not as stopped by the restart (its answer goes to it as a message, which starts
//! it again if need be). A hosted session picked up still running is back in the state the restart cut it from.

use super::{Hub, Store};
use crate::model::{Item, Origin};

/// What marks a card of Cue's own that it makes again by itself after a restart, when it still applies (a CHOICE
/// between two sessions, old copies, a full disk, a question Desks' leads couldn't settle): not kept, or it would
/// show twice. Its upload question after an install is asked only then, so it's kept (#2174, fault 5).
const REMADE: [&str; 4] = ["desk_peer", "desk_old", "desk_disk", "desk_to_user"];

/// Card `i` is kept across a restart of Cue: a finished turn's card, or a question in a Desk lead's chat (its ASK, or
/// Cue's own that isn't made again), which no agent's process waits on, its answer going back as a message. An ask an
/// agent's process waits on ends with it, and comes again if it still asks.
pub(crate) fn kept_across_restart(i: &Item) -> bool {
    let remade = REMADE.iter().any(|k| i.tool_input.get(*k).is_some_and(|v| !v.is_null()));
    i.kind == "waiting" || (i.desk && i.status == "pending" && i.lead_has.is_none() && !remade)
}

/// After the saved cards are back (`st.items`): each of Cue's own questions is answered as it was before (at its
/// prompt), and its session, which the restart showed as stopped, is asking you again. The sessions whose turn this
/// restart really cut, of `cut`.
pub(super) fn back(st: &mut Store, cut: Vec<String>) -> Vec<String> {
    let asking: Vec<String> = st
        .items
        .iter_mut()
        .filter(|i| i.desk && i.status == "pending")
        .map(|i| {
            i.at_prompt = true;
            i.origin.session_id.clone()
        })
        .collect();
    cut.into_iter().filter(|sid| !(asking.contains(sid) && st.sessions.back_as_cut(sid, "deciding"))).collect()
}

impl Hub {
    /// Hosted session `o`, picked up still running as process `pid` (`in_turn`: mid-turn now).
    pub(super) fn picked_up_running(&self, o: &Origin, pid: i32, in_turn: bool) {
        // Mid-turn as when Cue quit: at work as it was, its time at work going on from then (a quiet spell Cue told
        // its lead of is the same spell, not a new one from the restart). At its prompt with its helpers at work when
        // Cue quit: waiting on them still.
        // On a card that isn't kept (one Cue makes again, or its own ask, raised again as it's picked up): at its
        // prompt, never stopped by a restart that cut no turn (#2174, fault 5).
        let from = if in_turn { "working" } else { "agent" };
        let back = self.write(|st| st.sessions.back_as_cut(&o.session_id, from) || (!in_turn && st.sessions.back_from_cut(&o.session_id, "deciding", "waiting")));
        if back {
            self.changed();
        } else if in_turn {
            self.mark_state(&Origin { agent_pid: Some(pid), ..o.clone() }, "working");
        }
    }
}
