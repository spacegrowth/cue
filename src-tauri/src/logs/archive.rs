//! Claude Code's, Pi's and Codex's older sessions, for search by name: each transcript's name (your /rename, Pi's
//! /name, Codex's thread name), last prompt, folder and when it was last used.
//!
//! Only the last 64 KB of each Claude Code transcript is read (that's where Claude Code keeps re-writing those
//! entries; a Codex rollout's first line and its last 64 KB; a Pi file is read through for its name and prompt lines), only when the file changed, on a background thread: search
//! reads this small index and stays instant, and the transcripts' contents are never searched.

use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::sync::Mutex;

const TAIL: u64 = 64 * 1024;

#[derive(Clone, Default)]
struct Entry {
    session_id: String,
    /// "claude", "pi" or "codex".
    harness: &'static str,
    title: String,
    last_prompt: String,
    cwd: String,
    updated_ms: u64,
}

/// transcript path → (its modified time when read, what it says)
static INDEX: Mutex<Option<HashMap<String, (u64, Entry)>>> = Mutex::new(None);

/// Keep the index current: now, then about once a minute (only changed files are read again).
pub fn start() {
    std::thread::spawn(|| loop {
        refresh();
        std::thread::sleep(std::time::Duration::from_secs(60));
    });
}

fn refresh() {
    let Ok(home) = std::env::var("HOME") else { return };
    refresh_from(std::path::Path::new(&format!("{home}/.claude/projects")), &crate::hub::pi_sessions_dir(), &crate::hub::codex_sessions_dir());
}

/// The index read again from Claude Code's projects folder `claude`, Pi's sessions folder `pi` and Codex's `codex`.
pub(crate) fn refresh_from(claude: &std::path::Path, pi: &std::path::Path, codex: &std::path::Path) {
    let mut seen: HashMap<String, (u64, Entry)> = HashMap::new();
    let old = crate::locking::lock(&INDEX, "archive INDEX").clone().unwrap_or_default();
    index_folder(claude, read_entry, &old, &mut seen);
    index_folder(pi, read_pi_entry, &old, &mut seen);
    index_codex(codex, &old, &mut seen);
    *crate::locking::lock(&INDEX, "archive INDEX") = Some(seen);
}

/// Every transcript one folder down from `root` (a folder per project), read with `read` when it changed since
/// `old` had it, into `seen`.
fn index_folder(root: &std::path::Path, read: fn(&str, u64) -> Option<Entry>, old: &HashMap<String, (u64, Entry)>, seen: &mut HashMap<String, (u64, Entry)>) {
    let Ok(dirs) = std::fs::read_dir(root) else { return };
    for dir in dirs.flatten() {
        let Ok(files) = std::fs::read_dir(dir.path()) else { continue };
        // Top-level transcripts only: subagents/ holds a session's helpers, not sessions of its own.
        for f in files.flatten().filter(|f| f.path().extension().is_some_and(|e| e == "jsonl")) {
            index_file(&f, read, old, seen);
        }
    }
}

/// One transcript `f`, read with `read` when it changed since `old` had it, into `seen`.
fn index_file(f: &std::fs::DirEntry, read: fn(&str, u64) -> Option<Entry>, old: &HashMap<String, (u64, Entry)>, seen: &mut HashMap<String, (u64, Entry)>) {
    let path = f.path().to_string_lossy().to_string();
    let Some(mtime) = f.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64) else { return };
    let entry = match old.get(&path) {
        Some((m, e)) if *m == mtime => e.clone(),
        _ => match read(&path, mtime) {
            Some(e) => e,
            None => return,
        },
    };
    seen.insert(path, (mtime, entry));
}

/// Every Codex rollout under its sessions folder `root` (kept by day: `YYYY/MM/DD/rollout-<time>-<id>.jsonl`), into
/// `seen`, each named as Codex's own list names it now: a rename doesn't touch the rollout, only Codex's
/// `session_index.jsonl` beside the sessions folder (its last line for a thread wins).
fn index_codex(root: &std::path::Path, old: &HashMap<String, (u64, Entry)>, seen: &mut HashMap<String, (u64, Entry)>) {
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for f in rd.flatten() {
            let (p, name) = (f.path(), f.file_name().to_string_lossy().into_owned());
            if f.file_type().is_ok_and(|t| t.is_dir()) {
                dirs.push(p);
            } else if name.starts_with("rollout-") && name.ends_with(".jsonl") {
                index_file(&f, read_codex_entry, old, seen);
            }
        }
    }
    let names = codex_names(&root.parent().unwrap_or(root).join("session_index.jsonl"));
    for (_, e) in seen.values_mut().filter(|(_, e)| e.harness == "codex") {
        e.title = names.get(&e.session_id).cloned().unwrap_or_default();
    }
}

