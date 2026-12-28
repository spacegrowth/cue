//! Which part of a message Cue put words around is yours (#2040, sessions/own_words.rs), said as it's sent.

use super::*;
use crate::sessions::{Kind, Said};

impl Hub {
    /// Your words `words` are about to go to a session in `sent`, Cue's or the window's own around them ("About #12
    /// (…): "): Edit gives back just yours. Nothing when there's nothing around them.
    pub fn you_wrapped(&self, sent: &str, words: &str) {
        self.write(|st| st.sessions.you_wrapped(sent, words));
    }

    /// Whether a Desk message going with `steps` is yours, and the words you wrote in it: a step of yours (your note,
    /// your question, your Send back, a Retry of one), or one of your Send backs (`back`). A message about something
    /// you did (a pick, Start now), not words of yours, has none.
    pub(crate) fn desk_yours_in(&self, steps: &[String], back: bool, kind: Kind) -> (bool, Option<String>) {
        let wrote = self.read(|st| st.desk.decisions.iter().find(|d| d.by == "You" && steps.contains(&d.id)).map(|d| d.text.clone()));
        (back || wrote.is_some(), wrote.filter(|_| back || kind == Kind::Note))
    }

    /// Who Desk message `text` (as it goes) is from: yours with your words `own` in it, or Cue's of `kind`.
    pub(crate) fn desk_said_by(&self, text: &str, (yours, own): (bool, Option<String>), kind: Kind) -> Said {
        if let Some(words) = own.filter(|_| yours) {
            self.you_wrapped(text, &words);
        }
        if yours { Said::You } else { Said::Cue(kind) }
    }
}
