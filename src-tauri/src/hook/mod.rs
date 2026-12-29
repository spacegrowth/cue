//! The hook Claude Code and Codex run (their hook protocols match), built into Cue's own binary so
//! it needs nothing installed (no Python on a fresh Mac):
//!
//!   cue hook <event> [claude|codex]
//!
//!   permission  PermissionRequest  -> ask Cue and wait; print the decision JSON
//!   stop        Stop               -> tell Cue "finished, waiting for you"
//!   prompt      UserPromptSubmit   -> tell Cue you're back (clears the waiting card)
//!   end         SessionEnd         -> tell Cue the session is gone
//!   compact     PreCompact         -> tell Cue it's compacting (Claude Code)
//!   notice      Notification       -> a prompt is showing in its terminal that never reached Cue (Claude Code)
//!   guard       PreToolUse         -> Ask me before: a push, a release or deleting files waits on your yes (this Mac);
//!                                     a Desk item's session stays in its copy and tests as its Desk's Tests setting says
//!
//! Never gets in the agent's way: if Cue isn't running or anything goes wrong, it exits 0 with no
//! output and the agent carries on with its normal terminal prompt.

mod agent_proc;
pub(crate) mod patch;
pub(crate) mod scratch;
pub(crate) mod slow;

use serde_json::{json, Map, Value};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;
// Which agent ran the hook and whether Cue started it (agent_proc.rs), where its callers have always found it.
pub(crate) use agent_proc::{chain_started_by_cue, hosted_here};
use agent_proc::*;

/// How long to wait for a restarting Cue before giving up on a pending question.
const RECONNECT_FOR_MS: u64 = 15 * 60_000;
/// How long between tries to reach a restarting Cue.
const RETRY_MS: u64 = 2_000;

/// RECONNECT_FOR_MS, or CUE_HOOK_RECONNECT_FOR seconds when that's set (the hook's tests wait seconds, not minutes).
fn reconnect_for_ms() -> u64 {
    std::env::var("CUE_HOOK_RECONNECT_FOR").ok().and_then(|s| s.trim().parse::<u64>().ok()).map_or(RECONNECT_FOR_MS, |secs| secs * 1000)
}
/// Entry point for `cue hook …`. Always returns normally; the caller exits 0. A run over a second is written to
/// hooks.log, step by step (slow.rs).
pub fn main(args: &[String]) {
    run(args);
    slow::finish();
}

fn run(args: &[String]) {
    let event = args.first().map(String::as_str).unwrap_or("permission");
    let harness = args.get(1).map(String::as_str).unwrap_or("claude");
    let mut input = String::new();
    if std::io::stdin().read_to_string(&mut input).is_err() {
        return;
    }
    slow::step("reading its input");
    let Ok(p) = serde_json::from_str::<Value>(&input) else { return };
    let hosted = hosted_hook(event, harness, &p);
    slow::about(&s(&p, "session_id"), hosted);
    // Something you said by voice: the line asking for a short answer goes with it, read by the agent only (the
    // chat shows just your words). Claude Code takes it as the prompt hook's added context.
    let voice_ask = if event == "prompt" && harness == "claude" { crate::voice::talk::hook_context(&s(&p, "prompt")) } else { None };
    slow::step("the voice note");
    let voice = voice_ask.is_some();
    // How they write (Settings → Chat, reply_style.rs): every prompt of Claude Code's here, but a Desk lead's, whose
    // Desk block says it already. Only while a Cue answers: with none, nothing reaches it (the hook says nothing) and
    // no window folds the reply, so it writes as it always has.
    let style = if event == "prompt" && harness == "claude" && crate::server::served_at(&sock()) { crate::reply_style::prompt_style(&s(&p, "prompt")) } else { None };
    if let Some(context) = crate::reply_style::added_context(voice_ask, style) {
        println!("{}", json!({ "hookSpecificOutput": { "hookEventName": "UserPromptSubmit", "additionalContext": context } }));
    }
    // Ask me before: checked on every session, hosted ones too (a hosted session's own asks never see a call its
    // permission rules already allow).
    if event == "guard" {
        let _ = guard(&p, harness);
        return;
    }
    // A session Cue started itself (hosted/): Cue hears all of this from the session directly, its asks
    // included, so telling it here too would show everything twice. What's above (a voice message's context) is
    // added to the session's own prompts, so it still runs.
    if hosted {
        return;
    }
    let _ = match event {
        "permission" => ask(&p, harness),
        // A finished turn carries its last exchange and who drives it; the rest are just the event.
        // ("notice": a permission prompt has sat in its terminal a few seconds, one Cue can't answer, a
        // sandboxed command's network access, or one that never came through Cue's permission hook.)
        "stop" | "prompt" | "end" | "compact" | "notice" => match event_for(event, &p) {
            Some(("stopped", last)) => {
                let turn = final_turn(&p);
                slow::step("reading the transcript");
                send_event(&p, harness, "stopped", &last, Some(turn), &driven_by(), false)
            }
            Some((name, message)) => send_event(&p, harness, name, &message, None, "", voice),
            None => None,
        },
        // SessionStart, from settings written by an older Cue: nothing to do any more.
        "start" => None,
        // StopFailure: the turn ended on an API error (a usage limit, an outage) instead of finishing.
        "failure" => send_failure(&p, harness),
        // The status line's input, piped here by the status line script: the plan's usage.
        "usage" => send_usage(&p),
        _ => None,
    };
}

/// Which Cue event a hook event is, and its message: the one table both the Mac's hook and a machine's
/// (machine_hooks) use. None for the ones that aren't plain events (permission, usage) or that Cue skips.
pub(crate) fn event_for(event: &str, p: &Value) -> Option<(&'static str, String)> {
    Some(match event {
        "stop" => ("stopped", s(p, "last_assistant_message")),
        "prompt" => ("active", s(p, "prompt")),
        "end" => ("ended", String::new()),
        "compact" => ("compacting", s(p, "trigger")),
        "notice" if s(p, "notification_type") == "permission_prompt" => ("terminal_ask", s(p, "message")),
        // A machine's permission question the hook left there while Cue wasn't watching (#2051): asked in its terminal.
        "asked" => ("terminal_ask", match s(p, "tool_name").as_str() { "AskUserQuestion" => "Asking in its terminal: a question for you".into(), tool => format!("Asking in its terminal: permission to use {tool}") }),
        _ => return None,
    })
}

fn s(p: &Value, key: &str) -> String {
    p.get(key).and_then(Value::as_str).unwrap_or("").to_string()
}

fn sock() -> std::path::PathBuf {
    crate::server::socket_path()
}

/// Who drives this session when it isn't you. A tool that runs agents for another agent labels
/// each helper it starts with CUE_DRIVEN_BY; the hook runs inside the agent's process, so it sees
/// that label: the helper's finished turns are its driver's to handle, not "your turn".
fn driven_by() -> String {
    std::env::var("CUE_DRIVEN_BY").unwrap_or_default().trim().to_string()
}

