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
    assert_eq!(writes_between(&p, FROM, UNTIL), [w("src/a.rs", "one", "uno", false), w("src/a.rs", "two", "dos", false), w("/repo/b.txt", "", "new file\n", true)]);
}

#[test]
fn a_pis_commits_and_folder_are_read() {
    let worked = worked_between(&pi_log(), FROM, UNTIL);
    assert_eq!(worked.folders, ["/repo"]);
    assert_eq!(worked.commits, [("/repo".to_string(), "main".to_string(), "1a2b3c4".to_string())]);
}
