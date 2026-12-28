//! All the tests run once, after landing (desk/hub/landing/full_run.rs): on Cue's own project a landing starts one
//! full run at main's head, one at a time; its end is a line for the Desk's lead, a failure traced to an item's commit
//! opens that item again, and what's kept survives a relaunch. The runs here are a fake's: never the real script.

use super::desk_commit::{ends, item, routed_with};
use super::desk_finish::{as_this_cue, Fake};
use super::desk_spec_copies::{another, copy_of, head, lead_of, sent_to};
use crate::desk::hub::landing::full_run::last_passed;
use crate::desk::hub::landing::full_run_kit::{set_fake, Culprit, FullRunAsk, FullRunEnd, FullRunResult, FullRunner, Traced};
use crate::testing::World;
use serde_json::json;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// A runner that runs nothing: what it was asked, and the end the test gives its run.
#[derive(Default)]
pub(super) struct Runner {
    asks: Mutex<Vec<FullRunAsk>>,
    going: Mutex<Vec<String>>,
    ends: Mutex<Vec<(String, FullRunEnd)>>,
    /// Why a run on another machine can't start ("": it can).
    refuse: Mutex<String>,
    stopped: Mutex<Vec<String>>,
    /// How long the Mac has slept since it started, as this runner says (#1652).
    pub(super) slept: Mutex<Option<u64>>,
    /// The disk space free, as this runner says (#1858); None: unknown.
    pub(super) free: Mutex<Option<u64>>,
    /// Each run's end with its commits (at, since): asked for the same again without `again`, the script hands that
    /// end back at once, unrun (scripts/full-run.sh).
    made: Mutex<Vec<(String, String, FullRunEnd)>>,
}

impl FullRunner for Runner {
    fn start(&self, ask: &FullRunAsk) -> Result<(), String> {
        let refuse = crate::locking::lock(&self.refuse, "fake runner refuse").clone();
        if !ask.machine.is_empty() && !refuse.is_empty() {
            return Err(refuse);
        }
        let mut going = crate::locking::lock(&self.going, "fake runner going");
        if going.contains(&ask.repo) {
            return Err("one is going".into());
        }
        going.push(ask.repo.clone());
        drop(going);
        crate::locking::lock(&self.asks, "fake runner asks").push(ask.clone());
        let made = crate::locking::lock(&self.made, "fake runner made").iter().find(|(a, s, _)| !ask.again && *a == ask.at && *s == ask.since).map(|(.., e)| e.clone());
        if let Some(end) = made {
            crate::locking::lock(&self.ends, "fake runner ends").push((ask.repo.clone(), end));
        }
        Ok(())
    }

    fn going(&self, repo: &str) -> bool {
        let going = crate::locking::lock(&self.going, "fake runner going");
        going.iter().any(|r| r == repo)
    }

    fn take(&self, repo: &str) -> Option<FullRunEnd> {
        let mut ends = crate::locking::lock(&self.ends, "fake runner ends");
        let at = ends.iter().position(|(r, _)| r == repo)?;
        let (_, end) = ends.remove(at);
        drop(ends);
        crate::locking::lock(&self.going, "fake runner going").retain(|r| r != repo);
        Some(end)
    }

    fn stop(&self, repo: &str) {
        crate::locking::lock(&self.going, "fake runner going").retain(|r| r != repo);
        crate::locking::lock(&self.stopped, "fake runner stopped").push(repo.to_string());
    }

    fn slept_ms(&self) -> Option<u64> {
        *crate::locking::lock(&self.slept, "fake runner slept")
    }

    fn free_bytes(&self) -> Option<u64> {
        *crate::locking::lock(&self.free, "fake runner free")
    }
}

impl Runner {
    pub(super) fn asks(&self) -> Vec<FullRunAsk> {
        crate::locking::lock(&self.asks, "fake runner asks").clone()
    }

    /// The run going ends with `end`.
    pub(super) fn ends_with(&self, end: FullRunEnd) {
        let repo = crate::locking::lock(&self.going, "fake runner going").first().cloned().expect("no run is going");
        if let Some(ask) = crate::locking::lock(&self.asks, "fake runner asks").last() {
            crate::locking::lock(&self.made, "fake runner made").push((ask.at.clone(), ask.since.clone(), end.clone()));
        }
        crate::locking::lock(&self.ends, "fake runner ends").push((repo, end));
    }

    /// Cue quit: the new one knows of no run (the script it left may still be going: asked for the same commits
    /// again it makes no second run, tests/release/full_run.test.sh).
    fn quit(&self) {
        crate::locking::lock(&self.going, "fake runner going").clear();
        crate::locking::lock(&self.ends, "fake runner ends").clear();
    }
}

pub(super) fn passed() -> FullRunEnd {
    FullRunEnd::Result(FullRunResult { passed: true, ..Default::default() })
}

pub(super) fn failed(culprit: Option<Culprit>, note: Option<&str>) -> FullRunEnd {
    FullRunEnd::Result(FullRunResult { passed: false, failed: vec!["hub::tests::header_stays".into(), "tests/rail.test.js".into()], culprit, culprit_note: note.map(str::to_string), tail: Some("assertion failed: header moved".into()), ..Default::default() })
}

