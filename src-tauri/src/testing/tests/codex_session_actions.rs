//! + New, Move to Cue and search's Resume work with Codex sessions (#1713): the model picked at + New goes in what Cue
//! sends Codex (not on its command line) and the name given shows at once; a terminal Codex moves into Cue as a hosted
//! Codex on the same thread; an older Codex thread is found by the name Codex's own list gives it and resumed hosted.

use crate::hosted::{Agent, Start};
use crate::ipc::{move_session_to_cue, resume_older, start_session_with, StartOpts};
use crate::testing::{AgentProcess, World};
use serde_json::json;

#[test]
fn a_codex_started_by_new_runs_on_the_model_picked_under_the_name_given() {
    let w = World::new();
    let opts = StartOpts { hosted: true, extra: "--model gpt-5.5".into(), ..Default::default() };
    let r = start_session_with(w.hub(), "codex", &w.home().to_string_lossy(), "", "fix-login", &opts).unwrap();
    let sid = r["session_id"].as_str().unwrap().to_string();
    let l = w.hosted.launched().pop().expect("started hosted");
    assert_eq!(l.agent, Agent::Codex);
    assert_eq!(l.model.as_deref(), Some("gpt-5.5"), "the model picked, in what Cue sends Codex");
    assert!(!l.args.iter().any(|a| a == "--model" || a == "-n" || a == "--name"), "nothing Codex doesn't take on its command line: {:?}", l.args);
    assert_eq!(w.snapshot().session(&sid)["name"], "fix-login");
}

#[test]
fn a_codex_with_no_model_picked_runs_on_codexs_own_default() {
    let w = World::new();
    let opts = StartOpts { hosted: true, ..Default::default() };
    start_session_with(w.hub(), "codex", &w.home().to_string_lossy(), "", "", &opts).unwrap();
    let l = w.hosted.launched().pop().expect("started hosted");
    assert_eq!(l.model, None, "Codex picks its own (its config.toml, else its catalog's)");
}

#[test]
fn a_terminal_codex_moves_into_cue_on_the_same_thread() {
    let w = World::new();
    let agent = AgentProcess::start();
    let codex = w.session("codex-m1").codex().in_folder(w.home()).running_as(agent.pid);
    codex.prompt("tidy the footer").stop("Tidied.");
    w.hub().name_new("codex-m1", "footer");
    assert_eq!(move_session_to_cue(w.hub(), "codex-m1").unwrap(), "Moved to Cue: hosted here now");
    assert!(!agent.running(), "the one in its terminal ended first");
    let l = w.hosted.launched().last().cloned().expect("resumed hosted");
    assert_eq!((l.agent, l.start), (Agent::Codex, Start::Resume("codex-m1".into())));
    let o = w.hub().session_origin("codex-m1").unwrap();
    assert!(o.hosted && o.harness == "codex", "{o:?}");
    assert_eq!(w.snapshot().session("codex-m1")["name"], "footer");
}