/// Where this agent runs: its session, folder and transcript, and its terminal (for Go to tab and
/// typing replies).
fn origin(p: &Value, harness: &str) -> Map<String, Value> {
    let pid = agent_pid(harness);
    let tty = ps(&["-o", "tty=", "-p", &pid.to_string()]);
    slow::step("finding its process");
    let env = |k: &str| std::env::var(k).unwrap_or_default();
    let mut m = Map::new();
    m.insert("harness".into(), json!(harness));
    m.insert("session_id".into(), json!(s(p, "session_id")));
    m.insert("cwd".into(), json!(s(p, "cwd")));
    m.insert("transcript_path".into(), json!(s(p, "transcript_path")));
    m.insert("agent_pid".into(), json!(pid));
    m.insert("term_program".into(), json!(env("TERM_PROGRAM")));
    m.insert("iterm_session_id".into(), json!(env("ITERM_SESSION_ID")));
    let pane = if env("TMUX").is_empty() { String::new() } else { env("TMUX_PANE") };
    let tty = if tty.is_empty() || tty == "??" { String::new() } else { format!("/dev/{tty}") };
    m.insert("tmux_pane".into(), json!(if pane.is_empty() || in_pane(&pane_tty(&pane), &tty) { pane } else { String::new() }));
    m.insert("tty".into(), json!(tty));
    slow::step("asking its terminal");
    m.insert("wezterm_pane".into(), json!(env("WEZTERM_PANE")));
    m.insert("kitty_window_id".into(), json!(env("KITTY_WINDOW_ID")));
    m.insert("kitty_listen_on".into(), json!(env("KITTY_LISTEN_ON")));
    m
}

pub(crate) fn connect(timeout: Duration) -> Option<UnixStream> {
    let s = UnixStream::connect(sock()).ok()?;
    s.set_read_timeout(Some(timeout)).ok()?;
    s.set_write_timeout(Some(timeout)).ok()?;
    Some(s)
}

fn send_event(p: &Value, harness: &str, event: &str, message: &str, turn: Option<Vec<Value>>, driver: &str, voice: bool) -> Option<()> {
    let s = connect(Duration::from_millis(500));
    slow::step("connecting to Cue");
    let mut s = s?;
    let mut msg = origin(p, harness);
    msg.insert("type".into(), json!("event"));
    msg.insert("event".into(), json!(event));
    msg.insert("message".into(), json!(message));
    if let Some(id) = p.get("prompt_id").filter(|v| !v.is_null()) {
        msg.insert("prompt_id".into(), id.clone());
    }
    if let Some(t) = turn.filter(|t| !t.is_empty()) {
        msg.insert("turn".into(), Value::Array(t));
    }
    if !driver.is_empty() {
        msg.insert("driven_by".into(), json!(driver));
    }
    if voice {
        msg.insert("voice".into(), json!(true));
    }
    let sent = s.write_all(format!("{}\n", Value::Object(msg)).as_bytes()).ok();
    slow::step("telling Cue");
    sent
}

fn send_failure(p: &Value, harness: &str) -> Option<()> {
    let details = s_or(p, "error_details", "last_assistant_message");
    let kind = Some(s(p, "error_type")).filter(|k| !k.trim().is_empty()).unwrap_or_else(|| "error".into());
    let sock = connect(Duration::from_millis(500));
    slow::step("connecting to Cue");
    let mut sock = sock?;
    let mut msg = origin(p, harness);
    msg.insert("type".into(), json!("event"));
    msg.insert("event".into(), json!("failed"));
    msg.insert("message".into(), json!(details));
    msg.insert("error_type".into(), json!(kind));
    sock.write_all(format!("{}\n", Value::Object(msg)).as_bytes()).ok()
}

fn s_or(p: &Value, a: &str, b: &str) -> String {
    let v = s(p, a);
    if v.trim().is_empty() { s(p, b) } else { v }
}

/// Runs on every status line refresh, so it only forwards what's there and never waits long.
fn send_usage(p: &Value) -> Option<()> {
    let rl = p.get("rate_limits").filter(|v| v.is_object()).cloned().unwrap_or(Value::Null);
    let cost = p.pointer("/cost/total_cost_usd").and_then(Value::as_f64);
    let sid = s(p, "session_id");
    // The session's context window as Claude Code knows it (its transcript doesn't say: 200k or 1M).
    let window = p.pointer("/context_window/context_window_size").and_then(Value::as_u64);
    if rl.is_null() && ((cost.is_none() && window.is_none()) || sid.is_empty()) {
        return None;
    }
    let mut c = connect(Duration::from_millis(200))?;
    c.write_all(format!("{}\n", json!({"type": "usage", "rate_limits": rl, "session_id": sid, "cost": cost, "window": window})).as_bytes()).ok()
}

/// Everything the agent wrote since your last prompt, as [{text, hooked}]: `hooked` once a Stop
/// hook sent it back to work (its follow-up, e.g. a checklist, isn't the answer you want first).
/// Claude Code waking it afterwards (a background task finished) starts new work: what it writes then
/// is an answer again, not more of the hook's follow-up.
pub(crate) fn final_turn(p: &Value) -> Vec<Value> {
    let last = s(p, "last_assistant_message").trim().to_string();
    let entries = read_tail(&s(p, "transcript_path"));
    let start = turn_start(&entries);
    let (mut parts, hooked) = turn_parts(&entries[start.min(entries.len())..]);
    // The transcript can trail the hook by a moment: make sure the final message is in.
    if !last.is_empty() && parts.last().and_then(|x| x.get("text")).and_then(Value::as_str) != Some(last.as_str()) {
        parts.push(json!({ "text": last, "hooked": hooked }));
    }
    parts
}

/// What was said to the session in the final turn of `transcript`, in order: its prompt and what was typed while it
/// ran (Cue's asks among them); never Claude Code's own notes (a task's notification, a stop hook's feedback). And
/// everything said to it in the transcript's tail (this turn's and the turns before it), each with when it was
/// written (ms; 0 when the entry doesn't say).
pub(crate) fn said_to(transcript: &str) -> (Vec<String>, Vec<(String, u64)>) {
    if transcript.is_empty() {
        return (vec![], vec![]);
    }
    let entries = read_tail(transcript);
    let start = turn_start(&entries).min(entries.len());
    let said = |e: &Value| -> Option<String> {
        if entry_flag(e, "isSidechain") {
            return None;
        }
        match entry_kind(e) {
            "user" => user_text(e).filter(|t| !t.trim().is_empty() && !crate::logs::transcript::harness_text(t)),
            "attachment" if crate::logs::transcript::yours_mid_turn(e) => e.pointer("/attachment/prompt").and_then(Value::as_str).map(str::to_string),
            _ => None,
        }
    };
    // The turn from its prompt (`turn_start` is the entry after it), so a review asked as the prompt names its member.
    let this: Vec<String> = entries[start.saturating_sub(1)..].iter().filter_map(said).collect();
    let when = |e: &Value| e.get("timestamp").and_then(Value::as_str).and_then(crate::logs::transcript::iso_ms).unwrap_or(0);
    let all = entries.iter().filter_map(|e| said(e).map(|t| (t, when(e)))).collect();
    (this, all)
}

