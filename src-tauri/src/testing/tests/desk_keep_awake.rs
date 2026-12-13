//! The Mac kept awake while the Desk lands, installs or runs every test (#1649, desk/hub/landing/keep_awake.rs): the
//! window's Desk says what for, the lead's block says it too, and both say nothing, the hold let go, the moment it
//! ends or fails.

use super::desk_full_run::{failed, in_cue_passed, lands, looks};
use crate::desk::hub::landing::keep_awake;
use crate::hub::Hub;
use crate::testing::World;

/// What Desk `project` says keeps the Mac awake, as the window gets it ("" for nothing).
fn awake(hub: &Hub, project: &str) -> String {
    let v = hub.read(|st| Hub::desk_view(st, 0));
    let d = v["projects"].as_array().unwrap().iter().find(|p| p["project"] == project).cloned().unwrap_or_default();
    d["awake"].as_str().unwrap_or("").to_string()
}

fn wanted(hub: &Hub) -> bool {
    hub.read(keep_awake::wanted)
}

#[test]
fn a_full_run_keeps_the_mac_awake_till_it_ends() {
    let w = World::new();
    let (runner, dir, project, id, h, _start) = in_cue_passed(&w);
    assert_eq!(awake(w.hub(), &project), "", "nothing going");
    assert!(!wanted(w.hub()));
    lands(&w, &dir, &project, "Header jumps", &id, &h, "a.txt");
    looks(&w);
    assert_eq!(awake(w.hub(), &project), "all the tests run");
    assert!(wanted(w.hub()), "held while it runs");
    let block = w.hub().read(|st| keep_awake::block(st, &project)).unwrap_or_default();
    assert!(block.starts_with("Cue keeps this Mac awake while all the tests run"), "{block}");
    runner.ends_with(failed(None, Some("it failed")));
    looks(&w);
    assert_eq!(awake(w.hub(), &project), "", "it ended, failed: let go");
    assert!(!wanted(w.hub()));
    assert_eq!(w.hub().read(|st| keep_awake::block(st, &project)), None, "the lead's block says nothing");
}

#[test]
fn a_landing_and_its_install_keep_the_mac_awake_till_they_end_or_fail() {
    let w = World::new();
    let (_runner, _dir, project, id, _h, _start) = in_cue_passed(&w);
    let at = |step: &str, state: &str| {
        w.hub().write(|st| {
            let it = st.desk.item_mut(&id).unwrap();
            it.state = state.into();
            it.finish = Some(crate::desk::Finish { step: step.into(), at: 7, ..Default::default() });
        });
    };
    at("checking", "finishing");
    assert_eq!(awake(w.hub(), &project), format!("#{id} lands"));
    assert!(wanted(w.hub()));
    at("installing", "to_check");
    assert_eq!(awake(w.hub(), &project), format!("#{id} installs"));
    assert!(wanted(w.hub()));
    at("check_failed", "finishing");
    assert_eq!(awake(w.hub(), &project), "", "its check failed: let go");
    assert!(!wanted(w.hub()));
    at("starting", "to_check");
    assert!(wanted(w.hub()));
    w.hub().write(|st| st.desk.item_mut(&id).unwrap().state = "done".into());
    assert!(!wanted(w.hub()), "done: let go");
}
