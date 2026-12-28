//! What a working session is doing right now, in plain words: Claude Code's from its transcript,
//! Codex's from its rollout log.

use super::{content_blocks, cut, lines, read_from, stamp};
use serde_json::Value;

/// Its whole reply is written and its turn's end hasn't come yet (its Stop hooks run, or the end was missed).
pub const REPLY_WRITTEN: &str = "Reply written, its turn is closing";

/// What a working Claude Code session is doing right now, from the newest entry of this turn in its
/// transcript, and since when: a tool running ("Running: cargo test", "Editing app.js"), "Thinking…"
/// (a tool or a piece of its text just finished, or it's reasoning), or REPLY_WRITTEN. Never "Writing": a line is
/// logged once it's whole, so its text there is already written (#2038; what it's writing now is said by a hosted
/// session's live stream, hub/doing.rs). "" when nothing of this turn follows your message or a compaction: what it
/// did before then is over. Never the words themselves: a line it wrote ("It works live") reads like a status, not an
/// activity. A Pi log is read the same, its entries put in Claude Code's shape.
pub fn activity(path: &str) -> Option<(String, u64)> {
    let len = std::fs::metadata(path).ok()?.len();
    let text = read_from(path, len.saturating_sub(256 * 1024))?;
    let entries = crate::logs::steps::shaped_lines(path, &text);
    // A note Claude Code gave it since (a Stop hook sending it back to work): its reply before it wasn't its last.
    let mut sent_on = false;
    for e in entries.iter().rev() {
        let kind = e.get("type").and_then(Value::as_str);
        // A subagent's own lines (inline, in older logs): not this session's, and its prompt isn't yours.
        if e.get("isSidechain").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        // Only this turn: stop at your prompt (not at a tool's result or a meta note).
        let tool_result = content_blocks(e).iter().any(|b| b.get("type").and_then(Value::as_str) == Some("tool_result"));
        let compacted = e.get("subtype").and_then(Value::as_str) == Some("compact_boundary");
        if compacted || kind == Some("user") && !tool_result && e.get("isMeta").and_then(Value::as_bool) != Some(true) {
            return Some((String::new(), stamp(e)));
        }
        sent_on |= kind == Some("user") && !tool_result;
        if kind == Some("user") && tool_result {
            return Some(("Thinking…".into(), stamp(e))); // a step just finished: it's working out the next
        }
        if kind != Some("assistant") {
            continue;
        }
        let blocks = content_blocks(e);
        if let Some(b) = blocks.iter().rev().find(|b| b.get("type").and_then(Value::as_str) == Some("tool_use")) {
            return Some((describe_tool(b), stamp(e)));
        }
        match blocks.last().and_then(|b| b.get("type")).and_then(Value::as_str) {
            Some("text") if !sent_on && e.pointer("/message/stop_reason").and_then(Value::as_str) == Some("end_turn") => return Some((REPLY_WRITTEN.into(), stamp(e))),
            Some("text") => return Some(("Thinking…".into(), stamp(e))),
            Some("thinking" | "redacted_thinking") => return Some(("Thinking…".into(), stamp(e))),
            _ => {}
        }
    }
    None
}

/// When a Claude Code or Pi session last changed a file this turn (#1756): its newest Edit or Write, from the same
/// end of its transcript. An edit is done in well under a second, so `activity` almost never catches one as it runs.
pub fn edited_at(path: &str) -> Option<u64> {
    let len = std::fs::metadata(path).ok()?.len();
    let text = read_from(path, len.saturating_sub(256 * 1024))?;
    edited_in(&crate::logs::steps::shaped_lines(path, &text))
}

fn edited_in(entries: &[Value]) -> Option<u64> {
    for e in entries.iter().rev() {
        if e.get("isSidechain").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        let kind = e.get("type").and_then(Value::as_str);
        let blocks = content_blocks(e);
        let tool_result = blocks.iter().any(|b| b.get("type").and_then(Value::as_str) == Some("tool_result"));
        if kind == Some("user") && !tool_result && e.get("isMeta").and_then(Value::as_bool) != Some(true) {
            return None; // this turn only
        }
        let edits = |b: &&Value| {
            let name = b.get("name").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();
            b.get("type").and_then(Value::as_str) == Some("tool_use") && ["edit", "multiedit", "write", "notebookedit"].contains(&name.as_str())
        };
        if kind == Some("assistant") && blocks.iter().any(|b| edits(&b)) {
            return Some(stamp(e)).filter(|at| *at > 0);
        }
    }
    None
}

