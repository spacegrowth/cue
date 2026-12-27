//! Why an open pull request isn't merged yet, in plain words, and who acts (#2013). A green pull request used to sit
//! with "In review" and nothing more (plain "pr": Cue never merges, and nothing said a person must), or "Waiting for its
//! checks to pass" when they all had (pr_auto.rs, for a review it lacked, a draft, an out-of-date branch, a head Cue
//! didn't push). Now each state GitHub holds it in is said as it is:
//!
//! - its checks running: it waits on them; green with plain "pr": ready for a person to merge, Cue never does;
//! - a review missing or changes asked for, a draft, commits Cue didn't push: a person must act, said so;
//! - out of date with the branch it goes into: brought up to date by Cue on GitHub (`gh pr update-branch`) with
//!   "pr_auto", its checks then run again; GitHub's merge of that branch onto it is the one head Cue takes as its own;
//! - held for nothing Cue can name: said with GitHub's state, and the lead told once it's been open ten minutes.
//!
//! An item a person must act on is marked `you` (the window lists it as waiting on you) and its lead told once. Cue
//! never merges past a required review, a failed required check (pr_checks.rs) or a head it didn't push; it turns
//! GitHub's auto-merge off for a head it didn't push. Items on another machine (remote_pr.rs) take the same path.

use crate::desk::hub::landing::git::because;
use crate::desk::hub::landing::pr_auto::{AUTO_ON, CUE_WAITS};
use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, Finish};

/// What gh is asked of a pull request in review besides `PR_FIELDS`, to tell why it isn't merged.
pub(crate) const STAND_FIELDS: &str = "autoMergeRequest,mergeStateStatus,reviewDecision,isDraft";

/// How long a pull request with no checks on it yet may wait for some to show before Cue takes it as having none.
const NO_CHECKS_MS: u64 = 2 * 60_000;
/// How long a pull request may stay open, unmerged for nothing Cue can name, before its lead is told.
pub(crate) const UNMERGED_TELL_MS: u64 = 10 * 60_000;

/// The landing choice where Cue merges a green pull request itself, by its name in Settings and its LANDS: line: said
/// wherever a green one waits for a person under plain "pr" (its row, its lead, the lead's <desk> block).
pub(crate) const PR_AUTO_NAMED: &str = "\"Pull request, merged when checks pass\" (LANDS: how -> pr_auto)";

/// Where an open pull request stands for merging (judged after pr_checks.rs found no failed check and no clash).
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Stand {
    /// Its checks are running, or none has shown yet.
    Checks,
    /// Nothing in the way: it can merge now.
    Clean,
    /// Behind the branch it goes into, which GitHub wants up to date.
    Behind,
    /// A required review is missing, or a reviewer asked for changes (`changes`).
    Review { changes: bool },
    /// A draft.
    Draft,
    /// Its head isn't the commit Cue pushed.
    OtherHead,
    /// GitHub won't merge it yet for nothing Cue can name: its merge state ("BLOCKED", "UNSTABLE", "UNKNOWN", "").
    Unclear(String),
}

/// Who merges it once nothing holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum By {
    /// A person, on GitHub (plain "pr").
    Person,
    /// Cue ("pr_auto" with GitHub's auto-merge off).
    Cue,
    /// GitHub's auto-merge.
    Github,
}

/// Whether head `head` is commit `pushed` (either may be shortened).
pub(crate) fn same_head(head: &str, pushed: &str) -> bool {
    !head.is_empty() && !pushed.is_empty() && (head.starts_with(pushed) || pushed.starts_with(head))
}

/// Whether a check in gh's `statusCheckRollup` is still running.
fn running(c: &Value) -> bool {
    match c["__typename"].as_str() {
        Some("StatusContext") => matches!(c["state"].as_str(), Some("PENDING" | "EXPECTED")),
        _ => c["status"].as_str().is_some_and(|s| s != "COMPLETED"),
    }
}

