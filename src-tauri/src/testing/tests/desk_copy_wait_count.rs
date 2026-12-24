//! An item routed to another repository takes copies by its own Desk's "at once" (#1946): its row said "4 of 6 held"
//! (the Desk's setting) while Cue counted that repository's project's setting, never set (3), so it waited with copies
//! free until someone started it by hand.

use super::desk_commit::{ends, item};
use super::desk_other_repo::{desk_routing_in, second_repo};
use super::team::main_repo;
use crate::testing::World;
use serde_json::json;

#[test]
fn an_item_in_another_repository_starts_once_its_desk_has_room_for_another_copy() {
    let w = World::new();
    let dir = main_repo(&w);
    let second = second_repo(&dir);
    let repo = second.to_string_lossy().to_string();
    // "Login screen" takes the second repository's first copy.
    let (_, _, project, _, lead) = desk_routing_in(&w, &dir, &second, "ROUTE: #new -> new | repo: {repo} | why: its code is there");
    assert_eq!(item(&w, &project, "Login screen")["tree"]["slot"], 1, "{}", item(&w, &project, "Login screen"));
    // The Desk allows 4 at once; 3 more of its copies are in use.
    w.hub().desk_lands_set(&project, &json!({ "at_once": 4 })).unwrap();
    w.hub().desk_hold_copies(&repo, &[2, 3, 4]);
    ends(&w, &lead, &format!("ITEM: feature | Logout button | done when: it logs out\nROUTE: #new -> new | repo: {repo} | why: its code is there too"));
    w.advance(1000);
    w.settle();
    let it = item(&w, &project, "Logout button");
    assert_eq!(it["state"], "queued", "every copy the Desk allows is in use: {it}");
    let id = it["id"].as_str().unwrap().to_string();
    let line = |w: &World| w.hub().desk_summary(&project, "", false).0.lines().find(|l| l.starts_with(&format!("- #{id} "))).unwrap_or_default().to_string();
    assert!(line(&w).contains("(4 of 4 held"), "{}", line(&w));
    // The Desk is raised to 5: 4 of 5 held, so it starts on Cue's next tick, nobody starting it by hand.
    w.hub().desk_lands_set(&project, &json!({ "at_once": 5 })).unwrap();
    assert!(line(&w).contains("(4 of 5 held"), "{}", line(&w));
    w.hub().desk_tick_now();
    w.settle();
    let it = item(&w, &project, "Logout button");
    assert_eq!((it["state"].as_str(), it["tree"]["slot"].as_u64()), (Some("working"), Some(5)), "{it}");
    assert!(it["tree"]["path"].as_str().unwrap_or_default().starts_with(&repo), "a copy of the second repository: {it}");
}

#[test]
fn an_item_in_another_repository_gets_a_copy_at_once_while_its_desk_has_room() {
    let w = World::new();
    let dir = main_repo(&w);
    let second = second_repo(&dir);
    let repo = second.to_string_lossy().to_string();
    let (_, _, project, _, lead) = desk_routing_in(&w, &dir, &second, "ROUTE: #new -> new | repo: {repo} | why: its code is there");
    // 3 held of the Desk's 6: past the repository's own project's 3, never set, which isn't the count shown.
    w.hub().desk_lands_set(&project, &json!({ "at_once": 6 })).unwrap();
    w.hub().desk_hold_copies(&repo, &[2, 3]);
    ends(&w, &lead, &format!("ITEM: feature | Logout button | done when: it logs out\nROUTE: #new -> new | repo: {repo} | why: its code is there too"));
    w.advance(1000);
    w.settle();
    let it = item(&w, &project, "Logout button");
    assert_eq!((it["state"].as_str(), it["tree"]["slot"].as_u64()), (Some("working"), Some(4)), "{it}");
}
