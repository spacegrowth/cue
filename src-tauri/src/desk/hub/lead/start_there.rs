//! A Desk made for a folder on another machine (#1020) starts its new sessions on that machine (#2116): it has no
//! folder on this Mac to start them in. Saved with the Desk as it's made, before New Desk's own setting, so a place
//! picked there wins. One made before that had only the folder saved, and nothing it was given could start: it's put
//! right once as Cue starts, and its items that couldn't start go.

use super::new_start::room_wait;
use crate::desk::hub::core::desk::{Effects, NewStart};
use crate::desk::hub::prelude::*;

/// How a start with nowhere to go says so (run.rs `new_start_dir`).
pub(super) const NO_FOLDER: &str = "no folder known for";

/// The stuck Desks put right, on a thread of its own (`desk_settle_places`).
pub(crate) fn settle_later(hub: &Arc<Hub>) {
    let hub = hub.clone();
    std::thread::spawn(move || hub.desk_settle_places());
}

/// The items of Desk `desk` that couldn't start for want of a folder, nobody on them and no place named for them.
fn stuck(st: &Store, desk: &str) -> Vec<String> {
    let waits = |i: &&crate::desk::DeskItem| i.project == desk && matches!(i.state.as_str(), "new" | "queued") && i.holder.is_none() && i.next_for.is_none() && i.after.is_none();
    let nowhere = |i: &&crate::desk::DeskItem| i.start_failed.starts_with(NO_FOLDER) && i.start_on.is_none() && i.on_machine.is_none() && i.in_repo.is_none();
    st.desk.items.iter().filter(waits).filter(nowhere).map(|i| i.id.clone()).collect()
}

impl Hub {
    /// Each Desk whose folder is on another machine, with no place saved for its new sessions, starts them there from
    /// now, and its stuck items wait for room there: the queue's next look starts them (turn/queue.rs).
    pub(crate) fn desk_settle_places(&self) {
        let there: Vec<(String, String, String)> = self.read(|st| st.desk.spaces.values().filter(|d| !d.machine.is_empty()).map(|d| (d.id.clone(), d.machine.clone(), d.folder.clone())).collect());
        for (desk, machine, folder) in there {
            match crate::desk::machine_pref::start_there(&desk, &machine, &folder) {
                Ok(false) => continue,
                Ok(true) => {}
                Err(e) => {
                    eprintln!("cue: desk: couldn't set where {desk}'s sessions start: {e}");
                    continue;
                }
            }
            let mut fx = Effects::default();
            self.write(|st| {
                for id in stuck(st, &desk) {
                    let why = st.desk.item(&id).map(|i| i.after_why.clone()).unwrap_or_default();
                    room_wait(st, &NewStart { project: desk.clone(), id, why, by: "Desk".into(), by_sid: String::new() }, now_ms(), &mut fx);
                }
            });
            self.desk_done(fx);
        }
    }
}
