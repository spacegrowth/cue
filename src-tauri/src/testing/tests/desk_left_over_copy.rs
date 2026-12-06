//! A copy record left on an item that's done and off every Desk, its folder gone, never holds one of its repository's
//! copies, and the tick clears it (#1414: #760's and #763's held two of a Mac's three for good, so queued items waited
//! on a copy nobody used). An item closed without landing (your pick) lets its copy go, so it leaves no such record.

use super::desk_commit::{item, routed_with};
use crate::testing::World;

fn top(w: &World) -> String {
    super::desk_unstick::top(w)
}

#[test]
fn a_copy_record_whose_item_is_done_and_whose_folder_is_gone_holds_no_copy_and_is_cleared() {
    let w = World::new();
    // One copy at work, two held by records of items done and gone, their folders never there.
    let (_, project, id, _) = routed_with(
        &w,
        |w, _, _| {
            let repo = top(w);
            w.hub().desk_hold_copies(&repo, &[1]);
            w.hub().desk_hold_left_over_copy(&repo, 2, "760");
            w.hub().desk_hold_left_over_copy(&repo, 3, "763");
        },
        |_, _, _| {},
    );
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["tree"]["slot"].as_u64()), (Some("working"), Some(2)), "a free copy, not queued behind #760 and #763: {it}");
    let summary = w.hub().desk_summary(&project, "", false).0;
    assert!(!summary.contains("#760") && !summary.contains("#763"), "{summary}");

    // The tick clears the records themselves, saved so: a restart doesn't bring them back.
    w.hub().desk_tick_now();
    w.settle();
    for gone in ["760", "763"] {
        assert!(w.hub().read(|st| st.desk.item(gone).is_some_and(|i| i.tree.is_none())), "#{gone}'s record cleared");
        assert!(crate::db::desk_get_item(gone).is_some_and(|i| i.tree.is_none()), "#{gone} saved without it");
    }
    // Its own copy is untouched.
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["tree"]["slot"].as_u64(), Some(2), "{it}");
    assert!(std::path::Path::new(it["tree"]["path"].as_str().unwrap()).is_dir(), "{it}");
    assert_eq!(it["id"].as_str(), Some(id.as_str()));
}

#[test]
fn a_done_items_copy_whose_folder_is_still_there_still_counts() {
    // Only a record with nothing behind it is cleared: one whose folder is there (work may be in it) stays as it is.
    let w = World::new();
    let (_, project, _, _) = routed_with(&w, |w, _, _| w.hub().desk_hold_copies(&top(w), &[2, 3]), |_, _, _| {});
    let it = item(&w, &project, "Header jumps");
    let id = it["id"].as_str().unwrap().to_string();
    w.hub().write(|st| st.desk.item_mut(&id).unwrap().state = "done".into());
    w.hub().desk_tick_now();
    w.settle();
    assert!(w.hub().read(|st| st.desk.item(&id).is_some_and(|i| i.tree.is_some())), "kept: its folder is there");
}

#[test]
fn a_pick_on_an_item_at_work_in_its_copy_lets_the_copy_go_for_the_next_item() {
    // The cause: a pick closed the item without landing it and left its copy record on it, so the copy stayed held
    // by an item done and soon off every Desk.
    let w = World::new();
    let (_, project, id, h) = routed_with(&w, |w, _, _| w.hub().desk_hold_copies(&top(w), &[2, 3]), |_, _, _| {});
    assert_eq!(item(&w, &project, "Header jumps")["tree"]["slot"].as_u64(), Some(1));
    super::desk::ends(&w, &h, &format!("Two ways: A or B.\nIF PICKED: #{id} | A | task | Keep the header | by: new\nIF PICKED: #{id} | B | task | Pin the header | by: new"));
    w.hub().desk_queue_for(&top(&w));

    let done = w.hub().desk_item_act(&id, "pick", "B").unwrap();
    assert_eq!(done.state, "done");
    w.settle();
    assert!(w.hub().read(|st| st.desk.item(&id).is_some_and(|i| i.tree.is_none())), "its copy let go with it");
    assert_eq!(w.hub().read(|st| st.desk.item("waits-elsewhere").map(|i| i.state.clone())).as_deref(), Some("working"), "the item waiting for a copy got it");
}