/// What a working session is doing now in its own plain words (#1350), read from this turn's newest entries
/// without asking it anything: the description of its latest step that has one ("Run the sending tests"), or the
/// last sentence it wrote ("Now wiring the receipts into the chat bubble"), whichever is newer. Steps with no words
/// of their own (an edit, a read) keep the words before them. None before it has said anything this turn.
pub fn gist_of(harness: &str, path: &str) -> Option<String> {
    let len = std::fs::metadata(path).ok()?.len();
    let text = read_from(path, len.saturating_sub(256 * 1024))?;
    match harness {
        "codex" => codex_gist(&lines(&text).collect::<Vec<_>>()),
        // A Pi log's entries in Claude Code's shape.
        _ => claude_gist(&crate::logs::steps::shaped_lines(path, &text)),
    }
}

fn claude_gist(entries: &[Value]) -> Option<String> {
    for e in entries.iter().rev() {
        if e.get("isSidechain").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        let kind = e.get("type").and_then(Value::as_str);
        let blocks = content_blocks(e);
        let tool_result = blocks.iter().any(|b| b.get("type").and_then(Value::as_str) == Some("tool_result"));
        if kind == Some("user") && !tool_result && e.get("isMeta").and_then(Value::as_bool) != Some(true) {
            return None; // this turn only
        }
        if kind != Some("assistant") {
            continue;
        }
        for b in blocks.iter().rev() {
            let said = match b.get("type").and_then(Value::as_str) {
                Some("tool_use") => b.pointer("/input/description").and_then(Value::as_str).map(plain_said),
                Some("text") => b.get("text").and_then(Value::as_str).map(last_sentence),
                _ => None,
            };
            if let Some(s) = said.filter(|s| !s.is_empty()) {
                return Some(s);
            }
        }
    }
    None
}

fn codex_gist(entries: &[Value]) -> Option<String> {
    for e in entries.iter().rev() {
        let p = e.get("payload").cloned().unwrap_or(Value::Null);
        let ptype = p.get("type").and_then(Value::as_str).unwrap_or("");
        match e.get("type").and_then(Value::as_str) {
            Some("event_msg") if ptype == "user_message" || ptype == "task_started" => return None,
            Some("response_item") if ptype == "message" && p.get("role").and_then(Value::as_str) == Some("assistant") => {
                let text: Vec<&str> = p.get("content").and_then(Value::as_array).map(|c| c.iter().filter_map(|b| b.get("text").and_then(Value::as_str)).collect()).unwrap_or_default();
                let s = last_sentence(&text.join("\n"));
                if !s.is_empty() {
                    return Some(s);
                }
            }
            _ => {}
        }
    }
    None
}

/// One line of its words, plain: no markdown marks, one space between words, short, no full stop or colon at its end.
fn plain_said(s: &str) -> String {
    let s: String = s.chars().filter(|c| !matches!(c, '`' | '*' | '#')).collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let s = s.trim_end_matches(['.', ':', '…', ',', ';']).trim().to_string();
    cut(&s, 110)
}

/// The last sentence of text it wrote: what it says it's about to do is at the end ("…so I'll add the test next.").
/// A last sentence of a word or two ("Done.") takes the line it ends.
fn last_sentence(text: &str) -> String {
    let line = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("```") && !l.starts_with('|')).last().unwrap_or("");
    let line = line.trim_start_matches(['-', '*', '>', ' ']);
    let body = line.trim_end_matches(['.', '!', '?', ':', ' ']);
    let start = body.rmatch_indices(['.', '!', '?']).find(|(i, _)| body[i + 1..].starts_with(' ')).map(|(i, _)| i + 1).unwrap_or(0);
    let last = body[start..].trim();
    plain_said(if last.split_whitespace().count() < 3 { line } else { last })
}

/// The same for any agent Cue reads a log for: Claude Code's transcript, or Codex's rollout log.
pub fn activity_of(harness: &str, path: &str) -> Option<(String, u64)> {
    match harness {
        "codex" => codex_activity(path),
        _ => activity(path),
    }
}

