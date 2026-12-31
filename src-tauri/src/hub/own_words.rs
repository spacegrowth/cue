//! Which part of a message Cue put words around is yours (#2040, sessions/own_words.rs), said as it's sent.

use super::*;
use crate::sessions::{Kind, Said};

impl Hub {
    /// Your words `words` are about to go to a session in `sent`, Cue's or the window's own around them ("About #12
    /// (…): "): Edit gives back just yours. Nothing when there's nothing around them.
    pub fn you_wrapped(&self, sent: &str, words: &str) {
        self.write(|st| st.sessions.you_wrapped(sent, words));
    }

    /// The words you wrote in a Desk message going with `steps`: those of a step of yours it carries (your note, your
    /// question, your Send back, a Retry of one). None for a message about something you did (Skip, Reopen with no
    /// words), and for any of Cue's or the lead's: Cue's (#2108).
    pub(crate) fn desk_yours_in(&self, steps: &[String]) -> Option<String> {
        self.read(|st| st.desk.decisions.iter().find(|d| d.by == "You" && steps.contains(&d.id) && !d.delivery.as_ref().is_some_and(|del| del.cue)).map(|d| d.text.clone()))
    }

    /// Who Desk message `text` (as it goes) is from: yours with your words `own` in it, or Cue's of `kind`.
    pub(crate) fn desk_said_by(&self, text: &str, own: Option<String>, kind: Kind) -> Said {
        let Some(words) = own else { return Said::Cue(kind) };
        self.you_wrapped(text, &words);
        Said::You
    }

    /// `text` sent to session `sid` as what it was said to be on its way there: Cue's, when Cue said so just before
    /// (`cue_says`: a lead's hello or hand-off it's resumed with), else yours (#2108).
    pub(crate) fn send_as_said(&self, sid: &str, text: &str) -> Result<String, String> {
        let said = self.read(|st| st.sessions.cue_kind(text)).map_or(Said::You, Said::Cue);
        self.send_saved(sid, text, vec![], false, said)
    }
}
