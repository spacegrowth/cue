//! Handing a machine's event to Cue as the Mac's hook would, its log line, and a permission question's
//! answer sent back to the machine.

use crate::machines::{self, Machine};
use serde_json::{json, Map, Value};
use std::io::{BufRead, BufReader, Write};
use std::time::{Duration, Instant};

/// What Cue's socket gets for an event from a machine: the same message the Mac's hook sends, with the
/// session placed on that machine. None for events Cue doesn't take.
pub fn to_cue(machine: &str, ev: &Value) -> Option<Value> {
    let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let p = ev.get("input")?;
    let event = s(ev, "event");
    if event == "pi" { return pi_event(machine, p); }
    // From its status line: only the session's context window (the plan's limits and cost are this
    // Mac's to show, and a machine's window is its own, not its model's everywhere).
    if event == "usage" {
        let window = p.pointer("/context_window/context_window_size").and_then(Value::as_u64)?;
        return Some(json!({ "type": "usage", "session_id": s(p, "session_id"), "window": window, "machine": machine }));
    }
    let harness = Some(s(ev, "harness")).filter(|h| !h.is_empty()).unwrap_or_else(|| "claude".into());
    let mut msg = Map::new();
    msg.insert("harness".into(), json!(harness));
    msg.insert("session_id".into(), json!(s(p, "session_id")));
    msg.insert("cwd".into(), json!(s(p, "cwd")));
    msg.insert("transcript_path".into(), json!(s(p, "transcript_path")));
    let in_tmux = !s(ev, "tmux").is_empty();
    msg.insert("tmux_pane".into(), json!(if in_tmux { s(ev, "pane") } else { String::new() }));
    msg.insert("term_program".into(), json!(if in_tmux { "tmux" } else { "" }));
    msg.insert("machine".into(), json!(machine));
    let mut event_msg = |name: &str, message: String| {
        msg.insert("type".into(), json!("event"));
        msg.insert("event".into(), json!(name));
        msg.insert("message".into(), json!(message));
        if let Some(id) = p.get("prompt_id").filter(|v| !v.is_null()) {
            msg.insert("prompt_id".into(), id.clone());
        }
    };
    if let Some((name, message)) = crate::hook::event_for(&event, p) {
        event_msg(name, message);
        return Some(Value::Object(msg));
    }
    match event.as_str() {
        "failure" => {
            event_msg("failed", Some(s(p, "error_details")).filter(|d| !d.is_empty()).unwrap_or_else(|| s(p, "last_assistant_message")));
            msg.insert("error_type".into(), json!(Some(s(p, "error_type")).filter(|d| !d.is_empty()).unwrap_or_else(|| "error".into())));
        }
        "permission" => {
            let tool = s(p, "tool_name");
            msg.insert("type".into(), json!("ask"));
            msg.insert("kind".into(), json!(if tool == "AskUserQuestion" { "question" } else { "permission" }));
            msg.insert("tool_name".into(), json!(tool));
            msg.insert("tool_input".into(), p.get("tool_input").cloned().unwrap_or(json!({})));
            msg.insert("suggestions".into(), p.get("permission_suggestions").cloned().unwrap_or(json!([])));
        }
        // Ask me before: a tool call the hook let through its word check, with the branch of the session's folder
        // there (Cue can't look on the machine). Cue reads it whole, as it does a hosted Pi's (hub/guard.rs).
        "guard" => {
            msg.insert("type".into(), json!("guard"));
            msg.insert("tool_name".into(), json!(s(p, "tool_name")));
            msg.insert("tool_input".into(), p.get("tool_input").cloned().unwrap_or(json!({})));
            msg.insert("branch".into(), json!(s(ev, "branch")));
            msg.insert("agent_id".into(), json!(s(p, "agent_id")));
            msg.insert("checked".into(), json!(false));
        }
        _ => return None,
    }
    Some(Value::Object(msg))
}