/// A working Codex session's latest step in this turn, from its rollout log
/// (~/.codex/sessions/…/rollout-*.jsonl): the command or patch it's running, or its last words.
fn codex_activity(path: &str) -> Option<(String, u64)> {
    let len = std::fs::metadata(path).ok()?.len();
    let text = read_from(path, len.saturating_sub(256 * 1024))?;
    let entries: Vec<Value> = lines(&text).collect();
    for e in entries.iter().rev() {
        let p = e.get("payload").cloned().unwrap_or(Value::Null);
        let ptype = p.get("type").and_then(Value::as_str).unwrap_or("");
        match e.get("type").and_then(Value::as_str) {
            // This turn only: it starts at your message.
            Some("event_msg") if ptype == "user_message" || ptype == "task_started" => return Some((String::new(), stamp(e))),
            Some("event_msg") if ptype == "task_complete" => return Some((REPLY_WRITTEN.into(), stamp(e))),
            Some("response_item") => match ptype {
                "function_call" => {
                    let args = p.get("arguments").and_then(Value::as_str).and_then(|a| serde_json::from_str::<Value>(a).ok()).unwrap_or(Value::Null);
                    return Some((describe_codex(p.get("name").and_then(Value::as_str).unwrap_or(""), &args, ""), stamp(e)));
                }
                "custom_tool_call" => {
                    return Some((describe_codex(p.get("name").and_then(Value::as_str).unwrap_or(""), &Value::Null, p.get("input").and_then(Value::as_str).unwrap_or("")), stamp(e)));
                }
                "function_call_output" | "custom_tool_call_output" | "reasoning" => return Some(("Thinking…".into(), stamp(e))),
                // Logged once whole: written, not being written.
                "message" if p.get("role").and_then(Value::as_str) == Some("assistant") => return Some(("Thinking…".into(), stamp(e))),
                _ => {}
            },
            _ => {}
        }
    }
    None
}

/// A Codex tool call in plain words.
fn describe_codex(name: &str, args: &Value, raw: &str) -> String {
    match name {
        "exec_command" | "shell" | "local_shell" | "container.exec" => {
            // `cmd` is a string; `command` an argv, often ["bash", "-lc", "<script>"].
            let cmd = args.get("cmd").and_then(Value::as_str).map(String::from).or_else(|| {
                let argv: Vec<&str> = args.get("command")?.as_array()?.iter().filter_map(Value::as_str).collect();
                Some(if argv.len() >= 3 && argv[1] == "-lc" { argv[2].to_string() } else { argv.join(" ") })
            });
            let first = cmd.unwrap_or_default().lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").to_string();
            format!("Running: {}", cut(&first, 90))
        }
        "apply_patch" => {
            let file = raw.lines().find_map(|l| ["*** Update File: ", "*** Add File: ", "*** Delete File: "].iter().find_map(|p| l.strip_prefix(p)));
            match file {
                Some(f) => format!("Editing {}", f.trim().rsplit('/').next().unwrap_or(f)),
                None => "Editing files".into(),
            }
        }
        "update_plan" => "Updating its plan".into(),
        "web_search" => format!("Searching the web: {}", cut(args.get("query").and_then(Value::as_str).unwrap_or(""), 70)),
        "" => "Working".into(),
        n => format!("Using {n}"),
    }
}

/// The tool call it's writing just now, in plain words: `file` as its input names it ("" until it has).
pub fn describe_writing(tool: &str, file: &str) -> String {
    let name = file.rsplit('/').next().unwrap_or("");
    match (tool, name) {
        ("Write", "") => "Writing a file…".into(),
        ("Write", n) => format!("Writing {n}"),
        ("Edit" | "MultiEdit" | "NotebookEdit", "") => "Editing a file…".into(),
        ("Edit" | "MultiEdit" | "NotebookEdit", n) => format!("Editing {n}"),
        ("Bash", _) => "Writing a command…".into(),
        ("Agent" | "Task", _) => "Writing a brief for an agent…".into(),
        _ => "Preparing its next step…".into(),
    }
}

/// A tool call in plain words: what it's doing and to what.
pub fn describe_tool(b: &Value) -> String {
    let name = b.get("name").and_then(Value::as_str).unwrap_or("a tool");
    let arg = |k: &str| b.pointer(&format!("/input/{k}")).and_then(Value::as_str).unwrap_or("").to_string();
    let file = |k: &str| arg(k).rsplit('/').next().unwrap_or("").to_string();
    let first = |t: String| t.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").to_string();
    match name {
        "Bash" => format!("Running: {}", cut(&first(arg("command")), 90)),
        "Write" => format!("Writing {}", file("file_path")),
        "Edit" | "MultiEdit" => format!("Editing {}", file("file_path")),
        "NotebookEdit" => format!("Editing {}", file("notebook_path")),
        "Read" => format!("Reading {}", file("file_path")),
        "Grep" => format!("Searching: {}", cut(&arg("pattern"), 60)),
        "Glob" => format!("Finding files: {}", cut(&arg("pattern"), 60)),
        "Agent" | "Task" => format!("Delegating: {}", cut(&arg("description"), 80)),
        "WebSearch" => format!("Searching the web: {}", cut(&arg("query"), 70)),
        "WebFetch" => format!("Reading {}", cut(&arg("url"), 70)),
        "TodoWrite" => "Updating its to-do list".into(),
        n if n.starts_with("mcp__") => format!("Using {}", n.trim_start_matches("mcp__").replace("__", ": ")),
        n => format!("Using {n}"),
    }
}
