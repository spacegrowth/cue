//! "By the way": a side question about a Claude Code session, answered without touching it (as Claude
//! Code's own /btw is, but shown in Cue). Cue asks a copy of the conversation: resumed and forked,
//! never saved, with no tools and no hooks. The session keeps working, its transcript and chat never
//! show the question, and no new session turns up anywhere. Costs about one turn.

use serde_json::Value;
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

// The optional add-on's part (built in with the `ext` feature).
#[cfg(feature = "ext")]
#[path = "../ext/btw.rs"]
pub(crate) mod ext;

/// The longest a side question may take before Cue gives up on it.
const TIMEOUT_SECS: u64 = 180;

/// What an answer cost: every token it read and wrote (cache reads too), and what Claude Code says that came to.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Spent {
    pub tokens: u64,
    pub usd: f64,
}

/// An answer and what it cost.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    pub text: String,
    pub spent: Spent,
}

/// Ask `question` about a session Cue knows (its origin): Claude Code only, with the model it last used.
pub fn ask_about(origin: &crate::model::Origin, question: &str) -> Result<String, String> {
    ask_copy(origin, &side(question)).map(|a| a.text)
}

/// `prompt`, as it is, to a throwaway copy of a Claude Code session (its origin), with the model it last used:
/// the answer and what it cost. The session never sees it and nothing is saved.
pub fn ask_copy(origin: &crate::model::Origin, prompt: &str) -> Result<Answer, String> {
    if origin.harness != "claude" {
        return Err("By the way works with Claude Code sessions".into());
    }
    let model = (!origin.transcript_path.is_empty()).then(|| crate::logs::steps::model_of(&origin.transcript_path)).flatten();
    if origin.machine.is_empty() {
        return run_full(&claude_line(&origin.session_id, model.as_deref())?, std::path::Path::new(&origin.cwd), prompt);
    }
    // On a machine: its conversation and its folder are there, so Claude Code runs there, over SSH.
    let m = crate::machines::get(&origin.machine).ok_or(format!("{} isn't one of your machines any more (+ New → Machine)", origin.machine))?;
    let line = claude_line(&origin.session_id, model.as_deref())?;
    let cd = if origin.cwd.trim().is_empty() { String::new() } else { format!("cd {} 2>/dev/null || {{ echo NODIR; exit 0; }}\n", crate::machines::remote_dir(&origin.cwd)) };
    let script = format!("{cd}{line}");
    let child = crate::machines::ssh_command_err(&m.host, &script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("couldn't start ssh: {e}"))?;
    let out = asked(child, prompt)?;
    if String::from_utf8_lossy(&out.stdout).trim() == "NODIR" {
        return Err(format!("{} isn't a folder on {}", origin.cwd, m.name));
    }
    reply_full(&out)
}

/// The small model (the limit probe, hub/send_at.rs), with no tools, no hooks and nothing
/// saved, and its own system prompt, so it reads only what it's given.
const SMALL_LINE: &str = r#"exec claude -p --model haiku --no-session-persistence --tools "" --settings '{"disableAllHooks":true}' --system-prompt "Use only what you are given." --output-format json"#;

/// `prompt` to the small model, about the session `session_id`: its answer
/// and what it cost. Every call about one session goes under one fixed id (side_id), nothing saved.
pub fn ask_small(prompt: &str, session_id: &str) -> Result<Answer, String> {
    run_full(&format!("{SMALL_LINE} --session-id {}", side_id(&format!("tasks:{session_id}"))), &std::env::temp_dir(), prompt)
}

/// The session id Cue's small-model calls about one session go under, the same every time: a UUID worked out from
/// `key` (what they're for and the session's id). Claude Code sends a session's id with every request, so with a
/// new one each call anything counting sessions (a proxy, a usage report) would see thousands; this way it sees one
/// per session. It's only a label: nothing is saved under it (--no-session-persistence), so each call still reads
/// only what it's given, and costs the same.
pub fn side_id(key: &str) -> String {
    // FNV-1a, twice with different seeds: the same on every Mac and every build (std's hasher isn't promised to be).
    let fnv = |seed: u64| key.bytes().fold(seed, |h, b| (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3));
    let x = format!("{:016x}{:016x}", fnv(0xcbf2_9ce4_8422_2325), fnv(0x9e37_79b9_7f4a_7c15));
    format!("{}-{}-4{}-a{}-{}", &x[0..8], &x[8..12], &x[13..16], &x[17..20], &x[20..32])
}

/// The Claude Code line that answers: the session resumed as a throwaway fork, no tools, no hooks.
/// Both ids go into a shell line: only the characters ids and model names use.
fn claude_line(session_id: &str, model: Option<&str>) -> Result<String, String> {
    let safe = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.[]".contains(c));
    if !safe(session_id) {
        return Err("not a Claude Code session".into());
    }
    // Quoted: a 1M model's name ends "[1m]", which zsh would take as a file pattern ("no matches found").
    let model = model.filter(|m| safe(m)).map(|m| format!(" --model '{m}'")).unwrap_or_default();
    Ok(format!(
        r#"exec claude -p --resume {session_id} --fork-session --no-session-persistence --tools "" --settings '{{"disableAllHooks":true}}' --output-format json{model}"#
    ))
}

/// Run a Claude Code `line` in `cwd` through your login shell, so `claude` is found as in your terminal, with
/// `prompt` on its stdin (no quoting): the answer and what it cost, or why there isn't one.
fn run_full(line: &str, cwd: &std::path::Path, prompt: &str) -> Result<Answer, String> {
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
    let child = Command::new(shell)
        .args(["-lic", line])
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("couldn't start Claude Code: {e}"))?;
    reply_full(&asked(child, prompt)?)
}

