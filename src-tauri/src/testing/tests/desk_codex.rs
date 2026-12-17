//! The Desk with Codex (#1713): a lead hands an item to a new Codex (`agent: codex`) on a Codex model, never a Claude
//! one; a Codex lead is shown as Codex, its new sessions and a new lead for its Desk stay Codex, its model line and its
//! routes' `model:` go by Codex's own list; a machine without Codex is skipped only for Codex items.

use super::desk::{desk, ends, item, sent_to};
use crate::hosted::{Agent, HostedEvent};
use crate::testing::World;
use serde_json::json;

/// A Desk run by a lead of `agent`: (Desk, lead), the lead at its prompt.
fn desk_of(w: &World, agent: Agent) -> (String, String) {
    let r = crate::ipc::desk_start_with_agent(w.hub(), &w.home().to_string_lossy(), true, Some("Desk"), agent).unwrap();
    let (project, lead) = (r["id"].as_str().unwrap().to_string(), r["sid"].as_str().unwrap().to_string());
    let first = w.hosted.sent().into_iter().filter(|(s, _)| *s == lead).map(|(_, t)| t).next_back().unwrap_or_default();
    w.hosted_says(&lead, HostedEvent::Taken { text: first });
    ends(w, &lead, "I run the Desk now.");
    (project, lead)
}

/// What lead `lead` was last told.
fn last_told(w: &World, lead: &str) -> String {
    sent_to(w, lead).last().cloned().unwrap_or_default()
}

#[test]
fn a_claude_lead_hands_an_item_to_a_new_codex_on_a_codex_model() {
    let w = World::new();
    let (project, lead) = desk_of(&w, Agent::Claude);
    ends(&w, &lead, "ITEM: Typo in the footer\nROUTE: #new -> new | agent: codex | model: gpt-5.5 | why: the user asked for Codex");
    w.settle();
    let d = desk(&w, &project);
    let it = item(&d, "Typo in the footer");
    assert_eq!((it["agent"].as_str(), it["model"].as_str()), (Some("codex"), Some("gpt-5.5")), "{it}");
    let l = w.hosted.launched().pop().unwrap();
    assert_eq!(l.agent, Agent::Codex, "the new holder is Codex");
    assert_eq!(l.model.as_deref(), Some("gpt-5.5"), "on the model the route named");
    // No Codex here could be asked for its list (none running, none read once): routed, and the lead is told the name
    // wasn't checked.
    assert!(last_told(&w, &lead).contains("Cue couldn't read Codex's models on this Mac, so gpt-5.5 wasn't checked"), "{}", last_told(&w, &lead));

    // A Claude model is no Codex's: refused, nothing started.
    let before = w.hosted.launched().len();
    ends(&w, &lead, "ITEM: Footer colour\nROUTE: #new -> new | agent: codex | model: fable | why: small");
    w.settle();
    assert!(last_told(&w, &lead).contains("fable is a Claude model, which Codex doesn't run"), "{}", last_told(&w, &lead));
    assert_eq!(w.hosted.launched().len(), before);

    // Without model: Codex's own default, never the Desk's Claude one.
    crate::desk::model_pick::set_default(&project, "opus").unwrap();
    let id = item(&desk(&w, &project), "Footer colour")["id"].as_str().unwrap().to_string();
    ends(&w, &lead, &format!("ROUTE: #{id} -> new | agent: codex | why: small"));
    w.settle();
    let l = w.hosted.launched().pop().unwrap();
    assert_eq!((l.agent, l.model), (Agent::Codex, None), "Codex's own pick");
}

#[test]
fn a_stint_records_its_holder_is_codex_as_it_starts() {
    let w = World::new();
    let (project, lead) = desk_of(&w, Agent::Claude);
    ends(&w, &lead, "ITEM: Typo in the footer\nROUTE: #new -> new | agent: codex | why: the user asked for Codex");
    w.settle();
    let id = item(&desk(&w, &project), "Typo in the footer")["id"].as_str().unwrap().to_string();
    let (holder, recorded) = w.hub().read(|st| {
        let it = st.desk.item(&id).unwrap();
        let sid = it.held_from.as_ref().map(|(s, _)| s.clone()).expect("at work with its Codex");
        let recorded = it.held_harness.get(&sid).cloned();
        (sid, recorded)
    });
    assert_eq!(recorded.as_deref(), Some("codex"), "{holder}'s stint says Codex, for its page once the session is gone");
}

