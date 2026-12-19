//! Clear on Ready to check (#1785): every item to check that needs nothing more from you closes as Looks right in one
//! click, and Undo puts them all back to check. What "needs you" means is decided here, never by hiding rows: an open
//! question or pick, its holder's answer ending in a question, IF PICKED options, mocks or notes to read, or a done
//! when saying it's yours to decide. Only you clear: the window's button, never the Desk lead (it closes nothing).

use crate::desk::DeskItem;
use crate::hub::{Hub, Store};
use serde_json::{json, Value};

/// Why item `it` (as shown, to check) still needs you, or None when Looks right is all it waits for.
pub(crate) fn needs_you(st: &Store, it: &DeskItem) -> Option<&'static str> {
    if !it.next.is_empty() && it.picked.is_empty() {
        return Some("options to pick");
    }
    let lead_asks = st.items.iter().any(|i| i.desk && i.status == "pending" && i.tool_input["desk_item"].as_str() == Some(it.id.as_str()));
    if it.ask.is_some() || it.asks.is_some() || it.asked.is_some() || lead_asks {
        return Some("a question");
    }
    if it.said.last().is_some_and(|s| crate::desk::hub::stall::stall::question_in(if s.last.is_empty() { &s.text } else { &s.last }).is_some()) {
        return Some("its answer asks you");
    }
    if it.mocks_only || it.designs.starts_with("http") {
        return Some("mocks or notes to read");
    }
    if yours_to_decide(&it.done_when) {
        return Some("yours to decide");
    }
    None
}

/// A done when that leaves the call to you: "a list for <your name> to decide", "the owner picks one", "your
/// decision". Your name is the Mac account's first name (owner.rs), read as it runs.
pub(crate) fn yours_to_decide(done_when: &str) -> bool {
    let name = crate::owner::first_name().map(|n| format!("{}|", regex::escape(&n))).unwrap_or_default();
    let who = format!("{name}you|the owner|the user");
    let whose = format!("{}your|the owner'?s|the user'?s", crate::owner::first_name().map(|n| format!("{}'?s|", regex::escape(&n))).unwrap_or_default());
    let verbs = "decide|decides|pick|picks|choose|chooses|approve|approves|review|reviews|read|reads|answer|answers|say|says";
    let re = format!(r"(?i)\b({who})\b\W+(\w+\W+){{0,2}}({verbs})\b|\b({whose})\s+(decision|pick|call|choice|review|answer)\b|\bfor ({who})\b.{{0,30}}\b(decision|decide|pick|choose)");
    regex::Regex::new(&re).is_ok_and(|r| r.is_match(done_when))
}

/// Item `it` (as shown) can close with a plain Looks right now: to check, nothing landing or installing first, not
/// files still to commit to main (that button is "Commit to main", a choice of its own), and nothing needs you.
fn clears(st: &Store, it: &DeskItem) -> bool {
    it.state == "to_check" && !install_wait(it) && !(it.finish.is_none() && it.commit.is_empty() && !it.files.is_empty()) && needs_you(st, it).is_none()
}

/// Done, but it changes the app and the running Cue doesn't have it yet (the window's "Waiting for install").
fn install_wait(it: &DeskItem) -> bool {
    let fin_commit = it.finish.as_ref().is_some_and(|f| !f.commit.is_empty() || !it.commit.is_empty());
    let last = it.checks.last();
    it.finish.as_ref().is_none_or(|f| f.step != "checked") && !fin_commit && !it.designs.starts_with("http")
        && last.is_some_and(|c| c.cue && crate::desk::hub::lead::checks::installed_ms() <= if c.edited > 0 { c.edited } else { c.at })
}

/// A Desk's Clear, for the window (`shown`: its items as shown): { ids: what Clear closes, keep: the items to check
/// it leaves, each needing you }.
pub(crate) fn view(st: &Store, shown: &[DeskItem]) -> Value {
    let to_check: Vec<&DeskItem> = shown.iter().filter(|i| i.state == "to_check").collect();
    let ids: Vec<&str> = to_check.iter().filter(|i| clears(st, i)).map(|i| i.id.as_str()).collect();
    json!({ "ids": ids, "keep": to_check.len() - ids.len() })
}

impl Hub {
    /// Clear on Desk `project`: each item to check that needs nothing from you closed as Looks right (the same path as
    /// its button), the rest left to check. { cleared: [ids], kept: n }.
    pub(crate) fn desk_clear_checks(&self, project: &str) -> Result<Value, String> {
        let (ids, keep): (Vec<String>, usize) = self.read(|st| {
            let shown: Vec<DeskItem> = st.desk.items.iter().filter(|i| i.project == project).map(|i| crate::desk::hub::core::view::shown(st, i)).collect();
            let v = view(st, &shown);
            (v["ids"].as_array().into_iter().flatten().filter_map(|i| i.as_str().map(str::to_string)).collect(), v["keep"].as_u64().unwrap_or(0) as usize)
        });
        let mut cleared = Vec::new();
        let mut failed = 0;
        for id in ids {
            match self.desk_looks_right(&id) {
                Ok(_) => cleared.push(id),
                Err(_) => failed += 1,
            }
        }
        Ok(json!({ "cleared": cleared, "kept": keep + failed }))
    }

    /// Undo on Clear: each item it closed back to check, as each one's own Undo does; nothing in the work changes.
    pub(crate) fn desk_clear_undo(&self, ids: &[String]) -> Result<usize, String> {
        let mut back = 0;
        for id in ids {
            if self.read(|st| st.desk.item(id).is_some_and(|i| i.state == "done")) && self.desk_item_act(id, "reopen", "").is_ok() {
                back += 1;
            }
        }
        Ok(back)
    }
}
