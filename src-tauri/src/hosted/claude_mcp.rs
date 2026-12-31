//! A hosted Claude Code session's own MCP switches (ipc/mcp_live.rs, #2070): a server you turn off or on in Cue's list.
//! Claude Code itself keeps an "off" for the whole project (`projects[<repo>].disabledMcpServers` in ~/.claude.json),
//! which every session of that project, its Desk copies too, reads as it starts: so one session's switch changed the
//! others the next time each was started again (a rest, a restart, a Cue update), and theirs changed this one's. So Cue
//! keeps each session's switches in its own folder and gives them to it whenever it starts, here or on a machine:
//! - the ones off go right behind the handshake (`opening`), before any message, so its first turn never has them;
//! - the ones on that the project has off are turned on once it's up (hub/mcp.rs), as connecting can take a while, and
//!   the ones off it hadn't listed yet (a machine's claude.ai connectors) are turned off as soon as it has.
//!
//! A new session starts with the project's last switches made in Cue (`project`).

use super::codex_mcp::{keep_in, kept_in};
use serde_json::{json, Map, Value};

const KIND: &str = "claude-mcp";
/// The projects' last switches: `{ "<machine>|<folder>": { "<server>": true|false } }`.
const PROJECTS: &str = "projects";

/// Session `id`'s switches: `{ "<server>": true|false }`.
pub(crate) fn switches(id: &str) -> Map<String, Value> {
    kept_in(KIND, id)
}

/// Session `id`'s switches set to `all`.
pub(crate) fn keep(id: &str, all: Map<String, Value>) -> Result<(), String> {
    keep_in(KIND, id, all)
}

/// Server `server` of session `id` turned on or off, kept for its every start.
pub(crate) fn set(id: &str, server: &str, on: bool) -> Result<(), String> {
    let mut all = switches(id);
    all.insert(server.to_string(), json!(on));
    keep(id, all)
}

/// The last switches made in Cue in project `folder` on `machine` ("": this Mac).
pub(crate) fn project(machine: &str, folder: &str) -> Map<String, Value> {
    kept_in(KIND, PROJECTS).get(&format!("{machine}|{folder}")).and_then(Value::as_object).cloned().unwrap_or_default()
}

/// Server `server` turned on or off in project `folder` on `machine`: what its next new session starts with.
pub(crate) fn set_project(machine: &str, folder: &str, server: &str, on: bool) -> Result<(), String> {
    let mut all = kept_in(KIND, PROJECTS);
    let mut here = project(machine, folder);
    here.insert(server.to_string(), json!(on));
    all.insert(format!("{machine}|{folder}"), Value::Object(here));
    keep_in(KIND, PROJECTS, all)
}

/// The claude.ai connectors of session `id` that wait for a sign-in though Claude Code says they're connected (hub/
/// mcp_truth.rs): kept so a Cue started again says so too, until the session's next start, which says it right itself.
pub(crate) fn waits(id: &str) -> Vec<String> {
    kept_in(KIND, &format!("{id}-waits")).into_iter().map(|(k, _)| k).collect()
}

/// Connector `server` of session `id` waits for a sign-in, or not any more.
pub(crate) fn set_waits(id: &str, server: &str, waits: bool) -> Result<(), String> {
    let mut all = kept_in(KIND, &format!("{id}-waits"));
    if waits { all.insert(server.to_string(), json!(true)) } else { all.remove(server) };
    keep_in(KIND, &format!("{id}-waits"), all)
}

/// Session `id` just started: none of them is known to wait but by its own word.
pub(crate) fn forget_waits(id: &str) {
    let _ = keep_in(KIND, &format!("{id}-waits"), Map::new());
}

fn named(id: &str, on: bool) -> Vec<String> {
    switches(id).into_iter().filter(|(_, v)| *v == json!(on)).map(|(k, _)| k).collect()
}

/// The requests that turn session `id`'s off ones off as it starts.
pub(super) fn opening(id: &str) -> Vec<Value> {
    named(id, false).into_iter().map(|s| json!({ "subtype": "mcp_toggle", "serverName": s, "enabled": false })).collect()
}
