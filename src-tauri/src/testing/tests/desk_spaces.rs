//! Independent Desks sharing a workspace, including saved project-keyed Desks.

use super::desk::desk;
use crate::hosted::HostedEvent;
use crate::testing::World;

fn start(w: &World, name: &str) -> (String, String) {
    let r = crate::ipc::desk_start_named(w.hub(), &w.home().to_string_lossy(), true, Some(name)).unwrap();
    (r["id"].as_str().unwrap().into(), r["sid"].as_str().unwrap().into())
}

fn ends(w: &World, sid: &str, text: &str) {
    w.hosted_says(sid, HostedEvent::TurnEnded { text: text.into(), failed: false, cost_usd: 0.0, unprompted: false });
    w.settle();
}

#[test]
fn separate_desks_share_a_folder_and_keep_their_data_after_relaunch() {
    let mut w = World::new();
    let project = crate::model::project_at(&w.home().to_string_lossy(), "");
    let legacy = w.hub().desk_add(&project, "task", "Existing work", "", None).unwrap();
    let (a, lead_a) = start(&w, "Feature A");
    let (b, lead_b) = start(&w, "Feature B");
    assert_ne!(a, b);
    assert_ne!(lead_a, lead_b);
    let one = w.hub().desk_add(&a, "bug", "Only A", "", None).unwrap();
    let two = w.hub().desk_add(&b, "task", "Only B", "", None).unwrap();
    w.hub().desk_rename(&a, "Alice's feature").unwrap();
    w.relaunch();
    let da = desk(&w, &a);
    let db = desk(&w, &b);
    assert_eq!(da["name"], "Alice's feature");
    assert_eq!(db["name"], "Feature B");
    assert_eq!(da["workspace_project"], project);
    assert_eq!(db["folder"], da["folder"]);
    assert_eq!(da["lead"]["sid"], lead_a);
    assert_eq!(db["lead"]["sid"], lead_b);
    assert_eq!(da["items"][0]["id"], one.id);
    assert_eq!(db["items"][0]["id"], two.id);
    assert_eq!(desk(&w, &project)["items"][0]["id"], legacy.id);
    assert!(crate::config::load()["project"]["names"].is_null());
}

#[test]
fn routes_and_new_items_stay_with_their_desk() {
    let w = World::new();
    let (a, lead_a) = start(&w, "Feature A");
    let (b, lead_b) = start(&w, "Feature B");
    ends(&w, &lead_a, "ITEM: task | Only A");
    ends(&w, &lead_b, "ITEM: task | Only B");
    let da = desk(&w, &a);
    let db = desk(&w, &b);
    let item_a = da["items"][0]["id"].as_str().unwrap();
    let item_b = db["items"][0]["id"].as_str().unwrap();
    let summary = w.hub().desk_summary(&a, &lead_a, false).0;
    assert!(summary.contains("Only A"));
    assert!(!summary.contains("Only B"));
    let starts = w.hosted.launched().len();
    ends(&w, &lead_a, &format!("ROUTE: #{item_b} -> new | why: wrong desk\nDONE: #{item_b}"));
    assert_eq!(w.hosted.launched().len(), starts);
    assert_eq!(desk(&w, &b)["items"][0]["state"], "new");
    assert!(w.hub().desk_give(item_a, &lead_b).is_err());
    let worker = super::team::lead(&w, "hello");
    ends(&w, &worker, "Hi.");
    w.hub().desk_give(item_a, &worker).unwrap();
    ends(&w, &worker, "ITEM: bug | Separate discovery | why: independent problem");
    assert_eq!(desk(&w, &a)["items"].as_array().unwrap().len(), 2);
    assert_eq!(desk(&w, &b)["items"].as_array().unwrap().len(), 1);
    w.hub().desk_set_member(&b, &worker, true).unwrap();
    ends(&w, &worker, "ITEM: bug | Ambiguous discovery | why: independent problem");
    assert_eq!(desk(&w, &a)["items"].as_array().unwrap().len(), 2);
    assert_eq!(desk(&w, &b)["items"].as_array().unwrap().len(), 1);
}

