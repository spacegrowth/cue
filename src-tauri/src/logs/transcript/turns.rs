//! When a session's turn ended, was interrupted or finished compacting, by its transcript, and what
//! the agent wrote in it.

use super::{content_blocks, harness_text, is_stop_hook, lines, opens_a_turn, peer_text, read_from, stamp, yours_mid_turn};
use crate::model::TurnPart;
use serde_json::Value;

/// A turn that was interrupted (Esc: "[Request interrupted by user]") with nothing since: Claude Code
/// sends no Stop for that, so the session would look busy while it waits at "What should Claude do
/// instead?". Returns when. Codex's rollout marks it its own way (`codex_interrupted_at`).
pub fn interrupted_at(path: &str) -> Option<u64> {
    let len = std::fs::metadata(path).ok()?.len();
    let text = read_from(path, len.saturating_sub(64 * 1024))?;
    if crate::logs::steps::harness_of(path) == "codex" {
        return codex_interrupted_at(&text);
    }
    if crate::logs::steps::harness_of(path) == "pi" {
        return pi_interrupted_at(&text);
    }
    let mut at = None;
    for e in lines(&text) {
        if !matches!(e.get("type").and_then(Value::as_str), Some("user" | "assistant")) || e.get("isSidechain").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        let said = content_blocks(&e).iter().any(|b| b.get("text").and_then(Value::as_str).is_some_and(|t| t.starts_with("[Request interrupted by user")));
        at = (e.get("type").and_then(Value::as_str) == Some("user") && said).then(|| stamp(&e)).filter(|t| *t > 0);
    }
    at
}

/// A Codex turn stopped by Esc: Codex writes a `turn_aborted` event (reason "interrupted"), and runs no Stop hook for
/// it. Until a turn starts again (its `task_started`, your next message). Another reason (a turn replaced by the next)
/// isn't a wait for you.
fn codex_interrupted_at(text: &str) -> Option<u64> {
    let mut at = None;
    for e in lines(text).filter(|e| e.get("type").and_then(Value::as_str) == Some("event_msg")) {
        let p = e.get("payload").unwrap_or(&Value::Null);
        match p.get("type").and_then(Value::as_str) {
            Some("turn_aborted") => at = (p.get("reason").and_then(Value::as_str) == Some("interrupted")).then(|| stamp(&e)).filter(|t| *t > 0),
            Some("task_started" | "user_message") => at = None,
            Some("item_completed") if p.pointer("/item/type").and_then(Value::as_str) == Some("UserMessage") => at = None,
            _ => {}
        }
    }
    at
}

/// A Pi turn stopped by Esc: Pi ends the reply it cut off as "aborted" (an older Pi: as an error saying so), and its
/// extension says the turn ended as any other. Until your next message.
fn pi_interrupted_at(text: &str) -> Option<u64> {
    let mut at = None;
    for e in lines(text).filter(|e| e.get("type").and_then(Value::as_str) == Some("message")) {
        let m = e.get("message").unwrap_or(&Value::Null);
        match m.get("role").and_then(Value::as_str) {
            Some("user") => at = None,
            Some("assistant") => {
                let why = m.get("errorMessage").and_then(Value::as_str).unwrap_or("");
                let aborted = match m.get("stopReason").and_then(Value::as_str) {
                    Some("aborted") => true,
                    Some("error") => why.contains("aborted"),
                    _ => false,
                };
                at = aborted.then(|| stamp(&e)).filter(|t| *t > 0);
            }
            _ => {}
        }
    }
    at
}

/// Whether its log ends mid-turn: its last entry of the conversation (not a helper's) is a tool call of the agent's
/// or something it hasn't answered yet (a tool's result, a message), and not an interrupt. A turn that ended has the
/// agent's words last. For a session picked up again after Cue restarted (#291): a host that couldn't replay what it
/// read meanwhile mustn't make one at work look stopped.
pub fn mid_turn(path: &str) -> bool {
    let Some(len) = std::fs::metadata(path).ok().map(|m| m.len()) else { return false };
    let Some(text) = read_from(path, len.saturating_sub(64 * 1024)) else { return false };
    let mut last = None;
    for e in lines(&text) {
        if matches!(e.get("type").and_then(Value::as_str), Some("user" | "assistant")) && e.get("isSidechain").and_then(Value::as_bool) != Some(true) {
            last = Some(e);
        }
    }
    let Some(e) = last else { return false };
    let blocks = content_blocks(&e);
    match e.get("type").and_then(Value::as_str) {
        Some("assistant") => blocks.iter().any(|b| b.get("type").and_then(Value::as_str) == Some("tool_use")),
        _ => !blocks.iter().any(|b| b.get("text").and_then(Value::as_str).is_some_and(|t| t.starts_with("[Request interrupted by user"))),
    }
}

