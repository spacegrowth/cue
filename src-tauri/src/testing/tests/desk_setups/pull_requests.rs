//! Desks on a remote: finished work by a pull request a person merges, one that merges when its checks pass, or
//! GitHub's merge queue, onto main or another branch; and Cue landing onto another branch. Each a whole day, then what a
//! day can't show. The stand-in GitHub is `github.rs`. What Cue asks `gh` for and how it reads each answer is
//! `desk_pr*.rs`'s; here it's what you'd see on a Desk with other work on it.

use super::super::team::git;
use super::day::whole_day;
use super::github::{checks, close, drops, merge, merges, minutes, number, opened, says, subject, teammate};
use super::rig::{Day, Road, Setup, CHECK, DEPLOY};
use serde_json::{json, Value};

/// A Desk by pull request, set with `lands`.
fn team(name: &'static str, lands: Value) -> Setup {
    Setup { remote: true, road: Road::GitHub, lands, ..Setup::alone(name) }
}

fn by_person() -> Setup {
    team("A team by pull request", json!({ "how": "pr" }))
}

fn when_green() -> Setup {
    team("Merged when checks pass", json!({ "how": "pr_auto" }))
}

fn by_queue() -> Setup {
    team("GitHub's merge queue", json!({ "how": "merge_queue" }))
}

// ---------- whole days

#[test]
fn a_team_by_pull_request_a_person_merges() {
    whole_day(by_person());
}

#[test]
fn merged_when_checks_pass_with_a_check_and_a_deploy_here() {
    whole_day(team("Merged when checks pass, a check and a deploy", json!({ "how": "pr_auto", "check": "command", "check_steps": [CHECK], "after": "command", "after_steps": [DEPLOY] })));
}

#[test]
fn through_githubs_merge_queue() {
    whole_day(by_queue());
}

#[test]
fn onto_a_branch_by_pull_request() {
    whole_day(Setup { onto: "next", ..team("Onto a branch by pull request", json!({ "how": "pr", "onto": "next" })) });
}

/// The repository doesn't let a pull request merge by itself (GitHub's own default): Cue merges it.
#[test]
fn onto_a_branch_merged_when_checks_pass() {
    whole_day(Setup { onto: "next", ..team("Onto a branch, merged when checks pass", json!({ "how": "pr_auto", "onto": "next" })) });
}

#[test]
fn cue_lands_onto_a_branch_with_no_remote() {
    whole_day(Setup { onto: "next", lands: json!({ "onto": "next" }), ..Setup::alone("Onto a branch, no remote") });
}

#[test]
fn cue_lands_onto_a_branch_and_pushes_right_after() {
    whole_day(Setup { onto: "next", remote: true, lands: json!({ "onto": "next", "push": "after" }), ..Setup::alone("Onto a branch, pushed right after") });
}

#[test]
fn cue_lands_on_main_and_pushes_right_after() {
    whole_day(Setup { remote: true, lands: json!({ "push": "after" }), ..Setup::alone("On main, pushed right after") });
}

// ---------- what a day can't show

/// An item of `d` filed as `title`, its work `text` in `file` said DONE.
fn sent(d: &Day, title: &str, file: &str, text: &str) -> String {
    let id = d.files(title, None);
    d.writes(&id, file, text);
    d.done(&id);
    id
}

/// `id`, merged there as commit `subject`, is to check with its work on the line.
#[track_caller]
fn is_in(d: &Day, id: &str, subject: &str) {
    d.is(id, "to_check", "merged on GitHub");
    d.landed_as(id, subject);
    d.look("merged on GitHub");
}

/// How many times `id`'s session was sent something that says `words`.
fn told(d: &Day, id: &str, words: &str) -> usize {
    d.sent(&d.holder(id)).iter().filter(|t| t.contains(words)).count()
}

