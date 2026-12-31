//! The commands you allowed on this Mac, for a Claude Code session on another machine (#1246). On a machine Claude Code
//! only has what's set up there: your own settings (~/.claude/settings.json) and the project's git-ignored
//! `.claude/settings.local.json` stay on this Mac, so a Desk's sessions there asked before every `cargo test` or
//! `git status` they never asked about here. Each start there (new or resumed) passes them as settings of Cue's own
//! (`--settings`), so nothing on the machine is written and they reach every folder there, a Desk copy's too.
//!
//! Only rules that are safe to send: one naming a private path (your home, an absolute folder) or that may hold a
//! secret (a token, a password, a long key) stays here, and is listed for you instead (`left_out`).

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// The rules to send, and those kept back with why.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Shared {
    pub allow: Vec<String>,
    pub left_out: Vec<(String, &'static str)>,
}

/// Why `rule` stays on this Mac, if it does.
pub(crate) fn kept_back(rule: &str) -> Option<&'static str> {
    if names_private_path(rule) {
        return Some("names a folder on this Mac");
    }
    if may_hold_secret(rule) {
        return Some("may hold a secret");
    }
    None
}

/// A path of yours: the home folder in any spelling, or an absolute path (`/x`, Claude Code's `//x`) starting a word.
/// A web address's slashes don't count.
pub(crate) fn names_private_path(rule: &str) -> bool {
    if rule.contains('~') || rule.contains("$HOME") || rule.contains("${HOME}") {
        return true;
    }
    let b = rule.as_bytes();
    b.iter().enumerate().any(|(i, &c)| c == b'/' && (i == 0 || matches!(b[i - 1], b' ' | b'(' | b'"' | b'\'' | b'=' | b'\t')))
}

/// Words a secret goes by, or a long run of letters and digits mixed (a key or a token pasted in).
pub(crate) fn may_hold_secret(rule: &str) -> bool {
    let low = rule.to_ascii_lowercase();
    const WORDS: [&str; 11] = ["token", "secret", "password", "passwd", "api_key", "apikey", "api-key", "bearer", "authorization", "credential", "private_key"];
    if WORDS.iter().any(|w| low.contains(w)) {
        return true;
    }
    rule.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
        .any(|w| w.len() >= 24 && w.chars().any(|c| c.is_ascii_digit()) && w.chars().any(|c| c.is_ascii_alphabetic()))
}

/// `permissions.allow` of each settings file, in order, each rule once, split into what's sent and what's kept back.
pub(crate) fn from_settings(files: &[Value]) -> Shared {
    let mut out = Shared::default();
    let mut seen = std::collections::HashSet::new();
    for rule in files.iter().flat_map(|f| f.pointer("/permissions/allow").and_then(Value::as_array).into_iter().flatten()).filter_map(Value::as_str) {
        let rule = rule.trim();
        if rule.is_empty() || !seen.insert(rule.to_string()) {
            continue;
        }
        match kept_back(rule) {
            Some(why) => out.left_out.push((rule.to_string(), why)),
            None => out.allow.push(rule.to_string()),
        }
    }
    out
}

/// The settings files on this Mac whose rules a session there runs with: yours, and the project's in `project` (its
/// folder here) when there's one. Claude Code's own config folder (`CLAUDE_CONFIG_DIR`) when it's moved.
pub(super) fn files(project: Option<&Path>) -> Vec<PathBuf> {
    let home = std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".claude")));
    let mut out: Vec<PathBuf> = home.map(|h| h.join("settings.json")).into_iter().collect();
    if let Some(p) = project {
        out.extend(["settings.json", "settings.local.json"].iter().map(|f| p.join(".claude").join(f)));
    }
    out
}

/// What a session on a machine gets from this Mac, `project` its project's folder here.
pub(crate) fn for_machine(project: Option<&Path>) -> Shared {
    let read = |p: &PathBuf| std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(Value::Null);
    from_settings(&files(project).iter().map(read).collect::<Vec<_>>())
}

/// `args` giving a Claude Code session `allow` too: in the settings already passed there (`--settings` with JSON, a
/// lead's fast mode), Claude Code taking one; else as settings of their own. Nothing to give: unchanged.
pub(crate) fn add_settings(args: &mut Vec<String>, allow: &[String]) {
    if allow.is_empty() {
        return;
    }
    let at = args.windows(2).position(|w| w[0] == "--settings" && serde_json::from_str::<Value>(&w[1]).is_ok_and(|v| v.is_object()));
    let mut settings = at.and_then(|i| serde_json::from_str::<Value>(&args[i + 1]).ok()).unwrap_or_else(|| json!({}));
    if !settings["permissions"].is_object() {
        settings["permissions"] = json!({});
    }
    let mut all: Vec<Value> = settings["permissions"]["allow"].as_array().cloned().unwrap_or_default();
    all.extend(allow.iter().filter(|r| !all.contains(&json!(r))).map(|r| json!(r)).collect::<Vec<_>>());
    settings["permissions"]["allow"] = Value::Array(all);
    match at {
        Some(i) => args[i + 1] = settings.to_string(),
        None => args.extend(["--settings".to_string(), settings.to_string()]),
    }
}

