//! A pull request already in review follows the Desk's "How does it get onto main?" as it is now, between a person
//! merging it ("pr") and Cue merging it once green ("pr_auto") (#2110): told to merge green ones itself, Cue merges the
//! open ones too once their checks pass; told to stop, it stops, GitHub's auto-merge it turned on turned off with it.
//! What's saved on the item at its DONE (its way, its checks, its steps after landing) is kept. A review, a failed check
//! or a clash still holds one, said on its row. No network: `origin` is a bare repository and gh the fake of
//! desk_pr.rs, its answers written by each test.

use super::desk_commit::item;
use super::desk_pr::{done, fin};
use super::team::git;
use crate::testing::World;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// The fake gh's view of the open pull request at head `head`: merge state `state`, its one check ended `conclusion`,
/// GitHub's auto-merge `auto`, and `more` fields over those.
fn open_as(fake: &Path, head: &str, state: &str, conclusion: &str, auto: bool, more: Value) {
    let check = json!({ "__typename": "CheckRun", "name": "Tests", "status": "COMPLETED", "conclusion": conclusion, "detailsUrl": "https://example.test/o/r/actions/runs/42/job/9" });
    let mut v = json!({ "state": "OPEN", "mergeCommit": null, "headRefOid": head, "mergeable": "MERGEABLE", "mergeStateStatus": state,
        "autoMergeRequest": if auto { json!({ "enabledAt": "x" }) } else { Value::Null }, "reviewDecision": "", "isDraft": false, "statusCheckRollup": [check] });
    for (k, x) in more.as_object().cloned().unwrap_or_default() {
        v[k] = x;
    }
    std::fs::write(fake.join("state"), v.to_string()).unwrap();
}

fn asked(fake: &Path) -> String {
    std::fs::read_to_string(fake.join("args")).unwrap_or_default()
}

fn look(w: &World, id: &str) {
    w.hub().desk_pr_look(id);
    w.settle();
}

fn wait(w: &World, project: &str) -> String {
    fin(w, project)["wait"].as_str().unwrap_or("").to_string()
}

/// The Desk's "How does it get onto main?" set to `how` now, as Settings or the lead's LANDS: line saves it.
fn desk_now(project: &str, how: &str) {
    crate::desk::lands::save(project, crate::desk::lands::Place::Repo, &json!({ "where": "copy", "how": how })).unwrap();
}

/// An item of a Desk landing `how`, in review: (project, item, the fake gh's folder, the commit pushed).
fn in_review(w: &World, how: &str) -> (String, String, PathBuf, String) {
    let (_, project, id, _, r) = done(w, json!({ "how": how }), true, "");
    let (bare, fake) = r.unwrap();
    assert_eq!(fin(w, &project)["step"], "review");
    let pushed = git(&bare, &["rev-parse", &format!("desk/{id}")]).trim().to_string();
    (project, id, fake, pushed)
}

fn merged_by_cue(fake: &Path, pushed: &str) -> bool {
    asked(fake).contains(&format!("--match-head-commit {pushed}"))
}

#[test]
fn told_to_merge_green_ones_cue_merges_one_already_in_review_and_keeps_its_answer() {
    let w = World::new();
    let (project, id, fake, pushed) = in_review(&w, "pr");
    let answer = item(&w, &project, "Header jumps")["landing"].clone();
    open_as(&fake, &pushed, "CLEAN", "SUCCESS", false, json!({}));
    look(&w, &id);
    let said = wait(&w, &project);
    assert!(said.contains("ready for you to merge") && said.contains("LANDS: how -> pr_auto"), "the advice: {said}");
    assert!(!merged_by_cue(&fake, &pushed));
    // The advice taken: this one merges now, not only items that finish later.
    desk_now(&project, "pr_auto");
    look(&w, &id);
    assert!(merged_by_cue(&fake, &pushed), "{}", asked(&fake));
    assert_eq!(wait(&w, &project), "Its checks passed; Cue merged it");
    assert!(!fin(&w, &project)["you"].as_bool().unwrap_or(false), "nothing waits on you: {}", fin(&w, &project));
    assert_eq!(item(&w, &project, "Header jumps")["landing"], answer, "what it said DONE with (way, checks, steps after) is kept");
    // Merged on GitHub: it lands as any merged pull request does.
    git(&fake.parent().unwrap().join("origin.git"), &["update-ref", "refs/heads/main", &pushed]);
    std::fs::write(fake.join("state"), json!({ "state": "MERGED", "mergeCommit": { "oid": pushed } }).to_string()).unwrap();
    look(&w, &id);
    assert_eq!(item(&w, &project, "Header jumps")["state"], "to_check", "landed: {}", item(&w, &project, "Header jumps"));
}