/// Whether a compaction started at `since_ms` has finished: Claude Code writes the command, then (when the
/// summary is done, or it couldn't compact) a `<local-command-stdout>` / `-stderr` entry after it. One it
/// started itself (context full) has no command: its `compact_boundary` marks the end.
#[cfg(test)]
pub fn compact_finished(path: &str, since_ms: u64) -> bool {
    compact_outcome(path, since_ms).is_some()
}

/// How a compaction started at `since_ms` ended (compact_finished): Some(true) compacted, Some(false) it couldn't
/// (an error after the command: "Error during compaction", the context too long to summarize); None: not yet.
pub fn compact_outcome(path: &str, since_ms: u64) -> Option<bool> {
    let text = std::fs::metadata(path).ok().and_then(|m| read_from(path, m.len().saturating_sub(256 * 1024)))?;
    let mut typed = false;
    for e in lines(&text) {
        if stamp(&e) + 2000 < since_ms {
            continue;
        }
        match e.get("type").and_then(Value::as_str) {
            Some("system") if e.get("subtype").and_then(Value::as_str) == Some("compact_boundary") => return Some(true),
            Some("user") => {}
            _ => continue,
        }
        let said = content_blocks(&e).iter().filter_map(|b| b.get("text").and_then(Value::as_str).map(String::from)).collect::<String>();
        if said.contains("<command-name>/compact</command-name>") {
            typed = true;
        } else if typed && said.contains("<local-command-stderr>") {
            return Some(false);
        } else if typed && said.contains("<local-command-stdout>") {
            return Some(!said.contains("Error during compaction"));
        }
    }
    None
}

