//! Tell me when it's done, picked on the Items list (#2089): a row's ⋯ (Tell me when it's done) or ⌘D on the row puts
//! the item in a set of #2084's (desk_done.rs), the one picked last on its Desk if any, words to the lead's included, so
//! the second and third join the first; the same again takes it out ("Stop telling me about this one"), and the sign by
//! the Items header turns every Tell me on the Desk off. Nothing is said in the lead's chat: the row and the sign show it.
//! Told as any set is: once when the last finishes, or at once if one needs you.

use super::desk_done::{at, of, save, At, Watch};
use crate::desk::hub::prelude::*;

impl Hub {
    /// Item `id` into the Desk's set (`on`) or out of it, as its row's ⋯ or ⌘D asks. Off on an item only the whole
    /// Desk's Tell me waits on turns that off. Err: it has nothing left to run, or no such item.
    pub(crate) fn desk_tell_pick(&self, id: &str, on: bool) -> Result<(), String> {
        let (id, desk, at_now) = self.read(|st| {
            let id = st.desk.canon(id);
            st.desk.item(&id).map(|it| (id.clone(), it.project.clone(), at(st, it))).ok_or("no such item")
        })?;
        let ws = of(&desk);
        let named = |w: &Watch| !w.whole && w.items.contains(&id);
        if !on {
            let whole = !ws.iter().any(named) && ws.iter().any(|w| w.whole);
            return self.desk_unwatch(&desk, (!whole).then_some(std::slice::from_ref(&id)), "");
        }
        if !matches!(at_now, At::Runs | At::You { .. }) {
            return Err(format!("#{id} has nothing left to run, so there's nothing to wait for"));
        }
        if ws.iter().any(named) {
            return Ok(());
        }
        let Some(last) = ws.iter().filter(|w| !w.whole).max_by_key(|w| w.at).map(|w| w.id.clone()) else {
            return self.desk_watch(&desk, Some(vec![id]), "", "");
        };
        save(|ws| ws.iter_mut().filter(|w| w.id == last).for_each(|w| w.items.push(id.clone())))?;
        self.changed();
        Ok(())
    }

    /// Every Tell me on item `id`'s Desk off: the sign's Stop telling me.
    pub(crate) fn desk_tell_stop(&self, id: &str) -> Result<(), String> {
        let desk = self.read(|st| st.desk.item(&st.desk.canon(id)).map(|it| it.project.clone())).ok_or("no such item")?;
        let gone = save(|ws| {
            let gone: Vec<String> = ws.iter().filter(|w| w.desk == desk).map(|w| w.id.clone()).collect();
            ws.retain(|w| w.desk != desk);
            gone
        })?;
        for w in &gone {
            self.desk_done_unline(w, "none");
        }
        self.changed();
        Ok(())
    }
}
