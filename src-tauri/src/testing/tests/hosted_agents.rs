//! Sessions Cue hosts, continued from hosted.rs: their names (a rename, Claude Code's list), Pi and Codex hosted,
//! the agents' own commands and screens, MCP, a few edges of a turn (the usage limit, a prompt suggestion), moving a
//! Pi out to a terminal, and another session's message.

use super::hosted::{running, started, takes, turn_ends};
use crate::hosted::{HostedEvent, Start};
use crate::ipc::{move_to_terminal_now, start_session_with, StartOpts};
use crate::testing::{Transcript, World};
use serde_json::{json, Value};

/// What Claude reports for a `/rename` it ran: a turn of one line, no model.
fn renamed_turn(w: &World, sid: &str, name: &str) {
    w.hosted_says(sid, HostedEvent::TurnStarted);
    w.hosted_says(sid, HostedEvent::Said { text: format!("Session renamed to: {name}"), agent: None });
    w.hosted_says(sid, HostedEvent::TurnEnded { text: format!("Session renamed to: {name}"), failed: false, cost_usd: 0.0, unprompted: true });
    w.settle();
}

#[test]
fn renaming_it_sends_claude_its_rename_and_the_turn_that_reports_it_isnt_shown() {
    let w = World::new();
    let sid = started(&w, "");
    assert_eq!(w.hub().rename(&sid, "cue-hosted-test"), Ok("Renamed".to_string()));
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), "/rename cue-hosted-test".to_string())), "Claude Code's own list gets the name");
    assert!(w.terminal.typed(&sid).is_empty());
    renamed_turn(&w, &sid, "cue-hosted-test");
    let snap = w.snapshot();
    let row = snap.session(&sid).clone();
    assert_eq!(row["name"], "cue-hosted-test");
    assert!(row["rename_error"].is_null(), "no notice that it couldn't be told: {row}");
    assert_ne!(row["state"], "working", "{row}");
    assert!(!row.to_string().contains("Session renamed to"), "the rename's turn isn't in its chat: {row}");
    // Its next real turn is shown as ever.
    w.send_to(&sid, "go");
    takes(&w, &sid, "go");
    turn_ends(&w, &sid, "Done.");
    assert!(w.snapshot().session(&sid).to_string().contains("Done."));
}

#[test]
fn renaming_it_mid_turn_sends_the_rename_when_the_turn_ends() {
    let w = World::new();
    let sid = running(&w, "go");
    assert_eq!(w.hub().rename(&sid, "later-name"), Ok("Renamed · Claude Code gets it when this turn ends".to_string()));
    assert!(!w.hosted.sent().iter().any(|(_, t)| t.starts_with("/rename")), "not into the middle of its work");
    turn_ends(&w, &sid, "Done.");
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), "/rename later-name".to_string())));
}

#[test]
fn its_name_is_on_claudes_command_line_when_it_starts_and_when_it_starts_again() {
    let mut w = World::new();
    let sid = started(&w, "");
    let first = w.hosted.launched()[0].args.clone();
    assert!(first.windows(2).any(|a| a == ["-n", "trial"]), "named as + New named it: {first:?}");
    w.hub().rename(&sid, "renamed-since").unwrap();
    w.relaunch();
    w.send_to(&sid, "hello");
    let again = w.hosted.launched().last().unwrap().args.clone();
    assert!(again.windows(2).any(|a| a == ["-n", "renamed-since"]), "started again under the name Cue shows: {again:?}");
    assert_eq!(again.iter().filter(|a| *a == "-n").count(), 1);
}

/// Claude Code's list showing `sid` under `name`, `made_up` by its process or not, `status` as it reports it.
fn listed_as(sid: &str, name: &str, made_up: bool, status: &str) -> crate::live::Quiet {
    crate::live::Quiet { session_id: sid.into(), harness: "claude".into(), name: name.into(), generated: made_up, cwd: String::new(), pid: 1, status: status.into(), waiting_for: String::new(), since_ms: 0 }
}

