//! "By the way": a side question about a Claude Code, Pi or Codex session, answered without touching it (as Claude
//! Code's own /btw is, but shown in Cue). Cue asks a copy of the conversation: resumed and forked,
//! never saved, with no tools and no hooks. The session keeps working, its transcript and chat never
//! show the question, and no new session turns up anywhere. Costs about one turn.
//! Pi can't fork without saving (`--fork` refuses `--no-session`), so its conversation file is copied into a
//! folder of its own, asked there, and the folder removed: the session's own file is only ever read.
//! Codex forks it through its app server without saving anything (btw_codex.rs).

use serde_json::Value;
use std::process::Command;

// A loop's reviewer (btw_loops.rs).
#[path = "btw_loops.rs"]
pub(crate) mod loops;
// Codex's way (#1713): an ephemeral fork through its app server.
#[path = "btw_codex.rs"]
mod codex;
// Tests: what a session's agent writes when asked, played to Cue's own reading of it (#1745).
#[cfg(test)]
#[path = "btw_stand.rs"]
pub(crate) mod stand;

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

/// Ask `question` about a session Cue knows (its origin): Claude Code, Pi or Codex, with the model it last used.
/// An answer always has words in it; when there are none, Err says why (#1745: a blank answer showed as nothing).
pub fn ask_about(origin: &crate::model::Origin, question: &str) -> Result<String, String> {
    match ask_copy(origin, &side(question)) {
        Ok(a) if !a.text.trim().is_empty() => Ok(a.text),
        Ok(_) => Err(format!("{} gave no answer", agent_name(&origin.harness))),
        Err(e) if e.trim().is_empty() => Err(format!("{} gave no answer, and no reason", agent_name(&origin.harness))),
        Err(e) => Err(e),
    }
}

/// The window's "By the way" about session `session_id`: `ask_about`, with a line in sends.log for each ask (which
/// agent, where, how long, and the answer's length or why there was none), so an ask that went wrong can be traced.
pub fn ask_session(hub: &crate::hub::Hub, session_id: &str, question: &str) -> Result<String, String> {
    let start = crate::clock::now_ms();
    let origin = hub.session_origin(session_id);
    let r = origin.as_ref().ok_or_else(|| "that session is gone".to_string()).and_then(|o| ask_about(o, question));
    let who = origin.map(|o| if o.machine.is_empty() { o.harness } else { format!("{}@{}", o.harness, o.machine) }).unwrap_or_default();
    crate::send_timing::write(&log_line(session_id, &who, crate::clock::now_ms().saturating_sub(start), &r));
    r
}

/// The sends.log line for one ask about `sid` (`who`: its agent, and machine) that took `ms`.
fn log_line(sid: &str, who: &str, ms: u64, r: &Result<String, String>) -> String {
    let how = match r {
        Ok(a) => format!("answered ({} chars)", a.chars().count()),
        Err(e) => format!("NO ANSWER: {}", e.replace('\n', " ")),
    };
    format!("{} btw {sid} {who} {:.1}s {how}", crate::send_timing::stamp(crate::clock::now_ms()), ms as f64 / 1000.0)
}

/// The agent by the name its errors give it.
fn agent_name(harness: &str) -> &'static str {
    match harness {
        "pi" => "Pi",
        "codex" => "Codex",
        _ => "Claude Code",
    }
}