#[test]
fn a_new_folder_needs_no_prior_session_and_repeated_names_are_independent() {
    let w = World::new();
    let folder = w.home().join("new-folder");
    std::fs::create_dir(&folder).unwrap();
    let a = crate::ipc::desk_start_named(w.hub(), &folder.to_string_lossy(), true, Some("Feature")).unwrap();
    let b = crate::ipc::desk_start_named(w.hub(), &folder.to_string_lossy(), true, Some("Feature")).unwrap();
    assert_ne!(a["id"], b["id"]);
    assert_eq!(w.hosted.launched().last().unwrap().cwd, std::fs::canonicalize(folder).unwrap().to_string_lossy());
}

#[test]
fn handoff_keeps_the_named_desk_and_its_memberships() {
    let w = World::new();
    let (a, lead_a) = start(&w, "Feature A");
    let (b, lead_b) = start(&w, "Feature B");
    let next = super::team::lead(&w, "hello");
    ends(&w, &next, "Hi.");
    let item = w.hub().desk_add(&a, "bug", "Fix the header", "Header fits", None).unwrap();
    w.hub().desk_carry(&lead_a, &next, "successor");
    assert_eq!(desk(&w, &a)["lead"]["sid"], next);
    assert_eq!(desk(&w, &b)["lead"]["sid"], lead_b);
    assert!(desk(&w, &a)["members"].as_array().unwrap().iter().any(|sid| sid == &next));
    assert!(!desk(&w, &b)["members"].as_array().unwrap().iter().any(|sid| sid == &next));

    let lead = desk(&w, &a)["lead"]["name"].as_str().unwrap().to_string();
    let (_, message) = w.hosted.sent().into_iter().find(|(sid, text)| {
        sid == &next && text.contains("now runs Feature A's Desk.")
    }).expect("the successor receives the handoff");
    assert_eq!(message.split_once("</desk>\n\n").unwrap().1, format!("{lead} now runs Feature A's Desk. Please route Fix the header."));
    let (_, summary) = message.split_once(">\n").unwrap();
    assert!(summary.starts_with(&format!("Desk lead: {lead} (you)\nHow work lands now (yours: LANDS: to change): ")) && summary.contains(" · at once: 3\nLimits (yours: LANDS: limit <name> -> <n>): no new session on a machine under 10 GB free; a queued item waits 20 min for its busy session, then goes to new; a session of 200k+ whose cache ran out (cold) takes no new work; 12 sessions idle at most; a holder silent for 20 min is stuck; finishing still for 15 min with no step running is stuck; a check or after-landing step stops after 15 min; a run's steps stop after 30 min in all; the full test run waits up to 30 min for quiet; a full run on another machine gets 90 min, then runs here; shared build caches over 30 GB are cleared; or any size under 20 GB free.\nNew sessions start on: Claude Code's own pick (the Desk's default; name another on a route to new with | model: <name>). Claude Code's models here: fable, opus, sonnet, haiku.\nHow you write: Short + full.\n\nNeeds routing:\n"), "{message}");
    assert!(summary.lines().nth(7).unwrap().contains(&format!("#{} bug: Fix the header | new | done when: Header fits", item.id)), "{message}");
}

#[test]
fn one_session_cannot_be_selected_as_two_desks_lead_at_once() {
    let w = World::new();
    let (a, _) = start(&w, "Feature A");
    let (b, _) = start(&w, "Feature B");
    let worker = super::team::lead(&w, "hello");
    ends(&w, &worker, "Hi.");
    w.hub().desk_claim_start(&a).unwrap();
    let claim = crate::ipc::DeskStart::new(w.hub(), &a);
    w.hub().desk_claim_lead(&a, &worker).unwrap();
    assert!(crate::ipc::desk_set_lead_with(w.hub(), &b, Some(&worker), true).is_err());
    drop(claim);
    assert!(crate::ipc::desk_set_lead_with(w.hub(), &b, Some(&worker), true).is_ok());
    assert!(crate::ipc::desk_set_lead_with(w.hub(), &a, Some(&worker), true).is_err());
}

