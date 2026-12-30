//! A question Cue took from a machine always ends in its answer (#2079): the answer is one ssh trip of its own, and a
//! trip that failed (the shared connection full, the machine too busy to greet a new one within ssh's limit) was
//! dropped without a word, so the hook there waited for good. Here the machine runs Cue's real hook and watcher.

use crate::machines::{self, hooks, Machine};
use crate::testing::{until, FakeSsh, Served, World, RUNS_IT};
use serde_json::{json, Value};
use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// The machine runs what Cue sends it, but a trip that writes an answer is refused while `$FAKE_HOME/refuse` holds
/// lines (one gone per trip), as ssh gives up on a machine that doesn't greet it in time.
const REFUSES_ANSWERS: &str = r#"case "$1" in
  *cue-copy*) exit 0 ;;
  *cue-watch*) ;;
  *.cue/out/*) if [ -s "$FAKE_HOME/refuse" ]; then
      sed 1d "$FAKE_HOME/refuse" >"$FAKE_HOME/refuse.n"; mv "$FAKE_HOME/refuse.n" "$FAKE_HOME/refuse"
      echo "Connection timed out during banner exchange" >&2; exit 255
    fi ;;
esac
"#;

struct Box {
    w: World,
    ssh: FakeSsh,
    m: Machine,
    _served: Served,
}

/// A running stream to the machine: dropped, the line has gone.
struct Line {
    stop: Arc<AtomicBool>,
    run: Option<std::thread::JoinHandle<()>>,
}

impl Drop for Line {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.run.take().unwrap().join();
    }
}

impl Box {
    fn new(host: &str, refused: usize) -> Box {
        let w = World::new();
        let served = w.serve();
        let ssh = FakeSsh::new();
        ssh.host(host, &format!("{REFUSES_ANSWERS}{RUNS_IT}"));
        std::fs::create_dir_all(ssh.home(host)).unwrap();
        std::fs::write(ssh.home(host).join("refuse"), "x\n".repeat(refused)).unwrap();
        let m = machines::add(host, "").unwrap();
        Box { w, ssh, m, _served: served }
    }

    fn watched(&self) -> Line {
        let was = self.watcher();
        let (m, stop) = (self.m.clone(), Arc::new(AtomicBool::new(false)));
        let s = stop.clone();
        let run = std::thread::spawn(move || {
            let _ = hooks::stream(&m, &s);
        });
        until("Cue's watcher to run there", || self.watcher() != was && self.at("watching").exists());
        Line { stop, run: Some(run) }
    }

    fn at(&self, name: &str) -> std::path::PathBuf {
        self.ssh.home(&self.m.host).join(".cue").join(name)
    }

    /// The pid the watcher there noted ("" before the first).
    fn watcher(&self) -> String {
        let Ok(d) = std::fs::read_dir(self.at("")) else { return String::new() };
        d.flatten().find(|f| f.file_name().to_string_lossy().starts_with("watcher-")).and_then(|f| std::fs::read_to_string(f.path()).ok()).unwrap_or_default()
    }

    /// The agent's hook there, asking about `cmd`.
    fn asks(&self, event: &str, cmd: &str) -> Child {
        let input = json!({ "session_id": "s1", "cwd": "", "tool_name": "Bash", "tool_input": { "command": cmd } });
        let home = self.ssh.home(&self.m.host);
        let mut c = Command::new("/bin/sh").arg("-c").arg(hooks::SCRIPT).arg("cue-hook").args([event, "claude"]).env("HOME", home).env_remove("CUE_HOSTED").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        c.stdin.take().unwrap().write_all(input.to_string().as_bytes()).unwrap();
        c
    }

    fn log(&self) -> String {
        std::fs::read_to_string(self.w.home().join("machines.log")).unwrap_or_default()
    }

    fn card(&self) -> String {
        until("the question to show as a card", || {
            self.w.settle();
            !self.w.snapshot().cards_of("s1").is_empty()
        });
        self.w.snapshot().card("s1")["id"].as_str().unwrap().to_string()
    }
}

/// What the hook printed once it ended ("" when it said nothing). Ended here, by its own pid, when it never does.
fn said(mut hook: Child, log: impl Fn() -> String) -> String {
    let end = std::time::Instant::now() + Duration::from_secs(10);
    while hook.try_wait().unwrap().is_none() {
        if std::time::Instant::now() > end {
            let _ = hook.kill();
            panic!("the hook still waits for Cue's answer; machines.log: {}", log());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    String::from_utf8_lossy(&hook.wait_with_output().unwrap().stdout).to_string()
}

#[test]
fn an_answer_that_couldnt_be_sent_is_sent_again_until_the_machine_has_it() {
    let b = Box::new("busy-box", 2);
    let _line = b.watched();
    let hook = b.asks("guard", "npx playwright test");
    assert_eq!(said(hook, || b.log()), "", "nothing to ask: it runs");
}

/// A permission, answered by you, the same.
#[test]
fn your_yes_to_a_permission_gets_there_after_a_trip_that_failed() {
    let b = Box::new("busy-ask-box", 1);
    let _line = b.watched();
    let hook = b.asks("permission", "make");
    let id = b.card();
    b.w.answer(&id, json!({"behavior": "allow"}));
    let got: Value = serde_json::from_str(&said(hook, || b.log())).unwrap();
    assert_eq!(got["hookSpecificOutput"]["decision"]["behavior"], "allow", "{got}");
    let log = b.log();
    assert!(log.contains("s1: allow NOT sent, try 1: Connection timed out during banner exchange"), "why it didn't go, in the log: {log}");
    until("the log to say it went", || b.log().contains("s1: allow sent in "));
}

/// A step that really waits on you goes on waiting: the line drops and comes back, so the hook puts its question
/// back, and it's still one card, with nothing let through meanwhile.
#[test]
fn a_question_waiting_on_you_is_asked_once_and_waits_through_a_dropped_line() {
    let b = Box::new("held-box", 0);
    let line = b.watched();
    let mut hook = b.asks("permission", "rm -rf build");
    let id = b.card();
    drop(line);
    let _line = b.watched();
    until("the question put back for Cue", || b.log().contains("asked again: its answer is still to come"));
    b.w.settle();
    assert_eq!(b.w.snapshot().cards_of("s1").len(), 1, "one card, not two");
    assert!(hook.try_wait().unwrap().is_none(), "it still waits on you");
    b.w.answer(&id, json!({"behavior": "deny"}));
    let got: Value = serde_json::from_str(&said(hook, || b.log())).unwrap();
    assert_eq!(got["hookSpecificOutput"]["decision"]["behavior"], "deny", "{got}");
    until("nothing of it left there", || ["in", "out"].iter().all(|d| std::fs::read_dir(b.at(d)).unwrap().count() == 0));
}

/// The line dropped just as the question was handed over: the watcher there took it and Cue never got it, with the same
/// Cue running on. Another watcher there now, the hook puts it back.
#[test]
fn a_question_lost_on_a_dropped_line_is_asked_again() {
    let b = Box::new("lost-line-box", 0);
    let line = b.watched();
    let key = std::fs::read_dir(b.at("")).unwrap().flatten().find_map(|f| f.file_name().to_string_lossy().strip_prefix("watcher-").map(str::to_string)).unwrap();
    drop(line);
    until("the watcher there to have gone", || !alive(b.watcher().trim()));
    let hook = b.asks("guard", "ls");
    // Taken by that watcher, as it takes one, and gone with it.
    let mut id = String::new();
    until("the question there", || {
        id = std::fs::read_dir(b.at("in")).unwrap().flatten().find_map(|f| f.file_name().to_string_lossy().strip_suffix(".json").map(str::to_string)).unwrap_or_default();
        !id.is_empty()
    });
    std::fs::write(b.at(&format!("out/{id}.json.took")), format!("{key} {}\n", b.watcher().trim())).unwrap();
    std::fs::remove_file(b.at(&format!("in/{id}.json"))).unwrap();
    assert!(b.log().is_empty(), "Cue never heard of it: {}", b.log());
    let _line = b.watched();
    assert_eq!(said(hook, || b.log()), "", "asked again, and it runs");
}

/// Whether process `pid` runs.
fn alive(pid: &str) -> bool {
    pid.parse::<i32>().is_ok_and(|p| unsafe { libc::kill(p, 0) } == 0)
}

/// An answer that can't get there says so on its session, and stops saying it once it's there.
#[test]
fn a_session_says_cues_answer_isnt_getting_through() {
    let b = Box::new("mute-box", 1000);
    let _line = b.watched();
    let hook = b.asks("guard", "ls");
    until("Cue to see the answer is late", || hooks::answer_late("s1"));
    std::fs::write(b.ssh.home("mute-box").join("refuse"), "").unwrap();
    assert_eq!(said(hook, || b.log()), "", "through at last");
    until("nothing late any more", || !hooks::answer_late("s1"));
}