/// Codex's thread names (`session_index.jsonl`: one `{id, thread_name}` line per rename), by thread id.
fn codex_names(index: &std::path::Path) -> HashMap<String, String> {
    let text = std::fs::read_to_string(index).unwrap_or_default();
    let mut names = HashMap::new();
    for v in text.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()) {
        if let (Some(id), Some(name)) = (v.get("id").and_then(Value::as_str), v.get("thread_name").and_then(Value::as_str)) {
            names.insert(id.to_string(), name.trim().to_string());
        }
    }
    names
}

/// How much of a rollout's first line (`session_meta`, which carries Codex's whole instructions) is read at most.
const CODEX_HEAD: u64 = 512 * 1024;

/// A Codex rollout's thread id and folder (its first line, `session_meta`) and your last prompt (Codex's
/// `user_message` event, or a completed `UserMessage` item; the instructions it puts in as "user" messages, which
/// start with `<`, aren't yours), from its last `TAIL` bytes, as a Claude Code transcript's is read: a prompt older
/// than those isn't looked for. None for a thread Codex started itself (`codex_yours`).
fn read_codex_entry(path: &str, mtime: u64) -> Option<Entry> {
    let mut first = String::new();
    std::io::BufRead::read_line(&mut std::io::BufReader::new(std::fs::File::open(path).ok()?.take(CODEX_HEAD)), &mut first).ok()?;
    let head: Value = serde_json::from_str(first.trim()).ok()?;
    if head.get("type").and_then(Value::as_str) != Some("session_meta") || !codex_yours(&head["payload"]) {
        return None;
    }
    let s = |k: &str| head.pointer(&format!("/payload/{k}")).and_then(Value::as_str).unwrap_or("").to_string();
    let (session_id, cwd) = (s("id"), s("cwd"));
    let (text, whole) = tail_of(path)?;
    let mut prompt = String::new();
    // Starting mid-file, the first line is a fragment: skip it.
    for line in text.lines().skip(usize::from(!whole)).filter(|l| l.contains("\"user_message\"") || l.contains("\"UserMessage\"")) {
        let Ok(e) = serde_json::from_str::<Value>(line) else { continue };
        let p = e.get("payload").unwrap_or(&Value::Null);
        let said = match p.get("type").and_then(Value::as_str) {
            Some("user_message") => p.get("message").and_then(Value::as_str).unwrap_or("").to_string(),
            Some("item_completed") if p.pointer("/item/type").and_then(Value::as_str) == Some("UserMessage") => pi_text(p.pointer("/item/content").unwrap_or(&Value::Null)),
            _ => continue,
        };
        if !said.trim().is_empty() && !said.trim_start().starts_with('<') {
            prompt = said.trim().to_string();
        }
    }
    // A thread with no prompt of yours may still have a name (applied in `index_codex`): kept either way.
    (!session_id.is_empty()).then_some(Entry { session_id, harness: "codex", title: String::new(), last_prompt: prompt, cwd, updated_ms: mtime })
}

/// Whether a rollout's `session_meta` payload `meta` is a thread of yours, not one Codex started itself. Codex's own:
/// a sub-agent's (`source` `{"subagent": …}`: a review, a compaction, a thread it spawned), one under a parent thread,
/// or a fork Codex made (`forked_from_id`, with no `thread_source` of "user": a thread you started says so). As Codex
/// 0.178 writes them: `"source":"cli"|"vscode"|"exec"|…`, `"thread_source":"user"`, `"forked_from_id":"<id>"`.
fn codex_yours(meta: &Value) -> bool {
    let sub_agent = meta.get("source").and_then(Value::as_object).is_some_and(|o| o.keys().any(|k| k.eq_ignore_ascii_case("subagent")));
    let parent = ["parent_thread_id", "parentThreadId"].iter().any(|k| meta.get(*k).is_some_and(|v| !v.is_null()));
    let fork = meta.get("forked_from_id").is_some_and(|v| !v.is_null());
    let by_you = meta.get("thread_source").and_then(Value::as_str) == Some("user");
    !sub_agent && !parent && (!fork || by_you)
}

/// The last `TAIL` bytes of a file as text, and whether that's all of it.
fn tail_of(path: &str) -> Option<(String, bool)> {
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(len.saturating_sub(TAIL))).ok()?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).ok()?;
    Some((String::from_utf8_lossy(&buf).into_owned(), len <= TAIL))
}

