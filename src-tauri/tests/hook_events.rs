//! The real `cue hook <event>` (stability plan §4, hooks CLI): what each event sends Cue, that it never gets in
//! the agent's way with no Cue running, and what it does with input it can't read.

mod common;

use common::{printed, FakeCue};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

/// Every event an agent's settings run the hook for, with input it would get.
fn every_event() -> Vec<(&'static str, Value)> {
    let base = json!({"session_id": "s1", "cwd": "/work/app", "transcript_path": "/nowhere/s1.jsonl"});
    let with = |more: Value| {
        let mut v = base.clone();
        v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        v
    };
    vec![
        ("permission", with(json!({"tool_name": "Bash", "tool_input": {"command": "ls"}}))),
        ("stop", with(json!({"last_assistant_message": "Done."}))),
        ("prompt", with(json!({"prompt": "fix it"}))),
        ("end", base.clone()),
        ("compact", with(json!({"trigger": "auto"}))),
        ("notice", with(json!({"notification_type": "permission_prompt", "message": "Claude needs your permission"}))),
        ("failure", with(json!({"error_type": "rate_limit", "error_details": "limit reached"}))),
        ("usage", with(json!({"cost": {"total_cost_usd": 1.5}}))),
    ]
}

/// The one message Cue got for `event` with `input`; a panic naming what came instead.
#[track_caller]
fn sent(event: &str, input: Value) -> Value {
    let cue = FakeCue::running();
    let out = cue.run(&[event], &input);
    assert!(out.status.success(), "{event}: {out:?}");
    let got = cue.received();
    assert_eq!(got.len(), 1, "{event}: {got:?}");
    got.into_iter().next().unwrap()
}

#[test]
fn with_no_cue_running_every_event_exits_at_once_saying_nothing() {
    let cue = FakeCue::absent();
    for (event, input) in every_event() {
        let start = Instant::now();
        let out = cue.run(&[event], &input);
        assert!(out.status.success(), "{event}: {out:?}");
        assert_eq!(printed(&out), Value::Null, "{event} printed something");
        assert!(out.stderr.is_empty(), "{event}: {}", String::from_utf8_lossy(&out.stderr));
        assert!(start.elapsed() < Duration::from_secs(3), "{event} waited for a Cue that isn't there: {:?}", start.elapsed());
    }
}

#[test]
fn with_cue_running_a_prompt_is_told_how_to_write() {
    let cue = FakeCue::running();
    let out = cue.run(&["prompt"], &json!({"session_id": "s1", "cwd": "/work/app", "prompt": "fix it"}));
    let context = printed(&out)["hookSpecificOutput"]["additionalContext"].as_str().unwrap_or_default().to_string();
    assert!(context.contains("<!-- full reply -->"), "Short + full, the default: {out:?}");
}

#[test]
fn input_the_hook_cant_read_is_left_alone_for_every_event() {
    let cue = FakeCue::running();
    for (event, _) in every_event() {
        for bad in [&b""[..], b"not json", b"{\"session_id\": \"s1\"", b"\xff\xfe\x00binary"] {
            let out = cue.hook(&[event], bad, &[]).wait_with_output().unwrap();
            assert!(out.status.success(), "{event} on {bad:?}");
            assert_eq!(printed(&out), Value::Null, "{event} on {bad:?}");
        }
    }
    assert_eq!(cue.received(), Vec::<Value>::new(), "nothing reaches Cue from input it couldn't read");
}

