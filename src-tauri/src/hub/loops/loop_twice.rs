//! Fail twice, pass twice (#1406, docs/reviews/bug-loop-approach.md A5). A report loop's failing check is tried once
//! more before it's reported: Cue runs a failing check command again, and the loop's lead tries what failed again
//! before its FOUND line. One that passes the second time is told as flaky: it never counts as failing again on an
//! item, nor as a repeat after its fix. And an item filed from a loop counts as fixed only once its checks pass on two
//! runs in a row after its fix landed: it shows "Passes again" then, not after one good run.

use crate::db::Run;
use crate::hub::*;
use crate::loop_check::Checked;

/// What the Desk lead reads beside a check whose every problem this run was flaky.
pub(super) const FLAKY_HELD: &str = " · flaky: it passed when tried again, so Cue counted it neither as failing again nor as a repeat";

/// A part of a FOUND line that marks it flaky: `flaky`, or `flaky: <how>`.
pub(super) fn is_flaky_part(p: &str) -> bool {
    let k = p.split_once(':').map_or(p, |(k, _)| k).trim().trim_matches(['`', '*', '(', ')']);
    k.eq_ignore_ascii_case("flaky")
}

/// How many of `found` were flaky, in words ("1 of them flaky: it passed when tried again"), "" for none.
pub(super) fn flaky_words(found: &[String]) -> String {
    match found.iter().filter(|f| super::loop_report::finding(f).flaky).count() {
        0 => String::new(),
        n if n == found.len() && n == 1 => "flaky: it passed when tried again".to_string(),
        n if n == found.len() => "all flaky: each passed when tried again".to_string(),
        n => format!("{n} of them flaky: passed when tried again"),
    }
}

/// A report run's check command failed (`first`): Cue runs it once more in `run`'s folder. The result to go by, and
/// `first` when that second run passed: the check is flaky.
pub(super) fn check_again(run: &Run, first: Checked) -> (Checked, Option<Checked>) {
    check_again_with(first, || crate::loop_check::run_for_loop(&run.cwd, &run.check_cmd, run.time_min))
}

fn check_again_with(first: Checked, again: impl FnOnce() -> Checked) -> (Checked, Option<Checked>) {
    if first.pass() {
        return (first, None);
    }
    let second = again();
    if second.pass() { (second, Some(first)) } else { (second, None) }
}

/// What the Desk lead is told of a check command that failed once and passed when Cue ran it again.
pub(super) fn cmd_flaky_words(run: &Run, first: &Checked, head: &str) -> String {
    let at = if head.is_empty() { String::new() } else { format!(" at {head}") };
    let failing = if first.failing.is_empty() { String::new() } else { format!(" (failing: {})", first.failing.join(", ")) };
    format!("\n\n`{}` is flaky: it failed in {}{at}{failing}, then passed when Cue ran it again. Treat it as a flaky check, not a broken one.", run.check_cmd, run.cwd)
}

/// The checks run `run`'s problems name (#1404), "new" left out: those with a problem that failed both tries, and
/// those whose every problem was flaky.
pub(super) fn checks_of(run: &Run) -> (Vec<String>, Vec<String>) {
    use super::loop_checks::{check_of, read, NEW};
    let known = if run.checks.is_empty() { vec![] } else { read(&run.cwd, &run.checks).1.unwrap_or_default() };
    let (mut firm, mut flaky): (Vec<String>, Vec<String>) = (vec![], vec![]);
    for f in run.rounds.iter().flat_map(|r| r.found.iter()) {
        let mut parts = super::loop_report::finding(f);
        let c = check_of(&mut parts, &known);
        let list = if parts.flaky { &mut flaky } else { &mut firm };
        if c != NEW && !list.contains(&c) {
            list.push(c);
        }
    }
    flaky.retain(|c| !firm.contains(c));
    (firm, flaky)
}

