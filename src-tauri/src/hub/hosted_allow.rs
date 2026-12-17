//! The commands you allowed, for a hosted Pi (#1683) or Codex (#1713). A Claude Code session runs the commands you
//! allowed in your settings and the project's (`permissions.allow`) without asking. Pi has no allow list of its own
//! (Cue's extension, pi/cue.ts, is its gate and asks Cue about every command its gate setting names), and a hosted
//! Codex asks Cue about each command its approval policy holds back: both asked you about the same `cargo test`.
//! Cue answers their ask for a command those rules allow, as Claude Code would, unless a deny rule names it. A chain
//! or a pipe (`&&`, `||`, `;`, `|`, a second line) runs only when every command in it is allowed and none denied, as
//! Claude Code reads one; a redirect, a substitution or a background `&` always asks. A Codex asking to run a command
//! outside its sandbox (`leaves_sandbox`) always asks too: your rules say nothing about that.

use serde_json::Value;
use std::path::{Path, PathBuf};

/// The allow and deny rules of your settings and the project's (`project` its folder on this Mac).
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Rules {
    pub allow: Vec<String>,
    pub deny: Vec<String>,
}

/// Read from your settings and the project's (machine_rules.rs's files).
pub(crate) fn read(project: Option<&Path>) -> Rules {
    let read = |p: &PathBuf| std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(Value::Null);
    of(&super::machine_rules::files(project).iter().map(read).collect::<Vec<_>>())
}

/// The rules in settings `files`.
pub(crate) fn of(files: &[Value]) -> Rules {
    let list = |key: &str| -> Vec<String> {
        files.iter().flat_map(|f| f.pointer(&format!("/permissions/{key}")).and_then(Value::as_array).into_iter().flatten()).filter_map(Value::as_str).map(|r| r.trim().to_string()).filter(|r| !r.is_empty()).collect()
    };
    Rules { allow: list("allow"), deny: list("deny") }
}

/// Whether bash command `cmd` runs without asking under `rules`: every command in it (chain_parts) a plain one an
/// allow rule names and no deny rule. One allowed part never lets the rest through.
pub(crate) fn allows(rules: &Rules, cmd: &str) -> bool {
    let parts = chain_parts(cmd);
    !parts.is_empty()
        && parts.iter().all(|part| {
            let names = |r: &String| bash_rule(r).is_some_and(|pat| matches(pat, part));
            plain(part) && !rules.deny.iter().any(names) && rules.allow.iter().any(names)
        })
}

/// The commands of a chain or a pipe, split on `&&`, `||`, `;`, `|` and new lines, each trimmed. Quotes aren't read:
/// a separator inside one splits too, and the pieces it leaves are named by no rule, so it asks. An empty piece
/// (`a &&`, `; b`) is kept, so the whole asks.
fn chain_parts(cmd: &str) -> Vec<String> {
    let cmd = cmd.trim();
    if cmd.is_empty() {
        return vec![];
    }
    cmd.replace("&&", "\n").replace("||", "\n").replace(['\r', ';', '|'], "\n").split('\n').map(|p| p.trim().to_string()).collect()
}

/// One command, nothing more: no redirect, substitution or background, and not empty.
fn plain(cmd: &str) -> bool {
    !cmd.is_empty() && !cmd.contains(['&', ';', '|', '<', '>', '`', '$', '\n', '\r', '(', ')'])
}

/// A Bash rule's pattern: "Bash" and "Bash(*)" every command ("*").
fn bash_rule(rule: &str) -> Option<&str> {
    if rule == "Bash" {
        return Some("*");
    }
    rule.strip_prefix("Bash(")?.strip_suffix(')').map(str::trim)
}

/// Claude Code's pattern `pat` names `cmd`: "x:*" (x, or x and more), "x *" (the same), else `*` any run of characters.
fn matches(pat: &str, cmd: &str) -> bool {
    if let Some(head) = pat.strip_suffix(":*").or_else(|| pat.strip_suffix(" *")) {
        if !head.contains('*') {
            return cmd == head || cmd.starts_with(&format!("{head} "));
        }
        if cmd == head || glob(head, cmd) {
            return true;
        }
    }
    glob(pat, cmd)
}

/// `*` any run of characters, the rest as written.
fn glob(pat: &str, s: &str) -> bool {
    let parts: Vec<&str> = pat.split('*').collect();
    if parts.len() == 1 {
        return pat == s;
    }
    let (first, last) = (parts[0], parts[parts.len() - 1]);
    if !s.starts_with(first) || s.len() < first.len() + last.len() || !s.ends_with(last) {
        return false;
    }
    let mut rest = &s[first.len()..s.len() - last.len()];
    for mid in &parts[1..parts.len() - 1] {
        match rest.find(mid) {
            Some(i) => rest = &rest[i + mid.len()..],
            None => return false,
        }
    }
    true
}

/// Whether a Codex's command request asks for more than running the command in its sandbox, from Codex's
/// CommandExecutionRequestApprovalParams as its ask's `input` carries them (hosted/codex.rs), and the ask's `message`:
/// a `reason` given (network access, say; the driver puts it in `description`), a network ask
/// (`networkApprovalContext` not null), or a `kind` other than "command" (input to a running terminal, a checkpoint
/// that needs your own decision). Its card shows then, with why, whatever your allowed commands say.
pub(crate) fn leaves_sandbox(input: &Value, message: &str) -> bool {
    let said = |k: &str| input[k].as_str().is_some_and(|s| !s.trim().is_empty());
    let network = !input["networkApprovalContext"].is_null();
    let other_kind = input.get("kind").is_some_and(|k| k.as_str() != Some("command"));
    !message.trim().is_empty() || said("reason") || said("description") || network || other_kind
}

