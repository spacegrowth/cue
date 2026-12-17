//! Codex's own commands in a hosted Codex (#1713). Codex's app server takes `/compact` or `/rename` in a message for
//! words to its model, so Cue never sends them: Compact (⋯ menu, the context chip, the Desk's compact, `/compact` typed
//! in the box) is Codex's own `thread/compact/start`, and `/rename` is Cue's rename, which names Codex's conversation
//! too (`thread/name/set`: renames.rs). Codex says itself when a compaction starts and ends (its `contextCompaction`
//! item, hosted/codex.rs), so the chat's "Compacting" line follows Codex, not a guess. `/model` is Cue's picker
//! (terminal_only.rs).

use super::*;
use crate::hosted::HostedEvent;

/// Codex's own commands Cue runs for a hosted Codex; its others are refused (terminal_only.rs) and left out of its "/"
/// menu.
pub(crate) const CODEX_RUNS: [&str; 3] = ["compact", "model", "rename"];

/// A Compact asked of Codex that hasn't started within this long isn't coming: Codex stops holding your messages for
/// it (`codex_compact_overdue`), and another may be asked.
const ASKED_FOR_MS: u64 = 60_000;

/// A Compact Cue asked of a hosted Codex: when it was asked, and whether its compaction has started.
pub(super) struct CodexCompact {
    at: u64,
    started: bool,
}

impl Hub {
    /// `/compact` or `/rename …` typed to hosted Codex session `sid`: run by Cue, shown as not sent. None for any other
    /// command (`/model` is terminal_only.rs's).
    pub(crate) fn codex_own(&self, sid: &str, name: &str, text: &str) -> Option<Result<String, String>> {
        match name {
            "compact" => Some(self.codex_compact(sid, text).map(|said| format!("not sent: {said}"))),
            "rename" => Some(self.codex_rename(sid, text)),
            _ => None,
        }
    }

    /// session_command_line's `line` ("/compact", the Desk's "/compact Keep: …") for a hosted Codex: None for any other
    /// session.
    pub(crate) fn codex_session_command(&self, sid: &str, line: &str) -> Option<Result<String, String>> {
        self.hosted_origin(sid).filter(|o| o.harness == "codex" && super::send::is_command(line, "compact"))?;
        Some(self.codex_compact(sid, line))
    }

    /// Codex compacts its conversation (`thread/compact/start`). It takes no words with it: what `line` asks it to keep
    /// ("/compact Keep: …", the Desk's) isn't passed on, and the answer says so (a Desk's lead gets its rules again in
    /// its next block anyway). Err when it's mid-turn, compacting already (or asked to, `ASKED_FOR_MS`), or Codex
    /// turns it down (which also ends as a failed compaction: hosted/codex.rs).
    fn codex_compact(&self, sid: &str, line: &str) -> Result<String, String> {
        let origin = self.hosted_origin(sid).ok_or("that session is gone")?;
        if self.hosted_for(sid).in_turn(sid) {
            return Err("It's working: do this when its turn ends".into());
        }
        let now = now_ms();
        let busy = self.read(|st| st.sessions.compacting_since(sid) > 0 || st.codex_compacts.get(sid).is_some_and(|c| now.saturating_sub(c.at) < ASKED_FOR_MS));
        if busy {
            return Err("It's compacting already: do this once it's done".into());
        }
        self.wake_hosted(&origin)?;
        let asked_to_keep = !line.trim().strip_prefix("/compact").unwrap_or_default().trim().is_empty();
        // Noted before asking: Codex may start before its answer comes back here.
        self.write(|st| st.codex_compacts.insert(sid.to_string(), CodexCompact { at: now, started: false }));
        if let Err(why) = self.hosted_for(sid).control(sid, json!({ "method": "thread/compact/start" })) {
            self.write(|st| st.codex_compacts.remove(sid));
            return Err(format!("Codex didn't compact: {why}"));
        }
        // Never waited on for good: not started in its time, it isn't coming.
        let id = sid.to_string();
        self.later(ASKED_FOR_MS, move |h| h.codex_compact_overdue(&id, now));
        Ok(if asked_to_keep {
            "Compacting · Codex summarizes in its own way: what to keep wasn't passed to it".into()
        } else {
            "Compacting: Codex summarizes the conversation to free up context".into()
        })
    }

    /// Hosted session `sid` is compacting (`e`: Compacting, CompactFailed, CompactStopped). Only the compaction Cue
    /// asked for (`codex_compact`, between turns) is followed: one Codex starts by itself mid-turn, its context full,
    /// isn't it: its start isn't taken for the asked one's, so that one can still go overdue. Done, failed or stopped,
    /// the asked one is over.
    pub(super) fn codex_compaction(&self, sid: &str, e: &HostedEvent) {
        if !self.read(|st| st.codex_compacts.contains_key(sid)) {
            return;
        }
        match e {
            HostedEvent::Compacting { done: false } => {
                // Mid-turn: Codex's own, so the one asked for isn't coming (it was turned down, or never ran).
                let ours = !self.hosted_for(sid).in_turn(sid);
                self.write(|st| {
                    if ours {
                        if let Some(c) = st.codex_compacts.get_mut(sid) {
                            c.started = true;
                        }
                    } else {
                        st.codex_compacts.remove(sid);
                    }
                });
            }
            HostedEvent::Compacting { done: true } => {
                self.write(|st| {
                    if st.codex_compacts.get(sid).is_some_and(|c| c.started) {
                        st.codex_compacts.remove(sid);
                    }
                });
            }
            _ => {
                self.write(|st| st.codex_compacts.remove(sid));
            }
        }
    }

    /// The Compact asked of `sid` at `at` hasn't started in its time (ASKED_FOR_MS): it isn't coming. Codex sends the
    /// messages it held for it, in order (hosted/codex.rs `compact_overdue`).
    fn codex_compact_overdue(&self, sid: &str, at: u64) {
        let overdue = self.write(|st| {
            let ours = st.codex_compacts.get(sid).is_some_and(|c| c.at == at && !c.started);
            if ours {
                st.codex_compacts.remove(sid);
            }
            ours
        });
        if overdue {
            if let Err(e) = self.hosted_for(sid).compact_overdue(sid) {
                eprintln!("cue: {sid}'s overdue Compact: its held messages didn't go: {e}");
            }
        }
    }

    /// Hosted session `sid` ended or is gone: a Compact asked of it goes with it.
    pub(super) fn codex_forget(&self, sid: &str) {
        self.write(|st| st.codex_compacts.remove(sid));
    }

    /// `/rename <name>`: Cue's own rename, which names Codex's conversation too, as Rename in Cue does (renames.rs).
    /// Done once the send's typing gate is let go (a rename saves the Desk when the session is its lead).
    fn codex_rename(&self, sid: &str, text: &str) -> Result<String, String> {
        let name = text.trim().strip_prefix("/rename").unwrap_or_default().trim().to_string();
        if name.is_empty() {
            return Err("Name it with /rename <name>".into());
        }
        let id = sid.to_string();
        self.later(0, move |me| {
            let _ = me.rename(&id, &name);
        });
        Ok("not sent: Renamed".into())
    }

    /// Codex names hosted session `sid`'s conversation `name` (`thread/name/set`): it must be running; a resting one gets
    /// its name once it starts again (renames.rs). Codex then says its new name (`thread/name/updated`), which Cue
    /// already shows.
    pub(crate) fn codex_name(&self, sid: &str, name: &str) -> Result<(), String> {
        self.hosted_for(sid).control(sid, json!({ "method": "thread/name/set", "params": { "name": name } })).map(|_| ())
    }
}
