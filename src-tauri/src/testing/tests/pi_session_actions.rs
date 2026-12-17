//! Fork, Move to Cue and search's Resume work with Pi sessions (#1684): a fork is Pi's own (`--fork`, under the new
//! session's id, on the model its conversation used), a terminal Pi moves into Cue as a hosted Pi on the same
//! conversation, and an older Pi conversation is found by its name and resumed hosted.

use crate::hosted::{Agent, Start};
use crate::ipc::{fork, move_session_to_cue, resume_older};
use crate::testing::{AgentProcess, World};
use serde_json::json;

/// A terminal Pi `sid` at a finished turn in the World's folder, its conversation written where Pi keeps it: a header,
/// a model change to `model`, a message of yours and Pi's reply. Named `name` in Pi (`/name`) when given.
fn pi_finished(w: &World, sid: &str, agent: &AgentProcess, model: (&str, &str), name: &str) {
    let pi = w.session(sid).pi().in_folder(w.home()).running_as(agent.pid);
    let log = pi.transcript();
    log.entry(json!({ "type": "session", "version": 3, "id": sid, "cwd": w.home() }));
    log.entry(json!({ "type": "model_change", "provider": model.0, "modelId": model.1 }));
    log.entry(json!({ "type": "message", "message": { "role": "user", "content": [{ "type": "text", "text": "tidy the footer" }] } }));
    log.entry(json!({ "type": "message", "message": { "role": "assistant", "content": [{ "type": "text", "text": "Tidied." }] } }));
    if !name.is_empty() {
        log.entry(json!({ "type": "session_info", "name": name }));
    }
    pi.prompt("tidy the footer").stop("Tidied.");
}

#[test]
fn a_pi_forks_as_pis_own_fork_on_the_model_it_ran_on() {
    let w = World::new();
    let agent = AgentProcess::start();
    pi_finished(&w, "pi-f1", &agent, ("openai-codex", "gpt-5.4"), "");
    w.hub().name_new("pi-f1", "footer");
    let r = fork(w.hub(), "pi-f1", "try a darker one").unwrap();
    let sid = r["session_id"].as_str().unwrap().to_string();
    assert_eq!(r["name"], "footer-fork");
    let l = w.hosted.launched().last().cloned().expect("forked hosted");
    assert_eq!((l.agent, l.start.clone()), (Agent::Pi, Start::New(sid.clone())));
    let args = l.args.join(" ");
    assert!(args.contains("--fork pi-f1 --name footer-fork"), "Pi copies the conversation itself: {args}");
    assert!(args.contains("--model openai-codex/gpt-5.4"), "the model its conversation used, not ChatGPT's default: {args}");
    assert!(!args.contains("--resume") && !args.contains("--fork-session"), "nothing of Claude Code's: {args}");
    assert!(crate::hub::hosted::fork_entry(&sid).is_none(), "Pi writes the fork as it starts: nothing kept to fork again");
    assert!(agent.running(), "the Pi it forks goes on");
    assert_eq!(w.hosted.sent().last(), Some(&(sid, "try a darker one".to_string())));
}

#[test]
fn a_terminal_pi_moves_into_cue_on_the_same_conversation() {
    let w = World::new();
    let agent = AgentProcess::start();
    pi_finished(&w, "pi-m1", &agent, ("openai-codex", "gpt-5.5"), "");
    w.hub().name_new("pi-m1", "footer");
    assert_eq!(move_session_to_cue(w.hub(), "pi-m1").unwrap(), "Moved to Cue: hosted here now");
    assert!(!agent.running(), "the one in its terminal ended first");
    let l = w.hosted.launched().last().cloned().expect("resumed hosted");
    assert_eq!((l.agent, l.start), (Agent::Pi, Start::Resume("pi-m1".into())));
    assert_eq!(l.model.as_deref(), Some("openai-codex/gpt-5.5"), "on the model its conversation used");
    let o = w.hub().session_origin("pi-m1").unwrap();
    assert!(o.hosted && o.harness == "pi", "{o:?}");
    assert_eq!(o.transcript_path, crate::testing::pi_log("pi-m1").to_string_lossy(), "the same conversation file");
    assert_eq!(w.snapshot().session("pi-m1")["name"], "footer");
}

#[test]
fn an_older_pi_conversation_is_found_by_its_name_and_resumed_hosted() {
    let w = World::new();
    let sid = "pi-old-1";
    let file = crate::testing::pi_log(sid);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let lines = [
        json!({ "type": "session", "version": 3, "id": sid, "cwd": w.home() }),
        json!({ "type": "model_change", "provider": "openai-codex", "modelId": "gpt-5.4" }),
        json!({ "type": "message", "message": { "role": "user", "content": [{ "type": "text", "text": "make the invoices page faster" }] } }),
        json!({ "type": "session_info", "name": "invoices-speed" }),
    ];
    std::fs::write(&file, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
    crate::logs::archive::refresh_from(&w.home().join("no-claude-here"), file.parent().unwrap().parent().unwrap(), &w.home().join("no-codex-here"));

    let found = crate::logs::archive::find("invoices", &Default::default(), 20);
    let hit = found.iter().find(|r| r["session_id"] == sid).unwrap_or_else(|| panic!("{found:?}"));
    assert_eq!((hit["harness"].as_str(), hit["name"].as_str(), hit["last"].as_str()), (Some("pi"), Some("invoices-speed"), Some("make the invoices page faster")));

    resume_older(w.hub(), sid).unwrap();
    let l = w.hosted.launched().last().cloned().expect("resumed hosted");
    assert_eq!((l.agent, l.start), (Agent::Pi, Start::Resume(sid.into())));
    assert_eq!(l.model.as_deref(), Some("openai-codex/gpt-5.4"));
    let o = w.hub().session_origin(sid).unwrap();
    assert!(o.hosted && o.harness == "pi" && o.cwd == w.home().to_string_lossy(), "{o:?}");
    assert_eq!(w.snapshot().session(sid)["name"], "invoices-speed");
}
