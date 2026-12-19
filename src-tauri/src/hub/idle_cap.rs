//! At most so many idle sessions on a Desk (#1715): on top of the days rule (close_cold.rs), a Desk with more idle
//! sessions than its limit (`IDLE_MAX`, 12 unless its Limits say) has the longest idle closed, as Close does, until it's
//! back at its limit or none left can close. Idle: a session Cue runs at its prompt, not the Desk's lead. One closes
//! only as close_cold's do (never starred, pinned, asking you, with anything going, on a machine Cue can't reach), and
//! never while it holds an item that isn't done (#1738: one waiting for your check too, as close_cold: its chat is
//! where you read its work and ask about it, and an item's page shows nothing of a closed holder's). Nor one that
//! changed lately (`CAP_GRACE_MS`): it just answered you, so you're reading it or writing to it. A closed holder is
//! resumed by a Send back, a note or a question to it (desk_wake_holder). Under the same yes as close_cold
//! (config::close_cold).

use super::*;
use crate::desk::lands::limits::IDLE_MAX;
use crate::sessions::Session;

/// How long a session stays open at its prompt before the limit may close it (#1738): on a Desk over its limit whose
/// other idle sessions can't close, the one that just ended its turn would otherwise close on the next tick, its
/// answer to you leaving the chat you're reading.
pub(crate) const CAP_GRACE_MS: u64 = 10 * 60 * 1000;

/// Whether `s` is idle: Cue runs it and it's at its prompt.
fn idle(s: &Session) -> bool {
    s.origin.hosted && matches!(s.state.as_str(), "waiting" | "stopped") && s.since_ms > 0
}

/// Whether idle `s` can close to bring its Desk under its limit at `now` (see the module's note).
pub(crate) fn can_close_over_cap(st: &Store, s: &Session, now: u64) -> bool {
    let sid = s.origin.session_id.as_str();
    if !idle(s) || s.starred_ms > 0 || s.pinned_ms > 0 || st.desk.lead_of(sid).is_some() {
        return false;
    }
    if now.saturating_sub(s.since_ms) < CAP_GRACE_MS {
        return false;
    }
    if !s.origin.machine.is_empty() && st.unreachable.contains(&s.origin.machine) {
        return false;
    }
    // Any item not done keeps its holder open, one waiting for your check too (#1738).
    let holds = st.desk.items.iter().any(|i| !matches!(i.state.as_str(), "done" | "dropped") && i.holder.as_ref().is_some_and(|h| h.is(sid)));
    let asks = st.items.iter().any(|i| i.origin.session_id == sid && i.kind != "waiting");
    !holds && !asks && super::rest::nothing_going(st, s)
}

/// The sessions to close at `now` to bring each Desk back to its limit, longest idle first: ids.
pub(crate) fn over_cap(st: &Store, now: u64) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for desk in st.desk.lead.keys() {
        // Oldest first (routable sorts by since).
        let idle_ones: Vec<&Session> = crate::desk::hub::core::desk::routable(st, desk).into_iter().filter(|s| idle(s) && st.desk.lead_of(&s.origin.session_id).is_none()).collect();
        let cap = IDLE_MAX.of(desk) as usize;
        let mut over = idle_ones.len().saturating_sub(cap);
        for s in idle_ones {
            if over == 0 {
                break;
            }
            let sid = &s.origin.session_id;
            if can_close_over_cap(st, s, now) && !out.contains(sid) {
                out.push(sid.clone());
                over -= 1;
            }
        }
    }
    out
}

impl Hub {
    /// Close the longest idle sessions of each Desk over its limit, once you said yes (see the module's note).
    pub(crate) fn close_over_cap(&self) {
        if crate::config::close_cold() != Some(true) {
            return;
        }
        for sid in self.read(|st| over_cap(st, now_ms())) {
            self.close_one_if(&sid, "one of the longest idle past its Desk's limit", can_close_over_cap);
        }
    }

    /// Desk item `id`'s holder, closed (by Close, or before #1738 by the limit above) while the item waits for your
    /// check or is open: resumed with its own conversation, so what's sent to it next (a Send back, a note) reaches
    /// it there. Nothing when it's open, its record is gone, or its machine can't be reached; then the usual way
    /// (a fresh session's hand-off) takes over. Whether it's open now.
    pub(crate) fn desk_wake_holder(&self, id: &str) -> bool {
        let gone = self.read(|st| {
            let it = st.desk.item(&st.desk.canon(id)).filter(|i| !matches!(i.state.as_str(), "done" | "dropped"))?;
            let h = it.holder.as_ref()?;
            let sid = h.to().to_string();
            (!sid.is_empty() && st.sessions.get(&sid).is_none() && !st.parked.iter().any(|p| p.session.origin.session_id == sid)).then_some(sid)
        });
        let Some(sid) = gone else { return false };
        let Ok(record) = super::resuming::closed_record(self, &sid) else { return false };
        let o = &record.session.origin;
        if !o.hosted || (!o.machine.is_empty() && self.read(|st| st.unreachable.contains(&o.machine))) {
            return false;
        }
        match super::resuming::resume_record(self, record, "") {
            Ok(_) => {
                eprintln!("cue: #{id}'s session {sid} was closed: resumed for what's sent to it");
                true
            }
            Err(e) => {
                eprintln!("cue: #{id}'s session {sid} couldn't be resumed: {e}");
                false
            }
        }
    }

    /// Lead `sid`'s turn says `text`: the closed holders it sends back to (a ROUTE of an item to check to its holder,
    /// with a why) or writes to (NOTE:) resumed first, as for your Send back (`desk_wake_holder`).
    pub(crate) fn desk_wake_for_lines(&self, sid: &str, text: &str) {
        use crate::desk::parse::Line;
        if !text.contains("ROUTE:") && !text.contains("NOTE:") || self.read(|st| st.desk.lead_of(sid).is_none()) {
            return;
        }
        for line in crate::desk::parse::lines(text) {
            let id = match line {
                Line::Note { id, .. } => id,
                Line::Route { id, to, why, .. } if !why.trim().is_empty() => {
                    let back = self.read(|st| st.desk.item(&st.desk.canon(&id)).is_some_and(|i| i.state == "to_check" && i.holder.as_ref().is_some_and(|h| h.name == to || h.sid == to)));
                    if !back {
                        continue;
                    }
                    id
                }
                _ => continue,
            };
            self.desk_wake_holder(&id);
        }
    }
}