#[test]
fn a_stop_tells_cue_the_turn_ended_with_its_reply_and_turn() {
    let dir = std::env::temp_dir().join(format!("cue-hook-turn-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let log = dir.join("s1.jsonl");
    let lines = [json!({"type": "summary"}), json!({"type": "user", "message": {"content": "fix it"}}), json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "Fixed."}]}})];
    std::fs::write(&log, lines.iter().map(|l| l.to_string() + "\n").collect::<String>()).unwrap();
    let m = sent("stop", json!({"session_id": "s1", "cwd": "/work/app", "transcript_path": log, "last_assistant_message": "Fixed."}));
    assert_eq!((m["type"].clone(), m["event"].clone(), m["message"].clone()), (json!("event"), json!("stopped"), json!("Fixed.")));
    assert_eq!((m["session_id"].clone(), m["cwd"].clone(), m["harness"].clone()), (json!("s1"), json!("/work/app"), json!("claude")));
    assert_eq!(m["turn"], json!([{"text": "Fixed.", "hooked": false}]));
    assert!(m.get("driven_by").is_none(), "yours, unless something drives it: {m}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_stop_in_a_session_another_agent_drives_says_who() {
    let cue = FakeCue::running();
    let out = cue.hook(&["stop"], json!({"session_id": "s1", "last_assistant_message": "ok"}).to_string().as_bytes(), &[("CUE_DRIVEN_BY", " its lead ")]).wait_with_output().unwrap();
    assert!(out.status.success());
    assert_eq!(cue.received()[0]["driven_by"], "its lead");
}

#[test]
fn a_prompt_tells_cue_youre_back_with_its_prompt_id() {
    let m = sent("prompt", json!({"session_id": "s1", "prompt": "fix it", "prompt_id": "p-9"}));
    assert_eq!((m["event"].clone(), m["message"].clone(), m["prompt_id"].clone()), (json!("active"), json!("fix it"), json!("p-9")));
}

#[test]
fn an_end_a_compaction_and_a_failure_each_say_what_happened() {
    assert_eq!(sent("end", json!({"session_id": "s1"}))["event"], "ended");
    let c = sent("compact", json!({"session_id": "s1", "trigger": "manual"}));
    assert_eq!((c["event"].clone(), c["message"].clone()), (json!("compacting"), json!("manual")));
    let f = sent("failure", json!({"session_id": "s1", "error_type": "rate_limit", "error_details": "limit reached"}));
    assert_eq!((f["event"].clone(), f["message"].clone(), f["error_type"].clone()), (json!("failed"), json!("limit reached"), json!("rate_limit")));
    let bare = sent("failure", json!({"session_id": "s1", "error_details": "  ", "last_assistant_message": "API Error: 529"}));
    assert_eq!((bare["message"].clone(), bare["error_type"].clone()), (json!("API Error: 529"), json!("error")), "no details: its last words, and a plain error");
}

#[test]
fn a_notice_reaches_cue_only_for_a_permission_prompt_showing_in_the_terminal() {
    let m = sent("notice", json!({"session_id": "s1", "notification_type": "permission_prompt", "message": "Claude needs your permission to use Bash"}));
    assert_eq!((m["event"].clone(), m["message"].clone()), (json!("terminal_ask"), json!("Claude needs your permission to use Bash")));
    let cue = FakeCue::running();
    assert!(cue.run(&["notice"], &json!({"session_id": "s1", "notification_type": "idle_prompt", "message": "waiting"})).status.success());
    assert!(cue.run(&["no-such-event"], &json!({"session_id": "s1"})).status.success());
    assert_eq!(cue.received(), Vec::<Value>::new(), "nothing for an idle notice or an event Cue doesn't know");
}

#[test]
fn usage_passes_the_plan_limits_cost_and_window_on_and_nothing_when_theres_none() {
    let m = sent("usage", json!({"session_id": "s1", "rate_limits": {"five_hour": {"used_percentage": 40}}, "cost": {"total_cost_usd": 1.5}, "context_window": {"context_window_size": 1000000}}));
    assert_eq!(m, json!({"type": "usage", "session_id": "s1", "rate_limits": {"five_hour": {"used_percentage": 40}}, "cost": 1.5, "window": 1000000}));
    let cue = FakeCue::running();
    assert!(cue.run(&["usage"], &json!({"session_id": "s1"})).status.success());
    assert!(cue.run(&["usage"], &json!({"cost": {"total_cost_usd": 1.5}})).status.success());
    assert_eq!(cue.received(), Vec::<Value>::new(), "nothing to say, or no session to say it of");
}

#[test]
fn a_codex_session_is_told_apart_from_claudes() {
    let cue = FakeCue::running();
    assert!(cue.run(&["stop", "codex"], &json!({"session_id": "c1", "last_assistant_message": "done"})).status.success());
    assert_eq!(cue.received()[0]["harness"], "codex");
}

