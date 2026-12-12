//! A machine the lead added to a Desk (#1641, desk/machine_add.rs): saved where the settings screen's Machines saves
//! it, noted in the Desk's Decisions as the lead's call, and that call's Undo puts the Desk's machines back as they
//! were (the "Done: … Undo" line in its Activity does the same). A machine new to Cue stays in Cue's machines after an
//! Undo: other Desks and sessions may use it, and + New → Machine removes it.

use crate::desk::hub::core::desk::Effects;
use crate::hub::Hub;
use serde_json::Value;

/// `set` (kind "machine_add") saved for Desk `desk`: the machine added to Cue's first when it's new there, then to
/// the Desk's machines with its folder.
pub(crate) fn save(desk: &str, set: &Value) -> Result<(), String> {
    let machine = set["machine"].as_str().unwrap_or_default();
    if set["new"].as_bool() == Some(true) && crate::machines::get(machine).is_none() {
        crate::machines::add(machine, machine)?;
    }
    let list: Vec<String> = set["machines"].as_array().map(|a| a.iter().filter_map(|m| m.as_str().map(str::to_string)).collect()).unwrap_or_default();
    let folders = [(machine.to_string(), set["folder"].as_str().unwrap_or_default().to_string())].into_iter().collect();
    crate::desk::machine_pref::save_many(desk, &list, &folders).map(drop)
}

impl Hub {
    /// The lead's added machine (`words`, its change `change`) noted in Desk `desk`'s Decisions as its call.
    pub(crate) fn desk_machine_added(&self, desk: &str, lsid: &str, words: &str, why: &str, change: &str) {
        let now = crate::clock::now_ms();
        let mut fx = Effects::default();
        self.write(|st| {
            let by = st.desk.lead.get(desk).map(|l| l.name.clone()).unwrap_or_else(|| "Lead".into());
            let text = format!("{}{}", words[..1].to_uppercase(), &words[1..]);
            crate::desk::hub::turn::route::decide(st, desk, None, &by, lsid, &text, why, now, &mut fx);
            if let Some(d) = st.desk.decisions.last_mut() {
                (d.call, d.minor, d.change) = (true, false, change.to_string());
            }
        });
        self.desk_done(fx);
    }

    /// Undo on decision `id` when it's a setting the lead saved (`change`): put back here (None: any other decision).
    /// Once Cue no longer has that change (it restarted), the lead is asked to undo it as for any call.
    pub(crate) fn desk_undo_change(&self, id: &str) -> Option<Result<String, String>> {
        let (desk, change, undo) = self.read(|st| st.desk.decisions.iter().find(|d| d.id == id).map(|d| (d.project.clone(), d.change.clone(), d.undo.clone())))?;
        if change.is_empty() || undo != "can" || !crate::desk::hub::lead::lands::undo_ids(&desk).contains(&change) {
            return None;
        }
        let r = self.desk_lands_undo(&desk, &change).map(|words| format!("Put back as it was: {words}"));
        if r.is_ok() {
            self.write(|st| st.desk.decisions.iter_mut().filter(|d| d.id == id).for_each(|d| d.undo = "asked".into()));
            self.desk_done(Effects { decisions: vec![id.to_string()], ..Default::default() });
        }
        Some(r)
    }
}
