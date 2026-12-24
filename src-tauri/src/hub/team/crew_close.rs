//! A Desk lead's crew members closed once they've reported (#1954). A member of a Desk's lead does one quick read-only
//! check (hub/team/members.rs): once its report has gone to its lead (or it was stopped) nothing more of it is needed,
//! so its session is closed and never sits on as an idle session of yours. Its row stays in its lead's crew, with how
//! it ended. A lead that names it again gets a new member (members.rs `crew_line`).

use crate::hub::*;
use crate::sessions::team::Teammate;
use crate::sessions::Sessions;

/// How long after a member's turn ends before its session is closed: its turn's end settles first.
pub(crate) const CLOSE_AFTER_MS: u64 = 2_000;

/// The sessions of Desk leads' members that are done with (reported or stopped: not at work) and still open, with their
/// lead. `desk_leads`: the sessions leading a Desk.
pub(in crate::hub) fn reported_open(sessions: &Sessions, desk_leads: &[String]) -> Vec<(String, Teammate)> {
    desk_leads.iter().flat_map(|lead| {
        sessions.team(lead).into_iter().filter(|t| !t.session.is_empty() && !t.working() && sessions.state(&t.session).is_some()).map(|t| (lead.clone(), t)).collect::<Vec<_>>()
    }).collect()
}

impl Hub {
    /// Each Desk lead's member that's done with and still open, closed (`reported_open`): leftovers from before Cue
    /// closed them, and any whose close at its turn's end didn't go. Run with the crew tidy.
    pub(in crate::hub) fn close_reported_crew(&self) {
        let open = self.read(|st| reported_open(&st.sessions, &st.desk.lead.values().map(|l| l.sid.clone()).collect::<Vec<_>>()));
        for (_, t) in open {
            self.later(0, move |h| h.close_crew_session(&t.session, &t.name));
        }
    }

    /// Member `name`'s session `sid` closed, when nothing of it waits (`closable`: not at work, not asking you).
    pub(in crate::hub) fn close_crew_session(self: &Arc<Self>, sid: &str, name: &str) {
        if self.closable(sid).is_err() {
            return;
        }
        if let Err(e) = crate::hub::resuming::end_session(self, sid) {
            eprintln!("cue: crew: couldn't close {name}'s session after its report: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::reported_open;
    use crate::model::Origin;
    use crate::sessions::team::Teammate;
    use crate::sessions::Sessions;

    #[test]
    fn a_desk_leads_member_that_reported_is_closed_and_one_at_work_or_another_leads_is_left() {
        let mut s = Sessions::default();
        for sid in ["lead", "other", "m1", "m2", "m3"] {
            s.mark(&Origin { session_id: sid.into(), harness: "pi".into(), hosted: true, ..Default::default() }, "idle", None);
        }
        let mate = |sid: &str, state: &str| Teammate { call: format!("session:{sid}"), agent_id: sid.into(), session: sid.into(), name: sid.into(), state: state.into(), ..Default::default() };
        s.add_member("lead", mate("m1", "done"));
        s.add_member("lead", mate("m2", "working"));
        s.add_member("lead", mate("gone", "done"));
        s.add_member("other", mate("m3", "done"));
        let open: Vec<String> = reported_open(&s, &["lead".into()]).into_iter().map(|(_, t)| t.session).collect();
        assert_eq!(open, vec!["m1".to_string()], "at work stays, a closed one is gone already, another lead's isn't a Desk's");
    }
}
