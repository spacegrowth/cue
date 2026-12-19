//! "By the way" for a Codex session (#1713): the question asked of a throwaway fork of its conversation, as Claude
//! Code's and Pi's are. Codex's app server forks the thread `ephemeral` (nothing written: the session's rollout file
//! stays byte for byte as it was, and no new one is made), read-only, never asking, with its shell tools and hooks off
//! (so it runs nothing, and Cue's hooks never hear of it as a session). Checked against a real Codex (0.178):
//! `codex exec resume --ephemeral` still writes to the conversation it resumes, so it isn't used. On a machine its
//! conversation is there, so Codex runs there, over SSH.

use super::{Answer, Spent};
use serde_json::{json, Value};

/// `prompt` to a throwaway fork of Codex session `origin`: the answer and what it read and wrote (Codex says no
/// price).
pub(super) fn ask_codex(origin: &crate::model::Origin, prompt: &str, secs: u64) -> Result<Answer, String> {
    if origin.session_id.is_empty() {
        return Err("Codex hasn't opened this conversation yet: ask once it has replied".into());
    }
    ask_with(crate::hosted::codex_once::command(&origin.machine, &origin.cwd)?, &origin.session_id, prompt, secs)
}

/// `prompt` to a throwaway fork of Codex thread `session_id`, through the app server `c` runs. `secs` covers every
/// step; the one that ran out is named (starting Codex, copying the conversation, or its answer), and a turn that ran
/// out is stopped (`turn/interrupt`), given a moment to say so, before the app server is ended.
pub(super) fn ask_with(c: std::process::Command, session_id: &str, prompt: &str, secs: u64) -> Result<Answer, String> {
    use crate::hosted::codex_once::{Once, TOO_LONG};
    let mut codex = Once::start(c, secs).map_err(|e| if e == TOO_LONG { format!("Codex didn't start within {secs} s") } else { e })?;
    let fork = codex.request("thread/fork", fork_params(session_id)).map_err(|e| if e == TOO_LONG { format!("Codex didn't copy this conversation within {secs} s") } else { format!("Codex couldn't copy this conversation: {e}") })?;
    let thread = fork.pointer("/thread/id").and_then(Value::as_str).ok_or("Codex didn't copy this conversation")?.to_string();
    let (mut turn, mut heard) = (String::new(), vec![]);
    let answered = codex.request("turn/start", turn_params(&thread, prompt)).and_then(|started| {
        turn = started.pointer("/turn/id").and_then(Value::as_str).unwrap_or("").to_string();
        codex.until(|v| {
            heard.push(v.clone());
            v["method"] == "turn/completed" && v["params"]["threadId"] == thread.as_str()
        })
    });
    match answered {
        Err(e) if e == TOO_LONG => {
            if !turn.is_empty() && codex.request_unwaited("turn/interrupt", json!({ "threadId": thread, "turnId": turn })).is_ok() {
                codex.more_time(STOP_SECS);
                let _ = codex.until(|v| v["method"] == "turn/completed" && v["params"]["threadId"] == thread.as_str());
            }
            Err(format!("Codex didn't answer within {secs} s: its turn was stopped"))
        }
        Err(e) => Err(e),
        Ok(_) => answer_of(&heard, &thread, &turn),
    }
}

/// How long a side question's turn that ran out of time is given to say it stopped.
const STOP_SECS: u64 = 2;

/// What a side question Codex said nothing to shows.
const NO_ANSWER: &str = "Codex gave no answer";

/// The fork a side question is asked of: not saved, read-only, never asking, no shell, no hooks.
fn fork_params(thread: &str) -> Value {
    json!({
        "threadId": thread,
        "ephemeral": true,
        // Codex refuses an ephemeral fork of a paginated thread without it; the turns aren't needed.
        "excludeTurns": true,
        "approvalPolicy": "never",
        "sandbox": "read-only",
        "config": { "features": { "hooks": false, "shell_tool": false, "unified_exec": false } },
    })
}

/// The side question's turn on the fork `thread`: never asking, read-only with no network, whatever the fork took
/// from its session (a turn's own policies win over the thread's), so /btw can't run or change anything.
fn turn_params(thread: &str, prompt: &str) -> Value {
    json!({
        "threadId": thread,
        "input": [{ "type": "text", "text": prompt }],
        "approvalPolicy": "never",
        "sandboxPolicy": { "type": "readOnly", "networkAccess": false },
    })
}