#[test]
fn one_running_under_a_made_up_name_is_sent_cues_name_once_it_is_idle() {
    let w = World::new();
    let sid = running(&w, "go");
    let renames = || w.hosted.sent().into_iter().filter(|(s, t)| *s == sid && t.starts_with("/rename")).map(|(_, t)| t).collect::<Vec<_>>();
    // Started before Cue passed names on: Claude Code lists it as "cue-5b".
    crate::live::set_claude(vec![listed_as(&sid, "cue-5b", true, "busy")]);
    w.hub().refresh_activity();
    assert!(renames().is_empty(), "not into its work");
    turn_ends(&w, &sid, "Done.");
    crate::live::set_claude(vec![listed_as(&sid, "cue-5b", true, "idle")]);
    w.hub().refresh_activity();
    w.hub().refresh_activity();
    assert_eq!(renames(), ["/rename trial"], "once, under the name Cue shows");
    renamed_turn(&w, &sid, "trial");
    // Claude Code took it: nothing more is sent.
    crate::live::set_claude(vec![listed_as(&sid, "trial", false, "idle")]);
    w.hub().refresh_activity();
    assert_eq!(renames().len(), 1);
    assert_eq!(w.snapshot().session(&sid)["name"], "trial");
    crate::live::set_claude(vec![]);
}

#[test]
fn one_paused_before_claude_wrote_anything_starts_new_under_its_id_not_a_resume_that_fails() {
    let mut w = World::new();
    let sid = started(&w, "");
    w.relaunch();
    w.send_to(&sid, "hello");
    assert_eq!(w.hosted.launched().last().map(|l| l.start.clone()), Some(Start::New(sid.clone())), "no conversation to resume yet");
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), "hello".to_string())));
}

#[test]
fn a_message_claude_exits_before_taking_is_marked_not_sent() {
    let w = World::new();
    let sid = running(&w, "go");
    turn_ends(&w, &sid, "Done.");
    w.send_to(&sid, "and the docs?");
    assert_eq!(w.snapshot().last_yours(&sid)["pending"], true);
    w.hosted.exits(&sid);
    w.hosted_says(&sid, HostedEvent::Exited { code: Some(1), during_turn: false, last_words: String::new() });
    let last = w.snapshot().last_yours(&sid).clone();
    assert_eq!((last["text"].as_str(), last["unsent"].as_bool()), (Some("and the docs?"), Some(true)), "Send again, not a message that silently went nowhere: {last}");
}

#[test]
fn a_reply_to_its_card_goes_straight_to_it_and_settles_when_taken() {
    let w = World::new();
    let sid = running(&w, "go");
    turn_ends(&w, &sid, "Done.");
    let id = w.snapshot().card(&sid)["id"].as_str().unwrap().to_string();
    let r = w.ask(json!({ "type": "reply", "id": id, "text": "next step", "images": [] }));
    assert_eq!(r["detail"], "sent", "{r}");
    assert!(w.snapshot().cards_of(&sid).is_empty(), "the card is answered");
    assert_eq!(w.snapshot().last_yours(&sid)["pending"], true, "on its way until Claude takes it");
    w.hosted_says(&sid, HostedEvent::Taken { text: "next step".into() });
    assert!(w.snapshot().last_yours(&sid)["pending"].is_null());
    assert_eq!(w.snapshot().state(&sid), "working");
}

/// A Pi session started hosted by + New with `message`: its id.
fn pi_started(w: &World, message: &str, perm: &str) -> String {
    let opts = StartOpts { hosted: true, perm: perm.into(), ..Default::default() };
    let r = start_session_with(w.hub(), "pi", &w.home().to_string_lossy(), message, "", &opts).unwrap();
    r["session_id"].as_str().unwrap().to_string()
}

#[test]
fn pi_starts_hosted_with_its_gate_as_chosen_and_takes_its_first_message() {
    let w = World::new();
    let sid = pi_started(&w, "add a test", "skip");
    let l = w.hosted.launched().pop().unwrap();
    assert_eq!((l.agent, l.permissions.as_str()), (crate::hosted::Agent::Pi, "skip"));
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), "add a test".to_string())));
    let s = w.snapshot();
    assert_eq!(s.session(&sid)["harness"], "pi");
    w.turn_starts(&sid);
    assert_eq!(w.snapshot().state(&sid), "working");
    w.hosted_says(&sid, HostedEvent::TurnEnded { text: "Added it.".into(), failed: false, cost_usd: 0.002, unprompted: false });
    w.settle();
    let s = w.snapshot();
    assert_eq!(s.state(&sid), "waiting");
    assert_eq!(s.card(&sid)["message"], "Added it.");
}

