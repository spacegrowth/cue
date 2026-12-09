//! Away keeps the Mac awake while its Desk has work running (#1547): an item at work, finishing, landing or
//! installing on a Desk whose Away is in force holds the Mac from idle sleep, through the same hold as loops
//! (loop_awake.rs). Looked at each time the window's state is drawn (hub/redraw.rs), so it follows every change.

use crate::desk::hub::prelude::*;
use crate::desk::DeskItem;

/// The steps of a finishing item (desk/model/finish.rs) where Cue is doing something on this Mac: its commit, the
/// landing line, its checks, landing, and the install. Not those waiting on you or on GitHub (review, try, a stop).
const UNDER_WAY: &[&str] = &["commit", "line", "code_check", "checking", "landing", "building", "installing", "starting"];

/// Whether item `it` has work running: at work and not paused, or its landing or install under way.
fn runs(it: &DeskItem) -> bool {
    let finishing = it.finish.as_ref().is_some_and(|f| f.question.is_empty() && UNDER_WAY.contains(&f.step.as_str()));
    match it.state.as_str() {
        "working" => it.paused.is_none() && !crate::desk::hub::away::pause::is_paused(&it.project),
        "finishing" => finishing && !crate::desk::hub::away::pause::landing_held(it),
        // Landed, its install under way.
        "to_check" => finishing,
        _ => false,
    }
}

/// Whether any Desk with Away in force has work running.
pub(crate) fn wanted(st: &Store) -> bool {
    let mut desks: Vec<&str> = st.desk.items.iter().filter(|i| runs(i)).map(|i| i.project.as_str()).collect();
    desks.sort_unstable();
    desks.dedup();
    desks.into_iter().any(|d| crate::desk::hub::away::away::away_in_force(st, d))
}

impl Hub {
    /// The Mac held awake while a Desk with Away on has work running, let go once none has.
    pub(crate) fn desk_keep_awake(&self) {
        let on = self.read(wanted);
        crate::loop_awake::hold_awake(crate::loop_awake::Wants::Desk, on);
    }
}