#[test]
fn an_older_codex_thread_is_found_by_its_name_in_codexs_list_and_resumed_hosted() {
    let w = World::new();
    let sid = "01a282a4-8770-old";
    let codex_home = w.home().join("codex-home");
    let day = codex_home.join("sessions/2026/12/16");
    std::fs::create_dir_all(&day).unwrap();
    let file = day.join(format!("rollout-2026-12-16T22-15-50-{sid}.jsonl"));
    let lines = [
        json!({ "type": "session_meta", "payload": { "id": sid, "cwd": w.home() } }),
        json!({ "type": "response_item", "payload": { "type": "message", "role": "user", "content": [{ "type": "input_text", "text": "<environment_context>\n</environment_context>" }] } }),
        json!({ "type": "event_msg", "payload": { "type": "item_completed", "item": { "type": "UserMessage", "content": [{ "type": "text", "text": "make the invoices page faster" }] } } }),
    ];
    let reply = json!({ "type": "response_item", "payload": { "type": "message", "role": "assistant", "content": [{ "type": "output_text", "text": "Cached the totals." }] } });
    std::fs::write(&file, lines.iter().chain([&reply]).map(|l| format!("{l}\n")).collect::<String>()).unwrap();
    // A rename touches only Codex's list beside its sessions folder: its last line for a thread wins.
    std::fs::write(codex_home.join("session_index.jsonl"), format!("{}\n{}\n", json!({ "id": sid, "thread_name": "invoices" }), json!({ "id": sid, "thread_name": "invoices-speed" }))).unwrap();
    crate::logs::archive::refresh_from(&w.home().join("no-claude-here"), &w.home().join("no-pi-here"), &codex_home.join("sessions"));

    let found = crate::logs::archive::find("invoices-speed", &Default::default(), 20);
    let hit = found.iter().find(|r| r["session_id"] == sid).unwrap_or_else(|| panic!("{found:?}"));
    assert_eq!((hit["harness"].as_str(), hit["name"].as_str(), hit["last"].as_str()), (Some("codex"), Some("invoices-speed"), Some("make the invoices page faster")));

    resume_older(w.hub(), sid).unwrap();
    let l = w.hosted.launched().last().cloned().expect("resumed hosted");
    assert_eq!((l.agent, l.start), (Agent::Codex, Start::Resume(sid.into())));
    let o = w.hub().session_origin(sid).unwrap();
    assert!(o.hosted && o.harness == "codex" && o.cwd == w.home().to_string_lossy(), "{o:?}");
    assert_eq!(o.transcript_path, file.to_string_lossy(), "its own rollout");
    let snap = w.snapshot();
    let s = snap.session(sid);
    assert_eq!(s["name"], "invoices-speed");
    // Its last words from the rollout, as a resumed Claude Code session's come from its transcript.
    let thread: Vec<(String, String)> = s["thread"].as_array().cloned().unwrap_or_default().iter().map(|e| (e["role"].as_str().unwrap_or_default().to_string(), e["text"].as_str().unwrap_or_default().to_string())).collect();
    assert_eq!(thread, [("you".to_string(), "make the invoices page faster".to_string()), ("agent".to_string(), "Cached the totals.".to_string())], "no instructions of Codex's among them");
}