/// `prompt` to a throwaway copy of a Pi session (its origin), with the model it last used: the answer and what
/// it cost. Its conversation file is copied to a new folder, asked there with no tools, no extensions (so not
/// Cue's: it never asks for permission or reaches Cue), no skills and no context files, and the folder removed.
/// On a machine its conversation is there, so Pi runs there, over SSH.
fn ask_pi(origin: &crate::model::Origin, prompt: &str) -> Result<Answer, String> {
    let model = (!origin.transcript_path.is_empty()).then(|| crate::hosted::pi_models::from_log(&origin.transcript_path)).flatten();
    if origin.machine.is_empty() {
        let log = if origin.transcript_path.is_empty() { crate::hub::pi_log(&origin.session_id) } else { Some(origin.transcript_path.clone()) };
        let log = log.filter(|l| !l.is_empty() && std::path::Path::new(l).is_file()).ok_or("Pi hasn't written this conversation yet: ask once it has replied")?;
        // The copy is made and removed here, and Pi runs as the shell itself (exec): a side question that takes too
        // long ends Pi with it, and its copy still goes.
        let dir = std::env::temp_dir().join(format!("cue-btw.{}.{}", std::process::id(), crate::clock::now_ms()));
        std::fs::create_dir_all(&dir).map_err(|e| format!("couldn't copy its conversation: {e}"))?;
        let side = dir.join("side.jsonl");
        let asked = std::fs::copy(&log, &side).map_err(|e| format!("couldn't copy its conversation: {e}")).and_then(|_| {
            let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
            let cwd = Some(std::path::PathBuf::from(&origin.cwd)).filter(|d| !origin.cwd.is_empty() && d.is_dir()).unwrap_or_else(std::env::temp_dir);
            let line = format!("exec {}", pi_line(&side.to_string_lossy(), &dir.to_string_lossy(), model.as_deref()));
            let mut c = Command::new(shell);
            c.args(["-lic", &line]).current_dir(cwd).env_remove(crate::hosted::HOSTED_ENV);
            asked_for(&mut c, prompt, TIMEOUT_SECS).map_err(|e| format!("couldn't start Pi: {e}"))
        });
        let _ = std::fs::remove_dir_all(&dir);
        return pi_reply(&asked?);
    }
    let m = crate::machines::get(&origin.machine).ok_or(format!("{} isn't one of your machines any more (+ New → Machine)", origin.machine))?;
    // Found there by its id: the path Cue holds for a machine's session may be Cue's own copy of it.
    let cd = if origin.cwd.trim().is_empty() { String::new() } else { format!("cd {} 2>/dev/null\n", crate::machines::remote_dir(&origin.cwd)) };
    let script = pi_script(&origin.session_id, None, model.as_deref(), &cd)?;
    let out = asked_for(&mut crate::machines::ssh_command_err(&m.host, &script), prompt, TIMEOUT_SECS).map_err(|e| format!("couldn't start ssh: {e}"))?;
    pi_reply(&out)
}