/// `v` (gh's view with `STAND_FIELDS`, Cue having pushed `pushed`) judged; `open_ms` how long it's been open.
pub(crate) fn stand(v: &Value, pushed: &str, open_ms: u64) -> Stand {
    let head = v["headRefOid"].as_str().unwrap_or("");
    let state = v["mergeStateStatus"].as_str().unwrap_or("");
    if head.is_empty() || pushed.is_empty() {
        return Stand::Unclear(String::new());
    }
    if !same_head(head, pushed) {
        return Stand::OtherHead;
    }
    if v["isDraft"].as_bool() == Some(true) || state == "DRAFT" {
        return Stand::Draft;
    }
    match v["reviewDecision"].as_str() {
        Some("REVIEW_REQUIRED") => return Stand::Review { changes: false },
        Some("CHANGES_REQUESTED") if !matches!(state, "CLEAN" | "HAS_HOOKS") => return Stand::Review { changes: true },
        _ => {}
    }
    if state == "BEHIND" {
        return Stand::Behind;
    }
    let checks = v["statusCheckRollup"].as_array().map(Vec::as_slice).unwrap_or_default();
    if checks.iter().any(running) || (checks.is_empty() && open_ms < NO_CHECKS_MS) {
        return Stand::Checks;
    }
    match state {
        "CLEAN" | "HAS_HOOKS" => Stand::Clean,
        other => Stand::Unclear(other.to_string()),
    }
}

/// What holds a pull request GitHub won't merge in merge state `state`, going into `base`.
fn held_by(state: &str, base: &str) -> String {
    match state {
        "BLOCKED" => format!("GitHub blocks it, for a required check that hasn't reported or another rule of {base}"),
        "UNSTABLE" => "a check that isn't required didn't pass".into(),
        "DIRTY" => format!("it clashes with {base}"),
        "UNKNOWN" | "" => "GitHub is still working out whether it can merge".into(),
        s => format!("GitHub says it's {}", s.to_lowercase()),
    }
}

/// What the row says for `s`, merged by `by` into `base`, and whether a person must act. Not for the states Cue settles
/// itself (merging a clean one, bringing one up to date, a head it didn't push): `pr_auto.rs` says those.
pub(crate) fn words(s: &Stand, by: By, base: &str) -> (String, bool) {
    let merger = if by == By::Github { "GitHub's auto-merge" } else { "Cue" };
    let not_cue = "Cue doesn't merge it with this Desk's setting";
    match (s, by) {
        (Stand::Checks | Stand::Clean, By::Github) => (AUTO_ON.into(), false),
        (Stand::Checks, By::Cue) => (CUE_WAITS.into(), false),
        (Stand::Checks, By::Person) => ("Waiting for its checks on GitHub; then it's ready for you to merge there".into(), false),
        (Stand::Clean, _) => (format!("Its checks passed: ready for you to merge on GitHub. {not_cue}; for Cue to merge green ones itself, set \"How it gets onto main\" in the Desk's settings to {PR_AUTO_NAMED}"), true),
        (Stand::Behind, _) => (format!("Its branch is behind {base}, which GitHub wants up to date: press Update branch on GitHub, then merge it once its checks pass. {not_cue}"), true),
        (Stand::Review { changes: false }, By::Person) => ("It needs an approving review on GitHub before it can merge: approve it there, then merge it".into(), true),
        (Stand::Review { changes: false }, _) => (format!("It needs an approving review on GitHub before it can merge: once it's approved and its checks pass, {merger} merges it"), true),
        (Stand::Review { changes: true }, _) => ("A reviewer asked for changes on GitHub, so it doesn't merge: send the item back with them, or approve it there".into(), true),
        (Stand::Draft, By::Person) => ("It's a draft on GitHub: mark it ready for review there, then merge it".into(), true),
        (Stand::Draft, _) => (format!("It's a draft on GitHub, so it doesn't merge: mark it ready for review there, and {merger} merges it once its checks pass"), true),
        (Stand::OtherHead, _) => ("It has commits on GitHub that Cue didn't push: look at them, then merge it there yourself or send the item back".into(), true),
        (Stand::Unclear(st), _) => (format!("Its checks passed, but GitHub doesn't let it merge yet: {}. Cue looks again each minute", held_by(st, base)), false),
    }
}

