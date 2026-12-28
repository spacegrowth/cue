//! A hosted session's compaction, as its stream says it: started, finished, failed or stopped.

use super::*;
use crate::hosted::HostedEvent;

impl Hub {
    /// It started compacting, or finished, or couldn't (CompactFailed: the Desk then hands it off, cache_tick.rs).
    /// Stopped (CompactStopped): its compacting is over, and nothing was compacted (no hand-off either).
    pub(super) fn hosted_compacted(&self, sid: &str, e: &HostedEvent) {
        let (done, failed, stopped) = match e {
            HostedEvent::Compacting { done } => (*done, false, false),
            HostedEvent::CompactStopped => (true, false, true),
            _ => (true, true, false),
        };
        if stopped {
            // The stop ended the compaction, no turn of its own: the next turn to end isn't the stopped one.
            self.write(|st| st.hosted_stopped.remove(sid));
        }
        if failed {
            self.write(|st| st.desk.run.compact_failed.insert(sid.to_string(), now_ms()));
        } else if done && !stopped {
            self.write(|st| st.desk.run.compact_failed.remove(sid));
        }
        // A hosted Codex's compaction: `codex_compaction` follows the one Cue asked for (codex_commands.rs).
        self.codex_compaction(sid, e);
        if self.hosted_compacting(sid, done, !stopped) && !failed && !stopped {
            // A Desk's lead compacted between turns: its Desk's summary goes now, while nobody waits (#1362).
            let sid = sid.to_string();
            self.later(0, move |h| h.desk_lead_compacted(&sid));
        }
    }

    /// Compacting: not waiting on you meanwhile, and what you send is kept for when it's done. Done: noted, and
    /// a message kept for it goes now (unless a turn has started). True when it was compacting and is done now.
    /// `compacted`: false when it was stopped before its summary: its compacting is over, its context as it was.
    fn hosted_compacting(&self, sid: &str, done: bool, compacted: bool) -> bool {
        if !done {
            self.on_compacting(sid);
            return false;
        }
        let ended = self.write(|st| {
            if st.sessions.compacting_since(sid) == 0 {
                return None;
            }
            if compacted {
                st.sessions.set_compacted(sid, now_ms());
            } else {
                st.sessions.set_compacting(sid, 0);
            }
            Some(st.sessions.held(sid).is_some() && st.sessions.state(sid).as_deref() != Some("working"))
        });
        self.changed();
        if ended == Some(true) {
            self.send_held_soon(sid, 0);
        }
        ended.is_some()
    }
}
