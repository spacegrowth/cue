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

/// Its fix landed (#1405): with you to check, or done. A check of it that fails now is a repeat, not "failed again".
fn fixed(i: &DeskItem) -> bool {
    matches!(i.state.as_str(), "to_check" | "done")
}

/// Still being dealt with: an item a check that fails again belongs on.
fn open(i: &DeskItem) -> bool {
    !fixed(i)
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

/// When item `i`'s fix landed (ms): as it reached "to check", else when it was done; 0 when Cue never saw either.
fn fixed_at(i: &DeskItem) -> u64 {
    let to_check = i.steps.get(crate::desk::hub::core::steps::TO_CHECK).copied().unwrap_or(0);
    if to_check > 0 { to_check } else { i.done_at.map_or(0, |s| s * 1000) }
}

/// The item of Desk `project` holding `check` whose fix landed, the latest to land: a later failure of it is a repeat.
fn fixed_holder<'a>(items: &'a [DeskItem], project: &str, check: &str) -> Option<&'a DeskItem> {
    items.iter().filter(|i| i.project == project && fixed(i) && i.loop_checks.iter().any(|c| c.eq_ignore_ascii_case(check))).max_by_key(|i| (fixed_at(i), i.updated))
}

/// A check that failed after its item's fix landed (#1405, docs/reviews/bug-loop-approach.md A4).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Repeat {
    /// The item whose fix it was, and its title.
    pub fixed: String,
    pub title: String,
    /// The open item reviewing it (filed now, or earlier for another check or run); "" when the run is older than
    /// the fix (`before_fix`), which is no repeat.
    pub review: String,
    /// Whether that review was filed just now.
    pub filed: bool,
    /// The run started before the fix landed: it tested the old code, so nothing is marked.
    pub before_fix: bool,
}

/// The loop run a failure was seen in: its id, its loop's name, when it started (ms; 0: not known).
pub(crate) struct RunSeen<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub started: u64,
}

/// A repeat stops the line (#1405): `check` failed in run `run` while no open item holds it, but an item whose fix
/// landed does. That item is marked "Repeated" (once per run and check), and the whole problem goes to a review by a
/// session that built none of it: an open review of that item takes the check, else Cue files one now (a task whose
/// builders' sessions may not take it, route.rs). No fix item: one comes only after you say yes to the review's
/// findings. None when no fixed item holds the check, or the run is the one the item was filed from.
pub(crate) fn repeat(desk: &mut crate::desk::Desk, project: &str, run: &RunSeen<'_>, check: &str, now: u64) -> Option<Repeat> {
    let it = fixed_holder(&desk.items, project, check)?;
    if run.id.is_empty() || it.from_loop == run.id {
        return None;
    }
    let (fixed_id, title) = (it.id.clone(), it.title.clone());
    let landed = fixed_at(it);
    if run.started > 0 && landed > 0 && run.started < landed {
        return Some(Repeat { fixed: fixed_id, title, review: String::new(), filed: false, before_fix: true });
    }
    let mut built: Vec<String> = vec![];
    for sid in it.former_holders.iter().map(String::as_str).chain(it.holder.as_ref().map(|h| h.to())).chain(it.not_by.iter().map(String::as_str)) {
        if !sid.is_empty() && !built.iter().any(|b| b == sid) {
            built.push(sid.to_string());
        }
    }
    let checks = it.loop_checks.clone();
    if let Some(it) = desk.item_mut(&fixed_id) {
        if !it.repeated.iter().any(|f| f.run == run.id && f.check.eq_ignore_ascii_case(check)) {
            it.repeated.push(FailedAgain { at: now, run: run.id.to_string(), check: check.to_string() });
            it.updated = now / 1000;
        }
    }
    // Its review, while one is open: it takes this check too.
    if let Some(r) = desk.items.iter_mut().find(|i| i.project == project && i.review_of == fixed_id && open(i)) {
        add_checks(r, &[check.to_string()]);
        return Some(Repeat { fixed: fixed_id, title, review: r.id.clone(), filed: false, before_fix: false });
    }
    let core = title.trim();
    let core = core.strip_prefix("Find why ").or_else(|| core.strip_prefix("find why ")).unwrap_or(core).trim_end_matches('.');
    let mut review = DeskItem {
        id: desk.new_id(),
        project: project.into(),
        kind: "task".into(),
        title: format!("Review why #{fixed_id}'s fix didn't hold: {core}"),
        words: format!("Check {check} failed again in loop run {} after #{fixed_id} ({title}) landed its fix. A repeat stops the line: go over the whole problem (what was first found, what #{fixed_id} changed, and this failure), find why the fix didn't hold, and say what you'd do. Fix nothing yet.", run.id),
        done_when: format!("a session that built none of #{fixed_id} has shown why its fix didn't hold and said what it would do; nothing is fixed until you say yes"),
        state: "new".into(),
        created: now / 1000,
        updated: now / 1000,
        from: "Cue".into(),
        from_loop: run.id.to_string(),
        from_loop_name: run.name.to_string(),
        review_of: fixed_id.clone(),
        not_by: built,
        ..Default::default()
    };
    add_checks(&mut review, &checks);
    add_checks(&mut review, &[check.to_string()]);
    let id = review.id.clone();
    desk.items.push(review);
    Some(Repeat { fixed: fixed_id, title, review: id, filed: true, before_fix: false })
}