/// What a holder is told of who merges its pull request, for a Desk landing `how` ("" for one not by pull request), so
/// it never waits on Cue, nor Cue on it.
pub(crate) fn who_merges(how: &str) -> &'static str {
    match how {
        "pr" => " This Desk lands by pull request: at your DONE, Cue pushes your branch and opens one, and a person merges it on GitHub; Cue doesn't merge it, and you don't either. Once it's open nothing about it waits on you: its row on the Desk says what it waits for.",
        "pr_auto" => " This Desk lands by pull request, merged when its checks pass: at your DONE, Cue pushes your branch and opens one, and it merges by itself (GitHub's auto-merge, or Cue) once GitHub's checks pass. Don't merge it yourself; when a person must act (a review, say), its row says so and the Desk's lead is told.",
        "merge_queue" => " This Desk lands through GitHub's merge queue: at your DONE, Cue pushes your branch, opens a pull request and puts it in the queue, and GitHub merges it. Don't merge it yourself.",
        _ => "",
    }
}

/// The host and "owner/name" of the repository a pull request's link names ("https://host/o/r/pull/7").
fn repo_of_pr(url: &str) -> Option<(String, String)> {
    let rest = url.split_once("://")?.1;
    let parts: Vec<&str> = rest.split('/').collect();
    match parts.as_slice() {
        [host, owner, name, "pull", ..] if !host.is_empty() && !owner.is_empty() && !name.is_empty() => Some((host.to_string(), format!("{owner}/{name}"))),
        _ => None,
    }
}

/// How long item finishing `f` has been in review.
pub(crate) fn open_ms(f: &Finish) -> u64 {
    now_ms().saturating_sub(f.at)
}

/// The branch `f`'s pull request goes into, for its words: its own, else its repository's main line.
pub(crate) fn base_of(f: &Finish) -> String {
    if !f.base.is_empty() {
        return f.base.clone();
    }
    crate::desk::hub::landing::main_line::main_ref(&f.repo).unwrap_or_else(|| "the branch it goes into".into())
}

