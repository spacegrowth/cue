//! Codex's rollout entries in the shape of Claude Code's transcript.

use serde_json::{json, Value};
use std::collections::HashMap;

/// One Codex rollout entry in the shape of Claude Code's transcript: your message (its `user_message`
/// event; the instructions Codex puts in as "user" messages aren't yours), its words, commands
/// (`exec_command`, `shell`) and patches (`apply_patch`), and their results. `write_stdin` (checking on
/// a command still running) is left out.
pub(super) fn from_codex(e: &Value, patches: &mut HashMap<String, String>) -> Vec<Value> {
    let ts = e.get("timestamp").cloned().unwrap_or(Value::Null);
    let p = e.get("payload").cloned().unwrap_or(Value::Null);
    let ptype = p.get("type").and_then(Value::as_str).unwrap_or("");
    match (e.get("type").and_then(Value::as_str), ptype) {
        (Some("event_msg"), "user_message" | "item_completed") => {
            let text = if ptype == "user_message" {
                p.get("message").and_then(Value::as_str).unwrap_or("").to_string()
            } else if p.pointer("/item/type").and_then(Value::as_str) == Some("UserMessage") {
                p.pointer("/item/content").and_then(Value::as_array).into_iter().flatten()
                    .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
                    .filter_map(|b| b.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join("\n")
            } else { return vec![] };
            let text = text.trim().to_string();
            if text.is_empty() || text.starts_with('<') {
                return vec![];
            }
            vec![json!({ "type": "user", "timestamp": ts, "message": { "content": text } })]
        }
        (Some("response_item"), "message") if p.get("role").and_then(Value::as_str) == Some("assistant") => {
            let text: String = p.get("content").and_then(Value::as_array).into_iter().flatten().filter_map(|b| b.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join("\n");
            if text.trim().is_empty() {
                return vec![];
            }
            vec![json!({ "type": "assistant", "timestamp": ts, "message": { "content": [{ "type": "text", "text": text }] } })]
        }
        (Some("response_item"), "function_call" | "custom_tool_call") => codex_call(&p, ts, patches),
        (Some("response_item"), "function_call_output" | "custom_tool_call_output") => codex_output(&p, ts, patches),
        _ => vec![],
    }
}

/// How much of a rollout's end `recent_context` reads.
const RECENT_TAIL: u64 = 256 * 1024;

/// Your and Codex's last `n` messages in the rollout at `path` (its last 256 KB), as a session's recent context: what
/// a Codex resumed or moved into Cue shows as its last words in Active, as a Claude Code session's transcript gives
/// them (transcript::recent_context). The instructions Codex puts in as "user" messages aren't among them.
pub fn recent_context(path: &str, n: usize) -> Vec<crate::model::Ctx> {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(path) else { return vec![] };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let mut buf = Vec::new();
    if f.seek(SeekFrom::Start(len.saturating_sub(RECENT_TAIL))).and_then(|_| f.read_to_end(&mut buf)).is_err() {
        return vec![];
    }
    let text = String::from_utf8_lossy(&buf);
    let mut patches = HashMap::new();
    // A partial first line (read from mid-file) doesn't parse and is passed over.
    let shaped: Vec<Value> = text.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).flat_map(|e| from_codex(&e, &mut patches)).collect();
    crate::logs::transcript::recent_context_of(shaped.into_iter(), n)
}

/// A Codex tool call as Claude Code's tool_use: its commands as Bash, its patches as Edit (kept by call
/// id for their result), anything else by its own name.
fn codex_call(p: &Value, ts: Value, patches: &mut HashMap<String, String>) -> Vec<Value> {
    let name = p.get("name").and_then(Value::as_str).unwrap_or("");
    let id = p.get("call_id").cloned().unwrap_or(Value::Null);
    let args: Value = p.get("arguments").and_then(Value::as_str).and_then(|a| serde_json::from_str(a).ok()).unwrap_or(Value::Null);
    // A custom tool's text (apply_patch's patch); called as a function, its `input` argument.
    let raw = p.get("input").or_else(|| args.get("input")).and_then(Value::as_str).unwrap_or("");
    let (tool, input) = match name {
        "write_stdin" => return vec![],
        "exec_command" => ("Bash".to_string(), json!({ "command": args.get("cmd").cloned().unwrap_or(Value::Null) })),
        "shell" | "local_shell" | "container.exec" => {
            let argv: Vec<&str> = args.get("command").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
            let cmd = if argv.len() >= 3 && argv[1] == "-lc" { argv[2].to_string() } else { argv.join(" ") };
            ("Bash".to_string(), json!({ "command": cmd }))
        }
        "apply_patch" => {
            if let Some(i) = id.as_str() {
                patches.insert(i.to_string(), raw.to_string());
            }
            let file = raw.lines().find_map(|l| ["*** Update File: ", "*** Add File: ", "*** Delete File: "].iter().find_map(|m| l.strip_prefix(m))).unwrap_or("").trim().to_string();
            ("Edit".to_string(), json!({ "file_path": file }))
        }
        // The Codex app's own tool: a script it runs (JavaScript). Often it only runs a shell
        // command (`tools.exec_command({"cmd": "…"})`): then it reads as that command.
        "exec" => match script_command(raw) {
            Some(cmd) => ("Bash".to_string(), json!({ "command": cmd })),
            None => ("CodexScript".to_string(), json!({ "script": raw })),
        },
        n => (n.to_string(), if args.is_null() { json!({ "input": raw }) } else { args }),
    };
    vec![json!({ "type": "assistant", "timestamp": ts, "message": { "content": [{ "type": "tool_use", "id": id, "name": tool, "input": input }] } })]
}

/// A Codex tool's output as Claude Code's tool_result: its exit code, what it printed, and a patch's diff.
fn codex_output(p: &Value, ts: Value, patches: &HashMap<String, String>) -> Vec<Value> {
    let id = p.get("call_id").and_then(Value::as_str).unwrap_or("").to_string();
    let text = match p.get("output") {
        Some(Value::String(t)) => t.clone(),
        Some(Value::Array(a)) => a.iter().filter_map(|b| b.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join("\n"),
        Some(Value::Object(o)) => o.get("output").and_then(Value::as_str).unwrap_or("").to_string(),
        _ => String::new(),
    };
    // "Process exited with code 1" / "Exit code: 1" up top, then "Output:" and what it printed.
    let code = ["exited with code ", "Exit code: "].iter().find_map(|m| text.split(m).nth(1).map(|r| r.chars().take_while(char::is_ascii_digit).collect::<String>())).and_then(|c| c.parse::<i64>().ok());
    let body = text.split_once("Output:\n").map(|(_, b)| b.to_string()).unwrap_or_else(|| text.clone());
    // A patch that didn't apply says so in words ("apply_patch verification failed: …"), with no exit code.
    let failed = match patches.contains_key(&id) {
        true => code != Some(0) && !crate::desk::hub::theirs::theirs_codex::patch_worked(p.get("output").unwrap_or(&Value::Null)),
        false => code.is_some_and(|c| c != 0),
    };
    let extra = match patches.get(&id) {
        Some(patch) => json!({ "structuredPatch": codex_patch(patch) }),
        None => json!({ "stdout": body }),
    };
    let shown = match code {
        Some(c) if failed => format!("Exit code {c}\n{body}"),
        _ => body,
    };
    vec![json!({
        "type": "user", "timestamp": ts, "toolUseResult": extra,
        "message": { "content": [{ "type": "tool_result", "tool_use_id": id, "content": shown, "is_error": failed }] },
    })]
}

/// How far apart an older Codex stamps a message's `user_message` event and its item (`codex_shaped`).
const TWIN_MS: u64 = 2000;

/// A Codex rollout's lines as Claude Code transcript entries, for what reads a session's whole conversation (the Desk's
/// own-lines reads, the Stop hook's turn, the chat's earlier messages; #1713). Each carries its folder (`cwd`: the
/// session_meta's and each turn_context's; a call's own `workdir` when it says one, for the call and its result), and a
/// patch names each file it changes as its own call (`patch_calls`), as a Pi's edit does (pi.rs). An older Codex logs
/// your message twice, its `user_message` event then its item moments later (`TWIN_MS`): one message. Codex 0.178 logs
/// only the item, so two items are always two messages, as are the same words sent again later.
/// Every entry carries a folder, as every line of a Claude Code transcript does: a session that only talked worked in
/// its folder (`worked_between`), as a Claude Code one reports.
pub(super) fn codex_shaped(lines: impl Iterator<Item = Value>) -> Vec<Value> {
    let (mut cwd, mut patches, mut out) = (String::new(), HashMap::new(), Vec::<Value>::new());
    // Each call's folder, by call id, for its result.
    let mut dirs: HashMap<String, String> = HashMap::new();
    // The last message of yours kept: its words, when, and whether it came from a `user_message` event.
    let mut last_said: Option<(String, u64, bool)> = None;
    for e in lines {
        let p = e.get("payload").unwrap_or(&Value::Null);
        if matches!(e.get("type").and_then(Value::as_str), Some("session_meta" | "turn_context")) {
            if let Some(c) = p.get("cwd").and_then(Value::as_str).filter(|c| c.starts_with('/')) {
                cwd = c.trim_end_matches('/').to_string();
            }
        }
        let args: Value = p.get("arguments").and_then(Value::as_str).and_then(|a| serde_json::from_str(a).ok()).unwrap_or(Value::Null);
        let call = p.get("call_id").and_then(Value::as_str).unwrap_or("").to_string();
        let here = match args.get("workdir").and_then(Value::as_str).and_then(|w| folder_in(&cwd, w)) {
            Some(w) => w,
            None => dirs.get(&call).cloned().unwrap_or_else(|| cwd.clone()),
        };
        if !call.is_empty() && !dirs.contains_key(&call) {
            dirs.insert(call.clone(), here.clone());
        }
        for mut t in from_codex(&e, &mut patches) {
            // Your message: an item whose `user_message` event was the last message kept, the same words within moments,
            // is that event's twin, whatever landed between. Two of one kind are two messages ("go", then "go" again
            // after Esc), and so is anything whose stamp is missing.
            if let Some(text) = t.pointer("/message/content").and_then(Value::as_str).map(str::to_string) {
                let at = crate::logs::transcript::stamp(&t);
                let event = p.get("type").and_then(Value::as_str) == Some("user_message");
                let twin = !event && at > 0 && last_said.as_ref().is_some_and(|(s, when, was_event)| *was_event && *s == text && *when > 0 && at.abs_diff(*when) <= TWIN_MS);
                if twin {
                    continue;
                }
                last_said = Some((text, at, event));
            }
            if let Some(blocks) = t.pointer_mut("/message/content").and_then(Value::as_array_mut) {
                *blocks = blocks.drain(..).flat_map(|b| patch_calls(b, &patches)).collect();
            }
            if !here.is_empty() {
                t["cwd"] = here.clone().into();
            }
            out.push(t);
        }
    }
    out
}

/// A call's `workdir` as a full folder: absolute as it is, relative taken in `cwd`, its `.` and `..` worked out. None
/// when it can't be known (empty, or relative with no folder to take it in): its line keeps the session's folder.
pub(super) fn folder_in(cwd: &str, workdir: &str) -> Option<String> {
    let full = match workdir.trim() {
        "" => return None,
        w if w.starts_with('/') => w.to_string(),
        _ if !cwd.starts_with('/') => return None,
        w => format!("{cwd}/{w}"),
    };
    let mut parts: Vec<&str> = vec![];
    for p in full.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    Some(format!("/{}", parts.join("/")))
}

/// A tool call as the calls it stands for: an apply_patch (its patch kept by call id) as one per file, each by the
/// call's id: an updated file an Edit with each hunk's old and new text (as MultiEdit's parts), an added one a Write of
/// its lines, a deleted or moved one (both its ends) an Edit of one part with old and new text empty: changed, its text
/// not known (what desk/hub/landing/commit.rs `edit_still_in` takes as such). Any other call as it is.
fn patch_calls(b: Value, patches: &HashMap<String, String>) -> Vec<Value> {
    let Some(raw) = (b.get("type").and_then(Value::as_str) == Some("tool_use")).then(|| b.get("id").and_then(Value::as_str)).flatten().and_then(|id| patches.get(id)) else { return vec![b] };
    let call = |name: &str, input: Value| json!({ "type": "tool_use", "id": b["id"].clone(), "name": name, "input": input });
    let blind = |f: &str| call("Edit", json!({ "file_path": f.trim(), "edits": [{ "old_string": "", "new_string": "" }] }));
    // The file being written: (Write or not, its path, its lines).
    let mut at: Option<(bool, String, Vec<&str>)> = None;
    let mut out = vec![];
    let done = |at: Option<(bool, String, Vec<&str>)>, out: &mut Vec<Value>| match at {
        Some((true, f, body)) => out.push(call("Write", json!({ "file_path": f, "content": body.iter().map(|l| format!("{}\n", l.strip_prefix('+').unwrap_or(l))).collect::<String>() }))),
        Some((false, f, body)) => {
            let edits: Vec<Value> = crate::desk::hub::theirs::theirs_codex::hunks(&body.join("\n")).into_iter().map(|(old, new)| json!({ "old_string": old, "new_string": new })).collect();
            out.push(call("Edit", json!({ "file_path": f, "edits": edits })));
        }
        None => {}
    };
    for l in raw.lines() {
        if let Some(f) = l.strip_prefix("*** Update File: ") {
            done(at.take(), &mut out);
            at = Some((false, f.trim().to_string(), vec![]));
        } else if let Some(f) = l.strip_prefix("*** Add File: ") {
            done(at.take(), &mut out);
            at = Some((true, f.trim().to_string(), vec![]));
        } else if let Some(f) = l.strip_prefix("*** Delete File: ") {
            done(at.take(), &mut out);
            out.push(blind(f));
        } else if let Some(f) = l.strip_prefix("*** Move to: ") {
            if let Some((_, from, _)) = at.take() {
                out.push(blind(&from));
            }
            out.push(blind(f));
        } else if let Some((write, _, body)) = at.as_mut() {
            // "*** End of File" and the like end a hunk, as "@@" does.
            match l.starts_with("*** ") {
                false => body.push(l),
                true if !*write => body.push("@@"),
                true => {}
            }
        }
    }
    done(at, &mut out);
    out
}

/// The shell command a Codex app script runs, when that's all it is: `exec_command({"cmd": "…"})`.
pub(super) fn script_command(script: &str) -> Option<String> {
    if script.matches("exec_command(").count() != 1 {
        return None;
    }
    let after = &script[script.find("\"cmd\"")? + 5..];
    let quote = after.find('"')?;
    let mut strings = serde_json::Deserializer::from_str(&after[quote..]).into_iter::<String>();
    strings.next()?.ok().filter(|c| !c.trim().is_empty())
}

/// An apply_patch patch as Claude Code's structured patch: one hunk per "@@" part, its +/−/context lines.
fn codex_patch(patch: &str) -> Value {
    let mut hunks: Vec<Vec<String>> = vec![];
    for l in patch.lines() {
        if l.starts_with("*** ") {
            continue;
        }
        if l.starts_with("@@") {
            hunks.push(vec![]);
            continue;
        }
        if hunks.is_empty() {
            hunks.push(vec![]);
        }
        let line = if l.starts_with('+') || l.starts_with('-') || l.starts_with(' ') { l.to_string() } else { format!(" {l}") };
        hunks.last_mut().unwrap().push(line);
    }
    Value::Array(hunks.into_iter().filter(|h| !h.is_empty()).map(|h| json!({ "lines": h })).collect())
}
