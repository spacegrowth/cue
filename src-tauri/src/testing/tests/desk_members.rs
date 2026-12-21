//! A Desk's own list of sessions (desk/hub/core/desk.rs `desk_set_member`, `UseAsk`): its lead routes to those (and new); a
//! ROUTE to another session of the project puts it on the Desk at once, with Undo (#1747); an older card that asked
//! you first still works: a yes puts it on the Desk and makes the route.

use super::desk::desk;
use super::team::lead;
use crate::hosted::HostedEvent;
use crate::testing::World;
use serde_json::{json, Value};

fn ends(w: &World, sid: &str, text: &str) {
    w.hosted_says(sid, HostedEvent::TurnEnded { text: text.into(), failed: false, cost_usd: 0.0, unprompted: false });
    w.settle();
}

/// "cue-teams" (at its prompt, not on the Desk), its project, and the project's new lead (on it, as a lead is).
fn off_desk(w: &World) -> (String, String, String) {
    let h = lead(w, "hello");
    ends(w, &h, "Hi.");
    let project = w.snapshot().session(&h)["project"].as_str().unwrap().to_string();
    let r = crate::ipc::desk_set_lead_with(w.hub(), &project, None, true).unwrap();
    let d = r["sid"].as_str().unwrap().to_string();
    w.hosted_says(&d, HostedEvent::Taken { text: "hello".into() });
    ends(w, &d, "I run the Desk now.");
    (h, project, d)
}

fn members(w: &World, project: &str) -> Vec<String> {
    desk(w, project)["members"].as_array().unwrap().iter().map(|m| m.as_str().unwrap().to_string()).collect()
}

/// The Desk's sessions of any age (#921): the ones the Board leaves to it.
fn worked(w: &World, project: &str) -> Vec<String> {
    desk(w, project)["worked"].as_array().unwrap().iter().map(|m| m.as_str().unwrap().to_string()).collect()
}

fn header(w: &World, project: &str) -> Value {
    desk(w, project)["items"].as_array().unwrap().iter().find(|i| i["title"] == "Header jumps").cloned().unwrap()
}

fn sent_to(w: &World, sid: &str) -> Vec<String> {
    w.hosted.sent().into_iter().filter(|(s, _)| s == sid).map(|(_, t)| t).collect()
}

/// The lead's open cards: (id, question).
fn asks(w: &World, d: &str) -> Vec<(String, String)> {
    w.snapshot().cards_of(d).iter().map(|c| (c["id"].as_str().unwrap().to_string(), c["tool_input"]["questions"][0]["question"].as_str().unwrap_or("").to_string())).collect()
}

fn answer(w: &World, id: &str, question: &str, choice: &str) {
    w.answer(id, json!({ "behavior": "allow", "answers": { question: choice } }));
    w.settle();
}

/// A card asking you before a route to a session off the Desk, as builds before #1747 opened one and a restart keeps:
/// item `id` to cue-teams (`h`). Its (id, question).
fn asked_before(w: &World, project: &str, d: &str, h: &str, id: &str) -> (String, String) {
    let u = crate::desk::hub::core::members::UseAsk { lead: d.into(), project: project.into(), sid: h.into(), name: "cue-teams".into(), item: id.into(), to: "cue-teams".into(), after: None, why: "it made the header".into() };
    let q = "Use cue-teams for #".to_string() + id + " Header jumps? It isn't on the Desk: yes adds it, and the item goes to it.";
    w.hub().desk_ask(d, project, &q, &["Yes, add it to the Desk".to_string(), "No".to_string()], Some(&u), None);
    w.settle();
    asks(w, d).into_iter().find(|(_, q)| q.starts_with("Use cue-teams")).expect("the card")
}

