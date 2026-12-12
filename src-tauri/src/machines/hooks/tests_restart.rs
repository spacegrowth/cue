//! A question Cue took from a machine, then lost as it restarted (#1653): the hook on the machine puts it back for
//! the new run of Cue to ask again, so a held step never blocks its session for good, and the session's other
//! commands go on meanwhile. A dropped line (the same run of Cue still waiting on it) doesn't put it back.

use super::scripts::SCRIPT;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn home(name: &str) -> PathBuf {
    let home = std::env::temp_dir().join(format!("cue-mh-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(".cue/out")).unwrap();
    std::fs::create_dir_all(home.join(".cue/in")).unwrap();
    home
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()
}

/// Cue watching: the stamp fresh, and run-<Mac> naming the run of Cue that watches.
fn watching(home: &Path, run: &str) {
    std::fs::write(home.join(".cue/watching"), format!("{}\n", now())).unwrap();
    std::fs::write(home.join(".cue/run-mac"), format!("{run}\n")).unwrap();
}

/// The hook asked about `cmd`, left running: it waits for Cue.
fn guard(home: &Path, cmd: &str) -> Child {
    let input = json!({ "session_id": "s1", "cwd": "", "tool_name": "Bash", "tool_input": { "command": cmd } }).to_string();
    let mut c = Command::new("/bin/sh").arg("-c").arg(SCRIPT).arg("cue-hook").args(["guard", "claude"]).env("HOME", home).env_remove("CUE_HOSTED").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    c
}

/// The question about `cmd` waiting in ~/.cue/in, taken as Cue's watcher takes it: (its id, the event).
fn take(home: &Path, cmd: &str) -> (String, Value) {
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        for f in std::fs::read_dir(home.join(".cue/in")).unwrap().flatten() {
            let p = f.path();
            if p.extension().is_none_or(|x| x != "json") {
                continue;
            }
            let Ok(ev) = serde_json::from_str::<Value>(&std::fs::read_to_string(&p).unwrap_or_default()) else { continue };
            if ev["input"]["tool_input"]["command"] != cmd {
                continue;
            }
            std::fs::remove_file(&p).unwrap();
            return (p.file_stem().unwrap().to_string_lossy().to_string(), ev);
        }
        assert!(Instant::now() < end, "the question about {cmd} reached Cue");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Cue's answer to question `id`, as Cue writes it ("pass": nothing to ask, an empty answer).
fn answer(home: &Path, id: &str, ev: &Value, behavior: &str) {
    let out = match behavior {
        "pass" => String::new(),
        b => crate::hook::guard_output(&json!({ "behavior": b }), "claude").map(|o| o.to_string()).unwrap_or_default(),
    };
    let body = super::events::answer_file(&super::events::nonce_of(ev).unwrap(), &out);
    let tmp = home.join(format!(".cue/out/{id}.tmp"));
    std::fs::write(&tmp, body).unwrap();
    std::fs::rename(&tmp, home.join(format!(".cue/out/{id}.json"))).unwrap();
}

fn waiting(c: &mut Child, for_ms: u64) -> bool {
    std::thread::sleep(Duration::from_millis(for_ms));
    c.try_wait().unwrap().is_none()
}

fn said(c: Child) -> Value {
    let out = c.wait_with_output().unwrap();
    serde_json::from_slice(&out.stdout).unwrap_or(Value::Null)
}

#[test]
fn a_held_delete_is_asked_again_after_cue_restarts_and_your_allow_reaches_it() {
    let home = home("restart");
    watching(&home, "run-1");
    // The delete waits on you: Cue (run 1) took it.
    let mut delete = guard(&home, "rm -rf build");
    let (id, ev) = take(&home, "rm -rf build");
    assert!(waiting(&mut delete, 600), "it waits on your answer");
    // Cue restarts: run 2 watches now. Run 1's wait on it is gone with it.
    watching(&home, "run-2");
    // The session's other commands aren't held behind it.
    let other = guard(&home, "ls");
    let (oid, oev) = take(&home, "ls");
    answer(&home, &oid, &oev, "pass");
    let t = Instant::now();
    assert_eq!(said(other), Value::Null, "another command runs, nothing said");
    assert!(t.elapsed() < Duration::from_secs(3));
    // The delete is put back, the same question (its id and code), for run 2 to ask again.
    let (again, aev) = take(&home, "rm -rf build");
    assert_eq!((again.as_str(), aev["nonce"].as_str()), (id.as_str(), ev["nonce"].as_str()), "the same question");
    assert!(waiting(&mut delete, 400), "still waiting on you");
    // Your allow, now, reaches it.
    answer(&home, &again, &aev, "allow");
    let got = said(delete);
    assert_eq!(got["hookSpecificOutput"]["permissionDecision"], "allow", "{got}");
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_question_is_not_put_back_while_the_cue_that_took_it_still_runs() {
    let home = home("same-run");
    watching(&home, "run-1");
    let mut delete = guard(&home, "rm -rf build");
    let (id, ev) = take(&home, "rm -rf build");
    // The line dropped and came back: the same run of Cue watches again, still waiting on it.
    watching(&home, "run-1");
    assert!(waiting(&mut delete, 1000));
    let back = std::fs::read_dir(home.join(".cue/in")).unwrap().flatten().any(|f| f.path().extension().is_some_and(|x| x == "json"));
    assert!(!back, "never asked twice");
    answer(&home, &id, &ev, "deny");
    assert_eq!(said(delete)["hookSpecificOutput"]["permissionDecision"], "deny");
    let _ = std::fs::remove_dir_all(&home);
}
