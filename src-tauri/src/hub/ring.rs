//! A sound you ask any session for in its own chat (#2182): "play a sound when you're done", "ring when the tests pass".
//! Read from your words only (ring_words.rs), as they go to it from Cue (its box, a reply, the add-on, voice), never a
//! Desk lead's (its own Tell me reads those, desk/hub/lead/notify.rs) nor Cue's own.
//!
//! "When you're done" is the turn-done Tell me that ⌘D sets (its `watch_ms`, turn_end.rs), so it follows the real end
//! of the work: not while its crew, its background agents or its own background commands still run. A moment you name
//! is the session's to say: your message goes with a note asking it for a line of its own `RING: <what happened>`
//! when it comes, read as its turn ends. Either way it rings once with the tada of #2010 and a notification naming the
//! session and what happened, and is spent, unless you asked for every time. Before then, if it stops, fails, asks you
//! something or ends, that's said once instead (with the needs-you doorbell). The chat's quiet line says it's set,
//! with Undo (ui/tips.js); Undo, ⌘D again or your words ("never mind the sound") take it back. A session never rings
//! unasked: a `RING:` line with no sound set does nothing. Words naming Desk items ("ring when #12 and #14 are done")
//! go to that Desk's own sets (#2084, #2089).

use super::*;
use super::ring_words::{asked, Asked};
use crate::sessions::ring::Ring;

/// What your message carries to the session when you named a moment. ui/chat/thread.js RING_NOTE hides it in your bubble.
pub(crate) const RING_NOTE: &str = "(Cue: when that happens, write a line of its own `RING: <what happened, in a few words>`; Cue plays the sound then. Only then, once.)";

/// How it came to stop before the moment you named.
#[derive(Clone, Copy)]
pub(super) enum Before {
    Stopped,
    /// Its turn ended asking you something.
    Asks,
    /// A permission prompt or a question mid-turn.
    Prompt,
    Limited,
    Ended,
}

impl Before {
    fn words(self) -> &'static str {
        match self {
            Before::Stopped => "stopped",
            Before::Asks | Before::Prompt => "needs you",
            Before::Limited => "hit a usage limit",
            Before::Ended => "ended",
        }
    }
}

/// The `RING:` lines in what a session wrote: what happened, each.
pub(crate) fn ring_lines(texts: &[&str]) -> Vec<String> {
    texts.iter().flat_map(|t| t.lines()).filter_map(|l| l.trim().strip_prefix("RING:")).map(|w| w.trim().to_string()).collect()
}

impl Hub {
    /// Your words `text` on their way to session `sid`: a sound asked for is set (or taken back). The words as they go:
    /// with `RING_NOTE` after them when you named a moment.
    pub(crate) fn ring_asked(&self, sid: &str, text: &str) -> String {
        let lead = self.read(|st| st.desk.lead_of(sid).is_some());
        if lead {
            return text.to_string();
        }
        let now = now_ms();
        let (ring, note) = match asked(text) {
            Some(Asked::Done { every }) => (Some(Ring { every, at_ms: now, ..Default::default() }), false),
            Some(Asked::At { moment, every }) => (Some(Ring { moment, every, at_ms: now, ..Default::default() }), true),
            Some(Asked::Off) => (None, false),
            None => {
                self.ring_for_desk(sid, text);
                return text.to_string();
            }
        };
        if self.write(|st| st.sessions.set_ring(sid, ring)) {
            self.changed();
        }
        if note { format!("{}\n\n{RING_NOTE}", text.trim_end()) } else { text.to_string() }
    }

