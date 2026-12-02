//! Tests: turns older than a feed keeps, read back from the whole log (#1269: after a restart, a chat's earlier replies
//! kept their steps only while the feed still had their turns).

use super::*;
use serde_json::Value;

/// One turn of a log: your prompt at minute `n`, a command it ran (step `id`) with its output, and its reply.
fn turn(n: u32, id: &str) -> String {
    let at = |s: u32| format!("2026-12-02T10:{:02}:{:02}.000Z", n, s);
    [
        format!(r#"{{"type":"user","timestamp":"{}","message":{{"content":"check {n}"}}}}"#, at(0)),
        format!(r#"{{"type":"assistant","timestamp":"{}","message":{{"id":"m{n}","content":[{{"type":"tool_use","id":"{id}","name":"Bash","input":{{"command":"git status {n}"}}}}]}}}}"#, at(1)),
        format!(r#"{{"type":"user","timestamp":"{}","message":{{"content":[{{"type":"tool_result","tool_use_id":"{id}","content":"clean {n}"}}]}}}}"#, at(2)),
        format!(r#"{{"type":"assistant","timestamp":"{}","message":{{"id":"r{n}","content":[{{"type":"text","text":"All clean {n}."}}]}}}}"#, at(3)),
    ].join("\n")
}

#[test]
fn a_restarted_sessions_earlier_turns_and_their_steps_are_read_back_from_its_whole_log() {
    let path = std::env::temp_dir().join(format!("cue-steps-earlier-{}.jsonl", std::process::id()));
    let p = path.to_str().unwrap();
    // Two turns, then more than a feed reads from the end of a log (a long stretch of lines it doesn't show), then 40
    // turns before the restart, Claude Code's lines as it resumes, and a turn after it.
    let pad = format!(r#"{{"type":"progress","data":"{}"}}"#, "x".repeat(START_BYTES as usize + 1024));
    let mut log: Vec<String> = vec![turn(0, "old-a"), turn(1, "old-b"), pad];
    log.extend((2..42).map(|n| turn(n, &format!("t{n}"))));
    log.push(r#"{"type":"cost-state","sessionId":"s","totalCostUSD":1.0}"#.into());
    log.push(r#"{"type":"derived-from","v":1,"sessionId":"s","sessions":[{"type":"claude_code_session","id":"s","via":"compact"}]}"#.into());
    log.push(turn(42, "after"));
    std::fs::write(&path, log.join("\n") + "\n").unwrap();

    // The feed keeps its last turns only, and says older ones are in the log.
    let v = steps(p, 0);
    let live = v["turns"].as_array().unwrap();
    assert_eq!(v["partial"], true);
    assert_eq!(live.len(), 30);
    let first_live = live[0]["at_ms"].as_u64().unwrap();
    let step_ids = |turns: &[Value]| turns.iter().flat_map(|t| t["items"].as_array().unwrap().iter().filter(|x| x["t"] == "step").map(|x| x["id"].as_str().unwrap().to_string())).collect::<Vec<_>>();
    assert_eq!(step_ids(live).first().map(String::as_str), Some("t13"));
    assert_eq!(step_ids(live).last().map(String::as_str), Some("after"));

    // The chat shows replies from 10:00 on: every turn before the feed's, each with its step, the ones past the
    // stretch the feed never read too, oldest first.
    let from = crate::logs::transcript::iso_ms("2026-12-02T10:00:00.000Z").unwrap();
    let before = steps_before(p, from, first_live);
    let older = before.as_array().unwrap();
    let want: Vec<String> = ["old-a", "old-b"].into_iter().map(String::from).chain((2..13).map(|n| format!("t{n}"))).collect();
    assert_eq!(step_ids(older), want);
    assert!(older.iter().all(|t| t["at_ms"].as_u64().unwrap() < first_live));
    // From later on: only the turns still going then.
    let from5 = crate::logs::transcript::iso_ms("2026-12-02T10:05:00.000Z").unwrap();
    assert_eq!(step_ids(steps_before(p, from5, first_live).as_array().unwrap()).first().map(String::as_str), Some("t5"));

    // An older step opened: its command and output, read from the whole log when it's past the end the feed reads.
    let d = detail(p, &["old-a".to_string(), "t12".to_string(), "after".to_string()]);
    assert_eq!(d["old-a"]["full"], "git status 0");
    assert_eq!(d["old-a"]["output"], json!(["clean 0"]));
    assert_eq!(d["t12"]["output"], json!(["clean 12"]));
    assert_eq!(d["after"]["output"], json!(["clean 42"]));

    super::super::queries::forget(p);
    let _ = std::fs::remove_file(&path);
}
