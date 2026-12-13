//! The Mac kept awake while the Desk lands, installs or runs every test (#1649), on battery and on power: an item's
//! check before landing, its landing, the steps after it (build, install, restart), or Cue's full run of every test on
//! this Mac. Through the same hold as loops and Away (loop_awake.rs: `caffeinate -i`, no display kept on), taken while
//! any of them runs and let go the moment none does, ended or failed. Looked at each time the window's state is drawn
//! (hub/redraw.rs): each of them draws it as it starts, moves and ends. Built with the store held: nothing here reads
//! a file or asks git (the full run going is kept by its own look, now_line.rs).

use crate::desk::hub::prelude::*;
use crate::desk::DeskItem;

/// The steps of a finishing item (desk/model/finish.rs) where its landing runs on this Mac: Cue's code check, its
/// check, landing, and after it the build, install and restart. Not its commit or its wait in the landing line, and
/// none of those waiting on you or on GitHub (review, try, a stop, a failure).
const LANDING: &[&str] = &["code_check", "checking", "landing", "building", "installing", "starting"];

/// What item `it`'s landing is doing now that keeps the Mac awake ("lands", "installs"), or None.
fn landing(it: &DeskItem) -> Option<&'static str> {
    if !matches!(it.state.as_str(), "finishing" | "to_check") {
        return None;
    }
    let f = it.finish.as_ref().filter(|f| f.question.is_empty() && LANDING.contains(&f.step.as_str()))?;
    Some(match f.step.as_str() {
        "building" | "installing" | "starting" => "installs",
        _ => "lands",
    })
}

/// Why Desk `desk` keeps the Mac awake now, in a few words ("#12 lands", "#12 installs", "all the tests run"), each
/// reason once; empty when it doesn't.
pub(crate) fn why(st: &Store, desk: &str) -> Vec<String> {
    let mut out: Vec<String> = st.desk.items.iter().filter(|i| i.project == desk).filter_map(|i| landing(i).map(|w| format!("#{} {w}", i.id))).collect();
    if crate::desk::hub::landing::now_line::full_here(desk) {
        out.push("all the tests run".into());
    }
    out
}

/// Whether anything on any Desk keeps the Mac awake now.
pub(crate) fn wanted(st: &Store) -> bool {
    st.desk.items.iter().any(|i| landing(i).is_some()) || crate::desk::hub::landing::now_line::any_full_here()
}

/// The Desk's line for the window (`awake`, ui/desk/awake.js): what keeps the Mac awake, joined; "" for nothing.
pub(crate) fn view(st: &Store, desk: &str) -> String {
    why(st, desk).join(", ")
}

/// The line in Desk `desk`'s block for its lead, or None while nothing keeps the Mac awake.
pub(crate) fn block(st: &Store, desk: &str) -> Option<String> {
    let why = why(st, desk);
    (!why.is_empty()).then(|| format!("Cue keeps this Mac awake while {} (on battery too); it sleeps as usual once that ends. Nothing for you to do about it.", why.join(", ")))
}

impl Hub {
    /// The Mac held awake while a landing, its install or a full run is under way; let go once none is.
    pub(crate) fn landing_keep_awake(&self) {
        let on = self.read(wanted);
        crate::loop_awake::hold_awake(crate::loop_awake::Wants::Landing, on);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desk::Finish;

    fn item(state: &str, step: &str) -> DeskItem {
        let mut it = DeskItem { id: "12".into(), project: "p".into(), state: state.into(), ..Default::default() };
        if !step.is_empty() {
            it.finish = Some(Finish { step: step.into(), ..Default::default() });
        }
        it
    }

    #[test]
    fn a_landing_and_its_install_keep_the_mac_awake() {
        for step in ["code_check", "checking", "landing"] {
            assert_eq!(landing(&item("finishing", step)), Some("lands"), "{step}");
        }
        for step in ["building", "installing", "starting"] {
            assert_eq!(landing(&item("finishing", step)), Some("installs"), "{step}");
            assert_eq!(landing(&item("to_check", step)), Some("installs"), "landed, {step}");
        }
    }

    #[test]
    fn it_is_let_go_the_moment_the_landing_ends_fails_or_waits() {
        // Ended, failed, or waiting on you, on GitHub or in the line: nothing runs on this Mac.
        for step in ["commit", "line", "queued", "check_failed", "review", "try", "conflict", "word", "pr_failed", "install_failed", ""] {
            assert_eq!(landing(&item("finishing", step)), None, "finishing at {step:?}");
        }
        for state in ["working", "done", "to_check", "dropped", "waiting"] {
            assert_eq!(landing(&item(state, "")), None, "{state}");
        }
        assert_eq!(landing(&item("done", "installing")), None, "done: whatever its last step was");
        let mut asked = item("finishing", "landing");
        asked.finish.as_mut().unwrap().question = "Land it anyway?".into();
        assert_eq!(landing(&asked), None, "a question waits on you");
    }
}
