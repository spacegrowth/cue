//! Whose a message in a session's chat is, said where it's sent (#2069): a message is yours (`Exchange::by_you`) only
//! when you sent it (from Cue: typed, dictated, a card's button, the add-on, each through `Hub::send_saved` as
//! `Said::You`), or typed it into the session's own terminal, which the session reports and Cue never sent. Anything Cue
//! or a lead sends (a brief, a note, a stop, a reopening, a landing or full-run message, a hand-off, a carry-on, an
//! answer from another item…) says so as it goes (`Sessions::cue_says`) and is never yours, however late or changed
//! its copy comes back (a busy session's turn end, another machine's hook): told by its start, not by Cue's 30-minute
//! memory of its words (cue_said.rs), which can forget it.

use super::cue_said::Kind;
use super::Sessions;

/// How many of Cue's messages (all sessions) are remembered for this.
const CUE_KEPT: usize = 512;
/// How many of your messages to each session are remembered for this.
const YOURS_KEPT: usize = 16;
/// How much of a message's start is compared (characters, spacing left out).
const START: usize = 300;

/// Messages lately sent, by who sent them: Cue's (any session; its start and kind) and yours (by session; its start).
/// Not saved.
#[derive(Default)]
pub struct Senders {
    cue: Vec<(String, Kind)>,
    yours: std::collections::HashMap<String, Vec<String>>,
}

/// The start of `text` as it's compared: a Desk lead's `<desk>` block and a long paste's wrapper taken off, spacing
/// left out (a terminal changes line breaks and spaces), so what the session reports of a message starts with it
/// even with image paths typed after it.
fn start(text: &str) -> String {
    let t = super::unwrap_pasted(crate::desk::without_block(text));
    t.chars().filter(|c| !c.is_whitespace()).take(START).collect()
}

/// Whether `got`'s start is message `sent`'s (`sent` a `start`).
fn is(got: &str, sent: &str) -> bool {
    !sent.is_empty() && (got.starts_with(sent) || (got.chars().count() >= START && sent.starts_with(got)))
}

impl Senders {
    pub(super) fn cue_sent(&mut self, text: &str, kind: Kind) {
        let s = start(text);
        if s.is_empty() {
            return;
        }
        self.cue.retain(|(t, _)| *t != s);
        self.cue.push((s, kind));
        let excess = self.cue.len().saturating_sub(CUE_KEPT);
        self.cue.drain(..excess);
    }

    pub(super) fn you_sent(&mut self, sid: &str, text: &str) {
        let s = start(text);
        if s.is_empty() {
            return;
        }
        // The same words from you now are yours, even when Cue sent them before ("yes").
        self.cue.retain(|(t, _)| *t != s);
        let list = self.yours.entry(sid.to_string()).or_default();
        list.push(s);
        let excess = list.len().saturating_sub(YOURS_KEPT);
        list.drain(..excess);
    }

    fn yours(&self, sid: &str, text: &str) -> bool {
        let got = start(text);
        self.yours.get(sid).is_some_and(|l| l.iter().any(|s| is(&got, s)))
    }

    fn cues(&self, text: &str) -> Option<Kind> {
        let got = start(text);
        self.cue.iter().rev().find(|(s, _)| is(&got, s)).map(|(_, k)| *k)
    }
}

impl Sessions {
    /// You are about to send `text` to session `sid` from Cue: its copy in the chat, and the session's report of it,
    /// are yours.
    pub fn you_send(&mut self, sid: &str, text: &str) {
        self.you_say(text);
        self.3.you_sent(sid, text);
    }

    /// Session `sid`'s latest message of yours, just noted: yours for certain when it's one you sent from Cue.
    pub(super) fn mark_by_you(&mut self, sid: &str) {
        let Some(s) = self.0.get(sid) else { return };
        let Some(i) = s.thread.iter().rposition(|e| e.role == "you") else { return };
        let e = &s.thread[i];
        if !e.cue && !e.decision && !e.by_you && self.3.yours(sid, &e.text) {
            self.0.get_mut(sid).unwrap().thread[i].by_you = true;
        }
    }

    /// Words `text` just kept for session `sid` (its turn's end): the kept message holds words of yours when they're
    /// ones you sent from Cue.
    pub(super) fn mark_held_by_you(&mut self, sid: &str, text: &str) {
        if self.3.yours(sid, text) {
            if let Some(h) = self.0.get_mut(sid).and_then(|s| s.held.as_mut()) {
                h.by_you = true;
            }
        }
    }

    /// Session `sid` reported a prompt (its hook, here or on another machine), just noted as its latest message of
    /// yours: one Cue or a lead sent is Cue's, marked so in the chat; one you sent from Cue is yours already; any other
    /// was typed into its own terminal, by you.
    pub fn reported(&mut self, sid: &str) {
        let Some(s) = self.0.get(sid) else { return };
        let Some(i) = s.thread.iter().rposition(|e| e.role == "you") else { return };
        let e = &s.thread[i];
        if e.cue || e.decision || e.by_you {
            return;
        }
        let yours = self.3.yours(sid, &e.text);
        let cues = if yours { None } else { self.3.cues(&e.text).or_else(|| self.1.kind_of(&e.text)) };
        let e = &mut self.0.get_mut(sid).unwrap().thread[i];
        match cues {
            Some(k) => (e.cue, e.kind) = (true, k.as_str().to_string()),
            None => e.by_you = true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Origin;

    fn one() -> Sessions {
        let mut s = Sessions::default();
        s.mark(&Origin { session_id: "a".into(), cwd: "/x/p".into(), harness: "claude".into(), ..Default::default() }, "working", None);
        s
    }

    /// The session's hook reports `text` (here or on another machine) as `prompt_from_you` notes it.
    fn reports(s: &mut Sessions, text: &str) -> crate::model::Exchange {
        s.note("a", "agent", "ok", 50);
        s.note("a", "you", text, 50);
        s.reported("a");
        s.get("a").unwrap().thread.iter().rev().find(|e| e.role == "you").unwrap().clone()
    }

    #[test]
    fn a_reopening_reported_after_cues_memory_of_it_is_gone_is_cues() {
        let mut s = one();
        let reopen = "Desk item #2080 (Header) is open again: the full run of main failed after it landed (testing desk_view). Fix it, then say DONE: #2080.";
        s.cue_says(reopen, Kind::Route);
        // Cue's memory of its words holds 64: a busy Desk sends many more before a kept message goes.
        for i in 0..100 {
            s.cue_says(&format!("Done? Write DONE: #{i}, or say what's left"), Kind::Nudge);
        }
        let e = reports(&mut s, &reopen.replace(": ", ":\n"));
        assert!(e.cue && !e.by_you, "{e:?}");
        assert_eq!(e.kind, "route");
    }

    #[test]
    fn typed_in_its_terminal_or_sent_from_cue_is_yours() {
        let mut s = one();
        assert!(reports(&mut s, "make it red").by_you, "typed in its own terminal");
        s.you_send("a", "and the footer\ntoo");
        assert!(reports(&mut s, "and the footer too").by_you, "sent from Cue by you");
        s.cue_says("yes", Kind::Answer);
        s.you_send("a", "yes");
        assert!(reports(&mut s, "yes").by_you, "the same words from you are yours");
    }

    #[test]
    fn what_cue_notes_itself_is_never_yours() {
        let mut s = one();
        s.note("a", "you", "⏹ the Desk lead stopped it", 50);
        let e = s.get("a").unwrap().thread.last().unwrap().clone();
        assert!(!e.by_you, "{e:?}");
    }
}