/// Closed there without merging: it waits on you saying so; sent back, its next DONE opens a new one, which merges.
#[test]
fn closed_without_merging_it_waits_on_you_and_sent_back_it_goes_out_again() {
    let d = Day::start(by_person());
    let id = sent(&d, "Header jumps", "page.txt", "top, fixed\n");
    close(&d, &id);
    minutes(&d, 1);
    let it = d.it(&id);
    assert!(it["finish"]["question"].as_str().is_some_and(|q| q.contains("closed")), "says it was closed: {it}");
    d.look("closed on GitHub");
    d.act(&id, "send_back", "Keep the old header on small screens");
    d.is(&id, "working", "sent back");
    d.look("sent back");
    d.writes(&id, "page.txt", "top, fixed but for small screens\n");
    d.done(&id);
    let s = merges(&d, &id);
    is_in(&d, &id, &s);
    assert_eq!(opened(&d), 2, "a new pull request");
}

/// A check fails there: its session is told once; the fix goes to the same pull request, whose checks run again.
#[test]
fn a_check_failed_on_github_goes_back_and_its_fix_goes_in_the_same_one() {
    let d = Day::start(by_person());
    let id = sent(&d, "Header jumps", "page.txt", "top, half fixed\n");
    checks(&d, &id, "failed");
    minutes(&d, 1);
    d.is(&id, "working", "its check failed on GitHub");
    assert_eq!(told(&d, &id, "\"CI\" failed on GitHub"), 1, "its session is told: {:?}", d.sent(&d.holder(&id)));
    d.look("a check failed on GitHub");
    d.writes(&id, "page.txt", "top, fixed\n");
    d.done(&id);
    let s = merges(&d, &id);
    is_in(&d, &id, &s);
    assert_eq!(opened(&d), 1, "the same pull request");
}

/// The same on a Desk that merges when checks pass: it stays open saying which check failed, and run again there and
/// passed, it merges.
#[test]
fn a_check_failed_where_green_ones_merge_says_so_and_merges_once_it_passes() {
    let d = Day::start(when_green());
    let id = sent(&d, "Header jumps", "page.txt", "top, fixed\n");
    let n = number(&d, &id);
    checks(&d, &id, "failed");
    minutes(&d, 2);
    says(&d, &id, "\"CI\" failed on GitHub");
    d.look("a check failed on GitHub");
    checks(&d, &id, "passed");
    minutes(&d, 1);
    is_in(&d, &id, &subject(&d, &id, &n));
}

/// Two open at once on the same line of a file; the first merges, the second clashes with it: its session is told once,
/// takes the first in, and its pull request merges with both.
fn clash_there(s: Setup) {
    let d = Day::start(s);
    let one = d.files("Header jumps", None);
    let two = d.files("Footer is cut off", None);
    d.writes(&one, "page.txt", "top, fixed\nmiddle\nend\n");
    d.writes(&two, "page.txt", "top, higher\nmiddle\nend\n");
    d.done(&one);
    d.done(&two);
    d.look("two pull requests open");
    let n = number(&d, &two);
    let s = merges(&d, &one);
    is_in(&d, &one, &s);
    minutes(&d, 1);
    d.is(&two, "working", "it clashes with the first");
    assert_eq!(told(&d, &two, "clashes with main on GitHub"), 1, "its session is told once: {:?}", d.sent(&d.holder(&two)));
    d.look("the second clashed on GitHub");
    let at = d.place(&two);
    git(&at, &["fetch", "-q", "origin"]);
    git(&at, &["reset", "-q", "--hard", "origin/main"]);
    d.writes(&two, "page.txt", "top, fixed and higher\nmiddle\nend\n");
    d.done(&two);
    assert_eq!(number(&d, &two), n, "the same pull request");
    let s = merges(&d, &two);
    is_in(&d, &two, &s);
}

#[test]
fn a_clash_with_another_merged_one_where_a_person_merges() {
    clash_there(by_person());
}

#[test]
fn a_clash_with_another_merged_one_where_green_ones_merge() {
    clash_there(when_green());
}

#[test]
fn a_clash_with_another_merged_one_in_the_merge_queue() {
    clash_there(by_queue());
}