/// Pass twice (#1406): loop run `run` ended on Desk `project`, its checks page naming `known`, the checks in `bad`
/// failing (or flaky), its check command passing the first time when `clean`. Each item whose fix landed before the
/// run started, with all its checks on that page, gets a good run when none of them is bad and the run is clean; else
/// its count starts again. Runs kept from before a newer landing of its fix are dropped. Two in a row: it counts as
/// fixed, and its page shows "Passes again" (ui/desk/c.js `deskRepeatedHtml`). The items changed.
pub(crate) fn good_run(desk: &mut crate::desk::Desk, project: &str, run: &RunSeen<'_>, known: &[String], bad: &[String], clean: bool, now: u64) -> Vec<String> {
    let has = |list: &[String], c: &str| list.iter().any(|k| k.eq_ignore_ascii_case(c));
    let mut changed = vec![];
    for it in desk.items.iter_mut().filter(|i| i.project == project && fixed(i) && !i.loop_checks.is_empty()) {
        let landed = fixed_at(it);
        let before_fix = run.started > 0 && landed > 0 && run.started < landed;
        if run.id.is_empty() || it.from_loop == run.id || before_fix || !it.loop_checks.iter().all(|c| has(known, c)) {
            continue;
        }
        let was = it.good_runs.clone();
        it.good_runs.retain(|g| g.at >= landed);
        if !clean || it.loop_checks.iter().any(|c| has(bad, c)) {
            it.good_runs.clear();
        } else if !it.good_runs.iter().any(|g| g.run == run.id) {
            it.good_runs.push(crate::desk::model::GoodRun { at: now, run: run.id.to_string() });
        }
        if it.good_runs != was {
            it.updated = now / 1000;
            changed.push(it.id.clone());
        }
    }
    changed
}