/// The /bin/sh script that asks a copy of Pi session `session_id`: its conversation `log` (else found by its id in
/// Pi's sessions folder) copied into a new folder, Pi asked there (the prompt on its stdin), the folder removed
/// whatever happens. `pre`: run first (going to the session's folder). Says NOLOG when there's no conversation.
fn pi_script(session_id: &str, log: Option<&str>, model: Option<&str>, pre: &str) -> Result<String, String> {
    if session_id.is_empty() || !session_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("not a Pi session".into());
    }
    let q = crate::safe_git::sh_quote;
    let find = format!(r#"f=$(find "${{PI_CODING_AGENT_DIR:-$HOME/.pi/agent}}/sessions" -name '*_{session_id}.jsonl' 2>/dev/null | head -n 1)"#);
    let file = log.map_or(find, |l| format!("f={}", q(l)));
    let pi = pi_line("$d/side.jsonl", "$d", model).replace("'$d/side.jsonl'", r#""$d/side.jsonl""#).replace("'$d'", r#""$d""#);
    // Removed when ssh drops too (Cue gave up waiting), not only at a normal end.
    Ok(format!(
        r#"[ -r "$HOME/.cue/env.sh" ] && . "$HOME/.cue/env.sh"
unset CUE_HOSTED
{pre}{file}
[ -n "$f" ] && [ -r "$f" ] || {{ echo NOLOG; exit 0; }}
d=$(mktemp -d "${{TMPDIR:-/tmp}}/cue-btw.XXXXXX") || exit 1
trap 'rm -rf "$d"' EXIT
trap 'rm -rf "$d"; exit 1' HUP INT TERM
cp "$f" "$d/side.jsonl" || exit 1
{pi}"#
    ))
}

/// Pi asked about the conversation copy `side` (in the folder `dir`, where anything it writes stays), with no tools,
/// no extensions, no skills and no context files: the answer as JSON lines.
fn pi_line(side: &str, dir: &str, model: Option<&str>) -> String {
    let q = crate::safe_git::sh_quote;
    let safe = |m: &&str| !m.is_empty() && m.chars().all(|c| c.is_ascii_alphanumeric() || "-_./:[]".contains(c));
    let model = model.filter(safe).map(|m| format!(" --model {}", q(m))).unwrap_or_default();
    format!("pi -p --mode json --session {} --session-dir {} --no-tools --no-extensions --no-skills --no-prompt-templates --no-context-files --no-approve --offline{model}", q(side), q(dir))
}

/// What Pi said: the answer and its cost, or why there isn't one.
fn pi_reply(a: &Asked) -> Result<Answer, String> {
    let stdout = String::from_utf8_lossy(&a.out.stdout);
    if stdout.lines().any(|l| l.trim() == "NOLOG") {
        return Err("Cue can't find this Pi session's conversation".into());
    }
    // Pi says why first ("No API key found for …"), then where its docs are.
    pi_answer(&stdout).ok_or_else(|| no_answer(a, "Pi", false))?
}

/// The answer in Pi's `--mode json` output: its `agent_end` line's last assistant message, with what every
/// assistant message in it cost (`usage.totalTokens`, `usage.cost.total`); one that ended in an error as Err.
fn pi_answer(stdout: &str) -> Option<Result<Answer, String>> {
    let end: Value = stdout.lines().rev().filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok()).find(|v| v["type"] == "agent_end")?;
    let said: Vec<&Value> = end["messages"].as_array()?.iter().filter(|m| m["role"] == "assistant").collect();
    let last = said.last()?;
    if matches!(last["stopReason"].as_str(), Some("error" | "aborted")) {
        let why = last["errorMessage"].as_str().unwrap_or("").trim();
        return Some(Err(if why.is_empty() { "Pi couldn't answer".into() } else { why.to_string() }));
    }
    let text = last["content"].as_array().map(|c| c.iter().filter(|p| p["type"] == "text").filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("")).unwrap_or_default();
    let tokens = said.iter().map(|m| m.pointer("/usage/totalTokens").and_then(Value::as_u64).unwrap_or(0)).sum();
    let usd = said.iter().map(|m| m.pointer("/usage/cost/total").and_then(Value::as_f64).unwrap_or(0.0)).sum();
    Some(Ok(Answer { text: text.trim().to_string(), spent: Spent { tokens, usd } }))
}

