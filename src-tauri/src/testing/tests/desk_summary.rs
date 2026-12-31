//! What an item's chat opens with (#2088): the lead's plain description (ABOUT), its holder's plan (PLAN, earlier ones
//! kept), the words Cue opened each of its sessions with, and each time it was sent back or moved.

use super::desk::{desk, ends, holder, item, new_lead, second, sent_to};
use crate::desk::parse::{lines, Line};
use crate::testing::World;
use serde_json::Value;

#[test]
fn about_and_plan_lines_are_read() {
    assert_eq!(
        lines("ABOUT: #12 | The header jumps when you scroll. It will stay put.\nPLAN: #12 | Pin the header. Scroll and look.\nPLAN: #13 the words | with a bar\nABOUT: 14 | no hash\nPLAN: #<id> | <words>\nPLAN: #15 |"),
        vec![
            Line::About { id: "12".into(), text: "The header jumps when you scroll. It will stay put.".into() },
            Line::Plan { id: "12".into(), text: "Pin the header. Scroll and look.".into() },
            Line::Plan { id: "13".into(), text: "the words | with a bar".into() },
        ]
    );
    let Line::Item { title, about, .. } = lines("ITEM: bug | About the header | about: It jumps. It won't. | done when: it builds").remove(0) else { panic!() };
    assert_eq!((title.as_str(), about.as_str()), ("About the header", "It jumps. It won't."));
    // A holder's PLAN isn't one of the lead's lines: in a quote it isn't answered as skipped.
    assert!(crate::desk::parse::blocked_lines("> PLAN: #12 | Pin it.").is_empty());
}

#[test]
fn the_brief_carries_the_about_and_asks_for_a_plan() {
    let it = crate::desk::DeskItem { id: "7".into(), kind: "bug".into(), title: "Header jumps".into(), see: "it stays put".into(), ..Default::default() };
    let it = crate::desk::DeskItem { summary: crate::desk::summary::Summary { about: "It jumps on scroll. It will stay put.".into(), ..Default::default() }, ..it };
    let told = crate::desk::handed_words(&it, "", "");
    assert!(told.starts_with("Desk item #7 (bug): Header jumps\nAbout: It jumps on scroll. It will stay put.\nYou'll see: it stays put"), "{told}");
    let marker = told.find(&crate::desk::brief_marker("7")).unwrap();
    let after = &told[marker..];
    let next = &after[after.find('\n').unwrap() + 1..];
    assert!(next.starts_with("Soon after you start, write PLAN: #7 | <two to four plain sentences: what you'll change and how you'll check it"), "{told}");
    // None given: no About line, the plan asked all the same.
    let bare = crate::desk::DeskItem { summary: Default::default(), ..it.clone() };
    let told = crate::desk::handed_words(&bare, "", "");
    assert!(!told.contains("\nAbout:") && told.contains("PLAN: #7 |"), "{told}");
    // The lead hears it with the item.
    assert!(crate::desk::new_item_words(&it).contains(" | about: It jumps on scroll. It will stay put."));
    let tail = crate::desk::new_items_tail(&[&bare]);
    assert!(tail.contains("ABOUT: #<id> | <two or three plain sentences"), "{tail}");
    assert!(!crate::desk::new_items_tail(&[&it]).contains("ABOUT:"), "asked only for one missing it");
}

fn routed(w: &World) -> (String, String, String, String) {
    let (h, project) = holder(w);
    let l = new_lead(w, &project);
    ends(w, &l, "ITEM: bug | Header jumps | about: The header jumps when you scroll. It will stay put. | done when: it builds\nROUTE: #new -> cue-teams | why: it knows the header");
    let id = item(&desk(w, &project), "Header jumps")["id"].as_str().unwrap().to_string();
    (h, l, project, id)
}

fn shown(w: &World, project: &str) -> Value {
    item(&desk(w, project), "Header jumps").clone()
}

#[test]
fn the_leads_about_is_kept_and_goes_in_the_brief_which_is_kept_too() {
    let w = World::new();
    let (h, l, project, id) = routed(&w);
    let it = shown(&w, &project);
    assert_eq!(it["about"], "The header jumps when you scroll. It will stay put.");
    let brief = sent_to(&w, &h).into_iter().find(|t| t.contains(&crate::desk::brief_marker(&id))).unwrap();
    assert!(brief.contains("\nAbout: The header jumps when you scroll. It will stay put.\n"), "{brief}");
    // Kept as sent, to whom, when.
    let briefs = it["briefs"].as_array().unwrap();
    assert_eq!(briefs.len(), 1, "{it}");
    assert_eq!((briefs[0]["to"].as_str(), briefs[0]["text"].as_str()), (Some("cue-teams"), Some(brief.as_str())));
    assert!(briefs[0]["at"].as_u64().unwrap() > 0);
    // A newer ABOUT replaces it; a session's isn't the lead's.
    ends(&w, &l, &format!("ABOUT: #{id} | Scrolling moves the header. It won't any more."));
    assert_eq!(shown(&w, &project)["about"], "Scrolling moves the header. It won't any more.");
    ends(&w, &h, &format!("ABOUT: #{id} | My own words."));
    assert_eq!(shown(&w, &project)["about"], "Scrolling moves the header. It won't any more.");
}

