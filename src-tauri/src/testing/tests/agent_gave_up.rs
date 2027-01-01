//! Terminal sessions that stopped trying or ran out of usage while Cue heard nothing more (#2050, from #2045's probes):
//! a Claude retry whose next try never came, a Claude usage limit whose hook never reached Cue, a Codex turn whose log
//! ended on an error with no Stop hook. None stays shown as busy.

use crate::testing::World;
use serde_json::{json, Value};

const MIN: u64 = 60_000;

fn api_error(attempt: u64, max: u64, in_ms: u64, msg: &str, network: bool) -> Value {
    json!({ "type": "system", "subtype": "api_error", "level": "error", "isSidechain": false, "retryAttempt": attempt, "maxRetries": max, "retryInMs": in_ms,
        "error": { "message": msg, "formatted": msg, "connection": if network { json!({"code": "ECONNRESET"}) } else { Value::Null }, "isNetworkDown": network } })
}

fn api_error_reply(kind: &str, text: &str) -> Value {
    json!({ "type": "assistant", "isApiErrorMessage": true, "error": kind, "message": { "model": "<synthetic>", "role": "assistant", "content": [{ "type": "text", "text": text }] } })
}

fn rec(w: &World, sid: &str) -> crate::sessions::Session {
    w.hub().session_record(sid).unwrap()
}

fn pass(w: &World, ms: u64, usage: bool) {
    w.advance(ms);
    w.tick(usage);
}

#[test]
fn a_claude_retry_whose_next_try_never_came_isnt_shown_as_trying() {
    let w = World::new();
    let a = w.session("a");
    a.prompt("go");
    a.transcript().prompt("go");
    pass(&w, 2000, true);
    a.transcript().entry(api_error(10, 10, 30_000, "Overloaded", false));
    pass(&w, 1000, true);
    assert!(rec(&w, "a").retry.is_some());
    // Its next try was due 30s on; nothing for 12 minutes: Claude Code isn't trying any more.
    for _ in 0..6 {
        pass(&w, MIN, true);
    }
    let s = rec(&w, "a");
    assert!(s.waits_for_link() && s.doing == "Claude is overloaded", "no try of its own shown, and Cue sends it on (#2126): {:?}", s.doing);
    for _ in 0..3 {
        pass(&w, MIN, true);
    }
    assert_eq!(w.terminal.typed("a"), [crate::sessions::no_link::CARRY_ON]);
}

#[test]
fn a_claude_limit_whose_hook_never_came_is_out_of_usage_within_seconds() {
    let w = World::new();
    let a = w.session("a");
    a.prompt("go");
    a.transcript().prompt("go");
    pass(&w, 2000, false);
    a.transcript().entry(api_error_reply("rate_limit", "You've hit your session limit · resets 4:10am (America/Los_Angeles)"));
    pass(&w, 1000, false);
    pass(&w, 9000, true);
    assert_eq!(rec(&w, "a").state, "limited", "10s after the limit line, the usage tick ran");
}

#[test]
fn a_codex_terminal_turn_ending_on_an_error_isnt_working() {
    let w = World::new();
    let c = w.session("c").codex();
    c.prompt("go");
    c.transcript().entry(json!({ "type": "event_msg", "payload": { "type": "user_message", "message": "go" } }));
    pass(&w, 2000, true);
    c.transcript().entry(json!({ "type": "event_msg", "payload": { "type": "error", "message": "You've hit your usage limit. Try again at 3:05 PM." } }));
    for _ in 0..7 {
        pass(&w, MIN, true);
    }
    let s = rec(&w, "c");
    assert_ne!(s.state, "working", "its log ended on an error 7 min ago (no Stop hook came): {:?}", s.doing);
}
