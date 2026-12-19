//! "By the way" always comes back with an answer or a plain reason, never nothing (#1745), in a Claude Code, Pi or
//! Codex session, busy or idle: a reply with no words in it, an agent that ran out of time, or one that stopped
//! without saying why each says so. The agent is a stand-in (btw_stand.rs) playing what the real one writes; the
//! window's ask and Cue's reading of the reply are the real ones.

use crate::btw::ask_session;
use crate::btw::stand::{plays, Plays};
use crate::testing::World;

fn wrote(stdout: &str, stderr: &str, too_long: Option<u64>) -> Plays {
    Plays::Wrote { stdout: stdout.into(), stderr: stderr.into(), too_long }
}

/// A Codex app server: forks the thread, starts the turn, then runs `then` (shell lines writing what Codex says).
fn app_server(then: &str, secs: u64) -> Plays {
    let script = [
        "while IFS= read -r l; do case \"$l\" in\n",
        r#"*'"initialize"'*) echo '{"id":1,"result":{}}' ;;"#,
        "\n",
        r#"*'"thread/fork"'*) echo '{"id":2,"result":{"thread":{"id":"fork-1"}}}' ;;"#,
        "\n",
        r#"*'"turn/start"'*) echo '{"id":3,"result":{"turn":{"id":"t1"}}}'; "#,
        then,
        " ;;\nesac\ndone",
    ]
    .concat();
    Plays::AppServer { script, secs }
}

const CODEX_SAID_NOTHING: &str = r#"echo '{"method":"turn/completed","params":{"threadId":"fork-1","turn":{"id":"t1","status":"completed"}}}'"#;

#[test]
fn a_claude_code_reply_with_no_words_or_that_ran_out_of_time_says_why() {
    let w = World::new();
    let s = w.session("btw-claude1");
    s.prompt("tidy the footer");
    plays("btw-claude1", wrote(r#"{"type":"result","subtype":"success","result":"","is_error":false}"#, "", None));
    assert_eq!(ask_session(w.hub(), "btw-claude1", "why?"), Err("Claude Code gave no answer".into()), "busy, blank reply");
    s.stop("Tidied.");
    plays("btw-claude1", wrote("", "", Some(180)));
    assert_eq!(ask_session(w.hub(), "btw-claude1", "why?"), Err("Claude Code didn't answer within 180 s, so Cue stopped it".into()), "idle, out of time");
    plays("btw-claude1", wrote("", "", None));
    assert_eq!(ask_session(w.hub(), "btw-claude1", "why?"), Err("Claude Code stopped without an answer".into()));
    plays("btw-claude1", wrote(r#"{"type":"result","result":"Because of the grid.","is_error":false}"#, "", None));
    assert_eq!(ask_session(w.hub(), "btw-claude1", "why?"), Ok("Because of the grid.".into()));
}

#[test]
fn a_pi_reply_with_no_words_or_that_ran_out_of_time_says_why() {
    let w = World::new();
    let s = w.session("btw-pi1").pi();
    s.prompt("tidy the footer");
    let blank = r#"{"type":"agent_end","messages":[{"role":"assistant","content":[{"type":"thinking","thinking":"hm"}],"stopReason":"stop"}]}"#;
    plays("btw-pi1", wrote(blank, "", None));
    assert_eq!(ask_session(w.hub(), "btw-pi1", "why?"), Err("Pi gave no answer".into()), "busy, only thinking");
    s.stop("Tidied.");
    plays("btw-pi1", wrote("", "", Some(180)));
    assert_eq!(ask_session(w.hub(), "btw-pi1", "why?"), Err("Pi didn't answer within 180 s, so Cue stopped it".into()), "idle, out of time");
    let expired = r#"{"type":"agent_end","messages":[{"role":"assistant","content":[],"stopReason":"error","errorMessage":"Your authentication token has expired. Please try refreshing it."}]}"#;
    plays("btw-pi1", wrote(expired, "", None));
    assert_eq!(ask_session(w.hub(), "btw-pi1", "why?"), Err("Your authentication token has expired. Please try refreshing it.".into()));
}

#[test]
fn a_codex_reply_with_no_words_or_that_ran_out_of_time_says_why() {
    let w = World::new();
    let s = w.session("btw-codex1").codex();
    s.prompt("tidy the footer");
    plays("btw-codex1", app_server(CODEX_SAID_NOTHING, 10));
    assert_eq!(ask_session(w.hub(), "btw-codex1", "why?"), Err("Codex gave no answer".into()), "busy, said nothing");
    s.stop("Tidied.");
    plays("btw-codex1", app_server(":", 1));
    assert_eq!(ask_session(w.hub(), "btw-codex1", "why?"), Err("Codex didn't answer within 1 s: its turn was stopped".into()), "idle, out of time");
    let said = r#"echo '{"method":"item/completed","params":{"threadId":"fork-1","item":{"type":"agentMessage","text":"Because of the grid."}}}'; "#;
    plays("btw-codex1", app_server(&format!("{said}{CODEX_SAID_NOTHING}"), 10));
    assert_eq!(ask_session(w.hub(), "btw-codex1", "why?"), Ok("Because of the grid.".into()));
}

#[test]
fn a_session_cue_no_longer_has_says_so() {
    let w = World::new();
    assert_eq!(ask_session(w.hub(), "btw-none", "why?"), Err("that session is gone".into()));
}