/// Title, last prompt and folder from the end of one transcript.
fn read_entry(path: &str, mtime: u64) -> Option<Entry> {
    let (text, whole) = tail_of(path)?;
    let (mut custom, mut prompt, mut cwd) = (String::new(), String::new(), String::new());
    // Starting mid-file, the first line is a fragment: skip it.
    for line in text.lines().skip(usize::from(!whole)) {
        let Ok(e) = serde_json::from_str::<Value>(line) else { continue };
        let s = |k: &str| e.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        match e.get("type").and_then(Value::as_str) {
            Some("custom-title") => custom = s("customTitle"),
            Some("last-prompt") => prompt = s("lastPrompt"),
            _ => {}
        }
        if let Some(c) = e.get("cwd").and_then(Value::as_str) {
            cwd = c.to_string();
        }
    }
    let session_id = std::path::Path::new(path).file_stem()?.to_string_lossy().to_string();
    // Its name is the one you gave it (/rename): Claude's own AI title is never used as a name.
    let title = custom;
    (!title.is_empty() || !prompt.is_empty()).then_some(Entry { session_id, harness: "claude", title, last_prompt: prompt, cwd, updated_ms: mtime })
}

/// A Pi conversation's id and folder (its first line, the header), its name (`/name`, its last `session_info`) and
/// last prompt. Read through, not only its end: Pi writes a name once, often near the start (`--name`). Only the
/// lines that can be those are parsed (Pi writes compact JSON), so a long conversation reads fast.
fn read_pi_entry(path: &str, mtime: u64) -> Option<Entry> {
    let mut lines = std::io::BufRead::lines(std::io::BufReader::new(std::fs::File::open(path).ok()?));
    let head: Value = serde_json::from_str(&lines.next()?.ok()?).ok()?;
    if head.get("type").and_then(Value::as_str) != Some("session") {
        return None;
    }
    let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let (session_id, cwd) = (s(&head, "id"), s(&head, "cwd"));
    let (mut name, mut prompt) = (String::new(), String::new());
    for line in lines.map_while(Result::ok) {
        let info = line.contains("\"session_info\"");
        if !info && !line.contains("\"role\":\"user\"") {
            continue;
        }
        let Ok(e) = serde_json::from_str::<Value>(&line) else { continue };
        match e.get("type").and_then(Value::as_str) {
            Some("session_info") if e.get("name").is_some() => name = s(&e, "name"),
            Some("message") if e.pointer("/message/role").and_then(Value::as_str) == Some("user") => {
                let said = pi_text(e.pointer("/message/content").unwrap_or(&Value::Null));
                if !said.trim().is_empty() {
                    prompt = said.trim().to_string();
                }
            }
            _ => {}
        }
    }
    (!session_id.is_empty() && (!name.is_empty() || !prompt.is_empty())).then_some(Entry { session_id, harness: "pi", title: name, last_prompt: prompt, cwd, updated_ms: mtime })
}

