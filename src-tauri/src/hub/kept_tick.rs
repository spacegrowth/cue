//! What the tick sees to so a kept message always goes (#2039). Its turn's end sends it at once (events.rs); that one
//! event can be missed (Cue restarted, the send failed or gave up behind another, the end itself never came), and it
//! then waited for a turn end only something else would bring. So each second, what's kept for a session that isn't
//! busy goes; and a turn whose end never reached Cue is ended by what the session's own log says.

use super::*;
use crate::hosted::HostedEvent;

/// At its prompt this long before the tick sends what's kept: its turn's end does it first.
const SETTLED_MS: u64 = 3_000;
/// A session's kept message that couldn't go is tried again after this, then twice as long each time, up to the most.
const AGAIN_FIRST_MS: u64 = 5_000;
const AGAIN_MOST_MS: u64 = 5 * 60_000;

/// How far another machine's clock may be from this Mac's.
const CLOCKS_APART_MS: u64 = 60_000;

impl Hub {
    /// Each second: what's kept for a session that isn't busy goes, whatever was missed.
    pub(super) fn release_kept(&self, now: u64) {
        let due: Vec<String> = self.write(|st| {
            let kept: Vec<String> = st.sessions.all().iter().filter(|s| s.held.is_some()).map(|s| s.origin.session_id.clone()).collect();
            st.kept_tries.retain(|sid, _| kept.contains(sid));
            let due: Vec<String> = kept.into_iter().filter(|sid| free_for_kept(st, sid, now) && st.kept_tries.get(sid).is_none_or(|(next, _)| now >= *next)).collect();
            for sid in &due {
                let (next, n) = st.kept_tries.entry(sid.clone()).or_default();
                *next = now + (AGAIN_FIRST_MS << (*n).min(10)).min(AGAIN_MOST_MS);
                *n += 1;
            }
            due
        });
        for sid in due {
            self.later(0, move |h| {
                // Something is being sent to it: that may be this one. The next look sees.
                if super::send::turn_if_free(&h.typing_gate(&sid)).is_none() {
                    return;
                }
                if h.read(|st| st.sessions.held(&sid).is_some()) {
                    eprintln!("cue: {sid} is at its prompt with a message still kept for it: it goes now");
                    h.send_held_soon(&sid, 0);
                }
            });
        }
    }

    /// Session `sid` has written its whole reply and been silent since (activity.rs `quiet_since`), still working to Cue:
    /// its turn is ended as it would have been, by what its log says. False when the log doesn't say it's over. A Claude
    /// Code that Cue runs writes no `turn_duration` line, which is what `catch_dead_turns` goes by (#2039).
    pub(super) fn end_missed_turn(&self, sid: &str, now: u64) -> bool {
        let Some((o, since)) = self.read(|st| st.sessions.get(sid).filter(|s| s.state == "working" && s.compacting_ms == 0).map(|s| (s.origin.clone(), s.since_ms))) else { return false };
        let Some(end) = transcript::reply_over(&o.transcript_path) else { return false };
        // This turn's own end, not the one before: the copy of a machine's log can be behind.
        let apart = if o.machine.is_empty() { 0 } else { CLOCKS_APART_MS };
        // In its terminal, a Stop hook still running is the turn's: its end comes with it.
        if end.at_ms + apart < since || !(o.hosted || end.hooks_ran) {
            return false;
        }
        eprintln!("cue: {}'s turn ended {} s ago by its log, but its end never reached Cue: ended now", o.session_id, now.saturating_sub(end.at_ms) / 1000);
        if !o.hosted {
            self.event(o, "stopped", end.reply, end.parts, "");
            return true;
        }
        let cost = self.read(|st| st.costs.get(&o.session_id).copied()).unwrap_or(0.0);
        let (sid, reply) = (o.session_id.clone(), end.reply.clone());
        self.hosted_turn_ended(o, cost, end.reply, false, false);
        self.write(|st| {
            // Its own end can still come, and so can more of it (a Stop hook that sends it back to work).
            st.hosted_over.remove(&sid);
            st.ended_by_log.insert(sid, reply);
        });
        true
    }

    /// A turn Cue stopped has ended. Stopped by you (`by_you`), it stays stopped (a step it was on may have brought it
    /// back to work meanwhile). Stopped by Cue to send a message now (⌘↵, send.rs `send_saved_hosted`): kept until this
    /// turn ended, it goes now, the session at its prompt for it (#1125).
    pub(super) fn hosted_stopped_turn_ended(&self, origin: &Origin, by_you: bool) {
        let sid = origin.session_id.clone();
        if by_you {
            self.write(|st| st.sessions.mark(origin, "stopped", None));
            self.changed();
            self.loops_turn_ended(&sid, super::loops::TurnEnd::Stopped);
            return;
        }
        let send_kept = self.write(|st| {
            let kept = st.sessions.held(&sid).is_some();
            if kept && st.sessions.state(&sid).as_deref() == Some("working") {
                st.sessions.mark(origin, "waiting", None);
            }
            kept
        });
        if send_kept {
            self.changed();
            self.send_held_soon(&sid, 0);
        }
    }

    /// The end of session `origin`'s turn has come, `reply` its last words: whether its log told it already
    /// (`end_missed_turn`), so that it's said once. A step of it that came late too may have it back at work: it isn't.
    pub(super) fn ended_already(&self, origin: &Origin, reply: &str) -> bool {
        let sid = &origin.session_id;
        let told = self.write(|st| {
            let told = st.ended_by_log.remove(sid).is_some_and(|r| r.trim() == reply.trim());
            if told && st.sessions.state(sid).as_deref() == Some("working") {
                st.sessions.mark(origin, "waiting", None);
            }
            told
        });
        if told {
            self.changed();
        }
        told
    }

    /// A turn of hosted session `sid` begins (or its agent is gone): what's said of the one before is done with.
    pub(super) fn hosted_turn_begins(&self, sid: &str) {
        self.write(|st| {
            st.hosted_over.remove(sid);
            st.ended_by_log.remove(sid);
        });
    }

    /// Whether step `e` is a line of a turn already over, come late (read again as a connection came back): nothing
    /// runs. Never a tool it calls: that's work begun. After an end only its log told, just the reply it ended on:
    /// anything else says its turn goes on.
    pub(super) fn late_line(&self, sid: &str, e: &HostedEvent) -> bool {
        self.read(|st| match e {
            HostedEvent::ToolCall { .. } => false,
            HostedEvent::Said { text, .. } if st.ended_by_log.get(sid).is_some_and(|r| r.trim() == text.trim()) => true,
            _ => st.hosted_over.contains(sid),
        })
    }
}

/// Whether what's kept for session `sid` can go: it's at its prompt, a moment since, asks nothing, and isn't stopped on
/// a usage limit that still holds. Not one Cue has still to pick up after a restart (#2203): it may be mid-turn.
fn free_for_kept(st: &Store, sid: &str, now: u64) -> bool {
    let Some(s) = st.sessions.get(sid).filter(|_| !super::not_picked_up(st, sid)) else { return false };
    let limited = s.state == "limited" && s.limit.as_ref().is_none_or(|l| l.resets_ms.is_none_or(|r| r > now));
    !limited && now.saturating_sub(s.since_ms) >= SETTLED_MS && matches!(Hub::send_state(st, sid), Ok((Some(_), false, _)))
}