/// #1472, wait 2 of docs/reviews/lead-delivered-waiting.md (its note: docs/reviews/lead-delivered-waiting-repro.md):
/// Cue's prompt hook ran 7.2 s in the Desk lead, once, and nothing recorded where the time went. Made to run long
/// here the one way a hosted session's prompt hook can from inside (it never talks to Cue: all it does is start, read
/// the settings and look in voice-said): a voice-said file that doesn't open for 1.5 s. It holds the turn up that
/// long, and since #1469 its run is written in hooks.log, in Cue's own folder (hook/slow.rs).
#[test]
fn a_prompt_hook_that_runs_long_in_a_hosted_session_says_how_long_it_took_and_where() {
    let cue = FakeCue::running();
    let said = cue.home.join("voice-said");
    std::fs::create_dir_all(&said).unwrap();
    let slow = said.join("1.txt");
    let c = std::ffi::CString::new(slow.to_string_lossy().as_bytes()).unwrap();
    // SAFETY: a valid C string, and mkfifo only makes the file.
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0, "no pipe made at {slow:?}");
    let start = Instant::now();
    let hook = cue.hook(&["prompt", "claude"], json!({"session_id": "s1", "prompt": "is #1441 moving?"}).to_string().as_bytes(), &[("CUE_HOSTED", "1")]);
    std::thread::sleep(Duration::from_millis(1500));
    // The read it waits on ends (opening the pipe's other end lets it through).
    drop(std::fs::OpenOptions::new().write(true).open(&slow).unwrap());
    let out = hook.wait_with_output().unwrap();
    let took = start.elapsed();
    assert!(out.status.success(), "{out:?}");
    assert_eq!(cue.received(), Vec::<Value>::new(), "a hosted session's prompt hook tells Cue nothing: it never waits on the app");
    assert!(took >= Duration::from_millis(1500), "the hook ran long, and the turn waited on it: {took:?}");
    // A record of it, in a log in Cue's own folder: that it was the prompt hook, and its milliseconds.
    let logs: String = std::fs::read_dir(&cue.home).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "log")).filter_map(|e| std::fs::read_to_string(e.path()).ok()).collect();
    assert!(logs.contains("prompt") && logs.contains("ms"), "it ran {took:?} and no log in Cue's folder says so: {logs:?}");
}

/// A shell command that only writes in the session's own scratch folder runs without a prompt (#720), Cue running
/// or not; a delete or a build there still goes the usual way (the hook says nothing, so the agent's own prompt stands).
#[test]
fn a_command_only_writing_in_its_scratch_folder_runs_without_a_prompt_and_a_delete_still_asks() {
    // SAFETY: getuid has no preconditions and can't fail.
    let pad = format!("/private/tmp/claude-{}/-work-app/s1/scratchpad", unsafe { libc::getuid() });
    let call = |command: String| json!({"session_id": "s1", "cwd": "/work/app", "tool_name": "Bash", "tool_input": {"command": command}});
    let cue = FakeCue::absent();
    let made = cue.run(&["guard"], &call(format!("mkdir -p {pad}/src && tar xf {pad}/app.tar -C {pad}/src")));
    assert_eq!(printed(&made)["hookSpecificOutput"]["permissionDecision"], "allow", "{made:?}");
    // Sent to the background, it runs on while later calls are checked: left to its own prompt.
    let mut later = call(format!("mkdir -p {pad}/src"));
    later["tool_input"]["run_in_background"] = json!(true);
    let behind = cue.run(&["guard"], &later);
    assert_eq!(printed(&behind), Value::Null, "a background command is left to its own prompt: {behind:?}");
    // A build there runs whatever recipe is in the folder, which the agent writes itself (#1040).
    let built = cue.run(&["guard"], &call(format!("cd {pad}/src && cargo build -q")));
    assert_eq!(printed(&built), Value::Null, "a build is left to its own prompt: {built:?}");
    let deleted = cue.run(&["guard"], &call(format!("rm -rf {pad}/src")));
    assert_eq!(printed(&deleted), Value::Null, "a delete is left to its own prompt: {deleted:?}");
}
