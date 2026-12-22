//! A Desk lead whose turn a restart of Cue cut (#1909): said once in its Desk's Activity, never in the lead's chat
//! (that chat holds your words, the lead's answers and its questions; what Cue did goes to Activity).

use crate::desk::hub::prelude::*;

/// What Activity says for a Desk lead (going by `name`) whose turn Cue's restart ended.
pub(crate) fn words(name: &str) -> String {
    let who = if name.is_empty() { "The lead" } else { name };
    format!("Cue restarted mid-turn, so {who}'s turn ended")
}

/// The sessions `cut` (ids whose turn this restart ended, Sessions::restore): each that leads a Desk gets one move in
/// that Desk's Activity, saved, at `now`.
pub(crate) fn note(st: &mut Store, cut: &[String], now: u64) {
    let desks: Vec<(String, String)> = st.desk.lead.iter().filter(|(_, l)| cut.contains(&l.sid)).map(|(p, l)| (p.clone(), l.name.clone())).collect();
    for (project, name) in desks {
        let mut fx = crate::desk::hub::core::desk::Effects::default();
        crate::desk::hub::turn::route::decide(st, &project, None, "Cue", "", &words(&name), "your next message starts it again", now, &mut fx);
        if let Some(d) = st.desk.decisions.last_mut() {
            (d.act, d.undo) = ("restart".into(), "none".into());
            crate::db::desk_put_decision(d);
        }
    }
}