/// `prompt`, as it is, to a throwaway copy of a Claude Code, Pi or Codex session (its origin), with the model it last
/// used: the answer and what it cost. The session never sees it and nothing is saved.
pub fn ask_copy(origin: &crate::model::Origin, prompt: &str) -> Result<Answer, String> {
    #[cfg(test)]
    if let Some(r) = stand::answer(origin, prompt) {
        return r;
    }
    if origin.harness == "pi" {
        return ask_pi(origin, prompt);
    }
    if origin.harness == "codex" {
        return codex::ask_codex(origin, prompt, TIMEOUT_SECS);
    }
    if origin.harness != "claude" {
        return Err("By the way works with Claude Code, Pi and Codex sessions".into());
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
    let out = asked_for(&mut crate::machines::ssh_command_err(&m.host, &script), prompt, TIMEOUT_SECS).map_err(|e| format!("couldn't start ssh: {e}"))?;
    if String::from_utf8_lossy(&out.out.stdout).trim() == "NODIR" {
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
    let out = asked_for(Command::new(shell).args(["-lic", line]).current_dir(cwd), prompt, TIMEOUT_SECS).map_err(|e| format!("couldn't start Claude Code: {e}"))?;
    reply_full(&out)
}

/// A side question as the forked session reads it.
fn side(question: &str) -> String {
    format!("(A side question while you work. Answer it briefly from what you know of this conversation; don't start any work.)\n\n{question}")
}

/// Run Claude Code (`c`) with `prompt` as its input and wait for it, ended after `secs`: what it wrote. Through
/// files, never pipes (cue_host::child::run_fed): over a pipe it never saw the prompt end, nor Cue the answer.
fn asked_for(c: &mut Command, prompt: &str, secs: u64) -> std::io::Result<Asked> {
    cue_host::child::run_fed(c, prompt.as_bytes(), std::time::Duration::from_secs(secs)).map(|fed| Asked { too_long: fed.timed_out.then_some(secs), out: fed.output })
}

/// What an agent asked by `asked_for` wrote, and the limit it was ended at for running past it.
pub(crate) struct Asked {
    pub(crate) out: std::process::Output,
    pub(crate) too_long: Option<u64>,
}

/// What it said: the answer and its cost, or why there isn't one.
fn reply_full(a: &Asked) -> Result<Answer, String> {
    answer_full(&String::from_utf8_lossy(&a.out.stdout)).ok_or_else(|| no_answer(a, "Claude Code", true))?
}

/// Why `agent` wrote no answer: it ran out of time, else the line its error output ends with (`last`; else the first),
/// else that it stopped.
fn no_answer(a: &Asked, agent: &str, last: bool) -> String {
    if let Some(secs) = a.too_long {
        return format!("{agent} didn't answer within {secs} s, so Cue stopped it");
    }
    let err = String::from_utf8_lossy(&a.out.stderr);
    let mut lines = err.lines().map(str::trim).filter(|l| !l.is_empty());
    let why = if last { lines.next_back() } else { lines.next() };
    why.map_or_else(|| format!("{agent} stopped without an answer"), str::to_string)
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
        assert!(pi_script("x; rm -rf ~", None, None, "").is_err());
        assert!(pi_script("", None, None, "").is_err());
    }

    /// Pi 0.87's `-p --mode json` output, trimmed (a real run's last lines).
    const PI_OUT: &str = r#"{"type":"session","version":3,"id":"01a275e5-8d6f-7545-bca2-776449c1732a"}
{"type":"message_end","message":{"role":"assistant","content":[{"type":"text","text":"pineapple-42"}]}}
{"type":"agent_end","messages":[{"role":"user","content":[{"type":"text","text":"What was the code word?"}]},{"role":"assistant","content":[{"type":"text","text":" pineapple-42 "}],"provider":"deepseek","model":"deepseek-flash","usage":{"input":247,"output":5,"cacheRead":256,"cacheWrite":0,"reasoning":0,"totalTokens":508,"cost":{"input":0.0000741,"output":0.000006,"cacheRead":0.000001536,"cacheWrite":0,"total":0.00008163599999999999}},"stopReason":"stop"}],"willRetry":false}
{"type":"agent_settled"}"#;

    #[test]
    fn a_pi_answer_is_its_last_assistant_message_with_what_it_cost() {
        let a = pi_answer(PI_OUT).unwrap().unwrap();
        assert_eq!(a.text, "pineapple-42");
        assert_eq!(a.spent.tokens, 508);
        assert!((a.spent.usd - 0.0000816).abs() < 1e-7, "{}", a.spent.usd);
        let failed = r#"{"type":"agent_end","messages":[{"role":"assistant","content":[],"stopReason":"error","errorMessage":"429 rate limited"}]}"#;
        assert_eq!(pi_answer(failed), Some(Err("429 rate limited".into())));
        assert_eq!(pi_answer("{\"type\":\"session\"}\n"), None, "no agent_end: Pi stopped before answering");
    }

    #[test]
    fn a_pi_model_that_could_leave_its_quotes_is_left_off() {
        let s = pi_script("abc-123", Some("/x"), Some("deepseek/deepseek-flash:high"), "").unwrap();
        assert!(s.ends_with(" --model 'deepseek/deepseek-flash:high'"), "{s}");
        for bad in ["x' ; rm -rf ~ '", "a b", "a$(b)"] {
            assert!(!pi_script("abc-123", Some("/x"), Some(bad), "").unwrap().contains("--model"), "{bad}");
        }
    }

    /// A stand-in `claude` (on PATH, never SHELL): a side question about a Claude Code session forks it for one answer,
    /// saves nothing and reads the question from its input, on the model the session last used.
    #[test]
    fn a_claude_side_question_asks_a_fork_that_saves_nothing_and_comes_back_answered() {
        let root = std::env::temp_dir().join(format!("cue-btw-claude-{}-{}", std::process::id(), crate::model::now_ms()));
        let bin = root.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let seen = root.join("seen");
        let fake = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" > '{}'\nq=$(cat)\nprintf '{{\"type\":\"result\",\"result\":\"got: %s\",\"is_error\":false}}\\n' \"$q\"\n",
            seen.display()
        );
        std::fs::write(bin.join("claude"), fake).unwrap();
        std::process::Command::new("chmod").args(["+x", &bin.join("claude").to_string_lossy()]).status().unwrap();
        let line = claude_line("abc-123", Some("claude-opus-4-6[1m]")).unwrap();
        let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default());
        let out = asked_for(Command::new("/bin/sh").args(["-c", &line]).env("PATH", path), "why X?", 30).unwrap();
        assert_eq!(reply_full(&out).map(|a| a.text), Ok("got: why X?".to_string()), "{}", String::from_utf8_lossy(&out.out.stderr));
        let args = std::fs::read_to_string(&seen).unwrap();
        for flag in ["-p --resume abc-123 --fork-session --no-session-persistence", "--output-format json", "--model claude-opus-4-6[1m]"] {
            assert!(args.contains(flag), "{flag}: {args}");
        }
        assert!(claude_line("a b; rm", None).is_err(), "only a session id goes on its line");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A stand-in `pi` that writes to the conversation it's given (as Pi does) and answers: the session's own
    /// file stays byte for byte as it was, the copy's folder is gone afterwards, and nothing of Cue's reaches it.
    #[test]
    fn a_pi_side_question_asks_a_copy_and_leaves_the_session_s_file_as_it_was() {
        let root = std::env::temp_dir().join(format!("cue-btw-pi-{}-{}", std::process::id(), crate::model::now_ms()));
        let (bin, tmp, home) = (root.join("bin"), root.join("tmp"), root.join("home"));
        for d in [&bin, &tmp, &home] {
            std::fs::create_dir_all(d).unwrap();
        }
        let log = root.join("2026-01-01T00-00-00-000Z_abc-123.jsonl");
        let before = "{\"type\":\"session\",\"id\":\"abc-123\"}\n{\"type\":\"model_change\",\"provider\":\"p\",\"modelId\":\"m\"}\n";
        std::fs::write(&log, before).unwrap();
        let seen = root.join("seen");
        let fake = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" \"hosted=${{CUE_HOSTED:-}}\" > '{}'\nwhile [ $# -gt 0 ]; do [ \"$1\" = --session ] && f=$2; shift; done\nq=$(cat)\nprintf 'asked\\n' >> \"$f\"\necho '{{\"type\":\"agent_end\",\"messages\":[{{\"role\":\"assistant\",\"content\":[{{\"type\":\"text\",\"text\":\"ok\"}}],\"stopReason\":\"stop\"}}]}}'\n",
            seen.display()
        );
        std::fs::write(bin.join("pi"), fake).unwrap();
        std::process::Command::new("chmod").args(["+x", &bin.join("pi").to_string_lossy()]).status().unwrap();
        let script = pi_script("abc-123", Some(&log.to_string_lossy()), Some("p/m"), "").unwrap();
        let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default());
        let mut c = Command::new("/bin/sh");
        c.args(["-c", &script]).env("PATH", path).env("HOME", &home).env("TMPDIR", &tmp).env("CUE_HOSTED", "1");
        let out = asked_for(&mut c, "a question", 30).unwrap();
        assert_eq!(pi_reply(&out).map(|a| a.text), Ok("ok".to_string()), "{}", String::from_utf8_lossy(&out.out.stderr));
        assert_eq!(std::fs::read_to_string(&log).unwrap(), before, "the session's own file is untouched");
        assert_eq!(std::fs::read_dir(&tmp).unwrap().count(), 0, "the copy's folder is removed");
        let args = std::fs::read_to_string(&seen).unwrap();
        for flag in ["-p --mode json", "--no-tools", "--no-extensions", "--no-context-files", "--model p/m", "hosted=\n"] {
            assert!(args.contains(flag), "{flag}: {args}");
        }
        assert!(!args.contains(&log.to_string_lossy().into_owned()), "Pi is given the copy, never the session's file: {args}");
        let gone = pi_script("abc-123", Some(&root.join("none.jsonl").to_string_lossy()), None, "").unwrap();
        let out = asked_for(Command::new("/bin/sh").args(["-c", &gone]).env("HOME", &home), "q", 30).unwrap();
        assert_eq!(pi_reply(&out), Err("Cue can't find this Pi session's conversation".into()));
        let _ = std::fs::remove_dir_all(&root);
    }
}
