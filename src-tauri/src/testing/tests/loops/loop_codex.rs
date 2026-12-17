//! A loop on Codex (#1713): one set to run on Codex starts a Codex for its run (with the approvals its config sets: it
//! has no auto mode) while one set to nothing starts Claude Code in auto mode; a loop on a hosted Codex session runs
//! there, and one made from a Codex chat runs on Codex; a cue-loop block's `"agent": "codex"` is kept on the loop it
//! makes and gets a Codex even when a Claude chat wrote it; and a loop on Codex takes no teammates (a loop's are Claude Code's own).

use crate::db::{self, Loop};
use crate::hosted::Agent;
use crate::ipc::{start_loop, start_session_with, StartOpts};
use crate::testing::World;

fn new_loop(dir: &str, f: impl FnOnce(&mut Loop)) -> Loop {
    let mut l = Loop { project: "proj".into(), goal: "Make the tests pass".into(), check_cmd: "false".into(), max_rounds: 3, on_green: "wait".into(), ..Default::default() };
    l.more.cwd = dir.to_string();
    l.more.done_when = "the tests pass".into();
    f(&mut l);
    db::save_loop(&l).unwrap()
}

fn folder(w: &World) -> String {
    let dir = w.home().join("proj");
    std::fs::create_dir_all(&dir).unwrap();
    dir.to_string_lossy().to_string()
}

#[test]
fn a_loop_set_to_run_on_codex_starts_a_codex_without_auto_mode() {
    let w = World::new();
    let dir = folder(&w);
    let l = new_loop(&dir, |l| (l.more.agent, l.more.spend_usd) = ("codex".into(), 0.0));
    let run = start_loop(w.hub(), &l.id, &dir).unwrap();
    assert!(db::run(&run.id).unwrap().live());
    let launched = w.hosted.launched().pop().unwrap();
    assert_eq!(launched.agent, Agent::Codex);
    assert_eq!(launched.permissions, "", "Codex has no auto mode: its own config's approvals");

    // A loop that names no agent: Claude Code, in auto mode, as before.
    let other = w.home().join("proj2");
    std::fs::create_dir_all(&other).unwrap();
    let other = other.to_string_lossy().to_string();
    let l = new_loop(&other, |l| l.more.name = "claude loop".into());
    start_loop(w.hub(), &l.id, &other).unwrap();
    let launched = w.hosted.launched().pop().unwrap();
    assert_eq!((launched.agent, launched.permissions.as_str()), (Agent::Claude, "auto"));
}

#[test]
fn a_codex_block_written_in_a_claude_chat_in_its_folder_gets_a_codex() {
    let w = World::new();
    let dir = folder(&w);
    let opts = StartOpts { hosted: true, ..Default::default() };
    let chat = start_session_with(w.hub(), "claude", &dir, "", "claude-chat", &opts).unwrap()["session_id"].as_str().unwrap().to_string();
    let draft = serde_json::json!({ "name": "Codex loop", "goal": "Make the tests pass", "done_when": "the tests pass", "project": "proj", "folder": dir, "check": "", "agent": "codex" });
    let started = w.hub().loop_start_draft(&chat, &draft, false).unwrap();
    assert_ne!(started.run.session_id, chat, "the Claude chat doesn't lead a loop on Codex");
    assert_eq!(w.hosted.launched().pop().unwrap().agent, Agent::Codex);

    // A block naming no agent, in a chat of its folder: that chat leads it, as before.
    let here = w.home().join("proj3");
    std::fs::create_dir_all(&here).unwrap();
    let here = here.to_string_lossy().to_string();
    let draft = serde_json::json!({ "name": "Here loop", "goal": "Make the tests pass", "done_when": "the tests pass", "project": "proj", "folder": here, "check": "" });
    let chat2 = start_session_with(w.hub(), "claude", &here, "", "claude-chat-2", &opts).unwrap()["session_id"].as_str().unwrap().to_string();
    assert_eq!(w.hub().loop_start_draft(&chat2, &draft, false).unwrap().run.session_id, chat2);
}

#[test]
fn a_loop_on_codex_or_pi_or_in_a_codex_session_has_no_teammates() {
    let mate = || vec![db::Mate { name: "alpha".into(), files: vec!["src/a.rs".into()], ..Default::default() }];
    for (agent, name) in [("codex", "Codex"), ("pi", "Pi")] {
        let mut m = db::More { agent: agent.into(), mates: mate(), spend_usd: if agent == "codex" { 0.0 } else { 10.0 }, ..Default::default() };
        assert_eq!(crate::ipc::check_more(&mut m).unwrap_err(), format!("Teammates: a loop on {name} can't have any yet: a loop's teammates are Claude Code's own. Take them out, or run it on Claude Code."));
    }
    let mut m = db::More { mates: mate(), ..Default::default() };
    assert!(crate::ipc::check_more(&mut m).is_ok(), "Claude Code runs teammates");

    // A loop with teammates set to run in a Codex session: refused as it starts.
    let w = World::new();
    let dir = folder(&w);
    let opts = StartOpts { hosted: true, ..Default::default() };
    let sid = start_session_with(w.hub(), "codex", &dir, "", "codex-chat", &opts).unwrap()["session_id"].as_str().unwrap().to_string();
    let l = new_loop(&dir, |l| {
        l.session_id = Some(sid.clone());
        l.more.mates = mate();
    });
    assert!(start_loop(w.hub(), &l.id, &dir).unwrap_err().starts_with("Teammates: a loop on Codex can't have any"));
}

