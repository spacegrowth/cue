//! Tests: what a Pi session changed, read from its log as the Desk reads a Claude Code session's (#1678).

use crate::logs::steps::{edited_between_how, worked_between, writes_between, How, Wrote};

/// A Pi log in folder /repo: an edit (two replacements), a write, a commit, a failed edit, then an edit past `until`.
fn pi_log() -> String {
    let log = [
        r#"{"type":"session","version":3,"id":"p1","timestamp":"2026-12-14T10:00:00.000Z","cwd":"/repo"}"#,
        r#"{"type":"message","id":"a","timestamp":"2026-12-14T10:00:01.000Z","message":{"role":"user","content":[{"type":"text","text":"fix it"}]}}"#,
        r#"{"type":"message","id":"b","timestamp":"2026-12-14T10:00:02.000Z","message":{"role":"assistant","content":[{"type":"toolCall","id":"c1","name":"edit","arguments":{"path":"src/a.rs","edits":[{"oldText":"one","newText":"uno"},{"oldText":"two","newText":"dos"}]}},{"type":"toolCall","id":"c2","name":"write","arguments":{"path":"/repo/b.txt","content":"new file\n"}},{"type":"toolCall","id":"c3","name":"bash","arguments":{"command":"git commit -am fix"}},{"type":"toolCall","id":"c4","name":"edit","arguments":{"path":"c.rs","edits":"[{\"oldText\":\"x\",\"newText\":\"y\"}]"}}]}}"#,
        r#"{"type":"message","id":"c","timestamp":"2026-12-14T10:00:03.000Z","message":{"role":"toolResult","toolCallId":"c3","toolName":"bash","content":[{"type":"text","text":"[main 1a2b3c4] fix\n 1 file changed"}],"isError":false}}"#,
        r#"{"type":"message","id":"d","timestamp":"2026-12-14T10:00:03.500Z","message":{"role":"toolResult","toolCallId":"c4","toolName":"edit","content":[{"type":"text","text":"not found"}],"isError":true}}"#,
        r#"{"type":"message","id":"e","timestamp":"2026-12-14T10:00:09.000Z","message":{"role":"assistant","content":[{"type":"toolCall","id":"c5","name":"edit","arguments":{"path":"late.rs","edits":[{"oldText":"a","newText":"b"}]}}]}}"#,
    ];
    let dir = std::env::temp_dir().join(format!("cue-steps-pi-edits-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("2026-12-14T10-00-00-000Z_p1.jsonl");
    std::fs::write(&path, log.join("\n") + "\n").unwrap();
    path.to_string_lossy().into_owned()
}

const FROM: u64 = 1_797_242_400_000; // 2026-12-14T10:00:00Z
const UNTIL: u64 = FROM + 5_000;

#[test]
fn a_pis_edits_and_writes_are_named_in_its_folder() {
    let p = pi_log();
    let files = edited_between_how(&p, FROM, UNTIL);
    assert_eq!(files, [("/repo/src/a.rs".to_string(), How::Named), ("/repo/b.txt".to_string(), How::Named), ("/repo/c.rs".to_string(), How::Named)], "relative paths in the folder Pi ran in; none past until");
}

#[test]
fn what_a_pi_wrote_is_each_replacement_and_never_a_failed_call() {
    let p = pi_log();
    let w = |file: &str, old: &str, new: &str, whole: bool| Wrote { file: file.into(), old: old.into(), new: new.into(), whole };
    // A relative path in the folder Pi ran in, as the Desk compares them (#1713).
    assert_eq!(writes_between(&p, FROM, UNTIL), [w("/repo/src/a.rs", "one", "uno", false), w("/repo/src/a.rs", "two", "dos", false), w("/repo/b.txt", "", "new file\n", true)]);
}

#[test]
fn a_pis_commits_and_folder_are_read() {
    let worked = worked_between(&pi_log(), FROM, UNTIL);
    assert_eq!(worked.folders, ["/repo"]);
    assert_eq!(worked.commits, [("/repo".to_string(), "main".to_string(), "1a2b3c4".to_string())]);
}

/// A Pi log: Cue's hand-off ask, a reply that read a cache and wrote the note, then its turn's last reply ("stop").
fn pi_handoff_log(ended: bool) -> String {
    let ask = format!("{} of where things stand", crate::logs::steps::HANDOFF_ASK_START);
    let mut log = vec![
        r#"{"type":"session","version":3,"id":"p2","timestamp":"2026-12-14T10:00:00.000Z","cwd":"/repo"}"#.to_string(),
        r#"{"type":"model_change","id":"m","timestamp":"2026-12-14T10:00:00.500Z","provider":"openai-codex","modelId":"gpt-5.5"}"#.to_string(),
        format!(r#"{{"type":"message","id":"a","timestamp":"2026-12-14T10:00:01.000Z","message":{{"role":"user","content":[{{"type":"text","text":"{ask}"}}]}}}}"#),
        r#"{"type":"message","id":"b","timestamp":"2026-12-14T10:00:02.000Z","message":{"role":"assistant","model":"gpt-5.5","stopReason":"toolUse","usage":{"input":2000,"output":50,"cacheRead":250000,"cacheWrite":0},"content":[{"type":"toolCall","id":"w1","name":"write","arguments":{"path":"/repo/HANDOFF.md","content":"note"}}]}}"#.to_string(),
        r#"{"type":"message","id":"c","timestamp":"2026-12-14T10:00:03.000Z","message":{"role":"toolResult","toolCallId":"w1","toolName":"write","content":[{"type":"text","text":"ok"}],"isError":false}}"#.to_string(),
    ];
    if ended {
        log.push(r#"{"type":"message","id":"d","timestamp":"2026-12-14T10:00:04.000Z","message":{"role":"assistant","model":"gpt-5.5","stopReason":"stop","usage":{"input":100,"output":20,"cacheRead":252000,"cacheWrite":0},"content":[]}}"#.to_string());
    }
    let dir = std::env::temp_dir().join(format!("cue-steps-pi-handoff-{}-{ended}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("2026-12-14T10-00-00-000Z_p2.jsonl");
    std::fs::write(&path, log.join("\n") + "\n").unwrap();
    path.to_string_lossy().into_owned()
}

#[test]
fn a_pis_size_and_cache_reach_the_desk_and_its_hand_off_is_seen_written_and_answered() {
    let p = pi_handoff_log(true);
    let st = crate::logs::steps::insight_state(&p).expect("a Pi's numbers are read");
    assert_eq!(st.tokens, 252_100, "its context: what its last reply read");
    assert_eq!(st.until_ms, FROM + 4_000 + 300_000, "a reply that read a cache is taken as cached 5 minutes");
    assert_eq!(crate::logs::steps::handoff_note(&p).map(|n| n.0), Some("/repo/HANDOFF.md".to_string()));
    assert!(crate::logs::steps::ask_answered(&p), "its turn's last reply (\"stop\") answered the hand-off ask");
    assert!(!crate::logs::steps::ask_answered(&pi_handoff_log(false)), "still mid-turn after the note");
}
