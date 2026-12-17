//! A Pi session's MCP servers in Cue's list (#1712), as a hosted Claude Code session's are: asked of Cue's Pi
//! extension (a hosted Pi through its own command, a terminal Pi down its connection and its file in Cue's folder),
//! turned off or on, reconnected; signing in is refused with why. The extension's side runs in
//! tests/pi_mcp.test.js, and a real Pi calling a tool on a test server in tests/pi_mcp_real.test.js.

use super::hosted_agents::started_as;
use crate::testing::World;
use serde_json::{json, Value};

fn servers(statuses: &[(&str, &str)]) -> Value {
    json!({ "servers": statuses.iter().map(|(n, s)| json!({ "name": n, "status": s, "scope": "user", "tools": ["echo"], "error": null, "title": null, "can_sign_out": false })).collect::<Vec<_>>() })
}

#[test]
fn a_hosted_pis_servers_are_asked_of_its_extension_and_switched_from_cues_list() {
    let w = World::new();
    let sid = started_as(&w, "pi");
    w.hosted.answers_control("cue_mcp", Ok(servers(&[("echo", "connected"), ("web", "needs-auth")])));
    let live = crate::ipc::mcp_live_of(w.hub(), &sid).unwrap();
    assert_eq!(live["servers"][0]["name"], "echo");
    assert_eq!(live["servers"][1]["status"], "needs-auth");
    assert_eq!((live["agent"].as_str(), live["pinned"].as_bool()), (Some("pi"), Some(false)));

    w.hosted.answers_control("cue_mcp", Ok(servers(&[("echo", "disabled")])));
    assert_eq!(crate::ipc::mcp_act_on(w.hub(), &sid, "echo", "off", true).unwrap(), json!({ "status": "disabled" }));
    let asked: Vec<Value> = w.hosted.controls().into_iter().map(|(_, b)| b).collect();
    assert_eq!(asked.last().unwrap(), &json!({ "type": "cue_mcp", "ask": { "action": "off", "server": "echo" } }));
    assert!(crate::ipc::mcp_log::kept().iter().any(|l| l.contains("\"echo\" off Pi answered in") && l.ends_with("it's disabled now")));

    // Signing in is Claude Code's: refused with why, and nothing asked of Pi.
    let n = w.hosted.controls().len();
    let why = crate::ipc::mcp_act_on(w.hub(), &sid, "web", "sign-in", true).unwrap_err();
    assert!(why.contains("Sign in from a Claude session"), "{why}");
    assert_eq!(w.hosted.controls().len(), n);
    assert!(w.hosted.sent().is_empty(), "nothing went to it as a message");

    // No word from Pi: said, with what to do.
    w.hosted.answers_control("cue_mcp", Err("no answer in 20 s".into()));
    assert!(crate::ipc::mcp_live_of(w.hub(), &sid).unwrap_err().contains("Restart session"));
    w.hosted.exits(&sid);
    assert!(crate::ipc::mcp_live_of(w.hub(), &sid).unwrap_err().contains("paused"));
}

#[test]
fn a_terminal_pis_servers_are_read_from_its_file_and_switched_down_its_connection() {
    let w = World::new();
    let pi = w.session("pi-mcp-t1").pi();
    pi.prompt("go").stop("Done.");
    let file = crate::ipc::mcp_pi_state_path("pi-mcp-t1");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, json!({ "at_ms": 1, "servers": servers(&[("echo", "connected")])["servers"] }).to_string()).unwrap();
    assert_eq!(crate::ipc::mcp_live_of(w.hub(), "pi-mcp-t1").unwrap()["servers"][0]["status"], "connected");

    // Not listening: said so.
    assert!(crate::ipc::mcp_act_on(w.hub(), "pi-mcp-t1", "echo", "off", true).unwrap_err().contains("isn't connected"));

    // Listening: Cue's ask goes down its connection, and the answer is its file once it says the change.
    let mut to_pi = pi.subscribe();
    let writer = std::thread::spawn(move || {
        for _ in 0..200 {
            if let Ok(m) = to_pi.try_recv() {
                std::fs::write(crate::ipc::mcp_pi_state_path("pi-mcp-t1"), json!({ "at_ms": 2, "servers": servers(&[("echo", "disabled")])["servers"] }).to_string()).unwrap();
                return m;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        Value::Null
    });
    assert_eq!(crate::ipc::mcp_act_on(w.hub(), "pi-mcp-t1", "echo", "off", true).unwrap(), json!({ "status": "disabled" }));
    assert_eq!(writer.join().unwrap(), json!({ "type": "mcp", "action": "off", "server": "echo" }));
    let _ = std::fs::remove_file(&file);
}