/// The lead adds a session that isn't on the Desk itself (#1747): its ROUTE puts it on the Desk and routes, no card;
/// the Desk's Decisions list it, and Undo takes it back off, the lead told.
#[test]
fn a_route_to_a_session_off_the_desk_adds_it_at_once_with_undo() {
    let w = World::new();
    let (h, project, d) = off_desk(&w);
    assert_eq!(members(&w, &project), vec![d.clone()], "a lead is on its Desk; cue-teams isn't");
    ends(&w, &d, "ITEM: bug | Header jumps | done when: it stays put\nROUTE: #new -> cue-teams | why: it made the header");
    assert!(asks(&w, &d).iter().all(|(_, q)| q.is_empty()), "nothing asked: {:?}", asks(&w, &d));
    assert_eq!(members(&w, &project), vec![d.clone(), h.clone()]);
    assert!(crate::db::desk_members().contains(&(project.clone(), h.clone())), "saved");
    let it = header(&w, &project);
    assert_eq!(it["state"], "working", "{it}");
    assert_eq!(it["holder"]["name"], "cue-teams");
    assert!(sent_to(&w, &h).iter().any(|t| t.contains("Header jumps")), "routed: {:?}", sent_to(&w, &h));
    let id = it["id"].as_str().unwrap().to_string();
    let call = desk(&w, &project)["decisions"].as_array().unwrap().iter().find(|x| x["text"].as_str().is_some_and(|t| t.starts_with("Added cue-teams to the Desk for #"))).cloned().expect("listed in the Decisions");
    assert_eq!((call["item_id"].as_str(), call["undo"].as_str()), (Some(id.as_str()), Some("can")), "{call}");

    // Undo: off the Desk again, the lead told; the item stays with it.
    w.hub().desk_undo(call["id"].as_str().unwrap()).unwrap();
    w.settle();
    assert_eq!(members(&w, &project), vec![d.clone()]);
    assert!(!crate::db::desk_members().contains(&(project.clone(), h.clone())), "saved off");
    assert!(sent_to(&w, &d).iter().any(|t| t.starts_with("The user undid: Added cue-teams to the Desk")), "{:?}", sent_to(&w, &d));
    assert!(w.hub().desk_undo(call["id"].as_str().unwrap()).is_err(), "undone once");
}

/// While you're away with "Pulling in a session that isn't on the Desk" off (its default), the lead's route to one is
/// refused and the item stays put (#1851); with that rule on, the route adds it as when you're here.
#[test]
fn while_away_a_route_off_the_desk_waits_unless_the_rule_lets_the_lead_pull_it_in() {
    let w = World::new();
    let (h, project, d) = off_desk(&w);
    w.hub().desk_away_set(&project, &json!({ "on": true, "budget": null, "rules": {} })).unwrap();
    w.settle();
    ends(&w, &d, "ITEM: bug | Header jumps | done when: it stays put\nROUTE: #new -> cue-teams | why: it made the header");
    let it = header(&w, &project);
    let id = it["id"].as_str().unwrap().to_string();
    assert_eq!(it["state"], "new", "{it}");
    assert_eq!(members(&w, &project), vec![d.clone()], "not pulled in");
    let refused = format!("Refused: #{id} can't go to cue-teams: it isn't on the Desk");
    let told = sent_to(&w, &d).into_iter().chain([w.hub().desk_summary(&project, &d, false).0]).any(|t| t.contains(&refused));
    assert!(told, "the lead is told why: {:?}", sent_to(&w, &d));

    w.hub().desk_away_set(&project, &json!({ "on": true, "budget": null, "rules": { "outside": true } })).unwrap();
    w.settle();
    ends(&w, &d, &format!("ROUTE: #{id} -> cue-teams | why: it made the header"));
    assert_eq!(members(&w, &project), vec![d.clone(), h.clone()]);
    assert_eq!(header(&w, &project)["holder"]["name"], "cue-teams");
}

/// A card from before #1747 still works: yes adds the session and routes.
#[test]
fn an_older_card_asking_first_still_adds_it_and_routes_on_yes() {
    let w = World::new();
    let (h, project, d) = off_desk(&w);
    ends(&w, &d, "ITEM: bug | Header jumps | done when: it stays put");
    let id = header(&w, &project)["id"].as_str().unwrap().to_string();
    let (card, q) = asked_before(&w, &project, &d, &h, &id);
    assert!(q.contains("Header jumps") && q.contains("isn't on the Desk"), "{q}");
    answer(&w, &card, &q, "Yes, add it to the Desk");
    assert!(asks(&w, &d).is_empty());
    assert_eq!(members(&w, &project), vec![d.clone(), h.clone()]);
    assert_eq!(header(&w, &project)["holder"]["name"], "cue-teams");
    assert!(sent_to(&w, &d).iter().any(|t| t.contains("cue-teams is on the Desk now")), "the lead is told: {:?}", sent_to(&w, &d));
}

