//! Main stays shut while it's red (#1380, docs/reviews/why-fixes-repeat.md remedy 4): once the latest full run of a
//! main line (full_run.rs) failed, nothing more lands on it till a run passes again, so a broken main never piles up.
//! What mends it still lands: the item the failure was traced to, and any the lead moved up (LAND FIRST). A failure
//! made only by tests that passed when run once more, or one whose search ended on a commit of only documents
//! (full_run.rs: it fails only sometimes), shuts nothing, nor one whose breaking changes were all taken back off main
//! (#1731, take_back.rs). Landings onto another branch, or by pull request, never wait.

use crate::desk::hub::landing::full_run_kit::{self as kit, FullRunState};
use crate::desk::hub::landing::trees::Landed;
use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, ItemTree};

/// Main shut: the commit whose run failed, what failed, and the items that may still land (what mends it).
#[derive(Debug, PartialEq)]
pub(crate) struct Closed {
    pub commit: String,
    pub failed: String,
    pub fixers: Vec<String>,
}

/// What the item's row says while it waits for main to open: it starts with this.
pub(crate) const MAIN_CLOSED: &str = "Main is closed while its tests fail";

/// Whether `repo`'s main line is shut now, from what's kept of its full runs. A World with no runner makes none: open.
pub(crate) fn closed(repo: &str) -> Option<Closed> {
    crate::desk::hub::landing::full_run::full_runner()?;
    let s = kit::load_known(repo)?;
    closed_by(&s, |c| crate::desk::hub::landing::full_run::only_documents(repo, c))
}

/// `closed` from state `s`; `docs_only` says whether a commit changed only documents.
pub(crate) fn closed_by(s: &FullRunState, docs_only: impl Fn(&str) -> bool) -> Option<Closed> {
    let res = s.last.as_ref().filter(|r| !r.passed)?;
    // Its breaking changes all taken back off main (#1731, take_back.rs): nothing left to mend.
    if s.judged.is_empty() || s.judged == s.passed || s.taken_back == s.judged {
        return None;
    }
    if !shuts(res, &docs_only) {
        return None;
    }
    let mut fixers: Vec<String> = Some(s.held_item.clone()).filter(|h| !h.is_empty()).into_iter().collect();
    // Every item a failure was traced to mends its part (#1381), the newest first.
    let traced = res.traced();
    for id in kit::ids_in(traced.iter().rev().map(|c| c.subject.as_str())) {
        if !fixers.contains(&id) {
            fixers.push(id);
        }
    }
    Some(Closed { commit: s.judged.clone(), failed: kit::failed_words(&res.failed), fixers })
}

/// Whether failed run `res` shuts main: something failed that isn't known to fail only sometimes.
pub(crate) fn shuts(res: &kit::FullRunResult, docs_only: &dyn Fn(&str) -> bool) -> bool {
    if res.passed {
        return false;
    }
    let traced = res.traced();
    if !traced.is_empty() && traced.iter().all(|c| docs_only(&c.commit)) {
        return false;
    }
    // Nothing named (its build or a whole step failed without names): it failed all the same.
    res.failed.is_empty() || res.failed.iter().any(|f| !res.flaky.contains(f))
}

/// The sentence the lead's line on a failed run ends with when it shuts main.
pub(crate) fn closed_words(fixer: Option<&str>) -> String {
    let fix = fixer.map(|id| format!("#{id}, or ")).unwrap_or_default();
    format!(" Main is closed to new landings till a run passes again: only {fix}an item you put first (LAND FIRST) lands meanwhile.")
}

