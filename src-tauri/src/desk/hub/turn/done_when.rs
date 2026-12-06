//! An item's done when is yours, the "what" (#1401): the lead changes one it has already only in its reply to a message
//! of yours, from your words. The item keeps the old text, and a call on the Desk shows the change with Undo, which puts
//! the old text back.

use crate::desk::hub::prelude::*;
use crate::desk::hub::core::desk::{Effects, secs};
use crate::desk::hub::stall::unstick::{quoted, yours_answered};
use crate::desk::hub::turn::route::{By, decide};

/// The lead's SEE gave item `id` (of Desk `project`, there) the done when `done_when`, different from what it has. The
/// first one an item is given is the lead's to write. A change to one it has needs a message of yours being answered:
/// then the old text is kept and the change is a call with Undo; otherwise refused, the lead told why.
pub(super) fn done_when_said(st: &mut Store, project: &str, by: &By, id: &str, done_when: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    let yours = yours_answered(st, by.sid);
    let Some(it) = st.desk.item_mut(id) else { return Ok(()) };
    let old = it.done_when.trim().to_string();
    if !old.is_empty() && yours.is_none() {
        return Err(format!(
            "Refused: SEE #{id}: its done when stays as it is. It's the user's: change it only in your reply to a message of theirs that adds to #{id}, from their words. Its done when is still: {old}"
        ));
    }
    it.done_when = done_when.into();
    it.updated = secs(now);
    fx.items.push(id.to_string());
    let (Some(said), false) = (yours, old.is_empty()) else { return Ok(()) };
    it.done_when_was = old.clone();
    let what = format!("Changed #{id}'s done when on your word {}: now {}, was {}", quoted(&said), quoted(done_when), quoted(&old));
    decide(st, project, Some(id.to_string()), by.name, by.sid, &what, "", now, fx);
    if let Some(d) = st.desk.decisions.last_mut() {
        // A call of yours made by the lead: on the Decisions list, Undo putting the old text back (done_when_undone).
        (d.call, d.act) = (true, "done_when".into());
    }
    Ok(())
}

impl Hub {
    /// Undo on decision `id` when it's a done when changed on your word: Cue puts the old text back itself, nobody
    /// needs asking. None for any other decision.
    pub(crate) fn desk_undo_done_when(&self, id: &str) -> Option<Result<String, String>> {
        let fx = self.write(|st| done_when_undone(st, id, now_ms()))?;
        Some(fx.map(|fx| {
            self.desk_done(fx);
            "Put its old done when back".to_string()
        }))
    }
}

/// Undo on decision `id` when it's a done when the lead changed on your word (act "done_when"): the item's old text
/// back, the change no longer undoable, and a step of yours saying so. None for any other decision.
fn done_when_undone(st: &mut Store, id: &str, now: u64) -> Option<Result<Effects, String>> {
    let d = st.desk.decisions.iter().find(|d| d.id == id && d.act == "done_when")?.clone();
    if d.undo != "can" {
        return Some(Err("already undone".into()));
    }
    let item = d.item_id.clone().unwrap_or_default();
    let Some(it) = st.desk.item_mut(&item) else { return Some(Err("its item is gone".into())) };
    if it.done_when_was.is_empty() {
        return Some(Err("its old done when isn't kept".into()));
    }
    it.done_when = std::mem::take(&mut it.done_when_was);
    it.updated = secs(now);
    let old = it.done_when.clone();
    let mut fx = Effects { items: vec![item.clone()], decisions: vec![id.to_string()], ..Default::default() };
    if let Some(x) = st.desk.decisions.iter_mut().find(|x| x.id == id) {
        x.undo = "none".into();
    }
    decide(st, &d.project, Some(item.clone()), "You", "", &format!("Put #{item}'s done when back: {}", quoted(&old)), "", now, &mut fx);
    if let Some(x) = st.desk.decisions.last_mut() {
        x.undo = "none".into();
    }
    Some(Ok(fx))
}