/// A side question as the forked session reads it.
fn side(question: &str) -> String {
    format!("(A side question while you work. Answer it briefly from what you know of this conversation; don't start any work.)\n\n{question}")
}

/// Hand the running Claude Code its prompt on its stdin and wait for it, never longer than TIMEOUT_SECS.
fn asked(child: std::process::Child, prompt: &str) -> Result<std::process::Output, String> {
    asked_for(child, prompt, TIMEOUT_SECS)
}

/// `asked`, waiting up to `secs`.
fn asked_for(mut child: std::process::Child, prompt: &str, secs: u64) -> Result<std::process::Output, String> {
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(prompt.as_bytes());
    }
    // Never hang on it.
    let pid = child.id();
    let done = Arc::new(Mutex::new(false));
    let watch = done.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(secs));
        if !*crate::locking::lock(&watch, "btw: asked") {
            let _ = Command::new("/bin/kill").arg(pid.to_string()).status();
        }
    });
    let out = child.wait_with_output().map_err(|e| e.to_string());
    *crate::locking::lock(&done, "btw: asked") = true;
    out
}

/// What it said: the answer and its cost, or why there isn't one.
fn reply_full(out: &std::process::Output) -> Result<Answer, String> {
    answer_full(&String::from_utf8_lossy(&out.stdout)).ok_or_else(|| {
        let err = String::from_utf8_lossy(&out.stderr).lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string();
        if err.is_empty() { "no answer (it took too long, or Claude Code stopped)".into() } else { err }
    })?
}

/// The answer in Claude Code's JSON result (its last line); an error result as Err.
#[cfg(test)]
fn answer(stdout: &str) -> Option<Result<String, String>> {
    answer_full(stdout).map(|r| r.map(|a| a.text))
}

/// The answer in Claude Code's JSON result (its last line) with what it cost (its usage and total_cost_usd);
/// an error result as Err.
fn answer_full(stdout: &str) -> Option<Result<Answer, String>> {
    let v: Value = stdout.lines().rev().find_map(|l| serde_json::from_str(l.trim()).ok())?;
    let text = v.get("result").and_then(Value::as_str).unwrap_or("").trim().to_string();
    if v.get("is_error").and_then(Value::as_bool).unwrap_or(false) {
        return Some(Err(if text.is_empty() { "Claude Code couldn't answer".into() } else { text }));
    }
    let u = |k: &str| v.pointer(&format!("/usage/{k}")).and_then(Value::as_u64).unwrap_or(0);
    let tokens = u("input_tokens") + u("output_tokens") + u("cache_creation_input_tokens") + u("cache_read_input_tokens");
    let usd = v.get("total_cost_usd").and_then(Value::as_f64).unwrap_or(0.0);
    Some(Ok(Answer { text, spent: Spent { tokens, usd } }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_is_the_result_line_and_an_error_result_says_why() {
        assert_eq!(answer("noise\n{\"type\":\"result\",\"result\":\" Because X. \",\"is_error\":false}\n"), Some(Ok("Because X.".into())));
        assert_eq!(answer("{\"result\":\"No conversation found\",\"is_error\":true}"), Some(Err("No conversation found".into())));
        assert_eq!(answer("not json"), None);
    }

    #[test]
    fn calls_about_one_session_go_under_one_fixed_uuid() {
        let a = side_id("tasks:11cd1602-0504-4ad0-ad40-7c25f40885aa");
        assert_eq!(a, side_id("tasks:11cd1602-0504-4ad0-ad40-7c25f40885aa"), "the same every time");
        assert_ne!(a, side_id("tasks:other"));
        let parts: Vec<&str> = a.split('-').collect();
        assert_eq!(parts.iter().map(|p| p.len()).collect::<Vec<_>>(), vec![8, 4, 4, 4, 12], "{a}");
        assert!(a.chars().all(|c| c == '-' || c.is_ascii_hexdigit()) && parts[2].starts_with('4'), "{a}");
    }

    #[test]
    fn an_answer_says_what_it_cost_cache_reads_included() {
        let a = answer_full(r#"{"result":"ok","is_error":false,"total_cost_usd":0.0123,"usage":{"input_tokens":10,"output_tokens":5,"cache_creation_input_tokens":100,"cache_read_input_tokens":2000}}"#).unwrap().unwrap();
        assert_eq!(a.spent, Spent { tokens: 2115, usd: 0.0123 });
        assert_eq!(answer_full(r#"{"result":"ok"}"#).unwrap().unwrap().spent, Spent::default(), "no usage: nothing counted");
    }

    #[test]
    fn a_1m_model_s_name_is_quoted_so_the_shell_takes_it_as_it_is() {
        let line = claude_line("abc-123", Some("claude-opus-5-5[1m]")).unwrap();
        assert!(line.ends_with(" --model 'claude-opus-5-5[1m]'"), "{line}");
        let out = std::process::Command::new("/bin/zsh").args(["-c", &format!("print -r -- {}", line.split_once(" --model ").unwrap().1)]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "claude-opus-5-5[1m]", "zsh: {}", String::from_utf8_lossy(&out.stderr));
    }

    #[test]
    fn a_model_name_that_could_leave_its_quotes_is_left_off() {
        for bad in ["x' ; rm -rf ~ '", "a b", "a;b", "a$(b)"] {
            let line = claude_line("abc-123", Some(bad)).unwrap();
            assert!(!line.contains("--model"), "{bad}: {line}");
        }
    }

    #[test]
    fn an_id_that_isnt_one_never_reaches_the_shell() {
        assert!(claude_line("x; rm -rf ~", None).is_err());
    }
}
