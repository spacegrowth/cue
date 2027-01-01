//! Terminal sessions that stopped trying, or ran out of usage, without a hook saying so (#2050): caught on the usage
//! tick, so none stays shown as busy. A Claude Code usage limit in its log, at once; a retry whose next try is long
//! overdue (Claude Code gave up, or is gone); a Codex turn whose log ends on an error.

use super::*;

/// How long past a retry's next try with nothing new before Claude Code is taken to have stopped trying.
const RETRY_OVERDUE_MS: u64 = 5 * 60_000;

impl Hub {
    /// Every usage tick: see the module's note.
    pub(super) fn catch_gave_up(&self, now: u64) {
        let working: Vec<(Origin, Option<crate::logs::usage::Retry>, u64, u64)> = self.read(|st| {
            st.sessions.all().iter().filter(|s| s.state == "working" && !s.waits_for_link() && !s.origin.hosted && !s.origin.transcript_path.is_empty()).map(|s| (s.origin.clone(), s.retry.clone(), s.doing_ms, s.since_ms)).collect()
        });
        for (o, retry, doing_ms, since_ms) in working {
            match o.harness.as_str() {
                "claude" => {
                    // Its usage limit, the hook missed: out of usage now, not after the 20s a dead turn waits.
                    if let Some((kind, text)) = crate::usage::last_api_error(&o.transcript_path).filter(|(k, t)| crate::usage::parse(k, t, now).is_some()) {
                        self.failed(o, &kind, &text);
                    } else if retry.is_some_and(|r| now > r.next_ms.max(doing_ms) + RETRY_OVERDUE_MS) {
                        self.failed(o, "error", "");
                    }
                }
                "codex" if now.saturating_sub(since_ms) > 20_000 => {
                    if let Some((kind, text)) = crate::usage::codex_turn_error(&o.transcript_path) {
                        self.failed(o, &kind, &text);
                    }
                }
                _ => {}
            }
        }
    }
}