/// Its gate (Cue's Pi extension) asks over Cue's socket, as a terminal Pi's does: a card, answered there,
/// never closed as "answered in its terminal" (it has none).
#[test]
fn a_hosted_pis_gate_asks_on_a_card_and_gets_the_answer() {
    let w = World::new();
    let sid = pi_started(&w, "clean up", "ask");
    let pid = w.hub().session_origin(&sid).unwrap().agent_pid.unwrap();
    let ask = w.session(&sid).pi().hosted().running_as(pid).in_folder(w.home()).ask_bash("rm -rf build");
    w.advance(60_000);
    w.settle();
    assert!(ask.told().is_none(), "still waiting for you");
    assert!(w.snapshot().session(&sid)["hosted"].as_bool().unwrap_or(false), "still the hosted session");
    w.answer(&ask.id, json!({ "behavior": "allow" }));
    assert_eq!(ask.told().unwrap()["behavior"], "allow");
}

#[test]
fn a_paused_pi_picks_its_conversation_up_by_id_on_your_next_message() {
    let mut w = World::new();
    let sid = pi_started(&w, "", "");
    w.relaunch();
    w.send_to(&sid, "carry on");
    let l = w.hosted.launched().pop().unwrap();
    assert_eq!((l.agent, l.start), (crate::hosted::Agent::Pi, Start::Resume(sid.clone())), "Pi resumes by id even before it wrote anything");
    assert_eq!(w.hosted.sent().last(), Some(&(sid, "carry on".to_string())));
}

#[test]
fn a_message_the_agent_turns_down_offers_send_again_with_why() {
    let w = World::new();
    let sid = pi_started(&w, "", "");
    w.send_to(&sid, "carry on");
    w.hosted_says(&sid, HostedEvent::NotTaken { text: "carry on".into(), why: "No API key found for deepseek.".into() });
    let last = w.snapshot().last_yours(&sid);
    assert_eq!(last["unsent"], true, "{last}");
    assert!(last["delivery"].to_string().contains("No API key found"), "{last}");
}

/// Cue killed before it could close its hosted agents: the next Cue ends the processes they ran as, if they still
/// run on their own, before any is started again.
#[test]
fn the_next_cue_ends_what_its_hosted_sessions_ran_as() {
    let mut w = World::new();
    let a = pi_started(&w, "go", "");
    let b = running(&w, "go");
    let pids: Vec<i32> = [&a, &b].iter().map(|s| w.hub().session_origin(s).unwrap().agent_pid.unwrap()).collect();
    w.relaunch();
    let mut ended = w.hosted.ended_left();
    ended.sort();
    assert_eq!(ended, { let mut p = pids; p.sort(); p });
}

/// Codex picks a new conversation's id: the session is known by it from the start, with its rollout file, and its
/// model goes in what Cue sends it rather than on its command line.
#[test]
fn codex_starts_hosted_under_the_id_it_picks_and_resumes_by_it() {
    let mut w = World::new();
    let opts = StartOpts { hosted: true, perm: "edits".into(), extra: "--model gpt-6 -c model_reasoning_effort=high".into(), ..Default::default() };
    let r = start_session_with(w.hub(), "codex", &w.home().to_string_lossy(), "add a test", "", &opts).unwrap();
    let sid = r["session_id"].as_str().unwrap().to_string();
    assert!(sid.starts_with("codex-"), "Codex's own id: {sid}");
    let l = w.hosted.launched().pop().unwrap();
    assert_eq!((l.agent, l.permissions.as_str()), (crate::hosted::Agent::Codex, "edits"));
    // Yours, then Cue's lines as its developer instructions (#1711); the model isn't an argument.
    assert_eq!(l.args.len(), 4, "{:?}", l.args);
    assert_eq!(l.args[..3], ["-c", "model_reasoning_effort=high", "-c"]);
    assert!(l.args[3].starts_with("developer_instructions=\"# Working in Cue") && l.args[3].contains("CREW: <short-name>"), "{}", l.args[3]);
    assert!(!l.args.iter().any(|a| a.contains("gpt-6")), "the model isn't an argument");
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), "add a test".to_string())));
    let o = w.hub().session_origin(&sid).unwrap();
    assert_eq!((o.harness.as_str(), o.transcript_path.as_str()), ("codex", &*crate::testing::codex_log(&sid).to_string_lossy()));
    w.hosted_says(&sid, HostedEvent::TurnStarted);
    w.hosted_says(&sid, HostedEvent::TurnEnded { text: "Added it.".into(), failed: false, cost_usd: 0.0, unprompted: false });
    w.settle();
    assert_eq!(w.snapshot().card(&sid)["message"], "Added it.");
    w.relaunch();
    w.send_to(&sid, "and the docs");
    assert_eq!(w.hosted.launched().pop().unwrap().start, Start::Resume(sid));
}

