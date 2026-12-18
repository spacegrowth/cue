//! Tests for a machine's hooks: the scripts run under /bin/sh, the watcher's stream, and events reaching Cue.

use super::events::to_cue;
use super::scripts::{watch_script, wrap_status_line, SCRIPT, STATUS, STATUS_CMD, WATCH};
use super::watch::{capped_line, parse};
use super::*;
use crate::machines;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::time::Duration;

/// A watcher ends every other watcher of this user (as on a machine, where there is one ~/.cue):
/// the tests that run one take turns.
pub(super) static WATCHERS: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// A watcher a test started, ended with the test however it ends: one whose test failed before ending it ran on
/// for good, holding its output open, and the test's reader thread with it (#1688: named as still running when a
/// full run was stopped, long after that test had failed).
pub(super) struct Watcher(pub(super) std::process::Child);

impl Watcher {
    pub(super) fn start(script: &str, home: &std::path::Path, out: Stdio) -> Watcher {
        Watcher(Command::new("/bin/sh").arg("-c").arg(script).env("HOME", home).stdout(out).spawn().unwrap())
    }

    /// Lines of its output, each with when it came.
    pub(super) fn lines(&mut self) -> std::sync::mpsc::Receiver<(String, std::time::Instant)> {
        let (tx, rx) = std::sync::mpsc::channel();
        let out = self.0.stdout.take().unwrap();
        std::thread::spawn(move || {
            for l in BufReader::new(out).lines().map_while(Result::ok) {
                let _ = tx.send((l, std::time::Instant::now()));
            }
        });
        rx
    }

    /// Whether it has registered itself as this Mac's watcher (~/.cue/watcher-<this Mac> names it): until then
    /// another one started after it can register first and be the one that steps aside.
    fn registered(&self, home: &std::path::Path) -> bool {
        let me = self.0.id().to_string();
        std::fs::read_dir(home.join(".cue")).into_iter().flatten().flatten().any(|e| {
            e.file_name().to_string_lossy().starts_with("watcher-") && std::fs::read_to_string(e.path()).is_ok_and(|s| s.trim() == me)
        })
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Never with the CUE_HOSTED of whatever runs the tests (a hosted session): the script then skips most events.
fn run_sh(script: &str, home: &std::path::Path, args: &[&str], input: &str) -> String {
    let mut c = Command::new("/bin/sh").arg("-c").arg(script).arg("cue-hook").args(args).env("HOME", home).env_remove("CUE_HOSTED").env("TMUX", "/tmp/x,1,0").env("TMUX_PANE", "%7").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    String::from_utf8_lossy(&c.wait_with_output().unwrap().stdout).to_string()
}

/// Cue's answer to the question waiting in `f` (in ~/.cue/in), as Cue writes it: the question's code, then `answer`.
fn answer_to(f: &std::path::Path, answer: &str) -> String {
    let ev: Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
    super::events::answer_file(&super::events::nonce_of(&ev).expect("the question carries its code"), answer)
}

/// The question waiting in ~/.cue/in, as the watcher sees it: a whole `<id>.json`, never the `<id>.tmp` the hook is
/// still writing (taking that one, the test read it half-written or after the hook moved it).
fn question_in(home: &std::path::Path) -> Option<(std::path::PathBuf, String)> {
    let f = std::fs::read_dir(home.join(".cue/in")).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "json"))?;
    let id = f.file_stem()?.to_string_lossy().to_string();
    Some((f, id))
}

/// Puts Cue's answer for question `id` in ~/.cue/out as Cue does: written aside, then moved in whole, so the hook
/// never reads it half-written (and throws it away as not Cue's).
fn send_answer(home: &std::path::Path, id: &str, body: &str) {
    let tmp = home.join(format!(".cue/out/{id}.tmp"));
    std::fs::write(&tmp, body).unwrap();
    std::fs::rename(&tmp, home.join(format!(".cue/out/{id}.json"))).unwrap();
}