/// Cue's own project with the item "Header jumps" routed, a fake runner and a fake installer:
/// (runner, repo, project, the item's id, its holder).
fn in_cue(w: &World) -> (Arc<Runner>, PathBuf, String, String, String) {
    w.hub().desk_set_installer(Arc::new(Fake::default()));
    let (dir, project, id, h) = routed_with(w, |_, _, dir| as_this_cue(dir), |_, _, _| {});
    // These tests are of Install: After the full test run passes; Right away's are desk_take_back.rs (#1731).
    super::desk_finish::installs_after_passes(&project);
    // Given once the item is routed: till then this World makes no full run (main as it stood isn't run here).
    let runner = Arc::new(Runner::default());
    set_fake(runner.clone());
    (runner, dir, project, id, h)
}

/// The same, main as it stood having passed its first full run (asked for at its head, nothing having passed
/// before): the runner's asks start empty again, and that commit is the last of the tuple.
pub(super) fn in_cue_passed(w: &World) -> (Arc<Runner>, PathBuf, String, String, String, String) {
    let (runner, dir, project, id, h) = in_cue(w);
    looks(w);
    let (asks, start) = (runner.asks(), head(&dir));
    assert_eq!(asks.len(), 1, "{asks:?}");
    assert_eq!((asks[0].at.as_str(), asks[0].since.as_str(), asks[0].machine.as_str()), (start.as_str(), "", ""), "at head, nothing passed before, here");
    runner.ends_with(passed());
    looks(w);
    assert_eq!(last_passed(&asks[0].repo), Some(start.clone()));
    crate::locking::lock(&runner.asks, "fake runner asks").clear();
    (runner, dir, project, id, h, start)
}

/// Item `title` (id `id`, held by `h`) writes `file` in its copy and says DONE: it lands on main.
pub(super) fn lands(w: &World, dir: &std::path::Path, project: &str, title: &str, id: &str, h: &str, file: &str) -> String {
    std::fs::write(copy_of(w, project, title).join(file), "x\n").unwrap();
    ends(w, h, &format!("Fixed.\nDONE: #{id}"));
    assert_eq!(super::desk_spec_copies::subject(dir, "HEAD"), format!("{title} (#{id})"), "it landed: {}", item(w, project, title));
    head(dir)
}

/// A second item, routed and landed: (its id, its holder, main's head with it).
pub(super) fn one_more(w: &World, dir: &std::path::Path, project: &str, title: &str, file: &str) -> (String, String, String) {
    let (id, h) = another(w, project, title);
    let at = lands(w, dir, project, title, &id, &h, file);
    (id, h, at)
}

/// The look the finishing tick takes.
pub(super) fn looks(w: &World) {
    w.hub().full_run_now();
    w.settle();
}

/// Everything the Desk's lead was told of full runs: its feed's rows and what reached it.
pub(super) fn told(w: &World, project: &str) -> String {
    // Rows not sorted yet or that wake the lead, and Cue's quiet notices, which go to Activity instead (#1866).
    let (rows, quiet) = w.hub().read(|st| {
        let rows = st.desk.feed.get(project).map(|f| f.rows.iter().filter(|r| !f.quiet.contains(&r.n)).map(|r| r.words.clone()).collect::<Vec<_>>()).unwrap_or_default();
        let quiet: Vec<String> = st.desk.decisions.iter().filter(|d| d.project == project && d.act == "cue").map(|d| d.text.clone()).collect();
        (rows, quiet)
    });
    let all: Vec<String> = rows.into_iter().chain(quiet).chain(sent_to(w, &lead_of(w, project))).filter(|t| t.contains("Full run")).collect();
    all.join("\n")
}

