//! A session whose turn ended because it couldn't get through to its agent's service (#2126): no internet, the service
//! not answering, or failing. Its turn isn't over as far as you're concerned: it stays at it, showing what's down
//! (`retry`) in place of working, no card and nobody told, until Cue sends it on (hub/no_link.rs). Your message, Stop, or
//! its next turn ends the wait.

use super::{Origin, Sessions};
use crate::logs::usage::Retry;
use crate::model::now_ms;
use serde::{Deserialize, Serialize};

/// What Cue says to a session that waited, once it can get through again.
pub const CARRY_ON: &str = "Carry on where you stopped: the connection is back.";

/// How many times in a row it's sent on, the way there open as far as Cue can see, only to fail the same way: then
/// it's an error, for you. One that waits for a connection that is down waits however long that takes.
pub const TRIES: u32 = 8;

/// It ran this long once sent on: it got through, and a failure now is a new one (an agent's own retries take less).
const GOT_THROUGH_MS: u64 = 10 * 60_000;

/// How long it waits before it's sent on, after each failure in a row (`pace`).
const PACE_MS: [u64; 6] = [5_000, 60_000, 2 * 60_000, 5 * 60_000, 10 * 60_000, 15 * 60_000];

/// The wait after `tries` times sent on that failed.
pub fn pace(tries: u32) -> u64 {
    PACE_MS[(tries as usize).min(PACE_MS.len() - 1)]
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct NoLink {
    /// It waits now. False: sent on, and not known yet to have got through.
    pub held: bool,
    /// Its service answered, with a failure of its own (overloaded, an error 500): only time tells when it's over.
    #[serde(default)]
    pub failing: bool,
    /// Times in a row it was sent on with the way open, and failed again.
    #[serde(default)]
    pub tries: u32,
    /// Times it was sent on though the connection still looked down.
    #[serde(default)]
    pub blind: u32,
    /// When it last failed, and when it's sent on at the earliest (ms).
    #[serde(default)]
    pub failed_ms: u64,
    #[serde(default)]
    pub due_ms: u64,
    /// When it was last sent on (ms).
    #[serde(default)]
    pub sent_ms: u64,
    /// Being sent on now: never twice.
    #[serde(skip)]
    pub going: bool,
}

impl super::Session {
    /// Whether it only waits for its connection: no turn is under way in its agent.
    pub fn waits_for_link(&self) -> bool {
        self.no_link.as_ref().is_some_and(|n| n.held)
    }

    /// Whether what it's at is getting through to its agent's service, by its agent's own tries or by waiting: silent,
    /// and not stuck.
    pub fn no_way_through(&self) -> bool {
        self.state == "working" && (self.waits_for_link() || self.retry.as_ref().is_some_and(|r| r.network))
    }
}

impl Sessions {
    /// Working session `origin` failed for want of a connection (`retry` says of what; `failing`: its service's own
    /// failure): it waits. False when it wasn't working (you stopped it, say).
    pub fn hold_for_link(&mut self, origin: &Origin, mut retry: Retry, failing: bool) -> bool {
        let now = now_ms();
        let Some(s) = self.0.get_mut(&origin.session_id).filter(|s| s.state == "working") else { return false };
        if s.waits_for_link() {
            return true;
        }
        let was = s.no_link.take().filter(|n| now.saturating_sub(n.sent_ms) < GOT_THROUGH_MS).unwrap_or_default();
        // Its service failing is given a minute before the first time it's sent on.
        let pace = pace(was.tries + u32::from(failing));
        s.no_link = Some(NoLink { held: true, failing, failed_ms: now, due_ms: now + pace, going: false, ..was });
        (retry.attempt, retry.max, retry.next_ms) = (0, 0, 0);
        retry.since_ms = s.retry.as_ref().map(|r| r.since_ms).filter(|at| *at > 0).unwrap_or(now);
        (s.doing, s.doing_ms) = (retry.line(), now);
        s.gist.clear();
        s.stuck_ms = 0;
        s.retry = Some(retry);
        // Not at work, on its bar.
        s.extend_bar("stopped", now);
        let (doing, sid) = (s.doing.clone(), origin.session_id.clone());
        self.crew_member_doing(&sid, &doing, now);
        true
    }

    /// Whether a turn is under way in its agent: working, and not only waiting for its connection.
    pub fn mid_turn(&self, session_id: &str) -> bool {
        self.0.get(session_id).is_some_and(|s| s.state == "working" && !s.waits_for_link())
    }

    /// Its agent took a message (Cue's carry-on, or yours): a turn is under way, and it waits no more.
    pub fn link_taken(&mut self, session_id: &str) {
        let now = now_ms();
        let Some(s) = self.0.get_mut(session_id).filter(|s| s.waits_for_link()) else { return };
        if let Some(n) = s.no_link.as_mut() {
            (n.held, n.going, n.sent_ms) = (false, false, now);
        }
        s.retry = None;
        // A turn of its own, from now: what its log says of the one before isn't about it.
        s.since_ms = now;
        (s.doing, s.doing_ms) = ("Thinking…".into(), now);
        s.extend_bar("working", now);
    }

    /// Words came from its agent's service: it got through, and the next failure is a new one.
    pub fn got_through(&mut self, session_id: &str) {
        if let Some(s) = self.0.get_mut(session_id).filter(|s| !s.waits_for_link()) {
            s.no_link = None;
        }
    }

    /// Its wait, changed by `f`.
    pub fn no_link_mut(&mut self, session_id: &str, f: impl FnOnce(&mut NoLink)) {
        if let Some(n) = self.0.get_mut(session_id).and_then(|s| s.no_link.as_mut()) {
            f(n);
        }
    }

    /// What's down, said anew (`label`) for a session retrying or waiting. True when that changed its line.
    pub fn relabel_retry(&mut self, session_id: &str, label: &str) -> bool {
        let Some(s) = self.0.get_mut(session_id).filter(|s| matches!(s.state.as_str(), "working" | "deciding")) else { return false };
        let asking = s.state == "deciding";
        let Some(r) = s.retry.as_mut().filter(|r| r.network && r.label != label) else { return false };
        r.label = label.to_string();
        let doing = r.line();
        // Asking you something: its line is that, and this is what it goes back to.
        if asking {
            s.asked_on = doing;
            return true;
        }
        s.doing = doing.clone();
        let at = s.doing_ms;
        self.crew_member_doing(session_id, &doing, at);
        true
    }
}