/// Taken out of the queue with another behind it: that one moves up and merges, the first goes back to its session once,
/// and its fix joins again.
#[test]
fn dropped_from_the_queue_the_next_one_moves_up_and_its_fix_joins_again() {
    let d = Day::start(by_queue());
    let one = sent(&d, "Header jumps", "header.txt", "half fixed\n");
    let two = sent(&d, "Footer is cut off", "footer.txt", "higher\n");
    let n = number(&d, &two);
    checks(&d, &one, "passed");
    checks(&d, &two, "passed");
    minutes(&d, 1);
    says(&d, &one, "next to merge");
    says(&d, &two, "2nd in line");
    d.look("two in the queue");
    drops(&d, &one);
    minutes(&d, 1);
    d.is(&one, "working", "taken out of the queue");
    says(&d, &two, "next to merge");
    assert_eq!(told(&d, &one, "merge queue took its pull request out"), 1, "its session is told once: {:?}", d.sent(&d.holder(&one)));
    d.look("one taken out of the queue");
    merge(&d, &two);
    minutes(&d, 1);
    is_in(&d, &two, &subject(&d, &two, &n));
    d.writes(&one, "header.txt", "fixed\n");
    d.done(&one);
    let s = merges(&d, &one);
    is_in(&d, &one, &s);
    assert_eq!(opened(&d), 2, "the same pull requests");
}

/// Someone else's commits on origin's main, before its DONE and while it's open: its pull request carries only its own
/// work, and merged, main here has theirs and its.
#[test]
fn someone_elses_commits_in_between_come_along_and_nothing_of_theirs_is_undone() {
    let d = Day::start(by_person());
    let id = d.files("Header jumps", None);
    d.writes(&id, "page.txt", "top, fixed\n");
    teammate(&d, "main", "theirs.txt", "one\n", "Their first");
    d.done(&id);
    let origin = d.origin.clone().unwrap();
    let carries = git(&origin, &["diff", "--name-only", &format!("main...desk/{id}")]);
    assert_eq!(carries.trim(), "page.txt", "only its own work");
    teammate(&d, "main", "theirs.txt", "one\ntwo\n", "Their second");
    let n = number(&d, &id);
    checks(&d, &id, "passed");
    merge(&d, &id);
    minutes(&d, 1);
    d.landed.borrow_mut().extend(["Their first".into(), "Their second".into()]);
    is_in(&d, &id, &subject(&d, &id, &n));
    assert_eq!(std::fs::read_to_string(d.dir.join("theirs.txt")).unwrap(), "one\ntwo\n");
}

/// The same where Cue lands and pushes right after: its work goes on top of theirs, here and there.
fn on_top_of_theirs(s: Setup) {
    let d = Day::start(s);
    teammate(&d, d.line(), "theirs.txt", "one\n", "Their first");
    let id = sent(&d, "Header jumps", "page.txt", "top, fixed\n");
    d.is(&id, "to_check", "landed");
    d.landed.borrow_mut().push("Their first".into());
    d.landed_as(&id, &format!("Header jumps (#{id})"));
    d.look("pushed on top of theirs");
}

#[test]
fn pushed_after_landing_it_goes_on_top_of_someone_elses_commit() {
    on_top_of_theirs(Setup { remote: true, lands: json!({ "push": "after" }), ..Setup::alone("Pushed after landing, origin moved") });
}

#[test]
fn pushed_onto_a_branch_it_goes_on_top_of_someone_elses_commit() {
    on_top_of_theirs(Setup { onto: "next", remote: true, lands: json!({ "onto": "next", "push": "after" }), ..Setup::alone("Pushed onto a branch, origin moved") });
}

/// Theirs changed the same line: the push is refused and its row says so; theirs isn't written over, ours stays here.
#[test]
fn a_push_that_clashes_with_someone_elses_commit_says_so_and_writes_over_nothing() {
    let d = Day::start(Setup { remote: true, lands: json!({ "push": "after" }), ..Setup::alone("Pushed after landing, a clash there") });
    teammate(&d, "main", "page.txt", "top, theirs\nmiddle\nend\n", "Their first");
    let id = sent(&d, "Header jumps", "page.txt", "top, fixed\nmiddle\nend\n");
    d.is(&id, "to_check", "landed here");
    let there = git(d.origin.as_ref().unwrap(), &["log", "-1", "--format=%s", "main"]);
    assert_eq!(there.trim(), "Their first", "theirs is still there");
    let it = d.it(&id);
    let said = it["finish"]["pushed"].as_str().unwrap_or("");
    assert!(said.starts_with("Not pushed"), "its row says it wasn't pushed: {it}");
    assert!(git(&d.dir, &["log", "-1", "--format=%s"]).starts_with("Header jumps"), "its work is on main here");
}