#[test]
fn a_landing_on_cues_own_project_starts_one_run_at_head_and_the_next_one_since_the_last_that_passed() {
    let w = World::new();
    let (runner, dir, project, id, h, start) = in_cue_passed(&w);
    looks(&w);
    assert!(runner.asks().is_empty(), "nothing landed since");
    let first = lands(&w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    let asks = runner.asks();
    assert_eq!(asks.len(), 1, "{asks:?}");
    assert_eq!((asks[0].at.as_str(), asks[0].since.as_str(), asks[0].machine.as_str()), (first.as_str(), start.as_str(), ""), "at head, since the last that passed, on this machine");
    looks(&w);
    assert_eq!(runner.asks().len(), 1, "one at a time, and never twice on one commit");
    assert_eq!(last_passed(&asks[0].repo), Some(start));
    runner.ends_with(passed());
    looks(&w);
    assert!(told(&w, &project).contains(&format!("Full run passed on main (#{id}).")), "{}", told(&w, &project));
    assert_eq!(last_passed(&asks[0].repo), Some(first.clone()));
    looks(&w);
    assert_eq!(runner.asks().len(), 1, "main hasn't moved");
    let (_, _, second) = one_more(&w, &dir, &project, "Footer", "b.txt");
    let asks = runner.asks();
    assert_eq!(asks.len(), 2, "{asks:?}");
    assert_eq!((asks[1].at.as_str(), asks[1].since.as_str()), (second.as_str(), first.as_str()));
}

/// A landing that changed only documents starts no full run: the last run that passed stands for it, so the install
/// may take it. The next landing with code starts one, since that commit.
#[test]
fn a_landing_of_only_documents_starts_no_run_and_one_with_code_does() {
    let w = World::new();
    let (runner, dir, project, id, h, start) = in_cue_passed(&w);
    let docs = lands(&w, &dir, &project, "Header jumps", &id, &h, "plan.md");
    looks(&w);
    assert!(runner.asks().is_empty(), "no run for documents: {:?}", runner.asks());
    let repo = dir.to_string_lossy().to_string();
    let passed = crate::desk::hub::landing::full_run_kit::load_known(&repo).map(|s| s.passed).unwrap_or_default();
    assert_eq!(passed, docs, "the run that passed at {start} stands for it");
    assert!(!told(&w, &project).contains("Full run failed"), "{}", told(&w, &project));
    // Code: a run, since the documents' commit.
    let (_, _, code) = one_more(&w, &dir, &project, "Footer", "b.txt");
    let asks = runner.asks();
    assert_eq!(asks.len(), 1, "{asks:?}");
    assert_eq!((asks[0].at.as_str(), asks[0].since.as_str()), (code.as_str(), docs.as_str()));
    // It fails on no item. A document put on main now (by you: main is closed to items while its tests fail) gets a
    // run as anything does, main not being known to pass.
    runner.ends_with(failed(None, Some("culprit unknown")));
    looks(&w);
    std::fs::write(dir.join("notes.md"), "notes\n").unwrap();
    super::team::git(&dir, &["add", "-f", "notes.md"]);
    super::team::git(&dir, &["commit", "-qm", "Notes"]);
    looks(&w);
    let asks = runner.asks();
    assert_eq!(asks.len(), 2, "{asks:?}");
    assert_eq!(asks[1].at, head(&dir));
}

#[test]
fn the_tick_starts_a_run_when_main_moved_with_no_landing_and_waits_while_an_item_is_installed() {
    let w = World::new();
    let (runner, dir, project, id, h) = in_cue(&w);
    std::fs::write(dir.join("yours.txt"), "yours\n").unwrap();
    super::team::git(&dir, &["add", "-f", "yours.txt"]);
    super::team::git(&dir, &["commit", "-qm", "Yours"]);
    looks(&w);
    let asks = runner.asks();
    assert_eq!((asks.len(), asks[0].at.as_str(), asks[0].since.as_str()), (1, head(&dir).as_str(), ""), "{asks:?}");
    runner.ends_with(passed());
    looks(&w);
    assert!(told(&w, &project).contains("Full run passed on main."), "no item in it: {}", told(&w, &project));
    // An item of the project at a build: the next run waits for it, but not past half an hour.
    let at = lands(&w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    assert_eq!(runner.asks().len(), 2, "landed, nothing being built: {:?}", runner.asks());
    runner.ends_with(passed());
    looks(&w);
    let (_, _, next) = one_more(&w, &dir, &project, "Footer", "b.txt");
    runner.ends_with(passed());
    w.hub().write(|st| st.desk.item_mut(&id).unwrap().finish.get_or_insert_with(Default::default).step = "building".into());
    looks(&w);
    assert_eq!(runner.asks().len(), 3);
    std::fs::write(dir.join("more.txt"), "more\n").unwrap();
    super::team::git(&dir, &["add", "-f", "more.txt"]);
    super::team::git(&dir, &["commit", "-qm", "More"]);
    looks(&w);
    assert_eq!(runner.asks().len(), 3, "it waits for the build: {:?}", runner.asks());
    w.advance(31 * 60_000);
    w.hub().write(|st| st.desk.item_mut(&id).unwrap().finish.get_or_insert_with(Default::default).step = "building".into());
    looks(&w);
    let asks = runner.asks();
    assert_eq!((asks.len(), asks[3].at.as_str(), asks[3].since.as_str()), (4, head(&dir).as_str(), next.as_str()), "not longer than half an hour: {asks:?}");
    let _ = at;
}

#[test]
fn three_landings_during_a_run_give_one_following_run_that_names_all_three() {
    let w = World::new();
    let (runner, dir, project, id, h, _) = in_cue_passed(&w);
    let first = lands(&w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    let (b, _, _) = one_more(&w, &dir, &project, "Footer", "b.txt");
    let (c, _, _) = one_more(&w, &dir, &project, "Rail", "shared.txt");
    let (d, _, last) = one_more(&w, &dir, &project, "Notch", "by_builder.txt");
    looks(&w);
    assert_eq!(runner.asks().len(), 1, "the first run is still going: {:?}", runner.asks());
    runner.ends_with(passed());
    looks(&w);
    let asks = runner.asks();
    assert_eq!(asks.len(), 2, "{asks:?}");
    assert_eq!((asks[1].at.as_str(), asks[1].since.as_str()), (last.as_str(), first.as_str()));
    runner.ends_with(passed());
    looks(&w);
    assert!(told(&w, &project).contains(&format!("Full run passed on main (#{b}, #{c}, #{d}).")), "{}", told(&w, &project));
    assert_eq!(runner.asks().len(), 2);
}

#[test]
fn another_projects_landing_starts_none() {
    let w = World::new();
    let runner = Arc::new(Runner::default());
    set_fake(runner.clone());
    let (dir, project, id, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    lands(&w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    looks(&w);
    assert!(runner.asks().is_empty(), "{:?}", runner.asks());
    assert_eq!(told(&w, &project), "");
}

#[test]
fn a_failure_traced_to_an_items_commit_opens_that_item_again_and_leaves_the_others_landed() {
    let w = World::new();
    let (runner, dir, project, id, h, _) = in_cue_passed(&w);
    lands(&w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    let (b, bh, at_b) = one_more(&w, &dir, &project, "Footer", "b.txt");
    let (_, _, _) = one_more(&w, &dir, &project, "Rail", "shared.txt");
    runner.ends_with(passed());
    looks(&w);
    assert_eq!(runner.asks().len(), 2);
    let states = |w: &World| ["Header jumps", "Footer", "Rail"].map(|t| item(w, &project, t)["state"].as_str().unwrap().to_string());
    let before = states(&w);
    let n = sent_to(&w, &bh).len();
    runner.ends_with(failed(Some(Culprit { commit: at_b.clone(), subject: format!("Footer (#{b})") }), None));
    looks(&w);
    let after = states(&w);
    assert_eq!(after[1], "working", "back with its holder: {}", item(&w, &project, "Footer"));
    assert_eq!((&after[0], &after[2]), (&before[0], &before[2]), "the others stay as they landed");
    let heard = sent_to(&w, &bh)[n..].join("\n");
    assert!(heard.contains(&format!("Desk item #{b} (Footer) is open again: the full run of main failed after it landed (hub::tests::header_stays, tests/rail.test.js). Fix it, then say DONE: #{b}.")), "{heard}");
    assert!(heard.contains("The end of its output:\nassertion failed: header moved"), "{heard}");
    let line = told(&w, &project);
    assert!(line.contains("Full run failed on main: hub::tests::header_stays, tests/rail.test.js.") && line.contains(&format!("#{b} is open again with its holder")), "{line}");
    assert!(line.contains("The app stays on the last version that passed, for 4 hours at most."), "{line}");
    assert_eq!(last_passed(&runner.asks()[0].repo).as_deref(), Some(runner.asks()[0].at.as_str()), "what passed before still did");
    looks(&w);
    assert_eq!(runner.asks().len(), 2, "not run again on the same commit");
}

#[test]
fn an_item_reopened_by_a_failed_run_gets_a_copy_even_when_its_own_went_to_another_item() {
    // #1957: #1953 landed, its copy went at once to the next item in line, and the failed run sent #1953 back with
    // every copy in use: it was put back in the queue, its message dropped, and waited for good.
    let w = World::new();
    let (runner, dir, project, id, h, _) = in_cue_passed(&w);
    let old = copy_of(&w, &project, "Header jumps");
    let repo = item(&w, &project, "Header jumps")["tree"]["repo"].as_str().unwrap().to_string();
    let at = lands(&w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    // Every copy taken since, its own among them (other items at work, as #1945 took desk-3).
    let at_once = crate::desk::hub::answer::desk_lands(&project, &repo).at_once;
    w.hub().desk_hold_copies(&repo, &(1..=at_once).collect::<Vec<_>>());
    let n = sent_to(&w, &h).len();
    runner.ends_with(failed(Some(Culprit { commit: at, subject: format!("Header jumps (#{id})") }), None));
    looks(&w);
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "working", "at work again, not queued: {it}");
    let copy = copy_of(&w, &project, "Header jumps");
    assert!(copy.is_dir() && copy != old, "a fresh copy of its own, not the one another item holds now: {}", copy.display());
    let held: Vec<String> = w.hub().read(|st| st.desk.items.iter().filter(|i| i.id != id).filter_map(|i| i.tree.as_ref().map(|t| t.path.clone())).collect());
    assert!(!held.contains(&copy.to_string_lossy().to_string()), "no copy held twice: {held:?}");
    let heard = sent_to(&w, &h)[n..].join("\n");
    assert!(heard.contains(&format!("Desk item #{id} (Header jumps) is open again")) && heard.contains(&copy.to_string_lossy().to_string()), "told it's open again and where its copy is: {heard}");
}

/// A failed run whose tests were each traced to their own commit (#1381): `traced` is (commit, subject, what it broke).
pub(super) fn failed_each(traced: &[(&str, &str, &[&str])]) -> FullRunEnd {
    let culprits: Vec<Traced> = traced.iter().map(|(c, s, f)| Traced { commit: c.to_string(), subject: s.to_string(), failed: f.iter().map(|n| n.to_string()).collect() }).collect();
    let failed = culprits.iter().flat_map(|t| t.failed.clone()).collect();
    let culprit = culprits.last().map(Traced::culprit);
    FullRunEnd::Result(FullRunResult { passed: false, failed, culprit, culprits, tail: Some("assertion failed".into()), ..Default::default() })
}

#[test]
fn each_failing_test_reopens_the_item_whose_commit_broke_it_not_only_the_older_one() {
    let w = World::new();
    let (runner, dir, project, id, h, _) = in_cue_passed(&w);
    let at_a = lands(&w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    let (b, bh, at_b) = one_more(&w, &dir, &project, "Footer", "b.txt");
    runner.ends_with(passed());
    looks(&w);
    // As before #1381: the run blamed only the older commit, Header's, for everything; Header went back to work.
    runner.ends_with(failed(Some(Culprit { commit: at_a.clone(), subject: format!("Header jumps (#{id})") }), None));
    looks(&w);
    assert_eq!(item(&w, &project, "Header jumps")["state"], "working", "{}", item(&w, &project, "Header jumps"));
    assert_ne!(item(&w, &project, "Footer")["state"], "working", "{}", item(&w, &project, "Footer"));
    w.hub().write(|st| st.desk.item_mut(&id).unwrap().state = "done".into());
    // The next run traces each test to the first commit where it fails: the header test to Header's, the rail test
    // to Footer's. Footer is opened again for its own test; Header, already sent back for its commit, isn't.
    std::fs::write(dir.join("yours.txt"), "yours\n").unwrap();
    super::team::git(&dir, &["add", "-f", "yours.txt"]);
    super::team::git(&dir, &["commit", "-qm", "Yours"]);
    looks(&w);
    let (n_a, n_b) = (sent_to(&w, &h).len(), sent_to(&w, &bh).len());
    runner.ends_with(failed_each(&[(&at_a, &format!("Header jumps (#{id})"), &["hub::tests::header_stays"]), (&at_b, &format!("Footer (#{b})"), &["tests/rail.test.js"])]));
    looks(&w);
    assert_eq!(item(&w, &project, "Footer")["state"], "working", "Footer broke the rail test: {}", item(&w, &project, "Footer"));
    assert_eq!(item(&w, &project, "Header jumps")["state"], "done", "not twice for one commit");
    let heard = sent_to(&w, &bh)[n_b..].join("\n");
    assert!(heard.contains(&format!("Desk item #{b} (Footer) is open again: the full run of main failed after it landed (tests/rail.test.js).")), "only its own test: {heard}");
    assert!(!sent_to(&w, &h)[n_a..].iter().any(|t| t.contains("open again")), "{:?}", &sent_to(&w, &h)[n_a..]);
    let line = told(&w, &project);
    assert!(line.contains(&format!("Commit {} (Header jumps (#{id})) broke hub::tests::header_stays: #{id} was already sent back for that commit", &at_a[..7])), "{line}");
    assert!(line.contains(&format!("Commit {} (Footer (#{b})) broke tests/rail.test.js: #{b} is open again with its holder", &at_b[..7])), "{line}");
    // Main stays shut to all but what mends it: the newer item first, the older too.
    let repo = runner.asks()[0].repo.clone();
    let shut = crate::desk::hub::landing::main_closed::closed_by(&crate::desk::hub::landing::full_run_kit::load_known(&repo).unwrap(), |_| false).expect("shut");
    assert_eq!(shut.fixers, vec![b.clone(), id.clone()], "{shut:?}");
}

/// The lead's row for a failed run names each failed test with the item it was traced to, or "not traced" and why
/// (#1400), so it needn't read the log to know whose each one is.
#[test]
fn a_failed_runs_row_names_each_failed_test_with_its_item_or_not_traced() {
    let w = World::new();
    let (runner, dir, project, id, h, _) = in_cue_passed(&w);
    let at_a = lands(&w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    std::fs::write(dir.join("tidy.txt"), "tidy\n").unwrap();
    super::team::git(&dir, &["add", "-f", "tidy.txt"]);
    super::team::git(&dir, &["commit", "-qm", "Tidy the build"]);
    let tidy = head(&dir);
    let mut end = failed_each(&[(&at_a, &format!("Header jumps (#{id})"), &["hub::tests::header_stays"]), (&tidy, "Tidy the build", &["tests/rail.test.js"])]);
    if let FullRunEnd::Result(r) = &mut end {
        r.failed.push("tests/ui/specs/board.spec.mjs".into());
        r.flaky.push("tests/ui/specs/board.spec.mjs".into());
    }
    runner.ends_with(end);
    looks(&w);
    let line = told(&w, &project);
    let want = format!(
        "Failed tests, each with the item it was traced to:\n- hub::tests::header_stays: #{id} (Header jumps)\n- tests/rail.test.js: not traced: commit {} broke it, which is no item's\n- tests/ui/specs/board.spec.mjs: not traced (it passed when run once more)",
        &tidy[..7]
    );
    assert!(line.contains(&want), "{line}");
}

#[test]
fn a_failure_with_no_commit_found_reopens_nothing_and_tells_the_lead() {
    let w = World::new();
    let (runner, dir, project, id, h, _) = in_cue_passed(&w);
    lands(&w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    let before = item(&w, &project, "Header jumps")["state"].clone();
    let n = sent_to(&w, &h).len();
    runner.ends_with(failed(None, Some("it fails at the last commit that passed too")));
    looks(&w);
    assert_eq!(item(&w, &project, "Header jumps")["state"], before, "nothing reopened");
    assert!(!sent_to(&w, &h)[n..].iter().any(|t| t.contains("open again")), "{:?}", sent_to(&w, &h));
    let line = told(&w, &project);
    assert!(line.contains("Full run failed on main, on tests no item in this batch caused: hub::tests::header_stays, tests/rail.test.js. Why: it fails at the last commit that passed too. No item was reopened and the app still updates."), "{line}");
    assert!(line.contains("The end of its output:\nassertion failed: header moved"), "{line}");
    assert!(line.contains("Failed tests, each with the item it was traced to:\n- hub::tests::header_stays: not traced\n- tests/rail.test.js: not traced"), "each test named (#1400): {line}");
    // A commit found that names no item: the same. Main is closed to landings now (#1380), so it's one of yours.
    std::fs::write(dir.join("tidy.txt"), "tidy\n").unwrap();
    super::team::git(&dir, &["add", "-f", "tidy.txt"]);
    super::team::git(&dir, &["commit", "-qm", "Tidy the build"]);
    let at = head(&dir);
    looks(&w);
    let n = sent_to(&w, &h).len();
    runner.ends_with(failed(Some(Culprit { commit: at, subject: "Tidy the build".into() }), None));
    looks(&w);
    assert!(!sent_to(&w, &h)[n..].iter().any(|t| t.contains("open again")));
    assert!(told(&w, &project).contains("(Tidy the build) broke it, which is no item's landed commit on this Desk. No item was reopened and the app still updates."), "{}", told(&w, &project));
}

#[test]
fn an_items_commit_that_changed_only_documents_is_never_reopened() {
    let w = World::new();
    let (runner, dir, project, id, h, _) = in_cue_passed(&w);
    let at = lands(&w, &dir, &project, "Header jumps", &id, &h, "plan.md");
    let before = item(&w, &project, "Header jumps")["state"].clone();
    let n = sent_to(&w, &h).len();
    // Documents alone start no run (#1395): the run is the one a code landing after it starts, the document in its batch.
    assert!(runner.asks().is_empty(), "{:?}", runner.asks());
    one_more(&w, &dir, &project, "Sidebar", "a.txt");
    // A search that ended on it (a test that fails only sometimes, or a script on another machine that doesn't know).
    runner.ends_with(failed(Some(Culprit { commit: at.clone(), subject: format!("Header jumps (#{id})") }), None));
    looks(&w);
    assert_eq!(item(&w, &project, "Header jumps")["state"], before, "stays landed: {}", item(&w, &project, "Header jumps"));
    assert!(!sent_to(&w, &h)[n..].iter().any(|t| t.contains("full run")), "{:?}", sent_to(&w, &h));
    let line = told(&w, &project);
    assert!(line.contains(&format!("Why: the search ended on commit {} (Header jumps (#{id})), which changed only documents, so what failed fails only sometimes. No item was reopened and the app still updates.", &at[..7])), "{line}");
    // One that changed anything else is blamed as before.
    let (b, bh, at_b) = one_more(&w, &dir, &project, "Footer", "b.txt");
    runner.ends_with(failed(Some(Culprit { commit: at_b, subject: format!("Footer (#{b})") }), None));
    looks(&w);
    assert_eq!(item(&w, &project, "Footer")["state"], "working", "{}", item(&w, &project, "Footer"));
    assert!(sent_to(&w, &bh).iter().any(|t| t.contains("is open again")), "{:?}", sent_to(&w, &bh));
}

#[test]
fn a_commit_that_names_an_item_whose_landed_commit_it_isnt_blames_no_item() {
    let w = World::new();
    let (runner, dir, project, id, h, _) = in_cue_passed(&w);
    let at_header = lands(&w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    let (b, bh, _) = one_more(&w, &dir, &project, "Footer", "b.txt");
    runner.ends_with(passed());
    looks(&w);
    let before = item(&w, &project, "Footer")["state"].clone();
    let n = sent_to(&w, &bh).len();
    // Header's commit, under a subject that names Footer (a commit of yours that copied the "(#id)").
    runner.ends_with(failed(Some(Culprit { commit: at_header, subject: format!("Footer again (#{b})") }), None));
    looks(&w);
    assert_eq!(item(&w, &project, "Footer")["state"], before, "not its commit: {}", item(&w, &project, "Footer"));
    assert!(!sent_to(&w, &bh)[n..].iter().any(|t| t.contains("full run")), "{:?}", sent_to(&w, &bh));
    assert!(told(&w, &project).contains("which is no item's landed commit on this Desk. No item was reopened and the app still updates."), "{}", told(&w, &project));
}

#[test]
fn an_item_is_reopened_once_per_commit_and_never_while_it_is_at_work() {
    let w = World::new();
    let (runner, dir, project, id, h, _) = in_cue_passed(&w);
    lands(&w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    let (b, bh, at_b) = one_more(&w, &dir, &project, "Footer", "b.txt");
    let (c, ch, at_c) = one_more(&w, &dir, &project, "Rail", "shared.txt");
    runner.ends_with(passed());
    looks(&w);
    // Rail is at work again (sent back from a check) when the run names its commit: told, not reopened.
    w.hub().desk_open_again(&c, "you sent it back", "Fix it", "");
    w.settle();
    let (n, decisions) = (sent_to(&w, &ch).len(), w.hub().read(|st| st.desk.decisions.len()));
    runner.ends_with(failed(Some(Culprit { commit: at_c.clone(), subject: format!("Rail (#{c})") }), None));
    looks(&w);
    let heard = sent_to(&w, &ch)[n..].join("\n");
    assert!(heard.contains(&format!("Desk item #{c} (Rail): the full run of main failed on its commit")) && heard.contains("It is open with you already"), "{heard}");
    assert!(!heard.contains("is open again"), "{heard}");
    assert_eq!(w.hub().read(|st| st.desk.decisions.len()), decisions, "nothing done to the item");
    assert_eq!(item(&w, &project, "Rail")["state"], "working");
    assert!(told(&w, &project).contains(&format!("#{c} is at work already, so it wasn't reopened; its holder was told")), "{}", told(&w, &project));
    // Footer's commit is named: reopened. Named again by the next run, with Footer checked off since: not again.
    std::fs::write(dir.join("yours.txt"), "yours\n").unwrap();
    super::team::git(&dir, &["add", "-f", "yours.txt"]);
    super::team::git(&dir, &["commit", "-qm", "Yours"]);
    looks(&w);
    runner.ends_with(failed(Some(Culprit { commit: at_b.clone(), subject: format!("Footer (#{b})") }), None));
    looks(&w);
    assert_eq!(item(&w, &project, "Footer")["state"], "working", "{}", item(&w, &project, "Footer"));
    w.hub().write(|st| st.desk.item_mut(&b).unwrap().state = "done".into());
    std::fs::write(dir.join("yours.txt"), "more\n").unwrap();
    super::team::git(&dir, &["commit", "-qam", "Yours again"]);
    looks(&w);
    let n = sent_to(&w, &bh).len();
    runner.ends_with(failed(Some(Culprit { commit: at_b, subject: format!("Footer (#{b})") }), None));
    looks(&w);
    assert_eq!(item(&w, &project, "Footer")["state"], "done", "never twice for one commit");
    assert!(!sent_to(&w, &bh)[n..].iter().any(|t| t.contains("open again")), "{:?}", &sent_to(&w, &bh)[n..]);
    // The same failure as the last the lead heard of is said once (#820): its line isn't told again either.
    assert!(!told(&w, &project).contains(&format!("#{b} was already sent back for that commit")), "{}", told(&w, &project));
}

#[test]
fn the_tick_looks_once_a_minute_while_nothing_runs_and_a_landing_looks_at_once() {
    let w = World::new();
    let (runner, dir, project, id, h, _) = in_cue_passed(&w);
    std::fs::write(dir.join("yours.txt"), "yours\n").unwrap();
    super::team::git(&dir, &["add", "-f", "yours.txt"]);
    super::team::git(&dir, &["commit", "-qm", "Yours"]);
    w.hub().full_run_tick();
    w.settle();
    assert!(runner.asks().is_empty(), "looked at under a minute ago, nothing running: {:?}", runner.asks());
    w.advance(61_000);
    w.hub().full_run_tick();
    w.settle();
    assert_eq!(runner.asks().len(), 1, "the minute is up");
    runner.ends_with(passed());
    w.hub().full_run_tick();
    w.settle();
    assert!(told(&w, &project).contains("Full run passed on main."), "a run going is looked at on every tick: {}", told(&w, &project));
    // A landing doesn't wait for the minute.
    lands(&w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    assert_eq!(runner.asks().len(), 2, "{:?}", runner.asks());
}

/// The project's full run picked to go on machine "box", its clone there in ~/code/cue.
fn on_box(w: &World, project: &str) {
    let m = crate::machines::add("box", "").unwrap();
    crate::desk::machine_pref::save(project, &m.name, Some("~/code/cue")).unwrap();
    // Its folder there stays known; new sessions go on starting on this machine.
    crate::desk::machine_pref::save(project, "", None).unwrap();
    assert_eq!(crate::desk::machine_pref::of(project).folder(&m.name), Some("~/code/cue"));
    w.hub().set_setting("project.lands", json!({ project: { "full_run_on": m.name } })).unwrap();
}

#[test]
fn a_machine_that_cant_be_reached_falls_back_to_this_one_and_the_line_says_so() {
    let w = World::new();
    let (runner, dir, project, id, h, _) = in_cue_passed(&w);
    on_box(&w, &project);
    *crate::locking::lock(&runner.refuse, "fake runner refuse") = "no route to host".into();
    let at = lands(&w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    let asks = runner.asks();
    assert_eq!(asks.len(), 1, "{asks:?}");
    assert_eq!((asks[0].machine.as_str(), asks[0].at.as_str()), ("", at.as_str()), "here instead");
    runner.ends_with(passed());
    looks(&w);
    assert!(told(&w, &project).contains(&format!("Full run passed on main (#{id}). It ran on this machine instead: box couldn't start it (no route to host).")), "{}", told(&w, &project));
}

#[test]
fn a_run_on_a_machine_goes_to_its_clone_and_one_that_never_answers_is_made_here() {
    let w = World::new();
    let (runner, dir, project, id, h, _) = in_cue_passed(&w);
    on_box(&w, &project);
    let installer = Arc::new(Fake::default());
    w.hub().desk_set_installer(installer.clone());
    let at = lands(&w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    let asks = runner.asks();
    assert_eq!(asks.len(), 1, "{asks:?}");
    assert_eq!((asks[0].machine.as_str(), asks[0].host.as_str(), asks[0].folder.as_str(), asks[0].at.as_str()), ("box", "box", "~/code/cue", at.as_str()));
    w.advance(60 * 60_000);
    looks(&w);
    assert_eq!(runner.asks().len(), 1, "still within its time");
    // Its install, begun meanwhile, is through: nothing of the project is being built when the run comes here.
    installer.goes("installed", "");
    installer.runs(&at);
    super::desk_commit::tick(&w);
    assert_eq!(item(&w, &project, "Header jumps")["state"], "to_check", "{}", item(&w, &project, "Header jumps"));
    w.advance(31 * 60_000);
    looks(&w);
    let asks = runner.asks();
    assert_eq!(asks.len(), 2, "{asks:?} {}", item(&w, &project, "Header jumps")["finish"]);
    assert_eq!((asks[1].machine.as_str(), asks[1].at.as_str()), ("", at.as_str()));
    assert_eq!(crate::locking::lock(&runner.stopped, "fake runner stopped").len(), 1, "the machine's run was given up on");
    runner.ends_with(passed());
    looks(&w);
    assert!(told(&w, &project).contains("It ran on this machine instead: box gave no answer."), "{}", told(&w, &project));
    // The next one tries the machine again; it answers that it couldn't make it: made here.
    let (_, _, next) = one_more(&w, &dir, &project, "Footer", "b.txt");
    assert_eq!(runner.asks().last().map(|a| (a.machine.clone(), a.at.clone())), Some(("box".to_string(), next.clone())));
    runner.ends_with(FullRunEnd::NotMade("the project's folder isn't there".into()));
    looks(&w);
    assert_eq!(runner.asks().last().map(|a| (a.machine.clone(), a.at.clone())), Some((String::new(), next)));
}

#[test]
fn a_relaunch_keeps_what_passed_starts_no_second_run_and_makes_a_run_cut_short_again() {
    let mut w = World::new();
    let (runner, dir, project, id, h, _) = in_cue_passed(&w);
    let first = lands(&w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    runner.ends_with(passed());
    looks(&w);
    let repo = runner.asks()[0].repo.clone();
    w.relaunch();
    w.hub().desk_set_installer(Arc::new(Fake::default()));
    looks(&w);
    assert_eq!(last_passed(&repo), Some(first.clone()), "the mark is kept");
    assert_eq!(runner.asks().len(), 1, "nothing to run: main hasn't moved");
    let (_, _, second) = one_more(&w, &dir, &project, "Footer", "b.txt");
    assert_eq!(runner.asks().len(), 2);
    // Relaunched with its run still known to be going: no second one.
    w.relaunch();
    w.hub().desk_set_installer(Arc::new(Fake::default()));
    looks(&w);
    assert_eq!(runner.asks().len(), 2, "{:?}", runner.asks());
    // Cue quit under the run with main where it was: the same run is asked for again, so the script answers with the
    // run left going instead of making a second one.
    runner.quit();
    w.relaunch();
    w.hub().desk_set_installer(Arc::new(Fake::default()));
    looks(&w);
    let asks = runner.asks();
    assert_eq!(asks.len(), 3, "{asks:?}");
    assert_eq!((asks[2].at.as_str(), asks[2].since.as_str()), (second.as_str(), first.as_str()));
    // Main moves on while it runs, and Cue quits under it again (#1648): a run of main's head takes its place, from
    // the last commit that passed, so it covers the cut-short run's commits too; never one queued behind the old run.
    let (_, _, third) = one_more(&w, &dir, &project, "Rail", "shared.txt");
    assert_eq!(runner.asks().len(), 3, "a run is going: none beside it");
    runner.quit();
    w.relaunch();
    w.hub().desk_set_installer(Arc::new(Fake::default()));
    looks(&w);
    let asks = runner.asks();
    assert_eq!(asks.len(), 4, "{asks:?}");
    assert_eq!((asks[3].at.as_str(), asks[3].since.as_str()), (third.as_str(), first.as_str()));
    assert_eq!(last_passed(&repo), Some(first));
    looks(&w);
    assert_eq!(runner.asks().len(), 4, "it is the run going now: no other beside it");
    runner.ends_with(passed());
    looks(&w);
    assert_eq!(last_passed(&repo), Some(third.clone()), "the head's run stands for every commit since the last that passed");
    assert_eq!(runner.asks().len(), 4, "nothing left to run: {:?}", runner.asks());
}

/// What any session reads of the full run (#1014): one file in Cue's folder, rewritten as each run ends, with the last
/// commit that passed and when, the latest run's result (what failed, the commit that broke it, what's flaky) and a
/// run going now.
#[test]
fn the_full_runs_result_is_one_file_any_session_can_read() {
    use crate::desk::hub::landing::full_run_kit::result_file;
    let read = || serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(result_file()).unwrap()).unwrap();
    let w = World::new();
    let (runner, dir, project, id, h, start) = in_cue_passed(&w);
    let v = read();
    assert_eq!(v["last_passed"]["commit"], json!(start));
    assert!(v["last_passed"]["when"].as_str().is_some_and(|t| t.ends_with('Z')), "{v}");
    assert_eq!((v["latest"]["commit"].clone(), v["latest"]["passed"].clone()), (json!(start), json!(true)), "{v}");
    let at = lands(&w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    let v = read();
    assert_eq!(v["running"]["commit"], json!(at), "the run going is there: {v}");
    assert_eq!(v["running"]["since"], json!(start), "{v}");
    let culprit = Culprit { commit: at.clone(), subject: format!("Header jumps (#{id})") };
    runner.ends_with(FullRunEnd::Result(FullRunResult {
        at: at.clone(),
        passed: false,
        failed: vec!["hub::tests::header_stays".into(), "tests/rail.test.js".into()],
        flaky: vec!["tests/rail.test.js".into()],
        culprit: Some(culprit),
        tail: Some("assertion failed: header moved".into()),
        started: 1_795_000_000_000,
        ended: 1_795_000_600_000,
        ..Default::default()
    }));
    looks(&w);
    let v = read();
    let l = &v["latest"];
    assert_eq!((l["commit"].clone(), l["passed"].clone()), (json!(at), json!(false)), "{v}");
    assert_eq!(l["failed"], json!(["hub::tests::header_stays", "tests/rail.test.js"]));
    assert_eq!(l["flaky"], json!(["tests/rail.test.js"]));
    assert_eq!(l["culprit"], json!({ "commit": at, "subject": format!("Header jumps (#{id})") }));
    assert_eq!((l["started"].clone(), l["ended"].clone()), (json!("2026-11-18T11:06:40Z"), json!("2026-11-18T11:16:40Z")));
    assert_eq!(l["tail"], json!("assertion failed: header moved"));
    assert_eq!(v["last_passed"]["commit"], json!(start), "what passed before still did");
    assert!(v["running"].is_null(), "{v}");
    assert_eq!(v["repo"], json!(runner.asks()[0].repo));
}