#[test]
fn the_status_line_tells_cue_the_window_when_it_changes_or_every_10_minutes_and_shows_yours_unchanged() {
    let home = std::env::temp_dir().join(format!("cue-status-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(".cue/in")).unwrap();
    std::fs::write(home.join(".cue/cue-hook"), SCRIPT).unwrap();
    std::fs::set_permissions(home.join(".cue/cue-hook"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    // Yours: prints the model it was given (so it got the same input), with a quote in it.
    std::fs::write(home.join(".cue/statusline.orig"), r#"sed -n 's/.*"display_name":"\([^"]*\)".*/[\1] it'"'"'s mine/p'"#).unwrap();
    let input = |win: u64| format!(r#"{{"session_id":"abc-123","model":{{"display_name":"Opus"}},"context_window":{{"context_window_size":{win},"used_percentage":12}},"cost":{{"total_cost_usd":1.5}}}}"#);
    let events = || std::fs::read_dir(home.join(".cue/in")).unwrap().count();
    assert_eq!(run_sh(STATUS, &home, &[], &input(200_000)).trim(), "[Opus] it's mine", "your status line, as it was");
    assert_eq!(events(), 1, "the window, told once");
    let ev: Value = serde_json::from_str(&std::fs::read_to_string(std::fs::read_dir(home.join(".cue/in")).unwrap().next().unwrap().unwrap().path()).unwrap()).unwrap();
    assert_eq!(to_cue("box", &ev), Some(json!({ "type": "usage", "session_id": "abc-123", "window": 200_000, "machine": "box" })), "only the window, from that machine");
    run_sh(STATUS, &home, &[], &input(200_000));
    assert_eq!(events(), 1, "the same again: nothing new (it refreshes often)");
    run_sh(STATUS, &home, &[], &input(1_000_000));
    assert_eq!(events(), 2, "a new window: told");
    // The same window 11 minutes on: told again (one lost while Cue couldn't hear the machine comes back).
    let stamp = home.join(".cue/win/abc-123");
    std::fs::File::options().write(true).open(&stamp).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(11 * 60)).unwrap();
    run_sh(STATUS, &home, &[], &input(1_000_000));
    assert_eq!(events(), 3, "the same window, 10 minutes on: told again");
    run_sh(STATUS, &home, &[], &input(1_000_000));
    assert_eq!(events(), 3, "and then not again at once");
    // No status line of yours: it shows nothing, and still tells Cue.
    std::fs::remove_file(home.join(".cue/statusline.orig")).unwrap();
    assert_eq!(run_sh(STATUS, &home, &[], &input(200_000)), "");
    assert_eq!(events(), 4);
    std::fs::remove_dir_all(&home).ok();
}

/// On a real machine, by hand: CUE_HOME=<a Cue folder listing it> CUE_MACHINE=name cargo test -q
/// setup_on_a_machine -- --ignored --nocapture. Sets Cue up there for real (backing up its settings).
#[test]
#[ignore]
fn setup_on_a_machine() {
    let Ok(name) = std::env::var("CUE_MACHINE") else { return };
    let m = machines::get(&name).unwrap();
    let first = setup(&m, &json!({ "claude": true })).unwrap();
    println!("first: {first:?}");
    let again = setup(&m, &json!({ "claude": true })).unwrap();
    assert!(again.is_empty(), "set up already: nothing done the second time ({again:?})");
    let cfg: Value = serde_json::from_str(&machines::run(&m.host, r#"cat "$HOME/.claude/settings.json""#).unwrap()).unwrap();
    assert_eq!(cfg["statusLine"]["command"], STATUS_CMD);
    assert!(machines::run(&m.host, r#"test -x "$HOME/.cue/cue-statusline" && echo ok"#).unwrap().contains("ok"));
}

#[test]
fn cues_status_line_goes_in_once_keeping_yours_to_run() {
    let cfg = json!({ "statusLine": { "type": "command", "command": "bash ~/.claude/line.sh", "padding": 0 }, "model": "opus" });
    let (wrapped, was) = wrap_status_line(&cfg).unwrap();
    assert_eq!(was, "bash ~/.claude/line.sh");
    assert_eq!(wrapped["statusLine"], json!({ "type": "command", "command": "\"$HOME/.cue/cue-statusline\"", "padding": 0 }), "yours replaced, its other settings kept");
    assert_eq!(wrapped["model"], "opus", "everything else as it was");
    assert!(wrap_status_line(&wrapped).is_none(), "in already: nothing to do, and the saved one stays");
    let (none, was) = wrap_status_line(&json!({})).unwrap();
    assert_eq!((none["statusLine"]["command"].as_str(), was.as_str()), (Some("\"$HOME/.cue/cue-statusline\""), ""), "none of yours: Cue's, showing nothing");
}

#[test]
fn the_watcher_hands_an_event_over_within_a_fraction_of_a_second() {
    let _turn = WATCHERS.lock().unwrap_or_else(|e| e.into_inner());
    // A folder no other test names (#1720: two tests that used this one deleted it under the watcher in full runs;
    // xtask check now fails on a shared name). Gone however the test ends, and with it any round still held.
    let home = Gone(std::env::temp_dir().join(format!("cue-watch-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&home.0);
    std::fs::create_dir_all(home.0.join(".cue/in")).unwrap();
    // Its rounds in step with the test: the `sleep` each one ends with is a stand-in, first on its PATH, that numbers
    // the round (in ~/.cue/rounds), says it with how long it is to sleep ("@@round N 0.1"), and sleeps only once the
    // test lets that round go (~/.cue/go, the last round let go). So the test knows from the watcher which round it
    // is in when the event comes, never from the wall's clock, which a busy Mac stretches (#1695). A link to the one
    // program the stand-ins share (fake_claude::runner), not a new program here: macOS checks a new one first,
    // slowly (#1689).
    let bin = home.0.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("steps"), concat!(
        "c=\"$HOME/.cue\"; echo >> \"$c/rounds\"; n=$(($(wc -l < \"$c/rounds\"))); echo \"@@round $n $*\"\n",
        "until [ \"$(cat \"$c/go\" 2>/dev/null)\" -ge \"$n\" ] 2>/dev/null || [ ! -d \"$c\" ]; do /bin/sleep 0.01; done\n",
        "exec /bin/sleep \"$@\"\n",
    )).unwrap();
    std::os::unix::fs::symlink(crate::testing::fake_claude::runner(), bin.join("sleep")).unwrap();
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default());
    let mut c = Watcher(Command::new("/bin/sh").arg("-c").arg(watch_script()).env("HOME", &home.0).env("PATH", path).stdout(Stdio::piped()).spawn().unwrap());
    let rx = c.lines();
    // Only so a watcher that stopped fails the test instead of hanging it: nothing here waits on time to pass.
    let next = || rx.recv_timeout(Duration::from_secs(60)).expect("the watcher goes on").0;
    let go = |n: usize| std::fs::write(home.0.join(".cue/go"), n.to_string()).unwrap();
    assert_eq!(next(), "@@hb", "it says it's alive first");
    // Three rounds after its beat, mid-second: a watcher that looked only at its once-a-second beat would hand the
    // event over seven rounds later. Each round a tenth of a second.
    for want in 1..=3 {
        assert_eq!(next(), format!("@@round {want} 0.1"), "its rounds, one after another, each a tenth of a second");
        if want < 3 {
            go(want);
        }
    }
    // Dropped while it is held in round 3, its look done: whole, as the hook puts it there (written aside, then moved).
    std::fs::write(home.0.join(".cue/in/123-4.tmp"), "{\"event\":\"stop\"}\n").unwrap();
    std::fs::rename(home.0.join(".cue/in/123-4.tmp"), home.0.join(".cue/in/123-4.json")).unwrap();
    go(3);
    // Its next look, a tenth of a second on, hands it over: before round 4 (and before the beat, six rounds off).
    let line = next();
    drop(c);
    assert_eq!(line, r#"@@123-4 {"event":"stop"}"#, "handed over at its very next look, a tenth of a second after it came");
}

/// A test's folder, deleted however the test ends.
struct Gone(std::path::PathBuf);

impl Drop for Gone {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_new_watcher_ends_the_one_before_and_gets_every_event() {
    let _turn = WATCHERS.lock().unwrap_or_else(|e| e.into_inner());
    let home = Gone(std::env::temp_dir().join(format!("cue-watch2-{}", std::process::id())));
    let home = &home.0;
    let _ = std::fs::remove_dir_all(home);
    std::fs::create_dir_all(home.join(".cue/in")).unwrap();
    // Only so a watcher that stopped fails the test instead of hanging it: every wait below is on what the watchers
    // do, never on time passing, which a Mac busy with a full run stretches (#1721).
    let stuck = Duration::from_secs(60);
    let until = |what: &str, done: &mut dyn FnMut() -> bool| {
        let since = std::time::Instant::now();
        while !done() {
            assert!(since.elapsed() < stuck, "{what}");
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    // A watcher left behind by an earlier Cue (its output going nowhere, as on a server that never ends it).
    let mut old = Watcher::start(&watch_script(), home, Stdio::null());
    // Registered before the new one starts (#1688): a pause of 400 ms was taken to be enough, and on a Mac busy
    // with a full run the old one could register after the new one, which then left instead of it.
    until("the earlier watcher registers itself", &mut || old.registered(home));
    let mut c = Watcher::start(&watch_script(), home, Stdio::piped());
    let rx = c.lines();
    let next = || rx.recv_timeout(stuck).expect("the new watcher goes on").0;
    // Alive, its disk never taken to be full: the earlier one stamps too as it steps aside, and when both wrote their
    // stamp aside under one name, one moved the other's away and that one said "@@full" (#1721).
    assert_eq!(next(), "@@hb");
    until("the earlier watcher leaves at its next look", &mut || matches!(old.0.try_wait(), Ok(Some(_))));
    // Each whole, as the hook puts it there (written aside, then moved): written in place, the watcher could take
    // one before its line was in.
    for i in 0..10 {
        let tmp = home.join(format!(".cue/in/9-{i}.tmp"));
        std::fs::write(&tmp, format!("{{\"n\":{i}}}\n")).unwrap();
        std::fs::rename(&tmp, home.join(format!(".cue/in/9-{i}.json"))).unwrap();
    }
    let mut got = vec![];
    while got.len() < 10 {
        let l = next();
        if l != "@@hb" {
            got.push(l);
        }
    }
    drop((old, c));
    got.sort();
    assert_eq!(got, (0..10).map(|i| format!("@@9-{i} {{\"n\":{i}}}")).collect::<Vec<_>>(), "every event, whole, to the current watcher");
}

#[test]
fn another_macs_watcher_is_left_alone_and_an_event_a_dead_watcher_claimed_is_delivered() {
    let _turn = WATCHERS.lock().unwrap_or_else(|e| e.into_inner());
    let home = std::env::temp_dir().join(format!("cue-watch3-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(".cue/in")).unwrap();
    let mut other = Watcher::start(&WATCH.replace("@MAC@", "another-mac"), &home, Stdio::null());
    std::thread::sleep(Duration::from_millis(400));
    // Claimed by a watcher that died before handing it over (no process has that pid).
    std::fs::write(home.join(".cue/in/7-1.json.999999"), "{\"n\":7}\n").unwrap();
    let mut c = Watcher::start(&watch_script(), &home, Stdio::piped());
    let rx = c.lines();
    // The other Mac's watcher may take it first: then it's handed over there, which is fine too.
    let mut got = None;
    let end = std::time::Instant::now() + Duration::from_secs(3);
    while std::time::Instant::now() < end {
        if let Ok((l, _)) = rx.recv_timeout(Duration::from_millis(200)) {
            if l != "@@hb" {
                got = Some(l);
                break;
            }
        }
    }
    // Its file goes right after its line is printed.
    let count = || std::fs::read_dir(home.join(".cue/in")).unwrap().count();
    let left = (0..20).map(|_| { std::thread::sleep(Duration::from_millis(50)); count() }).find(|n| *n == 0).unwrap_or_else(count);
    let other_alive = matches!(other.0.try_wait(), Ok(None));
    drop((other, c));
    let _ = std::fs::remove_dir_all(&home);
    assert!(other_alive, "another Mac's watcher keeps running");
    assert_eq!(left, 0, "the claimed event was put back and handed over");
    if let Some(l) = got {
        assert_eq!(l, r#"@@7-1 {"n":7}"#);
    }
}

#[test]
fn a_line_from_a_machine_is_capped_and_the_stream_goes_on_after_one_too_long() {
    let long = "x".repeat(50);
    let data = format!("@@hb\r\n{long}\nshort\nlast");
    let mut r = BufReader::with_capacity(8, data.as_bytes());
    assert_eq!(capped_line(&mut r, 20).unwrap(), Some(Some("@@hb".into())));
    assert_eq!(capped_line(&mut r, 20).unwrap(), Some(None), "over the cap: skipped whole");
    assert_eq!(capped_line(&mut r, 20).unwrap(), Some(Some("short".into())), "and the next line is intact");
    assert_eq!(capped_line(&mut r, 20).unwrap(), Some(Some("last".into())), "a last line without its newline");
    assert_eq!(capped_line(&mut r, 20).unwrap(), None, "the end");
    let mut exact = BufReader::new("12345\n".as_bytes());
    assert_eq!(capped_line(&mut exact, 5).unwrap(), Some(Some("12345".into())), "the cap counts the line, not its newline");
}

#[test]
fn the_watcher_drops_answers_nobody_collected_after_a_day() {
    let _turn = WATCHERS.lock().unwrap_or_else(|e| e.into_inner());
    let home = std::env::temp_dir().join(format!("cue-watch-old-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(".cue/out")).unwrap();
    let (old, fresh) = (home.join(".cue/out/1-1.json"), home.join(".cue/out/2-2.json"));
    std::fs::write(&old, "{}").unwrap();
    std::fs::write(&fresh, "{}").unwrap();
    let two_days_ago = std::time::SystemTime::now() - Duration::from_secs(2 * 86400);
    std::fs::File::options().write(true).open(&old).unwrap().set_modified(two_days_ago).unwrap();
    let mut c = Watcher::start(&watch_script(), &home, Stdio::piped());
    let mut r = BufReader::new(c.0.stdout.take().unwrap());
    let _ = capped_line(&mut r, 1024); // the first heartbeat: the sweep ran just before it
    std::thread::sleep(Duration::from_millis(300));
    drop(c);
    let (old_there, fresh_there) = (old.exists(), fresh.exists());
    let _ = std::fs::remove_dir_all(&home);
    assert!(!old_there, "a day-old answer is gone");
    assert!(fresh_there, "a fresh one stays");
}

#[test]
fn events_waiting_on_the_machine_come_before_its_first_beat() {
    let _turn = WATCHERS.lock().unwrap_or_else(|e| e.into_inner());
    // An agent ended while Cue wasn't watching: its event waits in ~/.cue/in. The stream hands it
    // over before saying the machine is reached, so a rebuild on reaching it knows it ended.
    let home = std::env::temp_dir().join(format!("cue-watch-q-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(".cue/in")).unwrap();
    std::fs::write(home.join(".cue/in/100-1.json"), "{\"event\":\"end\"}\n").unwrap();
    let mut c = Watcher::start(&watch_script(), &home, Stdio::piped());
    let mut lines = BufReader::new(c.0.stdout.take().unwrap()).lines();
    let first = lines.next().unwrap().unwrap();
    let second = lines.next().unwrap().unwrap();
    drop(c);
    let _ = std::fs::remove_dir_all(&home);
    assert_eq!((first.as_str(), second.as_str()), (r#"@@100-1 {"event":"end"}"#, "@@hb"));
}

#[test]
fn the_hook_drops_each_event_for_cue_and_never_waits_when_cue_isnt_watching() {
    let home = std::env::temp_dir().join(format!("cue-mh-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    run_sh(SCRIPT, &home, &["stop", "claude"], r#"{"session_id":"s1","last_assistant_message":"Done."}"#);
    let files: Vec<_> = std::fs::read_dir(home.join(".cue/in")).unwrap().flatten().collect();
    assert_eq!(files.len(), 1);
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(files[0].metadata().unwrap().permissions().mode() & 0o777, 0o600, "the event is readable by you only");
    }
    let ev: Value = serde_json::from_str(&std::fs::read_to_string(files[0].path()).unwrap()).unwrap();
    assert_eq!(ev["event"], "stop");
    assert_eq!(ev["pane"], "%7");
    assert_eq!(ev["input"]["last_assistant_message"], "Done.");
    // A permission with nobody watching: it leaves at once, with no answer (the terminal asks).
    let t = std::time::Instant::now();
    let out = run_sh(SCRIPT, &home, &["permission", "claude"], r#"{"session_id":"s1","tool_name":"Bash"}"#);
    assert!(out.is_empty() && t.elapsed() < Duration::from_secs(3));
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_permission_waits_for_cues_answer_while_cue_is_watching() {
    let home = std::env::temp_dir().join(format!("cue-mh2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(".cue/out")).unwrap();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    std::fs::write(home.join(".cue/watching"), format!("{now}\n")).unwrap();
    let h2 = home.clone();
    // Cue's side: answer whatever question shows up.
    let answerer = std::thread::spawn(move || {
        for _ in 0..300 {
            std::thread::sleep(Duration::from_millis(100));
            if let Some((f, id)) = question_in(&h2) {
                send_answer(&h2, &id, &answer_to(&f, r#"{"decision":"allow"}"#));
                return;
            }
        }
    });
    let out = run_sh(SCRIPT, &home, &["permission", "claude"], r#"{"session_id":"s1","tool_name":"Bash"}"#);
    answerer.join().unwrap();
    assert_eq!(out.trim_end(), r#"{"decision":"allow"}"#);
    let _ = std::fs::remove_dir_all(&home);
}

/// Anything on the machine can write in ~/.cue/out: an answer there without the question's code (which only the hook
/// and Cue know) is thrown away, and the hook waits on for Cue's.
#[test]
fn an_answer_without_the_questions_code_is_never_taken() {
    let home = std::env::temp_dir().join(format!("cue-mh5-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(".cue/out")).unwrap();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    std::fs::write(home.join(".cue/watching"), format!("{now}\n")).unwrap();
    let h2 = home.clone();
    let answerer = std::thread::spawn(move || {
        for _ in 0..300 {
            std::thread::sleep(Duration::from_millis(100));
            let Some((f, id)) = question_in(&h2) else { continue };
            let out = h2.join(format!(".cue/out/{id}.json"));
            // The agent's tries: the answer bare (as before codes), and under a code of its own.
            for forged in [r#"{"decision":"allow"}"#.to_string(), super::events::answer_file("ffffffffffffffffffffffffffffffff", r#"{"decision":"allow"}"#)] {
                std::fs::write(&out, forged).unwrap();
                for _ in 0..150 {
                    std::thread::sleep(Duration::from_millis(100));
                    if !out.exists() {
                        break;
                    }
                }
                assert!(!out.exists(), "the hook threw it away");
            }
            send_answer(&h2, &id, &answer_to(&f, r#"{"decision":"deny"}"#));
            return;
        }
        panic!("no question");
    });
    let out = run_sh(SCRIPT, &home, &["permission", "claude"], r#"{"session_id":"s1","tool_name":"Bash"}"#);
    answerer.join().unwrap();
    assert_eq!(out.trim_end(), r#"{"decision":"deny"}"#, "only Cue's answer, with the code, is taken");
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_permission_keeps_waiting_through_an_empty_read_of_the_stamp() {
    let home = std::env::temp_dir().join(format!("cue-mh4-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(".cue/out")).unwrap();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    std::fs::write(home.join(".cue/watching"), format!("{now}\n")).unwrap();
    let h2 = home.clone();
    // The stamp is empty for a while (as it is for an instant each time the watcher rewrote it by
    // truncating), then back; then Cue answers.
    let answerer = std::thread::spawn(move || {
        std::fs::write(h2.join(".cue/watching"), "").unwrap();
        std::thread::sleep(Duration::from_millis(1200));
        std::fs::write(h2.join(".cue/watching"), format!("{now}\n")).unwrap();
        for _ in 0..300 {
            std::thread::sleep(Duration::from_millis(100));
            if let Some((f, id)) = question_in(&h2) {
                send_answer(&h2, &id, &answer_to(&f, r#"{"decision":"allow"}"#));
                return;
            }
        }
    });
    let out = run_sh(SCRIPT, &home, &["permission", "claude"], r#"{"session_id":"s1","tool_name":"Bash"}"#);
    answerer.join().unwrap();
    assert_eq!(out.trim_end(), r#"{"decision":"allow"}"#, "an empty read of the stamp isn't Cue gone");
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_question_cue_has_taken_still_gets_its_answer_after_the_line_goes_quiet() {
    let home = std::env::temp_dir().join(format!("cue-mh3-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(".cue/out")).unwrap();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    std::fs::write(home.join(".cue/watching"), format!("{now}\n")).unwrap();
    let h2 = home.clone();
    // Cue takes the question, then goes quiet for a minute (asleep, Wi-Fi), then answers.
    let answerer = std::thread::spawn(move || {
        for _ in 0..300 {
            std::thread::sleep(Duration::from_millis(100));
            if let Some((f, id)) = question_in(&h2) {
                let answer = answer_to(&f, r#"{"decision":"allow"}"#);
                std::fs::rename(&f, h2.join(format!(".cue/in/{id}.json.1"))).unwrap();
                std::fs::write(h2.join(".cue/watching"), format!("{}\n", now - 60)).unwrap();
                std::thread::sleep(Duration::from_millis(1500));
                send_answer(&h2, &id, &answer);
                return;
            }
        }
    });
    let out = run_sh(SCRIPT, &home, &["permission", "claude"], r#"{"session_id":"s1","tool_name":"AskUserQuestion"}"#);
    answerer.join().unwrap();
    assert_eq!(out.trim_end(), r#"{"decision":"allow"}"#, "a quiet minute after Cue took it isn't the end");
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn an_event_from_a_machine_reaches_cue_as_the_macs_hook_would_send_it_placed_on_that_machine() {
    let ev = json!({ "event": "prompt", "harness": "claude", "pane": "%3", "tmux": "1", "input": { "session_id": "s9", "cwd": "/home/me/app", "prompt": "pwd", "transcript_path": "/home/me/.claude/x.jsonl" } });
    let m = to_cue("build-box", &ev).unwrap();
    assert_eq!(m["type"], "event");
    assert_eq!(m["event"], "active");
    assert_eq!(m["message"], "pwd");
    assert_eq!(m["machine"], "build-box");
    assert_eq!(m["tmux_pane"], "%3");
    let ask = to_cue("build-box", &json!({ "event": "permission", "harness": "claude", "input": { "session_id": "s9", "tool_name": "Bash", "tool_input": { "command": "ls" } } })).unwrap();
    assert_eq!(ask["type"], "ask");
    assert_eq!(ask["kind"], "permission");
    assert_eq!(ask["tmux_pane"], "", "not in tmux: no pane");
    assert!(to_cue("b", &json!({ "event": "whatever", "input": {} })).is_none());
    assert_eq!(parse(r#"@@1700000000-42 {"event":"stop","input":{}}"#).unwrap().0, "1700000000-42");
    assert!(parse("@@../../x {}").is_none(), "an id is digits and a dash");
}

#[test]
fn a_hosted_agents_events_stay_on_the_machine() {
    let home = std::env::temp_dir().join(format!("cue-hook-hosted-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(".cue/in")).unwrap();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    std::fs::write(home.join(".cue/watching"), format!("{now}\n")).unwrap();
    let hosted = |args: &[&str], input: &str| {
        // Never the CUE_HOSTED_SESSION of a hosted session running the tests: "s1" would then be another session's.
        let mut c = Command::new("/bin/sh").arg("-c").arg(SCRIPT).arg("cue-hook").args(args).env("HOME", &home).env("CUE_HOSTED", "1").env_remove("CUE_HOSTED_SESSION").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        c.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
        let t = std::time::Instant::now();
        let out = String::from_utf8_lossy(&c.wait_with_output().unwrap().stdout).to_string();
        (out, t.elapsed())
    };
    // A permission ask, a turn's end, a prompt: nothing for Cue and no wait, even while Cue watches (Cue hears them
    // itself, over cue-host). The hook waits only on a question it handed to Cue, and handing one writes in ~/.cue/in
    // (and takes it back from there after the wait): ~/.cue/in left as it was is the proof. A wait is 20s of no answer
    // with Cue watching (scripts.rs `quiet`), so it also shows in the time; the hook's own start, five small programs
    // before it leaves, took over a second under a full run's load (#1692: once 1s was the limit).
    let in_dir = home.join(".cue/in");
    let at = |d: &std::path::Path| std::fs::metadata(d).and_then(|m| m.modified()).unwrap();
    std::thread::sleep(Duration::from_millis(10));
    let before = at(&in_dir);
    for (args, input) in [(&["permission", "claude"][..], r#"{"session_id":"s1","tool_name":"Bash"}"#), (&["stop", "claude"][..], r#"{"session_id":"s1"}"#), (&["prompt", "claude"][..], r#"{"session_id":"s1","prompt":"hi"}"#)] {
        let (out, took) = hosted(args, input);
        assert_eq!(out, "");
        assert_eq!(at(&in_dir), before, "{args:?}: nothing handed to Cue, not even for a moment");
        assert!(took < Duration::from_secs(10), "{args:?} never waits for an answer ({took:?})");
    }
    let written = std::fs::read_dir(&in_dir).unwrap().count();
    assert_eq!(written, 0, "nothing handed to Cue");
    // Ask me before's check is the hook's alone (#1195): handed to Cue, marked hosted, waiting for its answer. Looked
    // for until the hook has handed it, however slow its start (#1692): not a 5s window that a loaded run can miss.
    let h2 = home.clone();
    let answerer = std::thread::spawn(move || {
        for _ in 0..300 {
            std::thread::sleep(Duration::from_millis(100));
            if let Some((f, id)) = question_in(&h2) {
                let ev: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
                send_answer(&h2, &id, &answer_to(&f, ""));
                return ev;
            }
        }
        panic!("the check never reached Cue");
    });
    std::fs::create_dir_all(home.join(".cue/out")).unwrap();
    let (out, _) = hosted(&["guard", "claude"], r#"{"session_id":"s1","tool_name":"Bash","tool_input":{"command":"git push origin main"}}"#);
    let ev = answerer.join().unwrap();
    assert_eq!((ev["event"].as_str(), ev["hosted"].as_str()), (Some("guard"), Some("1")));
    assert_eq!(to_cue("box", &ev).unwrap()["type"], "guard");
    assert_eq!(out, "", "Cue let it run");
    let _ = std::fs::remove_dir_all(&home);
}

/// Ask me before on a machine: Cue's PreToolUse entry goes into each agent's settings with the rest, once, next to
/// yours, as on this Mac (Claude Code's Bash; any tool for Codex), with the agent's own long wait.
#[test]
fn a_machines_agents_get_the_ask_me_before_check_once_beside_their_own() {
    let yours = json!({ "matcher": "Read", "hooks": [{ "type": "command", "command": "my-check" }] });
    for (harness, matcher, wait) in [("claude", "Bash", 86400), ("codex", "*", 3600)] {
        let cfg = json!({ "hooks": { "PreToolUse": [yours.clone()] }, "model": "x" });
        let once = super::setup::settings_with_hooks(cfg, harness).unwrap();
        let pre = once["hooks"]["PreToolUse"].as_array().unwrap();
        assert_eq!(pre.len(), 2, "{harness}: yours and Cue's: {once}");
        assert_eq!(pre[0], yours, "{harness}: yours kept as it was");
        assert_eq!(pre[1], json!({ "matcher": matcher, "hooks": [{ "type": "command", "command": format!("\"$HOME/.cue/cue-hook\" guard {harness}"), "timeout": wait }] }));
        assert_eq!(once["model"], "x");
        assert!(once["hooks"]["PermissionRequest"].is_array(), "{harness}: the rest of Cue's hooks too");
        assert_eq!(super::setup::settings_with_hooks(once.clone(), harness).unwrap(), once, "{harness}: set up already: nothing changes");
    }
    let fresh = super::setup::settings_with_hooks(json!({}), "claude").unwrap();
    assert_eq!(fresh["hooks"]["PreToolUse"].as_array().map(Vec::len), Some(1), "none of yours: Cue's alone");
}

/// A checked tool call from a machine reaches Cue as the guard a hosted Pi's does: its whole input and the branch the
/// hook read there, for Cue to read the kinds from (it can't look on the machine), placed on that machine.
#[test]
fn a_checked_tool_call_from_a_machine_reaches_cue_with_its_branch() {
    let ev = json!({ "event": "guard", "harness": "codex", "branch": "work", "input": { "session_id": "s9", "cwd": "/srv/app", "tool_name": "shell", "tool_input": { "command": ["bash", "-lc", "git push"] } } });
    let m = to_cue("box", &ev).unwrap();
    assert_eq!(m["type"], "guard");
    assert_eq!((m["harness"].as_str(), m["machine"].as_str(), m["session_id"].as_str(), m["cwd"].as_str()), (Some("codex"), Some("box"), Some("s9"), Some("/srv/app")));
    assert_eq!((m["tool_name"].as_str(), m["branch"].as_str(), m["checked"].as_bool()), (Some("shell"), Some("work"), Some(false)));
    assert_eq!(m["tool_input"], json!({ "command": ["bash", "-lc", "git push"] }));
    let claude = to_cue("box", &json!({ "event": "guard", "input": { "session_id": "s9", "tool_name": "Bash", "tool_input": { "command": "rm -rf build" } } })).unwrap();
    assert_eq!((claude["harness"].as_str(), claude["branch"].as_str()), (Some("claude"), Some("")), "no harness said: Claude Code; no branch read: none");
}

/// The hook's side of Ask me before: with nobody watching a call runs at once (Cue never reached, as on this Mac);
/// with Cue watching every call goes to Cue with the branch of its folder and prints Cue's answer; and Cue gone after
/// taking it stops it with why.
#[test]
fn a_checked_tool_call_on_a_machine_waits_for_cue_or_is_stopped_once_cue_had_it() {
    let home = std::env::temp_dir().join(format!("cue-mh-guard-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let repo = home.join("app");
    std::fs::create_dir_all(&repo).unwrap();
    assert!(Command::new("git").args(["init", "-q", "-b", "work"]).current_dir(&repo).status().unwrap().success());
    let call = |cmd: &str| json!({ "session_id": "s1", "cwd": repo.to_string_lossy(), "tool_name": "Bash", "tool_input": { "command": cmd } }).to_string();
    let inbox = || std::fs::read_dir(home.join(".cue/in")).map(|d| d.count()).unwrap_or(0);
    let now = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    // Nobody watching: it runs, at once.
    let t = std::time::Instant::now();
    assert_eq!(run_sh(SCRIPT, &home, &["guard", "claude"], &call("git push origin main")), "");
    assert!(t.elapsed() < Duration::from_secs(3), "never waits when Cue isn't watching");
    assert_eq!(inbox(), 0, "the event taken back");
    // Watching: Cue's answer, as Cue wrote it; the event carried the branch.
    std::fs::create_dir_all(home.join(".cue/out")).unwrap();
    std::fs::write(home.join(".cue/watching"), format!("{}\n", now())).unwrap();
    let answer = crate::hook::guard_output(&json!({ "behavior": "deny", "message": "not today" }), "claude").unwrap().to_string();
    let take = |gone: bool| {
        let (h2, answer) = (home.clone(), answer.clone());
        std::thread::spawn(move || {
            for _ in 0..300 {
                std::thread::sleep(Duration::from_millis(100));
                // A question once it's whole (`<id>.json`), as Cue takes them: never the hook's `<id>.tmp` it's still
                // writing, which a busy Mac left there long enough to be read half written or moved away (#1421).
                let Some(f) = std::fs::read_dir(h2.join(".cue/in")).ok().and_then(|d| d.flatten().find(|e| e.path().extension().is_some_and(|x| x == "json"))) else { continue };
                let id = f.path().file_stem().unwrap().to_string_lossy().to_string();
                let ev: Value = serde_json::from_str(&std::fs::read_to_string(f.path()).unwrap()).unwrap();
                let file = answer_to(&f.path(), &answer);
                std::fs::rename(f.path(), h2.join(format!(".cue/in/{id}.json.1"))).unwrap();
                if gone {
                    // Cue took it, then nothing for over ten minutes. Only once the hook has looked again since the
                    // take: it reads whether its question was taken, then the stamp, so a stamp gone stale between
                    // the two reads looked like Cue never having had it, and it left saying nothing (#1421; the
                    // stamp really ages over minutes). It throws away an answer without its code at the start of
                    // each look, so one left for it and gone again says it has looked.
                    let seen = h2.join(format!(".cue/out/{id}.json"));
                    std::fs::write(&seen, "not Cue's\n").unwrap();
                    while seen.exists() {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    let then = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() - 700;
                    std::fs::write(h2.join(".cue/watching"), format!("{then}\n")).unwrap();
                } else {
                    std::fs::write(h2.join(format!(".cue/out/{id}.json")), &file).unwrap();
                }
                return Some(ev);
            }
            None
        })
    };
    // Every call goes to Cue, which judges it whole: one with no telling word in it (a git alias, a script) too.
    for cmd in ["git push", "git p", "./ship.sh"] {
        let taker = take(false);
        let out = run_sh(SCRIPT, &home, &["guard", "claude"], &call(cmd));
        let ev = taker.join().unwrap().expect("the call went to Cue");
        assert_eq!(out.trim_end(), answer, "Cue's answer, as the agent's PreToolUse output");
        assert_eq!((ev["event"].as_str(), ev["branch"].as_str()), (Some("guard"), Some("work")), "{ev}");
        assert_eq!(to_cue("box", &ev).unwrap()["tool_input"]["command"], cmd);
        for f in std::fs::read_dir(home.join(".cue/in")).unwrap().flatten() {
            let _ = std::fs::remove_file(f.path());
        }
    }
    // Cue gone after it had the call: stopped, with the same why the Mac's hook gives, for Claude Code and Codex.
    for harness in ["claude", "codex"] {
        std::fs::write(home.join(".cue/watching"), format!("{}\n", now())).unwrap();
        let taker = take(true);
        let out = run_sh(SCRIPT, &home, &["guard", harness], &call("rm -rf src"));
        assert!(taker.join().unwrap().is_some());
        let got: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{harness}: {e}: {out:?}"));
        assert_eq!(Some(got), crate::hook::guard_output(&json!({ "behavior": "deny", "message": crate::hook::LOST }), harness), "{harness}");
        for f in std::fs::read_dir(home.join(".cue/in")).unwrap().flatten() {
            let _ = std::fs::remove_file(f.path());
        }
    }
    let _ = std::fs::remove_dir_all(&home);
}

/// A Claude session on a machine asks as one on this Mac does (#1195): its ask reaches Cue with the choices Claude
/// offered there (Always… draws them), and an always answer goes back through the hook to Claude with the rule picked,
/// for Claude to save there.
#[test]
fn a_remote_ask_carries_claudes_always_choices_and_an_always_answer_carries_the_rule_back() {
    let rule = json!({ "type": "addRules", "rules": [{ "toolName": "Bash", "ruleContent": "make test" }], "behavior": "allow", "destination": "localSettings" });
    let mode = json!({ "type": "setMode", "mode": "acceptEdits", "destination": "session" });
    let input = json!({ "session_id": "s1", "tool_name": "Bash", "tool_input": { "command": "make test" }, "permission_suggestions": [rule, mode] });
    let home = std::env::temp_dir().join(format!("cue-mh-always-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join(".cue/out")).unwrap();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    std::fs::write(home.join(".cue/watching"), format!("{now}\n")).unwrap();
    let (h2, r2) = (home.clone(), rule.clone());
    // Cue's side: the ask as Cue gets it, then your Always… pick, answered as events::handle answers it.
    let answerer = std::thread::spawn(move || {
        for _ in 0..300 {
            std::thread::sleep(Duration::from_millis(100));
            // The question once it's whole, as Cue takes it: never the hook's `<id>.tmp` it's still writing, which
            // a busy Mac (a full run) left there long enough to be read half written (#1717).
            if let Some((f, id)) = question_in(&h2) {
                let ev: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
                let ask = to_cue("box", &ev).unwrap();
                let pick = json!({ "type": "decision", "behavior": "allow_always", "permission": ask["suggestions"][0] });
                let answer = crate::hook::to_claude(&pick, &ev["input"]).to_string();
                send_answer(&h2, &id, &answer_to(&f, &answer));
                return ask;
            }
        }
        panic!("no ask reached Cue");
    });
    let out = run_sh(SCRIPT, &home, &["permission", "claude"], &input.to_string());
    let ask = answerer.join().unwrap();
    let _ = std::fs::remove_dir_all(&home);
    assert_eq!((ask["type"].as_str(), ask["machine"].as_str()), (Some("ask"), Some("box")));
    assert_eq!(ask["suggestions"], json!([r2, mode]), "Claude's choices, as offered there");
    let got: Value = serde_json::from_str(out.trim()).unwrap();
    assert_eq!(got["hookSpecificOutput"]["hookEventName"], "PermissionRequest");
    assert_eq!(got["hookSpecificOutput"]["decision"], json!({ "behavior": "allow", "updatedPermissions": [rule] }), "the rule picked, for Claude to keep there");
}
