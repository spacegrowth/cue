//! The install line at the window's bottom (#1752, ui/desk/c.js deskCInstallFloat) reads the Desk's install
//! (`state.desk.install`, desk/hub/landing/install_shown.rs). Every way an install starts says so there at once, not
//! at the next look of Cue's tick (which a landing's check can hold for minutes): right away after an item lands, its
//! retry, the app put back after a take-back, Install now, the lead's INSTALL: main, and the batch after a full run
//! passed. Installs and runs here are fakes'.

use super::desk_commit::{ends, item, tick};
use super::desk_finish::{done_in_cue, installs_right_away, Fake};
use super::desk_full_run::{failed, in_cue_passed, lands, looks, passed};
use super::desk_install_passed::ByGit;
use super::desk_spec_copies::lead_of;
use crate::desk::hub::landing::full_run_kit::Culprit;
use crate::testing::World;
use std::sync::Arc;

/// The install the Desk shows: (its step, its tag); ("", "") for none.
fn shown(w: &World) -> (String, String) {
    w.hub().read(|st| {
        let v = st.desk.run.install_shown.clone().unwrap_or_default();
        (v["step"].as_str().unwrap_or("").to_string(), v["tag"].as_str().unwrap_or("").to_string())
    })
}

/// The tag of the fake's latest install.
fn last_tag(fake: &Fake) -> String {
    fake.started().last().map(|(_, _, t)| t.clone()).unwrap_or_default()
}

#[test]
fn an_item_installed_right_away_after_it_lands_shows_installing_at_once() {
    let w = World::new();
    let (fake, _, project, _) = done_in_cue(&w);
    installs_right_away(&project);
    w.advance(6 * 60_000);
    tick(&w);
    assert_eq!(fake.started().len(), 1, "{}", item(&w, &project, "Header jumps"));
    assert_eq!(shown(&w), ("building".into(), last_tag(&fake)));
}

#[test]
fn install_now_on_an_item_shows_installing_at_once() {
    let w = World::new();
    let (fake, _, _, id) = done_in_cue(&w);
    w.hub().desk_item_act(&id, "install_now", "").unwrap();
    assert_eq!(fake.started().len(), 1);
    assert_eq!(shown(&w), ("building".into(), last_tag(&fake)));
}

#[test]
fn the_leads_install_main_shows_installing_at_once() {
    let w = World::new();
    let (fake, _, project, _) = done_in_cue(&w);
    ends(&w, &lead_of(&w, &project), "Installing now.\nINSTALL: main");
    assert_eq!(fake.started().len(), 1, "{}", item(&w, &project, "Header jumps"));
    assert_eq!(shown(&w), ("building".into(), last_tag(&fake)));
}

#[test]
fn a_stopped_install_tried_once_more_shows_installing_again_at_once() {
    let w = World::new();
    let (fake, _, project, id) = done_in_cue(&w);
    installs_right_away(&project);
    w.hub().desk_item_act(&id, "install_now", "").unwrap();
    w.settle();
    fake.goes("failed", "error: no space left on device\n");
    tick(&w);
    assert_eq!(shown(&w).0, "failed");
    w.advance(31_000);
    assert_eq!(fake.started().len(), 2, "tried again: {}", item(&w, &project, "Header jumps"));
    assert_eq!(shown(&w), ("building".into(), last_tag(&fake)));
}

#[test]
fn the_install_after_a_full_run_passed_shows_installing_at_once() {
    let w = World::new();
    let (runner, dir, project, id, h, _) = in_cue_passed(&w);
    let fake = Arc::new(Fake::default());
    w.hub().desk_set_installer(Arc::new(ByGit(fake.clone())));
    lands(&w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    runner.ends_with(passed());
    looks(&w);
    w.advance(31 * 60_000);
    tick(&w);
    assert_eq!(fake.started().len(), 1, "{}", item(&w, &project, "Header jumps"));
    assert_eq!(shown(&w), ("building".into(), last_tag(&fake)));
}

#[test]
fn the_app_put_back_after_a_take_back_shows_installing_at_once() {
    let w = World::new();
    let (runner, dir, project, id, h, start) = in_cue_passed(&w);
    installs_right_away(&project);
    let fake = Arc::new(Fake::default());
    fake.runs(&start);
    w.hub().desk_set_installer(Arc::new(ByGit(fake.clone())));
    let header = lands(&w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    w.advance(6 * 60_000);
    tick(&w);
    fake.goes("installed", "");
    fake.runs(&header);
    tick(&w);
    assert_eq!(shown(&w).0, "installed");
    runner.ends_with(failed(Some(Culprit { commit: header.clone(), subject: format!("Header jumps (#{id})") }), None));
    looks(&w);
    let tag = last_tag(&fake);
    assert!(tag.starts_with("desk-back-"), "put back: {:?}", fake.started());
    assert_eq!(shown(&w), ("building".into(), tag));
}
