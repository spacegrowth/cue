//! A Pi session's MCP servers in Cue's list (#1712), as a hosted Claude Code session's are: asked of Cue's Pi
//! extension (a hosted Pi through its own command, a terminal Pi down its connection and its file in Cue's folder),
//! turned off or on, reconnected, signed in to and out of (#1714: the extension's own OAuth). The extension's side runs in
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

    // Something no list does: refused, and nothing asked of Pi.
    let n = w.hosted.controls().len();
    assert!(crate::ipc::mcp_act_on(w.hub(), &sid, "web", "delete", true).unwrap_err().contains("no such thing"));
    assert_eq!(w.hosted.controls().len(), n);
    assert!(w.hosted.sent().is_empty(), "nothing went to it as a message");

    // No word from Pi: said, with what to do.
    w.hosted.answers_control("cue_mcp", Err("no answer in 20 s".into()));
    assert!(crate::ipc::mcp_live_of(w.hub(), &sid).unwrap_err().contains("Restart session"));
    w.hosted.exits(&sid);
    assert!(crate::ipc::mcp_live_running(w.hub(), &sid).unwrap_err().contains("paused"));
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

/// #1714: a terminal Pi on this Mac finishes a sign-in from the address pasted back down its connection, and Cue
/// waits for its file to say the server connected (or why not).
#[test]
fn a_terminal_pi_is_handed_the_pasted_address_down_its_connection_and_signed_in_is_its_file_saying_connected() {
    let w = World::new();
    let pi = w.session("pi-mcp-t2").pi();
    pi.prompt("go").stop("Done.");
    let file = crate::ipc::mcp_pi_state_path("pi-mcp-t2");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let state = |at: u64, status: &str, sign_in: Value| json!({ "at_ms": at, "servers": servers(&[("web", status)])["servers"], "sign_in": sign_in });
    std::fs::write(&file, state(1, "needs-auth", json!({ "server": "web", "url": "http://127.0.0.1:9/authorize" })).to_string()).unwrap();
    // Pi says what it did with each address it's handed: connected for the first, refused for the second.
    let mut to_pi = pi.subscribe();
    let writer = std::thread::spawn(move || {
        let mut got = vec![];
        for _ in 0..400 {
            if let Ok(m) = to_pi.try_recv() {
                let next = if got.is_empty() { state(2, "connected", Value::Null) } else { state(3, "needs-auth", json!({ "server": "web", "error": "that isn't the address this sign-in ended on" })) };
                std::fs::write(crate::ipc::mcp_pi_state_path("pi-mcp-t2"), next.to_string()).unwrap();
                got.push(m);
                if got.len() == 2 {
                    return got;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        got
    });
    crate::ipc::mcp_signed_in_now(w.hub(), "pi-mcp-t2", "web", " http://127.0.0.1:5/callback?code=k&state=s\n").unwrap();
    let why = crate::ipc::mcp_signed_in_now(w.hub(), "pi-mcp-t2", "web", "http://127.0.0.1:5/callback?state=other").unwrap_err();
    assert!(why.contains("isn't the address"), "{why}");
    let got = writer.join().unwrap();
    assert_eq!(got[0], json!({ "type": "mcp", "action": "signed-in", "server": "web", "url": "http://127.0.0.1:5/callback?code=k&state=s" }));
    assert_eq!(got[1]["url"], "http://127.0.0.1:5/callback?state=other");
    let _ = std::fs::remove_file(&file);
}

/// #1714: a server that wants a sign-in is signed in to by the extension itself. Cue's Sign in asks it with its command
/// and gets the link to open; from another device the address the browser ended on is pasted back to it; Sign out asks
/// it too. Its tokens are Pi's own, never Claude Code's (the extension's side: tests/pi_mcp.test.js).
#[test]
fn a_pis_server_is_signed_in_to_through_its_extension_and_the_link_comes_back_to_cues_list() {
    let w = World::new();
    let sid = started_as(&w, "pi");
    let asked = |w: &World| w.hosted.controls().into_iter().map(|(_, b)| b).last().unwrap();
    let mut said = servers(&[("web", "needs-auth")]);
    said["sign_in"] = json!({ "server": "web", "url": "http://127.0.0.1:9/authorize?client_id=c1" });
    w.hosted.answers_control("cue_mcp", Ok(said.clone()));
    assert_eq!(crate::ipc::mcp_live_of(w.hub(), &sid).unwrap()["servers"][0]["status"], "needs-auth", "listed as wanting a sign-in");

    // Sign in from Cue's window on this Mac: the extension's command, and its link to open; its own page hears the end.
    let got = crate::ipc::mcp_act_on(w.hub(), &sid, "web", "sign-in", true).unwrap();
    assert_eq!(asked(&w), json!({ "type": "cue_mcp", "ask": { "action": "sign-in", "server": "web" } }));
    assert_eq!(got, json!({ "url": "http://127.0.0.1:9/authorize?client_id=c1", "paste_back": false }));
    assert!(crate::ipc::mcp_log::kept().iter().any(|l| l.contains("\"web\" sign-in Pi gave its link in")));

    // From another device: the address the browser ended on is asked for and handed to the extension.
    assert_eq!(crate::ipc::mcp_act_on(w.hub(), &sid, "web", "sign-in", false).unwrap()["paste_back"], true);
    w.hosted.answers_control("cue_mcp", Ok(json!({ "servers": servers(&[("web", "connected")])["servers"], "sign_in": null })));
    crate::ipc::mcp_signed_in_now(w.hub(), &sid, "web", " http://127.0.0.1:5/callback?code=k&state=s \n").unwrap();
    assert_eq!(asked(&w), json!({ "type": "cue_mcp", "ask": { "action": "signed-in", "server": "web", "url": "http://127.0.0.1:5/callback?code=k&state=s" } }));
    // Taken, but not connected with it: not signed in, said so.
    w.hosted.answers_control("cue_mcp", Ok(json!({ "servers": servers(&[("web", "needs-auth")])["servers"], "sign_in": null })));
    assert!(crate::ipc::mcp_signed_in_now(w.hub(), &sid, "web", "x").unwrap_err().contains("isn't connected yet (it's needs-auth)"));
    // One it refuses says why.
    w.hosted.answers_control("cue_mcp", Ok(json!({ "servers": [], "sign_in": { "server": "web", "error": "no sign-in is under way for it: Sign in again" } })));
    assert!(crate::ipc::mcp_signed_in_now(w.hub(), &sid, "web", "x").unwrap_err().contains("Sign in again"));
    // A sign-in that couldn't start says why, not a link.
    assert!(crate::ipc::mcp_act_on(w.hub(), &sid, "web", "sign-in", true).unwrap_err().contains("couldn't start signing in"));

    // Sign out: asked of the extension, and the server's state after.
    w.hosted.answers_control("cue_mcp", Ok(servers(&[("web", "needs-auth")])));
    assert_eq!(crate::ipc::mcp_act_on(w.hub(), &sid, "web", "sign-out", true).unwrap(), json!({ "status": "needs-auth" }));
    assert_eq!(asked(&w), json!({ "type": "cue_mcp", "ask": { "action": "sign-out", "server": "web" } }));
    assert!(w.hosted.sent().is_empty(), "nothing went to it as a message");
}
