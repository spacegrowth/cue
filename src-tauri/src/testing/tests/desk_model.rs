//! #1226: every session a Desk starts, or starts again, goes on the Desk's model, named on its start line, so the
//! machine it runs on never puts it on its own default: a route to new, a hand-off, a resume, here and on another
//! machine. With the Desk on Default, the model its lead runs on.

use super::desk::{desk, ends, holder, item, new_lead};
use crate::desk::model_pick::{resolve, set_default};
use crate::testing::{Transcript, World};
use serde_json::json;

/// The `--model` the last session Cue started (or started again) was given, and the machine it runs on.
fn last_start(w: &World) -> (Option<String>, String) {
    let l = w.hosted.launched().last().cloned().expect("a session started");
    let model = l.args.iter().position(|a| a == "--model").and_then(|i| l.args.get(i + 1).cloned());
    (model, l.machine)
}

/// A reply's token counts: Claude Code names a reply's model on the line that carries them, and Cue reads it there.
fn usage() -> serde_json::Value {
    json!({"input_tokens": 10, "cache_read_input_tokens": 1000, "cache_creation_input_tokens": 0, "output_tokens": 5})
}

/// Session `sid`'s log says it runs on `model`, as Claude Code logs a reply (a log of its own first, if it has none).
fn logs_model(w: &World, sid: &str, model: &str) {
    let mut path = w.hub().session_origin(sid).unwrap().transcript_path;
    if path.is_empty() {
        path = w.home().join("claude").join(format!("{sid}.jsonl")).to_string_lossy().into_owned();
        let p = path.clone();
        w.hub().write(|st| st.sessions.get_mut(sid).unwrap().origin.transcript_path = p);
    }
    Transcript::at(&path).prompt("go").entry(json!({"type": "assistant", "message": {"id": format!("m-{model}"), "model": model, "content": [{"type": "text", "text": "Done."}], "usage": usage()}}));
}

#[test]
fn the_model_is_the_items_then_the_desks_then_its_leads() {
    let lead = || Some("claude-opus-5-5".to_string());
    assert_eq!(resolve("fable", "opus", lead), "fable", "the lead's model: on the route");
    assert_eq!(resolve("", "opus", lead), "opus", "the Desk's setting");
    assert_eq!(resolve("default", "default", lead), "claude-opus-5-5", "Default: the lead's, never the machine's");
    assert_eq!(resolve("", "", || None), "", "nothing known: Claude Code picks");
    assert_eq!(resolve("", "", || Some("not a model!".into())), "", "only a plain name goes on a start line");
}

#[test]
fn a_route_to_new_on_a_desk_set_to_default_starts_on_the_model_its_lead_runs_on() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    logs_model(&w, &l, "claude-opus-5-5");
    ends(&w, &l, "ITEM: Typo in the footer\nROUTE: #new -> new | why: small");
    w.settle();
    assert_eq!(item(&desk(&w, &project), "Typo in the footer")["model"], "claude-opus-5-5");
    assert_eq!(last_start(&w).0.as_deref(), Some("claude-opus-5-5"));
    // Set on the Desk: that one, whatever the lead runs on.
    set_default(&project, "fable").unwrap();
    ends(&w, &l, "ITEM: Footer colour\nROUTE: #new -> new | why: small");
    w.settle();
    assert_eq!(last_start(&w).0.as_deref(), Some("fable"));
    // A route's own model: default is the Desk's too.
    ends(&w, &l, "ITEM: Footer font\nROUTE: #new -> new | model: default | why: small");
    w.settle();
    assert_eq!(last_start(&w).0.as_deref(), Some("fable"));
}

#[test]
fn a_desk_session_started_again_goes_on_on_the_desks_model_not_the_one_its_log_says() {
    let w = World::new();
    let (h, project) = holder(&w);
    set_default(&project, "opus").unwrap();
    logs_model(&w, &h, "claude-sonnet-4-5");
    let o = w.hub().session_origin(&h).unwrap();
    w.hub().resume_hosted_as(&o).unwrap();
    assert_eq!(last_start(&w).0.as_deref(), Some("opus"));
    // A session on no Desk goes on on its own log's model, as before.
    let elsewhere = w.home().join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let a = w.session("solo").in_folder(&elsewhere);
    a.transcript().prompt("go").entry(json!({"type": "assistant", "message": {"id": "s1", "model": "claude-sonnet-4-5", "content": [{"type": "text", "text": "Done."}], "usage": usage()}}));
    a.prompt("go").stop("Done.");
    let o = w.hub().session_origin("solo").unwrap();
    w.hub().resume_hosted_as(&o).unwrap();
    assert_eq!(last_start(&w).0.as_deref(), Some("claude-sonnet-4-5"));
}

#[test]
fn a_desk_sessions_hand_off_starts_on_the_desks_model() {
    let w = World::new();
    let (h, project) = holder(&w);
    set_default(&project, "opus").unwrap();
    logs_model(&w, &h, "claude-sonnet-4-5");
    crate::ipc::handoff_fresh_now(w.hub(), &h).unwrap();
    w.settle();
    assert_eq!(last_start(&w).0.as_deref(), Some("opus"));
}

#[test]
fn on_another_machine_a_route_to_new_and_a_hand_off_start_on_the_desks_model() {
    let w = World::new();
    let ((_, _, _, project, _, h), _ssh) = super::desk_remote::routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    w.hub().desk_lands_set(&project, &json!({ "machines": ["box"], "machine_folders": { "box": "~/code/app" }, "machine_at_once": { "box": 3 } })).unwrap();
    set_default(&project, "opus").unwrap();
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> new | why: next");
    w.advance(1000);
    let it = super::desk_commit::item(&w, &project, "Footer jumps");
    assert_eq!(it["machine"].as_str(), Some("box"), "{it}");
    assert_eq!(last_start(&w), (Some("opus".to_string()), "box".to_string()));
    // The holder there, whose log Cue has no copy of here: its hand-off is on the Desk's model too.
    crate::ipc::handoff_fresh_now(w.hub(), &h).unwrap();
    w.settle();
    assert_eq!(last_start(&w), (Some("opus".to_string()), "box".to_string()));
}
