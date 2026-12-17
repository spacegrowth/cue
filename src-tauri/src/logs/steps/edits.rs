//! Every file a session (and its background agents) edited, read from its whole log.

use super::helper::helper_name;
use super::kind::{claude_shaped, kind_of, translate, Kind};
use serde_json::Value;
use std::collections::HashMap;

/// Every file the session edited or wrote, first edited first, as its log names it: Claude Code's Edit,
/// MultiEdit, Write and NotebookEdit, Codex's apply_patch (every file in a patch; paths relative to the
/// session's folder), Pi's edit and write. The whole log is read.
/// A Claude Code session's background agents edit under their own logs (`<session folder>/subagents/`):
/// those count as the session's edits too, after its own, in the order the agents started.
#[cfg_attr(not(test), allow(dead_code))]
pub fn edited_files(path: &str) -> Vec<String> {
    edited_files_by(path).into_iter().map(|(file, _)| file).collect()
}

/// `edited_files`, each with who edited it: "" for the session itself, else the background agent's
/// description (what the session called it; its type, or its id, when its meta file doesn't say).
/// A file both edited keeps whoever edited it first.
pub fn edited_files_by(path: &str) -> Vec<(String, String)> {
    let kind = kind_of(path);
    let Some(text) = super::kind::read_lossy(path) else { return vec![] };
    let mut patches = HashMap::new();
    let mut out: Vec<(String, String)> = vec![];
    fn add(out: &mut Vec<(String, String)>, p: &str, by: &str) {
        let p = p.trim();
        if !p.is_empty() && !out.iter().any(|(x, _)| x == p) {
            out.push((p.to_string(), by.to_string()));
        }
    }
    let mut scan = |text: &str, by: &str, out: &mut Vec<(String, String)>| {
        for line in text.lines() {
            let Ok(e) = serde_json::from_str::<Value>(line) else { continue };
            for t in translate(kind, &e, &mut patches) {
                for b in t.pointer("/message/content").and_then(Value::as_array).into_iter().flatten() {
                    let name = b.get("name").and_then(Value::as_str).unwrap_or("");
                    if b.get("type").and_then(Value::as_str) == Some("tool_use") && matches!(name, "Edit" | "MultiEdit" | "Write" | "NotebookEdit") {
                        let input = &b["input"];
                        add(out, input.get("file_path").or_else(|| input.get("notebook_path")).and_then(Value::as_str).unwrap_or(""), by);
                    }
                }
            }
        }
    };
    scan(&text, "", &mut out);
    if kind == Kind::Claude {
        for p in agent_logs(path) {
            if let Some(t) = super::kind::read_lossy(&p) {
                scan(&t, &helper_name(&p), &mut out);
            }
        }
    }
    let mut raws: Vec<&String> = patches.values().collect();
    raws.sort();
    for raw in raws {
        for l in raw.lines() {
            for m in ["*** Update File: ", "*** Add File: ", "*** Delete File: ", "*** Move to: "] {
                if let Some(p) = l.strip_prefix(m) {
                    add(&mut out, p, "");
                }
            }
        }
    }
    out
}

/// A Claude Code session's background agents' logs (`<log without .jsonl>/subagents/agent-*.jsonl`), in the order
/// the agents started.
pub fn agent_logs(path: &str) -> Vec<std::path::PathBuf> {
    let Some(folder) = path.strip_suffix(".jsonl") else { return vec![] };
    let mut logs: Vec<(std::time::SystemTime, std::path::PathBuf)> = std::fs::read_dir(std::path::Path::new(folder).join("subagents")).into_iter().flatten().flatten()
        .map(|d| d.path())
        .filter(|p| p.extension().is_some_and(|x| x == "jsonl") && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("agent-")))
        .map(|p| (std::fs::metadata(&p).and_then(|m| m.created().or_else(|_| m.modified())).unwrap_or(std::time::UNIX_EPOCH), p))
        .collect();
    logs.sort();
    logs.into_iter().map(|(_, p)| p).collect()
}

