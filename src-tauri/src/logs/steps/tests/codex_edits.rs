//! Tests: a Codex session's rollout read as the Desk, the Stop hook and the chat read a Claude Code session's
//! transcript (#1713): what it changed, its commits, its turn's messages, the conversation, an interrupt, its context.
//! The lines are as Codex 0.178 writes them (its own rollouts; an apply_patch's output as its binary words it:
//! "Exit code: 0 … Success. Updated the following files:", "apply_patch verification failed: …").

use crate::logs::steps::{edited_between_how, worked_between, writes_between, How, Wrote};

const FROM: u64 = 1_797_242_400_000; // 2026-12-14T10:00:00Z
const UNTIL: u64 = FROM + 5_000;

/// A rollout written to a folder of its own, taken away when the test is done with it.
struct Rollout(std::path::PathBuf);

impl Rollout {
    fn path(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }
}

impl Drop for Rollout {
    fn drop(&mut self) {
        if let Some(dir) = self.0.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// A rollout `name` with `lines`, a file of its own each time (tests run at once, and some add to theirs).
fn rollout(name: &str, lines: &[&str]) -> Rollout {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("cue-steps-codex-{name}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("rollout-2026-12-14T10-00-00-01a2829d-f766-7730-968e-e8d5b1bca5be.jsonl");
    std::fs::write(&path, lines.join("\n") + "\n").unwrap();
    Rollout(path)
}

const META: &str = r#"{"timestamp":"2026-12-14T10:00:00.000Z","type":"session_meta","payload":{"id":"01a2829d","cwd":"/repo"}}"#;
const CONTEXT: &str = r#"{"timestamp":"2026-12-14T10:00:00.500Z","type":"turn_context","payload":{"turn_id":"t1","cwd":"/repo","model":"gpt-5.5"}}"#;

/// In folder /repo: a patch (an update of two hunks, a file added, one deleted), a commit, a patch that didn't apply,
/// a shell write, then a patch past `until`.
fn edits_log() -> Rollout {
    rollout("edits", &[
        META,
        CONTEXT,
        r#"{"timestamp":"2026-12-14T10:00:01.000Z","type":"event_msg","payload":{"type":"item_completed","item":{"type":"UserMessage","content":[{"type":"text","text":"fix it"}]}}}"#,
        r#"{"timestamp":"2026-12-14T10:00:02.000Z","type":"response_item","payload":{"type":"custom_tool_call","name":"apply_patch","call_id":"p1","input":"*** Begin Patch\n*** Update File: src/a.rs\n@@ fn a\n keep\n-one\n+uno\n@@\n-two\n+dos\n*** Add File: b.txt\n+new file\n*** Delete File: old.rs\n*** End Patch"}}"#,
        r#"{"timestamp":"2026-12-14T10:00:02.500Z","type":"response_item","payload":{"type":"custom_tool_call_output","call_id":"p1","output":"Exit code: 0\nWall time: 0.1 seconds\nOutput:\nSuccess. Updated the following files:\nM src/a.rs\nA b.txt\nD old.rs\n"}}"#,
        r#"{"timestamp":"2026-12-14T10:00:03.000Z","type":"response_item","payload":{"type":"function_call","name":"exec_command","arguments":"{\"cmd\":\"git commit -am fix\",\"workdir\":\"/repo\"}","call_id":"c1"}}"#,
        r#"{"timestamp":"2026-12-14T10:00:03.200Z","type":"response_item","payload":{"type":"function_call_output","call_id":"c1","output":"Chunk ID: 1\nWall time: 0.0 seconds\nProcess exited with code 0\nOriginal token count: 4\nOutput:\n[main 1a2b3c4] fix\n 3 files changed\n"}}"#,
        r#"{"timestamp":"2026-12-14T10:00:03.400Z","type":"response_item","payload":{"type":"custom_tool_call","name":"apply_patch","call_id":"p2","input":"*** Begin Patch\n*** Update File: c.rs\n@@\n-x\n+y\n*** End Patch"}}"#,
        r#"{"timestamp":"2026-12-14T10:00:03.500Z","type":"response_item","payload":{"type":"custom_tool_call_output","call_id":"p2","output":"apply_patch verification failed: Failed to find expected lines in c.rs"}}"#,
        r#"{"timestamp":"2026-12-14T10:00:03.600Z","type":"response_item","payload":{"type":"function_call","name":"exec_command","arguments":"{\"cmd\":\"echo hi > notes.txt\"}","call_id":"c2"}}"#,
        r#"{"timestamp":"2026-12-14T10:00:03.700Z","type":"response_item","payload":{"type":"function_call_output","call_id":"c2","output":"Chunk ID: 2\nWall time: 0.0 seconds\nProcess exited with code 0\nOriginal token count: 0\nOutput:\n"}}"#,
        r#"{"timestamp":"2026-12-14T10:00:09.000Z","type":"response_item","payload":{"type":"custom_tool_call","name":"apply_patch","call_id":"p3","input":"*** Begin Patch\n*** Update File: late.rs\n@@\n-a\n+b\n*** End Patch"}}"#,
    ])
}

#[test]
fn every_file_a_codex_patch_or_command_changes_is_named_in_its_folder() {
    let log = edits_log();
    let named = |f: &str| (f.to_string(), How::Named);
    assert_eq!(edited_between_how(&log.path(), FROM, UNTIL), [named("/repo/src/a.rs"), named("/repo/b.txt"), named("/repo/old.rs"), named("/repo/c.rs"), ("/repo/notes.txt".to_string(), How::Shell)], "each file of a patch; none past until");
}

/// Each hunk by its text and an added file whole, in full paths as the Desk compares them (desk/hub/landing/commit.rs);
/// a deleted file as changed with its text not known (old and new empty, as `edit_still_in` takes it); never a patch
/// that failed.
#[test]
fn what_a_codex_patch_wrote_is_each_hunk_and_never_one_that_failed() {
    let log = edits_log();
    let w = |file: &str, old: &str, new: &str, whole: bool| Wrote { file: file.into(), old: old.into(), new: new.into(), whole };
    assert_eq!(writes_between(&log.path(), FROM, UNTIL), [
        w("/repo/src/a.rs", "keep\none\n", "keep\nuno\n", false),
        w("/repo/src/a.rs", "two\n", "dos\n", false),
        w("/repo/b.txt", "", "new file\n", true),
        w("/repo/old.rs", "", "", false),
    ]);
}

/// A byte that isn't UTF-8 in one line (a command's output cut mid-character) spoils that line only: the patch, its
/// commit and the files it named are still read.
#[test]
fn a_stray_byte_in_a_codex_rollout_spoils_only_its_line() {
    let log = edits_log();
    let mut bytes = std::fs::read(&log.0).unwrap();
    bytes.extend_from_slice(b"{\"timestamp\":\"2026-12-14T10:00:04.000Z\",\"type\":\"response_item\",\"payload\":{\"type\":\"function_call_output\",\"call_id\":\"c9\",\"output\":\"\xff\xfe\"}}\n");
    std::fs::write(&log.0, &bytes).unwrap();
    let p = log.path();
    assert!(writes_between(&p, FROM, UNTIL).iter().any(|w| w.file == "/repo/src/a.rs" && w.new == "keep\nuno\n"), "its patch is still credited");
    assert_eq!(worked_between(&p, FROM, UNTIL).commits.len(), 1);
    let files: Vec<String> = crate::logs::steps::edited_files_by(&p).into_iter().map(|(f, _)| f).collect();
    assert!(files.iter().any(|f| f == "src/a.rs"), "{files:?}");
    let sent = crate::desk::hub::theirs::by_hunk::sent_by(std::slice::from_ref(&p), 0);
    assert!(sent.holds("+uno"), "the session's calls are still read (desk/hub/theirs/by_hunk.rs)");
}

/// A moved file: both its ends changed, their text not known.
#[test]
fn a_codex_patch_that_moves_a_file_changed_both_ends() {
    let log = rollout("moved", &[
        META,
        r#"{"timestamp":"2026-12-14T10:00:02.000Z","type":"response_item","payload":{"type":"custom_tool_call","name":"apply_patch","call_id":"m1","input":"*** Begin Patch\n*** Update File: from.rs\n*** Move to: to.rs\n@@\n-a\n+b\n*** End Patch"}}"#,
        r#"{"timestamp":"2026-12-14T10:00:02.500Z","type":"response_item","payload":{"type":"custom_tool_call_output","call_id":"m1","output":"Exit code: 0\nWall time: 0.1 seconds\nOutput:\nSuccess. Updated the following files:\nM to.rs\n"}}"#,
    ]);
    let w = |file: &str| Wrote { file: file.into(), old: String::new(), new: String::new(), whole: false };
    assert_eq!(writes_between(&log.path(), FROM, UNTIL), [w("/repo/from.rs"), w("/repo/to.rs")]);
}

#[test]
fn a_codexs_commits_and_folder_are_read() {
    let worked = worked_between(&edits_log().path(), FROM, UNTIL);
    assert_eq!(worked.folders, ["/repo"]);
    assert_eq!(worked.commits, [("/repo".to_string(), "main".to_string(), "1a2b3c4".to_string())]);
}

/// A command run in a folder of its own (`workdir`): its result is read there too, so its commit is that folder's.
#[test]
fn a_codex_commands_result_is_in_its_own_folder() {
    let log = rollout("workdir", &[
        META,
        r#"{"timestamp":"2026-12-14T10:00:03.000Z","type":"response_item","payload":{"type":"function_call","name":"exec_command","arguments":"{\"cmd\":\"git commit -am fix\",\"workdir\":\"sub\"}","call_id":"c1"}}"#,
        r#"{"timestamp":"2026-12-14T10:00:03.200Z","type":"response_item","payload":{"type":"function_call_output","call_id":"c1","output":"Process exited with code 0\nOutput:\n[side 0a1b2c3] fix\n"}}"#,
    ]);
    let worked = worked_between(&log.path(), FROM, UNTIL);
    assert_eq!(worked.commits, [("/repo/sub".to_string(), "side".to_string(), "0a1b2c3".to_string())]);
}

/// A `workdir` of "." or ".." is worked out ("/repo", "/"); a relative one with no folder to take it in tells nothing,
/// and the line keeps the session's folder (none), never a relative one.
#[test]
fn a_codex_workdir_is_worked_out_to_a_full_folder() {
    use crate::logs::steps::codex::folder_in;
    assert_eq!(folder_in("/repo", "."), Some("/repo".into()));
    assert_eq!(folder_in("/repo/sub", ".."), Some("/repo".into()));
    assert_eq!(folder_in("/repo", "./a/../b/"), Some("/repo/b".into()));
    assert_eq!(folder_in("/repo", "/abs/x"), Some("/abs/x".into()));
    assert_eq!(folder_in("", "sub"), None);
    assert_eq!(folder_in("/repo", ""), None);
    let call = |id: &str, workdir: &str, sha: &str| [
        format!(r#"{{"timestamp":"2026-12-14T10:00:03.000Z","type":"response_item","payload":{{"type":"function_call","name":"exec_command","arguments":"{{\"cmd\":\"git commit -am x\",\"workdir\":\"{workdir}\"}}","call_id":"{id}"}}}}"#),
        format!(r#"{{"timestamp":"2026-12-14T10:00:03.100Z","type":"response_item","payload":{{"type":"function_call_output","call_id":"{id}","output":"Process exited with code 0\nOutput:\n[main {sha}] x\n"}}}}"#),
    ];
    let (dot, up) = (call("d", ".", "0a1b2c3"), call("u", "..", "0a1b2c4"));
    let log = rollout("dots", &[META, &dot[0], &dot[1], &up[0], &up[1]]);
    let worked = worked_between(&log.path(), FROM, UNTIL);
    assert_eq!(worked.commits, [("/repo".to_string(), "main".to_string(), "0a1b2c3".to_string()), ("/".to_string(), "main".to_string(), "0a1b2c4".to_string())]);
    // No session_meta folder: a relative workdir can't be placed, so no folder at all.
    let nowhere = call("n", "sub", "0a1b2c5");
    let log = rollout("no-cwd", &[r#"{"timestamp":"2026-12-14T10:00:00.000Z","type":"session_meta","payload":{"id":"01a2829d"}}"#, &nowhere[0], &nowhere[1]]);
    let worked = worked_between(&log.path(), FROM, UNTIL);
    assert!(worked.folders.is_empty(), "{:?}", worked.folders);
    assert_eq!(worked.commits, [(String::new(), "main".to_string(), "0a1b2c5".to_string())]);
}

/// A session that only talked worked in its folder: a Codex reports it as a Claude Code session does (each of its
/// transcript's lines carries its folder).
#[test]
fn a_codex_that_only_talked_worked_in_its_folder_as_a_claude_does() {
    let codex = rollout("talk", &[
        META,
        r#"{"timestamp":"2026-12-14T10:00:01.000Z","type":"event_msg","payload":{"type":"item_completed","item":{"type":"UserMessage","content":[{"type":"text","text":"hello"}]}}}"#,
        r#"{"timestamp":"2026-12-14T10:00:01.500Z","type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"hi"}]}}"#,
    ]);
    let claude = rollout("talk-claude", &[
        r#"{"type":"user","timestamp":"2026-12-14T10:00:01.000Z","cwd":"/repo","message":{"role":"user","content":"hello"}}"#,
        r#"{"type":"assistant","timestamp":"2026-12-14T10:00:01.500Z","cwd":"/repo","message":{"role":"assistant","content":[{"type":"text","text":"hi"}]}}"#,
    ]);
    let codex_worked = worked_between(&codex.path(), FROM, UNTIL);
    assert_eq!(codex_worked, worked_between(&claude.path(), FROM, UNTIL));
    assert_eq!(codex_worked.folders, ["/repo"]);
}

/// Two turns: "hello" answered "hi"; then "go" (an older Codex logs it twice at one moment: its event and its item), an
/// ITEM line, a command, and DONE in its last message.
fn turns_log() -> Rollout {
    rollout("turns", &[
        META,
        r#"{"timestamp":"2026-12-14T10:00:00.100Z","type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"<environment_context>\n  <cwd>/repo</cwd>\n</environment_context>"}]}}"#,
        r#"{"timestamp":"2026-12-14T10:00:01.000Z","type":"event_msg","payload":{"type":"item_completed","item":{"type":"UserMessage","content":[{"type":"text","text":"hello"}]}}}"#,
        r#"{"timestamp":"2026-12-14T10:00:01.500Z","type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"hi"}]}}"#,
        r#"{"timestamp":"2026-12-14T10:00:01.600Z","type":"event_msg","payload":{"type":"task_complete","last_agent_message":"hi"}}"#,
        r#"{"timestamp":"2026-12-14T10:00:02.000Z","type":"event_msg","payload":{"type":"user_message","message":"go"}}"#,
        r#"{"timestamp":"2026-12-14T10:00:02.000Z","type":"event_msg","payload":{"type":"item_completed","item":{"type":"UserMessage","content":[{"type":"text","text":"go"}]}}}"#,
        r#"{"timestamp":"2026-12-14T10:00:02.500Z","type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"ITEM: bug | Menu jumps | done when: it stays"}]}}"#,
        r#"{"timestamp":"2026-12-14T10:00:03.000Z","type":"response_item","payload":{"type":"function_call","name":"exec_command","arguments":"{\"cmd\":\"git log -1\"}","call_id":"c1"}}"#,
        r#"{"timestamp":"2026-12-14T10:00:03.100Z","type":"response_item","payload":{"type":"function_call_output","call_id":"c1","output":"Process exited with code 0\nOutput:\nabc fix\n"}}"#,
        r#"{"timestamp":"2026-12-14T10:00:04.000Z","type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"DONE: menu fixed"}]}}"#,
    ])
}

/// The Stop hook (and a hosted Codex's turn end, which reads it the same way) has every message of the turn, so a
/// Desk line in an earlier one counts.
#[test]
fn a_codex_turns_messages_are_all_read_for_its_desk_lines() {
    let log = turns_log();
    let parts = crate::hook::final_turn(&serde_json::json!({ "transcript_path": log.path(), "last_assistant_message": "DONE: menu fixed" }));
    let texts: Vec<&str> = parts.iter().filter_map(|v| v["text"].as_str()).collect();
    assert_eq!(texts, ["ITEM: bug | Menu jumps | done when: it stays", "DONE: menu fixed"]);
}

fn chat(path: &str) -> Vec<String> {
    crate::logs::transcript::conversation_before(path, u64::MAX, 10).iter().map(|e| format!("{}: {}", e["role"].as_str().unwrap(), e["text"].as_str().unwrap())).collect()
}

/// "Load earlier from its transcript" reads a Codex's rollout: your messages (once each, not Codex's own
/// instructions) and each turn's last reply.
#[test]
fn a_codexs_earlier_conversation_is_read_from_its_rollout() {
    assert_eq!(chat(&turns_log().path()), ["you: hello", "agent: hi", "you: go", "agent: DONE: menu fixed"]);
}

/// Codex 0.178 logs each message of yours once (its item): the same words sent twice, a second apart ("continue" after
/// Esc, then again), are two messages.
#[test]
fn the_same_words_sent_again_later_are_a_message_of_their_own() {
    let log = rollout("again", &[
        META,
        r#"{"timestamp":"2026-12-14T10:00:01.000Z","type":"event_msg","payload":{"type":"item_completed","item":{"type":"UserMessage","id":"u1","content":[{"type":"text","text":"continue","text_elements":[]}]}}}"#,
        r#"{"timestamp":"2026-12-14T10:00:02.000Z","type":"event_msg","payload":{"type":"item_completed","item":{"type":"UserMessage","id":"u2","content":[{"type":"text","text":"continue","text_elements":[]}]}}}"#,
    ]);
    assert_eq!(chat(&log.path()), ["you: continue", "you: continue"]);
}

/// Only an event and its item are twins: two events are two messages, and so are an event and an item when a stamp is
/// missing.
#[test]
fn only_an_event_and_its_item_stamped_moments_apart_are_one_message() {
    let log = rollout("two-events", &[
        META,
        r#"{"timestamp":"2026-12-14T10:00:01.000Z","type":"event_msg","payload":{"type":"user_message","message":"go"}}"#,
        r#"{"timestamp":"2026-12-14T10:00:01.001Z","type":"event_msg","payload":{"type":"user_message","message":"go"}}"#,
    ]);
    assert_eq!(chat(&log.path()), ["you: go", "you: go"]);
    let log = rollout("no-stamp", &[
        META,
        r#"{"type":"event_msg","payload":{"type":"user_message","message":"go"}}"#,
        r#"{"type":"event_msg","payload":{"type":"item_completed","item":{"type":"UserMessage","content":[{"type":"text","text":"go"}]}}}"#,
    ]);
    assert_eq!(chat(&log.path()).len(), 2, "no stamps: nothing says they're one");
}

/// An older Codex logs your message twice: its `user_message` event, then its item a millisecond later, a line between.
/// One message. (Codex 0.178's own copy for the model, a `response_item` user message, is never read as yours.)
#[test]
fn your_message_logged_twice_with_a_line_between_is_one() {
    let log = rollout("twin", &[
        META,
        r#"{"timestamp":"2026-12-14T10:00:01.874Z","type":"event_msg","payload":{"type":"user_message","message":"go"}}"#,
        r#"{"timestamp":"2026-12-14T10:00:01.874Z","type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"On it."}]}}"#,
        r#"{"timestamp":"2026-12-14T10:00:01.875Z","type":"event_msg","payload":{"type":"item_completed","item":{"type":"UserMessage","id":"u1","content":[{"type":"text","text":"go","text_elements":[]}]}}}"#,
        r#"{"timestamp":"2026-12-14T10:00:02.000Z","type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Done."}]}}"#,
    ]);
    assert_eq!(chat(&log.path()), ["you: go", "agent: Done."]);
}

/// The chat's page from a session's file: none (or not written yet) is nothing earlier; one that can't be read (a
/// folder where the file should be, a file it may not open) is an error, not the start of the conversation.
#[test]
fn a_transcript_page_that_cant_be_read_is_an_error() {
    let log = turns_log();
    let page = |p: Option<String>| crate::ipc::transcript_page_of(p, u64::MAX, None);
    assert_eq!(page(Some(log.path())).unwrap().len(), 4);
    // A byte that isn't UTF-8 (a cut character) spoils its own line only: the page still loads.
    let mut bytes = std::fs::read(&log.0).unwrap();
    bytes.extend_from_slice(b"{\"timestamp\":\"2026-12-14T10:00:05.000Z\",\"bad\":\"\xff\xfe\"}\n");
    std::fs::write(&log.0, &bytes).unwrap();
    assert_eq!(page(Some(log.path())).unwrap().len(), 4, "a stray byte isn't an error");
    assert_eq!(crate::logs::transcript::conversation_before(&log.path(), u64::MAX, 10).len(), 4);
    assert_eq!(page(None), Ok(vec![]));
    assert_eq!(page(Some(format!("{}.gone", log.path()))), Ok(vec![]));
    let folder = log.0.with_extension("d");
    std::fs::create_dir_all(&folder).unwrap();
    assert!(page(Some(folder.to_string_lossy().into_owned())).is_err(), "a folder opens but can't be read");
    // Root reads a file whatever its mode says: there this case can't be made.
    if unsafe { libc::geteuid() } != 0 {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&log.0, std::fs::Permissions::from_mode(0o000)).unwrap();
        assert!(page(Some(log.path())).is_err(), "a file it may not open");
    }
}

/// Esc in Codex: its `turn_aborted` ("interrupted") is when it stopped, until a turn starts again (its task_started,
/// or your next message, as an older Codex logs it with no task_started); a turn replaced by the next isn't a stop.
#[test]
fn a_codex_interrupt_is_read_from_its_rollout() {
    let started = r#"{"timestamp":"2026-12-14T10:00:01.000Z","type":"event_msg","payload":{"type":"task_started","turn_id":"t1"}}"#;
    let aborted = |reason: &str| format!(r#"{{"timestamp":"2026-12-14T10:00:02.000Z","type":"event_msg","payload":{{"type":"turn_aborted","turn_id":"t1","reason":"{reason}"}}}}"#);
    let again = r#"{"timestamp":"2026-12-14T10:00:03.000Z","type":"event_msg","payload":{"type":"task_started","turn_id":"t2"}}"#;
    let next = r#"{"timestamp":"2026-12-14T10:00:03.000Z","type":"event_msg","payload":{"type":"user_message","message":"continue"}}"#;
    let at = |name: &str, lines: &[&str]| crate::logs::transcript::interrupted_at(&rollout(name, lines).path());
    assert_eq!(at("esc", &[META, started, &aborted("interrupted")]), Some(FROM + 2_000));
    assert_eq!(at("esc-again", &[META, started, &aborted("interrupted"), again]), None, "a turn started since");
    assert_eq!(at("esc-next", &[META, started, &aborted("interrupted"), next]), None, "your message since");
    assert_eq!(at("replaced", &[META, started, &aborted("replaced")]), None);
}

/// Its context is the last call's input (`last_token_usage`, not the session's running total), as a share of the
/// model's window; its model comes from its turn_context.
#[test]
fn a_codexs_context_is_read_from_its_token_counts() {
    let log = rollout("tokens", &[
        META,
        CONTEXT,
        r#"{"timestamp":"2026-12-14T10:00:01.000Z","type":"event_msg","payload":{"type":"item_completed","item":{"type":"UserMessage","content":[{"type":"text","text":"go"}]}}}"#,
        r#"{"timestamp":"2026-12-14T10:00:02.000Z","type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Done."}]}}"#,
        r#"{"timestamp":"2026-12-14T10:00:02.100Z","type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":200000,"cached_input_tokens":150000,"cache_write_input_tokens":0,"output_tokens":20,"reasoning_output_tokens":0,"total_tokens":200020},"last_token_usage":{"input_tokens":129200,"cached_input_tokens":100000,"cache_write_input_tokens":0,"output_tokens":10,"reasoning_output_tokens":0,"total_tokens":129210},"last_usage_includes_reasoning":false,"model_context_window":258400}}}"#,
    ]);
    let st = crate::logs::steps::insight_state(&log.path()).expect("a Codex's numbers are read");
    assert_eq!((st.tokens, st.window, st.model.as_str()), (129_200, 258_400, "gpt-5.5"), "the last call's input, not the total (200000)");
    assert_eq!(crate::logs::steps::context_pct(&log.path()), Some(50), "129200 of 258400");
}
