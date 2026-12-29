//! Dismiss on a "Needs you" row and on an item's "Ready to check" box (#2072, desk/hub/core/dismiss.rs): it only
//! hides. The item's state, its question and its place stay; its holder hears nothing; it stays hidden over a
//! relaunch and while the same thing is only reworded, and comes back for something new.

use super::desk::desk;
use crate::desk::model::{DeskCheck, Holder};
use crate::desk::{DeskItem, Finish};
use crate::testing::World;
use serde_json::Value;

fn holder() -> Option<Holder> {
    Some(Holder { kind: "session".into(), sid: "fixer-sid".into(), name: "fixer".into(), ..Default::default() })
}

fn check(at: u64) -> DeskCheck {
    DeskCheck { at, by: "fixer".into(), ..Default::default() }
}

/// An item whose landing stopped on a question for you: it waits on you with Cue's words.
fn stopped(id: &str) -> DeskItem {
    let finish = Some(Finish { question: "The build failed".into(), ..Default::default() });
    DeskItem { id: id.into(), project: "trial".into(), kind: "bug".into(), title: "Header".into(), state: "finishing".into(), holder: holder(), finish, checks: vec![check(100)], ..Default::default() }
}

fn to_check(id: &str) -> DeskItem {
    let finish = Some(Finish { step: "checked".into(), ..Default::default() });
    DeskItem { id: id.into(), project: "trial".into(), kind: "task".into(), title: "Footer".into(), state: "to_check".into(), holder: holder(), finish, checks: vec![check(100)], ..Default::default() }
}

fn shown(w: &World, id: &str) -> Value {
    w.settle();
    desk(w, "trial")["items"].as_array().unwrap().iter().find(|i| i["id"] == id).cloned().unwrap_or(Value::Null)
}

fn lead_line(w: &World, id: &str) -> String {
    w.hub().read(|st| crate::desk::hub::lead::run::item_in_full(st, "trial", id).unwrap_or_default())
}

#[test]
fn dismissing_a_question_only_hides_it_and_it_stays_hidden_till_a_new_one() {
    let mut w = World::new();
    w.hub().write(|st| st.desk.items.push(stopped("1")));
    w.hub().changed();
    let before = shown(&w, "1");
    assert_eq!(before["state"], "needs_you", "{before}");
    assert!(before["dismissed"].is_null(), "{before}");
    assert!(!lead_line(&w, "1").contains("dismissed"), "{}", lead_line(&w, "1"));

    let it = w.hub().desk_item_act("1", "dismiss_ask", "").unwrap();
    assert!(it.dismissed.contains_key("ask"), "{:?}", it.dismissed);
    let after = shown(&w, "1");
    assert!(after["dismissed"]["ask"].is_object(), "{after}");
    // Nothing else changed: its state, its question, its holder; nobody was told.
    for k in ["state", "latest", "holder", "finish", "updated"] {
        assert_eq!(after[k], before[k], "{k}");
    }
    assert!(w.hub().read(|st| st.desk.decisions.is_empty()), "no line said of it");
    assert!(lead_line(&w, "1").contains("the user dismissed what it asks"), "{}", lead_line(&w, "1"));

    // The same question reworded by a refresh stays hidden; so after a relaunch.
    w.hub().write(|st| st.desk.item_mut("1").unwrap().finish.as_mut().unwrap().question = "The build failed: 2 tests".into());
    w.hub().changed();
    assert!(shown(&w, "1")["dismissed"]["ask"].is_object(), "reworded");
    w.relaunch();
    assert!(shown(&w, "1")["dismissed"]["ask"].is_object(), "after a relaunch");

    // A new finish after it went back: something new, so it shows again.
    w.hub().write(|st| st.desk.item_mut("1").unwrap().checks.push(check(200)));
    w.hub().changed();
    let back = shown(&w, "1");
    assert!(back["dismissed"].is_null(), "{back}");
    assert!(!lead_line(&w, "1").contains("dismissed"), "{}", lead_line(&w, "1"));
}

#[test]
fn a_question_its_holder_asks_again_later_comes_back() {
    let w = World::new();
    w.hub().write(|st| {
        let mut it = stopped("1");
        (it.state, it.finish, it.asks) = ("working".into(), None, Some(("Keep the old name?".into(), 500)));
        st.desk.items.push(it);
    });
    w.hub().changed();
    assert_eq!(shown(&w, "1")["state"], "needs_you");
    w.hub().desk_item_act("1", "dismiss_ask", "").unwrap();
    w.hub().write(|st| st.desk.item_mut("1").unwrap().asks = Some(("Keep the old name, then?".into(), 500)));
    w.hub().changed();
    assert!(shown(&w, "1")["dismissed"]["ask"].is_object(), "the same question reworded");
    w.hub().write(|st| st.desk.item_mut("1").unwrap().asks = Some(("Ship it now?".into(), 900)));
    w.hub().changed();
    assert!(shown(&w, "1")["dismissed"].is_null(), "a different question");
}

#[test]
fn dismissing_a_ready_to_check_box_keeps_it_to_check_till_a_new_finish() {
    let mut w = World::new();
    w.hub().write(|st| st.desk.items.push(to_check("2")));
    w.hub().changed();
    w.hub().desk_item_act("2", "dismiss_check", "").unwrap();
    let it = shown(&w, "2");
    assert_eq!(it["state"], "to_check", "{it}");
    assert!(it["dismissed"]["check"].is_object(), "{it}");
    assert!(lead_line(&w, "2").contains("the user dismissed its Ready to check box"), "{}", lead_line(&w, "2"));
    w.relaunch();
    assert!(shown(&w, "2")["dismissed"]["check"].is_object(), "after a relaunch");
    // Sent back and finished again: a new box.
    w.hub().write(|st| st.desk.item_mut("2").unwrap().checks.push(check(300)));
    w.hub().changed();
    assert!(shown(&w, "2")["dismissed"].is_null(), "a new finish");
}

#[test]
fn nothing_to_dismiss_is_refused() {
    let w = World::new();
    w.hub().write(|st| {
        let mut it = to_check("3");
        (it.state, it.checks) = ("queued".into(), vec![]);
        st.desk.items.push(it);
    });
    assert!(w.hub().desk_item_act("3", "dismiss_ask", "").is_err());
    assert!(w.hub().desk_item_act("3", "dismiss_check", "").is_err());
}