/// The files the session itself changed from `from` until `until` (ms, by each log line's time): what its Edit,
/// MultiEdit, Write and NotebookEdit calls name, and what its shell commands write (logs/shell_writes.rs:
/// relative to its folder, or absolute). Its background agents' logs aren't read: those are its crew's files,
/// counted as theirs (desk/hub/core/desk.rs). A Claude Code, Pi or Codex log (a Codex patch: each file it changes).
pub fn edited_between(path: &str, from: u64, until: u64) -> Vec<String> {
    edited_between_named(path, from, until).into_iter().map(|(f, _)| f).collect()
}

/// `edited_between`, each file with whether the session's own tool call named it (Edit, MultiEdit, Write,
/// NotebookEdit: true) or it's read from a shell command or script (a guess: false). Once named, a file stays so.
pub fn edited_between_named(path: &str, from: u64, until: u64) -> Vec<(String, bool)> {
    edited_between_how(path, from, until).into_iter().map(|(f, how)| (f, how == How::Named)).collect()
}

/// How a file came to be in `edited_between`, weakest last: an edit tool named it, a shell command writes it
/// (`> f`, `sed -i`, `cp`), or only an inline script's text names it (`script_writes`: maybe only read, or a string in
/// test code the script wrote elsewhere, #1271).
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub enum How {
    Named,
    Shell,
    Guess,
}

/// `edited_between`, each file with how its strongest mention came (`How`).
pub fn edited_between_how(path: &str, from: u64, until: u64) -> Vec<(String, How)> {
    let Some(entries) = claude_shaped(path) else { return vec![] };
    let mut out: Vec<(String, How)> = vec![];
    for e in entries {
        let at = crate::logs::transcript::stamp(&e);
        if at < from || at >= until {
            continue;
        }
        // A relative path is taken in the folder this line ran in, when it says (#1253: #1258's holder ran its
        // scripts in src-tauri/src, and desk/lands.rs read as the project's own desk/lands.rs left three files out).
        let here = e.get("cwd").and_then(Value::as_str).filter(|c| c.starts_with('/')).map(|c| c.trim_end_matches('/').to_string());
        for b in e.pointer("/message/content").and_then(Value::as_array).into_iter().flatten().filter(|b| b.get("type").and_then(Value::as_str) == Some("tool_use")) {
            let input = &b["input"];
            let files: Vec<(String, How)> = match b.get("name").and_then(Value::as_str).unwrap_or("") {
                "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => input.get("file_path").or_else(|| input.get("notebook_path")).and_then(Value::as_str).map(|f| (f.to_string(), How::Named)).into_iter().collect(),
                "Bash" => input.get("command").and_then(Value::as_str).map(|c| {
                    let shell = crate::logs::shell_writes::writes(c);
                    let guess: Vec<(String, How)> = script_writes_in(c).into_iter().filter(|f| !shell.contains(f)).map(|f| (f, How::Guess)).collect();
                    shell.into_iter().map(|f| (f, How::Shell)).chain(guess).collect()
                }).unwrap_or_default(),
                _ => vec![],
            };
            let files = files.into_iter().map(|(f, how)| match &here {
                Some(dir) if !f.starts_with('/') => (format!("{dir}/{}", f.trim_start_matches("./")), how),
                _ => (f, how),
            });
            for (f, how) in files.filter(|(f, _)| !f.trim().is_empty()) {
                match out.iter_mut().find(|(o, _)| *o == f) {
                    Some(o) if how < o.1 => o.1 = how,
                    Some(_) => {}
                    None => out.push((f, how)),
                }
            }
        }
    }
    out
}

/// What one of the session's own edit calls put in a file (#770): an Edit's (or one MultiEdit part's) old and new
/// text, or a Write's whole content (`whole`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wrote {
    pub file: String,
    pub old: String,
    pub new: String,
    pub whole: bool,
}

impl Wrote {
    /// The file's `text` still holds what this call put there: a Write's content is the whole file; an Edit's new
    /// text is in it (a deletion: its old text no longer is). Never for an Edit with neither to go by.
    pub fn still_in(&self, text: &str) -> bool {
        if self.whole {
            return text == self.new;
        }
        if !self.new.is_empty() {
            return text.contains(&self.new);
        }
        !self.old.is_empty() && !text.contains(&self.old)
    }
}

