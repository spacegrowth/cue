//! Closing a Desk (#1144): Close Desk in its lead's ⋯ menu. Nothing is deleted: its items, chats, decisions and
//! settings stay. The Desk is paused (desk/hub/away/pause.rs), so nothing new starts and nothing is sent to its
//! sessions, and its lead and every session on it close, each at a safe point: at once when it isn't working or asking
//! you something, else when that's over. A closed Desk leaves the top bar and the Desks menu and stays in All Desks,
//! marked closed, opened to look through only. Its Open again, or New Desk's Reopen on its folder, opens it again (#1183,
//! desk/hub/lead/mod.rs desk_reopen_closed), and so does its lead resumed from anywhere (#1218, desk_reopen_led_by);
//! a New Desk itself is always a new one.
//! Kept in config.json (`desk.closed`: { <desk id>: { since } }), so it holds across a restart.

use crate::desk::hub::prelude::*;

/// How often Cue tries again to close a closed Desk's sessions that were working or asking you something.
pub(crate) const CLOSE_AGAIN_MS: u64 = 15_000;
/// How long it keeps trying: a session still busy after that stays open.
const CLOSE_TRIES: u32 = 6 * 60 * 4;

/// Whether Desk `desk` is closed.
pub(crate) fn is_closed(desk: &str) -> bool {
    crate::config::load().pointer("/desk/closed").and_then(|m| m.get(desk)).is_some_and(Value::is_object)
}

/// When Desk `desk` was closed (ms), 0 when it's open: All Desks lists closed ones newest closed first.
pub(crate) fn closed_at(desk: &str) -> u64 {
    crate::config::load().pointer("/desk/closed").and_then(|m| m.get(desk)).and_then(|v| v.get("since")).and_then(Value::as_u64).unwrap_or(0)
}

/// The sessions of Desk `desk` (its lead, those on it, those holding its open items) that no open Desk has too.
fn its_sessions(st: &Store, desk: &str) -> Vec<String> {
    let belongs = |d: &str, sid: &str| st.desk.lead_sid(d) == Some(sid) || st.desk.on_desk(d, sid)
        || st.desk.items.iter().any(|i| i.project == d && i.state != "done" && i.state != "dropped" && i.holder.as_ref().is_some_and(|h| h.is(sid)));
    let mut sids: Vec<String> = st.desk.lead_sid(desk).map(str::to_string).into_iter()
        .chain(st.desk.members.get(desk).cloned().unwrap_or_default())
        .chain(st.desk.items.iter().filter(|i| i.project == desk && i.state != "done" && i.state != "dropped").filter_map(|i| i.holder.as_ref()).flat_map(|h| [h.sid.clone(), h.lead_sid.clone()]))
        .filter(|s| !s.is_empty()).collect();
    let mut seen = std::collections::HashSet::new();
    sids.retain(|s| seen.insert(s.clone()));
    let others: Vec<&String> = st.desk.spaces.keys().chain(st.desk.lead.keys()).chain(st.desk.members.keys()).filter(|d| d.as_str() != desk && !is_closed(d)).collect();
    sids.retain(|sid| !others.iter().any(|d| belongs(d, sid)));
    sids
}

impl Hub {
    /// Close Desk `id`: paused, marked closed, and each of its sessions closed now or once it's at a safe point.
    /// Returns the sessions left open for now (working or asking you something). Ok with nothing to do when it
    /// already was closed.
    pub(crate) fn desk_close(self: &Arc<Self>, id: &str) -> Result<Vec<String>, String> {
        let known = self.read(|st| st.desk.spaces.contains_key(id) || st.desk.lead.contains_key(id) || st.desk.items.iter().any(|i| i.project == id) || st.desk.members.contains_key(id));
        if id.trim().is_empty() || !known {
            return Err("no such Desk".into());
        }
        crate::config::update_with("desk.closed", |c| {
            let mut map = c.pointer("/desk/closed").cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
            if map.get(id).is_some_and(Value::is_object) {
                return Ok((None, ()));
            }
            map[id] = json!({ "since": now_ms() });
            Ok((Some(map), ()))
        })?;
        // Paused too: what's at work is told to stop at a safe point, nothing new starts or is sent. Its lead isn't
        // told (it's closing, pause.rs). A Desk paused already stays so.
        if self.read(|st| st.desk.lead.contains_key(id) || st.desk.items.iter().any(|i| i.project == id)) {
            self.desk_pause_set(id, true, ("You", ""), "Closing the Desk")?;
        }
        let left = self.desk_close_sessions(id);
        if !left.is_empty() {
            let id = id.to_string();
            self.later(CLOSE_AGAIN_MS, move |h| h.desk_close_again(&id, 1));
        }
        self.changed();
        Ok(left)
    }

    /// Each of closed Desk `id`'s sessions still open closed, when it can be: those left open (still working or
    /// asking you something).
    pub(crate) fn desk_close_sessions(self: &Arc<Self>, id: &str) -> Vec<String> {
        let sids = self.read(|st| its_sessions(st, id));
        sids.into_iter().filter(|sid| self.live_origin(sid).is_some()).filter(|sid| crate::hub::end_session(self, sid).is_err()).collect()
    }

    /// Closed Desk `id`'s sessions tried again (`tries` so far), and again later while some are left.
    fn desk_close_again(self: &Arc<Self>, id: &str, tries: u32) {
        if !is_closed(id) || self.desk_close_sessions(id).is_empty() || tries >= CLOSE_TRIES {
            return;
        }
        let id = id.to_string();
        self.later(CLOSE_AGAIN_MS, move |h| h.desk_close_again(&id, tries + 1));
    }

    /// The closed Desks session `sid` leads, opened again (#1218): a closed Desk's lead resumed from anywhere (the Board,
    /// Parked, History, search) brings its Desk back, as its Open again does. Done before the lead is back among the live sessions, so the closing
    /// that may still be trying (desk_close_again) never closes it again. Nothing when it leads no closed Desk.
    pub(crate) fn desk_reopen_led_by(&self, sid: &str) {
        let desks: Vec<String> = self.read(|st| st.desk.lead.iter().filter(|(d, l)| l.sid == sid && is_closed(d)).map(|(d, _)| d.clone()).collect());
        for d in desks {
            if let Err(e) = self.desk_reopen(&d) {
                eprintln!("cue: desk: couldn't open {d} again with its lead: {e}");
            }
        }
    }

    /// Desk `id` open again (New Desk's Reopen on its folder): no longer closed, and its pause lifted, so what was held goes.
    pub(crate) fn desk_reopen(&self, id: &str) -> Result<(), String> {
        let was = crate::config::update_with("desk.closed", |c| {
            let mut map = c.pointer("/desk/closed").cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
            let Some(was) = map.as_object_mut().and_then(|m| m.remove(id)) else { return Ok((None, None)) };
            Ok((Some(map), Some(was)))
        })?;
        if was.is_some() && crate::desk::hub::away::pause::is_paused(id) {
            self.desk_pause_set(id, false, ("You", ""), "Opened the Desk again")?;
        }
        self.changed();
        Ok(())
    }
}
