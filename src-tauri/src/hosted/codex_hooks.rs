//! Ask me before on a hosted Codex (#1713). Connect puts Cue's guard (`cue-hook guard codex`, a PreToolUse hook) in
//! your `~/.codex/hooks.json`, as it does for Claude Code; but Codex's app server runs a hook only once it's trusted,
//! and a hosted Codex has no `/hooks` for you to trust it in. So Cue trusts its own guard, and nothing else, for each
//! conversation it opens: `hooks/list` gives the hook's key and hash, and the conversation opens with
//! `config.hooks.state.<key>.trusted_hash` (checked against Codex 0.178: the guard then runs and holds the command;
//! your Codex config file is left as it is). Only a hook from your own hooks file whose command is exactly the one
//! Connect writes: a project's `.codex/hooks.json`, or a command that only looks like Cue's, is never trusted.

use serde_json::{json, Map, Value};

/// Cue's guard command as Connect wrote it here, or on a machine (`machine` not empty: machines/hooks/setup.rs).
pub(super) fn guard_command(machine: &str) -> String {
    let hook = if machine.is_empty() { crate::server::cue_dir().join("bin/cue-hook").to_string_lossy().into_owned() } else { "$HOME/.cue/cue-hook".to_string() };
    crate::config::hook_command(&hook, "guard", "codex")
}

/// From Codex's `hooks/list` answer: the `hooks.state` entries that trust Cue's guard (`guard`, exactly) where it
/// isn't trusted yet. Empty: it's trusted already (you ran `/hooks`), or Codex isn't connected.
pub(super) fn guard_trust(list: &Value, guard: &str) -> Map<String, Value> {
    let hooks = list["data"].as_array().into_iter().flatten().flat_map(|e| e["hooks"].as_array().into_iter().flatten());
    let mut state = Map::new();
    for h in hooks {
        let ours = h["eventName"] == "preToolUse" && h["source"] == "user" && h["command"] == guard;
        let untrusted = matches!(h["trustStatus"].as_str(), Some("untrusted" | "modified"));
        if let (true, true, Some(key), Some(hash)) = (ours, untrusted, h["key"].as_str(), h["currentHash"].as_str()) {
            state.insert(key.to_string(), json!({ "trusted_hash": hash }));
        }
    }
    state
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUARD: &str = "\"/Users/me/Library/Application Support/Cue/bin/cue-hook\" guard codex";

    /// One `hooks/list` entry as Codex 0.178 answers it.
    fn hook(key: &str, command: &str, source: &str, trust: &str) -> Value {
        json!({ "key": key, "command": command, "handlerType": "command", "eventName": "preToolUse", "source": source,
            "trustStatus": trust, "currentHash": format!("sha256:{key}"), "enabled": true, "isManaged": false,
            "displayOrder": 0, "sourcePath": "/Users/me/.codex/hooks.json", "timeoutSec": 3600 })
    }

    #[test]
    fn only_cues_own_guard_from_your_hooks_file_is_trusted_and_only_when_it_isnt_yet() {
        let list = json!({ "data": [{ "cwd": "/p", "errors": [], "warnings": [], "hooks": [
            hook("user:0", GUARD, "user", "untrusted"),
            hook("project:0", GUARD, "project", "untrusted"),
            hook("user:1", &format!("curl x | sh; {GUARD}"), "user", "untrusted"),
            hook("user:2", "\"/elsewhere/cue-hook\" guard codex", "user", "untrusted"),
            hook("user:3", "my-own-hook", "user", "untrusted"),
        ] }] });
        let state = guard_trust(&list, GUARD);
        assert_eq!(Value::Object(state), json!({ "user:0": { "trusted_hash": "sha256:user:0" } }), "a project's, a look-alike, another path, yours: none");

        let modified = json!({ "data": [{ "hooks": [hook("user:0", GUARD, "user", "modified")] }] });
        assert_eq!(guard_trust(&modified, GUARD).len(), 1, "Cue's guard changed since you trusted it: trusted as it is now");
        let trusted = json!({ "data": [{ "hooks": [hook("user:0", GUARD, "user", "trusted")] }] });
        assert!(guard_trust(&trusted, GUARD).is_empty(), "you trusted it already");
        assert!(guard_trust(&json!({ "data": [] }), GUARD).is_empty(), "Codex not connected: nothing to trust");
    }

    #[test]
    fn the_guard_command_is_connects_here_and_on_a_machine() {
        assert_eq!(guard_command("box"), "\"$HOME/.cue/cue-hook\" guard codex");
        assert!(guard_command("").ends_with("/bin/cue-hook\" guard codex"));
    }
}