#[test]
fn agent_names_claude_pi_or_codex() {
    let w = World::new();
    let (_, lead) = desk_of(&w, Agent::Claude);
    ends(&w, &lead, "ITEM: Typo in the footer\nROUTE: #new -> new | agent: gemini | why: small");
    w.settle();
    assert!(last_told(&w, &lead).contains("Refused: agent: is claude, pi or codex, not gemini."), "{}", last_told(&w, &lead));
}

#[test]
fn a_codex_lead_is_shown_as_codex_and_its_desk_stays_codex() {
    let w = World::new();
    let (project, lead) = desk_of(&w, Agent::Codex);
    assert_eq!(desk(&w, &project)["lead"]["harness"], "codex");
    assert_eq!(crate::desk::hub::lead::last_lead_agent(w.hub(), &project), Agent::Codex);
    // Its block's model line is Codex's, its rules came with its first message (it has no system prompt of them).
    let first = sent_to(&w, &lead).first().cloned().unwrap_or_default();
    assert!(first.contains("Running this project's Desk"), "the rules in its first message");
    let told = w.hub().desk_summary(&project, &lead, false).0;
    assert!(told.contains("New sessions are Codex"), "{told}");

    // Its routes' model: goes by its own Codex's list.
    w.hosted.answers_control("model/list", Ok(json!({ "data": [{ "model": "gpt-5.5", "displayName": "GPT-5.5" }, { "model": "gpt-5.5-mini", "displayName": "GPT-5.5 mini" }], "nextCursor": null })));
    ends(&w, &lead, "ITEM: Typo in the footer\nROUTE: #new -> new | model: opus | why: small");
    w.settle();
    assert!(last_told(&w, &lead).contains("Codex here has no model called opus. Its models: gpt-5.5, gpt-5.5-mini."), "{}", last_told(&w, &lead));
    assert!(w.hosted.controls().iter().any(|(s, b)| *s == lead && b["method"] == "model/list"), "the list came from the lead's own Codex");
    let id = item(&desk(&w, &project), "Typo in the footer")["id"].as_str().unwrap().to_string();
    ends(&w, &lead, &format!("ROUTE: #{id} -> new | model: GPT-5.5-MINI | why: small"));
    w.settle();
    let l = w.hosted.launched().pop().unwrap();
    assert_eq!((l.agent, l.model.as_deref()), (Agent::Codex, Some("gpt-5.5-mini")), "its new session is Codex, on the model by its name");

    // Start a new lead: still Codex.
    let before = w.hosted.launched().len();
    crate::ipc::desk_set_lead_with(w.hub(), &project, None, true).unwrap();
    let launched = w.hosted.launched();
    assert!(launched.len() > before, "a new lead started");
    assert_eq!(launched.last().unwrap().agent, Agent::Codex, "Start a new lead keeps the Desk on Codex");
}

#[test]
fn a_route_to_a_codex_on_a_machine_checks_its_model_against_codexs_list_read_there() {
    let w = World::new();
    let ((_, _, there, project, _, _), _ssh) = super::desk_remote::routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    w.hub().desk_lands_set(&project, &json!({ "machines": ["box"], "machine_folders": { "box": there.to_string_lossy() } })).unwrap();
    // No Codex runs anywhere: Codex's list is read once on box, where the item will run.
    crate::desk::model_pick::codex_stand_in("box", &[("gpt-5.5", "GPT-5.5")]);
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> new | agent: codex | model: o9 | on: box | why: next");
    w.advance(1000);
    assert!(last_told(&w, &lead).contains("Refused: Codex here has no model called o9. Its models: gpt-5.5."), "{}", last_told(&w, &lead));
    let id = super::desk_commit::item(&w, &project, "Footer jumps")["id"].as_str().unwrap().to_string();
    ends(&w, &lead, &format!("ROUTE: #{id} -> new | agent: codex | model: gpt-5.5 | on: box | why: next"));
    w.advance(1000);
    assert!(!last_told(&w, &lead).contains("wasn't checked"), "checked against box's list: {}", last_told(&w, &lead));
    let l = w.hosted.launched().into_iter().rfind(|l| l.agent == Agent::Codex).expect("a Codex started");
    assert_eq!((l.machine.as_str(), l.model.as_deref()), ("box", Some("gpt-5.5")));
}

