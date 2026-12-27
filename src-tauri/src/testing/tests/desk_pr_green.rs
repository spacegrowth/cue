//! A green pull request never sits unmerged without saying why (#2013, desk/hub/landing/pr_stand.rs): with plain "pr"
//! it says it's ready for a person to merge; with "pr_auto" each state GitHub holds it in gets its own words (a review,
//! a draft, an out-of-date branch Cue brings up to date, a head Cue didn't push), the lead is told once when a person
//! must act or nothing explains it after ten minutes, and the row waits on you only when you must act. No network:
//! `origin` is a bare repository and gh the fake of desk_pr.rs, its answers written by each test.

use super::desk_commit::item;
use super::desk_pr::{done, fin};
use super::team::git;
use crate::testing::World;
use serde_json::{json, Value};
use std::path::Path;

/// The fake gh's view of the open pull request: head `head`, merge state `state`, its one check ended `conclusion`
/// ("" for still running), GitHub's auto-merge `auto`, and `more` fields over those.
fn open_as(fake: &Path, head: &str, state: &str, conclusion: &str, auto: bool, more: Value) {
    let check = if conclusion.is_empty() {
        json!({ "__typename": "CheckRun", "name": "Tests", "status": "IN_PROGRESS" })
    } else {
        json!({ "__typename": "CheckRun", "name": "Tests", "status": "COMPLETED", "conclusion": conclusion })
    };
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

/// What the Desk's lead was told of item `id`'s pull request.
fn lead_told(w: &World, project: &str, id: &str) -> Vec<String> {
    let lead = w.hub().read(|st| st.desk.lead_sid(project).map(str::to_string)).unwrap();
    w.hosted.sent().into_iter().filter(|(s, t)| *s == lead && t.contains(&format!("#{id}")) && t.contains("pull/7")).map(|(_, t)| t).collect()
}

/// An item of a Desk landing `how`, in review: (project, item, its holder, the fake gh's folder, the commit pushed).
fn in_review(w: &World, how: &str) -> (String, String, String, std::path::PathBuf, String) {
    let (_, project, id, h, r) = done(w, json!({ "how": how }), true, "");
    let (bare, fake) = r.unwrap();
    assert_eq!(fin(w, &project)["step"], "review");
    let pushed = git(&bare, &["rev-parse", &format!("desk/{id}")]).trim().to_string();
    (project, id, h, fake, pushed)
}

fn wait(w: &World, project: &str) -> String {
    fin(w, project)["wait"].as_str().unwrap_or("").to_string()
}

fn yours(w: &World, project: &str) -> bool {
    fin(w, project)["you"].as_bool().unwrap_or(false)
}

/// The case that filed #2013: a Desk landing by plain pull request into its own branch for finished work, nothing
/// checked before landing, nothing pushed, steps after landing. The item said DONE and its pull request went green and
/// clean (no review asked, GitHub's auto-merge off) and sat for half an hour: the item "finishing" with nothing more,
/// no line in the lead's block, its session thinking it was finished. Now the row says it's ready to merge and who
/// does it, it waits on you, the lead is told once and its block says so, and Cue still doesn't merge it.
#[test]
fn a_green_plain_pull_request_into_the_desks_branch_is_never_left_silent() {
    use super::desk_commit::{ends, routed_with};
    use super::desk_lands::{set, Checker};
    let w = World::new();
    w.hub().desk_set_installer(std::sync::Arc::new(Checker::default()));
    let made = std::sync::Mutex::new(None);
    let (_, project, id, h) = routed_with(
        &w,
        |w, h, dir| {
            set(w, h, json!({ "where": "copy", "how": "pr", "onto": "next", "check": "none", "push": "never", "after": "command", "after_steps": ["echo ran"] }));
            git(dir, &["branch", "next"]);
            let r = super::desk_pr::remote(w, dir);
            git(dir, &["push", "-q", "origin", "next"]);
            *crate::locking::lock(&made, "test remote") = Some(r);
        },
        |_, _, _| {},
    );
    let (bare, fake) = crate::locking::lock(&made, "test remote").take().unwrap();
    let path = item(&w, &project, "Header jumps")["tree"]["path"].as_str().unwrap().to_string();
    std::fs::write(Path::new(&path).join("a.txt"), "a\n").unwrap();
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    assert_eq!((fin(&w, &project)["step"].as_str(), fin(&w, &project)["base"].as_str()), (Some("review"), Some("next")), "{}", fin(&w, &project));
    let pushed = git(&bare, &["rev-parse", &format!("desk/{id}")]).trim().to_string();
    // Green and clean, no review asked, GitHub's auto-merge off: as GitHub said it then.
    std::fs::write(fake.join("state"), json!({ "state": "OPEN", "mergeCommit": null, "headRefOid": pushed, "mergeable": "MERGEABLE", "mergeStateStatus": "CLEAN", "reviewDecision": "", "autoMergeRequest": null,
        "statusCheckRollup": [{ "__typename": "CheckRun", "name": "Tests", "status": "COMPLETED", "conclusion": "SUCCESS" }] }).to_string()).unwrap();
    for _ in 0..3 {
        look(&w, &id);
        w.advance(10 * 60_000);
    }
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["finish"]["step"].as_str()), (Some("finishing"), Some("review")), "still open: {it}");
    // Its row: ready to merge, and who does it; on you.
    let said = wait(&w, &project);
    assert!(said.contains("ready for you to merge on GitHub") && said.contains("Cue doesn't merge it"), "{said}");
    assert!(said.contains("\"Pull request, merged when checks pass\" (LANDS: how -> pr_auto)"), "{said}");
    assert!(yours(&w, &project), "waits on you: {it}");
    // The lead: told once, and its block says it.
    let told = lead_told(&w, &project, &id);
    assert_eq!(told.len(), 1, "told once: {told:?}");
    assert!(told[0].contains("Cue won't merge it") && told[0].contains("ready for you to merge"), "{}", told[0]);
    let lead = w.hub().read(|st| st.desk.lead_sid(&project).map(str::to_string)).unwrap();
    let (block, _) = w.hub().desk_block(&project, &lead, "", true, false);
    assert!(block.contains("its pull request https://example.test/o/r/pull/7 is open: Its checks passed") && block.contains("it waits on the user, on GitHub"), "the block says so: {block}");
    // Cue still doesn't merge with plain pull request.
    assert!(!asked(&fake).contains("pr merge"), "{}", asked(&fake));
}