/// The text of a "user" entry; None when it carries tool results, not something said.
fn user_text(e: &Value) -> Option<String> {
    match e.pointer("/message/content") {
        Some(Value::String(t)) => Some(t.clone()),
        Some(Value::Array(blocks)) if !blocks.iter().any(|b| b.get("type").and_then(Value::as_str) == Some("tool_result")) => Some(
            blocks
                .iter()
                .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
                .filter_map(|b| b.get("text").and_then(Value::as_str))
                .collect::<String>(),
        ),
        _ => None,
    }
}

/// The text blocks of an "assistant" entry.
fn assistant_texts(e: &Value) -> Vec<String> {
    match e.pointer("/message/content") {
        Some(Value::String(t)) => vec![t.clone()],
        Some(Value::Array(blocks)) => blocks
            .iter()
            .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
            .filter_map(|b| b.get("text").and_then(Value::as_str).map(String::from))
            .collect(),
        _ => vec![],
    }
}

fn entry_flag(e: &Value, k: &str) -> bool {
    e.get(k).and_then(Value::as_bool).unwrap_or(false)
}

fn entry_kind(e: &Value) -> &str {
    e.get("type").and_then(Value::as_str).unwrap_or("")
}

/// Where the turn starts: after your last real prompt (not a tool result, a meta note or a subagent's).
pub(crate) fn turn_start(entries: &[Value]) -> usize {
    let mut start = 0;
    for (i, e) in entries.iter().enumerate() {
        if entry_kind(e) == "user" {
            if let Some(t) = user_text(e) {
                if !entry_flag(e, "isMeta") && !entry_flag(e, "isSidechain") && crate::logs::transcript::opens_a_turn(&t) {
                    start = i + 1;
                }
            }
        }
    }
    start
}

/// What the agent wrote in the turn's entries as [{text, hooked}], and whether a Stop hook's follow-up
/// was still going at the end.
fn turn_parts(entries: &[Value]) -> (Vec<Value>, bool) {
    let mut parts: Vec<Value> = vec![];
    let mut hooked = false;
    for e in entries {
        if entry_flag(e, "isSidechain") {
            continue;
        }
        match entry_kind(e) {
            "user" => {
                let t = user_text(e).unwrap_or_default();
                if crate::logs::transcript::is_stop_hook(e) {
                    hooked = true;
                } else if crate::logs::transcript::harness_text(&t) {
                    hooked = false;
                }
            }
            "attachment" if crate::logs::transcript::yours_mid_turn(e) => hooked = false,
            "assistant" if crate::logs::transcript::placeholder_reply(e) => {}
            "assistant" => {
                for t in assistant_texts(e).iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
                    parts.push(json!({ "text": t, "hooked": hooked }));
                }
            }
            _ => {}
        }
    }
    (parts, hooked)
}

/// The last ~2 MB of a JSONL transcript, parsed (the first, possibly partial, line is dropped).
pub(crate) fn read_tail(path: &str) -> Vec<Value> {
    let Ok(mut f) = std::fs::File::open(path) else { return vec![] };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let from = len.saturating_sub(2_000_000);
    if f.seek(SeekFrom::Start(from)).is_err() {
        return vec![];
    }
    let mut buf = Vec::new();
    if f.read_to_end(&mut buf).is_err() {
        return vec![];
    }
    let text = String::from_utf8_lossy(&buf);
    // Its first line may be cut where the tail starts. A Pi log's entries come in Claude Code's shape (#1678).
    let whole = text.split_once('\n').map(|(_, rest)| rest).unwrap_or("");
    crate::logs::steps::shaped_lines(path, whole)
}

/// Cue's harness-neutral decision -> the PermissionRequest output (Claude and Codex share it).
pub(crate) fn to_claude(d: &Value, p: &Value) -> Value {
    let out = decision(d, p.get("tool_input").unwrap_or(&Value::Null));
    json!({ "hookSpecificOutput": { "hookEventName": "PermissionRequest", "decision": out } })
}

/// Cue's decision as Claude Code takes it, for the tool call whose input was `tool_input`: allow (a question's
/// answers go back inside its input), deny with why, or allow always with the rule you picked. The hook wraps it
/// in its output; a session Cue hosts gets it as the answer to its request (hosted::wire).
pub(crate) fn decision(d: &Value, tool_input: &Value) -> Value {
    if d.get("behavior").and_then(Value::as_str) == Some("deny") {
        let m = d.get("message").and_then(Value::as_str).filter(|m| !m.is_empty()).unwrap_or("Denied in Cue.");
        return json!({ "behavior": "deny", "message": m });
    }
    if let Some(answers) = d.get("answers").filter(|a| !a.is_null()) {
        let mut input = tool_input.as_object().cloned().unwrap_or_default();
        input.insert("answers".into(), answers.clone());
        return json!({ "behavior": "allow", "updatedInput": input });
    }
    let mut o = json!({ "behavior": "allow" });
    if d.get("behavior").and_then(Value::as_str) == Some("allow_always") {
        if let Some(perm) = d.get("permission").filter(|v| !v.is_null()) {
            o["updatedPermissions"] = json!([perm]);
        }
    }
    o
}

/// Ask Cue and wait for your answer. If Cue restarts mid-wait, ask again when it's back (for up
/// to 15 minutes). If Cue isn't running at all, stay out of the way.
fn ask(p: &Value, harness: &str) -> Option<()> {
    let tool = s(p, "tool_name");
    let mut msg = origin(p, harness);
    msg.insert("type".into(), json!("ask"));
    msg.insert("kind".into(), json!(if tool == "AskUserQuestion" { "question" } else { "permission" }));
    msg.insert("tool_name".into(), json!(tool));
    msg.insert("tool_input".into(), p.get("tool_input").cloned().unwrap_or(json!({})));
    msg.insert("suggestions".into(), p.get("permission_suggestions").cloned().unwrap_or(json!([])));
    // Asked from within one of its agents (a background agent or teammate): which one, so Cue shows it on that agent.
    msg.insert("agent_id".into(), json!(s(p, "agent_id")));
    let Answer::Said(m) = wait_for_answer(&Value::Object(msg)) else { return None };
    print!("{}", to_claude(&m, p));
    let _ = std::io::stdout().flush();
    Some(())
}

