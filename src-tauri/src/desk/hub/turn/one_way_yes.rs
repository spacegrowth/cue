//! Your yes to a one-way step is a decision too (#1563): a push, a release or a delete you allowed can't be taken
//! back, so it's the highest-risk call on a Desk. Each one a session at work on an item ran with your yes is noted on
//! that item as a call of yours with no Undo (`undo` "one_way"), for the Decisions list to show as High.

use crate::desk::hub::core::desk::secs;
use crate::desk::hub::prelude::*;
use crate::desk::DeskDecision;

/// How much of the command a call shows.
const SHOWN: usize = 160;

/// What a one-way call noted for ask `id` says, before it's answered: (Desk, item, what was allowed, which kind).
pub(crate) type OneWayYes = (String, String, String, String);

impl Hub {
    /// Ask `id`, about to be answered with `d`: when that's your yes to a step its project counts one-way
    /// (desk/one_way.rs), asked by a session holding an item, what to note once the yes has reached it.
    pub(crate) fn desk_one_way_yes(&self, id: &str, d: &Decision) -> Option<OneWayYes> {
        if !matches!(d.behavior.as_str(), "allow" | "allow_always") {
            return None;
        }
        // Your second yes to the same kind: the lead offers once to stop asking (#2097, desk/hub/lead/ask_offer.rs).
        self.desk_yes_counted(id, d);
        self.read(|st| {
            let ask = st.items.iter().find(|i| i.id == id && i.one_way)?;
            let sid = ask.origin.session_id.as_str();
            let it = st.desk.items.iter().find(|i| !matches!(i.state.as_str(), "done" | "dropped") && i.holder.as_ref().is_some_and(|h| h.is(sid)))?;
            let command = ask.tool_input.get("command").and_then(Value::as_str).unwrap_or(&ask.tool_name);
            let line = command.lines().next().unwrap_or("").trim();
            let what = if line.chars().count() > SHOWN { format!("{}…", line.chars().take(SHOWN).collect::<String>()) } else { line.to_string() };
            let hits = crate::desk::one_way::call_hits(&ask.tool_input, &|_| None);
            let kind = crate::desk::one_way::KINDS.iter().find(|k| hits.contains(&k.key)).map(|k| k.label).unwrap_or("A one-way step");
            Some((it.project.clone(), it.id.clone(), what, kind.to_string()))
        })
    }

    /// Your yes `yes` (desk_one_way_yes) reached its session: noted on its item as a call of yours, and saved.
    pub(crate) fn desk_one_way_noted(&self, (project, item, what, kind): OneWayYes) {
        let now = now_ms();
        let d = self.write(|st| {
            let d = DeskDecision {
                id: st.desk.decision_id(now),
                project,
                item_id: Some(item),
                by: "You".into(),
                text: format!("Allowed: {what}"),
                why: format!("{kind}: it can't be undone"),
                at: secs(now),
                undo: "one_way".into(),
                call: true,
                ..Default::default()
            };
            st.desk.decisions.push(d.clone());
            d
        });
        crate::db::desk_put_decision(&d);
        self.changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desk::{DeskItem, Holder};

    #[test]
    fn your_yes_to_a_push_by_an_items_holder_is_a_call_with_no_undo() {
        let _g = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let hub = Hub::new(None);
        let origin = |sid: &str| Origin { session_id: sid.into(), harness: "pi".into(), cwd: "/nowhere/cue-one-way-test".into(), ..Default::default() };
        let ask = |command: &str| NewAsk { kind: "permission".into(), tool_name: "Bash".into(), tool_input: json!({ "command": command }), suggestions: json!([]), context: vec![], agent_id: String::new() };
        hub.write(|st| {
            let holder = Some(Holder { kind: "session".into(), sid: "s1".into(), name: "rows".into(), ..Default::default() });
            st.desk.items.push(DeskItem { id: "7".into(), project: "cue".into(), state: "working".into(), holder, ..Default::default() });
        });
        let yes = Decision { behavior: "allow".into(), ..Default::default() };
        let no = Decision { behavior: "deny".into(), ..Default::default() };
        let (push, _a) = hub.add_ask(origin("s1"), ask("git push origin main"));
        let (test, _b) = hub.add_ask(origin("s1"), ask("npm test"));
        let (other, _c) = hub.add_ask(origin("s2"), ask("git push origin main"));
        assert!(hub.desk_one_way_yes(&push, &no).is_none(), "a no is no call");
        assert!(hub.desk_one_way_yes(&test, &yes).is_none(), "not a one-way step");
        assert!(hub.desk_one_way_yes(&other, &yes).is_none(), "a session with no item");
        let noted = hub.desk_one_way_yes(&push, &yes).expect("a yes to a push by #7's holder");
        hub.desk_one_way_noted(noted);
        let calls = hub.read(|st| st.desk.decisions.clone());
        assert_eq!(calls.len(), 1);
        let d = &calls[0];
        assert_eq!((d.item_id.as_deref(), d.by.as_str(), d.text.as_str(), d.undo.as_str(), d.call, d.minor), (Some("7"), "You", "Allowed: git push origin main", "one_way", true, false));
        assert!(d.why.ends_with("it can't be undone"), "{}", d.why);
    }
}