/// Why session `sid` may not take item `it` (#1405): it built the item `it` reviews. None when it may.
pub(crate) fn built_it(it: &DeskItem, sid: &str) -> Option<String> {
    (!it.review_of.is_empty() && !sid.is_empty() && it.not_by.iter().any(|b| b == sid)).then(|| it.review_of.clone())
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
    fn a_check_failing_after_its_fix_landed_is_a_repeat_with_one_review_its_builders_cant_take() {
        let mut desk = crate::desk::Desk::default();
        let mut fixed = item("7", "to_check", &["send-long"]);
        fixed.title = "Find why long sends are lost".into();
        fixed.former_holders = vec!["s1".into()];
        fixed.steps = vec![1, 2, 3, 4, 5, 1_000];
        desk.items.push(fixed);
        // Its own run, or one that started before the fix landed: no repeat marked.
        assert!(repeat(&mut desk, "p", &RunSeen { id: "r1", name: "Sweep", started: 0 }, "send-long", 9).is_none());
        let old = repeat(&mut desk, "p", &RunSeen { id: "r2", name: "Sweep", started: 500 }, "send-long", 9).unwrap();
        assert!(old.before_fix && old.review.is_empty() && desk.items[0].repeated.is_empty());
        // A later run: marked once, one review filed, then reused.
        let r = repeat(&mut desk, "p", &RunSeen { id: "r3", name: "Sweep", started: 2_000 }, "send-long", 9).unwrap();
        assert!(r.filed && !r.before_fix);
        let again = repeat(&mut desk, "p", &RunSeen { id: "r3", name: "Sweep", started: 2_000 }, "send-long", 10).unwrap();
        assert_eq!((again.review.as_str(), again.filed), (r.review.as_str(), false));
        assert_eq!(desk.items[0].repeated.len(), 1);
        let review = desk.items.iter().find(|i| i.id == r.review).unwrap();
        assert_eq!((review.review_of.as_str(), review.kind.as_str(), review.not_by.clone()), ("7", "task", vec!["s1".to_string()]));
        assert_eq!(review.title, "Review why #7's fix didn't hold: long sends are lost");
        assert_eq!(built_it(review, "s1").as_deref(), Some("7"));
        assert!(built_it(review, "s2").is_none());
        // An open item holding the check is "failed again" ground, never a repeat.
        assert!(holder(&desk.items, "p", &["send-long".into()]).is_some_and(|i| i.id == r.review));
    }

    #[test]
    fn an_item_passes_again_only_after_two_good_runs_in_a_row() {
        let mut desk = crate::desk::Desk::default();
        let mut fixed = item("7", "to_check", &["send-long", "lead-chat"]);
        fixed.steps = vec![1, 2, 3, 4, 5, 1_000];
        desk.items.push(fixed);
        desk.items.push(item("8", "working", &["send-long"]));
        let known: Vec<String> = ["send-long", "lead-chat", "search"].map(String::from).to_vec();
        let run = |id: &'static str| RunSeen { id, name: "Sweep", started: 2_000 };
        let good = |d: &mut crate::desk::Desk, id: &'static str, bad: &[&str], clean: bool| {
            let bad: Vec<String> = bad.iter().map(|b| b.to_string()).collect();
            good_run(d, "p", &run(id), &known, &bad, clean, 3_000)
        };
        let runs = |d: &crate::desk::Desk| d.items[0].good_runs.iter().map(|g| g.run.clone()).collect::<Vec<_>>();
        // Its own run, one before its fix, and one whose page lacks a check of it count for nothing.
        assert!(good_run(&mut desk, "p", &RunSeen { id: "r1", name: "", started: 2_000 }, &known, &[], true, 3_000).is_empty());
        assert!(good_run(&mut desk, "p", &RunSeen { id: "r2", name: "", started: 500 }, &known, &[], true, 3_000).is_empty());
        assert!(good_run(&mut desk, "p", &run("r2"), &known[..1], &[], true, 3_000).is_empty());
        // One good run: not yet. Another check failing doesn't touch it; the open item is never counted.
        assert_eq!(good(&mut desk, "r3", &["search"], true), ["7"]);
        assert_eq!(runs(&desk), ["r3"]);
        assert!(good(&mut desk, "r3", &[], true).is_empty(), "once per run");
        // One of its checks failing (or flaky), or the command flaky: the count starts again.
        assert_eq!(good(&mut desk, "r4", &["lead-chat"], true), ["7"]);
        assert!(runs(&desk).is_empty());
        good(&mut desk, "r5", &[], true);
        good(&mut desk, "r6", &[], false);
        assert!(runs(&desk).is_empty(), "a run whose command wasn't clean isn't good");
        good(&mut desk, "r7", &[], true);
        good(&mut desk, "r8", &[], true);
        assert_eq!(runs(&desk), ["r7", "r8"]);
        assert!(desk.items[1].good_runs.is_empty(), "an open item's runs aren't counted");
        // Its fix landed again later: runs from before that don't count.
        desk.items[0].steps[crate::desk::hub::core::steps::TO_CHECK] = 5_000;
        assert_eq!(good_run(&mut desk, "p", &RunSeen { id: "r9", name: "", started: 6_000 }, &known, &[], true, 7_000), ["7"]);
        assert_eq!(runs(&desk), ["r9"]);
    }

    #[test]
    fn an_item_titled_for_a_problem_takes_its_check() {
        let found = vec![("send-long".to_string(), "Long messages are never read".to_string()), ("new".to_string(), "Search drops a letter".to_string())];
        assert_eq!(checks_for_title(&found, "Find why long messages are never read."), ["send-long"]);
        assert!(checks_for_title(&found, "Search drops a letter").is_empty());
        assert!(checks_for_title(&found, "Something else").is_empty());
    }
}