impl Hub {
    /// Pass twice (#1406): run `run` of a loop with a checks page has ended, its problems told (or none). Each item of
    /// Desk `desk` whose fix landed and whose checks are all on that page gets a good run when none of them failed
    /// (flaky counts as failed) and its check command passed the first time (`clean`); any other such run starts its
    /// count again. Two good runs in a row: "Passes again" (desk/one_cause.rs `good_run`).
    pub(super) fn loop_good_run(&self, run: &Run, desk: &str, clean: bool) {
        if run.checks.is_empty() {
            return;
        }
        let Ok(known) = super::loop_checks::read(&run.cwd, &run.checks).1 else { return };
        let (firm, flaky) = checks_of(run);
        let bad: Vec<String> = firm.into_iter().chain(flaky).collect();
        let seen = crate::desk::one_cause::RunSeen { id: &run.id, name: "", started: run.created_ms };
        let now = now_ms();
        let fx = self.write(|st| {
            let mut fx = crate::desk::hub::core::desk::Effects::default();
            fx.items = crate::desk::one_cause::good_run(&mut st.desk, desk, &seen, &known, &bad, clean, now);
            fx
        });
        self.desk_done(fx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Round;

    fn failed(name: &str) -> Checked {
        Checked { exit: Some(1), failing: vec![name.into()], ..Default::default() }
    }

    #[test]
    fn a_failing_check_is_run_once_more_and_one_that_then_passes_is_flaky() {
        let ok = Checked { exit: Some(0), ..Default::default() };
        let (now, flaky) = check_again_with(failed("t::a"), || ok.clone());
        assert!(now.pass() && flaky == Some(failed("t::a")), "passed the second time: flaky");
        let (now, flaky) = check_again_with(failed("t::a"), || failed("t::b"));
        assert!(now == failed("t::b") && flaky.is_none(), "failed twice: reported as failing");
        let (now, flaky) = check_again_with(ok.clone(), || panic!("a passing check isn't run again"));
        assert!(now.pass() && flaky.is_none());
    }

    #[test]
    fn a_found_line_ending_flaky_is_told_as_flaky_and_never_counts_as_failing() {
        let f = super::super::loop_report::finding("high | Long sends are lost | where: send log | flaky | guess: x");
        assert!(f.flaky && f.more == ["where: send log", "guess: x"]);
        assert!(!super::super::loop_report::finding("low | A | where: flaky.rs").flaky);
        assert!(super::super::loop_report::finding("low | A | Flaky: passed on the second try").flaky);
        let found = vec!["high | Long sends are lost | flaky".to_string(), "low | Search drops a letter".to_string()];
        assert_eq!(flaky_words(&found), "1 of them flaky: passed when tried again");
        assert_eq!(flaky_words(&found[..1]), "flaky: it passed when tried again");
        assert_eq!(flaky_words(&found[1..]), "");
        let dir = std::env::temp_dir().join(format!("cue-twice-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("checks.md"), "- send-long: a long message is read\n- lead-chat: no message twice\n- search: finds\n").unwrap();
        let found = vec![
            "high | Long sends are lost | check: send-long | flaky".to_string(),
            "medium | A reply shows twice | check: lead-chat | flaky".to_string(),
            "low | A reply shows twice again | check: lead-chat".to_string(),
            "low | Search drops a letter | check: search".to_string(),
        ];
        let run = Run { id: "r3".into(), report: true, cwd: dir.to_string_lossy().into(), checks: "checks.md".into(), rounds: vec![Round { n: 1, found: found.clone(), ..Default::default() }], ..Default::default() };
        assert_eq!(checks_of(&run), (vec!["lead-chat".to_string(), "search".to_string()], vec!["send-long".to_string()]));
        let text = super::super::loop_report::report_message(&run, &found, &[("send-long".into(), FLAKY_HELD.into())], None, None, "");
        assert!(text.contains("It found 4 problems: 1 high, 1 medium, 2 low; 2 of them flaky: passed when tried again."), "{text}");
        assert!(text.contains(&format!("**send-long**{FLAKY_HELD}\n- Long sends are lost (high, flaky)")) && text.contains("- A reply shows twice (medium, flaky)"), "{text}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_check_command_that_passed_the_second_time_is_told_as_flaky() {
        let run = Run { id: "r4".into(), report: true, cwd: "/w".into(), check_cmd: "npm test".into(), ..Default::default() };
        let text = super::super::loop_report::report_message(&run, &[], &[], None, Some(&failed("t::a")), "abc123");
        assert!(text.contains("Its check was flaky.") && text.ends_with("`npm test` is flaky: it failed in /w at abc123 (failing: t::a), then passed when Cue ran it again. Treat it as a flaky check, not a broken one."), "{text}");
        assert!(!text.contains("Its check failed"), "{text}");
    }
}
