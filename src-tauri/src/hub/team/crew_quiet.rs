//! A Pi or Codex lead's crew member that's a session of its own (#1711), when it can't report (#2049, from #2045's
//! report): out of usage, or silent while at work. Its row says so in a few words in place of "working" (`quiet`:
//! "limited", "stuck", or "tool" for a long command left to it), and its lead is told once.

use super::*;

impl Hub {
    /// Session `sid` hit a usage limit (`limit`): a member at work, its row says so and its lead is told. Cue carries
    /// it on after the reset (sessions/send_at.rs), so it stays in the crew and its report still reaches the lead.
    pub(crate) fn crew_member_limited(&self, sid: &str, limit: &crate::usage::Limit) {
        let Some((lead, t)) = self.read(|st| st.sessions.crew_lead_of(sid)) else { return };
        if !t.working() || t.quiet == "limited" {
            return;
        }
        let until = limit.resets_ms.map(|r| format!(" until {}", crate::usage::when(r, now_ms()))).unwrap_or_default();
        self.set_teammate(&lead, &t.call, |m| {
            m.quiet = "limited".into();
            m.step = format!("Out of usage{until}");
        });
        let words = format!("(Cue) Your crew member {name} ran out of usage{until} before it reported. Cue carries it on after the reset; or stop it with CREW STOP: {name} and give its part to another.", name = t.name);
        if let Err(e) = self.tell_lead(&lead, &words, Some((&t.name, false))) {
            eprintln!("cue: crew: couldn't tell {lead} that {} is out of usage: {e}", t.name);
        }
    }

    /// Each lead's members that are sessions of their own, at work, as their sessions' own stuck checks judge them
    /// (hub/activity.rs): quiet with a command running is a long run, left to it ("tool"); quiet otherwise is stuck,
    /// and its lead is told once a quiet spell. Back at work, its row is plain again.
    pub(super) fn crew_sessions_quiet(&self, now: u64) {
        let members: Vec<(String, Teammate, String, u64)> = self.read(|st| {
            st.sessions.all().into_iter().flat_map(|s| s.team.into_iter().filter(|t| !t.session.is_empty() && t.working()).map(move |t| (s.origin.session_id.clone(), t))).filter_map(|(lead, t)| {
                let m = st.sessions.get(&t.session)?;
                let stuck = if m.state == "working" { m.stuck_ms } else { 0 };
                Some((lead, t, m.doing.clone(), stuck))
            }).collect()
        });
        for (lead, t, doing, stuck) in members {
            if t.quiet == "limited" {
                continue;
            }
            let long_run = doing.starts_with("Running") || doing.starts_with("Using");
            let quiet = if stuck == 0 { "" } else if long_run { "tool" } else { "stuck" };
            if t.quiet != quiet {
                self.set_teammate(&lead, &t.call, |m| m.quiet = quiet.into());
            }
            // Once a quiet spell, kept on its row, each later spell longer before its lead hears of it again (#2125).
            if quiet != "stuck" || t.nudged_ms == stuck || !crate::sessions::quiet::worth_telling(now.saturating_sub(stuck), t.nudges) {
                continue;
            }
            self.set_teammate(&lead, &t.call, |m| {
                m.nudged_ms = stuck;
                m.nudges += 1;
            });
            let mins = now.saturating_sub(stuck) / 60_000;
            let words = format!("(Cue) Your crew member {name} has been quiet for {mins} min with nothing running: it looks stuck. Ask it with CREW TO: {name} | <message>, or stop it with CREW STOP: {name}. {}", crate::sessions::quiet::NO_REPLY, name = t.name);
            if let Err(e) = self.tell_lead(&lead, &words, None) {
                eprintln!("cue: crew: couldn't tell {lead} that {} looks stuck: {e}", t.name);
            }
        }
    }
}