#[test]
fn codex_desk_starts_a_codex_lead_and_worker() {
    let w = World::new();
    let r = crate::ipc::desk_start_with_agent(w.hub(), &w.home().to_string_lossy(), true, Some("Codex desk"), crate::hosted::Agent::Codex).unwrap();
    let id = r["id"].as_str().unwrap();
    let lead = r["sid"].as_str().unwrap();
    assert_eq!(w.hosted.launched().last().unwrap().agent, crate::hosted::Agent::Codex);
    let started = desk(&w, id);
    assert_eq!(started["lead"]["sid"], lead);
    assert_eq!(started["lead"]["state"], "live");
    assert_eq!(started["members"].as_array().unwrap().len(), 1, "the provisional ID is removed");
    assert_eq!(started["members"][0], lead);
    assert!(w.hosted.sent().iter().any(|(sid, text)| sid == lead && text.contains(crate::desk::LEAD_SKILL)));
    ends(&w, lead, "ITEM: task | Work");
    let d = desk(&w, id);
    assert_eq!(d["items"][0]["from"], "Codex desk-lead");
    let item = d["items"][0]["id"].as_str().unwrap();
    ends(&w, lead, &format!("ROUTE: #{item} -> new | why: do the work"));
    assert_eq!(w.hosted.launched().last().unwrap().agent, crate::hosted::Agent::Codex);
}

#[test]
fn deleting_a_desk_keeps_sessions_and_other_desks_after_relaunch() {
    let mut w = World::new();
    let (a, lead_a) = start(&w, "Delete me");
    let (b, lead_b) = start(&w, "Keep me");
    w.hub().desk_add(&a, "task", "Discarded", "", None).unwrap();
    w.hub().desk_add(&b, "task", "Kept", "", None).unwrap();
    w.hub().desk_set_member(&b, &lead_a, true).unwrap();
    w.hub().desk_delete(&a).unwrap();
    assert!(w.hub().session_origin(&lead_a).is_some());
    assert!(w.hub().session_origin(&lead_b).is_some());
    assert!(w.hub().desk_delete(&a).is_err());
    w.relaunch();
    let b_desk = desk(&w, &b);
    assert_eq!(b_desk["items"][0]["title"], "Kept");
    assert!(b_desk["members"].as_array().unwrap().iter().any(|sid| sid == &lead_a));
    assert!(!crate::db::desk_spaces().iter().any(|d| d.id == a));
    assert!(!crate::db::desk_load(crate::clock::now_ms()).0.iter().any(|i| i.project == a));
}

#[test]
fn deleting_a_desk_only_selects_its_unshared_sessions_for_closing() {
    let w = World::new();
    let (a, lead_a) = start(&w, "First");
    let (b, lead_b) = start(&w, "Second");
    let worker = super::team::lead(&w, "hello");
    w.hub().desk_set_member(&a, &worker, true).unwrap();
    w.hub().desk_set_member(&b, &worker, true).unwrap();
    let selected = vec![lead_a.clone(), worker.clone(), lead_b.clone(), "unknown".into()];
    assert_eq!(w.hub().desk_delete_selected(&a, &selected).unwrap(), vec![lead_a]);
    assert!(w.hub().desk_session_shared(&worker));
    assert!(w.hub().session_origin(&worker).is_some());
}