/// What the session's own Edit, MultiEdit and Write calls wrote from `from` until `until` (ms), in order (#770). Only
/// calls the session itself made, not shell guesses, and none that failed or Cue stopped (its result an error): a file
/// is credited to it only for what it surely wrote. A Claude Code, Pi or Codex log (a Codex patch: each hunk's text, a
/// file it adds whole).
pub fn writes_between(path: &str, from: u64, until: u64) -> Vec<Wrote> {
    let Some(entries) = claude_shaped(path) else { return vec![] };
    let blocks = |e: &Value| e.pointer("/message/content").and_then(Value::as_array).cloned().unwrap_or_default();
    let failed: std::collections::HashSet<String> = entries.iter().flat_map(blocks)
        .filter(|b| b.get("type").and_then(Value::as_str) == Some("tool_result") && b.get("is_error").and_then(Value::as_bool) == Some(true))
        .filter_map(|b| b.get("tool_use_id").and_then(Value::as_str).map(str::to_string))
        .collect();
    let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let mut out: Vec<Wrote> = vec![];
    for e in &entries {
        let at = crate::logs::transcript::stamp(e);
        if at < from || at >= until {
            continue;
        }
        for b in blocks(e).iter().filter(|b| b.get("type").and_then(Value::as_str) == Some("tool_use")) {
            if b.get("id").and_then(Value::as_str).is_some_and(|id| failed.contains(id)) {
                continue;
            }
            let input = &b["input"];
            let file = s(input, "file_path");
            if file.trim().is_empty() {
                continue;
            }
            // A relative path (a Pi's, a Codex patch's) in the folder its line ran in, as `edited_between_how` takes
            // it: the Desk compares these with full paths (desk/hub/landing/commit.rs, own_work.rs).
            let file = match e.get("cwd").and_then(Value::as_str).filter(|c| c.starts_with('/')) {
                Some(dir) if !file.starts_with('/') => format!("{}/{}", dir.trim_end_matches('/'), file.trim_start_matches("./")),
                _ => file,
            };
            match b.get("name").and_then(Value::as_str).unwrap_or("") {
                "Edit" if input.get("edits").is_none() => out.push(Wrote { file, old: s(input, "old_string"), new: s(input, "new_string"), whole: false }),
                // A Pi edit (pi.rs) carries its replacements as MultiEdit's parts.
                "Edit" | "MultiEdit" => {
                    for p in input.get("edits").and_then(Value::as_array).into_iter().flatten() {
                        out.push(Wrote { file: file.clone(), old: s(p, "old_string"), new: s(p, "new_string"), whole: false });
                    }
                }
                "Write" => out.push(Wrote { file, old: String::new(), new: s(input, "content"), whole: true }),
                _ => {}
            }
        }
    }
    out
}

/// `script_writes`, each path as seen from where the command started: a script run after `cd` writes there.
pub(crate) fn script_writes_in(command: &str) -> Vec<String> {
    use crate::logs::shell_writes::{from_dir, runs_in};
    let here = runs_in(command);
    script_writes(command).into_iter().filter_map(|p| from_dir(here.as_deref(), &p)).collect()
}