/// A Pi message's words: its text, or its text blocks joined.
fn pi_text(content: &Value) -> String {
    match content {
        Value::String(s) => s.clone(),
        Value::Array(blocks) => blocks.iter().filter(|b| b.get("type").and_then(Value::as_str) == Some("text")).filter_map(|b| b.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    }
}

/// Older sessions whose title, last prompt or folder has `q` (case-insensitive), newest first,
/// leaving out any session in `skip` (ones Cue already knows, shown as live or closed).
pub fn find(q: &str, skip: &std::collections::HashSet<String>, limit: usize) -> Vec<Value> {
    let q = q.trim().to_lowercase();
    if q.is_empty() {
        return vec![];
    }
    let guard = crate::locking::lock(&INDEX, "archive INDEX");
    let Some(index) = guard.as_ref() else { return vec![] };
    let mut hits: Vec<&Entry> = index
        .values()
        .map(|(_, e)| e)
        .filter(|e| !skip.contains(&e.session_id))
        .filter(|e| [&e.title, &e.last_prompt, &e.cwd].iter().any(|t| t.to_lowercase().contains(&q)))
        .collect();
    hits.sort_by(|a, b| b.updated_ms.cmp(&a.updated_ms));
    hits.dedup_by(|a, b| a.session_id == b.session_id);
    hits.into_iter()
        .take(limit)
        .map(|e| {
            let project = e.cwd.rsplit('/').next().unwrap_or("").to_string();
            json!({ "kind": "older", "session_id": e.session_id, "name": e.title, "project": project, "cwd": e.cwd,
                    "harness": e.harness, "at_ms": e.updated_ms, "last": e.last_prompt, "last_role": "you", "ended": true })
        })
        .collect()
}

/// An older session, as Resume needs it.
pub struct Older {
    pub path: String,
    pub cwd: String,
    pub title: String,
    /// "claude", "pi" or "codex".
    pub harness: &'static str,
}

/// An older session's transcript, folder, title and agent, so Resume can pick it up there and show it in Cue.
pub fn lookup(session_id: &str) -> Option<Older> {
    let guard = crate::locking::lock(&INDEX, "archive INDEX");
    let (path, (_, e)) = guard.as_ref()?.iter().find(|(_, (_, e))| e.session_id == session_id)?;
    (!e.cwd.is_empty()).then(|| Older { path: path.clone(), cwd: e.cwd.clone(), title: e.title.clone(), harness: e.harness })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn reads_the_title_prompt_and_folder_from_the_end() {
        let dir = std::env::temp_dir().join(format!("cue-archive-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("abc-123.jsonl");
        let mut f = std::fs::File::create(&path).unwrap();
        for l in [
            json!({"type":"user","cwd":"/Users/v/dev/cue","message":{"content":"hi"}}),
            json!({"type":"ai-title","aiTitle":"Waiting status line clarity"}),
            json!({"type":"custom-title","customTitle":"cue-bug-fixes"}),
            json!({"type":"last-prompt","lastPrompt":"can we search old sessions by name"}),
        ] {
            writeln!(f, "{l}").unwrap();
        }
        let e = read_entry(path.to_str().unwrap(), 7).unwrap();
        assert_eq!((e.session_id.as_str(), e.title.as_str(), e.cwd.as_str()), ("abc-123", "cue-bug-fixes", "/Users/v/dev/cue"));
        assert_eq!(e.last_prompt, "can we search old sessions by name");
        // Only Claude's own AI title: no name.
        let p2 = dir.join("def-456.jsonl");
        let mut f2 = std::fs::File::create(&p2).unwrap();
        for l in [json!({"type":"ai-title","aiTitle":"Waiting status line clarity"}), json!({"type":"last-prompt","lastPrompt":"hi"})] {
            writeln!(f2, "{l}").unwrap();
        }
        assert_eq!(read_entry(p2.to_str().unwrap(), 7).unwrap().title, "");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Lines as a real Codex (0.178) writes them, trimmed: its session_meta, the instructions it puts in as a "user"
    /// message, your messages as completed UserMessage items (an older Codex's `user_message` events too).
    #[test]
    fn a_codex_rollout_gives_its_thread_folder_and_your_last_prompt_and_codexs_list_its_name() {
        let root = std::env::temp_dir().join(format!("cue-archive-codex-{}", std::process::id()));
        let day = root.join("sessions/2026/12/16");
        std::fs::create_dir_all(&day).unwrap();
        let path = day.join("rollout-2026-12-16T22-15-50-01a282a4-8770.jsonl");
        let mut f = std::fs::File::create(&path).unwrap();
        for l in [
            json!({"type":"session_meta","payload":{"id":"01a282a4-8770","cwd":"/w/api","base_instructions":{"text":"You are a coding agent"}}}),
            json!({"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"<environment_context>\n</environment_context>"}]}}),
            json!({"type":"event_msg","payload":{"type":"user_message","message":"an older Codex's prompt"}}),
            json!({"type":"event_msg","payload":{"type":"item_completed","item":{"type":"UserMessage","content":[{"type":"text","text":"speed up the invoices page","text_elements":[]},{"type":"local_image","path":"/x.png"}]}}}),
            json!({"type":"event_msg","payload":{"type":"item_completed","item":{"type":"AgentMessage","content":[{"type":"Text","text":"On it."}]}}}),
        ] {
            writeln!(f, "{l}").unwrap();
        }
        std::fs::write(day.join("notes.jsonl"), "{}\n").unwrap();
        let e = read_codex_entry(path.to_str().unwrap(), 7).unwrap();
        assert_eq!((e.session_id.as_str(), e.cwd.as_str(), e.last_prompt.as_str(), e.harness), ("01a282a4-8770", "/w/api", "speed up the invoices page", "codex"));
        assert!(read_codex_entry(day.join("notes.jsonl").to_str().unwrap(), 7).is_none(), "not a rollout");

        let index = root.join("session_index.jsonl");
        std::fs::write(&index, "{\"id\":\"01a282a4-8770\",\"thread_name\":\"invoices\",\"updated_at\":\"x\"}\n{\"id\":\"01a282a4-8770\",\"thread_name\":\"invoices-speed\",\"updated_at\":\"y\"}\n").unwrap();
        let mut seen = HashMap::new();
        index_codex(&root.join("sessions"), &HashMap::new(), &mut seen);
        let got: Vec<&Entry> = seen.values().map(|(_, e)| e).collect();
        assert_eq!(got.iter().map(|e| (e.session_id.as_str(), e.title.as_str())).collect::<Vec<_>>(), [("01a282a4-8770", "invoices-speed")], "only rollouts, named as Codex's list names them now");
        std::fs::remove_dir_all(&root).ok();
    }

    /// The `session_meta` lines of Codex 0.178's rollouts, trimmed: yours (`codex exec`, an app server's, a fork you
    /// made) are listed; a sub-agent's (a review, a thread it spawned), one under a parent, a fork Codex made aren't.
    #[test]
    fn only_codex_threads_you_started_are_listed() {
        for (meta, yours) in [
            (json!({ "id": "a", "source": "exec", "thread_source": "user" }), true),
            (json!({ "id": "b", "source": "vscode" }), true),
            (json!({ "id": "c", "source": "cli", "thread_source": "user", "forked_from_id": "a" }), true),
            (json!({ "id": "d", "source": { "subagent": "review" } }), false),
            (json!({ "id": "e", "source": { "subagent": { "thread_spawn": { "parent_thread_id": "a", "depth": 1 } } } }), false),
            (json!({ "id": "f", "source": { "subAgent": "compact" } }), false),
            (json!({ "id": "g", "source": "vscode", "parent_thread_id": "a" }), false),
            (json!({ "id": "h", "source": "vscode", "forked_from_id": "a", "forked_from_ordinal_exclusive": 49 }), false),
        ] {
            assert_eq!(codex_yours(&meta), yours, "{meta}");
        }
    }

    /// A rollout read as a transcript is: its first line and its end only, a prompt only from that end.
    #[test]
    fn a_long_codex_rollout_is_read_at_its_first_line_and_end_only() {
        let dir = std::env::temp_dir().join(format!("cue-archive-codex-long-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rollout-2026-12-16T22-15-50-long-1.jsonl");
        let mut f = std::fs::File::create(&path).unwrap();
        writeln!(f, "{}", json!({ "type": "session_meta", "payload": { "id": "long-1", "cwd": "/w/api", "source": "cli", "thread_source": "user" } })).unwrap();
        let said = |t: &str| json!({ "type": "event_msg", "payload": { "type": "item_completed", "item": { "type": "UserMessage", "content": [{ "type": "text", "text": t }] } } });
        writeln!(f, "{}", said("a prompt long ago")).unwrap();
        let filler = json!({ "type": "response_item", "payload": { "type": "function_call_output", "output": "x".repeat(1000) } });
        for _ in 0..(2 * TAIL / 1000) {
            writeln!(f, "{filler}").unwrap();
        }
        drop(f);
        let e = read_codex_entry(path.to_str().unwrap(), 1).unwrap();
        assert_eq!((e.session_id.as_str(), e.cwd.as_str(), e.last_prompt.as_str()), ("long-1", "/w/api", ""), "the folder from its first line; no prompt in its end");
        let mut f = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
        writeln!(f, "{}", said("the latest one")).unwrap();
        drop(f);
        assert_eq!(read_codex_entry(path.to_str().unwrap(), 2).unwrap().last_prompt, "the latest one");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_long_pi_conversation_keeps_the_name_it_was_given_at_its_start() {
        let dir = std::env::temp_dir().join(format!("cue-archive-pi-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("2026-12-14T10-00-00-000Z_pi-long.jsonl");
        let mut f = std::fs::File::create(&path).unwrap();
        writeln!(f, "{}", json!({"type":"session","id":"pi-long","cwd":"/w/app"})).unwrap();
        writeln!(f, "{}", json!({"type":"session_info","name":"billing-fork"})).unwrap();
        let big = "x".repeat(4096);
        for _ in 0..40 {
            writeln!(f, "{}", json!({"type":"message","message":{"role":"assistant","content":[{"type":"text","text":big}]}})).unwrap();
        }
        writeln!(f, "{}", json!({"type":"message","message":{"role":"user","content":[{"type":"text","text":"and the totals"}]}})).unwrap();
        writeln!(f, "{}", json!({"type":"message","message":{"role":"toolResult","content":[{"type":"text","text":"y".repeat(100_000)}]}})).unwrap();
        let e = read_pi_entry(path.to_str().unwrap(), 7).unwrap();
        assert_eq!((e.session_id.as_str(), e.title.as_str(), e.last_prompt.as_str(), e.cwd.as_str(), e.harness), ("pi-long", "billing-fork", "and the totals", "/w/app", "pi"));
        std::fs::remove_dir_all(&dir).ok();
    }
}
