//! Codex's models where a route's item starts (#1713): what the lead's `model:` is checked against.

use super::*;

impl Hub {
    /// Codex's models (#1713) on `machine`, where the item starts (a route's on:, "" this Mac when it names none), from
    /// a Codex there: the lead's own `model/list` (Hub::codex_models) when it's a Codex (`lead_codex`: its sid and
    /// machine) on that machine; on this Mac, else a hosted Codex already running here (none is woken for it); else a
    /// one-off read of Codex's list there (model_pick::listed_codex). Each Codex is asked once: a lead that couldn't
    /// answer isn't asked again as one of those running here. None: no list could be read there.
    pub(crate) fn codex_names(&self, lead_codex: Option<(&str, &str)>, machine: &str) -> Option<Vec<(String, String)>> {
        let listed = |s: &str| self.codex_models(s).ok().map(|l| l.into_iter().map(|m| (m.value, m.label)).collect::<Vec<_>>());
        let lead = lead_codex.filter(|(_, on)| *on == machine).map(|(sid, _)| sid);
        if let Some(l) = lead.and_then(listed) {
            return Some(l);
        }
        if machine.is_empty() {
            let codexes: Vec<String> = self.read(|st| st.sessions.all().into_iter().map(|s| s.origin).filter(|o| o.hosted && o.harness == "codex" && o.machine.is_empty()).map(|o| o.session_id).collect());
            if let Some(l) = codexes.into_iter().filter(|s| Some(s.as_str()) != lead && self.hosted_for(s).running(s)).find_map(|s| listed(&s)) {
                return Some(l);
            }
        }
        crate::desk::model_pick::listed_codex(machine)
    }
}
