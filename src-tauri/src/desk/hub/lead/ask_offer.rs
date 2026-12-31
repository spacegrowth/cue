//! After you say yes to the same kind of Ask me before step twice (a delete, a push, a release), the Desk's lead offers
//! once, in one line, to stop asking about it (#2097). Its offer is Cue's own question: your plain yes to it is enough
//! for the change (desk/settings_less.rs `ask_put`). A no is remembered: it isn't offered again for that kind on that
//! project. Counted per project in Cue's settings (`project.ask_yeses`: project → kind → { n, offered }).

use crate::desk::one_way::asks_less::Less;
use crate::desk::hub::prelude::*;

/// Yeses to the same kind before the offer.
const OFFER_AT: u64 = 2;

impl Hub {
    /// Ask me before's card `id`, answered `d`: a yes counted for its kind, and at the second the lead told to offer.
    pub(crate) fn desk_yes_counted(&self, id: &str, d: &Decision) {
        if !matches!(d.behavior.as_str(), "allow" | "allow_always") {
            return;
        }
        let Some((project, input, desks)) = self.read(|st| {
            let ask = st.items.iter().find(|i| i.id == id && i.one_way)?;
            let sid = ask.origin.session_id.as_str();
            let held = || st.desk.items.iter().find(|i| i.state != "done" && i.holder.as_ref().is_some_and(|h| h.is(sid))).map(|i| i.project.clone());
            // The project its Ask me before is checked by, as hub/guard.rs finds it.
            let project = st.desk.lead_of(sid).or_else(held).map_or_else(|| crate::hub::crew_log::project_shown_for(&ask.origin), |d| st.desk.project_of(&d).to_string());
            let desks: Vec<(String, String)> = st.desk.lead.keys().filter(|d| st.desk.project_of(d) == project).filter_map(|d| st.desk.lead_sid(d).map(|l| (d.clone(), l.to_string()))).collect();
            Some((project, ask.tool_input.clone(), desks))
        }) else { return };
        let set = crate::desk::one_way::kinds(&project);
        let hits = crate::desk::one_way::call_hits(&input, &|_| None);
        // The narrowest kind it is: a push to main is a push too.
        let Some(kind) = ["data", "release", "main", "push"].into_iter().find(|k| hits.contains(k) && set.contains(k)) else { return };
        if !count(&project, kind) {
            return;
        }
        let label = crate::desk::one_way::KINDS.iter().find(|k| k.key == kind).map_or(kind, |k| k.label).to_lowercase();
        let rebuilt = if kind == "data" { ", or to ask only for what can't be rebuilt (LANDS: ask before deleting -> except what can be rebuilt)" } else { "" };
        let words = format!(
            "The user has said yes twice to {label} on this Desk. Offer once, in one line, to stop asking them about it (LANDS: ask before {label} -> no){rebuilt}. Their plain yes to that offer is enough; if they say no or don't answer, leave it: Cue won't bring it up again."
        );
        for (desk, lead) in desks {
            crate::desk::one_way::settings_less::ask_put(&desk, &Less::AskBefore(kind));
            if kind == "data" {
                crate::desk::one_way::settings_less::ask_put(&desk, &Less::Rebuilt);
            }
            if let Err(e) = self.tell(&lead, &words, crate::sessions::Kind::Desk) {
                eprintln!("cue: desk: couldn't tell the lead about stopping asking: {e}");
            }
        }
    }
}

/// One more yes to `kind` on `project`: whether that's the one to offer at (once ever).
fn count(project: &str, kind: &str) -> bool {
    crate::config::update_with("project.ask_yeses", |c| {
        let mut map = c.pointer("/project/ask_yeses").cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
        if !map[project].is_object() {
            map[project] = json!({});
        }
        let e = &mut map[project][kind];
        let n = e["n"].as_u64().unwrap_or(0) + 1;
        let offer = n >= OFFER_AT && e["offered"].as_bool() != Some(true);
        *e = json!({ "n": n, "offered": offer || e["offered"].as_bool() == Some(true) });
        Ok((Some(map), offer))
    })
    .unwrap_or(false)
}