#[test]
fn a_loop_runs_in_a_codex_session_and_one_drafted_from_a_codex_chat_runs_on_codex() {
    let w = World::new();
    let dir = folder(&w);
    let opts = StartOpts { hosted: true, ..Default::default() };
    let sid = start_session_with(w.hub(), "codex", &dir, "", "codex-chat", &opts).unwrap()["session_id"].as_str().unwrap().to_string();
    let l = new_loop(&dir, |l| (l.session_id, l.more.spend_usd) = (Some(sid.clone()), 0.0));
    let run = start_loop(w.hub(), &l.id, &dir).unwrap();
    assert_eq!(db::run(&run.id).unwrap().session_id, sid, "its own session leads it");

    let draft = w.hub().loop_draft(&sid).unwrap();
    assert_eq!(draft.more.agent, "codex");
    assert_eq!(draft.more.spend_usd, 0.0, "no spend limit: Codex reports no cost");
}

#[test]
fn a_loop_on_codex_has_no_spend_limit() {
    let why = "Codex doesn't report cost, so a Codex loop stops on rounds and time, not spend: leave Spend empty for it.";
    let mut m = db::More { agent: "codex".into(), spend_usd: 15.0, ..Default::default() };
    assert_eq!(crate::ipc::check_more(&mut m).unwrap_err(), why, "saved with one: refused, saying why");
    let mut m = db::More { agent: "codex".into(), spend_usd: 0.0, ..Default::default() };
    assert!(crate::ipc::check_more(&mut m).is_ok());
    let mut m = db::More { spend_usd: 0.0, ..Default::default() };
    assert!(crate::ipc::check_more(&mut m).is_err(), "Claude Code's loops still need one");

    // Set to run in a Codex session with one: refused as it starts.
    let w = World::new();
    let dir = folder(&w);
    let opts = StartOpts { hosted: true, ..Default::default() };
    let sid = start_session_with(w.hub(), "codex", &dir, "", "codex-chat", &opts).unwrap()["session_id"].as_str().unwrap().to_string();
    let l = new_loop(&dir, |l| (l.session_id, l.more.spend_usd) = (Some(sid.clone()), 15.0));
    assert_eq!(start_loop(w.hub(), &l.id, &dir).unwrap_err(), why);
}

#[test]
fn a_drafted_cue_loop_block_that_says_codex_is_saved_and_started_on_codex() {
    let w = World::new();
    let dir = folder(&w);
    let draft = serde_json::json!({ "name": "Codex loop", "goal": "Make the tests pass", "done_when": "the tests pass", "project": "proj", "folder": dir, "check": "", "agent": "Codex" });
    // Drafted in a chat that can't lead it (none Cue knows): a new session in its folder, on the agent it says.
    let started = w.hub().loop_start_draft("no-such-chat", &draft, false).unwrap();
    let l = db::loops().into_iter().find(|l| l.id == db::run(&started.run.id).unwrap().loop_id).unwrap();
    assert_eq!(l.more.agent, "codex", "the block's agent is kept on the loop it makes");
    assert_eq!(w.hosted.launched().pop().unwrap().agent, Agent::Codex);
}

#[test]
fn a_cue_loop_block_naming_no_agent_in_a_codex_chat_is_a_codex_loop_with_no_spend_limit() {
    let w = World::new();
    let dir = folder(&w);
    let opts = StartOpts { hosted: true, ..Default::default() };
    let sid = start_session_with(w.hub(), "codex", &dir, "", "codex-chat", &opts).unwrap()["session_id"].as_str().unwrap().to_string();
    // The lead wrote a spend, as a Claude chat's would: it isn't refused for it.
    let draft = serde_json::json!({ "name": "Here loop", "goal": "Make the tests pass", "done_when": "the tests pass", "project": "proj", "folder": dir, "check": "", "spend_usd": 15 });
    let started = w.hub().loop_start_draft(&sid, &draft, false).unwrap();
    assert_eq!(started.run.session_id, sid, "the Codex chat leads it");
    let l = db::loops().into_iter().find(|l| l.id == db::run(&started.run.id).unwrap().loop_id).unwrap();
    assert_eq!((l.more.agent.as_str(), l.more.spend_usd), ("codex", 0.0));

    // One that says Claude Code, from the same chat: not this chat's, and a new Claude Code with its spend limit.
    let other = w.home().join("proj2");
    std::fs::create_dir_all(&other).unwrap();
    let draft = serde_json::json!({ "name": "Claude loop", "goal": "Make the tests pass", "done_when": "the tests pass", "project": "proj", "folder": other.to_string_lossy(), "check": "", "spend_usd": 15, "agent": "claude" });
    let started = w.hub().loop_start_draft(&sid, &draft, false).unwrap();
    let l = db::loops().into_iter().find(|l| l.id == db::run(&started.run.id).unwrap().loop_id).unwrap();
    assert_eq!((l.more.agent.as_str(), l.more.spend_usd), ("", 15.0));
    assert_eq!(w.hosted.launched().pop().unwrap().agent, Agent::Claude);
}