/// The rules kept back, for you to read: each with why, at most `max` of them named.
pub(crate) fn left_out_words(left_out: &[(String, &'static str)], max: usize) -> String {
    let mut named: Vec<String> = left_out.iter().take(max).map(|(r, why)| format!("{r} ({why})")).collect();
    if left_out.len() > max {
        named.push(format!("and {} more", left_out.len() - max));
    }
    named.join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn your_allowed_commands_go_to_a_machine_without_private_paths_or_secrets() {
        let yours = json!({ "permissions": { "allow": [
            "Bash(git status *)", "Read(//Users/someone/**)", "Bash(cd /srv/app && make)", "Bash(cat ~/notes.txt)",
            "Bash(curl -H \"Authorization: x\" https://example.org)", "Bash(export TOKEN=1)", "Bash(cargo test *)",
            "Bash(echo sk9f8a7d6s5a4f3g2h1j0k9l8z7x6c)", "Bash(curl -fsSL https://example.org/a.png)"
        ], "deny": ["Bash(rm -rf *)"] } });
        let project = json!({ "permissions": { "allow": ["Bash(cargo test *)", "Read", "Bash(node scripts/*)", "mcp__docs__read"] } });
        let local = json!({ "permissions": { "allow": ["Bash(tests/run.sh *)", "Bash(cat $HOME/.ssh/config)"] } });
        let s = from_settings(&[yours, Value::Null, project, json!({}), local]);
        assert_eq!(
            s.allow,
            ["Bash(git status *)", "Bash(cargo test *)", "Bash(curl -fsSL https://example.org/a.png)", "Read", "Bash(node scripts/*)", "mcp__docs__read", "Bash(tests/run.sh *)"],
            "each once, in order; a web address and a relative path are fine; deny rules aren't sent"
        );
        let kept: Vec<&str> = s.left_out.iter().map(|(r, _)| r.as_str()).collect();
        assert_eq!(kept, ["Read(//Users/someone/**)", "Bash(cd /srv/app && make)", "Bash(cat ~/notes.txt)", "Bash(curl -H \"Authorization: x\" https://example.org)", "Bash(export TOKEN=1)", "Bash(echo sk9f8a7d6s5a4f3g2h1j0k9l8z7x6c)", "Bash(cat $HOME/.ssh/config)"]);
        assert_eq!(s.left_out[0].1, "names a folder on this Mac");
        assert_eq!(s.left_out[3].1, "may hold a secret");
    }

    #[test]
    fn they_reach_claude_code_as_settings_of_cues_own_and_nothing_when_there_are_none() {
        let mut none = vec!["-p".to_string()];
        add_settings(&mut none, &[]);
        assert_eq!(none, ["-p"]);
        let mut a = vec!["-p".to_string()];
        add_settings(&mut a, &["Bash(git diff *)".to_string()]);
        assert_eq!(a[1], "--settings");
        assert_eq!(serde_json::from_str::<Value>(&a[2]).unwrap(), json!({ "permissions": { "allow": ["Bash(git diff *)"] } }));
    }

    /// A lead's fast mode is passed as `--settings` already: one flag, holding both (Claude Code takes one).
    #[test]
    fn a_lead_keeps_its_fast_mode_in_the_same_settings() {
        let mut a = vec!["--settings".to_string(), r#"{"fastMode":true}"#.to_string(), "-n".to_string(), "lead".to_string()];
        add_settings(&mut a, &["Read".to_string(), "Bash(ls *)".to_string()]);
        assert_eq!(a.iter().filter(|x| *x == "--settings").count(), 1);
        assert_eq!(serde_json::from_str::<Value>(&a[1]).unwrap(), json!({ "fastMode": true, "permissions": { "allow": ["Read", "Bash(ls *)"] } }));
        assert_eq!(a[2..], ["-n", "lead"]);
    }

    #[test]
    fn read_from_your_settings_and_the_projects_including_its_local_file() {
        let root = std::env::temp_dir().join(format!("cue-machine-rules-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (cfg, proj) = (root.join("cfg"), root.join("proj"));
        std::fs::create_dir_all(&cfg).unwrap();
        std::fs::create_dir_all(proj.join(".claude")).unwrap();
        std::fs::write(cfg.join("settings.json"), json!({ "permissions": { "allow": ["Bash(ls *)"] } }).to_string()).unwrap();
        std::fs::write(proj.join(".claude/settings.json"), json!({ "permissions": { "allow": ["Bash(cargo check *)"] } }).to_string()).unwrap();
        std::fs::write(proj.join(".claude/settings.local.json"), "{ not json").unwrap();
        let files = files(Some(&proj));
        assert_eq!(files[1..], [proj.join(".claude/settings.json"), proj.join(".claude/settings.local.json")]);
        let read = |p: &PathBuf| std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(Value::Null);
        let got = from_settings(&[read(&cfg.join("settings.json")), read(&files[1]), read(&files[2])]);
        assert_eq!(got.allow, ["Bash(ls *)", "Bash(cargo check *)"], "a file that isn't JSON is skipped");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn what_was_kept_back_is_named_with_why_up_to_a_few() {
        let l = vec![("Read(//a/**)".to_string(), "names a folder on this Mac"), ("Bash(x TOKEN)".to_string(), "may hold a secret"), ("Bash(cd /b)".to_string(), "names a folder on this Mac")];
        assert_eq!(left_out_words(&l, 2), "Read(//a/**) (names a folder on this Mac); Bash(x TOKEN) (may hold a secret); and 1 more");
    }
}
