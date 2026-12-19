//! A landing's steps, kept on the item (#1127): which passed, which command failed and its first error lines, in
//! the messages too; a retry carries on from the failed step without running the ones that passed again; and an item
//! whose work already landed goes to you to review without landing again.

use super::desk_commit::{ends, item, routed_with};
use super::desk_lands::set;
use super::team::git;
use crate::testing::World;
use serde_json::{json, Value};

/// A fresh scratch path for a step to write to or test for.
fn scratch(w: &World, name: &str) -> String {
    w.home().join(name).to_string_lossy().to_string()
}

/// Item `it`'s recorded steps of part `step`, as (name, ok).
fn ran(it: &Value, step: &str) -> Vec<(String, bool)> {
    it["finish"]["ran"].as_array().cloned().unwrap_or_default().iter().filter(|r| r["step"] == step).map(|r| (r["name"].as_str().unwrap_or("").to_string(), r["ok"].as_bool().unwrap_or(false))).collect()
}

/// An item with these steps after landing, its work in its copy, said DONE: (main checkout, project, id).
fn landed_with_after(w: &World, after: Value) -> (std::path::PathBuf, String, String) {
    landed_file_with_after(w, after, "a.txt")
}

/// The same, its work being `file`.
fn landed_file_with_after(w: &World, after: Value, file: &str) -> (std::path::PathBuf, String, String) {
    let (dir, project, id, h) = routed_with(w, |w, h, _| set(w, h, json!({ "after": "command", "after_steps": after })), |_, _, _| {});
    let path = item(w, &project, "Header jumps")["tree"]["path"].as_str().unwrap().to_string();
    std::fs::write(std::path::Path::new(&path).join(file), "a\n").unwrap();
    ends(w, &h, &format!("Fixed.\nDONE: #{id}"));
    (dir, project, id)
}

/// A landing that changed only documents runs none of its project's steps after landing and goes to check (#1395).
#[test]
fn a_landing_of_only_documents_runs_no_step_after_landing() {
    let w = World::new();
    let ran_file = scratch(&w, "after-ran");
    let (dir, project, id) = landed_file_with_after(&w, json!([format!("[Deploy] echo one >> {ran_file}")]), "plan.md");
    let it = item(&w, &project, "Header jumps");
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), format!("Header jumps (#{id})"), "landed: {it}");
    assert_eq!(it["state"], "to_check", "{it}");
    assert!(!std::path::Path::new(&ran_file).exists(), "no step ran: {it}");
    assert_eq!(ran(&it, "after"), vec![], "{it}");
}

/// One that changed code runs them.
#[test]
fn a_landing_with_code_runs_its_steps_after_landing() {
    let w = World::new();
    let ran_file = scratch(&w, "after-ran");
    let (_, project, _) = landed_file_with_after(&w, json!([format!("[Deploy] echo one >> {ran_file}")]), "a.txt");
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "to_check", "{it}");
    assert_eq!(std::fs::read_to_string(&ran_file).unwrap(), "one\n", "{it}");
    assert_eq!(ran(&it, "after"), vec![("Deploy".to_string(), true)], "{it}");
}

/// A step after landing fails after the commit made it to main: the item says the commit passed, which step failed with
/// its command and first error line, and the lead is told the same. Run again, it carries on at the failed step: the
/// one before it isn't run again and nothing is committed again.
#[test]
fn a_step_failing_after_the_commit_says_which_and_a_retry_carries_on_from_it() {
    let w = World::new();
    let (first, ok) = (scratch(&w, "first-ran"), scratch(&w, "deploy-ok"));
    let after = json!([format!("[First] echo one >> {first}"), format!("[Deploy] echo 'error: the deploy broke' >&2; test -e {ok}")]);
    let (dir, project, id) = landed_with_after(&w, after);
    // Its first stop is tried once more by itself (#1731, retry.rs): still finishing, nobody told yet.
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "finishing", "{it}");
    assert_ne!(it["stopped"], true, "{it}");
    assert!(it["latest"].as_str().unwrap_or_default().ends_with("Trying once more."), "{it}");
    assert!(w.hosted.sent().iter().all(|(_, t)| !t.contains("Failed at after \"Deploy\"")), "the lead isn't told yet");
    // It stops again: as before.
    w.advance(31_000);
    let it = item(&w, &project, "Header jumps");
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), format!("Header jumps (#{id})"), "landed: {it}");
    assert_eq!((it["state"].as_str(), it["finish"]["step"].as_str()), (Some("finishing"), Some("after_failed")), "{it}");
    assert_eq!(ran(&it, "commit"), vec![(String::new(), true)], "its commit passed: {it}");
    assert_eq!(ran(&it, "after"), vec![("First".to_string(), true), ("Deploy".to_string(), false)], "{it}");
    let q = it["finish"]["question"].as_str().unwrap_or_default();
    assert!(q.contains("\"Deploy\"") && q.contains(&format!("test -e {ok}")) && q.contains("error: the deploy broke"), "names the command and its first error line: {q}");
    let failed = it["finish"]["ran"].as_array().unwrap().iter().find(|r| r["ok"] == false).cloned().unwrap();
    assert_eq!(failed["said"], "error: the deploy broke", "{failed}");
    let told = w.hosted.sent().into_iter().any(|(_, t)| t.contains(&format!("Desk item #{id}")) && t.contains("Failed at after \"Deploy\"") && t.contains("error: the deploy broke") && t.contains("Done, not run again on a retry: commit, after \"First\""));
    assert!(told, "the lead is told which steps passed and what failed: {:?}", w.hosted.sent());
    let head = git(&dir, &["rev-parse", "HEAD"]);
    std::fs::write(&ok, "").unwrap();
    w.hub().desk_item_act(&id, "rerun", "").unwrap();
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "to_check", "carried on and went to check: {it}");
    assert_eq!(std::fs::read_to_string(&first).unwrap(), "one\n", "the step that passed isn't run again");
    assert_eq!(git(&dir, &["rev-parse", "HEAD"]), head, "not landed again");
    assert_eq!(ran(&it, "after"), vec![("First".to_string(), true), ("Deploy".to_string(), true)], "{it}");
}

