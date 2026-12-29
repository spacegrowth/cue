//! A hosted Codex conversation's own MCP switches (ipc/mcp_codex.rs): a server you turn off or on in Cue's list, for
//! that conversation only. Codex keeps no such switch itself (its own `enabled` is in your config.toml, for every Codex
//! session), but it takes settings for one conversation as it opens (`config` on `thread/resume`, as the hooks'
//! trust is given, codex_hooks.rs). So Cue keeps them here, in its own folder, and opens the conversation with
//! `config.mcp_servers.<name>.enabled`. Your Codex config file is never written.

use serde_json::{json, Map, Value};
use std::path::PathBuf;

const KIND: &str = "codex-mcp";

/// Where the switches of `id` are kept for agents of `kind` (this one's, or claude_mcp.rs's).
fn path_in(kind: &str, id: &str) -> PathBuf {
    crate::server::cue_dir().join(kind).join(format!("{}.json", id.replace(['/', '\\'], "_")))
}

/// The switches kept under `id` for agents of `kind`: `{ "<server>": true|false }`.
pub(super) fn kept_in(kind: &str, id: &str) -> Map<String, Value> {
    std::fs::read_to_string(path_in(kind, id)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default()
}

/// Conversation `id`'s switches, as kept.
pub(crate) fn switches(id: &str) -> Map<String, Value> {
    kept_in(KIND, id)
}

/// Server `server` of conversation `id` turned on or off, kept for the next time it opens.
pub(crate) fn set(id: &str, server: &str, on: bool) -> Result<(), String> {
    let mut all = switches(id);
    all.insert(server.to_string(), json!(on));
    keep(id, all)
}

/// Conversation `id`'s switches set to `all` (none: the file goes).
pub(crate) fn keep(id: &str, all: Map<String, Value>) -> Result<(), String> {
    keep_in(KIND, id, all)
}

/// `all` kept under `id` for agents of `kind` (none: the file goes). Written beside it and moved over, so a start that
/// reads it meanwhile never finds half of it.
pub(super) fn keep_in(kind: &str, id: &str, all: Map<String, Value>) -> Result<(), String> {
    let p = path_in(kind, id);
    if all.is_empty() {
        return match std::fs::remove_file(&p) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("Cue couldn't keep the switch: {e}")),
            _ => Ok(()),
        };
    }
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Cue couldn't keep the switch: {e}"))?;
    }
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, Value::Object(all).to_string()).and_then(|()| std::fs::rename(&tmp, &p)).map_err(|e| format!("Cue couldn't keep the switch: {e}"))
}

/// The `thread/resume` Cue sends Codex for conversation `id` (hosted/codex.rs), for tests.
#[cfg(test)]
pub(crate) fn resume_request(id: &str) -> Value {
    use super::{Agent, Program, Spec, Start};
    super::codex::open_request(&Spec { agent: Agent::Codex, cwd: "/work".into(), start: Start::Resume(id.into()), permissions: String::new(), model: None, args: vec![], program: Program::Agent, machine: String::new() })
}

/// What conversation `id` opens with for them: `{ "<server>": { "enabled": … } }`, or None when none was switched.
pub(super) fn config(id: &str) -> Option<Value> {
    let all = switches(id);
    (!all.is_empty()).then(|| Value::Object(all.into_iter().map(|(k, on)| (k, json!({ "enabled": on.as_bool().unwrap_or(true) }))).collect()))
}
