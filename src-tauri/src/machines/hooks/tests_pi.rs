//! A Pi you start yourself on a machine: setup puts Cue's Pi extension where Pi loads it there (PI_CODING_AGENT_DIR
//! respected) and keeps it up to date; the extension's events and Ask me before's checks go through the machine's
//! hook (`cue-hook pi pi`, `cue-hook guard pi`) and reach Cue as a Pi on this Mac sends them, placed on that machine.

use super::events::to_cue;
use super::scripts::SCRIPT;
use super::setup::{put_pi_extension, refresh_hook, PI_EXTENSION};
use super::*;
use crate::machines::Machine;
use crate::testing::{FakeSsh, RUNS_IT};
use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Stdio};

fn machine(host: &str) -> Machine {
    Machine { host: host.into(), name: host.into(), ..Default::default() }
}

#[test]
fn setup_puts_cues_pi_extension_where_pi_loads_it_and_keeps_it_up_to_date() {
    let ssh = FakeSsh::new();
    ssh.host("cue-test-pi-ext", RUNS_IT);
    let m = machine("cue-test-pi-ext");
    let ext = ssh.home("cue-test-pi-ext").join(".pi/agent/extensions/cue.ts");
    let did = setup(&m, &json!({ "pi": true })).unwrap();
    assert_eq!(did.len(), 1, "{did:?}");
    assert!(did[0].starts_with("Put Cue's Pi extension there"), "{did:?}");
    assert_eq!(std::fs::read_to_string(&ext).unwrap(), PI_EXTENSION, "the same file a hosted Pi there gets (pi/cue.ts)");
    assert!(ssh.home("cue-test-pi-ext").join(".cue/cue-hook").exists(), "the hook it sends through goes there too");
    assert!(!ssh.home("cue-test-pi-ext").join(".claude").exists(), "no Claude Code there: its settings left alone");
    assert!(setup(&m, &json!({ "pi": true })).unwrap().is_empty(), "there already: nothing done");
    // An older Cue's extension is brought up to this one's when the machine is reached again.
    std::fs::write(&ext, "// an older Cue's").unwrap();
    refresh_hook(&m);
    assert_eq!(std::fs::read_to_string(&ext).unwrap(), PI_EXTENSION);
    // Not Pi there: setup doesn't put it, and a refresh never adds it.
    ssh.host("cue-test-no-pi", RUNS_IT);
    let bare = machine("cue-test-no-pi");
    assert!(setup(&bare, &json!({ "pi": false })).unwrap().is_empty());
    std::fs::create_dir_all(ssh.home("cue-test-no-pi").join(".cue")).unwrap();
    refresh_hook(&bare);
    assert!(!ssh.home("cue-test-no-pi").join(".pi").exists(), "a refresh never adds it");
}

#[test]
fn a_pi_agent_dir_of_your_own_there_is_where_the_extension_goes() {
    let ssh = FakeSsh::new();
    ssh.host("cue-test-pi-dir", &format!("PI_CODING_AGENT_DIR=\"$FAKE_HOME/pi-home\"; export PI_CODING_AGENT_DIR; {RUNS_IT}"));
    let m = machine("cue-test-pi-dir");
    assert!(put_pi_extension(&m, false).unwrap());
    assert_eq!(std::fs::read_to_string(ssh.home("cue-test-pi-dir").join("pi-home/extensions/cue.ts")).unwrap(), PI_EXTENSION);
    assert!(!ssh.home("cue-test-pi-dir").join(".pi").exists());
}

/// The hook on the machine run as the extension runs it: `args`, `input` on stdin, in tmux pane %7.
fn hook(home: &std::path::Path, args: &[&str], input: &str) -> std::process::Child {
    let mut c = Command::new("/bin/sh").arg("-c").arg(SCRIPT).arg("cue-hook").args(args).env("HOME", home).env_remove("CUE_HOSTED").env("TMUX", "/tmp/x,1,0").env("TMUX_PANE", "%7").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    c
}

fn waiting(home: &std::path::Path) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(home.join(".cue/in")).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect()).unwrap_or_default()
}