/// The remote refuses the branch: no pull request, its row says why; let in, Run again opens it.
#[test]
fn a_push_refused_opens_no_pull_request_and_run_again_does() {
    let d = Day::start(by_person());
    let origin = d.origin.clone().unwrap();
    // GitHub's rules on branches, as a repository of git's own can hold them.
    git(&origin, &["config", "receive.maxInputSize", "1"]);
    let id = sent(&d, "Header jumps", "page.txt", "top, fixed\n");
    let it = d.it(&id);
    assert!(it["finish"]["question"].as_str().is_some_and(|q| q.contains("couldn't be pushed")), "says the push failed: {it}");
    assert_eq!(opened(&d), 0);
    d.look("the push was refused");
    git(&origin, &["config", "receive.maxInputSize", "0"]);
    d.act(&id, "rerun", "");
    d.ticks(3);
    let s = merges(&d, &id);
    is_in(&d, &id, &s);
}

/// Cue quits while two are in review and one merges meanwhile: opened again, it takes that one in, and the other is
/// still in review, neither sent twice.
fn restart_in_review(s: Setup) {
    let mut d = Day::start(s);
    let one = sent(&d, "Header jumps", "header.txt", "fixed\n");
    let two = sent(&d, "Footer is cut off", "footer.txt", "higher\n");
    let n = number(&d, &one);
    checks(&d, &one, "passed");
    if d.s.lands["how"] != "pr_auto" {
        merge(&d, &one);
    }
    d.restart();
    minutes(&d, 1);
    is_in(&d, &one, &subject(&d, &one, &n));
    let s = merges(&d, &two);
    is_in(&d, &two, &s);
    assert_eq!(opened(&d), 2, "no second pull request for either");
}

#[test]
fn cue_restarted_while_in_review_where_a_person_merges() {
    restart_in_review(by_person());
}

#[test]
fn cue_restarted_while_in_review_where_green_ones_merge() {
    restart_in_review(when_green());
}

#[test]
fn cue_restarted_while_in_the_merge_queue() {
    restart_in_review(by_queue());
}

/// "No more pull requests", said while one is in review: that one still goes in by its own, never twice, and the next
/// item lands without one.
#[test]
fn no_more_pull_requests_asked_by_chat_while_one_is_in_review() {
    let d = Day::start(by_person());
    let id = sent(&d, "Header jumps", "header.txt", "fixed\n");
    let n = number(&d, &id);
    d.you_tell_lead("No more pull requests, land it straight on main", "LANDS: how -> squash | why: you asked");
    assert_eq!(d.desk()["lands"]["set"]["how"], "squash", "{:?}", d.sent(&d.lead()).last());
    minutes(&d, 1);
    assert_eq!(number(&d, &id), n, "still in review");
    d.look("the way in changed by chat");
    checks(&d, &id, "passed");
    merge(&d, &id);
    minutes(&d, 1);
    is_in(&d, &id, &subject(&d, &id, &n));
    let next = sent(&d, "Footer is cut off", "footer.txt", "higher\n");
    d.is(&next, "to_check", "landed with no pull request");
    d.landed_as(&next, &format!("Footer is cut off (#{next})"));
    assert_eq!(opened(&d), 1, "none for the next one");
}

/// "Merge the green ones yourself", said in the lead's chat while one is in review: that one merges by itself too.
#[test]
fn merging_green_ones_asked_by_chat_while_one_is_in_review() {
    let d = Day::start(by_person());
    let id = sent(&d, "Header jumps", "page.txt", "top, fixed\n");
    let n = number(&d, &id);
    d.you_tell_lead("Merge the green ones yourself", "LANDS: how -> pr_auto | why: you asked");
    assert_eq!(d.desk()["lands"]["set"]["how"], "pr_auto", "{:?}", d.sent(&d.lead()).last());
    d.look("the way in changed by chat");
    checks(&d, &id, "passed");
    minutes(&d, 2);
    is_in(&d, &id, &subject(&d, &id, &n));
}