#[test]
fn a_machine_without_codex_is_skipped_only_for_codex_items() {
    let w = World::new();
    let ((_, _, there, project, _, _), _ssh) = super::desk_remote::routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    w.hub().desk_lands_set(&project, &json!({ "machines": ["box"], "machine_folders": { "box": there.to_string_lossy() } })).unwrap();
    w.hosted.not_on(Agent::Codex, "box", "Codex isn't installed on box: Cue looks for `codex` on the PATH your login shell sets there. Install it there, then start again");
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> new | agent: codex | why: next");
    w.advance(1000);
    let it = super::desk_commit::item(&w, &project, "Footer jumps");
    assert!(it["holder"].is_null(), "no Codex session on box: {it}");
    assert!(it["machine_off"].as_str().unwrap_or("").starts_with("Codex isn't installed on box"), "{it}");
    assert!(w.hub().read(|st| crate::desk::hub::landing::health::off(st, "box").is_none()), "a missing Codex doesn't take box off");
    // A Claude item still starts on box.
    ends(&w, &lead, "ITEM: bug | Menu jumps | done when: it stays put\nROUTE: #new -> new | why: next");
    w.advance(1000);
    let it = super::desk_commit::item(&w, &project, "Menu jumps");
    assert_eq!(it["machine"].as_str(), Some("box"), "the Claude item started there: {it}");
}

/// A hosted Codex chat on this Mac, in a folder of its own: its session id.
fn codex_chat(w: &World) -> String {
    let dir = w.home().join("codex-chat");
    std::fs::create_dir_all(&dir).unwrap();
    let opts = crate::ipc::StartOpts { hosted: true, ..Default::default() };
    crate::ipc::start_session_with(w.hub(), "codex", &dir.to_string_lossy(), "", "codex-chat", &opts).unwrap()["session_id"].as_str().unwrap().to_string()
}

#[test]
fn a_claude_leads_route_to_a_codex_checks_its_model_against_codexs_own_list() {
    let w = World::new();
    let (project, lead) = desk_of(&w, Agent::Claude);
    // A Codex running here is asked for Codex's models (model/list), not Claude Code's list.
    codex_chat(&w);
    w.hosted.answers_control("model/list", Ok(json!({ "data": [{ "model": "gpt-5.5", "displayName": "GPT-5.5" }, { "model": "gpt-5.5-mini", "displayName": "GPT-5.5 mini" }], "nextCursor": null })));
    let before = w.hosted.launched().len();
    ends(&w, &lead, "ITEM: Typo in the footer\nROUTE: #new -> new | agent: codex | model: gpt-4-turbo | why: small");
    w.settle();
    assert!(last_told(&w, &lead).contains("Refused: Codex here has no model called gpt-4-turbo. Its models: gpt-5.5, gpt-5.5-mini."), "{}", last_told(&w, &lead));
    assert_eq!(w.hosted.launched().len(), before, "nothing started");
    assert!(w.hosted.controls().iter().any(|(_, b)| b["method"] == "model/list"), "Codex's own list was asked for");

    let id = item(&desk(&w, &project), "Typo in the footer")["id"].as_str().unwrap().to_string();
    ends(&w, &lead, &format!("ROUTE: #{id} -> new | agent: codex | model: gpt-5.5-mini | why: small"));
    w.settle();
    let l = w.hosted.launched().pop().unwrap();
    assert_eq!((l.agent, l.model.as_deref()), (Agent::Codex, Some("gpt-5.5-mini")), "on a model Codex's list has");
}

