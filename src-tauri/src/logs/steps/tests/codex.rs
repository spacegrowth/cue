//! Tests: Codex's logs and its app's scripts.

use super::*;

#[test]
fn a_codex_log_reads_as_steps_too() {
    let log = [
        r#"{"timestamp":"2026-10-05T06:36:45.800Z","type":"session_meta","payload":{"session_id":"X1","cwd":"/a"}}"#,
        r#"{"timestamp":"2026-10-05T06:36:45.816Z","type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"AGENTS.md instructions"}]}}"#,
        r#"{"timestamp":"2026-10-05T06:36:45.831Z","type":"event_msg","payload":{"type":"user_message","message":"fix the menu"}}"#,
        r#"{"timestamp":"2026-10-05T06:36:46.000Z","type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Looking at the menu code."}]}}"#,
        r#"{"timestamp":"2026-10-05T06:36:47.000Z","type":"event_msg","payload":{"type":"agent_message","message":"Looking at the menu code."}}"#,
        r#"{"timestamp":"2026-10-05T06:36:48.000Z","type":"response_item","payload":{"type":"function_call","name":"exec_command","arguments":"{\"cmd\":\"cd /a && rg --files\"}","call_id":"k1"}}"#,
        r#"{"timestamp":"2026-10-05T06:36:48.500Z","type":"response_item","payload":{"type":"function_call_output","call_id":"k1","output":"Chunk ID: 1\nWall time: 0.03 seconds\nProcess exited with code 0\nOutput:\napp.py\nREADME.md\n"}}"#,
        r#"{"timestamp":"2026-10-05T06:36:49.000Z","type":"response_item","payload":{"type":"function_call","name":"write_stdin","arguments":"{\"session_id\":1,\"chars\":\"\"}","call_id":"k2"}}"#,
        r#"{"timestamp":"2026-10-05T06:36:50.000Z","type":"response_item","payload":{"type":"custom_tool_call","name":"apply_patch","input":"*** Begin Patch\n*** Update File: /a/app.py\n@@\n-    old()\n+    new()\n+    more()\n*** End Patch","call_id":"k3"}}"#,
        r#"{"timestamp":"2026-10-05T06:36:50.500Z","type":"response_item","payload":{"type":"custom_tool_call_output","call_id":"k3","output":"Exit code: 0\nWall time: 0.2 seconds\nOutput:\nSuccess. Updated the following files:\nM /a/app.py\n"}}"#,
        r#"{"timestamp":"2026-10-05T06:36:51.000Z","type":"response_item","payload":{"type":"function_call","name":"exec_command","arguments":"{\"cmd\":\"pytest -q\"}","call_id":"k4"}}"#,
        r#"{"timestamp":"2026-10-05T06:36:55.000Z","type":"response_item","payload":{"type":"function_call_output","call_id":"k4","output":"Chunk ID: 2\nProcess exited with code 1\nOutput:\n1 failed\n"}}"#,
    ]
    .join("\n");
    let dir = std::env::temp_dir().join(format!("cue-steps-codex-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("rollout.jsonl");
    std::fs::write(&path, log + "\n").unwrap();
    let p = path.to_str().unwrap();
    let mut f = Feed::open(p, 1);
    assert_eq!(f.kind, Kind::Codex);
    f.catch_up();
    assert_eq!(f.turns.len(), 1, "Codex's instructions aren't a turn of yours");
    assert_eq!(f.turns[0].prompt, "fix the menu");
    let items = &f.turns[0].items;
    let line = |i: usize| match &items[i] {
        Item::Step { verb, subject, result, bad, .. } => (verb.as_str(), subject.as_str(), result.as_str(), *bad),
        Item::Say { text, .. } => ("say", text.as_str(), "", false),
    };
    assert_eq!(items.len(), 4, "its words once (not again from agent_message), no write_stdin");
    assert_eq!(line(0), ("say", "Looking at the menu code.", "", false));
    assert_eq!(line(1), ("Ran", "rg --files", "README.md", false));
    assert_eq!(line(2), ("Edited", "app.py", "+2 −1", false));
    assert_eq!(line(3), ("Ran", "pytest -q", "exit 1", true));
    let d = detail(p, &["k3".into(), "k4".into()]);
    assert_eq!(d["k3"]["diff"][1], json!(["+", "    new()"]));
    assert_eq!(d["k4"]["output"][1], "1 failed");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_script_that_only_runs_a_command_reads_as_that_command() {
    assert_eq!(super::script_command(r#"const r = await tools.exec_command({"cmd":"git status --short","yield_time_ms":1000}); text(r);"#).as_deref(), Some("git status --short"));
    assert_eq!(super::script_command("const m = ALL_TOOLS.filter(x => x); text(m);"), None);
}

#[test]
fn current_codex_user_message_starts_a_turn_with_working_steps() {
    let entries = [
        r#"{"timestamp":"2026-11-17T10:00:00Z","type":"session_meta","payload":{"id":"x"}}"#,
        r#"{"timestamp":"2026-11-17T10:00:01Z","type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"system instructions"}]}}"#,
        r#"{"timestamp":"2026-11-17T10:00:02Z","type":"event_msg","payload":{"type":"item_completed","item":{"type":"UserMessage","content":[{"type":"text","text":"fix the menu"}]}}}"#,
        r#"{"timestamp":"2026-11-17T10:00:03Z","type":"response_item","payload":{"type":"function_call","name":"exec_command","arguments":"{\"cmd\":\"rg menu\"}","call_id":"c1"}}"#,
        r#"{"timestamp":"2026-11-17T10:00:04Z","type":"event_msg","payload":{"type":"item_completed","item":{"type":"CommandExecution"}}}"#,
        r#"{"timestamp":"2026-11-17T10:00:05Z","type":"response_item","payload":{"type":"function_call_output","call_id":"c1","output":"Exit code: 0\nOutput:\nfound"}}"#,
        r#"{"timestamp":"2026-11-17T10:00:06Z","type":"event_msg","payload":{"type":"item_completed","item":{"type":"UserMessage","content":[{"type":"text","text":"next change"}]}}}"#,
    ];
    let dir = std::env::temp_dir().join(format!("cue-steps-codex-current-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("rollout.jsonl");
    std::fs::write(&path, entries.join("\n") + "\n").unwrap();
    let mut feed = Feed::open(path.to_str().unwrap(), 1);
    feed.catch_up();
    assert_eq!(feed.turns.len(), 2);
    assert_eq!(feed.turns[0].prompt, "fix the menu");
    assert!(matches!(&feed.turns[0].items[0], Item::Step { verb, done: true, .. } if verb == "Ran"));
    assert_eq!(feed.turns[1].prompt, "next change");
    std::fs::remove_dir_all(dir).ok();
}

/// A Codex rollout as 0.178 writes it, trimmed: the instructions it puts in as "user" messages, your messages as
/// completed UserMessage items (an older Codex's `user_message` event too), its replies as assistant messages (and
/// again as AgentMessage items, not counted twice), a command between.
#[test]
fn a_codex_rollouts_last_messages_are_its_recent_context() {
    let entries = [
        r#"{"type":"session_meta","payload":{"id":"T1","cwd":"/a"}}"#,
        r#"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"<environment_context>\n</environment_context>"}]}}"#,
        r#"{"type":"event_msg","payload":{"type":"user_message","message":"an older prompt"}}"#,
        r#"{"type":"event_msg","payload":{"type":"item_completed","item":{"type":"UserMessage","content":[{"type":"text","text":"speed up the invoices page"}]}}}"#,
        r#"{"type":"response_item","payload":{"type":"function_call","name":"exec_command","arguments":"{\"cmd\":\"rg invoices\"}","call_id":"k1"}}"#,
        r#"{"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Cached the totals."}]}}"#,
        r#"{"type":"event_msg","payload":{"type":"item_completed","item":{"type":"AgentMessage","content":[{"type":"Text","text":"Cached the totals."}]}}}"#,
    ];
    let dir = std::env::temp_dir().join(format!("cue-steps-codex-recent-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("rollout-2026-12-16T22-15-50-T1.jsonl");
    std::fs::write(&path, entries.join("\n") + "\n").unwrap();
    let got: Vec<(String, String)> = codex_recent_context(path.to_str().unwrap(), 2).into_iter().map(|c| (c.role, c.text)).collect();
    assert_eq!(got, [("user".to_string(), "speed up the invoices page".to_string()), ("assistant".to_string(), "Cached the totals.".to_string())]);
    assert_eq!(codex_recent_context(path.to_str().unwrap(), 6).len(), 3, "the older prompt too; no instructions, no reply twice");
    assert!(codex_recent_context(dir.join("missing.jsonl").to_str().unwrap(), 6).is_empty());
    std::fs::remove_dir_all(dir).ok();
}

/// A Codex rollout of one turn whose call read `cached` tokens from its cache, in its own folder (`tag`).
fn codex_cached_log(tag: &str, cached: u64) -> String {
    let tokens = format!(r#"{{"timestamp":"2026-11-17T10:00:03.000Z","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"total_tokens":250100}},"last_token_usage":{{"input_tokens":250000,"cached_input_tokens":{cached},"output_tokens":100,"total_tokens":250100}},"model_context_window":400000}}}}}}"#);
    let entries = [
        r#"{"timestamp":"2026-11-17T10:00:00Z","type":"session_meta","payload":{"id":"x"}}"#.to_string(),
        r#"{"timestamp":"2026-11-17T10:00:01Z","type":"event_msg","payload":{"type":"user_message","message":"fix the menu"}}"#.to_string(),
        r#"{"timestamp":"2026-11-17T10:00:02Z","type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Fixed."}]}}"#.to_string(),
        tokens,
    ];
    let dir = std::env::temp_dir().join(format!("cue-steps-codex-cache-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("rollout.jsonl");
    std::fs::write(&path, entries.join("\n") + "\n").unwrap();
    path.to_string_lossy().into_owned()
}

#[test]
fn a_codex_call_that_read_its_cache_is_taken_as_cached_five_minutes() {
    let st = crate::logs::steps::insight_state(&codex_cached_log("read", 240_000)).expect("a Codex's numbers are read");
    assert_eq!(st.tokens, 250_000);
    assert!(st.last_ms > 0);
    assert_eq!(st.until_ms, st.last_ms + 300_000, "its log says no expiry: taken as 5 minutes, as a Pi on ChatGPT");
    let none = crate::logs::steps::insight_state(&codex_cached_log("none", 0)).unwrap();
    assert_eq!(none.until_ms, 0, "a call that read no cache says nothing of one");
}

#[test]
fn a_cold_codex_call_after_a_compaction_leaves_no_cache() {
    // A call that read the cache, then Codex compacted (its running total starts again) and its next call read none.
    let path = codex_cached_log("cold", 240_000);
    let cold = r#"{"timestamp":"2026-11-17T10:05:00.000Z","type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":30100},"last_token_usage":{"input_tokens":30000,"cached_input_tokens":0,"output_tokens":100,"total_tokens":30100},"model_context_window":400000}}}"#;
    let text = std::fs::read_to_string(&path).unwrap() + cold + "\n";
    std::fs::write(&path, text).unwrap();
    let st = crate::logs::steps::insight_state(&path).unwrap();
    assert_eq!(st.tokens, 30_000, "the call after the compaction is read");
    assert_eq!(st.until_ms, 0, "it read no cache: none is left, not 5 minutes from before");
}

#[test]
fn a_codex_logs_model_is_named_as_it_says_it_with_a_1m_window_too() {
    let path = codex_cached_log("model", 0);
    let ctx = r#"{"timestamp":"2026-11-17T10:00:01.500Z","type":"turn_context","payload":{"model":"gpt-5.5"}}"#;
    let wide = r#"{"timestamp":"2026-11-17T10:00:04.000Z","type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":250200},"last_token_usage":{"input_tokens":250000,"cached_input_tokens":0,"output_tokens":200,"total_tokens":250200},"model_context_window":1000000}}}"#;
    let text = std::fs::read_to_string(&path).unwrap() + ctx + "\n" + wide + "\n";
    std::fs::write(&path, text).unwrap();
    assert_eq!(crate::logs::steps::model_as_logged(&path).as_deref(), Some("gpt-5.5"), "Codex takes its model's name alone");
    assert_eq!(crate::logs::steps::model_of(&path).as_deref(), Some("gpt-5.5[1m]"), "Claude Code's way, which Codex would refuse");
}

#[test]
fn a_codex_caches_five_minutes_from_its_turns_end_not_from_a_call_inside_it() {
    // One call that read the cache at 10:00:03, then the turn ran on (a long command) and ended at 10:20:00.
    let path = codex_cached_log("end", 240_000);
    let end = r#"{"timestamp":"2026-11-17T10:20:00.000Z","type":"event_msg","payload":{"type":"task_complete","last_agent_message":"Fixed."}}"#;
    let text = std::fs::read_to_string(&path).unwrap() + end + "\n";
    std::fs::write(&path, text).unwrap();
    let st = crate::logs::steps::insight_state(&path).unwrap();
    let ended = crate::logs::transcript::iso_ms("2026-11-17T10:20:00.000Z").unwrap();
    assert_eq!(st.last_ms, ended, "the clock starts when the turn ends");
    assert_eq!(st.until_ms, ended + 300_000, "a long turn doesn't make the cache look cold the moment it ends");
}
