//! One cause, one item; a check is never filed twice (#1404, docs/reviews/bug-loop-approach.md A3). An item filed from
//! a report loop's problem keeps the checks (names on that loop's checks page, #1402) it covers. Cue, not the lead,
//! matches a later run's problem to it: a check that fails again while its item is open goes onto that item as
//! "failed again", however the run words it, and an ITEM line for it lands on that item instead of making another.
//! The lead still groups by cause: one cause behind several checks is one item listing them all.

use crate::desk::model::{DeskItem, FailedAgain};
use crate::hub::loops::loop_checks::NEW;

/// The check names an ITEM line's `check:` gives ("send-long, lead-chat"), each once, in order; "new" (no check on
/// the page) left out, as it names no check two problems could share.
pub(crate) fn names(said: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for n in said.split([',', ' ']).map(|n| n.trim().trim_matches(['`', '*', '"']).trim()).filter(|n| !n.is_empty()) {
        if !n.eq_ignore_ascii_case(NEW) && !out.iter().any(|o| o.eq_ignore_ascii_case(n)) {
            out.push(n.to_string());
        }
    }
    out
}

/// Still being dealt with: an item a check that fails again belongs on. A done one is not (A4 tells that apart).
fn open(i: &DeskItem) -> bool {
    i.state != "done"
}

/// The open item of Desk `project` that holds any of `checks`.
pub(crate) fn holder<'a>(items: &'a [DeskItem], project: &str, checks: &[String]) -> Option<&'a DeskItem> {
    items.iter().find(|i| i.project == project && open(i) && i.loop_checks.iter().any(|c| checks.iter().any(|k| k.eq_ignore_ascii_case(c))))
}

/// Item `it` covers `checks` too (any it doesn't already).
pub(crate) fn add_checks(it: &mut DeskItem, checks: &[String]) {
    for c in checks {
        if !it.loop_checks.iter().any(|h| h.eq_ignore_ascii_case(c)) {
            it.loop_checks.push(c.clone());
        }
    }
}

/// `check` failed in loop run `run` (at `now`, ms) while item `it` holds it: a "failed again" line on it, once per
/// run and check, and none for the run it was filed from (that's its first failure, not again). Whether one was added.
pub(crate) fn failed_again(it: &mut DeskItem, run: &str, check: &str, now: u64) -> bool {
    add_checks(it, &[check.to_string()]);
    if run.is_empty() || it.from_loop == run || it.failed_again.iter().any(|f| f.run == run && f.check.eq_ignore_ascii_case(check)) {
        return false;
    }
    it.failed_again.push(FailedAgain { at: now, run: run.to_string(), check: check.to_string() });
    true
}

/// A problem's short line as two may be compared: lower case, letters and digits only, "find why" left off.
fn plain(title: &str) -> String {
    let t = title.trim().to_ascii_lowercase();
    let t = t.strip_prefix("find why").or_else(|| t.strip_prefix("find the cause of")).unwrap_or(&t);
    t.chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

/// The checks of run `found` (each problem's (check, short line)) an ITEM line titled `title` was filed for, when the
/// lead didn't name them: the problems whose short line is its title (or holds it, or is held by it), "new" left out.
pub(crate) fn checks_for_title(found: &[(String, String)], title: &str) -> Vec<String> {
    let want = plain(title);
    if want.is_empty() {
        return vec![];
    }
    let mut out: Vec<String> = vec![];
    for (check, line) in found {
        let p = plain(line);
        if !p.is_empty() && (p == want || p.contains(&want) || want.contains(&p)) && check != NEW && !out.contains(check) {
            out.push(check.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, state: &str, checks: &[&str]) -> DeskItem {
        DeskItem { id: id.into(), project: "p".into(), state: state.into(), loop_checks: checks.iter().map(|c| c.to_string()).collect(), from_loop: "r1".into(), ..Default::default() }
    }

    #[test]
    fn an_item_lines_check_names_leave_out_new_and_repeats() {
        assert_eq!(names("send-long, `lead-chat`, new, Send-Long"), ["send-long", "lead-chat"]);
        assert!(names("new").is_empty());
    }

    #[test]
    fn a_check_belongs_to_the_open_item_holding_it() {
        let items = vec![item("1", "done", &["send-long"]), item("2", "working", &["lead-chat", "send-long"])];
        assert_eq!(holder(&items, "p", &["Send-Long".into()]).map(|i| i.id.as_str()), Some("2"));
        assert!(holder(&items, "q", &["send-long".into()]).is_none());
        assert!(holder(&items, "p", &["landing".into()]).is_none());
    }

    #[test]
    fn failed_again_is_once_per_run_and_not_for_its_own_run() {
        let mut it = item("2", "working", &["send-long"]);
        assert!(!failed_again(&mut it, "r1", "send-long", 5));
        assert!(failed_again(&mut it, "r2", "send-long", 6));
        assert!(!failed_again(&mut it, "r2", "send-long", 7));
        assert!(failed_again(&mut it, "r2", "send-slow", 8));
        assert_eq!(it.loop_checks, ["send-long", "send-slow"]);
        assert_eq!(it.failed_again.len(), 2);
    }

    #[test]
    fn an_item_titled_for_a_problem_takes_its_check() {
        let found = vec![("send-long".to_string(), "Long messages are never read".to_string()), ("new".to_string(), "Search drops a letter".to_string())];
        assert_eq!(checks_for_title(&found, "Find why long messages are never read."), ["send-long"]);
        assert!(checks_for_title(&found, "Search drops a letter").is_empty());
        assert!(checks_for_title(&found, "Something else").is_empty());
    }
}