impl super::Hub {
    /// A hosted Pi's or Codex's ask (`tool`, `input`) answered at once when your allowed commands run it without asking:
    /// Pi's `bash`, Codex's command (hosted/codex.rs names it `Bash`, its bare command, no `zsh -lc`). A hosted Claude
    /// reads them itself.
    pub(super) fn hosted_allowed(&self, origin: &crate::model::Origin, tool: &str, input: &Value) -> bool {
        if !matches!((origin.harness.as_str(), tool), ("pi", "bash") | ("codex", "Bash")) {
            return false;
        }
        let Some(cmd) = input["command"].as_str() else { return false };
        let folder = self.rules_folder(origin);
        let mut rules = read(folder.as_deref().map(Path::new));
        // On a machine, only what a Claude Code session there gets (machine_rules.rs): none naming this Mac's folders.
        if !origin.machine.is_empty() {
            rules.allow.retain(|r| super::machine_rules::kept_back(r).is_none());
        }
        allows(&rules, cmd)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rules(allow: &[&str], deny: &[&str]) -> Rules {
        of(&[json!({ "permissions": { "allow": allow, "deny": deny } })])
    }

    #[test]
    fn a_plain_command_your_rules_allow_runs_without_asking() {
        let r = rules(&["Bash(cargo test:*)", "Bash(git status *)", "Bash(tests/run.sh*)", "Bash(npx playwright test *spec*)", "Read"], &[]);
        for ok in ["cargo test", "cargo test -p xtask", "git status", "git status --short", "tests/run.sh card", "npx playwright test a.spec.mjs"] {
            assert!(allows(&r, ok), "{ok}");
        }
        for no in ["cargo testing", "git statusx", "rm -rf x", "npx playwright test a.mjs", "cat x"] {
            assert!(!allows(&r, no), "{no}");
        }
    }

    #[test]
    fn a_redirect_a_substitution_or_a_background_always_asks() {
        let r = rules(&["Bash"], &[]);
        assert!(allows(&r, "ls"), "Bash alone allows every plain command");
        for no in ["echo hi > f", "echo $(rm x)", "echo `rm x`", "ls &", "ls &&", "; ls", ""] {
            assert!(!allows(&r, no), "{no:?}");
        }
    }

    #[test]
    fn a_chain_runs_only_when_every_command_in_it_is_allowed() {
        let r = rules(&["Bash(git status)", "Bash(cargo test:*)"], &["Bash(git push:*)"]);
        for no in ["git status && rm -rf x", "git status; rm x", "git status | sh", "git status || rm x", "git status\nrm x", "cargo test && git push"] {
            assert!(!allows(&r, no), "{no:?}");
        }
        for ok in ["git status && cargo test", "git status; cargo test -p xtask", "cargo test | git status", "git status\ncargo test"] {
            assert!(allows(&r, ok), "{ok:?}");
        }
    }

    /// A lone `Bash` rule allows every command, a chain of them too, as Claude Code's rules do: chains no longer always
    /// ask (#1713). A redirect or a substitution still does.
    #[test]
    fn a_lone_bash_rule_allows_a_chain_as_claude_code_does() {
        let r = rules(&["Bash"], &[]);
        assert!(allows(&r, "ls && rm x"));
        assert!(allows(&r, "ls; rm x"));
        assert!(!allows(&r, "ls && rm x > f"));
    }

    #[test]
    fn a_codex_asking_to_leave_its_sandbox_is_never_answered_from_your_rules() {
        // Codex 0.178's CommandExecutionRequestApprovalParams fields, as the ask's input carries them.
        assert!(!leaves_sandbox(&json!({ "command": "make check" }), ""));
        assert!(!leaves_sandbox(&json!({ "command": "make check", "kind": "command", "networkApprovalContext": null, "reason": null }), "  "));
        assert!(leaves_sandbox(&json!({ "command": "make check", "reason": "needs network access to fetch crates" }), ""));
        assert!(leaves_sandbox(&json!({ "command": "make check", "description": "needs network access to fetch crates" }), ""), "the reason where the driver puts it");
        assert!(leaves_sandbox(&json!({ "command": "make check" }), "needs network access"), "or in the ask's message");
        assert!(leaves_sandbox(&json!({ "command": "make check", "networkApprovalContext": { "host": "crates.io", "protocol": "https" } }), ""));
        assert!(leaves_sandbox(&json!({ "command": "make check", "kind": "writeStdin" }), ""));
        assert!(leaves_sandbox(&json!({ "command": "make check", "kind": "managedCheckpoint" }), ""), "any kind but command");
    }

    #[test]
    fn a_deny_rule_wins() {
        let r = rules(&["Bash(git *)"], &["Bash(git push:*)"]);
        assert!(allows(&r, "git log"));
        assert!(!allows(&r, "git push origin main"));
    }

    #[test]
    fn rules_come_from_every_settings_file() {
        let r = of(&[json!({ "permissions": { "allow": ["Bash(ls)"] } }), Value::Null, json!({ "permissions": { "allow": ["Bash(pwd)"], "deny": ["Bash(rm:*)"] } })]);
        assert_eq!(r, Rules { allow: vec!["Bash(ls)".into(), "Bash(pwd)".into()], deny: vec!["Bash(rm:*)".into()] });
    }
}
