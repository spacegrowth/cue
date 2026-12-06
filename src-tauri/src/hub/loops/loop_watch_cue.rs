//! Cue's own watcher rules (docs/checks.md, "Watcher rules"; docs/reviews/bug-loop-approach.md B3) run over 5 December's
//! send log (testdata, a machine's name taken out). That day: the Desk lead's big lines stuck behind its input, so
//! 18:06 and 18:30 were never taken, and at 16:45 a 42 KB summary never went in while Cue marked it read.

use super::loop_watch::{rules, scan, Hit};

/// The rules as the checks page gives them: its first ```text block after "## Watcher rules".
fn cue_rules() -> String {
    let page = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/checks.md")).unwrap();
    let after = page.split("## Watcher rules").nth(1).expect("the checks page has its watcher rules");
    after.split("```text").nth(1).and_then(|b| b.split("```").next()).expect("in a ```text block").to_string()
}

const DAY: &str = include_str!("testdata/sends-2026-12-05.log");

/// The host's note on the 16:45 summary, as Cue writes it in the send log since #1411. That day's host record was
/// cleared with its host at the next install; its seq 1030-1098 are quoted in send-reliability-review-3.md.
const HOST_1645: &str = "2026-12-05 16:45:40.900 937b2bc1 host: a line of 42284 bytes to its input isn't all in after 500 ms: it isn't reading its input\n";

fn hits() -> Vec<Hit> {
    let (r, bad) = rules(&cue_rules());
    assert!(bad.is_empty(), "every rule on the page can be used: {bad:?}");
    assert_eq!(r.len(), 6, "six rules");
    scan(&format!("{DAY}{HOST_1645}"), &r)
}

fn hit<'a>(hits: &'a [Hit], rule: &str) -> &'a Hit {
    hits.iter().find(|h| h.rule == rule).unwrap_or_else(|| panic!("{rule} flags something: {hits:?}"))
}

#[test]
fn over_5_december_the_rules_flag_18_06_and_18_30_never_taken_and_16_45_from_the_host() {
    let h = hits();
    let never = hit(&h, "never-taken");
    assert!(never.times.iter().any(|t| t.ends_with("18:06:05")) && never.times.iter().any(|t| t.ends_with("18:30:50")), "{never:?}");
    let host = hit(&h, "host-big-line-stuck");
    assert_eq!((host.count, host.first.as_str(), host.highest), (1, "2026-12-05 16:45:40", Some(42284.0)));
}

#[test]
fn each_rule_is_one_problem_listing_what_it_flagged() {
    let h = hits();
    // One Hit per rule at most, by construction; read-again is new since that day, so it flags nothing.
    let names: Vec<&str> = h.iter().map(|h| h.rule.as_str()).collect();
    assert_eq!(names, ["never-taken", "taken-late", "self-restart", "left-sending", "host-big-line-stuck"]);
    let counts: Vec<usize> = h.iter().map(|h| h.count).collect();
    // Each checked by hand against the session's conversation file and the reviews (#1411). All real but one
    // never-taken: 22:22:44 was read 7 s in, but taken by a session already shown working went unlogged then (fixed).
    assert_eq!(counts, [13, 15, 6, 2, 1]);
    let left = hit(&h, "left-sending");
    assert_eq!(left.times, ["2026-12-05 17:38:06", "2026-12-05 18:05:21"], "the bookkeeping lines of a few ms aren't flagged");
}