/// Pi's extension (pi/cue.ts) on the machine: the event it sends Cue's socket on a Mac, handed over by the hook
/// ("pi" pi). Only a plain event, with the same fields a Claude Code event from a machine carries (never the machine's
/// process or terminal: Cue would look for them on this Mac).
fn pi_event(machine: &str, p: &Value) -> Option<Value> {
    let s = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    if s("type") != "event" || s("event").is_empty() {
        return None;
    }
    let pane = s("tmux_pane");
    let mut msg = Map::new();
    for k in ["event", "message", "session_id", "cwd", "transcript_path"] {
        msg.insert(k.into(), json!(s(k)));
    }
    if !s("driven_by").is_empty() {
        msg.insert("driven_by".into(), json!(s("driven_by")));
    }
    if let Some(turn) = p.get("turn").filter(|t| t.is_array()) {
        msg.insert("turn".into(), turn.clone());
    }
    msg.insert("type".into(), json!("event"));
    msg.insert("harness".into(), json!("pi"));
    msg.insert("term_program".into(), json!(if pane.is_empty() { "" } else { "tmux" }));
    msg.insert("tmux_pane".into(), json!(pane));
    msg.insert("machine".into(), json!(machine));
    Some(Value::Object(msg))
}

/// One line per event from a machine, in machines.log in Cue's data folder (cut back past 256 KB): when
/// the machine wrote it (from its id), when Cue got it, and for which session. What to look at when a
/// machine's session seems slow to report.
fn log(machine: &str, id: &str, ev: &Value) {
    let path = crate::server::cue_dir().join("machines.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 256 * 1024) {
        let _ = std::fs::rename(&path, path.with_extension("log.old"));
    }
    let written: u64 = id.split('-').next().and_then(|t| t.parse().ok()).unwrap_or(0);
    let now = crate::model::now_ms();
    let line = format!(
        "{now} {machine} {} {} written {written}s, {}s ago\n",
        ev["event"].as_str().unwrap_or("?"),
        ev["input"]["session_id"].as_str().unwrap_or("?"),
        (now / 1000).saturating_sub(written)
    );
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = f.write_all(line.as_bytes());
    }
}

pub(crate) fn log_raw(machine: &str, line: &str) {
    let path = crate::server::cue_dir().join("machines.log");
    let cut: String = line.chars().take(600).collect();
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = f.write_all(format!("{} {machine} UNREADABLE {cut}\n", crate::model::now_ms()).as_bytes());
    }
}

/// The session reads its log from a live copy on this Mac (machine_logs); the hooks carry on as well. A hosted
/// session's log Cue has already: no path.
fn local_transcript(m: &Machine, ev: &Value, msg: &mut Value, hosted: bool) {
    if hosted {
        msg["transcript_path"] = json!("");
    } else if let Some(remote) = msg["transcript_path"].as_str().filter(|p| !p.is_empty()).map(str::to_string) {
        // Never the machine's own path: Cue would read it on this Mac (a stat on /home can stall). No copy (it
        // couldn't start): no log for now, as for a session that has none.
        let local = if ev["event"] == "end" || (ev["event"] == "pi" && msg["event"] == "ended") {
            crate::machines::log_mirror::stop(m, &remote);
            crate::machines::log_mirror::copy_of(m, &remote)
        } else {
            crate::machines::log_mirror::local_copy(m, &remote)
        };
        msg["transcript_path"] = json!(local);
    }
}

