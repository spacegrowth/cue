//! A place at 0 items at once (#1667): this Mac or a machine set to 0 takes no new item; a new one goes to another
//! place ticked, or waits with why when none takes it; items already at work there finish as they are. Played with a
//! machine ("box") whose git runs in place, as desk_machine_slots.rs does.

use super::desk_commit::{ends, item};
use super::desk_remote::routed_there;
use crate::testing::World;
use serde_json::json;

const TWO_NEW: &str = "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> new | why: next\nITEM: bug | Sidebar jumps | done when: it stays put\nROUTE: #new -> new | why: next";

#[test]
fn a_machine_at_zero_gets_no_new_item_and_keeps_the_one_at_work() {
    let w = World::new();
    let ((_, _, _, project, id, _), _ssh) = routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    w.hub().desk_lands_set(&project, &json!({ "machines": ["box", ""], "machine_folders": { "box": "~/code/app" }, "machine_at_once": { "box": 0 } })).unwrap();
    assert_eq!(super::desk::desk(&w, &project)["machines"]["machines"][0]["at_once"], 0, "saved as 0");
    ends(&w, &lead, TWO_NEW);
    w.advance(1000);
    for t in ["Footer jumps", "Sidebar jumps"] {
        let it = item(&w, &project, t);
        assert!(it["holder"]["sid"].as_str().is_some(), "started: {it}");
        assert_eq!(it["machine"].as_str(), Some("This Mac"), "on this Mac, not box: {it}");
    }
    let at_work = super::desk::desk(&w, &project)["items"].as_array().unwrap().iter().find(|i| i["id"] == id.as_str()).cloned().unwrap();
    assert_eq!(at_work["machine"].as_str(), Some("box"), "{at_work}");
    assert!(at_work["holder"]["sid"].as_str().is_some() && at_work["state"] == "working", "the one on box is untouched: {at_work}");
    let line = w.hub().desk_lands_line(&project);
    assert!(line.contains("Taking no new items (items at once 0, the owner's setting): box."), "the lead is told: {line}");
}

#[test]
fn this_mac_at_zero_sends_new_items_to_the_machine() {
    let w = World::new();
    let ((_, _, _, project, id, _), _ssh) = routed_there(&w);
    w.hub().write(|st| st.desk.item_mut(&id).unwrap().state = "done".into());
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    w.hub().desk_lands_set(&project, &json!({ "machines": ["", "box"], "machine_folders": { "box": "~/code/app" }, "machine_at_once": { "box": 3 } })).unwrap();
    // Through the lead, as you'd ask it.
    ends(&w, &lead, "Done.\nLANDS: at once -> 0 | why: the user asked");
    w.advance(1000);
    assert_eq!(super::desk::desk(&w, &project)["lands"]["set"]["at_once"], 0, "{}", super::desk::desk(&w, &project)["lands"]);
    ends(&w, &lead, TWO_NEW);
    w.advance(1000);
    for t in ["Footer jumps", "Sidebar jumps"] {
        let it = item(&w, &project, t);
        assert!(it["holder"]["sid"].as_str().is_some(), "started: {it}");
        assert_eq!(it["machine"].as_str(), Some("box"), "on box, not this Mac: {it}");
    }
}

#[test]
fn with_every_place_at_zero_a_new_item_waits_and_says_why() {
    let w = World::new();
    let ((_, _, _, project, id, _), _ssh) = routed_there(&w);
    w.hub().write(|st| st.desk.item_mut(&id).unwrap().state = "done".into());
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    w.hub().desk_lands_set(&project, &json!({ "machines": ["", "box"], "machine_folders": { "box": "~/code/app" }, "at_once": 0 })).unwrap();
    // Box through the lead's line.
    ends(&w, &lead, "Done.\nLANDS: at once on box -> 0 | why: the user asked");
    w.advance(1000);
    assert_eq!(crate::desk::machine_pref::of(&project).at_once("box"), 0);
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> new | why: next");
    w.advance(1000);
    w.hub().desk_queue_tick();
    w.advance(1000);
    let it = item(&w, &project, "Footer jumps");
    assert!(it["holder"].is_null(), "nothing started: {it}");
    assert_eq!(it["state"], "queued", "{it}");
    let off = it["machine_off"].as_str().unwrap_or_default();
    assert!(off.contains("This Mac takes no new items") && off.contains("box takes no new items"), "its row says why: {it}");
}