impl Hub {
    /// `who_merges` for item `it` (its project's folder `repo` here), as its Desk lands it now.
    pub(crate) fn who_merges_for(&self, it: &DeskItem, repo: &str) -> &'static str {
        let how = if it.remote.is_some() {
            self.remote_lands(&it.project, it.in_repo.as_ref(), Some(&it.id)).map_or("", |(_, l)| l.how)
        } else {
            self.item_landing(&it.id, crate::desk::hub::landing::other_repo::lands_project(it), repo, &it.way).how
        };
        who_merges(how)
    }

    /// Item `it`'s pull request (`f`), landing by plain pull request, open with no failed check and no clash (`v`):
    /// its row says where it stands and who acts. Cue never merges it.
    pub(crate) fn pr_person_look(&self, it: &DeskItem, f: &Finish, v: &Value) {
        let s = stand(v, &f.commit, open_ms(f));
        let by = if v["autoMergeRequest"].is_object() { By::Github } else { By::Person };
        let (why, you) = words(&s, by, &base_of(f));
        self.pr_stand_wait(it, f, &s, &why, you);
    }

    /// Item `it` (`f`) waiting in review for `s`, said `why`; `you`: a person must act. Its lead told once when a
    /// person must act, or when nothing Cue can name has held it for ten minutes.
    pub(crate) fn pr_stand_wait(&self, it: &DeskItem, f: &Finish, s: &Stand, why: &str, you: bool) {
        self.pr_wait_you(&it.id, why, you);
        let unclear = matches!(s, Stand::Unclear(_)) && open_ms(f) >= UNMERGED_TELL_MS;
        if !f.told && (you || unclear) {
            self.pr_tell(it, f, why, you);
        }
    }

    /// Item `it`'s lead told why its pull request (`f`) isn't merged (`why`) and who acts: once this round.
    fn pr_tell(&self, it: &DeskItem, f: &Finish, why: &str, you: bool) {
        let project = it.project.clone();
        let lead = self.read(|st| st.desk.lead_sid(&project).filter(|_| crate::desk::hub::stall::stall::lead_live(st, &project)).map(str::to_string));
        let Some(lead) = lead else { return };
        let who = if you {
            "It waits on the owner, on GitHub: Cue won't merge it as it stands, and its session has nothing more to do. It shows as waiting on them; tell them if they ask."
        } else {
            "Cue can't name what holds it and looks again each minute: look at it on GitHub, or ask the owner."
        };
        let mins = open_ms(f) / 60_000;
        let words = format!("#{} ({}): its pull request {} is open and not merged{}: {why}. {who}", it.id, it.title, f.pr, if mins >= 1 { format!(" after {mins} min") } else { String::new() });
        self.finish_fin(&it.id, |x| x.told = true);
        self.desk_done(crate::desk::hub::core::desk::Effects { sends: vec![(lead, words, crate::sessions::Kind::Route)], ..Default::default() });
    }

    /// `f` as Cue judges it now: when Cue asked GitHub to bring commit `f.commit` up to date and the head (`v`) is
    /// GitHub's merge of the base onto it (two parents, the first Cue's, made by GitHub itself), that head is taken as
    /// Cue's own, kept on the item. Anything else is left as it was: a head Cue didn't push is never taken.
    pub(crate) fn head_taken(&self, id: &str, f: &Finish, v: &Value) -> Finish {
        let head = v["headRefOid"].as_str().unwrap_or("");
        if f.updated.is_empty() || f.updated != f.commit || head.is_empty() || same_head(head, &f.commit) {
            return f.clone();
        }
        let Some((host, repo)) = repo_of_pr(&f.pr) else { return f.clone() };
        let said = self.gh(&f.repo, &["api", "--hostname", &host, &format!("repos/{repo}/commits/{head}")]);
        let Some(c) = said.ok().and_then(|o| serde_json::from_str::<Value>(&o).ok()) else { return f.clone() };
        let parents: Vec<&str> = c["parents"].as_array().map(|p| p.iter().filter_map(|x| x["sha"].as_str()).collect()).unwrap_or_default();
        let by_github = c["committer"]["login"].as_str() == Some("web-flow");
        if !(by_github && parents.len() == 2 && same_head(parents[0], &f.commit) && same_head(c["sha"].as_str().unwrap_or(""), head)) {
            return f.clone();
        }
        let head = head.to_string();
        let taken = head.clone();
        self.finish_fin(id, move |x| (x.commit, x.updated) = (taken, String::new()));
        Finish { commit: head, updated: String::new(), ..f.clone() }
    }

    /// Item `it`'s pull request (`f`) behind its base: brought up to date on GitHub now (its checks run again there),
    /// or said why not. Asked once per head: while GitHub works on it, it waits.
    pub(crate) fn pr_bring_up_to_date(&self, it: &DeskItem, f: &Finish) {
        let base = base_of(f);
        if f.updated == f.commit {
            let why = format!("Its branch was behind {base}: Cue asked GitHub to bring it up to date, and it merges once its checks pass again");
            return self.pr_stand_wait(it, f, &Stand::Unclear("BEHIND".into()), &why, false);
        }
        match self.gh(&f.repo, &["pr", "update-branch", &f.pr]) {
            Ok(_) => {
                let c = f.commit.clone();
                self.finish_fin(&it.id, move |x| x.updated = c);
                self.pr_wait(&it.id, &format!("Its branch was behind {base}: Cue brought it up to date on GitHub, and it merges once its checks pass again"));
            }
            Err(e) => {
                let why = because(format!("Its branch is behind {base}, and Cue couldn't bring it up to date on GitHub (it tries again each minute)"), &e);
                self.pr_stand_wait(it, f, &Stand::Behind, &format!("{why}. Press Update branch there"), true);
            }
        }
    }

    /// Item `it`'s pull request (`f`) with a head Cue didn't push: never merged by Cue, GitHub's auto-merge turned off
    /// when it's on (`auto`), and a person told to look.
    pub(crate) fn pr_other_head(&self, it: &DeskItem, f: &Finish, auto: bool) {
        let off = if auto {
            match self.gh(&f.repo, &["pr", "merge", &f.pr, "--disable-auto"]) {
                Ok(_) => ", and turned GitHub's auto-merge off for it".to_string(),
                Err(e) => format!(", but couldn't turn GitHub's auto-merge off ({e}): turn it off there, or it may merge them"),
            }
        } else {
            String::new()
        };
        let why = format!("It has commits on GitHub that Cue didn't push, so Cue won't merge it{off}. Look at them, then merge it there yourself or send the item back");
        self.pr_stand_wait(it, f, &Stand::OtherHead, &why, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn pr(auto: bool, state: &str, checks: Value) -> Value {
        json!({ "headRefOid": "abc123", "mergeable": "MERGEABLE", "mergeStateStatus": state, "autoMergeRequest": if auto { json!({ "enabledAt": "x" }) } else { Value::Null }, "statusCheckRollup": checks })
    }

    fn green() -> Value {
        json!([{ "__typename": "CheckRun", "name": "Tests", "status": "COMPLETED", "conclusion": "SUCCESS" }, { "__typename": "StatusContext", "context": "ci", "state": "SUCCESS" }])
    }

    #[test]
    fn green_and_clean_at_the_pushed_head_can_merge() {
        assert_eq!(stand(&pr(false, "CLEAN", green()), "abc123", 0), Stand::Clean);
        assert_eq!(stand(&pr(false, "CLEAN", green()), "def456", 0), Stand::OtherHead, "another head than Cue pushed");
    }

    #[test]
    fn each_hold_on_a_green_pull_request_is_named() {
        assert_eq!(stand(&pr(false, "BEHIND", green()), "abc123", 0), Stand::Behind);
        let mut v = pr(false, "BLOCKED", green());
        v["reviewDecision"] = json!("REVIEW_REQUIRED");
        assert_eq!(stand(&v, "abc123", 0), Stand::Review { changes: false });
        v["reviewDecision"] = json!("CHANGES_REQUESTED");
        assert_eq!(stand(&v, "abc123", 0), Stand::Review { changes: true });
        v["isDraft"] = json!(true);
        assert_eq!(stand(&v, "abc123", 0), Stand::Draft);
        assert_eq!(stand(&pr(false, "BLOCKED", green()), "abc123", 0), Stand::Unclear("BLOCKED".into()), "a required check not reported, or a rule");
        assert_eq!(stand(&pr(false, "UNSTABLE", green()), "abc123", 0), Stand::Unclear("UNSTABLE".into()));
        assert_eq!(stand(&pr(false, "UNKNOWN", green()), "abc123", 0), Stand::Unclear("UNKNOWN".into()));
    }

    #[test]
    fn a_running_check_or_none_shown_yet_waits() {
        let running = json!([{ "__typename": "CheckRun", "name": "Tests", "status": "IN_PROGRESS", "conclusion": "" }]);
        assert_eq!(stand(&pr(false, "CLEAN", running), "abc123", 10 * 60_000), Stand::Checks);
        let pending = json!([{ "__typename": "StatusContext", "context": "ci", "state": "PENDING" }]);
        assert_eq!(stand(&pr(false, "CLEAN", pending), "abc123", 10 * 60_000), Stand::Checks);
        assert_eq!(stand(&pr(false, "CLEAN", json!([])), "abc123", 30_000), Stand::Checks, "its checks may not show yet");
        assert_eq!(stand(&pr(false, "CLEAN", json!([])), "abc123", NO_CHECKS_MS), Stand::Clean, "a repository with no checks");
    }

    #[test]
    fn who_acts_is_said_for_each_way_of_merging() {
        let (w, you) = words(&Stand::Clean, By::Person, "main");
        assert!(w.contains("ready for you to merge") && you, "{w}");
        assert_eq!(words(&Stand::Checks, By::Github, "main"), (AUTO_ON.to_string(), false));
        assert_eq!(words(&Stand::Checks, By::Cue, "main"), (CUE_WAITS.to_string(), false));
        let (w, you) = words(&Stand::Review { changes: false }, By::Github, "main");
        assert!(w.contains("GitHub's auto-merge merges it") && you, "{w}");
        let (w, you) = words(&Stand::Unclear("BLOCKED".into()), By::Cue, "next");
        assert!(w.contains("rule of next") && !you, "{w}");
        assert!(who_merges("pr").contains("a person merges it") && who_merges("squash").is_empty());
    }

    #[test]
    fn a_pull_requests_link_names_its_repository() {
        assert_eq!(repo_of_pr("https://example.test/o/r/pull/7"), Some(("example.test".into(), "o/r".into())));
        assert_eq!(repo_of_pr("nothing"), None);
    }
}
