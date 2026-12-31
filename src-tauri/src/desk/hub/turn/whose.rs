//! Whose a message the Desk sends a session is (#2108): yours only when it goes with a step of yours whose words are in
//! it (your note, question or Send back, a Send again of one), never for being about something you did (Skip, Reopen
//! with no words, a preview asked for again) nor for being kept on its item till it has a copy (`Effects::backs`: a
//! reopening after a failed full run is kept there as a Send back is, and went out as yours). Read as it's sent
//! (hub/own_words.rs `desk_yours_in`), by the steps `went_with` pairs with each message.

use crate::desk::hub::core::desk::Effects;
use crate::desk::hub::prelude::*;
use crate::desk::model::DeskDelivery;
use crate::desk::DeskItem;
use crate::sessions::Kind;

/// The step just noted (the last one) is of something you did, its message Cue's words, not yours.
pub(crate) fn cues(st: &mut Store) {
    if let Some(del) = st.desk.decisions.last_mut().and_then(|d| d.delivery.as_mut()) {
        del.cue = true;
    }
}

/// Your Send back of item `id` that waited for its session (act.rs `next_once_free`) goes to it now (`to`) as
/// `message`: on the step you sent it back with, so it's yours still, and its page says how it went.
pub(crate) fn back_goes(st: &mut Store, id: &str, to: &str, message: &str, now: u64, fx: &mut Effects) {
    let waited = |d: &&mut crate::desk::DeskDecision| d.by == "You" && d.item_id.as_deref() == Some(id) && d.delivery.is_none() && d.why.contains(": next for ");
    let Some(d) = st.desk.decisions.iter_mut().rev().find(waited) else { return };
    d.delivery = Some(DeskDelivery { session_id: to.to_string(), text: message.to_string(), at_ms: now, went: "sending".into(), cue: message.contains(super::act::REOPEN_NO_WORDS) });
    fx.went.push((d.id.clone(), to.to_string(), id.to_string()));
    fx.decisions.push(d.id.clone());
}

/// Your note `n`, kept on item `id` while nobody held it (#1260), sent now to the session that took it, as a note from
/// its chat goes ("About #12 (…): …"), on the step that said it was waiting.
pub(crate) fn deliver_yours(st: &mut Store, id: &str, n: &crate::desk::model::KeptNote, now: u64, fx: &mut Effects) {
    let Some(it) = st.desk.item(id) else { return };
    let Some(h) = it.holder.clone() else { return };
    let mate = if h.kind == "crew" { format!(", for {}", h.name) } else { String::new() };
    let message = format!("About #{id} ({}){mate}: {}", it.title, crate::desk::with_your_pictures(&n.words));
    let (to, project) = (h.to().to_string(), it.project.clone());
    let Some(step) = st.desk.decisions.iter_mut().find(|d| d.id == n.step) else {
        // Its step is gone (aged off the Thread): a new one, so it still goes.
        super::act::you_wrote(st, &project, id, crate::desk::your_words(&n.words).0.trim(), &format!("to {}", h.name), now, fx);
        super::route::send_step(st, id, &to, message, now, fx);
        return;
    };
    step.why = format!("to {}", h.name);
    let cue = step.delivery.as_ref().is_some_and(|d| d.cue);
    step.delivery = Some(DeskDelivery { session_id: to.clone(), text: message.clone(), at_ms: now, went: "sending".into(), cue });
    fx.went.push((step.id.clone(), to.clone(), id.to_string()));
    fx.decisions.push(step.id.clone());
    fx.sends.push(crate::desk::hub::core::desk::kinded((to, message), Kind::Note));
}

/// Steps whose message goes now, by the send that carries it; the rest Cue keeps (a paused Desk, an item waiting
/// for a copy: it goes with the item's start), and their steps say so. Each step has its own send: a brief, or a note of
/// the lead's, sent to the same session on the same item just before yours isn't yours.
pub(crate) fn went_with(fx: &mut Effects) -> (Vec<Vec<String>>, Vec<String>) {
    let tracked = std::mem::take(&mut fx.went);
    let mut went_with: Vec<Vec<String>> = fx.sends.iter().map(|_| Vec::new()).collect();
    let mut kept_back = Vec::new();
    for (step, to, item) in tracked {
        let about = |n: &usize| fx.sends[*n].0 == to && fx.sends[*n].1.contains(&format!("#{item} ("));
        let free: Vec<usize> = (0..fx.sends.len()).filter(about).filter(|n| went_with[*n].is_empty()).collect();
        // A step's message is a note (route.rs `send_step`); a Send back that waited goes as its item's brief.
        match free.iter().find(|n| fx.sends[**n].2 == Kind::Note).or(free.first()) {
            Some(n) => went_with[*n].push(step),
            None => kept_back.push(step),
        }
    }
    (went_with, kept_back)
}

impl Hub {
    /// Words `text` Cue's window wrote for a click of yours on item `id` (a stopped preview asked for again, its question
    /// dismissed): to its holder as a note from its page goes, but Cue's, not yours.
    pub(crate) fn desk_item_notice(&self, id: &str, text: &str) -> Result<DeskItem, String> {
        self.desk_wake_holder(id);
        let fx = self.write(|st| {
            let fx = super::act::act_on(st, id, "note", text, now_ms())?;
            cues(st);
            Ok::<_, String>(fx)
        })?;
        self.desk_done(fx);
        self.item_shown(id).ok_or_else(|| "no such item".into())
    }
}
