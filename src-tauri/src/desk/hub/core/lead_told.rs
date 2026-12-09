//! What a Desk lead is told when a line of its was read but didn't come off afterwards (#1397: every line the lead
//! writes is done or answered): a message of its that couldn't reach its session, a PAUSE or RESUME refused or with
//! nothing to do.

use crate::desk::hub::core::desk::shown_name;
use crate::desk::hub::prelude::*;
use crate::desk::DeskDecision;

/// Step `d`, a Desk lead's (its NOTE, a route back, an answer…), whose message to its session failed with `e`:
/// (that lead's Desk, what the lead is told: why it didn't go and what works instead). None for a step that isn't a
/// lead's.
pub(crate) fn undelivered_words(st: &Store, d: &DeskDecision, e: &str) -> Option<(String, String)> {
    let desk = st.desk.lead_of(&d.sid)?;
    let to = d.delivery.as_ref()?.session_id.clone();
    let name = st.sessions.get(&to).map(shown_name).unwrap_or_else(|| "its session".into());
    let on = d.item_id.as_deref().map(|i| format!(" on #{i}")).unwrap_or_default();
    let id = d.item_id.clone().unwrap_or_else(|| "<id>".into());
    let instead = if st.sessions.state(&to).as_deref() == Some("deciding") {
        format!("{name} is waiting on the user's answer to its question, and nothing reaches it until that's answered. You can ask the user to answer it (ASK: #{id} | …), or route #{id} to new to start it over (ROUTE: #{id} -> new | why: …).")
    } else {
        format!("You can say it again once {name} can take it, or route #{id} to another session (ROUTE: #{id} -> <session or new> | why: …).")
    };
    Some((desk, format!("Not delivered: your step{on} (\"{}\") didn't reach {name}: {e}. {instead}", d.text.trim())))
}

/// The lead's PAUSE (`on`) or RESUME of Desk `desk`, by `name` (`sid`) for `why`: done, or the lead told why not (it
/// failed, or there was nothing to do).
pub(crate) fn lead_pause(h: &Arc<Hub>, desk: &str, on: bool, (name, sid): (&str, &str), why: &str) {
    let word = if on { "PAUSE" } else { "RESUME" };
    let no = match h.desk_pause_set(desk, on, (name, sid), why) {
        Ok(true) => return,
        Ok(false) if on => "the Desk is paused already. RESUME: why: … carries it on".to_string(),
        Ok(false) => "the Desk isn't paused, so there's nothing to resume".to_string(),
        Err(e) => {
            eprintln!("cue: desk: the lead's {word} of {desk}: {e}");
            format!("the Desk wasn't {}: {e}", if on { "paused" } else { "resumed" })
        }
    };
    let words = format!("Refused: {word}: {no}.");
    // Cue's answer to the reply's line: it serves that reply's requests of yours (#1534).
    h.tag_words(&words, &h.read(|st| st.sessions.reply_reqs(sid)));
    if let Err(e) = crate::desk::hub::lead::desk_send_cue(h, desk, &words, crate::sessions::Kind::Answer) {
        eprintln!("cue: desk: {desk}'s lead wasn't told its {word} was refused: {e}");
    }
}

impl Hub {
    /// Steps `saved` whose messages failed with `e`: each a lead's is told to that lead, a moment later.
    pub(crate) fn desk_tell_undelivered(&self, saved: &[DeskDecision], e: &str) {
        let told: Vec<(String, String)> = self.read(|st| saved.iter().filter_map(|d| undelivered_words(st, d, e)).collect());
        for (desk, words) in told {
            self.later(0, move |h| {
                if let Err(e) = crate::desk::hub::lead::desk_send_cue(h, &desk, &words, crate::sessions::Kind::Answer) {
                    eprintln!("cue: desk: {desk}'s lead wasn't told a message of its didn't go: {e}");
                }
            });
        }
    }
}
