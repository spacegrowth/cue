//! A Pi on another machine (#1714, the agent parity table's machines rows): there's no Cue socket there for Cue's Pi
//! extension to listen on, so Cue reaches it the way it reaches Claude Code there.
//! - Hosted: down the connection cue-host keeps, as Pi's own RPC requests `set_session_name` and `get_commands`, and
//!   what it's doing read from its steps. These run on the World's stand-in for that connection; the requests and
//!   answers on Pi's real protocol are hosted/pi_tests.rs `a_rename_and_the_slash_menu_are_pis_own_rpc_requests…`.
//! - In a terminal: its tmux pane over SSH, as Claude Code's: a reply typed, Stop as Esc, a rename as `/name <name>`
//!   (after a busy turn), whose new name comes back through the machine's hook (machines/hooks/tests_pi.rs).

use crate::hosted::HostedEvent;
use crate::ipc::{start_session_with, StartOpts};
use crate::testing::terminal::Key;
use crate::testing::{FakeSsh, World, RUNS_IT};
use serde_json::json;

/// A World with machine `host`, and a Pi started hosted there by + New: its session id.
fn hosted_pi_on(host: &str) -> (World, FakeSsh, String) {
    let w = World::new();
    let ssh = FakeSsh::new();
    ssh.host(host, RUNS_IT);
    crate::machines::add(host, "").unwrap();
    let dir = ssh.dir().join("app");
    std::fs::create_dir_all(&dir).unwrap();
    let opts = StartOpts { hosted: true, trust: true, machine: host.into(), ..Default::default() };
    let r = start_session_with(w.hub(), "pi", &dir.to_string_lossy(), "", "trial", &opts).unwrap();
    let sid = r["session_id"].as_str().unwrap().to_string();
    w.settle();
    (w, ssh, sid)
}

#[test]
fn a_hosted_pi_on_a_machine_is_renamed_and_its_menu_asked_as_its_own_requests_and_says_what_its_doing() {
    let (w, _ssh, sid) = hosted_pi_on("cue-test-pi-remote");
    assert_eq!(w.hub().session_origin(&sid).unwrap().machine, "cue-test-pi-remote");

    // Rename: Pi's own request, never a message to its model.
    assert_eq!(w.hub().rename(&sid, "footer work").unwrap(), "Renamed");
    assert_eq!(w.hosted.controls().last().unwrap(), &(sid.clone(), json!({ "type": "set_session_name", "name": "footer work" })));
    assert!(w.hosted.sent().is_empty(), "nothing went to it as a message");
    assert_eq!(w.snapshot().session(&sid)["name"], "footer work");

    // The "/" menu: its commands as Pi lists them (Cue's own /cue-mcp left out), with Pi's built-ins; asked again on
    // Refresh.
    w.hosted.answers_control("get_commands", Ok(json!({ "commands": [{ "name": "plan:mode", "description": "Plan first", "source": "extension" }, { "name": "cue-mcp", "description": "Cue's MCP servers list uses this", "source": "extension" }] })));
    let names = |v: &serde_json::Value| v["list"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let asked = || w.hosted.controls().iter().filter(|(_, b)| b["type"] == "get_commands").count();
    // Asked off the menu's request: Pi's built-ins at once, read again shortly.
    let first = crate::ipc::commands_of(w.hub(), &sid, false);
    assert_eq!((first["reading"].as_bool(), asked()), (Some(true), 0), "{first}");
    assert!(names(&first).contains(&"model".to_string()), "{first}");
    w.settle();
    let menu = crate::ipc::commands_of(w.hub(), &sid, false);
    assert_eq!(menu["reading"], false);
    assert!(names(&menu).contains(&"plan:mode".to_string()), "{menu}");
    assert!(names(&menu).contains(&"name".to_string()), "Pi's own, which Cue runs: {menu}");
    assert!(!names(&menu).contains(&"cue-mcp".to_string()), "{menu}");
    assert_eq!(asked(), 1);
    crate::ipc::commands_of(w.hub(), &sid, false);
    w.settle();
    assert_eq!(asked(), 1, "kept, as a connected Pi's list is");
    w.hosted.answers_control("get_commands", Ok(json!({ "commands": [{ "name": "review", "description": "", "source": "prompt" }] })));
    let fresh = crate::ipc::commands_of(w.hub(), &sid, true);
    assert!(names(&fresh).contains(&"plan:mode".to_string()) && fresh["reading"] == true, "the list it had, meanwhile: {fresh}");
    w.settle();
    assert_eq!(asked(), 2, "Refresh asks it again");
    let fresh = crate::ipc::commands_of(w.hub(), &sid, false);
    assert!(names(&fresh).contains(&"review".to_string()) && !names(&fresh).contains(&"plan:mode".to_string()), "{fresh}");

    // What it's doing: from its steps, as its extension would say it.
    w.hosted_says(&sid, HostedEvent::TurnStarted);
    w.hosted_says(&sid, HostedEvent::ToolCall { id: "t1".into(), name: "bash".into(), input: json!({ "command": "cargo test -q" }), agent: None });
    assert_eq!(w.snapshot().session(&sid)["doing"], "Running: cargo test -q");
    w.hosted_says(&sid, HostedEvent::ToolResult { id: "t1".into(), output: json!([]), failed: false, agent: None });
    assert_eq!(w.snapshot().session(&sid)["doing"], "Thinking…");
    w.hosted_says(&sid, HostedEvent::TurnEnded { text: "Done.".into(), failed: false, cost_usd: 0.0, unprompted: false });

    // Paused: nothing to ask. A rename waits for it to run again; the menu is Pi's built-ins it was last told.
    w.hosted.exits(&sid);
    let n = w.hosted.controls().len();
    assert_eq!(w.hub().rename(&sid, "footer later").unwrap(), "Renamed · Pi gets it when it starts again");
    assert!(names(&crate::ipc::commands_of(w.hub(), &sid, true)).contains(&"model".to_string()));
    assert_eq!(w.hosted.controls().len(), n, "nothing asked of a Pi that isn't running");

    // Woken by your message: the name goes as it starts, before its first reply.
    w.send_to(&sid, "and the sidebar");
    assert!(w.hosted.controls().iter().any(|(s, b)| s == &sid && b == &json!({ "type": "set_session_name", "name": "footer later" })), "{:?}", w.hosted.controls());
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), "and the sidebar".to_string())));
}