/// Ask me before (desk/one_way.rs): a tool call about to run, checked first. One that's none of the steps Cue can
/// see (most) ends here, with nothing said and Cue never reached. One that is (a push, a release, deleting
/// files) goes to Cue, which says whether its project's Desk asks first about it: "pass" leaves the call to the
/// agent's own flow; else it waits on your answer like a permission ask, and a no stops the call. A card closed
/// without a click, or Cue lost mid-wait and not back in time, stops it too; only a Cue never reached leaves the
/// call to the agent's own flow.
fn guard(p: &Value, harness: &str) -> Option<()> {
    let input = p.get("tool_input").cloned().unwrap_or(json!({}));
    let cwd = s(p, "cwd");
    let branch = |dir: Option<&str>| branch_in(&cwd, dir);
    let tool = s(p, "tool_name");
    // Codex edits files with a patch (patch.rs): its command is the patch, not a shell command.
    let patch = tool == "apply_patch";
    // A patch is no shell command; one that deletes a file is a deletion (Ask me before's "data").
    let hits = match input.get("command").and_then(Value::as_str) {
        Some(c) if patch => if patch::deletes(c) { vec!["data"] } else { vec![] },
        _ => crate::desk::one_way::call_hits(&input, &branch),
    };
    // An edit, or a git command, goes to Cue too: a Desk item's holder stays in its own copy (#483).
    let edit = patch || matches!(tool.as_str(), "Edit" | "Write" | "MultiEdit" | "NotebookEdit");
    // A new folder goes to Cue too: in a holder's own copy it runs without a prompt (#1224, hook/own_copy.rs).
    let git = !patch && input.get("command").and_then(Value::as_str).is_some_and(|c| c.contains("git") || c.contains("mkdir"));
    // A test run goes to Cue too: a Desk item's holder tests only as its Desk's Tests setting says (#942).
    let tests = !patch && crate::desk::test_runs::command_of(&input).is_some_and(|c| crate::desk::test_runs::looks_like_tests(&c));
    let lead = !patch && lead_hands_off(&tool, &input, &cwd, &s(p, "session_id"));
    // A shell command that only writes in the session's own scratch folder runs without a prompt (#720): nothing
    // you'd want to say yes to, and work left running while you're away mustn't wait on it.
    // One sent to the background is left to its own prompt (scratch.rs): it runs on while later calls are checked.
    let scratch = harness == "claude"
        && hits.is_empty()
        && tool == "Bash"
        && input.get("run_in_background").and_then(Value::as_bool) != Some(true)
        && input.get("command").and_then(Value::as_str).is_some_and(|c| scratch::only_writes_in_scratch(c, &cwd, &s(p, "session_id")));
    if hits.is_empty() && !edit && !git && !tests && !lead {
        if scratch {
            print!("{}", scratch_allow());
            let _ = std::io::stdout().flush();
        }
        return None;
    }
    let mut msg = origin(p, harness);
    msg.insert("type".into(), json!("guard"));
    msg.insert("tool_name".into(), json!(s(p, "tool_name")));
    // An edit's text stays here: only where it writes is needed.
    let input = match (patch, edit) {
        (true, _) => json!({ "command": patch::file_lines(input.get("command").and_then(Value::as_str).unwrap_or_default()), "file_path": input.get("file_path"), "files": input.get("files") }),
        (_, true) => json!({ "file_path": input.get("file_path"), "notebook_path": input.get("notebook_path") }),
        _ if matches!(tool.as_str(), "Agent" | "Task") => json!({ "description": input.get("description"), "subagent_type": input.get("subagent_type") }),
        _ => input,
    };
    msg.insert("tool_input".into(), input);
    msg.insert("hits".into(), json!(hits));
    msg.insert("agent_id".into(), json!(s(p, "agent_id")));
    msg.insert("checked".into(), json!(true));
    // A git command goes by Cue first (a holder stays in its own copy); one it lets pass that only writes in the
    // scratch folder (`git archive` into it) runs without a prompt too.
    let out = match wait_for_answer(&Value::Object(msg)) {
        Answer::Pass | Answer::Never if scratch => Some(scratch_allow()),
        a => guard_reply(a, harness),
    };
    if let Some(out) = out {
        print!("{out}");
        let _ = std::io::stdout().flush();
    }
    Some(())
}

/// Whether a call goes to Cue for a Desk lead and its crew, who hand such work off (#1864, desk/hub/lead/lead_guard.rs):
/// Claude's subagent tool (only its kind is sent, never its brief), an install, a build, a database write, a file write
/// (lead_shell.rs `sent_to_cue`, tested there). Any other session's passes there as before.
fn lead_hands_off(tool: &str, input: &Value, cwd: &str, sid: &str) -> bool {
    matches!(tool, "Agent" | "Task") || crate::desk::test_runs::command_of(input).is_some_and(|c| crate::desk::hub::lead::lead_guard::sent_to_cue(&c, cwd, sid))
}

/// The PreToolUse output that runs a call in the session's own scratch folder without a prompt.
fn scratch_allow() -> Value {
    json!({ "hookSpecificOutput": { "hookEventName": "PreToolUse", "permissionDecision": "allow", "permissionDecisionReason": "Only writes in this session's own scratch folder." } })
}

/// A checked call's message (`{"type": "guard", …}`) sent to Cue and its answer waited for: the PreToolUse output the
/// agent gets, or None to say nothing (leave the call to its own flow). Here, and for a machine's session
/// (machines/hooks/events.rs), whose hook on the machine prints it.
pub(crate) fn guard_answer(msg: &Value, harness: &str) -> Option<Value> {
    guard_reply(wait_for_answer(msg), harness)
}

/// How a wait on Cue ended, as the PreToolUse output: your yes or no; nothing when there was nothing to ask, or Cue
/// was never reached; stopped when the card closed without a click, or Cue went mid-wait.
fn guard_reply(a: Answer, harness: &str) -> Option<Value> {
    let m = match a {
        Answer::Said(m) => m,
        Answer::Pass | Answer::Never => return None,
        Answer::Closed => json!({"behavior": "deny", "message": CLOSED}),
        Answer::Lost => json!({"behavior": "deny", "message": LOST}),
    };
    guard_output(&m, harness)
}

/// Why a checked call stopped with no answer from you: its card closed without a click, or Cue went mid-wait.
pub(crate) const CLOSED: &str = "Cue closed this ask without an answer from the user (Ask me before), so it didn't run. Ask the user again.";
pub(crate) const LOST: &str = "Cue went away while this waited on the user (Ask me before), so it didn't run. Ask the user again.";

/// Your answer to a stopped tool call as the PreToolUse output: Claude Code runs it on a yes (you've said yes to
/// this very call) and stops it on a no; Codex takes only a no from this hook, so a yes says nothing and leaves
/// the call to its own flow.
pub(crate) fn guard_output(d: &Value, harness: &str) -> Option<Value> {
    let yes = matches!(d.get("behavior").and_then(Value::as_str), Some("allow" | "allow_always"));
    let why = d.get("message").and_then(Value::as_str).filter(|m| !m.is_empty()).unwrap_or("The user said no in Cue (Ask me before).");
    match (yes, harness) {
        (true, "codex") => None,
        (true, _) => Some(json!({ "hookSpecificOutput": { "hookEventName": "PreToolUse", "permissionDecision": "allow", "permissionDecisionReason": "The user said yes in Cue (Ask me before)." } })),
        (false, _) => Some(json!({ "hookSpecificOutput": { "hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": why } })),
    }
}