#[test]
fn closing_a_desk_closes_its_sessions_at_a_safe_point_keeps_everything_and_a_new_desk_opens_it_again() {
    let mut w = World::new();
    let (a, lead_a) = start(&w, "Close me");
    let (b, lead_b) = start(&w, "Stay open");
    ends(&w, &lead_a, "Running it.");
    ends(&w, &lead_b, "Running it.");
    let kept = w.hub().desk_add(&a, "task", "Kept on a closed Desk", "", None).unwrap();
    // One session at work on the Desk, one idle on it, one shared with the Desk that stays open.
    let busy = super::team::lead(&w, "working on it");
    let idle = super::team::lead(&w, "hello");
    ends(&w, &idle, "Done for now.");
    let shared = super::team::lead(&w, "shared");
    ends(&w, &shared, "Done.");
    for sid in [&busy, &idle, &shared] {
        w.hub().desk_set_member(&a, sid, true).unwrap();
    }
    w.hub().desk_set_member(&b, &shared, true).unwrap();

    let left = w.hub().desk_close(&a).unwrap();
    w.settle();
    assert_eq!(left, vec![busy.clone()], "only the one at work waits for its safe point");
    assert!(w.hub().session_origin(&lead_a).is_none(), "its lead closed");
    assert!(w.hub().session_origin(&idle).is_none(), "an idle session on it closed");
    assert!(w.hub().session_origin(&busy).is_some(), "one at work isn't cut off");
    assert!(w.hub().session_origin(&shared).is_some(), "a session another open Desk has stays");
    assert!(w.hub().session_origin(&lead_b).is_some(), "the other Desk's lead stays");
    let d = desk(&w, &a);
    assert_eq!(d["closed"], true);
    assert!(d["closed_at"].as_u64().unwrap() > 0, "when it closed, for All Desks' order");
    assert_eq!(d["items"][0]["id"], kept.id, "its items stay");
    assert_eq!(desk(&w, &b)["closed"], false);
    // Nothing wakes its lead while it's closed.
    assert!(crate::ipc::desk_send_with(w.hub(), &a, "anything").is_err());

    // Its turn over, the session at work closes at Cue's next try.
    ends(&w, &busy, "Stopped where I was.");
    w.advance(crate::desk::hub::core::close::CLOSE_AGAIN_MS);
    assert!(w.hub().session_origin(&busy).is_none(), "closed once its turn ended");

    // Kept across a restart; a New Desk on its folder is a new Desk (#1183), and Reopen brings it back, the same Desk
    // with its items and its name.
    w.relaunch();
    assert_eq!(desk(&w, &a)["closed"], true);
    let (fresh, _) = start(&w, "Close me");
    assert_ne!(fresh, a, "a New Desk never reuses the closed one");
    assert_eq!(desk(&w, &a)["closed"], true, "and leaves it closed");
    let r = crate::desk::hub::lead::desk_reopen_closed(w.hub(), &a, true, crate::hosted::Agent::Claude).unwrap();
    assert_eq!(r["id"], a.as_str());
    let d = desk(&w, &a);
    assert_eq!(d["closed"], false);
    assert_eq!(d["paused"]["on"], false);
    assert_eq!(d["items"][0]["id"], kept.id);
    assert_eq!(d["name"], "Close me");
    // An open Desk isn't "reopened".
    assert!(crate::desk::hub::lead::desk_reopen_closed(w.hub(), &a, true, crate::hosted::Agent::Claude).is_err());
}

/// #1218: a closed Desk's lead resumed from anywhere (the Board, Parked, History) opens its Desk again: no longer closed
/// or paused, its lead live and its items kept, so your words reach it; closing it again still works.
#[test]
fn a_closed_desks_lead_resumed_from_anywhere_opens_the_desk_again() {
    let w = World::new();
    let (a, lead_a) = start(&w, "Close then reopen");
    ends(&w, &lead_a, "Running it.");
    let kept = w.hub().desk_add(&a, "task", "Kept while closed", "", None).unwrap();
    w.hub().desk_close(&a).unwrap();
    w.settle();
    assert!(w.hub().session_origin(&lead_a).is_none(), "its lead closed");
    assert_eq!(desk(&w, &a)["closed"], true);

    let p = crate::ipc::closed_record(w.hub(), &lead_a).unwrap();
    crate::ipc::resume_record(w.hub(), p, "").unwrap();
    w.settle();
    let d = desk(&w, &a);
    assert_eq!(d["closed"], false, "resuming its lead opened the Desk");
    assert!(!crate::desk::hub::away::pause::is_paused(&a), "and lifted the pause closing put on it");
    assert_eq!(d["lead"]["sid"], lead_a.as_str());
    assert_eq!(d["lead"]["state"], "live");
    assert_eq!(d["items"][0]["id"], kept.id, "its items as they were");
    assert!(crate::ipc::desk_send_with(w.hub(), &a, "carry on").is_ok(), "your words reach its lead again");

    // The closing that was still trying never closes the resumed lead.
    w.advance(crate::desk::hub::core::close::CLOSE_AGAIN_MS * 2);
    assert!(w.hub().session_origin(&lead_a).is_some());

    // Closed again, and opened again by Open Desk again (the window's desk_reopen): the same Desk each time.
    ends(&w, &lead_a, "Done.");
    w.hub().desk_close(&a).unwrap();
    w.settle();
    assert_eq!(desk(&w, &a)["closed"], true);
    crate::desk::hub::lead::desk_reopen_closed(w.hub(), &a, true, crate::hosted::Agent::Claude).unwrap();
    assert_eq!(desk(&w, &a)["closed"], false);
    assert_eq!(desk(&w, &a)["items"][0]["id"], kept.id);
}