/// Quitting asks first only when it would end something: sessions Cue runs itself, mid-turn first by their names.
/// Those cue-host runs go on without Cue, so they aren't named.
#[test]
fn quitting_names_the_sessions_cue_runs_itself_mid_turn_first_and_not_those_the_host_runs() {
    let w = World::new();
    assert!(w.hub().ends_with_cue().is_empty(), "nothing hosted: nothing to ask");
    let idle = started(&w, "");
    let busy = running(&w, "go");
    let hosted = running(&w, "and you");
    w.hosted.under_host(&hosted);
    let ends = w.hub().ends_with_cue();
    let seen: Vec<(&str, bool)> = ends.iter().map(|e| (e.session_id.as_str(), e.mid_turn)).collect();
    assert_eq!(seen, [(busy.as_str(), true), (idle.as_str(), false)], "{ends:?}");
    assert!(ends.iter().all(|e| !e.name.is_empty()), "each has a name to show: {ends:?}");
    turn_ends(&w, &busy, "Done.");
    assert!(w.hub().ends_with_cue().iter().all(|e| !e.mid_turn), "its turn over, nothing is cut off");
}

#[test]
fn one_of_claude_codes_own_screens_says_what_to_run_in_a_terminal_and_the_session_never_gets_it() {
    let w = World::new();
    let sid = started(&w, "");
    w.hosted_says(&sid, HostedEvent::Started { session_id: sid.clone(), model: "opus".into(), slash_commands: vec!["compact".into()], terminal_only: vec!["statusline".into()] });
    let before = w.hosted.sent().len();
    let tabs = w.launcher.launched().len();
    for (typed, name) in [("/config", "config"), ("/login", "login"), ("/statusline", "statusline")] {
        let said = w.send_to(&sid, typed).to_string();
        assert!(said.contains(&format!("not sent: /{name} is one of Claude Code's own screens")), "the chat shows it as not sent, saying why: {said}");
        assert!(said.contains(&format!("run claude {typed} in a terminal in {}", w.home().to_string_lossy())), "{said}");
    }
    assert_eq!(w.launcher.launched().len(), tabs, "Cue opens nothing");
    assert_eq!(w.hosted.sent().len(), before, "none of them went to the session");
    // Mid-turn too: answered now, not kept for the turn's end.
    takes(&w, &sid, "go");
    let said = w.send_to(&sid, "/config").to_string();
    assert!(said.contains("not sent: /config"), "{said}");
    assert!(w.snapshot().session(&sid)["held"].is_null(), "nothing kept for later");
    turn_ends(&w, &sid, "Done.");
    // An ordinary command still goes to it.
    w.send_to(&sid, "/compact");
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), "/compact".to_string())));
}

#[test]
fn claude_codes_own_screens_are_in_the_slash_menu_marked_as_for_a_terminal_and_mcp_as_cues() {
    let w = World::new();
    let sid = started(&w, "");
    w.hosted_says(&sid, HostedEvent::Started { session_id: sid.clone(), model: "opus".into(), slash_commands: vec!["compact".into()], terminal_only: vec!["statusline".into()] });
    // What Claude Code's headless mode lists for the folder: none of its own screens.
    let cmd = |n: &str| crate::commands::Cmd { name: n.into(), kind: "command".into(), desc: n.into(), hint: String::new(), args: vec![] };
    crate::db::set_commands(&w.home().to_string_lossy(), crate::model::now_ms(), &[cmd("compact"), cmd("mcp")]);
    let menu = crate::ipc::commands_of(w.hub(), &sid, false);
    let kind = |n: &str| menu["list"].as_array().unwrap().iter().find(|c| c["name"] == n).map(|c| c["kind"].as_str().unwrap_or_default().to_string());
    assert_eq!(kind("login").as_deref(), Some("terminal"), "{menu}");
    assert_eq!(kind("config").as_deref(), Some("terminal"));
    assert_eq!(kind("statusline").as_deref(), Some("terminal"), "what Claude reported at its start");
    assert_eq!(kind("compact").as_deref(), Some("command"), "it runs headless");
    assert_eq!(kind("mcp").as_deref(), Some("cue"), "Cue's own MCP servers list");
}