/// The branch checked out in the session's folder `cwd` (or `dir` in it, `git -C dir`): only ever this Mac's own
/// folder, the hook running beside the agent. None when git can't say (a detached head counts as none); desk/one_way.rs
/// reads an unknown branch as main.
fn branch_in(cwd: &str, dir: Option<&str>) -> Option<String> {
    let at = match dir {
        Some(d) if d.starts_with('/') => d.to_string(),
        Some(d) => format!("{cwd}/{d}"),
        None => cwd.to_string(),
    };
    if at.is_empty() {
        return None;
    }
    let out = std::process::Command::new(crate::safe_git::git_bin()).args(["-C", &at, "rev-parse", "--abbrev-ref", "HEAD"]).stderr(std::process::Stdio::null()).output().ok()?;
    let b = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !b.is_empty() && b != "HEAD").then_some(b)
}

/// How a wait on Cue ended.
enum Answer {
    /// Your decision (`{"type": "decision", …}`).
    Said(Value),
    /// Cue's "pass" (Ask me before: nothing to ask).
    Pass,
    /// The card closed without a click ("cancel": answered elsewhere, or dismissed), or Cue refused it ("error").
    Closed,
    /// Cue wasn't running at the first try.
    Never,
    /// Cue was reached, then went and wasn't back within reconnect_for_ms().
    Lost,
}

/// `msg` sent to Cue and the answer waited for. If Cue restarts mid-wait, asked again when it's back (for up to
/// 15 minutes).
fn wait_for_answer(msg: &Value) -> Answer {
    let line = format!("{msg}\n");
    let mut reach = Reconnect::default();
    loop {
        let Some(mut sock) = connect(Duration::from_secs(1)) else {
            if !reach.unreachable() {
                return if reach.reached { Answer::Lost } else { Answer::Never };
            }
            crate::clock::sleep_ms(RETRY_MS);
            continue;
        };
        reach.reached();
        if sock.write_all(line.as_bytes()).is_err() {
            crate::clock::sleep_ms(RETRY_MS);
            continue;
        }
        // Wait as long as it takes; the agent's own hook timeout is the ceiling.
        let _ = sock.set_read_timeout(None);
        for l in BufReader::new(sock).lines() {
            let Ok(l) = l else { break };
            let Ok(m) = serde_json::from_str::<Value>(&l) else { continue };
            match m.get("type").and_then(Value::as_str) {
                Some("decision") => return Answer::Said(m),
                Some("pass") => return Answer::Pass,
                Some("cancel") | Some("error") => return Answer::Closed,
                _ => {}
            }
        }
        // The connection closed without an answer: Cue quit or restarted. Ask again when it's back.
        crate::clock::sleep_ms(RETRY_MS);
    }
}

/// Whether a pending ask keeps trying to reach Cue. Not running at the first try: stay out of the way (the
/// agent shows its own prompt). Gone after it was reached (restarting): tried again for reconnect_for_ms()
/// from when it went, by Cue's forward-only clock.
#[derive(Default)]
struct Reconnect {
    reached: bool,
    gone_since: Option<u64>,
}

impl Reconnect {
    /// Cue answered: a later outage starts its wait afresh.
    fn reached(&mut self) {
        self.reached = true;
        self.gone_since = None;
    }

    /// Cue couldn't be reached just now: true to try again, false to give up.
    fn unreachable(&mut self) -> bool {
        if !self.reached {
            return false;
        }
        let now = crate::clock::now_mono_ms();
        let since = *self.gone_since.get_or_insert(now);
        now.saturating_sub(since) <= reconnect_for_ms()
    }
}

/// The shim the agents' settings point at: a plain shell script in Cue's data folder that hands
/// off to this binary. Cue rewrites it on every launch, so moving or updating the app can't break
/// the hooks, and the settings files never need to know where the app lives.
pub fn write_shim() {
    let Ok(exe) = std::env::current_exe() else { return };
    put_script("cue-hook", &format!("#!/bin/sh\n# Written by Cue on every launch: hands the agent's hook event to Cue.\nexec \"{}\" hook \"$@\"\n", exe.display()));
    put_script("cue-statusline", STATUS_LINE);
}

/// Cue's pass-through status line on this Mac (config.rs puts it in Claude Code's settings): hands Claude
/// Code's status (the plan's usage, the session's context window and cost) to Cue on each refresh, then
/// runs your own status line command unchanged (saved in statusline.orig; none there: it shows nothing).
const STATUS_LINE: &str = r#"#!/bin/sh
# Cue's pass-through status line (written by Cue on every launch): hands Claude Code's status to Cue,
# then runs your own status line command unchanged.
input=$(cat)
dir=$(dirname "$0")
[ -x "$dir/cue-hook" ] && (printf '%s' "$input" | "$dir/cue-hook" usage claude >/dev/null 2>&1 &)
cmd=$(cat "$dir/../statusline.orig" 2>/dev/null)
[ -n "$cmd" ] && printf '%s' "$input" | sh -c "$cmd"
exit 0
"#;

/// A script in Cue's bin folder, executable, replaced only when it changed.
fn put_script(name: &str, body: &str) {
    put_executable(&crate::server::cue_dir().join("bin").join(name), body);
}