/// A Pi on this Mac with no connection to Cue (reconnecting, or started without Cue's extension) is as it was: a
/// rename says it isn't connected, nothing is asked over RPC or typed, and its steps don't set what it's doing.
#[test]
fn a_pi_on_this_mac_with_no_connection_is_told_nothing_the_machine_way() {
    let w = World::new();
    let sid = super::hosted_agents::started_as(&w, "pi");
    let why = w.hub().rename(&sid, "footer").unwrap_err();
    assert!(why.contains("Pi isn't connected to Cue"), "{why}");
    crate::ipc::commands_of(w.hub(), &sid, false);
    w.hosted_says(&sid, HostedEvent::TurnStarted);
    w.hosted_says(&sid, HostedEvent::ToolCall { id: "t1".into(), name: "bash".into(), input: json!({ "command": "ls" }), agent: None });
    assert!(w.hosted.controls().iter().all(|(_, b)| b["type"] != "set_session_name" && b["type"] != "get_commands"), "{:?}", w.hosted.controls());
    assert_ne!(w.snapshot().session(&sid)["doing"], "Running: ls");

    let pi = w.session("pi-local-t1").pi().in_tmux("%3");
    pi.prompt("go").stop("Done.");
    assert!(w.hub().rename("pi-local-t1", "footer").unwrap_err().contains("Pi isn't connected to Cue"));
    assert!(w.terminal.typed("pi-local-t1").is_empty(), "nothing typed into it");
}

