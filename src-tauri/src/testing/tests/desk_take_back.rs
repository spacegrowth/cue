//! Install: Right away, the default (#1731): a landed item is installed without waiting for the full run; a run that
//! then fails on an item's commit takes that change back off main (desk/hub/landing/take_back.rs), opens the item again
//! with words on putting its change back, leaves main open and puts the app back on the last commit that passed; one
//! that can't be taken back cleanly closes main as before. A stopped finishing step is tried once more by itself
//! (desk/hub/landing/retry.rs) before the lead hears of it. Installs and runs here are fakes'.

use super::desk_commit::{ends, item, tick};
use super::desk_finish::{done_in_cue, installs_right_away, step, Fake};
use super::desk_full_run::{failed, in_cue_passed, lands, looks, one_more, Runner};
use super::desk_install_passed::ByGit;
use super::desk_spec_copies::{another, copy_of, lead_of, sent_to, subject};
use crate::desk::hub::landing::full_run_kit::Culprit;
use crate::desk::hub::landing::take_back::back_message;
use crate::testing::World;
use std::path::PathBuf;
use std::sync::Arc;

/// Cue's own project on Right away, its first run passed (`start`), the fake installer running `start`; "Header jumps"
/// landed on it (`header`), its run going.
struct Start {
    runner: Arc<Runner>,
    fake: Arc<Fake>,
    dir: PathBuf,
    project: String,
    id: String,
    start: String,
    header: String,
}

