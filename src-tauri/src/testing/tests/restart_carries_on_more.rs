//! Two more of the long test's restart faults (#2174, from #2128). Fault 5: Cue restarts with a question of its own
//! open in the lead's chat (the upload question after an install), and the lead then shortens its memory: the lead
//! still shows as asking you, never stopped and never working for good. Fault 7: Cue restarts while a machine is away:
//! a session there shows as not heard from, as its item says, never as stopped while its item says working
//! (desk_setups/restarts.rs).

use super::desk::{desk, ends, holder, item, new_lead};
use super::helper_gone::{pass, MIN};
use crate::hosted::HostedEvent;
use crate::testing::World;
use serde_json::{json, Value};

const UPLOAD: &str = "Update from origin, then upload 1 landing?";

fn minutes(w: &World, n: u64) {
    for _ in 0..n {
        w.hub().out_of_reach_tick();
        pass(w, MIN);
    }
}

/// Cue's upload question in lead `l`'s chat on Desk `project`, as after an install of its work: its card's id.
fn upload_asked(w: &World, project: &str, l: &str) -> String {
    let id = w.hub().desk_ask(l, project, UPLOAD, &["Yes".to_string(), "No".to_string()], None, None).unwrap();
    w.hub().write(|st| {
        if let Some(it) = st.items.iter_mut().find(|i| i.id == id) {
            it.tool_input["desk_push"] = json!({ "desk": project, "top": "", "ahead": 1, "starts": [] });
        }
    });
    w.settle();
    id
}

fn upload_cards(w: &World, l: &str) -> Vec<Value> {
    w.snapshot().cards_of(l).into_iter().filter(|c| c["tool_input"]["questions"][0]["question"] == UPLOAD).cloned().collect()
}

/// Fault 5 (seeds 2 and 11): … right 4/0; wait 0/30; restart 0/0; lead-compacts 0/0; wait 0/10.
fn cues_question_outlives_a_restart_and_a_compaction(mut w: World, project: &str, l: &str) {
    upload_asked(&w, project, l);
    minutes(&w, 30);
    let state = w.snapshot().state(l);
    assert_eq!(state, "deciding", "asking you");
    w.hosted.under_host(l);
    w.relaunch();
    assert_eq!(upload_cards(&w, l).len(), 1, "Cue's question is still there: {:?}", w.snapshot().cards_of(l));
    assert_eq!(w.snapshot().state(l), state, "the lead still asks you, not stopped");
    w.hosted_says(l, HostedEvent::Compacting { done: false });
    w.hosted_says(l, HostedEvent::Compacting { done: true });
    w.settle();
    minutes(&w, 10);
    assert_eq!(w.snapshot().state(l), state, "not working for good once its memory is shortened");
    assert_eq!(upload_cards(&w, l).len(), 1, "and its question still open");
    assert_eq!(desk(&w, project)["lead"]["sid"], *l, "still the Desk's lead");
}

#[test]
fn cues_own_question_to_the_lead_outlives_a_restart_and_the_leads_compaction() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    cues_question_outlives_a_restart_and_a_compaction(w, &project, &l);
}

#[test]
fn the_same_with_the_desks_lead_on_another_machine() {
    let w = World::new();
    let ((_, _, project, l), _ssh) = super::desk_remote_lead::desk_led_from_box(&w);
    cues_question_outlives_a_restart_and_a_compaction(w, &project, &l);
}

/// A card Cue makes again by itself (old copies to remove) isn't kept; the lead, shown at its prompt meanwhile, isn't
/// left working for good by shortening its memory after the restart.
#[test]
fn a_lead_whose_cue_card_is_made_again_isnt_left_working_by_a_compaction() {
    let mut w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    let id = w.hub().desk_ask(&l, &project, "Remove 2 old folders?", &["Yes".to_string(), "Not now".to_string()], None, None).unwrap();
    w.hub().write(|st| {
        if let Some(it) = st.items.iter_mut().find(|i| i.id == id) {
            it.tool_input["desk_old"] = json!(project);
        }
    });
    w.hosted.under_host(&l);
    w.relaunch();
    w.hosted_says(&l, HostedEvent::Compacting { done: false });
    w.hosted_says(&l, HostedEvent::Compacting { done: true });
    w.settle();
    minutes(&w, 10);
    let s = w.snapshot().state(&l);
    assert!(s != "working" && s != "stopped", "at its prompt: {s}");
}

/// Fault 7's steps with the Desk's lead on box and its holders here (box: its work there is desk_setups/restarts.rs):
/// the holders here carry on at work over the restart, box away or back.
#[test]
fn holders_here_carry_on_at_work_while_the_leads_machine_is_away_over_a_restart() {
    let mut w = World::new();
    let ((_, _, project, l), _ssh) = super::desk_remote_lead::desk_led_from_box(&w);
    ends(&w, &l, "ITEM: Header\nROUTE: #new -> new | why: next\nITEM: Footer\nROUTE: #new -> new | why: next");
    let mut holders = vec![];
    for title in ["Header", "Footer"] {
        let it = item(&desk(&w, &project), title).clone();
        let h = it["holder"]["sid"].as_str().unwrap_or_else(|| panic!("routed: {it}")).to_string();
        let first = super::desk::sent_to(&w, &h).pop().unwrap_or_default();
        w.hosted_says(&h, HostedEvent::Taken { text: first });
        w.settle();
        w.hosted.under_host(&h);
        w.hosted.mid_turn(&h, true);
        holders.push(h);
    }
    w.hosted.under_host(&l);
    w.hosted.machine_away("box", true);
    w.relaunch();
    minutes(&w, 5);
    for (h, title) in holders.iter().zip(["Header", "Footer"]) {
        let it = item(&desk(&w, &project), title).clone();
        let s = w.snapshot().session(h).clone();
        assert_ne!(s["state"], "stopped", "not shown as stopped while nobody knows: {s}");
        assert_eq!(it["state"], "working", "{it}");
    }
    w.hosted.machine_away("box", false);
    minutes(&w, 5);
    for h in &holders {
        assert_eq!(w.snapshot().state(h), "working", "back: at work as it was");
    }
}
