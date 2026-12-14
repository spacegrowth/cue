//! Whose log a file is (Claude Code's, Pi's or Codex's), and each entry put in the shape Claude Code's
//! transcript uses.

use super::codex::from_codex;
use super::pi::from_pi;
use serde_json::Value;
use std::collections::HashMap;
use std::io::Read;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Kind {
    Claude,
    Pi,
    Codex,
}

/// Whose log this is, by its first line: Pi's starts `{"type":"session","version":…}`, Codex's
/// `{"type":"session_meta",…}`; anything else is Claude Code's.
pub(super) fn kind_of(path: &str) -> Kind {
    let Ok(f) = std::fs::File::open(path) else { return Kind::Claude };
    let mut first = String::new();
    let _ = std::io::BufRead::read_line(&mut std::io::BufReader::new(f.take(256 * 1024)), &mut first);
    let e: Value = serde_json::from_str(&first).unwrap_or(Value::Null);
    match e.get("type").and_then(Value::as_str) {
        Some("session") if e.get("version").is_some() => Kind::Pi,
        Some("session_meta") => Kind::Codex,
        _ => Kind::Claude,
    }
}

/// Whose log this is, as a harness: "claude", "codex" or "pi" (see `kind_of`).
pub fn harness_of(path: &str) -> &'static str {
    match kind_of(path) {
        Kind::Claude => "claude",
        Kind::Codex => "codex",
        Kind::Pi => "pi",
    }
}

/// The whole log at `path` as Claude Code transcript entries (`shaped`). None for a Codex log, which isn't read this
/// way, or one that can't be read.
pub(crate) fn claude_shaped(path: &str) -> Option<Vec<Value>> {
    let kind = kind_of(path);
    if kind == Kind::Codex {
        return None;
    }
    std::fs::read_to_string(path).ok().map(|text| shaped(kind, &text))
}

/// `text`, lines of the log at `path` (all of it, or its tail), as entries in Claude Code's shape: a Claude Code
/// transcript's as they are, a Pi log's translated (#1678), each with its folder when Pi's first line is among them.
/// A Codex log's lines are left as they are.
pub fn shaped_lines(path: &str, text: &str) -> Vec<Value> {
    shaped(kind_of(path), text)
}

fn shaped(kind: Kind, text: &str) -> Vec<Value> {
    let lines = text.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok());
    if kind != Kind::Pi {
        return lines.collect();
    }
    let mut cwd = Value::Null;
    let mut out = vec![];
    for e in lines {
        if e.get("type").and_then(Value::as_str) == Some("session") {
            cwd = e.get("cwd").cloned().unwrap_or(Value::Null);
        }
        for mut t in from_pi(&e) {
            if !cwd.is_null() {
                t["cwd"] = cwd.clone();
            }
            out.push(t);
        }
    }
    out
}

/// One log entry as Claude Code transcript entries (none, one, or a few).
pub(super) fn translate(kind: Kind, e: &Value, patches: &mut HashMap<String, String>) -> Vec<Value> {
    match kind {
        Kind::Claude => vec![e.clone()],
        Kind::Pi => from_pi(e),
        Kind::Codex => from_codex(e, patches),
    }
}