/// A yes to a route that can't be made any more (here the item was dropped meanwhile): the lead is told why, not
/// that it was routed (#248).
#[test]
fn yes_to_a_route_that_cant_be_made_now_tells_the_lead_why() {
    let w = World::new();
    let (h, project, d) = off_desk(&w);
    ends(&w, &d, "ITEM: bug | Header jumps | done when: it stays put");
    let id = header(&w, &project)["id"].as_str().unwrap().to_string();
    let (card, q) = asked_before(&w, &project, &d, &h, &id);
    w.hub().desk_item_act(&id, "drop", "").unwrap();
    w.settle();
    answer(&w, &card, &q, "Yes, add it to the Desk");
    let told = sent_to(&w, &d);
    assert!(told.iter().any(|t| t.contains(&format!("The user said yes, but Cue couldn't route #{id} to cue-teams. Refused: #{id}"))), "{told:?}");
    assert!(!told.iter().any(|t| t.contains("Cue routed")), "{told:?}");
    assert!(!sent_to(&w, &h).iter().any(|t| t.contains("Header jumps")), "nothing sent");
}

#[test]
fn a_refused_route_said_while_the_lead_asks_you_something_comes_in_its_next_desk_block() {
    let w = World::new();
    let (h, project, d) = off_desk(&w);
    // A card in the lead's name is up (one from before #1747); the route said meanwhile is refused.
    ends(&w, &d, "ITEM: bug | Header jumps | done when: it stays put");
    let id = header(&w, &project)["id"].as_str().unwrap().to_string();
    asked_before(&w, &project, &d, &h, &id);
    let before = sent_to(&w, &d).len();
    ends(&w, &d, "ROUTE: #99 -> cue-teams");
    assert_eq!(asks(&w, &d).len(), 1);
    assert_eq!(sent_to(&w, &d).len(), before, "it can't be sent while the card is up: {:?}", sent_to(&w, &d));
    let (block, failed) = w.hub().desk_summary(&project, &d, false);
    assert!(block.contains("Refused: #99 isn't an open item on this Desk."), "{block}");
    // Told once it reaches the lead: gone from the next block.
    w.hub().desk_told(&failed);
    assert!(!w.hub().desk_summary(&project, &d, false).0.contains("Refused: #99"));
}

#[test]
fn no_leaves_the_item_and_the_desk_as_they_were() {
    let w = World::new();
    let (h, project, d) = off_desk(&w);
    ends(&w, &d, "ITEM: bug | Header jumps");
    let id = header(&w, &project)["id"].as_str().unwrap().to_string();
    let (card, q) = asked_before(&w, &project, &d, &h, &id);
    answer(&w, &card, &q, "No");
    assert_eq!(header(&w, &project)["state"], "new");
    assert!(!members(&w, &project).contains(&h));
    assert!(sent_to(&w, &d).iter().any(|t| t.contains("The answer: No") && t.contains("stays as it was")), "{:?}", sent_to(&w, &d));
}

#[test]
fn the_lead_sees_only_the_desks_sessions_as_routes() {
    let w = World::new();
    let (h, project, d) = off_desk(&w);
    let id: String = h.chars().take(8).collect();
    let block = w.hub().desk_summary(&project, &d, false).0;
    assert!(block.contains("No Desk sessions available."), "{block}");
    assert!(!block.contains(&format!("sid:{id}")), "{block}");

    w.hub().desk_set_member(&project, &h, true).unwrap();
    let block = w.hub().desk_summary(&project, &d, false).0;
    // On the Desk with no item: on the one Older line (#363).
    let (_, on) = block.split_once(&format!("{}\n", crate::desk::hub::lead::run::ROUTES_HEADING)).unwrap();
    assert!(on.contains(&format!("Older, idle with no recent item:\n- cue-teams (sid:{id}, idle)")), "{on}");
    assert!(!block.contains("Off the Desk"), "{block}");
}