/// A Codex already running on that thread (in a terminal Cue hasn't heard from: it holds its rollout open) isn't
/// opened a second time by Resume; once it has ended, Resume opens it. (A real Codex 0.178 was seen to keep its
/// rollout open while it runs, idle too: ipc/sessions.rs `codex_running`. No lsof to ask: its own test there.)
#[test]
fn an_older_codex_thread_still_running_somewhere_isnt_resumed_a_second_time() {
    let w = World::new();
    let sid = "01a282a4-8770-busy";
    let codex_home = w.home().join("codex-busy");
    let day = codex_home.join("sessions/2026/12/16");
    std::fs::create_dir_all(&day).unwrap();
    let file = day.join(format!("rollout-2026-12-16T22-15-50-{sid}.jsonl"));
    std::fs::write(&file, format!("{}\n", json!({ "type": "session_meta", "payload": { "id": sid, "cwd": w.home() } }))).unwrap();
    crate::logs::archive::refresh_from(&w.home().join("no-claude-here"), &w.home().join("no-pi-here"), &codex_home.join("sessions"));
    // The rollout held open, as Codex holds it while it runs: by the test itself, let go by dropping it (no child
    // process left behind still holding it). Waited for until lsof sees it, 5 s at most.
    let codex = std::fs::OpenOptions::new().append(true).open(&file).unwrap();
    let path = file.to_string_lossy().into_owned();
    let t0 = std::time::Instant::now();
    while crate::ipc::codex_running(&path, &crate::ipc::lsof_program()) != Ok(true) {
        assert!(t0.elapsed() < std::time::Duration::from_secs(5), "lsof never saw the rollout held open");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(resume_older(w.hub(), sid).err().as_deref(), Some("it's running already"));
    assert!(w.hosted.launched().is_empty(), "no second copy");
    drop(codex);
    resume_older(w.hub(), sid).unwrap();
    assert_eq!(w.hosted.launched().last().map(|l| l.start.clone()), Some(Start::Resume(sid.into())));
}

/// A terminal Codex that won't end on the signal is asked to leave the way you would, `/exit` typed into it, and
/// moved only once it has: never two copies of it running.
#[test]
fn a_terminal_codex_that_ignores_the_signal_is_sent_exit_before_it_moves() {
    let w = World::new();
    let stubborn = std::process::Command::new("/bin/sh").args(["-c", "trap '' TERM; while :; do sleep 1; done"]).spawn().unwrap();
    let pid = stubborn.id() as i32;
    let codex = w.session("codex-m2").codex().in_folder(w.home()).running_as(pid);
    codex.prompt("tidy the footer").stop("Tidied.");
    // A command, not a prompt: no prompt hook from what's typed.
    w.terminal.pane("codex-m2", |p| p.takes = crate::testing::terminal::Takes::Nothing);
    // It leaves when /exit is typed into it (and is reaped, so it reads as gone).
    let (terminal, stubborn) = (w.terminal.clone(), std::sync::Arc::new(std::sync::Mutex::new(stubborn)));
    let leaves = {
        let stubborn = stubborn.clone();
        std::thread::spawn(move || {
            for _ in 0..4000 {
                if terminal.typed("codex-m2").iter().any(|t| t == "/exit") {
                    let mut c = crate::locking::lock(&stubborn, "stubborn codex");
                    let _ = c.kill();
                    let _ = c.wait();
                    return true;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            false
        })
    };
    let moved = move_session_to_cue(w.hub(), "codex-m2");
    assert!(leaves.join().unwrap(), "/exit was typed into it");
    assert_eq!(moved.unwrap(), "Moved to Cue: hosted here now");
    assert!(!crate::server::alive(pid), "the terminal one ended before the hosted one started");
    assert_eq!(w.terminal.typed("codex-m2"), ["/exit"], "/exit (Codex's /quit does the same), once");
    let l = w.hosted.launched().last().cloned().expect("resumed hosted");
    assert_eq!((l.agent, l.start), (Agent::Codex, Start::Resume("codex-m2".into())));
    let _ = crate::locking::lock(&stubborn, "stubborn codex").kill();
}

/// + New's name for a Codex reaches it once its thread is open, with no rename notice and no Desk side effect: a
/// Codex that's a Desk's lead keeps the name the Desk gave it.
#[test]
fn a_codex_named_at_new_shows_the_name_once_with_no_notice_and_no_desk_side_effect() {
    let w = World::new();
    let opts = StartOpts { hosted: true, ..Default::default() };
    let r = start_session_with(w.hub(), "codex", &w.home().to_string_lossy(), "", "fix-login", &opts).unwrap();
    let sid = r["session_id"].as_str().unwrap().to_string();
    let snap = w.snapshot();
    let s = snap.session(&sid);
    assert_eq!(s["name"], "fix-login");
    assert!(s["rename_error"].as_str().unwrap_or_default().is_empty(), "no notice: {s}");

    let project = s["project"].as_str().unwrap().to_string();
    w.hub().desk_put_lead(&project, &sid, "lead");
    w.hub().name_new_told(&sid, "another").unwrap();
    assert_eq!(w.hub().desk_lead(&project).map(|l| l.name), Some("lead".to_string()), "a new session's name is no lead's rename");
    assert_eq!(w.snapshot().session(&sid)["name"], "another");
}

/// + New's naming tells a Codex exactly what a rename tells it (one telling, whatever it is for Codex): the same
/// outcome for two Codexes started alike, one named at + New's way, one renamed.
#[test]
fn naming_a_codex_at_new_tells_it_as_a_rename_does() {
    let w = World::new();
    let opts = StartOpts { hosted: true, ..Default::default() };
    let start = || start_session_with(w.hub(), "codex", &w.home().to_string_lossy(), "", "", &opts).unwrap()["session_id"].as_str().unwrap().to_string();
    let (a, b) = (start(), start());
    let told = w.hub().name_new_told(&a, "fix-login");
    let renamed = w.hub().rename(&b, "fix-login");
    assert_eq!(told, renamed, "the same telling");
    assert_eq!((w.snapshot().session(&a)["name"].clone(), w.snapshot().session(&b)["name"].clone()), (json!("fix-login"), json!("fix-login")));
}

/// A name the agent didn't take, given at + New as a Codex's is: Cue keeps it and the chat's rename notice says why
/// (a Pi not connected stands in: the same telling, the one that can refuse here).
#[test]
fn a_name_given_at_new_the_agent_didnt_take_shows_in_the_rename_notice() {
    let w = World::new();
    let pi = w.session("pi-told").pi();
    pi.prompt("go").stop("Done.");
    assert!(w.hub().name_new_told("pi-told", "Footer").is_err());
    let snap = w.snapshot();
    let s = snap.session("pi-told");
    assert_eq!(s["name"], "Footer", "Cue keeps it");
    assert!(!s["rename_error"].as_str().unwrap_or_default().is_empty(), "the chat says it didn't reach the agent: {s}");
}
