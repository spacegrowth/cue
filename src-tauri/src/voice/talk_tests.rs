//! Voice (stability plan §4, Voice / speak): which hook adds the ask for a short answer and how often, what
//! Settings → Voice says from cue-voice's status lines, its picks, and a stand-in cue-voice that prints
//! scripted lines. The real microphone and speaker are the manual checks (docs/dev/manual-checks.md).

use super::*;
use std::path::PathBuf;

static HELPER: Mutex<Option<PathBuf>> = Mutex::new(None);

/// The cue-voice tests stand in, if any (talk::helper).
pub(super) fn helper() -> Option<PathBuf> {
    crate::locking::lock(&HELPER, "the voice helper's stand-in").clone().filter(|p| p.exists())
}

/// A Cue folder of the test's own with `voice.json` holding `prefs`, no status from cue-voice yet and no
/// stand-in; all put back when it goes.
struct Voice {
    home: PathBuf,
    _g: std::sync::MutexGuard<'static, ()>,
}

impl Voice {
    fn with(prefs: Value) -> Self {
        let g = crate::db::test_turn();
        let home = std::env::temp_dir().join(format!("cue-voice-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        std::env::set_var("CUE_HOME", &home);
        std::fs::write(home.join("voice.json"), prefs.to_string()).unwrap();
        *crate::locking::lock(&STATUS, "talk status") = Value::Null;
        Voice { home, _g: g }
    }

    /// A stand-in cue-voice: a script that prints `lines` and exits.
    fn helper_printing(&self, lines: &[&str]) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let script = self.home.join("cue-voice");
        let body: String = lines.iter().map(|l| format!("printf '%s\\n' {}\n", crate::terminal::focus::shq(l))).collect();
        std::fs::write(&script, format!("#!/bin/sh\n[ \"$1\" = listen ] || exit 9\n{body}")).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        *crate::locking::lock(&HELPER, "the voice helper's stand-in") = Some(script.clone());
        script
    }
}

impl Drop for Voice {
    fn drop(&mut self) {
        *crate::locking::lock(&HELPER, "the voice helper's stand-in") = None;
        *crate::locking::lock(&STATUS, "talk status") = Value::Null;
        std::env::remove_var("CUE_HOME");
        let _ = std::fs::remove_dir_all(&self.home);
    }
}

/// Settings → Voice's row titled `title`: what it says under it.
fn row(title: &str) -> String {
    let s = settings().unwrap();
    s["rows"].as_array().unwrap().iter().find(|r| r["title"] == title).map(|r| r["sub"].as_str().unwrap_or("").to_string()).unwrap_or_else(|| panic!("no row {title}: {s}"))
}

#[test]
fn the_same_words_said_twice_are_each_taken_once_newest_first() {
    let d = std::env::temp_dir().join(format!("cue-voice-twice-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    remember_in(&d, "yes go ahead", 1_000);
    remember_in(&d, "yes go ahead", 2_000);
    assert_eq!(hook_context_in(&d, "yes go ahead", 3_000), Some(ASK));
    assert!(d.join("2000.used").exists() && d.join("1000.txt").exists(), "the newest taken first");
    assert_eq!(hook_context_in(&d, "yes go ahead", 3_000), Some(ASK), "the older one next");
    assert_eq!(hook_context_in(&d, "yes go ahead", 3_000), None, "said twice, added twice");
    let _ = std::fs::remove_dir_all(&d);
}

/// Only Claude Code's hook on this Mac adds the ask itself; any other session gets it in the message.
#[test]
fn only_a_claude_session_here_has_its_hook_add_the_ask() {
    let w = crate::testing::World::new();
    w.session("c").prompt("hi");
    w.session("x").codex().prompt("hi");
    w.session("p").pi().prompt("hi");
    let hub = w.hub();
    assert_eq!([hooked(hub, "c"), hooked(hub, "x"), hooked(hub, "p"), hooked(hub, "gone")], [true, false, false, false]);
}

/// Off, or on before cue-voice has said how it is: Settings shows the switch alone.
#[test]
fn settings_show_only_the_switch_until_cue_voice_says_how_it_is() {
    let v = Voice::with(json!({"talk": true}));
    let rows = || settings().unwrap()["rows"].as_array().unwrap().len();
    assert_eq!(rows(), 1, "on, nothing said yet");
    assert!(!noted_status(&json!({"said": "hi", "sid": "s"})), "not a status line");
    assert_eq!(rows(), 1);
    assert!(noted_status(&json!({"status": {"model": "ready"}})));
    assert!(rows() > 1, "on, and it has said how it is");
    std::fs::write(v.home.join("voice.json"), json!({"talk": false}).to_string()).unwrap();
    assert_eq!(rows(), 1, "off");
}

/// What cue-voice says of NVIDIA's model and the keys, as Settings words it.
#[test]
fn settings_say_what_cue_voices_status_lines_say() {
    let _v = Voice::with(json!({"talk": true, "model": "parakeet"}));
    for (status, says) in [
        (json!({"model": "downloading", "progress": 0.42}), "42% of about 450 MB"),
        (json!({"model": "loading"}), "Loading NVIDIA's listening model"),
        (json!({"model": "ready"}), "Nothing you say leaves the Mac"),
        (json!({"model": "failed: no Neural Engine"}), "isn't working (no Neural Engine)"),
    ] {
        noted_status(&json!({ "status": status }));
        assert!(row("Listening").contains(says), "{status}: {}", row("Listening"));
    }
    noted_status(&json!({"status": {"model": "ready", "key": false}}));
    assert!(row("Hold right ⇧ to talk").contains("⌥Space can't be used"));
}

/// Settings → Voice's picks go to voice.json as cue-voice reads them; what isn't one is refused.
#[test]
fn voice_picks_are_saved_as_cue_voice_reads_them() {
    let v = Voice::with(json!("not an object"));
    set("read", "off").unwrap();
    set("auto", "front").unwrap();
    set("model", "parakeet").unwrap();
    assert_eq!(set("auto", "sometimes"), Err("no setting auto".into()));
    assert_eq!(set("volume", "11"), Err("no setting volume".into()));
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(v.home.join("voice.json")).unwrap()).unwrap();
    assert_eq!(saved, json!({"read": false, "auto": "front", "model": "parakeet"}), "a voice.json that wasn't an object started over");
}

/// Dictation through cue-voice: only once talking is on and cue-voice is there; then it runs `cue-voice
/// listen`, whose lines are dictation's, a status line among them noted for Settings, a line that isn't JSON
/// passed over.
#[test]
fn a_stand_in_cue_voice_is_run_for_dictation_and_its_lines_read() {
    let v = Voice::with(json!({"talk": false}));
    v.helper_printing(&[r#"{"status": {"model": "ready", "pick": "parakeet"}}"#, "not json", r#"{"text": "open a new", "final": false}"#, r#"{"text": "open a new tab", "final": true}"#]);
    assert!(dictation(false, false).is_none(), "talking off: Apple's own dictation instead");
    // Hands-free's mic (#1921): cue-voice with the end-of-turn model, talking on or not; only your voice (#1923) too.
    let args = |c: Command| c.get_args().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>();
    if let (Some(turns), Some(both), Some(me)) = (dictation(true, false), dictation(true, true), dictation(false, true)) {
        assert_eq!(args(turns), ["listen", "--turns"]);
        assert_eq!(args(both), ["listen", "--turns", "--only-me"]);
        assert_eq!(args(me), ["listen", "--only-me"], "smart turn off: still cue-voice, for your voice alone");
    } else {
        assert!(cfg!(not(target_arch = "aarch64")), "cue-voice is there: hands-free's mic is its, talking off too");
    }
    std::fs::write(v.home.join("voice.json"), json!({"talk": true}).to_string()).unwrap();
    let Some(mut cmd) = dictation(false, false) else {
        assert!(cfg!(not(target_arch = "aarch64")), "cue-voice is there and talking on");
        return;
    };
    let out = cmd.stdout(Stdio::piped()).output().unwrap();
    assert!(out.status.success(), "run as `cue-voice listen`");
    let lines: Vec<Value> = String::from_utf8_lossy(&out.stdout).lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    let dictated: Vec<&Value> = lines.iter().filter(|l| !noted_status(l)).collect();
    assert_eq!(dictated.last().map(|l| l["text"].clone()), Some(json!("open a new tab")));
    assert_eq!(dictated.len(), 2, "the line that isn't JSON passed over");
    assert!(row("Listening").contains("Nothing you say leaves the Mac"), "its status noted");
}

/// No cue-voice in this build: no dictation through it.
#[test]
fn without_cue_voice_there_is_no_dictation_through_it() {
    let v = Voice::with(json!({"talk": true}));
    let script = v.helper_printing(&[]);
    std::fs::remove_file(script).unwrap();
    assert!(dictation(false, false).is_none());
    assert!(dictation(true, true).is_none());
    assert_eq!(crate::voice::print::enroll(|_| {}).map_err(|e| e.contains("cue-voice")), Err(true), "no cue-voice: learning your voice says why");
}

/// Learning your voice (#1923): `cue-voice enroll` is run, each of its lines handed on, and it ends learned; its error
/// is the answer when it couldn't. The print it keeps is what says you're enrolled, and Forget takes it away.
#[test]
fn a_stand_in_cue_voice_learns_your_voice_and_forget_removes_the_print() {
    use std::os::unix::fs::PermissionsExt;
    let v = Voice::with(json!({}));
    let script = v.home.join("cue-voice");
    let enroll = |body: &str| {
        std::fs::write(&script, format!("#!/bin/sh\n[ \"$1\" = enroll ] || exit 9\n{body}")).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        *crate::locking::lock(&HELPER, "the voice helper's stand-in") = Some(script.clone());
        let mut lines = Vec::new();
        (crate::voice::print::enroll(|l| lines.push(l)), lines)
    };
    let print = crate::voice::print::print_file();
    let (r, lines) = enroll(&format!("echo '{{\"status\": \"loading\"}}'\necho '{{\"listening\": true, \"seconds\": 8}}'\necho '{{\"level\": 0.4}}'\necho '{{}}' > '{}'\necho '{{\"enrolled\": true}}'\n", print.display()));
    if cfg!(not(target_arch = "aarch64")) {
        return assert!(r.is_err(), "no cue-voice off Apple silicon");
    }
    assert_eq!(r, Ok(true));
    assert_eq!(lines, [json!({"status": "loading"}), json!({"listening": true, "seconds": 8}), json!({"level": 0.4}), json!({"enrolled": true})]);
    assert!(crate::voice::print::enrolled());
    assert_eq!(crate::voice::print::forget(), Ok(()));
    assert!(!crate::voice::print::enrolled(), "forgotten");
    assert_eq!(crate::voice::print::forget(), Ok(()), "nothing to forget is fine");
    let (r, _) = enroll("echo '{\"error\": \"I didn'\\''t hear enough. Try again somewhere quieter.\"}'\nexit 1\n");
    assert_eq!(r, Err("I didn't hear enough. Try again somewhere quieter.".to_string()));
    assert!(!crate::voice::print::enrolled());
}

/// A lead waiting on a background agent it started earlier is asked something by voice and answers: that reply
/// is the answer (the agent still at work was there before you spoke), not a wait for that agent to report.
#[test]
fn a_spoken_question_to_a_lead_waiting_on_an_older_agent_is_answered() {
    let w = crate::testing::World::new();
    let lead = w.session("lead");
    lead.prompt("fix the stalls");
    lead.transcript().background_agent("ag1", "Fix the stalls");
    lead.stop("Started an agent on the stalls.");
    assert_eq!(w.snapshot().state("lead"), "agent", "at its prompt, waiting on its agent");
    let snap = w.hub().state();
    let t = Turn { sid: "lead".into(), after: newest(&snap, "lead"), helpers: helpers_at_work(w.hub(), "lead") };
    assert_eq!(t.helpers, 1, "its agent at work as you speak");
    let said = message("how long will it take", true).unwrap();
    w.hub().said_by_voice("lead", &said);
    lead.prompt(&said);
    assert_eq!(outcome(&w.hub().state(), &t), None, "still at it");
    lead.stop("About an hour.");
    assert_eq!(outcome(&w.hub().state(), &t), Some(json!({ "answer": "About an hour." })), "its reply to what you said");
}

/// A spoken ask that the lead hands to a new background agent: its "started an agent" isn't the answer; the
/// report it gives once that agent is done is.
#[test]
fn a_spoken_ask_handed_to_a_new_agent_waits_for_its_report() {
    let w = crate::testing::World::new();
    let lead = w.session("lead");
    lead.prompt("hi").stop("Hello.");
    let snap = w.hub().state();
    let t = Turn { sid: "lead".into(), after: newest(&snap, "lead"), helpers: helpers_at_work(w.hub(), "lead") };
    let said = message("run the tests", true).unwrap();
    lead.prompt(&said);
    lead.transcript().background_agent("ag1", "Run the tests");
    lead.stop("Started an agent on the tests.");
    assert_eq!(outcome(&w.hub().state(), &t), None, "waiting on the agent it just started");
    let note = lead.transcript().task_done("ag1");
    lead.prompt(&note);
    lead.stop("All tests pass.");
    assert_eq!(outcome(&w.hub().state(), &t), Some(json!({ "answer": "All tests pass." })));
}

/// Sessions as the hub lists them: (sid, name, folder, moved at, stopped).
fn sessions(list: &[(&str, &str, &str, u64, bool)]) -> Value {
    json!({ "sessions": list.iter().map(|(sid, name, cwd, since, stopped)| json!({
        "session_id": sid, "name": name, "cwd": cwd, "project": "cue", "since_ms": since,
        "state": if *stopped { "stopped" } else { "working" },
    })).collect::<Vec<_>>() })
}

/// Hands-free: the session named at the start of what you said gets the rest, however the name's number is said.
#[test]
fn hands_free_picks_the_session_you_name() {
    let snap = sessions(&[
        ("a", "cue-497", "/w/cue-497", 10, false),
        ("b", "[Exec] fix the board", "/w/desk-3", 20, false),
        ("c", "cue-49", "/w/cue-49", 30, false),
        ("old", "cue-512", "/w/cue-512", 40, true),
    ]);
    let pick = |said: &str| spoken_pick(&snap, Some("b"), said);
    let to = |sid: &str, msg: &str| Some((sid.to_string(), msg.to_string()));
    assert_eq!(pick("cue-497, how's the refactor?"), to("a", "How's the refactor?"));
    assert_eq!(pick("ask four ninety-seven how far along it is"), to("a", "How far along it is"));
    assert_eq!(pick("ask four hundred and ninety seven how far along it is"), to("a", "How far along it is"));
    assert_eq!(pick("four nine seven, run the tests"), to("a", "Run the tests"));
    assert_eq!(pick("tell 497 to run the tests"), to("a", "Run the tests"));
    assert_eq!(pick("forty-nine: stop"), to("c", "Stop"), "497 isn't 49");
    assert_eq!(pick("fix the board, what's left?"), to("b", "What's left?"), "by its name, without [Exec]");
    assert_eq!(pick("desk three, what's left?"), to("b", "What's left?"), "by its folder");
    assert_eq!(pick("how's it going?"), to("b", "how's it going?"), "no name: the chat open in Cue, all of it");
    assert_eq!(spoken_pick(&snap, None, "how's it going?"), to("c", "how's it going?"), "nothing open: the one that moved last");
    assert_eq!(pick("five twelve, go on"), to("b", "five twelve, go on"), "a stopped session isn't picked");
    assert_eq!(pick("cue 497"), to("a", ""), "a name and nothing to tell it");
    assert_eq!(spoken_pick(&sessions(&[]), None, "hello"), None, "no session runs");
}

/// "Hey Cue" is gone from Settings → Voice (#1890), on or off; holding right ⇧ stays.
#[test]
fn hey_cue_is_no_longer_in_settings() {
    let _v = Voice::with(json!({"talk": true, "wake": true}));
    noted_status(&json!({"status": {"model": "ready"}}));
    let titles: Vec<String> = settings().unwrap()["rows"].as_array().unwrap().iter().map(|r| r["title"].as_str().unwrap_or("").to_string()).collect();
    assert!(!titles.iter().any(|t| t.contains("Hey Cue") || t == "After an answer"), "{titles:?}");
    assert!(titles.iter().any(|t| t == "Hold right ⇧ to talk"), "{titles:?}");
}

/// Talking to a session Cue hosts, on each agent (#1714): what you said goes to it, the ask for a short answer added by
/// its hook (Claude Code) or in the words (Pi and Codex: theirs take no added context), and its reply once the turn is
/// over is what is read aloud.
fn talks_to(agent: &str) {
    use crate::hosted::HostedEvent;
    let w = crate::testing::World::new();
    let opts = crate::ipc::StartOpts { hosted: true, ..Default::default() };
    let r = crate::ipc::start_session_with(w.hub(), agent, &w.home().to_string_lossy(), "", "trial", &opts).unwrap();
    let sid = r["session_id"].as_str().unwrap().to_string();
    let msg = message("open a new tab", hooked(w.hub(), &sid)).unwrap();
    assert_eq!(msg.contains(ASK), agent != "claude", "{agent}: {msg}");
    let t = Turn { sid: sid.clone(), after: crate::model::now_ms(), helpers: 0 };
    std::thread::sleep(std::time::Duration::from_millis(2));
    w.hub().send_to_session(&sid, &msg, &[], false).unwrap();
    w.hub().said_by_voice(&sid, &msg);
    assert_eq!(w.hosted.sent().last(), Some(&(sid.clone(), msg.clone())), "{agent}");
    w.hosted_says(&sid, HostedEvent::Taken { text: msg.clone() });
    w.settle();
    assert!(outcome(&w.snapshot().0, &t).is_none(), "{agent}: still at it");
    w.hosted_says(&sid, HostedEvent::TurnEnded { text: "Opened it.".into(), failed: false, cost_usd: 0.0, unprompted: false });
    w.settle();
    assert_eq!(outcome(&w.snapshot().0, &t), Some(json!({ "answer": "Opened it." })), "{agent}: {}", w.snapshot().session(&sid));
}

#[test]
fn talks_to_a_hosted_claude() {
    talks_to("claude");
}
#[test]
fn talks_to_a_hosted_pi() {
    talks_to("pi");
}
#[test]
fn talks_to_a_hosted_codex() {
    talks_to("codex");
}