/// A hosted `agent` session started by + New in the World's folder: its id.
pub(super) fn started_as(w: &World, agent: &str) -> String {
    let opts = StartOpts { hosted: true, ..Default::default() };
    let r = start_session_with(w.hub(), agent, &w.home().to_string_lossy(), "", "trial", &opts).unwrap();
    r["session_id"].as_str().unwrap().to_string()
}

#[test]
fn pis_and_codexs_own_commands_never_reach_the_model_sign_in_says_what_to_run_and_the_rest_is_refused() {
    let w = World::new();
    let pi = started_as(&w, "pi");
    let before = w.hosted.sent().len();
    let tabs = w.launcher.launched().len();
    let said = w.send_to(&pi, "/login anthropic");
    assert!(said.to_string().contains("run pi --no-session in a terminal"), "Pi itself, to type it in: {said}");
    assert!(said.to_string().contains("then type /login anthropic there"), "{said}");
    let refused = w.send_to(&pi, "/tree");
    assert!(refused.to_string().contains("a session in Cue doesn't have"), "{refused}");
    assert_eq!(w.hosted.sent().len(), before, "neither went to Pi as a message");
    w.send_to(&pi, "/plan:mode");
    assert_eq!(w.hosted.sent().last(), Some(&(pi.clone(), "/plan:mode".to_string())), "an extension's command does");
    let codex = started_as(&w, "codex");
    assert!(w.send_to(&codex, "/login").to_string().contains("run codex login in a terminal"));
    assert_eq!(w.launcher.launched().len(), tabs, "Cue opens nothing");
    w.hosted.answers_control("model/list", Ok(json!({ "data": [{ "model": "test-model", "displayName": "Test model" }], "nextCursor": null })));
    assert!(w.send_to(&codex, "/model").to_string().contains("/model <model>"));
}

#[test]
fn hosted_codex_models_are_picked_and_changed_without_sending_a_prompt() {
    let w = World::new();
    let sid = started_as(&w, "codex");
    w.hosted.answers_control("model/list", Ok(json!({ "data": [
        { "model": "test-model", "displayName": "Test model", "description": "Available model" },
        { "model": "hidden-model", "hidden": true }
    ], "nextCursor": null })));
    let menu = crate::ipc::commands_of(w.hub(), &sid, false);
    let model = menu["list"].as_array().unwrap().iter().find(|c| c["name"] == "model").unwrap();
    assert_eq!(model["kind"], "cue");
    assert_eq!(model["args"].as_array().unwrap().len(), 1);
    assert_eq!(model["args"][0]["value"], "test-model");
    let before = w.hosted.sent().len();
    let changed = w.send_to(&sid, "/model test-model").to_string();
    assert!(changed.contains("Model set to test-model"), "{changed}");
    assert_eq!(crate::config::load()["codex_models"][&sid], "test-model");
    let invalid = w.send_to(&sid, "/model unknown").to_string();
    assert!(invalid.contains("hasn't offered"), "{invalid}");
    w.hosted.answers_control("model/list", Err("model unavailable".into()));
    assert!(w.send_to(&sid, "/model test-model").to_string().contains("model unavailable"));
    assert_eq!(w.hosted.sent().len(), before);
    w.send_to(&sid, "do the task");
    assert_eq!(w.hosted.models().last(), Some(&(sid.clone(), "test-model".into())));
    w.hosted.exits(&sid);
    w.send_to(&sid, "carry on after restarting");
    assert_eq!(w.hosted.models().last(), Some(&(sid, "test-model".into())));
}