#[test]
fn a_terminal_pis_event_reaches_cue_through_the_machines_hook_as_on_this_mac() {
    let home = std::env::temp_dir().join(format!("cue-pi-hook-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    // What pi/cue.ts sends Cue's socket on a Mac, with its own process and terminal (this machine's, not Cue's to use).
    let sent = json!({ "type": "event", "event": "stopped", "message": "Done.", "turn": [{ "text": "Done.", "hooked": false }], "harness": "pi", "session_id": "pi-s1", "transcript_path": "/home/me/.pi/agent/sessions/x.jsonl", "cwd": "/home/me/app", "tty": "/dev/pts/3", "agent_pid": 4242, "term_program": "", "iterm_session_id": "", "tmux_pane": "%7" });
    let out = hook(&home, &["pi", "pi"], &sent.to_string()).wait_with_output().unwrap();
    assert!(out.stdout.is_empty(), "an event never waits or answers");
    let files = waiting(&home);
    assert_eq!(files.len(), 1, "handed to the watcher");
    let ev: Value = serde_json::from_str(&std::fs::read_to_string(&files[0]).unwrap()).unwrap();
    let m = to_cue("box", &ev).unwrap();
    assert_eq!((m["type"].as_str(), m["event"].as_str(), m["message"].as_str()), (Some("event"), Some("stopped"), Some("Done.")));
    assert_eq!((m["harness"].as_str(), m["session_id"].as_str(), m["cwd"].as_str(), m["machine"].as_str()), (Some("pi"), Some("pi-s1"), Some("/home/me/app"), Some("box")));
    assert_eq!((m["tmux_pane"].as_str(), m["term_program"].as_str()), (Some("%7"), Some("tmux")));
    assert_eq!(m["turn"], sent["turn"]);
    assert_eq!(m["transcript_path"], sent["transcript_path"], "copied here when handed over (log_mirror), like Claude Code's");
    for k in ["tty", "agent_pid", "iterm_session_id", "driven_by"] {
        assert!(m.get(k).is_none(), "{k}: the machine's, never looked for on this Mac: {m}");
    }
    // Only a plain event goes this way: an ask or anything else the extension never sends this way is dropped.
    assert!(to_cue("box", &json!({ "event": "pi", "input": { "type": "ask", "event": "x", "session_id": "s" } })).is_none());
    assert!(to_cue("box", &json!({ "event": "pi", "input": { "type": "event", "session_id": "s" } })).is_none());
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_terminal_pis_checked_command_waits_for_cue_through_the_hook_and_gets_its_answer() {
    let home = std::env::temp_dir().join(format!("cue-pi-guard-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(".cue/out")).unwrap();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    std::fs::write(home.join(".cue/watching"), format!("{now}\n")).unwrap();
    let call = json!({ "harness": "pi", "session_id": "pi-s1", "cwd": home.to_string_lossy(), "tool_name": "bash", "tool_input": { "command": "git push origin main" } });
    let c = hook(&home, &["guard", "pi"], &call.to_string());
    let mut asked = None;
    for _ in 0..50 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        if let Some(f) = waiting(&home).pop() {
            asked = Some(f);
            break;
        }
    }
    let f = asked.expect("the check reached the watcher");
    let ev: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
    let m = to_cue("box", &ev).unwrap();
    assert_eq!((m["type"].as_str(), m["harness"].as_str(), m["tool_name"].as_str(), m["machine"].as_str()), (Some("guard"), Some("pi"), Some("bash"), Some("box")));
    assert_eq!(m["tool_input"]["command"], "git push origin main");
    // Cue's no, as the Mac's hook would give it to Pi (hook::guard_output), back through out/.
    let no = crate::hook::guard_output(&json!({ "behavior": "deny", "message": "Not now" }), "pi").unwrap();
    let id = f.file_stem().unwrap().to_string_lossy().to_string();
    let tmp = home.join(format!(".cue/out/{id}.tmp"));
    std::fs::write(&tmp, events::answer_file(&events::nonce_of(&ev).unwrap(), &no.to_string())).unwrap();
    std::fs::rename(&tmp, home.join(format!(".cue/out/{id}.json"))).unwrap();
    let out = c.wait_with_output().unwrap();
    let said: Value = serde_json::from_slice(&out.stdout).unwrap();
    // What pi/cue.ts reads: a deny with Cue's reason blocks the call.
    assert_eq!(said["hookSpecificOutput"]["permissionDecision"], "deny");
    assert_eq!(said["hookSpecificOutput"]["permissionDecisionReason"], "Not now");
    let _ = std::fs::remove_dir_all(&home);
}