/// A session that leads no closed Desk resumes as before: nothing opened.
#[test]
fn resuming_a_session_that_leads_no_closed_desk_opens_nothing() {
    let w = World::new();
    let (a, lead_a) = start(&w, "Stays closed");
    ends(&w, &lead_a, "Running it.");
    w.hub().desk_close(&a).unwrap();
    w.settle();
    w.hub().desk_reopen_led_by("someone-else");
    assert_eq!(desk(&w, &a)["closed"], true);
}

#[test]
fn a_new_desk_on_a_closed_desks_folder_is_a_new_desk_with_the_name_typed() {
    let w = World::new();
    let (a, lead_a) = start(&w, "Old name");
    ends(&w, &lead_a, "Running it.");
    w.hub().desk_close(&a).unwrap();
    w.settle();
    // Two open Desks on the same folder, each its own, each with the name typed; the closed one stays closed.
    let (b, _) = start(&w, "my-desk");
    let (c, _) = start(&w, "my-desk-2");
    assert!(b != a && c != a && b != c);
    assert_eq!(w.hub().desk_name(&b), "my-desk");
    assert_eq!(w.hub().desk_name(&c), "my-desk-2");
    assert_eq!(desk(&w, &b)["lead"]["name"], "my-desk-lead");
    assert_eq!(desk(&w, &a)["closed"], true);
    assert_eq!(w.hub().desk_name(&a), "Old name");
    assert_eq!(desk(&w, &b)["folder"], desk(&w, &a)["folder"]);
}

/// #1192: New Desk's Model. The lead starts on the model picked and the Desk keeps it as its default, so its new
/// sessions start on it and its settings' "New sessions start on" names it. Reopened, a closed Desk keeps its own
/// model unless one is picked.
#[test]
fn a_new_desk_starts_its_lead_on_the_model_picked_and_keeps_it_as_its_default() {
    let mut w = World::new();
    let args = |w: &World| w.hosted.launched().last().map(|x| x.args.join(" ")).unwrap_or_default();
    let r = crate::desk::hub::lead::desk_start_with_agent_model(w.hub(), &w.home().to_string_lossy(), true, Some("On sonnet"), crate::hosted::Agent::Claude, Some("sonnet")).unwrap();
    let id = r["id"].as_str().unwrap().to_string();
    let lead = r["sid"].as_str().unwrap().to_string();
    assert!(args(&w).contains("--model sonnet"), "{}", args(&w));
    assert_eq!(desk(&w, &id)["model"], "sonnet");
    let told = w.hub().desk_summary(&id, &lead, false).0;
    assert!(told.contains("New sessions start on: sonnet (the Desk's default"), "{told}");

    // None picked: no flag, and no default saved.
    let (plain, _) = start(&w, "Own pick");
    assert!(!args(&w).contains("--model"), "{}", args(&w));
    assert_eq!(desk(&w, &plain)["model"], "");

    // Closed and reopened with none picked: its own model stays; with one picked, that one.
    ends(&w, &lead, "Running it.");
    w.hub().desk_close(&id).unwrap();
    w.settle();
    w.relaunch();
    crate::desk::hub::lead::desk_reopen_closed_model(w.hub(), &id, true, crate::hosted::Agent::Claude, None).unwrap();
    assert_eq!(desk(&w, &id)["model"], "sonnet");
    w.hub().desk_close(&id).unwrap();
    w.settle();
    crate::desk::hub::lead::desk_reopen_closed_model(w.hub(), &id, true, crate::hosted::Agent::Claude, Some("haiku")).unwrap();
    assert_eq!(desk(&w, &id)["model"], "haiku");
}
