//! Tell me when it's done, picked on the Items list (#2089, desk/hub/lead/desk_tell_pick.rs): a row's ⋯ or ⌘D on it puts
//! the item in the Desk's set (#2084's watched set, one of them), the next joins the same one; off one at a time, or all
//! at once from the sign by the Items header, which counts finished of all.

use super::desk::{desk, holder, new_lead};
use crate::desk::DeskItem;
use crate::testing::World;
use serde_json::Value;

fn desk_of(w: &World, items: &[(&str, &str)]) -> String {
    let (_h, project) = holder(w);
    new_lead(w, &project);
    for (id, state) in items {
        let finish = (*state == "finishing").then(|| crate::desk::Finish { step: "building".into(), at: crate::clock::now_ms(), ..Default::default() });
        let made = crate::clock::now_ms() / 1000;
        w.hub().write(|st| st.desk.items.push(DeskItem { id: id.to_string(), project: project.clone(), kind: "bug".into(), title: format!("Item {id}"), state: state.to_string(), finish, created: made, updated: made, ..Default::default() }));
    }
    project
}

fn act(w: &World, id: &str, act: &str) -> Result<DeskItem, String> {
    let r = w.hub().desk_item_act(id, act, "");
    w.settle();
    r
}

fn set(w: &World, id: &str, f: impl FnOnce(&mut DeskItem)) {
    w.hub().write(|st| f(st.desk.item_mut(id).unwrap()));
    w.hub().changed();
    w.settle();
}

/// What's watched on `project`: each set's items, "the Desk" for the whole of it.
fn watched(w: &World, project: &str) -> Vec<String> {
    let of = |v: &Value| if v["whole"] == true { "the Desk".to_string() } else { v["items"].as_array().unwrap().iter().map(|i| i.as_str().unwrap()).collect::<Vec<_>>().join(" ") };
    desk(w, project)["tell_done"].as_array().unwrap().iter().map(of).collect()
}

/// The first Tell me's (finished, of all, one waits on you), as the window's sign reads it.
fn sign(w: &World, project: &str) -> (u64, u64, bool) {
    let v = &desk(w, project)["tell_done"][0];
    (v["done"].as_u64().unwrap(), v["of"].as_u64().unwrap(), v["asks"] == true)
}

/// Lines in the lead's chat about a Tell me.
fn lines(w: &World, project: &str) -> usize {
    desk(w, project)["decisions"].as_array().cloned().unwrap_or_default().iter().filter(|d| d["act"] == "notify").count()
}

fn ticks(w: &World, secs: u64) {
    for _ in 0..secs / 10 {
        w.advance(10_000);
        w.hub().desk_done_tick();
    }
    w.settle();
}

#[test]
fn rows_picked_one_by_one_join_one_set_and_it_goes_once_when_the_last_finishes() {
    let w = World::new();
    let p = desk_of(&w, &[("901", "working"), ("902", "working"), ("903", "working")]);
    act(&w, "901", "tell_done_on").unwrap();
    assert_eq!(watched(&w, &p), ["901"]);
    act(&w, "902", "tell_done_on").unwrap();
    act(&w, "903", "tell_done_on").unwrap();
    assert_eq!(watched(&w, &p), ["901 902 903"], "the second and third join the first");
    act(&w, "902", "tell_done_on").unwrap();
    assert_eq!(watched(&w, &p), ["901 902 903"], "picked again: still once");
    assert_eq!(lines(&w, &p), 0, "picked on the list: nothing in the lead's chat");
    assert_eq!(sign(&w, &p), (0, 3, false));
    // Kept where a restart finds it.
    assert_eq!(crate::config::load().pointer("/desk/tell_done/0/items"), Some(&serde_json::json!(["901", "902", "903"])));
    set(&w, "901", |i| i.state = "to_check".into());
    assert_eq!(sign(&w, &p), (1, 3, false));
    ticks(&w, 60);
    assert_eq!(w.notes.asked_for().len(), 0, "one of three: nothing yet");
    set(&w, "902", |i| i.state = "done".into());
    set(&w, "903", |i| i.state = "to_check".into());
    ticks(&w, 60);
    assert_eq!(w.notes.asked_for().len(), 1, "told once");
    assert!(watched(&w, &p).is_empty());
}

#[test]
fn a_set_made_by_words_to_the_lead_is_the_one_a_row_joins() {
    let w = World::new();
    let p = desk_of(&w, &[("901", "working"), ("902", "working"), ("903", "working")]);
    w.hub().desk_watch(&p, Some(vec!["901".into(), "902".into()]), "", "").unwrap();
    act(&w, "903", "tell_done_on").unwrap();
    assert_eq!(watched(&w, &p), ["901 902 903"]);
}

#[test]
fn one_comes_off_by_itself_and_the_sign_turns_them_all_off() {
    let w = World::new();
    let p = desk_of(&w, &[("901", "working"), ("902", "working"), ("903", "working")]);
    act(&w, "901", "tell_done_on").unwrap();
    act(&w, "902", "tell_done_on").unwrap();
    act(&w, "901", "tell_done_off").unwrap();
    assert_eq!(watched(&w, &p), ["902"]);
    w.hub().desk_watch(&p, None, "", "").unwrap();
    assert_eq!(watched(&w, &p).len(), 2);
    act(&w, "903", "tell_done_stop").unwrap();
    assert!(watched(&w, &p).is_empty(), "every Tell me on the Desk off");
}

#[test]
fn off_on_a_row_only_the_whole_desk_waits_on_turns_the_desks_off() {
    let w = World::new();
    let p = desk_of(&w, &[("901", "working"), ("902", "working")]);
    w.hub().desk_watch(&p, None, "", "").unwrap();
    assert_eq!(sign(&w, &p), (0, 2, false), "the whole Desk shows the same sign");
    act(&w, "901", "tell_done_off").unwrap();
    assert!(watched(&w, &p).is_empty());
}

#[test]
fn the_sign_says_when_one_waits_on_you() {
    let w = World::new();
    let p = desk_of(&w, &[("901", "finishing"), ("902", "working")]);
    act(&w, "901", "tell_done_on").unwrap();
    act(&w, "902", "tell_done_on").unwrap();
    set(&w, "901", |i| i.finish.as_mut().unwrap().step = "try".into());
    assert_eq!(sign(&w, &p), (0, 2, true));
}

#[test]
fn a_finished_or_parked_item_cant_be_picked() {
    let w = World::new();
    let p = desk_of(&w, &[("901", "to_check"), ("902", "held"), ("903", "done")]);
    for id in ["901", "902", "903"] {
        assert!(act(&w, id, "tell_done_on").is_err(), "#{id}");
    }
    assert!(watched(&w, &p).is_empty());
}