#[test]
fn mcp_in_a_hosted_session_asks_its_claude_code_directly_and_a_paused_one_says_so() {
    let w = World::new();
    let sid = running(&w, "go");
    w.hosted.answers_control("mcp_status", Ok(json!({ "mcpServers": [{ "name": "claude.ai Gmail", "status": "needs-auth", "config": { "type": "claudeai-proxy" } }] })));
    let live = crate::ipc::mcp_live_of(w.hub(), &sid).unwrap();
    assert_eq!(live["servers"][0]["status"], "needs-auth");
    assert_eq!(live["pinned"], false, "it runs with its folder's servers");
    let sel = crate::logs::mcp::selection_path(&sid);
    std::fs::create_dir_all(sel.parent().unwrap()).unwrap();
    std::fs::write(&sel, r#"{"mcpServers":{"linear":{"type":"http","url":"https://mcp.linear.app/mcp"}}}"#).unwrap();
    assert_eq!(crate::ipc::mcp_live_of(w.hub(), &sid).unwrap()["pinned"], true, "picked for it alone: the list says so");
    w.hosted.answers_control("mcp_authenticate", Ok(json!({ "authUrl": "https://claude.ai/sign-in", "callbackExpected": false })));
    let signed = crate::ipc::mcp_act_on(w.hub(), &sid, "claude.ai Gmail", "sign-in", true).unwrap();
    assert_eq!(signed, json!({ "url": "https://claude.ai/sign-in", "paste_back": false }), "on this Mac: nothing to paste back");
    crate::ipc::mcp_act_on(w.hub(), &sid, "claude.ai Gmail", "off", true).unwrap();
    let asked: Vec<Value> = w.hosted.controls().into_iter().map(|(s, b)| { assert_eq!(s, sid); b }).collect();
    assert!(asked.contains(&json!({ "subtype": "mcp_toggle", "serverName": "claude.ai Gmail", "enabled": false })), "{asked:?}");
    assert!(w.hosted.sent().iter().all(|(_, t)| t == "go"), "nothing went to it as a message");
    // A page of Claude Code's own (another kind of server): pasted back when the browser isn't on this Mac.
    w.hosted.answers_control("mcp_authenticate", Ok(json!({ "authUrl": "https://auth.example/x", "callbackExpected": true })));
    assert_eq!(crate::ipc::mcp_act_on(w.hub(), &sid, "x", "sign-in", true).unwrap()["paste_back"], false, "this Mac's browser reaches it");
    assert_eq!(crate::ipc::mcp_act_on(w.hub(), &sid, "x", "sign-in", false).unwrap()["paste_back"], true, "another device's doesn't");
    // Its refusal comes back as it said it.
    w.hosted.answers_control("mcp_reconnect", Err("Server not found: x".into()));
    assert_eq!(crate::ipc::mcp_act_on(w.hub(), &sid, "x", "reconnect", true), Err("Server not found: x".into()));
    // Paused: the ⋯ menu's count starts nothing (its open list does: mcp_switches.rs).
    w.hosted.exits(&sid);
    assert!(crate::ipc::mcp_live_running(w.hub(), &sid).unwrap_err().contains("paused"));
}

/// #1530: a switch flipped on a session on another machine answers with the server's state once it's done, says
/// plainly why when it isn't, with what to do, and every step is logged.
#[test]
fn a_switch_on_another_machine_answers_with_its_new_state_or_says_why_not_and_each_step_is_logged() {
    let w = World::new();
    let sid = running(&w, "go");
    w.hub().write(|st| {
        if let Some(s) = st.sessions.get_mut(&sid) {
            s.origin.machine = "box".into();
        }
    });
    w.hosted.answers_control("mcp_toggle", Ok(json!({})));
    w.hosted.answers_control("mcp_status", Ok(json!({ "mcpServers": [{ "name": "linear", "status": "disabled" }] })));
    assert_eq!(crate::ipc::mcp_act_on(w.hub(), &sid, "linear", "off", true).unwrap(), json!({ "status": "disabled" }));
    let log = crate::ipc::mcp_log::kept().join("\n");
    for step in ["\"linear\" off asked, on box", "\"linear\" off answered in", "\"linear\" off confirmed: it's disabled now"] {
        assert!(log.contains(step), "{step} in:\n{log}");
    }
    // Claude Code there never answered: said so, with what to do.
    w.hosted.answers_control("mcp_toggle", Err("no answer in 20 s".into()));
    let why = crate::ipc::mcp_act_on(w.hub(), &sid, "linear", "on", true).unwrap_err();
    assert!(why.contains("no answer in 20 s") && why.contains("Restart session"), "{why}");
    assert!(crate::ipc::mcp_log::kept().iter().any(|l| l.contains("\"linear\" on not done after") && l.contains("no answer in 20 s")));
    // The machine out of reach: said as it is.
    w.hosted.answers_control("mcp_toggle", Err("Cue can't reach the machine right now".into()));
    assert!(crate::ipc::mcp_act_on(w.hub(), &sid, "linear", "on", true).unwrap_err().starts_with("Cue can't reach the machine"));
}

#[test]
fn a_session_on_another_machine_lists_every_server_its_own_claude_code_has_and_nothing_of_this_macs() {
    let w = World::new();
    let sid = running(&w, "go");
    // It runs on "box", whose Claude Code has servers this Mac doesn't: a server of its own (off) and seven claude.ai
    // connectors, some connected, the rest waiting for a sign-in (#1277: only the first five were seen).
    w.hub().write(|st| {
        if let Some(s) = st.sessions.get_mut(&sid) {
            s.origin.machine = "box".into();
        }
    });
    let there = [
        ("box-only-db", "disabled", "stdio"),
        ("claude.ai Claude Docs", "connected", "claudeai-proxy"),
        ("claude.ai TradingView", "connected", "claudeai-proxy"),
        ("claude.ai Microsoft 365", "needs-auth", "claudeai-proxy"),
        ("claude.ai Linear", "needs-auth", "claudeai-proxy"),
        ("claude.ai Gmail", "needs-auth", "claudeai-proxy"),
        ("claude.ai Google Calendar", "needs-auth", "claudeai-proxy"),
        ("claude.ai Google Drive", "needs-auth", "claudeai-proxy"),
    ];
    let status: Vec<Value> = there.iter().map(|(n, s, t)| json!({ "name": n, "status": s, "config": { "type": t }, "tools": if *s == "connected" { json!([{ "name": "read" }]) } else { json!([]) } })).collect();
    w.hosted.answers_control("mcp_status", Ok(json!({ "mcpServers": status })));
    let live = crate::ipc::mcp_live_of(w.hub(), &sid).unwrap();
    let got: Vec<(String, String)> = live["servers"].as_array().unwrap().iter().map(|s| (s["name"].as_str().unwrap().to_string(), s["status"].as_str().unwrap().to_string())).collect();
    let want: Vec<(String, String)> = there.iter().map(|(n, s, _)| (n.to_string(), s.to_string())).collect();
    assert_eq!(got, want, "every server the machine's Claude Code has, in its order and state, and nothing added");
    // Asked of the session there, every time the same: nothing comes from this Mac's settings or its folders.
    assert_eq!(crate::ipc::mcp_live_of(w.hub(), &sid).unwrap()["servers"], live["servers"]);
    assert!(w.hosted.controls().iter().all(|(s, b)| s == &sid && b["subtype"] == "mcp_status"));
    assert_eq!(crate::ipc::mcp_for_session(w.hub(), &sid).unwrap_err(), "on another machine: change it there", "this Mac's list is never read for it");
}

#[test]
fn a_hosted_session_picked_to_run_some_servers_gets_its_folders_back_and_resumes_hosted_with_them() {
    let w = World::new();
    let sid = running(&w, "go");
    turn_ends(&w, &sid, "Done.");
    let sel = crate::logs::mcp::selection_path(&sid);
    std::fs::create_dir_all(sel.parent().unwrap()).unwrap();
    std::fs::write(&sel, r#"{"mcpServers":{"linear":{"type":"http","url":"https://mcp.linear.app/mcp"}}}"#).unwrap();
    crate::ipc::mcp_apply_clear_for(w.hub(), &sid).unwrap();
    assert!(!sel.exists(), "its own pick is gone");
    let again = w.hosted.launched().last().cloned().unwrap();
    assert_eq!(again.start, Start::Resume(sid.clone()), "the same conversation");
    assert!(!again.args.iter().any(|a| a == "--strict-mcp-config" || a == "--mcp-config"), "with its folder's servers: {:?}", again.args);
    assert!(w.hub().hosted_origin(&sid).is_some(), "still hosted");
}

/// Claude's prompt suggestion, said after the turn's result: on the session while it waits on you, gone once it's
/// back at work.
#[test]
fn a_prompt_suggestion_waits_with_the_session_and_goes_when_it_works_again() {
    let w = World::new();
    let sid = running(&w, "write is_even");
    turn_ends(&w, &sid, "Done. Should I also add unit tests?");
    w.hosted_says(&sid, HostedEvent::Suggested { text: "yes, add tests".into() });
    let s = w.snapshot();
    assert_eq!(s.session(&sid)["suggestion"], "yes, add tests", "{}", s.session(&sid));
    w.send_to(&sid, "no, commit it");
    w.turn_starts(&sid);
    let s = w.snapshot();
    assert_eq!(s.state(&sid), "working");
    assert!(s.session(&sid)["suggestion"].is_null(), "{}", s.session(&sid));
}

#[test]
fn move_to_terminal_resumes_a_hosted_pi_with_pi_not_claude_code() {
    let w = World::new();
    let pi = started_as(&w, "pi");
    w.hosted_says(&pi, HostedEvent::TurnEnded { text: "Done.".into(), failed: false, cost_usd: 0.0, unprompted: false });
    w.settle();
    move_to_terminal_now(w.hub(), &pi).unwrap();
    let l = w.launcher.last();
    assert!(l.line.contains(&format!("pi --session '{pi}'")) && !l.line.contains("claude"), "{}", l.line);
    assert!(l.machine.is_empty(), "a plain tab of your terminal app on this Mac");
    assert_eq!(w.hub().session_origin(&pi).unwrap().harness, "pi", "still Pi, now in a terminal");
}

#[test]
fn move_to_terminal_waits_while_it_works() {
    let w = World::new();
    let sid = running(&w, "go");
    let why = move_to_terminal_now(w.hub(), &sid).unwrap_err();
    assert!(why.contains("working"), "{why}");
    assert!(w.hosted.closed().is_empty(), "left running");
}

/// A turn that ends on the usage limit (Claude's reply an API error typed "rate_limit", then its end) is stopped on
/// the limit, with its reset time, and gets Cue's carry-on a minute after the reset, as a terminal session does.
#[test]
fn a_turn_that_ends_on_the_usage_limit_is_limited_and_carries_on_after_the_reset() {
    let w = World::new();
    let sid = running(&w, "do it all");
    let said = "You've hit your limit · resets 4:10am (America/Los_Angeles)";
    let lines = [
        json!({ "type": "assistant", "message": { "model": "<synthetic>", "role": "assistant", "content": [{ "type": "text", "text": said }] }, "parent_tool_use_id": null, "session_id": sid, "error": "rate_limit", "is_api_error_message": true }),
        json!({ "type": "result", "subtype": "success", "is_error": true, "result": said, "session_id": sid, "total_cost_usd": 0.0 }),
    ];
    let text = lines.iter().map(Value::to_string).collect::<Vec<_>>().join("\n");
    for e in crate::hosted::fixture_events(&text).into_iter().flatten() {
        w.hosted_says(&sid, e);
    }
    w.settle();
    let snap = w.snapshot();
    let s = snap.session(&sid);
    assert_eq!(snap.state(&sid), "limited", "{s}");
    assert!(s["limit"]["resets_ms"].as_u64().is_some(), "with its reset time: {s}");
    assert_eq!((s["send_at"]["text"].as_str(), s["send_at"]["at_ms"].as_u64()), (Some(crate::sessions::send_at::CARRY_ON), Some(0)), "{s}");
    let before = w.hosted.sent().len();
    w.hub().usage_tick();
    w.settle();
    assert_eq!(w.hosted.sent().len(), before, "not before the reset");
    w.advance(25 * 3600 * 1000);
    w.hub().usage_tick();
    w.settle();
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), crate::sessions::send_at::CARRY_ON.to_string())));
}