/// The paths an inline script (a Python heredoc, say) may write: when it opens a file to write (`open(…, 'w')`,
/// `write_text`), each quoted string in it that reads as a file path (a name with an extension, no spaces).
/// SHORTCUT: what it names, not what it wrote: a path it only read, or one named in the text it writes, is in too
/// (`How::Guess`). An item's own files keep one only when its change since HEAD is in the session's words
/// (desk/hub/landing/commit.rs `written_in`, #1271); a real reader would follow the script's variables.
fn script_writes(command: &str) -> Vec<String> {
    let writes = ["'w')", "\"w\")", "'a')", "\"a\")", "write_text(", "write_bytes("].iter().any(|m| command.contains(m));
    if !writes {
        return vec![];
    }
    let mut out: Vec<String> = vec![];
    for q in ['\'', '"'] {
        for (k, s) in command.split(q).enumerate() {
            let named = k % 2 == 1 && !s.is_empty() && s.len() < 200 && !s.contains(char::is_whitespace) && !s.contains(['*', '$', '\\', '(', ')', '{', '}', '<', '>', '|', ',', ';'])
                && std::path::Path::new(s).extension().is_some_and(|e| e.len() <= 8 && e.to_str().is_some_and(|e| e.chars().all(|c| c.is_ascii_alphanumeric())))
                && (s.contains('/') || s.starts_with(|c: char| c.is_ascii_alphanumeric()));
            if named && !out.iter().any(|o| o == s) {
                out.push(s.to_string());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{script_writes, script_writes_in};

    #[test]
    fn a_script_that_writes_names_its_files_and_one_that_only_reads_names_none() {
        let edit = "python3 - <<'EOF'\np='src/hub/desk.rs'\ns=open(p).read()\nopen(p,'w').write(s.replace('a b', 'x'))\nopen(\"ui/desk.js\", \"w\")\nEOF";
        assert_eq!(script_writes(edit), ["src/hub/desk.rs", "ui/desk.js"]);
        assert!(script_writes("python3 -c \"print(open('src/hub/desk.rs').read())\"").is_empty());
    }

    /// A relative path a command names is taken in the folder its log line ran in (#1253: #1258's holder ran its
    /// scripts in src-tauri/src); without one, as the command said it.
    #[test]
    fn a_shell_write_is_taken_in_the_folder_its_line_ran_in() {
        let dir = std::env::temp_dir().join(format!("cue-edits-cwd-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let log = dir.join("s.jsonl");
        let line = |cwd: Option<&str>, cmd: &str| {
            let mut e = serde_json::json!({ "type": "assistant", "timestamp": "2026-12-02T11:17:06Z", "message": { "content": [{ "type": "tool_use", "name": "Bash", "input": { "command": cmd } }] } });
            if let Some(c) = cwd {
                e["cwd"] = c.into();
            }
            e.to_string()
        };
        let script = "python3 - <<'E'\np='desk/lands.rs'; s=open(p).read()\nopen(p,'w').write(s)\nE";
        std::fs::write(&log, [line(Some("/r/src-tauri/src"), script), line(Some("/r"), "echo x > ./top.txt"), line(None, "echo y > bare.txt")].join("\n") + "\n").unwrap();
        let got: Vec<String> = super::edited_between(&log.to_string_lossy(), 0, u64::MAX);
        assert_eq!(got, ["/r/src-tauri/src/desk/lands.rs", "/r/top.txt", "bare.txt"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What a script's text only names is a guess; a shell write or an edit tool is surer, and the surest mention wins
    /// (#1271).
    #[test]
    fn how_a_file_was_named_keeps_the_surest() {
        let dir = std::env::temp_dir().join(format!("cue-edits-how-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let log = dir.join("s.jsonl");
        let line = |name: &str, input: serde_json::Value| serde_json::json!({ "type": "assistant", "timestamp": "2026-12-02T11:17:06Z", "message": { "content": [{ "type": "tool_use", "name": name, "input": input }] } }).to_string();
        let script = "python3 - <<'E'\nopen('t.rs','w').write(\"x = 'named.rs'; y = 'both.rs'\")\nE";
        std::fs::write(&log, [line("Bash", serde_json::json!({ "command": script })), line("Bash", serde_json::json!({ "command": "echo x > out.txt" })), line("Edit", serde_json::json!({ "file_path": "both.rs" }))].join("\n") + "\n").unwrap();
        let got = super::edited_between_how(&log.to_string_lossy(), 0, u64::MAX);
        use super::How::*;
        assert_eq!(got, [("t.rs".to_string(), Guess), ("named.rs".to_string(), Guess), ("both.rs".to_string(), Named), ("out.txt".to_string(), Shell)]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_script_run_after_cd_names_its_files_where_it_ran() {
        let edit = |cd: &str| format!("{cd}python3 - <<'EOF'\np='ui/addon.js'\nopen(p,'w').write('x')\nEOF");
        assert_eq!(script_writes_in(&edit("cd /work/addon/mac && ")), ["/work/addon/mac/ui/addon.js"]);
        assert_eq!(script_writes_in(&edit("cd mac; ")), ["mac/ui/addon.js"]);
        assert_eq!(script_writes_in(&edit("")), ["ui/addon.js"]);
        assert!(script_writes_in(&edit("cd \"$DIR\" && ")).is_empty(), "where it ran can't be told");
    }
}

/// Where a session worked from `from` until `until` (ms, by each log line's time), as its log says: each folder
/// Claude Code noted it in (each line's `cwd`), and each commit its shell commands made, read from git's own line
/// for it ("[fix-grip b4d4e28] The grip…": the branch, "detached HEAD" for none, and the short hash), with the
/// folder it was made from. Not its background agents': their work is its crew's. A Claude Code, Pi or Codex log.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Worked {
    pub folders: Vec<String>,
    /// (folder, branch, short hash).
    pub commits: Vec<(String, String, String)>,
}

pub fn worked_between(path: &str, from: u64, until: u64) -> Worked {
    let mut out = Worked::default();
    let Some(entries) = claude_shaped(path) else { return out };
    let mut commits_by: Vec<String> = Vec::new();
    for e in entries {
        let at = crate::logs::transcript::stamp(&e);
        if at < from || at >= until {
            continue;
        }
        // Its trailing slash off, the top folder ("/") kept as it is.
        let raw = e.get("cwd").and_then(Value::as_str).unwrap_or("");
        let cwd = match raw.trim_end_matches('/') {
            "" if raw.starts_with('/') => "/".to_string(),
            c => c.to_string(),
        };
        if !cwd.is_empty() && !out.folders.contains(&cwd) {
            out.folders.push(cwd.clone());
        }
        for b in e.pointer("/message/content").and_then(Value::as_array).into_iter().flatten() {
            match b.get("type").and_then(Value::as_str) {
                Some("tool_use") if b.get("name").and_then(Value::as_str) == Some("Bash") => {
                    let c = b.pointer("/input/command").and_then(Value::as_str).unwrap_or("");
                    if c.contains("commit") || c.contains("merge") || c.contains("cherry-pick") {
                        commits_by.push(b.get("id").and_then(Value::as_str).unwrap_or("").to_string());
                    }
                }
                Some("tool_result") if b.get("tool_use_id").and_then(Value::as_str).is_some_and(|id| commits_by.iter().any(|c| c == id)) => {
                    let said = match &b["content"] {
                        Value::String(s) => s.clone(),
                        Value::Array(a) => a.iter().filter_map(|p| p.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join("\n"),
                        _ => String::new(),
                    };
                    for (branch, sha) in said.lines().filter_map(commit_line) {
                        if !out.commits.iter().any(|(_, _, s)| *s == sha) {
                            out.commits.push((cwd.clone(), branch, sha));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// git's line for a commit it made, "[<branch> (root-commit) <hash>] <subject>": the branch and the hash.
fn commit_line(l: &str) -> Option<(String, String)> {
    let inner = l.trim_start().strip_prefix('[')?;
    let (inner, rest) = inner.split_once(']')?;
    if !rest.starts_with(' ') {
        return None;
    }
    let mut words: Vec<&str> = inner.split_whitespace().collect();
    let sha = words.pop()?;
    if !(7..=40).contains(&sha.len()) || !sha.bytes().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()) {
        return None;
    }
    if words.last() == Some(&"(root-commit)") {
        words.pop();
    }
    (!words.is_empty()).then(|| (words.join(" "), sha.to_string()))
}

#[cfg(test)]
mod worked_tests {
    use super::commit_line;

    #[test]
    fn gits_line_for_a_commit_gives_its_branch_and_hash() {
        assert_eq!(commit_line("[fix-grip b4d4e28] The grip (#455)"), Some(("fix-grip".into(), "b4d4e28".into())));
        assert_eq!(commit_line("[detached HEAD 0a1b2c3] x"), Some(("detached HEAD".into(), "0a1b2c3".into())));
        assert_eq!(commit_line("[main (root-commit) 0a1b2c3] first"), Some(("main".into(), "0a1b2c3".into())));
        assert_eq!(commit_line("[1/3] building"), None);
        assert_eq!(commit_line("[WARN abcdefg]x"), None);
    }
}