#[test]
fn a_codex_leads_list_is_read_only_for_where_the_item_starts_and_never_asked_twice() {
    let w = World::new();
    let (_, lead) = desk_of(&w, Agent::Codex);
    let asked = |w: &World| w.hosted.controls().iter().filter(|(s, b)| *s == lead && b["method"] == "model/list").count();
    // Its Codex can't answer: asked once, not again as a Codex running here; no list, so the name goes unchecked.
    w.hosted.answers_control("model/list", Err("it didn't answer".into()));
    ends(&w, &lead, "ITEM: Typo in the footer\nROUTE: #new -> new | model: gpt-5.5 | why: small");
    w.settle();
    assert_eq!(asked(&w), 1, "a failed ask isn't tried again on the same lead");
    assert!(last_told(&w, &lead).contains("Cue couldn't read Codex's models on this Mac, so gpt-5.5 wasn't checked"), "{}", last_told(&w, &lead));

    // A lead on another machine: its list is that machine's, not this Mac's, where a route with no on: starts.
    w.hosted.answers_control("model/list", Ok(json!({ "data": [{ "model": "gpt-5.5", "displayName": "GPT-5.5" }], "nextCursor": null })));
    w.hub().write(|st| st.sessions.get_mut(&lead).unwrap().origin.machine = "elsewhere".into());
    let before = asked(&w);
    // For this Mac: the Codex the route above started here is asked (it answers as any Codex does), never the lead.
    let here = |w: &World| w.hosted.controls().iter().filter(|(s, b)| *s != lead && b["method"] == "model/list").count();
    let here_before = here(&w);
    assert_eq!(w.hub().codex_names(Some((lead.as_str(), "elsewhere")), ""), Some(vec![("gpt-5.5".into(), "GPT-5.5".into())]), "this Mac's list");
    assert_eq!(asked(&w), before, "the lead there isn't asked for this Mac");
    assert_eq!(here(&w), here_before + 1, "a Codex running here is");
    assert_eq!(w.hub().codex_names(Some((lead.as_str(), "elsewhere")), "elsewhere"), Some(vec![("gpt-5.5".into(), "GPT-5.5".into())]), "asked for its own");
    assert_eq!(asked(&w), before + 1);
}

#[test]
fn a_codex_lead_is_told_its_new_sessions_are_codex_on_codexs_models() {
    let w = World::new();
    let (project, _) = desk_of(&w, Agent::Codex);
    let line = crate::desk::model_pick::lead_line(&project, Agent::Codex);
    assert!(line.starts_with("New sessions are Codex and start on: Codex's own default model"), "{line}");
    // The Desk's Claude default isn't a Codex's.
    crate::desk::model_pick::set_default(&project, "opus").unwrap();
    assert!(!crate::desk::model_pick::lead_line(&project, Agent::Codex).contains("opus"));
    crate::desk::model_pick::set_default(&project, "gpt-5.5").unwrap();
    assert!(crate::desk::model_pick::lead_line(&project, Agent::Codex).contains("start on: gpt-5.5."));
}

#[test]
fn a_codex_handed_off_goes_on_on_its_model() {
    let w = World::new();
    // The model you picked for it (/model).
    let sid = codex_chat(&w);
    crate::config::remember(&format!("codex_models.{sid}"), json!("gpt-5.5-mini")).unwrap();
    crate::ipc::handoff_fresh_now(w.hub(), &sid).unwrap();
    w.settle();
    let l = w.hosted.launched().pop().unwrap();
    assert_eq!((l.agent, l.model.as_deref()), (Agent::Codex, Some("gpt-5.5-mini")), "the model you picked, not Codex's default");

    // None picked: the model its log says it ran on, as it says it, though its window is 1M (no Claude "[1m]").
    let sid = codex_chat(&w);
    let log = w.home().join(format!("{sid}-rollout.jsonl"));
    let lines = [
        json!({ "timestamp": "2026-12-16T10:00:00.000Z", "type": "session_meta", "payload": { "id": sid, "cwd": w.home().join("codex-chat") } }),
        json!({ "timestamp": "2026-12-16T10:00:01.000Z", "type": "turn_context", "payload": { "model": "gpt-5.5" } }),
        json!({ "timestamp": "2026-12-16T10:00:02.000Z", "type": "event_msg", "payload": { "type": "token_count", "info": { "total_token_usage": { "total_tokens": 1200 }, "last_token_usage": { "input_tokens": 1000, "cached_input_tokens": 0, "output_tokens": 200, "total_tokens": 1200 }, "model_context_window": 1_000_000 } } }),
    ];
    std::fs::write(&log, lines.iter().map(|l| l.to_string() + "\n").collect::<String>()).unwrap();
    let path = log.to_string_lossy().into_owned();
    w.hub().write(|st| st.sessions.get_mut(&sid).unwrap().origin.transcript_path = path);
    crate::ipc::handoff_fresh_now(w.hub(), &sid).unwrap();
    w.settle();
    let l = w.hosted.launched().pop().unwrap();
    assert_eq!((l.agent, l.model.as_deref()), (Agent::Codex, Some("gpt-5.5")), "its log's model");
}