#[test]
fn a_plain_pull_request_green_says_its_ready_for_a_person_to_merge_and_cue_never_merges_it() {
    let w = World::new();
    let (project, id, h, fake, pushed) = in_review(&w, "pr");
    // Its session was told who merges it, so it doesn't wait on Cue to.
    let brief = w.hosted.sent().into_iter().filter(|(s, t)| *s == h && t.contains(&format!("Desk item #{id}"))).map(|(_, t)| t).next().unwrap_or_default();
    assert!(brief.contains("a person merges it on GitHub") && brief.contains("Cue doesn't merge it"), "{brief}");
    // Checks still running: waits on them, not on you.
    open_as(&fake, &pushed, "BLOCKED", "", false, json!({}));
    look(&w, &id);
    assert!(wait(&w, &project).contains("Waiting for its checks"), "{}", wait(&w, &project));
    assert!(!yours(&w, &project));
    assert!(lead_told(&w, &project, &id).is_empty(), "nothing to tell yet");
    // Green and clean: ready for a person to merge, said so, and on you.
    open_as(&fake, &pushed, "CLEAN", "SUCCESS", false, json!({}));
    look(&w, &id);
    let said = wait(&w, &project);
    assert!(said.contains("ready for you to merge on GitHub") && said.contains("Cue doesn't merge"), "{said}");
    assert!(yours(&w, &project), "waits on you: {}", fin(&w, &project));
    assert!(!asked(&fake).contains("pr merge"), "Cue never merges with plain pr: {}", asked(&fake));
    // The lead is told once, with who acts.
    look(&w, &id);
    let told = lead_told(&w, &project, &id);
    assert_eq!(told.len(), 1, "told once: {told:?}");
    assert!(told[0].contains("Cue won't merge it"), "{}", told[0]);
    // Both name the choice where Cue merges a green one itself, and its exact LANDS: line.
    let named = "\"Pull request, merged when checks pass\" (LANDS: how -> pr_auto)";
    assert!(said.contains(named) && told[0].contains(named), "row: {said}\nlead: {}", told[0]);
}

#[test]
fn green_but_blocked_on_a_review_says_so_not_that_its_checks_are_running() {
    let w = World::new();
    let (project, id, _, fake, pushed) = in_review(&w, "pr_auto");
    open_as(&fake, &pushed, "BLOCKED", "SUCCESS", false, json!({ "reviewDecision": "REVIEW_REQUIRED" }));
    look(&w, &id);
    let said = wait(&w, &project);
    assert_ne!(said, crate::desk::hub::landing::pr_auto::CUE_WAITS, "its checks passed");
    assert!(said.contains("approving review"), "{said}");
    assert!(yours(&w, &project));
    assert!(!asked(&fake).contains("--match-head-commit"), "never merged past a required review");
    assert_eq!(lead_told(&w, &project, &id).len(), 1);
    // GitHub's auto-merge on, held by the same review: the same reason, not "merges by itself".
    open_as(&fake, &pushed, "BLOCKED", "SUCCESS", true, json!({ "reviewDecision": "REVIEW_REQUIRED" }));
    look(&w, &id);
    assert!(wait(&w, &project).contains("approving review"), "{}", wait(&w, &project));
    // Changes asked for: said too.
    open_as(&fake, &pushed, "BLOCKED", "SUCCESS", false, json!({ "reviewDecision": "CHANGES_REQUESTED" }));
    look(&w, &id);
    assert!(wait(&w, &project).contains("asked for changes"), "{}", wait(&w, &project));
}