/// A hosted Pi on a machine that doesn't answer for its "/" menu (up to 20 s, or never) never makes the menu wait: it
/// shows Pi's built-ins at once while the ask goes on its own, and after an ask that got no answer the menu doesn't
/// ask again for a minute unless you press Refresh.
#[test]
fn a_pi_that_doesnt_answer_for_its_menu_never_makes_the_menu_wait() {
    let (w, _ssh, sid) = hosted_pi_on("cue-test-pi-remote3");
    w.hosted.answers_control("get_commands", Err("no answer in 20 s".into()));
    let asked = || w.hosted.controls().iter().filter(|(_, b)| b["type"] == "get_commands").count();
    let menu = crate::ipc::commands_of(w.hub(), &sid, false);
    assert_eq!((menu["reading"].as_bool(), asked()), (Some(true), 0), "answered before Pi was asked: {menu}");
    assert!(menu["list"].as_array().unwrap().iter().any(|c| c["name"] == "model"), "{menu}");
    // Opened again while the ask is under way: no second ask.
    crate::ipc::commands_of(w.hub(), &sid, false);
    w.settle();
    assert_eq!(asked(), 1);
    // No answer: the menu is Pi's built-ins, asked nothing more for a while.
    let again = crate::ipc::commands_of(w.hub(), &sid, false);
    w.settle();
    assert_eq!((again["reading"].as_bool(), asked()), (Some(false), 1), "{again}");
    w.advance(61_000);
    crate::ipc::commands_of(w.hub(), &sid, false);
    w.settle();
    assert_eq!(asked(), 2, "a minute on, asked again");
    crate::ipc::commands_of(w.hub(), &sid, true);
    w.settle();
    assert_eq!(asked(), 3, "Refresh asks at once");
}

#[test]
fn a_hosted_pi_that_doesnt_take_the_name_says_so_in_its_chat() {
    let (w, _ssh, sid) = hosted_pi_on("cue-test-pi-remote2");
    w.hosted.answers_control("set_session_name", Err("no answer in 20 s".into()));
    let why = w.hub().rename(&sid, "footer").unwrap_err();
    assert!(why.starts_with("Couldn't give Pi the new name: no answer"), "{why}");
    assert_eq!(w.snapshot().session(&sid)["name"], "footer", "Cue keeps your name");
}

#[test]
fn a_terminal_pi_on_a_machine_gets_replies_and_stop_in_its_tmux_pane_and_a_rename_as_slash_name() {
    let w = World::new();
    let pi = w.session("pi-remote-t1").pi().on_machine("box").in_tmux("%7");
    pi.prompt("tidy the footer").stop("Tidied.");

    // A reply: typed into its pane there (no connection of its own to Cue: nothing listens).
    w.send_to("pi-remote-t1", "now the header");
    assert_eq!(w.terminal.typed("pi-remote-t1"), ["now the header"]);
    assert_eq!(w.snapshot().session("pi-remote-t1")["state"], "working", "its prompt event, through the machine's hook, says it took it");

    // Stop: Esc in its pane, as Esc in Pi's own terminal.
    w.interrupt("pi-remote-t1");
    assert_eq!(w.terminal.keys("pi-remote-t1").last(), Some(&Key::Escape));
    pi.stop("Stopped.");
    // Pi's /name starts no turn: nothing it's typed from here says so.
    w.terminal.pane("pi-remote-t1", |p| p.takes = crate::testing::terminal::Takes::Nothing);

    // Rename at its prompt: Pi's own /name typed there.
    assert_eq!(w.hub().rename("pi-remote-t1", "footer").unwrap(), "Renamed");
    assert_eq!(w.terminal.typed("pi-remote-t1").last().map(String::as_str), Some("/name footer"));

    // Mid-turn: typed once the turn ends, so it doesn't land in its work.
    pi.prompt("and the sidebar");
    assert_eq!(w.hub().rename("pi-remote-t1", "footer and sidebar").unwrap(), "Renamed · Pi gets it when this turn ends");
    assert_eq!(w.terminal.typed("pi-remote-t1").last().map(String::as_str), Some("/name footer"), "not typed mid-turn");
    pi.stop("Done.");
    w.advance(2500);
    assert_eq!(w.terminal.typed("pi-remote-t1").last().map(String::as_str), Some("/name footer and sidebar"));
    // Pi takes it and says so (session_info_changed, through the hook): the same name, kept.
    pi.named("footer and sidebar");
    assert_eq!(w.snapshot().session("pi-remote-t1")["name"], "footer and sidebar");

    // Its pane gone: the rename says why, and Cue keeps the name.
    w.terminal.pane("pi-remote-t1", |p| p.takes = crate::testing::terminal::Takes::Refuses("tmux pane is gone".into()));
    let why = w.hub().rename("pi-remote-t1", "elsewhere").unwrap_err();
    assert!(why.starts_with("Couldn't give Pi the new name: tmux pane is gone"), "{why}");
}
