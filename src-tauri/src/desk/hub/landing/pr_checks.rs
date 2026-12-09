//! A pull request made safe (#1538, step 2 of work/github-merge-queue-plan.md). What a pull request carries besides
//! its commits (its title, its text and its branch's name) is checked for the words that must not go public before
//! anything is pushed, as its commits are (push_check.rs). And an open one is read for trouble while it's in review:
//! a check that failed on GitHub, or a clash with the branch it goes into, sends the item back to its holder saying
//! why (with the failed part of the check's log when gh can give it). Its pull request stays open; the holder's next
//! DONE pushes the fix to the same branch and the item is in review again.

use crate::desk::hub::landing::push_check::{found_in, words_for};
use crate::desk::hub::landing::remote_item::remote_of;
use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, Finish, ItemTree};

/// What gh is asked about a pull request in review.
pub(crate) const PR_FIELDS: &str = "state,mergeCommit,mergeable,headRefOid,statusCheckRollup";

/// A check's ending that counts as failed (a run of GitHub's, or a status another service set).
const FAILED_RUN: [&str; 5] = ["FAILURE", "TIMED_OUT", "CANCELLED", "ACTION_REQUIRED", "STARTUP_FAILURE"];
const FAILED_STATUS: [&str; 2] = ["FAILURE", "ERROR"];

/// What's wrong with an open pull request.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Trouble {
    /// It clashes with the branch it goes into.
    Clash,
    /// These checks failed (by name); the first one's GitHub run, when it's one.
    Failed { names: Vec<String>, run: Option<String> },
}

/// The trouble in a pull request as gh describes it (`v`, fields `PR_FIELDS`), judged only while its head is still
/// `pushed` (what Cue pushed; a head gh hasn't caught up with yet says nothing). None: nothing wrong yet.
pub(crate) fn trouble(v: &Value, pushed: &str) -> Option<Trouble> {
    let head = v["headRefOid"].as_str().unwrap_or("");
    if !head.is_empty() && !pushed.is_empty() && !(head.starts_with(pushed) || pushed.starts_with(head)) {
        return None;
    }
    if v["mergeable"].as_str() == Some("CONFLICTING") {
        return Some(Trouble::Clash);
    }
    let checks = v["statusCheckRollup"].as_array().map(Vec::as_slice).unwrap_or_default();
    let failed: Vec<&Value> = checks
        .iter()
        .filter(|c| {
            let ended = |key: &str, of: &[&str]| c[key].as_str().is_some_and(|s| of.contains(&s));
            ended("conclusion", &FAILED_RUN) || (c["__typename"].as_str() == Some("StatusContext") && ended("state", &FAILED_STATUS))
        })
        .collect();
    if failed.is_empty() {
        return None;
    }
    let name = |c: &Value| ["name", "context"].iter().find_map(|k| c[*k].as_str().filter(|s| !s.is_empty())).unwrap_or("a check").to_string();
    let mut names: Vec<String> = failed.iter().map(|c| name(c)).collect();
    names.dedup();
    let run = failed.iter().find_map(|c| ["detailsUrl", "targetUrl"].iter().find_map(|k| c[*k].as_str().and_then(run_of)));
    Some(Trouble::Failed { names, run })
}

/// The GitHub run in a check's link (".../actions/runs/123/job/456" → "123").
fn run_of(url: &str) -> Option<String> {
    let rest = url.split("/actions/runs/").nth(1)?;
    let id: String = rest.chars().take_while(char::is_ascii_digit).collect();
    (!id.is_empty()).then_some(id)
}

/// Whether a pull request of `project` may go out with branch `branch`, title `title` and text `body`: Ok, or why
/// not, each find named. Checked before its branch is pushed: a branch's name is public the moment it's pushed.
pub(crate) fn pr_text_allowed(project: &str, branch: &str, title: &str, body: &str) -> Result<(), String> {
    pr_text_allowed_words(&words_for(project), branch, title, body)
}

fn pr_text_allowed_words(words: &[String], branch: &str, title: &str, body: &str) -> Result<(), String> {
    let finds: Vec<String> = [("its branch's name", branch), ("its title", title), ("its text", body)]
        .iter()
        .flat_map(|(place, text)| found_in(text, words).into_iter().map(move |w| format!("\"{w}\" in {place}")))
        .collect();
    if finds.is_empty() {
        return Ok(());
    }
    Err(format!("Not pushed: words that must not go public are in its pull request: {}. Change the item so they're gone, then run the landing again", finds.join("; ")))
}

