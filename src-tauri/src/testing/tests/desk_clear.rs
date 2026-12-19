//! Clear on Ready to check (#1785, desk/hub/core/clear.rs): one click closes as Looks right every item to check that
//! needs nothing more from you, and keeps each one that asks you something, has options to pick, or holds a plan or a
//! decision for you; Undo puts them all back to check.

use super::desk::desk;
use crate::desk::{DeskItem, Finish};
use crate::testing::World;

fn to_check(id: &str, title: &str) -> DeskItem {
    DeskItem { id: id.into(), project: "trial".into(), kind: "task".into(), title: title.into(), state: "to_check".into(), finish: Some(Finish { step: "checked".into(), ..Default::default() }), ..Default::default() }
}

fn state(w: &World, id: &str) -> String {
    w.hub().read(|st| st.desk.item(id).map(|i| i.state.clone()).unwrap_or_default())
}

#[test]
fn clear_closes_only_the_plain_ones_and_undo_brings_them_back() {
    let w = World::new();
    let said = |text: &str| crate::desk::model::Said { at: 1, by: "fixer".into(), text: text.into(), done: true, ..Default::default() };
    w.hub().write(|st| {
        st.desk.items.push(to_check("1", "Header stays put"));
        let mut thanks = to_check("2", "Typo in Settings");
        thanks.said.push(said("Fixed the word.\nDONE: #2"));
        st.desk.items.push(thanks);
        let mut asking = to_check("3", "Bigger send button");
        asking.said.push(said("Made it bigger.\nShould it be blue too?"));
        st.desk.items.push(asking);
        let mut pick = to_check("4", "Mocks for the notch");
        pick.next.push(crate::desk::model::FollowUp { option: "B".into(), kind: "feature".into(), title: "Build B".into(), by: "new".into(), ..Default::default() });
        st.desk.items.push(pick);
        let mut decide = to_check("5", "List of slow screens");
        decide.done_when = "a list of the slow screens for you to decide which to fix first".into();
        st.desk.items.push(decide);
    });
    w.hub().changed();
    w.settle();
    let clear = &desk(&w, "trial")["clear"];
    assert_eq!(clear["ids"], serde_json::json!(["1", "2"]), "{clear}");
    assert_eq!(clear["keep"], 3, "{clear}");

    let r = w.hub().desk_clear_checks("trial").unwrap();
    assert_eq!((r["cleared"].clone(), r["kept"].as_u64()), (serde_json::json!(["1", "2"]), Some(3)), "{r}");
    for (id, want) in [("1", "done"), ("2", "done"), ("3", "to_check"), ("4", "to_check"), ("5", "to_check")] {
        assert_eq!(state(&w, id), want, "#{id}");
    }
    w.settle();
    assert_eq!(desk(&w, "trial")["clear"]["ids"], serde_json::json!([]), "nothing left to clear");

    assert_eq!(w.hub().desk_clear_undo(&["1".into(), "2".into()]).unwrap(), 2);
    for id in ["1", "2"] {
        assert_eq!(state(&w, id), "to_check", "#{id} back to check");
    }
}

#[test]
fn a_done_when_that_leaves_the_call_to_you_needs_you() {
    use crate::desk::hub::core::clear::yours_to_decide;
    // Your name is the Mac account's first name; a stand-in here.
    crate::owner::test_name::set(Some("Robin"));
    for yes in ["a plan for Robin to decide", "Robin picks one of the three", "Robin's call on the order", "your decision on the order", "options for you to pick from", "the owner reads it and says which"] {
        assert!(yours_to_decide(yes), "{yes}");
    }
    crate::owner::test_name::set(None);
    assert!(!yours_to_decide("a plan for Robin to decide"), "no name on the account: a name is just a word");
    for no in ["the header stays at the top as you scroll", "what needs you means is decided in the hub", "tests pass"] {
        assert!(!yours_to_decide(no), "{no}");
    }
}
