//! The commands you allowed, for a hosted Pi (#1683). Pi has no allow list of its own: Cue's extension (pi/cue.ts) is
//! its gate, and it asks Cue about every command its gate setting (Settings → Pi gate) names. A Claude Code session
//! runs the commands you allowed in your settings and the project's (`permissions.allow`) without asking; a Pi asked
//! you about the same `cargo test`. Cue now answers a Pi's ask for a command those rules allow, as Claude Code would,
//! unless a deny rule names it. Only a plain command: one with a chain, a pipe, a redirect or a substitution in it
//! always asks.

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

/// Whether bash command `cmd` runs without asking under `rules`: a plain command an allow rule names and no deny rule.
pub(crate) fn allows(rules: &Rules, cmd: &str) -> bool {
    let cmd = cmd.trim();
    if !plain(cmd) {
        return false;
    }
    let names = |r: &String| bash_rule(r).is_some_and(|pat| matches(pat, cmd));
    !rules.deny.iter().any(names) && rules.allow.iter().any(names)
}

/// One command, nothing more: no chain, pipe, redirect, substitution, background or second line.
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

impl super::Hub {
    /// A hosted Pi's ask (`tool`, `input`) answered at once when your allowed commands run it without asking.
    pub(super) fn pi_allowed(&self, origin: &crate::model::Origin, tool: &str, input: &Value) -> bool {
        if origin.harness != "pi" || tool != "bash" {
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
    fn a_chain_a_redirect_or_a_substitution_always_asks() {
        let r = rules(&["Bash"], &[]);
        assert!(allows(&r, "ls"), "Bash alone allows every plain command");
        for no in ["cargo test && rm -rf /", "ls; rm x", "ls | sh", "echo hi > f", "echo $(rm x)", "echo `rm x`", "ls &", "a\nb", ""] {
            assert!(!allows(&r, no), "{no:?}");
        }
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