#[test]
fn its_holders_plan_is_kept_and_a_new_one_keeps_the_old() {
    let w = World::new();
    let (h, l, project, id) = routed(&w);
    let other = second(&w, "spare");
    ends(&w, &h, &format!("On it.\nPLAN: #{id} | Keep the header where it is while the page scrolls. Scroll a long page and look."));
    let it = shown(&w, &project);
    assert_eq!((it["plan"].as_str(), it["plan_by"].as_str()), (Some("Keep the header where it is while the page scrolls. Scroll a long page and look."), Some("cue-teams")), "{it}");
    assert!(it["plan_at"].as_u64().unwrap() > 0);
    assert!(it.get("plans_was").is_none(), "none earlier");
    // Only its holder's counts.
    ends(&w, &l, &format!("PLAN: #{id} | The lead's plan."));
    ends(&w, &other, &format!("PLAN: #{id} | Another session's plan."));
    assert_eq!(shown(&w, &project)["plan_by"], "cue-teams");
    w.advance(1000);
    ends(&w, &h, &format!("PLAN: #{id} | Pin the header instead. Look at it on a long page."));
    let it = shown(&w, &project);
    assert_eq!(it["plan"], "Pin the header instead. Look at it on a long page.");
    let was = it["plans_was"].as_array().unwrap();
    assert_eq!(was.len(), 1);
    assert_eq!((was[0]["text"].as_str(), was[0]["by"].as_str()), (Some("Keep the header where it is while the page scrolls. Scroll a long page and look."), Some("cue-teams")));
    assert!(was[0]["at"].as_u64().unwrap() < it["plan_at"].as_u64().unwrap());
}

#[test]
fn a_move_to_another_session_is_kept_with_why_and_its_new_brief() {
    let w = World::new();
    let (h, l, project, id) = routed(&w);
    second(&w, "spare");
    ends(&w, &h, &format!("PLAN: #{id} | Keep the header still."));
    ends(&w, &l, &format!("ROUTE: #{id} -> spare | why: spare knows the scroll code"));
    let it = shown(&w, &project);
    // The plan was the old holder's: kept as an earlier plan, so the new session's top asks for its own.
    assert!(it.get("plan").is_none(), "{it}");
    assert_eq!((it["plans_was"][0]["text"].as_str(), it["plans_was"][0]["by"].as_str()), (Some("Keep the header still."), Some("cue-teams")), "{it}");
    let moves = it["moves"].as_array().unwrap();
    assert_eq!(moves.len(), 1, "{it}");
    let m = &moves[0];
    assert_eq!((m["kind"].as_str(), m["from"].as_str(), m["to"].as_str(), m["why"].as_str()), (Some("moved"), Some("cue-teams"), Some("spare"), Some("spare knows the scroll code")), "{it}");
    let to: Vec<&str> = it["briefs"].as_array().unwrap().iter().filter_map(|b| b["to"].as_str()).collect();
    assert_eq!(to, vec!["cue-teams", "spare"], "{it}");
}

#[test]
fn a_send_back_is_kept_with_your_words() {
    let w = World::new();
    let (_, project, id) = super::desk_commit::ready(&w);
    w.hub().desk_item_act(&id, "send_back", "It still jumps on a slow scroll").unwrap();
    w.settle();
    let it = super::desk_commit::item(&w, &project, "Header jumps");
    let m = it["moves"].as_array().unwrap().last().unwrap().clone();
    assert_eq!((m["kind"].as_str(), m["from"].as_str(), m["to"].as_str(), m["why"].as_str()), (Some("sent_back"), Some("cue-teams"), Some("cue-teams"), Some("It still jumps on a slow scroll")), "{it}");
}

#[test]
fn the_leads_send_back_to_the_same_session_is_kept_once() {
    let w = World::new();
    let (_, project, id) = super::desk_commit::ready(&w);
    let l = new_lead(&w, &project);
    ends(&w, &l, &format!("ROUTE: #{id} -> cue-teams | why: the shadow is still there"));
    let it = super::desk_commit::item(&w, &project, "Header jumps");
    let backs: Vec<&Value> = it["moves"].as_array().map(|m| m.iter().filter(|m| m["kind"] == "sent_back").collect()).unwrap_or_default();
    assert_eq!(backs.len(), 1, "{it}");
    assert_eq!((backs[0]["from"].as_str(), backs[0]["to"].as_str(), backs[0]["why"].as_str()), (Some("cue-teams"), Some("cue-teams"), Some("the shadow is still there")), "{it}");
}

#[test]
fn a_send_back_to_a_fresh_session_names_it_once_its_brief_goes() {
    let w = World::new();
    let (_, project, id) = super::desk_commit::ready(&w);
    let h = super::desk_commit::item(&w, &project, "Header jumps")["holder"]["sid"].as_str().unwrap().to_string();
    w.hub().forget(&h);
    w.settle();
    crate::db::delete_session(&h);
    w.hub().desk_item_act(&id, "send_back", "The shadow is gone too").unwrap();
    w.settle();
    let it = super::desk_commit::item(&w, &project, "Header jumps");
    let fresh = it["holder"]["name"].as_str().unwrap().to_string();
    assert!(!fresh.is_empty() && fresh != "cue-teams", "{it}");
    let m = it["moves"].as_array().unwrap().last().unwrap().clone();
    assert_eq!((m["kind"].as_str(), m["from"].as_str(), m["to"].as_str(), m["why"].as_str()), (Some("sent_back"), Some("cue-teams"), Some(fresh.as_str()), Some("The shadow is gone too")), "{it}");
    let last = it["briefs"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(last["to"].as_str(), Some(fresh.as_str()), "{it}");
    assert!(last["text"].as_str().unwrap().contains(&crate::desk::brief_marker(&id)));
}
