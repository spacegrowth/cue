//! Your message on an item that didn't go (#437): Send again sends it as it was, Cancel (#1657) lets it go for good.

use crate::desk::hub::prelude::*;
use crate::desk::hub::core::desk::Effects;
use crate::desk::DeskItem;

/// What a cancelled message's step says it did: not sent, and never sent again (Send again refuses it).
pub(crate) const CANCELLED: &str = "cancelled";

/// Why a step's message can't be sent again or cancelled: it's on its way, gone already, or cancelled.
fn not_failed(went: &str) -> String {
    match went {
        CANCELLED => "you cancelled it".into(),
        "sending" => "it's on its way".into(),
        _ => "it went already".into(),
    }
}

/// Retry on item `id`'s step `step` (#437), whose message didn't go (or Cue stopped before it went): sent again as it
/// was, to the same session.
pub(crate) fn retry(st: &mut Store, id: &str, step: &str, now: u64) -> Result<Effects, String> {
    let mut fx = Effects::default();
    let d = st.desk.decisions.iter_mut().find(|d| d.id == step && d.item_id.as_deref() == Some(id)).ok_or("that message isn't on this item any more")?;
    let del = d.delivery.as_mut().ok_or("nothing to send again")?;
    if !del.went.starts_with("failed") {
        return Err(not_failed(&del.went));
    }
    (del.went, del.at_ms) = ("sending".into(), now);
    fx.sends.push(crate::desk::hub::core::desk::kinded((del.session_id.clone(), del.text.clone()), crate::sessions::Kind::Note));
    fx.went.push((d.id.clone(), del.session_id.clone(), id.to_string()));
    fx.decisions.push(d.id.clone());
    Ok(fx)
}

/// Cancel on item `id`'s step `step` (#1657), whose message didn't go: out of its chat (it shows only ones that
/// failed), and Send again refuses it from now on. Nothing is sent. Cue's word that it didn't go is checked against the
/// session's chat first ("Cue stopped before it went" can follow a send that got there): taken, on its way or kept
/// there, the step is marked sent and true comes back, nothing cancelled. Else its copy there that didn't go is
/// dropped as well (the holder's chat offered Send again on it).
pub(crate) fn cancel(st: &mut Store, id: &str, step: &str, now: u64) -> Result<(Effects, bool), String> {
    let mut fx = Effects::default();
    let d = st.desk.decisions.iter_mut().find(|d| d.id == step && d.item_id.as_deref() == Some(id)).ok_or("that message isn't on this item any more")?;
    let del = d.delivery.as_mut().ok_or("nothing to cancel")?;
    if !del.went.starts_with("failed") {
        return Err(not_failed(&del.went));
    }
    let went = st.sessions.went_or_drop(&del.session_id, &del.text, del.at_ms);
    (del.went, del.at_ms) = (if went { "sent" } else { CANCELLED }.into(), now);
    fx.decisions.push(d.id.clone());
    Ok((fx, went))
}

impl Hub {
    /// Cancel on item `id`'s message that didn't go, its step `step` (cancel): Err when it went after all, its step
    /// then saying so.
    pub(crate) fn desk_cancel_msg(&self, id: &str, step: &str) -> Result<DeskItem, String> {
        let now = now_ms();
        let (fx, went) = self.write(|st| cancel(st, id, step, now))?;
        self.desk_done(fx);
        self.changed();
        if went {
            return Err("it went after all: its session has it".into());
        }
        self.item_shown(id).ok_or_else(|| "no such item".into())
    }
}