impl Hub {
    /// Item `id` about to land on `onto` in `t`: Some(it waits) when that's the main line, shut, and it isn't what
    /// mends it.
    pub(super) fn land_closed(&self, id: &str, it: &DeskItem, t: &ItemTree, onto: &str) -> Option<Landed> {
        // The main checkout's own line only: a Desk's branch for finished work isn't what the full run runs.
        if crate::desk::hub::landing::main_line::main_checkout(&t.repo).is_none_or(|(_, b)| b != onto) {
            return None;
        }
        let shut = closed(&t.repo)?;
        let first = it.finish.as_ref().is_some_and(|f| f.first != 0);
        if first || shut.fixers.iter().any(|f| f == id) {
            return None;
        }
        // By pull request it never moves main here (pr.rs).
        if crate::desk::lands::by_pr(self.item_landing(id, crate::desk::hub::landing::other_repo::lands_project(it), &t.repo, &it.way).how) {
            return None;
        }
        let at = shut.commit.get(..7).unwrap_or(&shut.commit);
        let fix = match shut.fixers.first() {
            Some(f) => format!("#{f} (its fix) or an item the lead puts first"),
            None => "An item the lead puts first".to_string(),
        };
        let fix = if shut.fixers.is_empty() { fix } else { format!("Only {fix}") };
        Some(self.land_wait(id, &format!("{MAIN_CLOSED} (the full run failed at {at}: {}). It lands once a run passes again. {fix} lands meanwhile", shut.failed)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desk::hub::landing::full_run_kit::{Culprit, FullRunResult};

    fn red(failed: &[&str], flaky: &[&str], culprit: Option<(&str, &str)>) -> FullRunState {
        let res = FullRunResult {
            at: "bbbbbbbb".into(),
            passed: false,
            failed: failed.iter().map(|s| s.to_string()).collect(),
            flaky: flaky.iter().map(|s| s.to_string()).collect(),
            culprit: culprit.map(|(c, s)| Culprit { commit: c.into(), subject: s.into() }),
            ..Default::default()
        };
        FullRunState { judged: "bbbbbbbb".into(), passed: "aaaaaaaa".into(), last: Some(res), ..Default::default() }
    }

    #[test]
    fn a_failed_latest_run_shuts_main_and_names_what_mends_it() {
        let s = FullRunState { held_item: "12".into(), ..red(&["hub::a"], &[], Some(("cccc", "Footer (#12)"))) };
        let c = closed_by(&s, |_| false).expect("shut");
        assert_eq!((c.commit.as_str(), c.fixers.clone()), ("bbbbbbbb", vec!["12".to_string()]));
        // No item to blame: still shut, nothing named to mend it.
        assert_eq!(closed_by(&red(&["build"], &[], None), |_| false).map(|c| c.fixers), Some(vec![]));
        assert!(closed_by(&red(&[], &[], None), |_| false).is_some(), "failed with nothing named");
    }

    #[test]
    fn a_run_that_passed_or_failed_only_sometimes_leaves_main_open() {
        let mut passed = red(&["hub::a"], &[], None);
        passed.passed = passed.judged.clone();
        passed.last.as_mut().unwrap().passed = true;
        assert_eq!(closed_by(&passed, |_| false), None);
        assert_eq!(closed_by(&red(&["hub::a"], &["hub::a"], None), |_| false), None, "only flaky tests failed");
        assert!(closed_by(&red(&["hub::a", "hub::b"], &["hub::a"], None), |_| false).is_some(), "one that isn't flaky");
        assert_eq!(closed_by(&red(&["hub::a"], &[], Some(("cccc", "Plan (#3)"))), |c| c == "cccc"), None, "a commit of only documents");
        assert_eq!(closed_by(&FullRunState::default(), |_| false), None, "no run yet");
    }

    #[test]
    fn a_failure_whose_changes_were_taken_back_leaves_main_open() {
        let s = FullRunState { taken_back: "bbbbbbbb".into(), ..red(&["hub::a"], &[], Some(("cccc", "Footer (#12)"))) };
        assert_eq!(closed_by(&s, |_| false), None);
        // Taken back for an earlier failure only: this one shuts it.
        let s = FullRunState { taken_back: "aaaa0000".into(), ..s };
        assert!(closed_by(&s, |_| false).is_some());
    }
}
