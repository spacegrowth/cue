//! A hosted Pi's own commands (#1681): Compact and /model go to Pi as its own requests, never to its model as a
//! message; its "/" menu offers only what works; pictures go in the message as pictures; Skip all lasts past a wake.

use super::hosted_agents::started_as;
use crate::hosted::HostedEvent;
use crate::ipc::{start_session_with, StartOpts};
use crate::testing::World;
use serde_json::{json, Value};

/// Pi's requests Cue made of session `sid`, of `kind` (`compact`, `set_model`).
fn asked(w: &World, sid: &str, kind: &str) -> Vec<Value> {
    w.hosted.controls().into_iter().filter(|(s, b)| s == sid && b["type"] == kind).map(|(_, b)| b).collect()
}

fn compacting(w: &World, sid: &str) -> bool {
    w.snapshot().session(sid)["compacting_ms"].as_u64().unwrap_or(0) > 0
}

#[test]
fn compact_asks_pi_itself_and_its_compacting_line_follows_what_pi_says() {
    let w = World::new();
    let pi = started_as(&w, "pi");
    let before = w.hosted.sent().len();
    let said = w.hub().session_command(&pi, "compact").unwrap();
    assert!(said.starts_with("Compact"), "{said}");
    assert_eq!(asked(&w, &pi, "compact"), vec![json!({ "type": "compact" })]);
    assert_eq!(w.hosted.sent().len(), before, "never sent to its model as a message");
    assert!(!compacting(&w, &pi), "Pi says when it compacts, not Cue");
    w.hosted_says(&pi, HostedEvent::Compacting { done: false });
    w.settle();
    assert!(compacting(&w, &pi));
    w.hosted_says(&pi, HostedEvent::Compacting { done: true });
    w.settle();
    assert!(!compacting(&w, &pi));

    // The Desk's compact, with what to keep; typed in the box, the same, and shown as not sent.
    w.hub().session_command_line(&pi, "/compact Keep: the plan").unwrap();
    assert_eq!(asked(&w, &pi, "compact").last(), Some(&json!({ "type": "compact", "customInstructions": "Keep: the plan" })));
    let typed = w.send_to(&pi, "/compact").to_string();
    assert!(typed.contains("not sent: Compact"), "{typed}");
    assert_eq!(asked(&w, &pi, "compact").len(), 3);
    assert_eq!(w.hosted.sent().len(), before);

    // Pi turning it down says why, and leaves no Compacting line.
    w.hosted.answers_control("compact", Err("Nothing to compact (session too small)".into()));
    let refused = w.hub().session_command(&pi, "compact").unwrap_err();
    assert!(refused.contains("Nothing to compact"), "{refused}");
    assert!(!compacting(&w, &pi));
}

#[test]
fn model_switches_by_pis_own_request_and_the_menu_offers_only_what_works() {
    let w = World::new();
    let pi = started_as(&w, "pi");
    w.hosted.answers_control("get_available_models", Ok(json!({ "models": [
        { "provider": "openai-codex", "id": "gpt-5.5", "name": "GPT-5.5" },
        { "provider": "openrouter", "id": "deepseek/deepseek-flash", "name": "DeepSeek Flash" }
    ] })));
    let menu = crate::ipc::commands_of(w.hub(), &pi, false);
    let list = menu["list"].as_array().unwrap();
    let named = |n: &str| list.iter().find(|c| c["name"] == n).cloned();
    let model = named("model").unwrap();
    assert_eq!(model["kind"], "cue");
    assert_eq!(model["args"].as_array().unwrap().iter().map(|a| a["value"].as_str().unwrap()).collect::<Vec<_>>(), ["openai-codex/gpt-5.5", "openrouter/deepseek/deepseek-flash"]);
    assert_eq!(named("compact").unwrap()["kind"], "cue");
    assert_eq!(named("login").unwrap()["kind"], "terminal", "its sign-in still says where to do it");
    assert_eq!(named("name").unwrap()["kind"], "cue", "Cue's rename (#1702)");
    for gone in ["tree", "fork", "session", "quit"] {
        assert!(named(gone).is_none(), "/{gone} is refused in a hosted Pi, so it isn't offered");
    }

    let before = w.hosted.sent().len();
    let set = w.send_to(&pi, "/model gpt-5.5").to_string();
    assert!(set.contains("Model set to openai-codex/gpt-5.5"), "{set}");
    assert_eq!(asked(&w, &pi, "set_model"), vec![json!({ "type": "set_model", "provider": "openai-codex", "modelId": "gpt-5.5" })]);
    w.send_to(&pi, "/model openrouter/deepseek/deepseek-flash");
    assert_eq!(asked(&w, &pi, "set_model").last(), Some(&json!({ "type": "set_model", "provider": "openrouter", "modelId": "deepseek/deepseek-flash" })));
    let unknown = w.send_to(&pi, "/model gpt-1").to_string();
    assert!(unknown.contains("doesn't offer gpt-1") && unknown.contains("openai-codex/gpt-5.5"), "{unknown}");
    assert!(w.send_to(&pi, "/model").to_string().contains("/model <provider/model>"));
    assert_eq!(asked(&w, &pi, "set_model").len(), 2);
    assert_eq!(w.hosted.sent().len(), before, "none went to its model as a message");
}

#[test]
fn a_picture_reaches_a_hosted_pi_as_a_picture() {
    let w = World::new();
    let pi = started_as(&w, "pi");
    let png = w.home().join("shot.png");
    std::fs::write(&png, [0x89, b'P', b'N', b'G']).unwrap();
    let saved = vec![crate::uploads::Saved { path: png.to_string_lossy().into_owned(), mime: "image/png".into() }];
    w.hub().send_saved(&pi, "what's wrong here?", saved, false, crate::sessions::Said::You).unwrap();
    w.settle();
    assert_eq!(w.hosted.images(), vec![(pi.clone(), vec!["image/png".to_string()])]);
    assert!(w.hosted.sent().last().is_some_and(|(_, t)| t.starts_with("what's wrong here?") && t.contains("shot.png")), "its path stays in the words");
}

#[test]
fn skip_all_lasts_when_a_hosted_pi_wakes() {
    let w = World::new();
    let opts = StartOpts { hosted: true, perm: "skip".into(), ..Default::default() };
    let r = start_session_with(w.hub(), "pi", &w.home().to_string_lossy(), "", "trial", &opts).unwrap();
    let pi = r["session_id"].as_str().unwrap().to_string();
    w.hosted.exits(&pi);
    w.send_to(&pi, "carry on");
    let launched = w.hosted.launched();
    assert_eq!(launched.len(), 2, "woken for the message");
    assert_eq!(launched[1].permissions, "skip", "started again as it was started");
}