#[test]
fn you_add_and_remove_sessions_and_one_you_give_an_item_joins() {
    let mut w = World::new();
    let (h, project, d) = off_desk(&w);
    assert_eq!(w.hub().desk_set_member("elsewhere", &h, true).unwrap_err(), "that session isn't of elsewhere");
    w.hub().desk_set_member(&project, &h, true).unwrap();
    w.hub().desk_set_member(&project, &h, true).unwrap();
    assert_eq!(members(&w, &project), vec![d.clone(), h.clone()], "once");
    w.hub().desk_set_member(&project, &h, false).unwrap();
    assert_eq!(members(&w, &project), vec![d.clone()]);
    assert!(!crate::db::desk_members().contains(&(project.clone(), h.clone())), "dropped from the saved list too");
    // Taken off by you: not the Desk's at all, so it's back on the Board (#921).
    assert!(!worked(&w, &project).contains(&h), "{:?}", worked(&w, &project));
    assert!(!crate::db::desk_worked().contains(&(project.clone(), h.clone())), "nor saved as the Desk's");

    // Given an item ("Give to…"), it's on the Desk from then.
    let it = w.hub().desk_add(&project, "bug", "Header jumps", "", None).unwrap();
    w.hub().desk_give(&it.id, &h).unwrap();
    assert_eq!(members(&w, &project), vec![d.clone(), h.clone()]);
    assert!(w.hub().desk_set_member(&project, &h, false).unwrap_err().contains("work history"));
    assert!(desk(&w, &project)["work_history"].as_array().unwrap().iter().any(|sid| sid == h.as_str()));
    let reassigned = w.hub().desk_give(&it.id, &d).unwrap();
    assert_eq!(reassigned.holder.unwrap().to(), d.as_str());
    w.relaunch();
    assert!(desk(&w, &project)["work_history"].as_array().unwrap().iter().any(|sid| sid == h.as_str()));
    assert!(w.hub().desk_set_member(&project, &h, false).unwrap_err().contains("work history"));
}

#[test]
fn removing_the_dispatcher_keeps_its_session_and_persists() {
    let mut w = World::new();
    let (_, project, lead) = off_desk(&w);
    w.hub().desk_add(&project, "task", "Keep this item", "", None).unwrap();
    w.hub().desk_set_member(&project, &lead, false).unwrap();
    let d = desk(&w, &project);
    assert!(d["lead"].is_null());
    assert!(!d["members"].as_array().unwrap().iter().any(|sid| sid == lead.as_str()));
    assert!(w.hub().session_origin(&lead).is_some());
    w.relaunch();
    assert!(desk(&w, &project)["lead"].is_null());
}

fn with_work(w: &World, project: &str) -> Vec<String> {
    desk(w, project)["with_work"].as_array().unwrap().iter().map(|m| m.as_str().unwrap().to_string()).collect()
}

/// Only the sessions with work show (#363): an idle one with no item is "older" (the lead's routes say it on one
/// line), one holding an item shows. One idle a day with no item stays while it's live (#485: the Desk offers to close
/// it); closed, it comes off the Desk a day later without asking.
#[test]
fn a_desk_shows_sessions_with_work_and_takes_off_one_closed_a_day() {
    let w = World::new();
    let (h, project, d) = off_desk(&w);
    w.hub().desk_set_member(&project, &h, true).unwrap();
    assert_eq!(with_work(&w, &project), vec![d.clone()], "cue-teams has no item: older");
    let routes = w.hub().desk_summary(&project, &d, false).0;
    assert!(routes.contains("Older, idle with no recent item:\n- cue-teams (sid:"), "{routes}");
    assert!(!routes.split("Older, idle").next().unwrap().contains("- cue-teams (sid:"), "only under Older: {routes}");

    // Idle under a day: it stays on the Desk.
    w.advance(23 * 60 * 60_000);
    w.hub().desk_retire_idle();
    assert_eq!(members(&w, &project), vec![d.clone(), h.clone()]);

    // Given an item, it has work: a line of its own, and it stays however long it holds it.
    ends(&w, &d, "ITEM: bug | Header jumps | done when: it stays put\nROUTE: #new -> cue-teams | why: it made the header");
    assert!(with_work(&w, &project).contains(&h));
    let routes = w.hub().desk_summary(&project, &d, false).0;
    assert!(routes.contains("- cue-teams (sid:") && !routes.contains("Older,"), "{routes}");
    ends(&w, &h, "Still on it.");
    w.advance(2 * 24 * 60 * 60_000);
    w.hub().desk_retire_idle();
    assert!(members(&w, &project).contains(&h), "it holds an open item");

    // Its item gone and a day idle: off the Desk, saved, with no card asking you.
    let id = header(&w, &project)["id"].as_str().unwrap().to_string();
    w.hub().desk_item_act(&id, "drop", "").unwrap();
    w.settle();
    w.hub().desk_retire_idle();
    assert!(members(&w, &project).contains(&h), "live, idle over a day, no item: it stays, offered to be closed");
    // Closed: a day later it comes off.
    w.hub().mark_state(&w.hub().session_origin(&h).unwrap(), "stopped");
    w.settle();
    w.hub().desk_retire_idle();
    assert!(members(&w, &project).contains(&h), "closed under a day ago");
    w.advance(24 * 60 * 60_000);
    w.hub().desk_retire_idle();
    assert!(!members(&w, &project).contains(&h), "closed over a day, no item");
    assert!(!crate::db::desk_members().contains(&(project.clone(), h.clone())), "saved");
    // Still the Desk's session (#921): the Board leaves it to the Desk, now and after a restart.
    assert!(worked(&w, &project).contains(&h), "it worked for the Desk");
    assert!(crate::db::desk_worked().contains(&(project.clone(), h.clone())), "kept saved");
    assert!(members(&w, &project).contains(&d), "the lead stays");
    assert!(!asks(&w, &d).iter().any(|(_, q)| q.contains("cue-teams")), "no card asks about it: {:?}", asks(&w, &d));
}