#[test]
fn an_out_of_date_branch_is_brought_up_to_date_and_merged_once_green_again() {
    let w = World::new();
    let (project, id, _, fake, pushed) = in_review(&w, "pr_auto");
    open_as(&fake, &pushed, "BEHIND", "SUCCESS", false, json!({}));
    look(&w, &id);
    assert!(asked(&fake).contains("pr update-branch https://example.test/o/r/pull/7"), "{}", asked(&fake));
    assert!(wait(&w, &project).contains("brought it up to date"), "{}", wait(&w, &project));
    assert!(!yours(&w, &project), "Cue settles it itself");
    // GitHub's merge of main into it is the head now: taken as Cue's, as Cue asked for it.
    let merged = "f".repeat(40);
    std::fs::write(fake.join("commit"), json!({ "sha": merged, "committer": { "login": "web-flow" }, "parents": [{ "sha": pushed }, { "sha": "e".repeat(40) }] }).to_string()).unwrap();
    open_as(&fake, &merged, "BLOCKED", "", false, json!({}));
    look(&w, &id);
    assert_eq!(wait(&w, &project), crate::desk::hub::landing::pr_auto::CUE_WAITS, "its checks run again");
    open_as(&fake, &merged, "CLEAN", "SUCCESS", false, json!({}));
    look(&w, &id);
    assert!(asked(&fake).contains(&format!("--match-head-commit {merged}")), "{}", asked(&fake));
}

#[test]
fn a_head_cue_didnt_push_is_never_merged_and_githubs_auto_merge_is_turned_off() {
    let w = World::new();
    let (project, id, _, fake, _) = in_review(&w, "pr_auto");
    let other = "d".repeat(40);
    open_as(&fake, &other, "CLEAN", "SUCCESS", true, json!({}));
    look(&w, &id);
    assert!(asked(&fake).contains("pr merge https://example.test/o/r/pull/7 --disable-auto"), "{}", asked(&fake));
    let said = wait(&w, &project);
    assert!(said.contains("didn't push"), "{said}");
    assert!(yours(&w, &project));
    open_as(&fake, &other, "CLEAN", "SUCCESS", false, json!({}));
    look(&w, &id);
    assert!(!asked(&fake).contains("--match-head-commit"), "never merged: {}", asked(&fake));
}

#[test]
fn a_draft_says_so_and_waits_on_you() {
    let w = World::new();
    let (project, id, _, fake, pushed) = in_review(&w, "pr_auto");
    open_as(&fake, &pushed, "DRAFT", "SUCCESS", false, json!({ "isDraft": true }));
    look(&w, &id);
    assert!(wait(&w, &project).contains("draft"), "{}", wait(&w, &project));
    assert!(yours(&w, &project));
}

#[test]
fn green_and_held_for_no_reason_cue_can_name_tells_the_lead_once_after_ten_minutes() {
    let w = World::new();
    let (project, id, _, fake, pushed) = in_review(&w, "pr_auto");
    open_as(&fake, &pushed, "BLOCKED", "SUCCESS", false, json!({}));
    look(&w, &id);
    let said = wait(&w, &project);
    assert!(said.contains("Its checks passed") && said.contains("a required check"), "{said}");
    assert!(!yours(&w, &project), "nothing for you to do that Cue knows of");
    assert!(lead_told(&w, &project, &id).is_empty(), "not yet");
    w.advance(11 * 60_000);
    look(&w, &id);
    look(&w, &id);
    let told = lead_told(&w, &project, &id);
    assert_eq!(told.len(), 1, "told once: {told:?}");
    assert!(told[0].contains("not merged"), "{}", told[0]);
    assert!(!asked(&fake).contains("--match-head-commit"));
}

#[test]
fn the_row_waits_on_you_only_while_you_must_act() {
    let w = World::new();
    let (project, id, _, fake, pushed) = in_review(&w, "pr");
    open_as(&fake, &pushed, "CLEAN", "SUCCESS", false, json!({}));
    look(&w, &id);
    assert!(yours(&w, &project));
    // Someone turned GitHub's auto-merge on: nothing for you now.
    open_as(&fake, &pushed, "CLEAN", "SUCCESS", true, json!({}));
    look(&w, &id);
    assert!(!yours(&w, &project), "{}", fin(&w, &project));
    assert_eq!(item(&w, &project, "Header jumps")["finish"]["step"], "review");
}