/// A command you ran in Claude Code itself (/login, /model, /resume…) or a note it adds (isMeta): written
/// as "user" entries, but no turn: the agent isn't working on anything because of them.
fn local_command(e: &Value) -> bool {
    if e.get("isMeta").and_then(Value::as_bool) == Some(true) {
        return true;
    }
    let text = match e.pointer("/message/content") {
        Some(Value::String(t)) => t.clone(),
        Some(Value::Array(blocks)) => blocks.iter().filter_map(|b| b.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join(""),
        _ => return false,
    };
    let t = text.trim_start();
    ["<command-name>", "<local-command-stdout>", "<local-command-stderr>", "<local-command-caveat>"].iter().any(|tag| t.starts_with(tag))
}

/// A turn that has ended, by the transcript: Claude Code writes a `turn_duration` entry once a turn is
/// really over (after its Stop hooks, and not when one sends it back to work). Returns when, and the
/// turn's last text reply, if nothing has happened since. Catches a Stop hook that never reached Cue
/// (Cue was restarting at that moment).
pub fn turn_ended(path: &str) -> Option<(u64, String)> {
    turn_ended_parts(path).map(|(at, reply, _)| (at, reply))
}

/// The same, with everything the agent wrote in that turn as parts, `hooked` once a Stop hook sent it
/// back to work (as the Stop hook reports it): so a turn Cue learns of from the transcript alone (after a
/// restart, or a Stop that never reached it) folds the hook's follow-up the same way.
pub fn turn_ended_parts(path: &str) -> Option<(u64, String, Vec<TurnPart>)> {
    let len = std::fs::metadata(path).ok()?.len();
    let text = read_from(path, len.saturating_sub(256 * 1024))?;
    let (mut ended, mut reply, mut last_reply) = (None, String::new(), String::new());
    let (mut parts, mut last_parts, mut hooked): (Vec<TurnPart>, Vec<TurnPart>, bool) = (vec![], vec![], false);
    for e in lines(&text) {
        match e.get("type").and_then(Value::as_str) {
            Some("system") if e.get("subtype").and_then(Value::as_str) == Some("turn_duration") => {
                ended = Some(stamp(&e));
                last_reply = reply.clone();
                last_parts = parts.clone();
            }
            // A Stop hook sent it back to work (a meta entry, as a command's is): what follows is its follow-up.
            Some("user") if is_stop_hook(&e) => {
                ended = None;
                hooked = true;
            }
            Some("attachment") if yours_mid_turn(&e) => hooked = false,
            // A command you ran in Claude Code since (/login, /model…) starts no turn: still ended.
            Some("user") if local_command(&e) => {}
            Some("user" | "assistant") if e.get("isSidechain").and_then(Value::as_bool) != Some(true) => {
                ended = None; // a new turn (or more of this one) since
                if e.get("type").and_then(Value::as_str) == Some("assistant") {
                    for t in content_blocks(&e).iter().filter_map(|b| (b.get("type").and_then(Value::as_str) == Some("text")).then(|| b.get("text").and_then(Value::as_str).unwrap_or(""))).filter(|t| !t.trim().is_empty()) {
                        reply = t.to_string();
                        parts.push(TurnPart { text: t.trim().to_string(), hooked });
                    }
                } else {
                    let blocks = content_blocks(&e);
                    if blocks.iter().any(|b| b.get("type").and_then(Value::as_str) == Some("tool_result")) {
                        continue;
                    }
                    let t: String = blocks.iter().filter_map(|b| b.get("text").and_then(Value::as_str)).collect();
                    if peer_text(&t) {
                        // A teammate's message: not a turn of yours, the parts so far stay as they are.
                    } else if harness_text(&t) {
                        hooked = false;
                    } else if opens_a_turn(&t) {
                        parts.clear(); // your next prompt: a new turn
                        hooked = false;
                    }
                }
            }
            _ => {}
        }
    }
    ended.filter(|t| *t > 0).map(|t| (t, last_reply, last_parts))
}

/// A reply that is over, by its log (`reply_over`).
pub struct ReplyOver {
    pub at_ms: u64,
    pub reply: String,
    pub parts: Vec<TurnPart>,
    /// Its Stop hooks ran after it, and none sent it back to work.
    pub hooks_ran: bool,
}

/// The reply a log ends on, when its turn is over: it says `end_turn`, and nothing of the conversation came after, no
/// message queued for it either. For a session run without a terminal (Cue's), which writes no `turn_duration`
/// (`turn_ended_parts`). Its Stop hooks may still be running: `hooks_ran` says when they're known to be done.
pub fn reply_over(path: &str) -> Option<ReplyOver> {
    let len = std::fs::metadata(path).ok()?.len();
    let text = read_from(path, len.saturating_sub(256 * 1024))?;
    if crate::logs::steps::harness_of(path) == "codex" {
        return codex_reply_over(&text);
    }
    let (mut over, mut queued): (Option<(u64, bool)>, usize) = (None, 0);
    let (mut reply, mut parts, mut hooked): (String, Vec<TurnPart>, bool) = (String::new(), vec![], false);
    for e in lines(&text).into_iter().filter(|e| e.get("isSidechain").and_then(Value::as_bool) != Some(true)) {
        let field = |k: &str| e.get(k).and_then(Value::as_str).unwrap_or("");
        match field("type") {
            "queue-operation" => match field("operation") {
                "enqueue" => queued += 1,
                "popAll" => queued = 0,
                _ => queued = queued.saturating_sub(1),
            },
            "system" if field("subtype") == "stop_hook_summary" => over = over.map(|(at, _)| (at, true)),
            "assistant" => {
                over = (e.pointer("/message/stop_reason").and_then(Value::as_str) == Some("end_turn")).then(|| (stamp(&e), false));
                for t in content_blocks(&e).iter().filter(|b| b.get("type").and_then(Value::as_str) == Some("text")).filter_map(|b| b.get("text").and_then(Value::as_str)).filter(|t| !t.trim().is_empty()) {
                    reply = t.to_string();
                    parts.push(TurnPart { text: t.trim().to_string(), hooked });
                }
            }
            "user" => {
                over = None;
                let said: String = content_blocks(&e).iter().filter_map(|b| b.get("text").and_then(Value::as_str)).collect();
                if is_stop_hook(&e) {
                    hooked = true;
                } else if opens_a_turn(&said) && !peer_text(&said) && !harness_text(&said) {
                    (parts, hooked, reply) = (vec![], false, String::new());
                }
            }
            _ => {}
        }
    }
    let (at_ms, hooks_ran) = over.filter(|(at, _)| *at > 0 && queued == 0)?;
    Some(ReplyOver { at_ms, reply, parts, hooks_ran })
}

/// The same from a Codex rollout: its `task_complete`, with its last words, and no turn since.
fn codex_reply_over(text: &str) -> Option<ReplyOver> {
    let mut over = None;
    for e in lines(text).filter(|e| e.get("type").and_then(Value::as_str) == Some("event_msg")) {
        let p = e.get("payload").unwrap_or(&Value::Null);
        match p.get("type").and_then(Value::as_str) {
            Some("task_complete") => {
                let reply = p.get("last_agent_message").and_then(Value::as_str).unwrap_or_default().to_string();
                over = Some(ReplyOver { at_ms: stamp(&e), parts: vec![TurnPart { text: reply.trim().to_string(), hooked: false }], reply, hooks_ran: true });
            }
            Some("task_started" | "user_message") => over = None,
            _ => {}
        }
    }
    over
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_codex_turn_is_over_at_its_task_complete_until_the_next_one_starts() {
        let line = |s: u32, what: &str| format!("{{\"timestamp\":\"2026-12-14T10:00:{s:02}.000Z\",\"type\":\"event_msg\",\"payload\":{{\"type\":\"{what}\",\"last_agent_message\":\"Fixed.\"}}}}\n");
        let mut log = line(1, "task_started");
        assert!(codex_reply_over(&log).is_none());
        log += &line(2, "task_complete");
        assert_eq!(codex_reply_over(&log).map(|o| (o.reply, o.hooks_ran)), Some(("Fixed.".into(), true)));
        log += &line(3, "task_started");
        assert!(codex_reply_over(&log).is_none());
    }
}