/// A Desk with hundreds of old idle sessions (#1378): its block and the routes "Route it now" carries list the latest
/// few and count the rest, so they stay short; SHOW: desk tells the lead them all.
#[test]
fn a_desk_with_300_old_sessions_keeps_its_block_short() {
    let w = World::new();
    let (h, project, d) = off_desk(&w);
    w.hub().desk_set_member(&project, &h, true).unwrap();
    for i in 0..299 {
        super::desk::second(&w, &format!("old-{i}"));
    }
    let block = w.hub().desk_summary(&project, &d, false).0;
    let (_, routes) = block.split_once("Older, idle with no recent item:\n").expect(&block);
    assert_eq!(routes.lines().take_while(|l| l.starts_with("- ")).count(), 5, "{routes}");
    assert!(routes.contains("Also 295 older idle sessions: not listed (SHOW: desk lists them all)."), "{routes}");
    assert!(block.len() < 8 * 1024, "{} bytes", block.len());
    let mut notice = String::new();
    w.hub().read(|st| crate::desk::hub::lead::run::summary_routes(st, &project, &d, &mut notice, crate::clock::now_ms()));
    assert!(notice.len() < 2 * 1024, "{notice}");

    ends(&w, &d, "SHOW: desk");
    let head = "All 300 older sessions, idle with no recent item, as you asked:\n";
    let told = sent_to(&w, &d).into_iter().rev().find(|t| t.contains(head)).expect("the whole list");
    let (_, all) = told.split_once(head).unwrap();
    assert_eq!(all.lines().take_while(|l| l.starts_with("- ")).count(), 300, "{told}");
}

/// A session on the Desk at work in another folder (an item routed with repo:, so its project is that folder's) is
/// still one of the Desk's (#1820): the lead's routes list it at work, not "No Desk sessions available".
#[test]
fn a_desk_session_in_another_folder_is_among_its_routes() {
    let w = World::new();
    let (_, project, d) = off_desk(&w);
    w.session("pb-one").in_project("other-repo").started().prompt("Build the list").named("pb-one");
    // On the Desk as an item routed with repo: leaves it (a give checks the project, so it's put there directly).
    w.hub().write(|st| st.desk.join(&project, "pb-one"));
    w.settle();
    assert!(members(&w, &project).contains(&"pb-one".to_string()), "{:?}", members(&w, &project));
    let block = w.hub().desk_summary(&project, &d, false).0;
    assert!(!block.contains("No Desk sessions available."), "{block}");
    let (_, on) = block.split_once(&format!("{}\n", crate::desk::hub::lead::run::ROUTES_HEADING)).unwrap();
    assert!(on.starts_with("- pb-one (sid:pb-one"), "{on}");
}
