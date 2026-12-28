//! #2045 case 11 (#2051): a permission question on a machine while Cue isn't watching it (it watched before; its stamp
//! is old). The agent asks in its terminal there, and the hook leaves word of that for Cue to read once it watches
//! again, so the session shows as asking you, not at work. Any agent: Codex has no notice hook of its own.

use super::events::to_cue;
use super::scripts::SCRIPT;
use serde_json::Value;
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::Duration;

fn run(home: &std::path::Path, event: &str, harness: &str, input: &str) -> String {
    let mut c = Command::new("/bin/sh").arg("-c").arg(SCRIPT).arg("cue-hook").args([event, harness]).env("HOME", home).env_remove("CUE_HOSTED").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    String::from_utf8_lossy(&c.wait_with_output().unwrap().stdout).to_string()
}

fn waiting(home: &std::path::Path) -> Vec<Value> {
    std::fs::read_dir(home.join(".cue/in")).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")).map(|e| serde_json::from_str(&std::fs::read_to_string(e.path()).unwrap()).unwrap()).collect()
}

#[test]
fn a_question_cue_isnt_watching_for_is_left_as_asking_in_its_terminal() {
    let home = std::env::temp_dir().join(format!("cue-mh-unwatched-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(".cue/out")).unwrap();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    // Cue watched this machine a minute ago, and no longer does.
    std::fs::write(home.join(".cue/watching"), format!("{}\n", now - 60)).unwrap();
    let t = std::time::Instant::now();
    let input = r#"{"session_id":"cx1","cwd":"/home/me/app","tool_name":"shell","tool_input":{"command":"rm -rf build"}}"#;
    let out = run(&home, "permission", "codex", input);
    assert!(out.is_empty() && t.elapsed() < Duration::from_secs(5), "it leaves at once, the terminal asks: {out}");
    let left = waiting(&home);
    assert_eq!(left.len(), 1, "word of it is left for Cue: {left:?}");
    assert_eq!(left[0]["event"], "asked");
    assert_eq!(left[0]["input"]["session_id"], "cx1");
    // Once Cue watches again, it reads as the session asking in its terminal.
    let m = to_cue("build-box", &left[0]).unwrap();
    assert_eq!(m["type"], "event");
    assert_eq!(m["event"], "terminal_ask");
    assert_eq!(m["message"], "Asking in its terminal: permission to use shell");
    assert_eq!(m["harness"], "codex");
    assert_eq!(m["machine"], "build-box");
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_machine_cue_never_watched_keeps_nothing() {
    let home = std::env::temp_dir().join(format!("cue-mh-neverwatched-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    run(&home, "permission", "codex", r#"{"session_id":"cx1","tool_name":"shell"}"#);
    assert!(waiting(&home).is_empty());
    let _ = std::fs::remove_dir_all(&home);
}