impl Hub {
    /// Item `it`, in review (`f`, its copy `t`), its pull request open and read as `v`: sent back to its holder when
    /// that pull request clashes or a check failed. Whether it was.
    pub(crate) fn pr_trouble(&self, it: &DeskItem, f: &Finish, t: &ItemTree, v: &Value) -> bool {
        let Some(trouble) = trouble(v, &f.commit) else { return false };
        let base = if f.base.is_empty() { crate::desk::hub::landing::main_line::main_ref(&t.repo).unwrap_or_default() } else { f.base.clone() };
        self.write(|st| st.desk.run.pr_looked.remove(&it.id));
        match trouble {
            Trouble::Clash => {
                let remote = (!t.repo.is_empty()).then(|| remote_of("", &t.repo, &base)).flatten().unwrap_or_else(|| "origin".into());
                let at = if t.path.is_empty() { String::new() } else { format!(" in {}", t.path) };
                let q = format!(
                    "Its pull request clashes with {base} on GitHub ({}):{at} fetch {base} from {remote}, merge {remote}/{base} into {}, settle the clash there, and say DONE again; its pull request stays open and gets the fix",
                    f.pr, t.branch
                );
                self.finish_clash(it, &q);
            }
            Trouble::Failed { names, run } => {
                let named = names.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(", ");
                let q = format!("Its pull request's check {named} failed on GitHub ({}): fix it in its copy and say DONE again; its pull request stays open and gets the fix", f.pr);
                let log = run.and_then(|r| self.gh(&t.repo, &["run", "view", &r, "--log-failed"]).ok()).unwrap_or_default();
                self.finish_back(it, &q, "check_failed", &log, true);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_failed_run_or_status_is_trouble_and_names_the_check_and_its_run() {
        let v = json!({ "headRefOid": "abc123", "mergeable": "MERGEABLE", "statusCheckRollup": [
            { "__typename": "CheckRun", "name": "Lint", "status": "COMPLETED", "conclusion": "SUCCESS" },
            { "__typename": "CheckRun", "name": "Tests", "status": "COMPLETED", "conclusion": "FAILURE", "detailsUrl": "https://example.test/o/r/actions/runs/42/job/9" },
            { "__typename": "StatusContext", "context": "ci/other", "state": "ERROR", "targetUrl": "https://ci.example.test/1" },
        ]});
        assert_eq!(trouble(&v, "abc123"), Some(Trouble::Failed { names: vec!["Tests".into(), "ci/other".into()], run: Some("42".into()) }));
    }

    #[test]
    fn running_or_passing_checks_and_an_unknown_merge_are_no_trouble() {
        let v = json!({ "mergeable": "UNKNOWN", "statusCheckRollup": [
            { "__typename": "CheckRun", "name": "Tests", "status": "IN_PROGRESS", "conclusion": "" },
            { "__typename": "StatusContext", "context": "ci", "state": "PENDING" },
        ]});
        assert_eq!(trouble(&v, ""), None);
        assert_eq!(trouble(&json!({ "state": "OPEN" }), "abc"), None, "gh saying nothing of checks");
    }

    #[test]
    fn a_clash_comes_first_and_an_old_head_says_nothing() {
        let v = json!({ "headRefOid": "abc123", "mergeable": "CONFLICTING", "statusCheckRollup": [{ "name": "Tests", "conclusion": "FAILURE" }] });
        assert_eq!(trouble(&v, "abc123"), Some(Trouble::Clash));
        assert_eq!(trouble(&v, "def456"), None, "the fix pushed, gh not caught up: not judged on the old head");
    }

    #[test]
    fn words_in_a_pull_requests_branch_title_or_text_refuse_it() {
        let words = vec!["Zorblax".to_string(), "quuxcorp".to_string()];
        assert_eq!(pr_text_allowed_words(&words, "desk/7", "Header jumps (#7)", "Desk item #7."), Ok(()));
        let no = pr_text_allowed_words(&words, "desk/zorblax-7", "Fix for QuuxCorp", "Done when: Zorblax sees it").unwrap_err();
        assert!(no.starts_with("Not pushed"), "{no}");
        for find in ["\"Zorblax\" in its branch's name", "\"quuxcorp\" in its title", "\"Zorblax\" in its text"] {
            assert!(no.contains(find), "{find}: {no}");
        }
    }
}