    /// Words naming Desk items, or the whole Desk, in a session of that Desk: that Desk's Tell me, as its lead's chat sets it.
    fn ring_for_desk(&self, sid: &str, text: &str) {
        let desk = self.read(|st| {
            let it = st.desk.items.iter().find(|i| i.holder.as_ref().is_some_and(|h| h.is(sid)))?;
            Some((it.project.clone(), st.desk.lead.get(&it.project)?.sid.clone()))
        });
        let Some((project, lead)) = desk else { return };
        let items = crate::desk::notify_ask::asked(text).is_some_and(|ids| !ids.is_empty());
        let whole = crate::desk::notify_desk::asked(text).is_some() && text.to_lowercase().contains("desk");
        if items || whole {
            self.desk_notify_yours(&project, &lead, text);
        }
    }

    /// Its turn ended (turn_end.rs): what it wrote itself, and its last message, read for a `RING:` line; not again at
    /// the same turn's second end (`again`: a Stop hook sent it back).
    pub(super) fn ring_turn_said(&self, sid: &str, turn: &[TurnPart], message: &str, again: bool) {
        if !again {
            let mut wrote: Vec<&str> = turn.iter().filter(|p| !p.hooked).map(|p| p.text.as_str()).collect();
            wrote.push(message);
            self.ring_said(sid, &wrote);
        }
    }

    /// Session `sid` wrote `texts` this turn: a `RING:` line rings the moment you named, once (every time, if asked).
    pub(super) fn ring_said(&self, sid: &str, texts: &[&str]) {
        let Some(what) = ring_lines(texts).into_iter().next() else { return };
        let Some(ring) = self.read(|st| st.sessions.ring(sid)).filter(|r| !r.moment.is_empty()) else { return };
        let name = self.session_name(sid);
        let what = if what.is_empty() { ring.moment.clone() } else { what };
        self.write(|st| st.sessions.ring_spent(sid, true));
        self.ring_note(sid, "ring", &format!("{} · {what}", named(&name)), &format!("You asked for a sound when {}", ring.moment), None);
        self.changed();
    }

    /// Session `sid` came to a stop (`why`) before the moment you named (or, ended or limited, before its work was
    /// over): said once, the sound staying set for when it does.
    pub(super) fn ring_before(&self, sid: &str, why: Before) {
        let over = matches!(why, Before::Prompt | Before::Limited | Before::Ended);
        let Some(ring) = self.read(|st| st.sessions.ring(sid)).filter(|r| !r.told && !r.rang_now && (over || !r.moment.is_empty())) else { return };
        let moment = if ring.moment.is_empty() { "it was done".to_string() } else { ring.moment.clone() };
        self.write(|st| st.sessions.ring_spent(sid, false));
        let name = self.session_name(sid);
        let body = if matches!(why, Before::Ended) { "It won't ring now.".to_string() } else { "The sound stays set for when it comes.".to_string() };
        self.ring_note(sid, "ring-before", &format!("{} {} before {moment}", named(&name), why.words()), &body, Some(crate::notify::sounds::DOORBELL.into()));
        if matches!(why, Before::Ended) {
            self.write(|st| st.sessions.set_ring(sid, None));
        }
        self.changed();
    }

    /// Its turn ended for you (turn_end.rs): the moment you named hadn't come, unless its work goes on past it.
    pub(super) fn ring_turn_over(&self, sid: &str, reply: &str) {
        let on = self.read(|st| st.sessions.crew_at_work(sid) || st.sessions.runs_on(sid) || st.sessions.held(sid).is_some());
        if !on {
            let asks = crate::desk::hub::stall::stall::question_for_you(reply).is_some();
            self.ring_before(sid, if asks { Before::Asks } else { Before::Stopped });
        }
    }

    /// The notification, heard even with Cue in front (as a Tell me is).
    fn ring_note(&self, sid: &str, kind: &str, title: &str, body: &str, sound: Option<String>) {
        let id = format!("{kind}:{sid}:{}", now_ms());
        self.ports.notes.show(crate::notify::Note { id, session_id: sid.to_string(), title: title.to_string(), body: body.to_string(), category: String::new(), watched: true, sound });
    }
}

fn named(name: &str) -> &str {
    if name.is_empty() { "A session" } else { name }
}