/// Hand an event to Cue. A permission question waits for your answer (on its own thread) and sends it
/// back to the machine; answered elsewhere, an empty answer lets the agent's own prompt stand. A tool call
/// Ask me before checks waits the same way, for the answer the Mac's hook would give (hook::guard_answer):
/// empty lets it run, else it's the agent's PreToolUse output.
pub(super) fn handle(m: &Machine, id: &str, ev: Value) {
    log(&m.name, id, &ev);
    let Some(mut msg) = to_cue(&m.name, &ev) else { return };
    // Nothing of a session cue-host runs: Cue hears it from the session directly. Ask me before's check excepted
    // (only the hook makes it): Cue places it on the hosted session (hub/guard.rs `guarded`), whose log it has.
    let hosted = ev["hosted"] == "1";
    if hosted && ev["event"] != "guard" {
        return;
    }
    local_transcript(m, &ev, &mut msg, hosted);
    let guard = msg["type"] == "guard";
    if msg["type"] != "ask" && !guard {
        if let Some(mut s) = crate::hook::connect(Duration::from_millis(800)) {
            if s.write_all(format!("{msg}\n").as_bytes()).is_ok() {
                // Cue hangs up once it has taken the event in: wait for that (up to the timeout), so
                // the next line, and the machine counting as reached, come after it.
                let _ = s.shutdown(std::net::Shutdown::Write);
                let _ = std::io::Read::read(&mut s, &mut [0u8; 64]);
            }
        }
        return;
    }
    // Its answer carries the question's code, which the hook alone made: none (a hook from before codes, until the
    // next connection brings it up to date), and nothing is asked or answered; the agent's own flow goes on.
    let Some(nonce) = nonce_of(&ev) else {
        eprintln!("cue: {}: an ask without its code ({}), not answered", m.name, ev["event"].as_str().unwrap_or("?"));
        return;
    };
    let (m, id, p) = (m.clone(), id.to_string(), ev["input"].clone());
    std::thread::spawn(move || {
        let answer = if guard {
            crate::hook::guard_answer(&msg, msg["harness"].as_str().unwrap_or("claude")).map(|o| o.to_string()).unwrap_or_default()
        } else {
            ask(&msg).map(|d| crate::hook::to_claude(&d, &p).to_string()).unwrap_or_default()
        };
        let wrote = machines::run_with_input(&m.host, &format!(r#"umask 077; cat >"$HOME/.cue/out/{id}.tmp" && mv "$HOME/.cue/out/{id}.tmp" "$HOME/.cue/out/{id}.json""#), &answer_file(&nonce, &answer));
        // The hook takes an answer within a fifth of a second. Still there after a few: the hook had
        // stopped waiting (Cue was out of reach too long), so the agent never got it and is asking in
        // its terminal: Cue says so, instead of showing it at work on an answer it never had. A checked call
        // the hook stopped waiting on was stopped there (it never runs unasked): nothing to say.
        if !answer.is_empty() && wrote.is_ok() && !collected(&m.host, &id) {
            let _ = machines::run(&m.host, &format!(r#"rm -f "$HOME/.cue/out/{id}.json""#));
            if !guard {
                not_delivered(msg);
            }
        }
    });
}

/// The code the hook made for its question (32 hex digits), or None.
pub(super) fn nonce_of(ev: &Value) -> Option<String> {
    ev.get("nonce").and_then(Value::as_str).filter(|n| n.len() == 32 && n.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))).map(str::to_string)
}

/// The answer file the hook takes: the question's code on its first line, then what the agent gets (maybe nothing).
pub(super) fn answer_file(nonce: &str, answer: &str) -> String {
    format!("{nonce}\n{answer}")
}

/// Did the hook on the machine take answer `id` (the file is gone) within a few seconds?
fn collected(host: &str, id: &str) -> bool {
    let end = Instant::now() + Duration::from_secs(4);
    loop {
        // An answer that can't be checked (the line dropped again) counts as taken: no false alarm.
        match machines::run(host, &format!(r#"[ -e "$HOME/.cue/out/{id}.json" ] && echo here; true"#)) {
            Ok(o) if o.trim() == "here" => {}
            _ => return true,
        }
        if Instant::now() >= end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// Tell Cue the answer to the ask `msg` never reached its agent: it's asking in its terminal.
fn not_delivered(mut msg: Value) {
    let Some(o) = msg.as_object_mut() else { return };
    for k in ["kind", "tool_name", "tool_input", "suggestions"] {
        o.remove(k);
    }
    o.insert("type".into(), json!("event"));
    o.insert("event".into(), json!("answer_lost"));
    o.insert("message".into(), json!("Your answer from Cue didn't reach it (it had stopped waiting for Cue): it's asking in its terminal"));
    if let Some(mut s) = crate::hook::connect(Duration::from_millis(800)) {
        let _ = s.write_all(format!("{msg}\n").as_bytes());
    }
}

/// Ask Cue's socket and wait for the decision (None: answered elsewhere, or Cue went away).
fn ask(msg: &Value) -> Option<Value> {
    let mut s = crate::hook::connect(Duration::from_secs(1))?;
    s.write_all(format!("{msg}\n").as_bytes()).ok()?;
    let _ = s.set_read_timeout(None);
    for l in BufReader::new(s).lines() {
        let m: Value = serde_json::from_str(&l.ok()?).ok()?;
        match m.get("type").and_then(Value::as_str) {
            Some("decision") => return Some(m),
            Some("cancel") | Some("error") => return None,
            _ => {}
        }
    }
    None
}