fn header_landed(w: &World) -> Start {
    let (runner, dir, project, id, h, start) = in_cue_passed(w);
    installs_right_away(&project);
    let fake = Arc::new(Fake::default());
    fake.runs(&start);
    w.hub().desk_set_installer(Arc::new(ByGit(fake.clone())));
    let header = lands(w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    Start { runner, fake, dir, project, id, start, header }
}

fn built(fake: &Fake) -> Vec<String> {
    fake.started().into_iter().map(|(_, commit, _)| commit).collect()
}

/// How many lines of the Desk's feed say `what`.
fn said(w: &World, project: &str, what: &str) -> usize {
    w.hub().read(|st| st.desk.feed.get(project).map(|f| f.rows.iter().filter(|r| r.words.contains(what)).count()).unwrap_or(0))
}

fn culprit(s: &Start) -> Option<Culprit> {
    Some(Culprit { commit: s.header.clone(), subject: format!("Header jumps (#{})", s.id) })
}

fn repo(s: &Start) -> String {
    s.runner.asks()[0].repo.clone()
}

#[test]
fn an_item_installs_as_soon_as_it_lands_without_waiting_for_the_full_run() {
    let w = World::new();
    let s = header_landed(&w);
    assert!(!s.runner.asks().is_empty(), "its full run is going");
    w.advance(6 * 60_000);
    tick(&w);
    assert_eq!(built(&s.fake), vec![s.header.clone()], "main's tip, its run not over: {}", item(&w, &s.project, "Header jumps"));
    assert_eq!(said(&w, &s.project, "without a full run"), 0, "nothing odd to tell the lead");
}

#[test]
fn a_change_that_breaks_the_full_run_is_taken_back_main_stays_open_and_the_app_goes_back() {
    let w = World::new();
    let s = header_landed(&w);
    let (_, _, footer) = one_more(&w, &s.dir, &s.project, "Footer", "b.txt");
    w.advance(6 * 60_000);
    tick(&w);
    assert_eq!(built(&s.fake), vec![footer.clone()]);
    s.fake.goes("installed", "");
    s.fake.runs(&footer);
    tick(&w);
    assert_eq!(item(&w, &s.project, "Header jumps")["state"], "to_check");

    s.runner.ends_with(failed(culprit(&s), None));
    looks(&w);
    // Taken back off main: Footer, landed after it, stays.
    assert_eq!(subject(&s.dir, "HEAD"), back_message(&format!("Header jumps (#{})", s.id)));
    assert!(!s.dir.join("a.txt").exists(), "its change is gone from main");
    assert!(s.dir.join("b.txt").exists(), "Footer's stays");
    assert_eq!(crate::desk::hub::landing::main_closed::closed(&repo(&s)), None, "main stays open");
    assert!(!crate::desk::hub::landing::full_run::held(&repo(&s), crate::clock::now_ms()), "nothing holds the install");
    // Open again with its holder, told how to put its change back.
    let it = item(&w, &s.project, "Header jumps");
    assert_eq!(it["state"], "working", "{it}");
    let h = it["holder"]["sid"].as_str().unwrap().to_string();
    let to_holder = sent_to(&w, &h).join("\n");
    assert!(to_holder.contains("taken back off main") && to_holder.contains(&format!("git cherry-pick {}", &s.header[..10])), "{to_holder}");
    assert_eq!(item(&w, &s.project, "Footer")["state"], "to_check", "the others stay landed");
    // The lead reads what happened; the app goes back to what passed.
    assert_eq!(said(&w, &s.project, "was taken back off main, so main stays open"), 1);
    assert_eq!(said(&w, &s.project, "Main is closed"), 0);
    assert_eq!(built(&s.fake), vec![footer.clone(), s.start.clone()], "put back on the last commit that passed");
    assert_eq!(said(&w, &s.project, "the last version the full test run passed"), 1);
    looks(&w);
    assert_eq!(built(&s.fake).len(), 2, "put back once");
}

#[test]
fn a_change_later_work_built_on_cant_be_taken_back_so_main_closes() {
    let w = World::new();
    let s = header_landed(&w);
    // Footer changes the very file Header jumps added: taking that back would undo Footer too.
    let (fix, fh) = another(&w, &s.project, "Footer");
    std::fs::write(copy_of(&w, &s.project, "Footer").join("a.txt"), "y\n").unwrap();
    ends(&w, &fh, &format!("Fixed.\nDONE: #{fix}"));
    assert_eq!(subject(&s.dir, "HEAD"), format!("Footer (#{fix})"));
    s.runner.ends_with(failed(culprit(&s), None));
    looks(&w);
    assert_eq!(subject(&s.dir, "HEAD"), format!("Footer (#{fix})"), "main as it was");
    assert!(crate::desk::hub::landing::main_closed::closed(&repo(&s)).is_some(), "main closes");
    assert_eq!(said(&w, &s.project, "It couldn't be taken back off main"), 1);
    assert_eq!(item(&w, &s.project, "Header jumps")["state"], "working");
}

#[test]
fn a_stopped_install_is_tried_once_more_before_the_lead_hears_of_it() {
    let w = World::new();
    let (fake, _, project, id) = done_in_cue(&w);
    w.hub().desk_item_act(&id, "install_now", "").unwrap();
    w.settle();
    fake.goes("failed", "error: no space left on device\n");
    tick(&w);
    let lead = lead_of(&w, &project);
    let shown = item(&w, &project, "Header jumps");
    let h = shown["holder"]["sid"].as_str().unwrap().to_string();
    let isnt_done = |w: &World| sent_to(w, &h).iter().filter(|t| t.contains("isn't done")).count();
    assert_eq!((shown["finish"]["retried"].as_bool(), isnt_done(&w)), (Some(true), 0), "nobody told yet: {shown}");
    assert!(sent_to(&w, &lead).iter().all(|t| !t.contains("The build failed")));
    // Half a minute on it's queued again, and installs with the next batch.
    w.advance(31_000);
    assert_eq!(step(&w, &project), "queued", "{}", item(&w, &project, "Header jumps"));
    w.hub().desk_item_act(&id, "install_now", "").unwrap();
    w.settle();
    assert_eq!(fake.started().len(), 2, "tried again");
    // It fails again: now the lead and its holder hear of it, as before.
    fake.goes("failed", "error: no space left on device\n");
    tick(&w);
    let shown = item(&w, &project, "Header jumps");
    assert_eq!((shown["stopped"].as_bool(), shown["finish"]["step"].as_str()), (Some(true), Some("failed")), "{shown}");
    assert_eq!(isnt_done(&w), 1);
}