/// Stopped after its work landed, an item goes to you to review as it is: no new commit, no step run again.
#[test]
fn a_landed_item_stopped_after_goes_to_review_without_landing_again() {
    let w = World::new();
    let first = scratch(&w, "first-ran");
    let (dir, project, id) = landed_with_after(&w, json!([format!("[First] echo one >> {first}"), "[Deploy] exit 3"]));
    assert_eq!(item(&w, &project, "Header jumps")["finish"]["step"], "after_failed");
    let head = git(&dir, &["rev-parse", "HEAD"]);
    let it = w.hub().desk_item_act(&id, "to_review", "").unwrap();
    let it = serde_json::to_value(&it).unwrap();
    assert_eq!(it["state"], "to_check", "{it}");
    assert_eq!(git(&dir, &["rev-parse", "HEAD"]), head, "nothing landed again");
    assert_eq!(std::fs::read_to_string(&first).unwrap(), "one\n", "no step run again");
}

/// An item not on main yet can't skip to review.
#[test]
fn an_item_whose_check_failed_cant_skip_to_review() {
    let w = World::new();
    let (_, project, id, h) = routed_with(&w, |w, h, _| set(w, h, json!({ "check": "command", "check_steps": ["exit 1"] })), |_, _, _| {});
    let path = item(&w, &project, "Header jumps")["tree"]["path"].as_str().unwrap().to_string();
    std::fs::write(std::path::Path::new(&path).join("a.txt"), "a\n").unwrap();
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    assert_eq!(item(&w, &project, "Header jumps")["finish"]["step"], "check_failed");
    assert!(w.hub().desk_item_act(&id, "to_review", "").is_err());
}

/// A check whose second step fails names it and its first error lines to the holder; run again with nothing
/// changed, the step that passed on the same tree isn't run again, and it lands.
#[test]
fn a_failed_check_names_its_step_and_a_retry_skips_the_steps_that_passed() {
    let w = World::new();
    let (lint, ok) = (scratch(&w, "lint-ran"), scratch(&w, "unit-ok"));
    let steps = json!([format!("[Lint] echo lint >> {lint}"), format!("[Unit tests] echo 'compiling'; echo 'FAIL header test'; test -e {ok}")]);
    let (dir, project, id, h) = routed_with(&w, |w, h, _| set(w, h, json!({ "check": "command", "check_steps": steps })), |_, _, _| {});
    let path = item(&w, &project, "Header jumps")["tree"]["path"].as_str().unwrap().to_string();
    std::fs::write(std::path::Path::new(&path).join("a.txt"), "a\n").unwrap();
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["finish"]["step"], "check_failed", "{it}");
    let q = it["finish"]["question"].as_str().unwrap_or_default();
    assert!(q.starts_with("Its check failed at \"Unit tests\"") && q.contains("FAIL header test"), "{q}");
    assert_eq!(ran(&it, "check"), vec![("Lint".to_string(), true), ("Unit tests".to_string(), false)], "{it}");
    let told = w.hosted.sent().into_iter().any(|(_, t)| t.contains("Failed at check \"Unit tests\"") && t.contains("First error lines:\nFAIL header test"));
    assert!(told, "the failed step and its first error lines are said: {:?}", w.hosted.sent());
    std::fs::write(&ok, "").unwrap();
    w.hub().desk_item_act(&id, "rerun", "").unwrap();
    assert_eq!(std::fs::read_to_string(&lint).unwrap(), "lint\n", "Lint passed on this tree: not run again");
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), format!("Header jumps (#{id})"), "landed: {}", item(&w, &project, "Header jumps"));
}
