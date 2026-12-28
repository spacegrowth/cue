//! A Pi or Codex lead's crew members that are sessions of their own (#1711, hub/team/members.rs): which lead a session
//! works for, and what it's doing now shown on its row in that lead's crew. Pure: no process, no clock.

use super::team::Teammate;
use super::Sessions;

/// A member's `call`: `session:<its id>`.
pub const CALL: &str = "session:";

impl Sessions {
    /// The lead whose crew session `sid` is a member of (one still in the crew, or not), and its row. None: no lead's.
    pub fn crew_lead_of(&self, sid: &str) -> Option<(String, Teammate)> {
        if sid.is_empty() {
            return None;
        }
        self.0.iter().find_map(|(lead, s)| s.team.iter().find(|t| t.session == sid).map(|t| (lead.clone(), t.clone())))
    }

    /// Member `t` joins lead `sid`'s crew, in the place of one by its name whose session Cue closed after it reported
    /// (hub/team/crew_close.rs, #1954): the crew lists each name once.
    pub fn add_member(&mut self, sid: &str, t: Teammate) {
        let closed: Vec<String> = self.0.get(sid).map(|s| s.team.iter().filter(|m| !m.session.is_empty() && !m.working() && m.name.eq_ignore_ascii_case(&t.name) && !self.0.contains_key(&m.session)).map(|m| m.call.clone()).collect()).unwrap_or_default();
        if let Some(s) = self.0.get_mut(sid) {
            s.team.retain(|m| !closed.contains(&m.call));
            s.team.push(t);
            super::team::mark_shared(&mut s.team);
        }
    }

    /// What member session `sid` is doing now (`doing`, since `at`) on its row, while it's at work: its lead's crew shows
    /// it as a Claude teammate's step. Whether a row changed.
    pub(super) fn crew_member_doing(&mut self, sid: &str, doing: &str, at: u64) -> bool {
        let Some((lead, _)) = self.crew_lead_of(sid) else { return false };
        let Some(s) = self.0.get_mut(&lead) else { return false };
        let Some(t) = s.team.iter_mut().find(|t| t.session == sid && t.working()) else { return false };
        t.step = doing.to_string();
        t.step_ms = at;
        t.last = "call".into();
        // Doing something again: no longer out of usage or quiet (hub/team/crew_quiet.rs).
        t.quiet.clear();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::Sessions;
    use super::super::team::Teammate;
    use crate::model::Origin;

    #[test]
    fn a_member_sessions_step_shows_on_its_row_in_its_leads_crew_while_it_works() {
        let mut s = Sessions::default();
        for sid in ["lead", "m1"] {
            s.mark(&Origin { session_id: sid.into(), harness: "pi".into(), hosted: true, ..Default::default() }, "working", None);
        }
        s.add_teammate("lead", Teammate { call: "session:m1".into(), agent_id: "m1".into(), session: "m1".into(), name: "parser".into(), state: "working".into(), ..Default::default() });
        assert_eq!(s.crew_lead_of("m1").map(|(l, t)| (l, t.name)), Some(("lead".into(), "parser".into())));
        assert!(s.crew_lead_of("lead").is_none() && s.crew_lead_of("").is_none());
        assert!(s.set_doing("m1", "Running: cargo test", 0));
        assert_eq!(s.team("lead")[0].step, "Running: cargo test");
        s.with_teammate("lead", "m1", |t| t.state = "done".into());
        assert!(s.set_doing("m1", "Editing a.rs", 0));
        assert_eq!(s.team("lead")[0].step, "Running: cargo test", "a finished member's row keeps how it ended");
    }
}
