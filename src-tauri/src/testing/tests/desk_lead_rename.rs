//! Renaming the Desk lead (#1495), the same way as any Desk session: the new name is the lead's on the Desk, in cue.db
//! and after a restart, and Cue's routing and TO LEAD lines still reach it.

use super::desk::{desk, ends, holder, new_lead, sent_to};
use crate::testing::World;

fn lead_name(w: &World, project: &str) -> String {
    desk(w, project)["lead"]["name"].as_str().unwrap().to_string()
}

#[test]
fn a_renamed_lead_keeps_its_name_across_a_restart_and_still_gets_its_messages() {
    let mut w = World::new();
    let (sid, project) = holder(&w);
    let lead = new_lead(&w, &project);
    assert_ne!(lead_name(&w, &project), "Dispatch");

    // Renamed as a session is (the header's ✎ calls the same rename).
    w.hub().rename(&lead, "Dispatch").unwrap();
    w.settle();
    assert_eq!(lead_name(&w, &project), "Dispatch", "the Desk names it so at once");
    assert_eq!(w.hub().desk_lead(&project).map(|l| (l.sid, l.name)), Some((lead.clone(), "Dispatch".to_string())), "the Desk's own record of its lead follows");

    // Kept in cue.db: a restart brings it back under the new name, still the Desk's lead.
    w.relaunch();
    assert_eq!(lead_name(&w, &project), "Dispatch", "after a restart");
    assert_eq!(desk(&w, &project)["lead"]["sid"].as_str(), Some(lead.as_str()));

    // Items handed out name the lead by its new name, and a session's TO LEAD reaches it.
    let it = w.hub().desk_add(&project, "bug", "Header wraps", "", None).unwrap();
    w.hub().desk_give(&it.id, &sid).unwrap();
    w.settle();
    let hand = sent_to(&w, &sid).into_iter().find(|t| t.starts_with(&format!("Desk item #{}", it.id))).expect("handed the item");
    assert!(hand.contains("Your Desk lead is Dispatch."), "{hand}");
    ends(&w, &sid, "Looked at it.\nTO LEAD: Should it wrap?");
    w.settle();
    assert!(sent_to(&w, &lead).iter().any(|t| t.contains("Should it wrap?")), "{:?}", sent_to(&w, &lead));
}

#[test]
fn clearing_the_leads_name_keeps_the_one_the_desk_had() {
    let w = World::new();
    let (_, project) = holder(&w);
    let lead = new_lead(&w, &project);
    w.hub().rename(&lead, "Dispatch").unwrap();
    w.hub().rename(&lead, "").unwrap();
    w.settle();
    assert_eq!(w.hub().desk_lead(&project).map(|l| l.name), Some("Dispatch".to_string()));
}