#[test]
fn another_sessions_message_shows_in_its_chat_above_the_reply() {
    let w = World::new();
    let sid = running(&w, "go");
    turn_ends(&w, &sid, "Done.");
    w.advance(5000);
    // Another session's message, as a hosted Claude takes it: written to its log, repeated back, a turn answering it.
    let body = "Got it: hi from the other one.";
    let text = format!("Another Claude session sent a message:\n<cross-session-message from=\"uds:/tmp/s.sock\" from-name=\"other\">\n{body}\n</cross-session-message>");
    let log = w.hub().session_origin(&sid).unwrap().transcript_path;
    Transcript::at(&log).prompt_from(&text, "p2", json!({"kind": "peer", "name": "other", "body": body, "verifiedPeerPid": 4242}));
    w.hosted_says(&sid, HostedEvent::TurnStarted);
    w.hosted_says(&sid, HostedEvent::Taken { text: text.clone() });
    w.advance(1000);
    turn_ends(&w, &sid, "It got there.");
    let thread = w.snapshot().session(&sid)["thread"].clone();
    let roles: Vec<_> = thread.as_array().unwrap().iter().map(|e| format!("{}: {}", e["role"].as_str().unwrap_or(""), e["text"].as_str().unwrap_or(""))).collect();
    assert_eq!(roles[roles.len() - 2..], [format!("peer: {body}"), "agent: It got there.".to_string()], "above the reply that answers it");
}
