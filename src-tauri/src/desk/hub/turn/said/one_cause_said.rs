//! An ITEM line filed from a loop's problem, matched to its checks (#1404, desk/one_cause.rs): the run it names as
//! read before the store is taken, the checks the line covers, and the open item it lands on when one holds them.

use super::{Effects, Reading, Store};
use crate::desk::hub::core::desk::secs;
use crate::desk::one_cause;

/// The loop run an ITEM line's `loop:` names (#994), by its id as written: "<run id>\n<its loop's name>" (the start
/// of its goal for a loop with no name), then a line "<check>\t<short line>" per problem it found (#1404), None when
/// there's no such run. Read off Cue's database, with the store let go; `loop_run` reads it back.
pub(super) fn from_loop_run(said: &str) -> Option<String> {
    let id = said.trim().trim_matches(['`', '*', '#']).trim();
    let run = crate::db::run(id)?;
    let name = crate::db::loops().into_iter().find(|l| l.id == run.loop_id).map(|l| l.more.name).filter(|n| !n.trim().is_empty());
    let name = name.unwrap_or_else(|| run.goal.lines().next().unwrap_or("").chars().take(60).collect());
    let found: String = crate::hub::loops::loop_checks::run_found(&run).into_iter().map(|(c, t)| format!("\n{c}\t{}", t.replace(['\n', '\t'], " "))).collect();
    Some(format!("{}\n{}{found}", run.id, name.replace('\n', " ").trim()))
}

/// A loop run as `from_loop_run` wrote it: its id, its loop's name, and each problem's (check, short line).
pub(super) struct LoopRun<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub found: Vec<(String, String)>,
}

pub(super) fn loop_run(f: &str) -> Option<LoopRun<'_>> {
    let mut lines = f.split('\n');
    let (id, name) = (lines.next()?, lines.next()?);
    let found = lines.filter_map(|l| l.split_once('\t')).map(|(c, t)| (c.to_string(), t.to_string())).collect();
    Some(LoopRun { id, name, found })
}

/// The checks an ITEM line titled `title` covers: as its `check:` names them (`said`), else (Cue matching, not the
/// lead) those of its run's problems its title is.
pub(super) fn checks(said: &str, run: Option<&LoopRun<'_>>, title: &str) -> Vec<String> {
    if !said.is_empty() {
        return one_cause::names(said);
    }
    run.map(|l| one_cause::checks_for_title(&l.found, title)).unwrap_or_default()
}

/// One cause, one item: when an open item of the lead's Desk holds any of `checks`, the line lands on it (its checks
/// added, "failed again" for a later run) and no item is filed; the lead is told, unless it only said that item's line
/// again. Whether it did.
pub(super) fn joined(st: &mut Store, r: &mut Reading<'_>, title: &str, checks: &[String], run: Option<&LoopRun<'_>>, fx: &mut Effects) -> bool {
    let Some(held) = one_cause::holder(&st.desk.items, r.project, checks).map(|i| i.id.clone()) else { return repeated(st, r, title, checks, run, fx) };
    let run_id = run.map(|l| l.id).unwrap_or("");
    if let Some(it) = st.desk.item_mut(&held) {
        let mut again = false;
        for c in checks {
            again |= one_cause::failed_again(it, run_id, c, r.now);
        }
        let same = it.title.trim().eq_ignore_ascii_case(title.trim());
        it.updated = secs(r.now);
        if again || !same {
            let what = if again { " Cue marked it failed again there." } else { "" };
            let s = if checks.len() > 1 { "s" } else { "" };
            r.answers.push(format!("ITEM: {} wasn't filed: #{held} already holds its check{s} {} (one cause, one item).{what} If it's another cause, file it with `check: new`.", title.trim(), checks.join(", ")));
        }
    }
    fx.items.push(held.clone());
    r.last_new = Some(held);
    true
}

/// A repeat stops the line (#1405): an ITEM line from a later loop run for a check whose item had landed its fix (and
/// no open item holds it) files no fix item. That item is marked "Repeated" and the line lands on the review of it
/// (filed now when none is open); the lead is told to ask you before anything is fixed again. Whether it did.
fn repeated(st: &mut Store, r: &mut Reading<'_>, title: &str, checks: &[String], run: Option<&LoopRun<'_>>, fx: &mut Effects) -> bool {
    let Some(run) = run else { return false };
    let seen = one_cause::RunSeen { id: run.id, name: run.name, started: 0 };
    let mut got = None;
    for c in checks {
        if let Some(rep) = one_cause::repeat(&mut st.desk, r.project, &seen, c, r.now).filter(|x| !x.review.is_empty()) {
            got.get_or_insert(rep);
        }
    }
    let Some(rep) = got else { return false };
    let (fixed, review) = (rep.fixed.clone(), rep.review.clone());
    let filed = if rep.filed { format!("Cue filed #{review} to review the whole problem, for a session that built none of #{fixed}: route it to new") } else { format!("it went on #{review}, the review of it already open") };
    r.answers.push(format!("ITEM: {} wasn't filed: #{fixed} ({}) had landed its fix for {}, so this is a repeat, and Cue marked it Repeated. A repeat stops the line: {filed}. Fix nothing yet; once the review says why the fix didn't hold, ask the user before anything is fixed again.", title.trim(), rep.title, checks.join(", ")));
    fx.items.extend([fixed, review.clone()]);
    r.last_new = Some(review);
    true
}