#[test]
fn told_to_merge_green_ones_a_review_or_a_failed_check_still_holds_one_in_review() {
    let w = World::new();
    let (project, id, fake, pushed) = in_review(&w, "pr");
    desk_now(&project, "pr_auto");
    open_as(&fake, &pushed, "BLOCKED", "SUCCESS", false, json!({ "reviewDecision": "REVIEW_REQUIRED" }));
    look(&w, &id);
    let said = wait(&w, &project);
    assert!(said.contains("approving review") && said.contains("Cue merges it"), "{said}");
    open_as(&fake, &pushed, "UNSTABLE", "FAILURE", false, json!({}));
    look(&w, &id);
    let said = wait(&w, &project);
    assert!(said.contains("\"Tests\" failed on GitHub") && said.contains("nothing merges"), "{said}");
    assert!(!merged_by_cue(&fake, &pushed), "never merged: {}", asked(&fake));
}

#[test]
fn told_to_stop_cue_stops_merging_one_in_review_and_turns_off_the_auto_merge_it_turned_on() {
    let w = World::new();
    let (project, id, fake, pushed) = in_review(&w, "pr_auto");
    assert!(asked(&fake).contains("--auto --squash"), "Cue turned GitHub's auto-merge on as it opened: {}", asked(&fake));
    desk_now(&project, "pr");
    open_as(&fake, &pushed, "CLEAN", "SUCCESS", true, json!({}));
    look(&w, &id);
    assert_eq!(asked(&fake).matches("--disable-auto").count(), 1, "{}", asked(&fake));
    let said = wait(&w, &project);
    assert!(said.contains("ready for you to merge"), "{said}");
    assert!(fin(&w, &project)["you"].as_bool().unwrap_or(false));
    // GitHub's auto-merge off now: nothing merges it, and it isn't turned off again.
    open_as(&fake, &pushed, "CLEAN", "SUCCESS", false, json!({}));
    look(&w, &id);
    assert!(!merged_by_cue(&fake, &pushed), "{}", asked(&fake));
    // A person turns it on again on GitHub: theirs, left on.
    open_as(&fake, &pushed, "CLEAN", "SUCCESS", true, json!({}));
    look(&w, &id);
    assert_eq!(asked(&fake).matches("--disable-auto").count(), 1, "{}", asked(&fake));
}

#[test]
fn the_desks_setting_now_holds_after_a_restart() {
    let mut w = World::new();
    let (project, id, fake, pushed) = in_review(&w, "pr");
    desk_now(&project, "pr_auto");
    w.relaunch();
    w.hub().desk_set_gh(&fake.join("gh").to_string_lossy());
    open_as(&fake, &pushed, "CLEAN", "SUCCESS", false, json!({}));
    look(&w, &id);
    assert!(merged_by_cue(&fake, &pushed), "{}", asked(&fake));
}

#[test]
fn the_leads_line_for_the_change_says_it_covers_those_in_review() {
    // Said in each choice's own words, the same in Settings and the lead's <desk> block; the change itself is named as
    // Settings names it (desk/lands_tests.rs).
    use crate::desk::lands::{defaults, lead_line, propose, Place, PARTS};
    let how = PARTS.iter().find(|p| p.key == "how").unwrap();
    for key in ["pr", "pr_auto"] {
        let help = how.choices.iter().find(|c| c.key == key).unwrap().help;
        assert!(help.contains("already in review"), "Settings: {help}");
        let mut l = defaults(Place::Repo);
        l.how = key;
        assert!(lead_line(&l).contains(help), "the lead's block: {}", lead_line(&l));
        let (set, _) = propose(&json!({}), "web", Place::Repo, "how", key, &[]).unwrap();
        assert_eq!(set["how"], key);
    }
}