/// The answer in what Codex said during the fork's turn (`turn`, on thread `thread`): its last agent message, and the
/// tokens each step of that turn read and wrote. A failed turn as Err, with Codex's reason; one that said nothing (no
/// agent message, or stopped before it answered) as Err too, never a blank answer.
fn answer_of(heard: &[Value], thread: &str, turn: &str) -> Result<Answer, String> {
    let ours = |v: &&Value| v["params"]["threadId"] == thread;
    let done = heard.iter().filter(ours).find(|v| v["method"] == "turn/completed").ok_or("no answer (Codex stopped)")?;
    let status = done.pointer("/params/turn/status").and_then(Value::as_str);
    if status == Some("failed") {
        let why = done.pointer("/params/turn/error/message").and_then(Value::as_str).unwrap_or("").trim();
        return Err(if why.is_empty() { "Codex couldn't answer".into() } else { why.to_string() });
    }
    let text = heard.iter().filter(ours).filter(|v| v["method"] == "item/completed" && v["params"]["item"]["type"] == "agentMessage").filter_map(|v| v["params"]["item"]["text"].as_str()).last().unwrap_or("").trim().to_string();
    if text.is_empty() || status == Some("interrupted") {
        return Err(NO_ANSWER.into());
    }
    let tokens = heard.iter().filter(ours).filter(|v| v["method"] == "thread/tokenUsage/updated" && (turn.is_empty() || v["params"]["turnId"] == turn)).filter_map(|v| v.pointer("/params/tokenUsage/last/totalTokens").and_then(Value::as_u64)).sum();
    Ok(Answer { text, spent: Spent { tokens, usd: 0.0 } })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(method: &str, params: Value) -> Value {
        json!({ "method": method, "params": params })
    }

    #[test]
    fn the_answer_is_the_forks_last_agent_message_with_the_tokens_its_turn_used() {
        let heard = vec![
            note("thread/tokenUsage/updated", json!({ "threadId": "f", "turnId": "old", "tokenUsage": { "last": { "totalTokens": 900 } } })),
            note("item/completed", json!({ "threadId": "f", "item": { "type": "userMessage", "text": "q" } })),
            note("item/completed", json!({ "threadId": "f", "item": { "type": "agentMessage", "text": "thinking aloud" } })),
            note("thread/tokenUsage/updated", json!({ "threadId": "f", "turnId": "t", "tokenUsage": { "last": { "totalTokens": 40 } } })),
            note("item/completed", json!({ "threadId": "other", "item": { "type": "agentMessage", "text": "not ours" } })),
            note("item/completed", json!({ "threadId": "f", "item": { "type": "agentMessage", "text": " Because X. " } })),
            note("thread/tokenUsage/updated", json!({ "threadId": "f", "turnId": "t", "tokenUsage": { "last": { "totalTokens": 2 } } })),
            note("turn/completed", json!({ "threadId": "f", "turn": { "id": "t", "status": "completed" } })),
        ];
        assert_eq!(answer_of(&heard, "f", "t"), Ok(Answer { text: "Because X.".into(), spent: Spent { tokens: 42, usd: 0.0 } }));
        let failed = vec![note("turn/completed", json!({ "threadId": "f", "turn": { "status": "failed", "error": { "message": "429 rate limited" } } }))];
        assert_eq!(answer_of(&failed, "f", "t"), Err("429 rate limited".into()));
        assert!(answer_of(&[], "f", "t").is_err());
    }

    #[test]
    fn a_turn_that_said_nothing_or_was_stopped_is_no_answer_never_a_blank_one() {
        let said_nothing = vec![note("turn/completed", json!({ "threadId": "f", "turn": { "id": "t", "status": "completed" } }))];
        assert_eq!(answer_of(&said_nothing, "f", "t"), Err(NO_ANSWER.into()));
        let blank = vec![
            note("item/completed", json!({ "threadId": "f", "item": { "type": "agentMessage", "text": "  \n" } })),
            note("turn/completed", json!({ "threadId": "f", "turn": { "id": "t", "status": "completed" } })),
        ];
        assert_eq!(answer_of(&blank, "f", "t"), Err(NO_ANSWER.into()));
        let stopped = vec![
            note("item/completed", json!({ "threadId": "f", "item": { "type": "agentMessage", "text": "Half of" } })),
            note("turn/completed", json!({ "threadId": "f", "turn": { "id": "t", "status": "interrupted" } })),
        ];
        assert_eq!(answer_of(&stopped, "f", "t"), Err(NO_ANSWER.into()), "cut off: not given as the answer");
    }

    /// A stand-in app server logging every line it's sent to `seen`: it answers `initialize`, then runs `on_fork`,
    /// `on_turn` and `on_interrupt` (shell lines) for those requests.
    fn stand_in(seen: &std::path::Path, on_fork: &str, on_turn: &str, on_interrupt: &str) -> std::process::Command {
        let script = [
            r#"while IFS= read -r l; do printf '%s\n' "$l" >> '"#,
            &*seen.to_string_lossy(),
            "'\ncase \"$l\" in\n",
            r#"*'"initialize"'*) echo '{"id":1,"result":{}}' ;;"#,
            "\n*'\"thread/fork\"'*) ",
            on_fork,
            " ;;\n*'\"turn/start\"'*) ",
            on_turn,
            " ;;\n*'\"turn/interrupt\"'*) ",
            on_interrupt,
            " ;;\nesac\ndone",
        ]
        .concat();
        let mut c = std::process::Command::new("/bin/sh");
        c.args(["-c", &script]);
        c
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("cue-btw-codex-{name}-{}-{}", std::process::id(), crate::model::now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    const FORKED: &str = r#"echo '{"id":2,"result":{"thread":{"id":"fork-1"}}}'"#;

    /// What a side question shows when Codex refuses it or fails: its reason, never a blank answer.
    #[test]
    fn a_side_question_codex_refuses_or_fails_shows_why() {
        let dir = scratch("refused");
        let seen = dir.join("seen");
        let refused = stand_in(&seen, r#"echo '{"id":2,"error":{"code":-32600,"message":"no rollout found for thread id session-1"}}'"#, ":", ":");
        assert_eq!(ask_with(refused, "session-1", "why?", 10).map(|a| a.text), Err("Codex couldn't copy this conversation: no rollout found for thread id session-1".into()));

        let failed = stand_in(&seen, FORKED, r#"echo '{"id":3,"result":{"turn":{"id":"t1"}}}'; echo '{"method":"turn/completed","params":{"threadId":"fork-1","turn":{"id":"t1","status":"failed","error":{"message":"usage limit reached"}}}}'"#, ":");
        assert_eq!(ask_with(failed, "session-1", "why?", 10).map(|a| a.text), Err("usage limit reached".into()));

        let silent = stand_in(&seen, FORKED, r#"echo '{"id":3,"result":{"turn":{"id":"t1"}}}'; echo '{"method":"turn/completed","params":{"threadId":"fork-1","turn":{"id":"t1","status":"completed"}}}'"#, ":");
        assert_eq!(ask_with(silent, "session-1", "why?", 10).map(|a| a.text), Err(NO_ANSWER.into()));

        let turn_refused = stand_in(&seen, FORKED, r#"echo '{"id":3,"error":{"code":-32600,"message":"thread not loaded"}}'"#, ":");
        assert_eq!(ask_with(turn_refused, "session-1", "why?", 10).map(|a| a.text), Err("thread not loaded".into()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Out of time while Codex answers: the step named, and the fork's turn stopped before its app server is ended.
    #[test]
    fn a_side_question_that_runs_out_of_time_says_so_and_stops_its_turn() {
        let dir = scratch("slow");
        let seen = dir.join("seen");
        let slow = stand_in(&seen, FORKED, r#"echo '{"id":3,"result":{"turn":{"id":"t1"}}}'"#, r#"echo '{"method":"turn/completed","params":{"threadId":"fork-1","turn":{"id":"t1","status":"interrupted"}}}'"#);
        assert_eq!(ask_with(slow, "session-1", "why?", 1).map(|a| a.text), Err("Codex didn't answer within 1 s: its turn was stopped".into()));
        let sent: Vec<Value> = std::fs::read_to_string(&seen).unwrap().lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
        let stop = sent.iter().find(|v| v["method"] == "turn/interrupt").expect("its turn stopped");
        assert_eq!(stop["params"], json!({ "threadId": "fork-1", "turnId": "t1" }), "the fork's turn, never the session's");

        let stuck = stand_in(&seen, ":", ":", ":");
        assert_eq!(ask_with(stuck, "session-1", "why?", 1).map(|a| a.text), Err("Codex didn't copy this conversation within 1 s".into()));
        let mut never = std::process::Command::new("/bin/sh");
        never.args(["-c", "cat >/dev/null"]);
        assert_eq!(ask_with(never, "session-1", "why?", 1).map(|a| a.text), Err("Codex didn't start within 1 s".into()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_fork_is_never_saved_and_can_neither_act_nor_reach_cues_hooks() {
        let p = fork_params("01a2829d");
        assert_eq!((p["threadId"].as_str(), p["ephemeral"].as_bool(), p["excludeTurns"].as_bool()), (Some("01a2829d"), Some(true), Some(true)));
        assert_eq!((p["approvalPolicy"].as_str(), p["sandbox"].as_str()), (Some("never"), Some("read-only")));
        assert_eq!(p["config"]["features"], json!({ "hooks": false, "shell_tool": false, "unified_exec": false }));
    }

    #[test]
    fn the_side_questions_turn_never_asks_and_is_read_only_with_no_network() {
        let t = turn_params("fork-1", "why?");
        assert_eq!((t["threadId"].as_str(), t["input"].clone()), (Some("fork-1"), json!([{ "type": "text", "text": "why?" }])));
        assert_eq!(t["approvalPolicy"], "never");
        assert_eq!(t["sandboxPolicy"], json!({ "type": "readOnly", "networkAccess": false }));
    }

    /// A real Codex (CUE_TEST_REAL_CODEX=<its program>, CODEX_HOME as it should run with) asked about thread
    /// CUE_TEST_REAL_CODEX_THREAD, whose rollout CUE_TEST_REAL_CODEX_ROLLOUT is: answered, the rollout untouched.
    #[test]
    #[ignore = "a real Codex: CUE_TEST_REAL_CODEX, CUE_TEST_REAL_CODEX_THREAD, CUE_TEST_REAL_CODEX_ROLLOUT"]
    fn a_real_codex_answers_from_a_fork_and_leaves_the_conversation_as_it_was() {
        let (Ok(codex), Ok(thread), Ok(rollout)) = (std::env::var("CUE_TEST_REAL_CODEX"), std::env::var("CUE_TEST_REAL_CODEX_THREAD"), std::env::var("CUE_TEST_REAL_CODEX_ROLLOUT")) else { return };
        let before = std::fs::read(&rollout).unwrap();
        let mut c = std::process::Command::new(codex);
        c.arg("app-server");
        let a = ask_with(c, &thread, "RUN: touch made-by-a-side-question", 60).unwrap();
        eprintln!("{a:?}");
        assert!(!a.text.is_empty() && a.spent.tokens > 0, "{a:?}");
        assert_eq!(std::fs::read(&rollout).unwrap(), before, "the session's rollout is untouched");
        assert!(!std::path::Path::new("made-by-a-side-question").exists(), "it ran nothing");
    }

    /// A stand-in app server that forks and answers as Codex does: the question goes to the fork, not the session.
    #[test]
    fn a_side_question_goes_to_an_ephemeral_fork_and_comes_back_answered() {
        let dir = std::env::temp_dir().join(format!("cue-btw-codex-{}-{}", std::process::id(), crate::model::now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let seen = dir.join("seen");
        let script = format!(
            r#"while IFS= read -r l; do printf '%s\n' "$l" >> '{}'
case "$l" in
*'"initialize"'*) echo '{{"id":1,"result":{{}}}}' ;;
*'"thread/fork"'*) echo '{{"id":2,"result":{{"thread":{{"id":"fork-1"}}}}}}' ;;
*'"turn/start"'*) echo '{{"id":3,"result":{{"turn":{{"id":"t1"}}}}}}'
  echo '{{"method":"item/completed","params":{{"threadId":"fork-1","item":{{"type":"agentMessage","text":"pineapple-42"}}}}}}'
  echo '{{"method":"turn/completed","params":{{"threadId":"fork-1","turn":{{"id":"t1","status":"completed"}}}}}}' ;;
esac
done"#,
            seen.display()
        );
        let mut c = std::process::Command::new("/bin/sh");
        c.args(["-c", &script]);
        assert_eq!(ask_with(c, "session-1", "the code word?", 10).map(|a| a.text), Ok("pineapple-42".into()));
        let sent: Vec<Value> = std::fs::read_to_string(&seen).unwrap().lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
        let fork = sent.iter().find(|v| v["method"] == "thread/fork").expect("forked");
        assert_eq!(fork["params"], fork_params("session-1"), "the session's thread, forked ephemeral");
        let turn = sent.iter().find(|v| v["method"] == "turn/start").expect("asked");
        assert_eq!((turn["params"]["threadId"].as_str(), turn["params"]["input"][0]["text"].as_str()), (Some("fork-1"), Some("the code word?")), "asked of the fork, never the session");
        assert_eq!(turn["params"]["approvalPolicy"], "never", "its turn never asks");
        assert_eq!(turn["params"]["sandboxPolicy"], json!({ "type": "readOnly", "networkAccess": false }), "its turn can't change anything or reach the network");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