/// An executable script at `path` (its folder made), replaced only when it changed, never seen half-written.
pub(crate) fn put_executable(path: &std::path::Path, body: &str) {
    let Some(dir) = path.parent() else { return };
    let _ = std::fs::create_dir_all(dir);
    if std::fs::read_to_string(path).ok().as_deref() == Some(body) {
        return;
    }
    let tmp = path.with_extension("tmp");
    if std::fs::write(&tmp, body).is_ok() {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755));
        let _ = std::fs::rename(&tmp, path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ask me before's answer as the agent's PreToolUse hook says it: a yes lets Claude run it (Codex takes silence),
    /// a no stops it with your words or a plain why.
    #[test]
    fn a_guard_answer_allows_or_stops_the_tool_call() {
        let decision = |o: Option<Value>| o.map(|v| v["hookSpecificOutput"]["permissionDecision"].as_str().unwrap().to_string());
        assert_eq!(decision(guard_output(&json!({"behavior": "allow"}), "claude")).as_deref(), Some("allow"));
        assert_eq!(guard_output(&json!({"behavior": "allow"}), "codex"), None);
        for harness in ["claude", "codex"] {
            let no = guard_output(&json!({"behavior": "deny", "message": "not yet"}), harness).unwrap();
            assert_eq!((no["hookSpecificOutput"]["permissionDecision"].as_str(), no["hookSpecificOutput"]["permissionDecisionReason"].as_str()), (Some("deny"), Some("not yet")));
        }
        // No click (the card closed, or Cue lost mid-wait): stopped all the same, for either agent.
        for (why, harness) in [(CLOSED, "claude"), (LOST, "codex")] {
            let no = guard_output(&json!({"behavior": "deny", "message": why}), harness).unwrap();
            assert_eq!(no["hookSpecificOutput"]["permissionDecision"], "deny");
        }
        let plain = guard_output(&json!({"behavior": "deny"}), "claude").unwrap();
        assert_eq!(plain["hookSpecificOutput"]["permissionDecisionReason"], "The user said no in Cue (Ask me before).");
    }

    /// How a wait on Cue ended, as the agent hears it: nothing to ask, or Cue never reached, says nothing; a card
    /// closed without a click, or Cue gone mid-wait, stops the call with why, for either agent.
    #[test]
    fn a_guard_wait_ends_in_a_yes_a_no_or_nothing() {
        let why = |o: Option<Value>| o.map(|v| (v["hookSpecificOutput"]["permissionDecision"].as_str().unwrap().to_string(), v["hookSpecificOutput"]["permissionDecisionReason"].as_str().unwrap().to_string()));
        for harness in ["claude", "codex"] {
            assert_eq!(guard_reply(Answer::Pass, harness), None, "nothing to ask");
            assert_eq!(guard_reply(Answer::Never, harness), None, "Cue never reached");
            assert_eq!(why(guard_reply(Answer::Closed, harness)), Some(("deny".into(), CLOSED.into())));
            assert_eq!(why(guard_reply(Answer::Lost, harness)), Some(("deny".into(), LOST.into())));
            assert_eq!(why(guard_reply(Answer::Said(json!({"type": "decision", "behavior": "deny", "message": "not today"})), harness)), Some(("deny".into(), "not today".into())));
        }
        assert_eq!(why(guard_reply(Answer::Said(json!({"type": "decision", "behavior": "allow"})), "claude")).map(|w| w.0).as_deref(), Some("allow"));
        assert_eq!(guard_reply(Answer::Said(json!({"type": "decision", "behavior": "allow"})), "codex"), None, "Codex takes a yes as silence");
    }

    /// A tmux that doesn't answer holds the hook up for the cap at most, and counts as "can't be asked".
    #[test]
    fn a_tmux_that_hangs_holds_the_hook_up_only_briefly() {
        use std::os::unix::fs::PermissionsExt;
        let hung = std::env::temp_dir().join(format!("cue-hung-tmux-{}", std::process::id()));
        std::fs::write(&hung, "#!/bin/sh\nexec sleep 30\n").unwrap();
        std::fs::set_permissions(&hung, std::fs::Permissions::from_mode(0o755)).unwrap();
        let t0 = std::time::Instant::now();
        let tty = tty_of_pane(&hung.to_string_lossy(), "%1");
        let took = t0.elapsed();
        let _ = std::fs::remove_file(&hung);
        assert_eq!(tty, None, "tmux can't be asked");
        assert!(took < PANE_TTY_CAP + std::time::Duration::from_secs(1), "held up {took:?}");
    }

    #[test]
    fn a_tmux_pane_counts_only_when_the_agent_is_in_it() {
        assert!(in_pane(&Some("/dev/ttys004".into()), "/dev/ttys004"), "its own pane");
        assert!(!in_pane(&Some("/dev/ttys004".into()), "/dev/ttys007"), "a pane it only inherited the name of (it runs in an iTerm tab)");
        assert!(!in_pane(&Some(String::new()), "/dev/ttys007"), "a pane long closed");
        assert!(in_pane(&None, "/dev/ttys007"), "tmux not answering: trusted");
        assert!(in_pane(&Some("/dev/ttys004".into()), ""), "no tty to compare: trusted");
    }

    /// A Desk lead's every message opens with Cue's `<desk>` block: each starts its own turn, so a line the lead
    /// wrote turns ago (an ITEM:) isn't read again at the next turn's end. A command's tag still doesn't.
    #[test]
    fn a_desk_block_prompt_starts_a_turn_and_a_command_tag_does_not() {
        let path = std::env::temp_dir().join(format!("cue-desk-turn-{}.jsonl", std::process::id()));
        let user = |t: &str| json!({ "type": "user", "message": { "role": "user", "content": t } }).to_string();
        let said = |t: &str| json!({ "type": "assistant", "message": { "role": "assistant", "content": [{ "type": "text", "text": t }] } }).to_string();
        let lines = ["{}".to_string(), user("Add a footer item"), said("ITEM: feature | Footer"), user("<desk project=\"cue\">\nItems:\n</desk>\nhi"), said("Routed."), user("<command-name>/cost</command-name>"), said("Still here.")];
        std::fs::write(&path, lines.join("\n") + "\n").unwrap();
        let p = json!({ "transcript_path": path.to_string_lossy(), "last_assistant_message": "Still here." });
        let texts: Vec<String> = final_turn(&p).iter().filter_map(|v| v["text"].as_str().map(str::to_string)).collect();
        let _ = std::fs::remove_file(&path);
        assert_eq!(texts, ["Routed.", "Still here."]);
    }

    /// A `/loop` wake-up (or a skill you run) sends the agent a prompt as a command tag: it starts a turn, so the lines of
    /// the turn before it aren't read again at its end (#515). Its expanded instructions (a meta entry) start none.
    #[test]
    fn a_loop_wake_up_starts_a_turn() {
        let path = std::env::temp_dir().join(format!("cue-loop-turn-{}.jsonl", std::process::id()));
        let user = |t: &str| json!({ "type": "user", "message": { "role": "user", "content": t } }).to_string();
        let meta = |t: &str| json!({ "type": "user", "isMeta": true, "message": { "role": "user", "content": [{ "type": "text", "text": t }] } }).to_string();
        let said = |t: &str| json!({ "type": "assistant", "message": { "role": "assistant", "content": [{ "type": "text", "text": t }] } }).to_string();
        let lines = [
            "{}".to_string(),
            user("<desk project=\"cue\">\nItems:\n</desk>\nhi"),
            said("NOTE: #472 | Nothing more for you."),
            user("<command-message>loop</command-message>\n<command-name>/loop</command-name>\n<command-args>check the Desk</command-args>"),
            meta("# /loop — schedule a recurring or self-paced prompt"),
            said("Next Desk check is at 02:22."),
        ];
        std::fs::write(&path, lines.join("\n") + "\n").unwrap();
        let p = json!({ "transcript_path": path.to_string_lossy(), "last_assistant_message": "Next Desk check is at 02:22." });
        let texts: Vec<String> = final_turn(&p).iter().filter_map(|v| v["text"].as_str().map(str::to_string)).collect();
        let _ = std::fs::remove_file(&path);
        assert_eq!(texts, ["Next Desk check is at 02:22."]);
    }

    /// A fake clock on this thread, run ahead as each case says.
    fn on_a_fake_clock() -> crate::clock::fake::Fake {
        let clock = crate::clock::fake::Fake::frozen(1_000_000);
        clock.install();
        clock
    }

    #[test]
    fn an_ask_with_no_cue_at_its_first_try_stays_out_of_the_way() {
        let _clock = on_a_fake_clock();
        assert!(!Reconnect::default().unreachable(), "the agent's own prompt takes over at once");
        crate::clock::fake::Fake::uninstall();
    }

    #[test]
    fn an_ask_whose_cue_restarts_keeps_trying_for_fifteen_minutes_then_gives_up() {
        let clock = on_a_fake_clock();
        let mut r = Reconnect::default();
        r.reached();
        assert!(r.unreachable(), "Cue just went: try again");
        clock.advance(RECONNECT_FOR_MS);
        assert!(r.unreachable(), "fifteen minutes on: still worth a try");
        clock.advance(RETRY_MS);
        assert!(!r.unreachable(), "past fifteen minutes: give up");
        crate::clock::fake::Fake::uninstall();
    }

    #[test]
    fn reaching_cue_again_starts_the_next_outages_wait_afresh() {
        let clock = on_a_fake_clock();
        let mut r = Reconnect::default();
        r.reached();
        assert!(r.unreachable());
        clock.advance(RECONNECT_FOR_MS - RETRY_MS);
        r.reached();
        clock.advance(RETRY_MS * 2);
        assert!(r.unreachable(), "the first outage's time doesn't count against the second");
        clock.advance(RECONNECT_FOR_MS);
        assert!(r.unreachable(), "fifteen minutes from the second outage's start");
        clock.advance(1);
        assert!(!r.unreachable());
        crate::clock::fake::Fake::uninstall();
    }

    #[test]
    fn decisions_map_to_the_agents_permission_output() {
        let p = json!({ "tool_input": { "questions": [1] } });
        let allow = to_claude(&json!({ "behavior": "allow" }), &p);
        assert_eq!(allow["hookSpecificOutput"]["decision"], json!({ "behavior": "allow" }));
        let deny = to_claude(&json!({ "behavior": "deny" }), &p);
        assert_eq!(deny["hookSpecificOutput"]["decision"]["message"], "Denied in Cue.");
        let always = to_claude(&json!({ "behavior": "allow_always", "permission": { "type": "addRules" } }), &p);
        assert_eq!(always["hookSpecificOutput"]["decision"]["updatedPermissions"], json!([{ "type": "addRules" }]));
        let answered = to_claude(&json!({ "behavior": "allow", "answers": { "Q": "A" } }), &p);
        assert_eq!(answered["hookSpecificOutput"]["decision"]["updatedInput"], json!({ "questions": [1], "answers": { "Q": "A" } }));
    }

    #[test]
    fn the_turn_is_split_at_a_stop_hook_and_ends_with_the_final_message() {
        let dir = std::env::temp_dir().join(format!("cue-hook-t-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.jsonl");
        let lines = [
            json!({ "type": "summary" }), // the first line is dropped (it may be cut mid-way)
            json!({ "type": "user", "message": { "content": "make the panel clickable" } }),
            json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": "Done: panels open." }] } }),
            json!({ "type": "user", "isMeta": true, "message": { "content": "Stop hook feedback:\nchecklist" } }),
            json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": "Checked: all tests pass." }] } }),
        ];
        std::fs::write(&path, lines.iter().map(|l| l.to_string()).collect::<Vec<_>>().join("\n") + "\n").unwrap();
        let p = json!({ "transcript_path": path.to_string_lossy(), "last_assistant_message": "Checked: all tests pass." });
        let t = final_turn(&p);
        assert_eq!(t, vec![json!({ "text": "Done: panels open.", "hooked": false }), json!({ "text": "Checked: all tests pass.", "hooked": true })]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_background_task_finishing_after_the_hook_starts_a_new_answer() {
        let dir = std::env::temp_dir().join(format!("cue-hook-bg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.jsonl");
        let lines = [
            json!({ "type": "summary" }),
            json!({ "type": "user", "message": { "content": "build the release" } }),
            json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": "The build is running." }] } }),
            json!({ "type": "user", "isMeta": true, "message": { "content": "Stop hook feedback:\nchecklist" } }),
            json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": "Checked: all tests pass." }] } }),
            json!({ "type": "user", "message": { "content": "<task-notification>\n<status>completed</status>\n</task-notification>" } }),
            json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": "The release is signed." }] } }),
        ];
        std::fs::write(&path, lines.iter().map(|l| l.to_string()).collect::<Vec<_>>().join("\n") + "\n").unwrap();
        let p = json!({ "transcript_path": path.to_string_lossy(), "last_assistant_message": "The release is signed." });
        let parts: Vec<crate::model::TurnPart> = final_turn(&p).into_iter().map(|v| serde_json::from_value(v).unwrap()).collect();
        let (answer, aside) = crate::hub::split_turn("The release is signed.".into(), &parts, "answer");
        assert_eq!(answer, "The release is signed.", "the reply after the task finished is the answer");
        assert_eq!(aside, "Checked: all tests pass.", "only the checklist stays tucked away");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn id(s: &str) -> crate::hosted::Named {
        crate::hosted::Named::Id(s.into())
    }

    #[test]
    fn only_the_session_cue_started_is_hosted_not_an_agent_started_inside_it() {
        use crate::hosted::Named;
        let not_ours = || Some(false);
        assert!(hosted_here(true, &id("s1"), "s1", || panic!("its own id: no process asked about")), "the session Cue started");
        assert!(!hosted_here(true, &id("s1"), "inner-2", not_ours), "a terminal agent started from one of its tools");
        assert!(hosted_here(true, &Named::Any, "th-9", not_ours), "a new Codex not named yet, or one an older Cue started");
        assert!(!hosted_here(false, &Named::Any, "s1", || Some(true)), "a terminal session");
    }

    /// After /clear a hosted Claude goes on in the process Cue started under a new id: still hosted, not shown again
    /// as a terminal session.
    #[test]
    fn a_hosted_claude_stays_hosted_after_clear() {
        assert!(hosted_here(true, &id("s1"), "after-clear-2", || Some(true)));
        assert!(!hosted_here(true, &id("s1"), "inner-2", || Some(false)), "an agent its tool started stays its own");
    }

    /// A machine's hook sends the command lines above it, nearest first: the agent's parent says whether Cue (there,
    /// cue-host) started it.
    #[test]
    fn a_machines_chain_says_whether_cue_host_started_the_agent() {
        let hosted = "/bin/sh /home/me/.cue/cue-hook.sh stop codex|codex app-server|/home/me/.cue/bin/cue-host serve|";
        assert_eq!(chain_started_by_cue(hosted, "codex"), Some(true));
        let inner = "/bin/sh /home/me/.cue/cue-hook.sh stop codex|codex exec fix it|/bin/zsh -lc codex exec fix it|codex app-server|cue-host|";
        assert_eq!(chain_started_by_cue(inner, "codex"), Some(false), "started from its shell tool");
        assert_eq!(chain_started_by_cue("", "codex"), None, "the chain says nothing");
        assert_eq!(chain_started_by_cue("/bin/sh x|", "codex"), None, "no agent in it");
        assert_eq!(chain_started_by_cue("codex app-server|", "codex"), None, "nothing above the agent");
        // A path or an argument holding the agent's name isn't the agent: only its program's name counts.
        let in_path = "/bin/sh /home/codex/.cue/cue-hook.sh stop codex|/home/codex/.cue/bin/cue-host serve --for codex|/sbin/launchd|";
        assert_eq!(chain_started_by_cue(in_path, "codex"), None, "no agent in it: cue-host under /home/codex isn't Codex");
        let under_codex_home = "/bin/sh /home/codex/.cue/cue-hook.sh stop codex|/home/codex/bin/codex app-server|/home/codex/.cue/bin/cue-host serve|";
        assert_eq!(chain_started_by_cue(under_codex_home, "codex"), Some(true), "the agent itself, its parent cue-host");
    }

    #[test]
    fn the_agent_is_known_by_its_programs_name_only() {
        for (cmd, harness) in [
            ("claude", "claude"),
            ("/Users/me/.local/bin/claude --resume x", "claude"),
            ("node /usr/local/lib/node_modules/@anthropic-ai/claude-code/cli.js -p", "claude"),
            ("node /opt/homebrew/bin/codex app-server", "codex"),
            ("/opt/homebrew/lib/node_modules/@openai/codex/vendor/aarch64-apple-darwin/codex/codex app-server", "codex"),
            ("codex-aarch64-apple-darwin app-server", "codex"),
            ("node /usr/local/bin/pi --mode rpc", "pi"),
        ] {
            assert!(is_agent_program(cmd, harness), "{cmd}");
        }
        for (cmd, harness) in [
            ("/home/codex/.cue/bin/cue-host serve", "codex"),
            ("/bin/zsh -lc codex exec fix", "codex"),
            ("vim /Users/me/claude/notes.md", "claude"),
            ("/Users/me/development/claude-tools/run.sh", "claude"),
            ("pip install x", "pi"),
            ("", "claude"),
        ] {
            assert!(!is_agent_program(cmd, harness), "{cmd}");
        }
    }

    /// No ancestor is the agent: the hook's parent stands in, with no parent known, so the /clear check can't say
    /// "another parent" and a hosted session stays hosted (shown once).
    #[test]
    fn no_agent_found_means_no_parent_known() {
        let ps = |procs: &'static [(i32, &'static str)]| move |pid: i32| procs.iter().find(|(p, _)| *p == pid).map(|(_, l)| l.to_string()).unwrap_or_default();
        let none: &[(i32, &str)] = &[(10, "9 /bin/sh -c ~/.cue/cue-hook stop claude"), (9, "8 /bin/zsh"), (8, "1 /sbin/launchd")];
        let found = walk_to_agent(10, "claude", ps(none));
        assert_eq!(found, AgentProc { pid: 10, parent: None });
        assert!(hosted_here(true, &id("s1"), "after-clear-2", || found.parent.and(Some(false))), "kept hosted");
        let agent: &[(i32, &str)] = &[(10, "9 /bin/sh -c ~/.cue/cue-hook stop claude"), (9, "7 claude -p --resume s1"), (7, "1 /Applications/Cue.app/Contents/MacOS/cue")];
        assert_eq!(walk_to_agent(10, "claude", ps(agent)), AgentProc { pid: 9, parent: Some(7) });
        assert_eq!(walk_to_agent(10, "claude", |_| String::new()), AgentProc { pid: 10, parent: None }, "ps says nothing");
    }

    /// `ps` failing is not another parent: the session stays hosted (shown once), never shown twice after /clear.
    #[test]
    fn a_failed_ps_keeps_the_session_hosted() {
        assert!(hosted_here(true, &id("s1"), "after-clear-2", || None));
        assert_eq!(parent_is_cue(""), None, "ps said nothing");
        assert_eq!(parent_is_cue("  \n"), None);
        assert_eq!(parent_is_cue("/bin/zsh"), Some(false), "another parent");
        assert_eq!(parent_is_cue("/Applications/Cue.app/Contents/MacOS/cue"), Some(true));
    }

    /// The agent's process is found once per hook run, whoever asks first (origin, or the /clear check).
    #[test]
    fn the_agents_process_is_found_once() {
        let cell = std::sync::OnceLock::new();
        let finds = std::cell::Cell::new(0);
        let find = || { finds.set(finds.get() + 1); AgentProc { pid: 42, parent: Some(7) } };
        assert_eq!(found_once(&cell, find), AgentProc { pid: 42, parent: Some(7) });
        assert_eq!(found_once(&cell, find), AgentProc { pid: 42, parent: Some(7) });
        assert_eq!(finds.get(), 1);
    }

    #[test]
    fn only_cue_or_cue_host_itself_is_cues_program() {
        for ours in ["/Applications/Cue.app/Contents/MacOS/cue", "cue-host", "/Users/me/.cue/bin/cue-host\n", "Cue"] {
            assert!(is_cue_program(ours), "{ours}");
        }
        for not in ["/bin/zsh", "-zsh", "/Users/me/development/cue/node_modules/.bin/node", "node", "cue-hook", ""] {
            assert!(!is_cue_program(not), "{not}");
        }
    }

    /// #1713: a brand-new Codex is named `codex-new:<id Cue picked>`; its first command, before or after Codex said
    /// its own id, is hosted (not shown as a terminal session), and once its id is known an agent inside it isn't.
    #[test]
    fn a_brand_new_codexs_first_command_is_hosted_not_a_terminal_sessions() {
        use crate::hosted::Named;
        let new = Some(format!("{}p-1", crate::hosted::CODEX_NEW));
        let named = |marker: Option<&str>| crate::hosted::named_session(new.clone(), |picked| { assert_eq!(picked, "p-1"); marker.map(str::to_string) });
        let hosted = |marker: Option<&str>, sid: &str, process: Option<bool>| hosted_here(true, &named(marker), sid, || process);
        assert_eq!(named(Some("")), Named::Any);
        assert!(hosted(Some(""), "th-9", Some(false)), "launched, its id not known yet");
        assert!(hosted(Some("th-9\n"), "th-9", Some(false)), "its id known: its own calls");
        assert!(!hosted(Some("th-9"), "inner-2", Some(false)), "an agent started inside it");
        // No marker (gone, or a hook reading for itself): its process alone tells.
        assert_eq!(named(None), Named::ByProcess);
        assert!(hosted(None, "th-9", Some(true)), "the Codex Cue started");
        assert!(!hosted(None, "inner-2", Some(false)), "an agent started inside it is not silenced");
        assert!(hosted(None, "th-9", None), "ps couldn't say: kept hosted");
        assert_eq!(crate::hosted::named_session(Some("s1".into()), |_| panic!("no marker read")), id("s1"));
        assert_eq!(crate::hosted::named_session(None, |_| panic!("no marker read")), Named::Any);
    }
}
