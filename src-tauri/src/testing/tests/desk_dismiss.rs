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

/// Finished with options to pick: its Needs you row is dismissed, stays so, and comes back for a new finish.
#[test]
fn a_finished_item_with_options_to_pick_can_be_dismissed_till_its_next_finish() {
    let mut w = World::new();
    w.hub().write(|st| {
        let mut it = to_check("4");
        for o in ["A", "B"] {
            it.next.push(crate::desk::model::FollowUp { option: o.into(), kind: "feature".into(), title: format!("Build {o}"), by: "new".into(), ..Default::default() });
        }
        st.desk.items.push(it);
    });
    w.hub().changed();
    let it = w.hub().desk_item_act("4", "dismiss_ask", "").expect("its row can be dismissed");
    assert!(it.dismissed.contains_key("ask"), "{:?}", it.dismissed);
    assert_eq!(shown(&w, "4")["state"], "to_check");
    w.relaunch();
    assert!(shown(&w, "4")["dismissed"]["ask"].is_object(), "after a relaunch");
    w.hub().write(|st| st.desk.item_mut("4").unwrap().checks.push(check(400)));
    w.hub().changed();
    assert!(shown(&w, "4")["dismissed"].is_null(), "a new finish");
}

/// What's left is yours after its holder's turn (pushed, waiting for your release): the row the window draws from that
/// turn's words. Hidden till its holder's next turn ends.
#[test]
fn an_item_left_to_you_by_its_holders_turn_can_be_dismissed_till_its_next_turn() {
    let w = World::new();
    let sid = "fixer".to_string();
    w.session(&sid).started().prompt("Work on #5").stop("Pushed it. Waiting for your release.");
    w.settle();
    w.hub().write(|st| {
        let mut it = to_check("5");
        (it.state, it.checks, it.finish) = ("working".into(), vec![], None);
        it.holder.as_mut().unwrap().sid = sid.clone();
        st.desk.items.push(it);
    });
    w.hub().changed();
    w.hub().desk_item_act("5", "dismiss_ask", "").expect("its row can be dismissed");
    assert!(shown(&w, "5")["dismissed"]["ask"].is_object());
    w.advance(1000);
    w.session(&sid).prompt("Did it go out?").stop("Not yet. Still waiting for your release.");
    w.settle();
    assert!(shown(&w, "5")["dismissed"].is_null(), "its next turn");
}

/// A crew member's request the window shows on the item (not the hub's own ask): dismissed by that request's id, hidden
/// while it's open, gone with it.
#[test]
fn a_crew_request_on_an_item_can_be_dismissed_while_it_is_open() {
    let w = World::new();
    w.hub().write(|st| {
        let mut it = to_check("6");
        (it.state, it.checks, it.finish) = ("working".into(), vec![], None);
        st.desk.items.push(it);
        let req = serde_json::json!({ "id": "crew-req", "kind": "permission", "session_id": "mate", "cwd": "/work", "project": "trial", "tool_name": "Bash", "tool_input": { "command": "ls" }, "suggestions": null, "context": [], "message": "", "created_ms": 1, "status": "pending", "outcome": "" });
        st.items.push(serde_json::from_value(req).unwrap());
    });
    w.hub().changed();
    w.hub().desk_item_act("6", "dismiss_ask", "crew-req").expect("its row can be dismissed");
    assert_eq!(shown(&w, "6")["dismissed"]["ask"]["key"], "ask:crew-req");
    w.hub().write(|st| st.items.iter_mut().find(|i| i.id == "crew-req").unwrap().status = "answered".into());
    w.hub().changed();
    assert!(shown(&w, "6")["dismissed"].is_null(), "the request is answered");
}

#[test]
fn nothing_to_dismiss_is_refused() {
    let w = World::new();
    w.hub().write(|st| {
        let mut it = to_check("3");
        (it.state, it.checks, it.holder, it.finish) = ("queued".into(), vec![], None, None);
        st.desk.items.push(it);
    });
    assert!(w.hub().desk_item_act("3", "dismiss_ask", "").is_err());
    assert!(w.hub().desk_item_act("3", "dismiss_check", "").is_err());
}
