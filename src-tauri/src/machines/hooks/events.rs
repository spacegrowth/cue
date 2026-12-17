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

/// Whether a machine's event marked hosted (CUE_HOSTED there) is the very session Cue started, as the Mac's hook
/// decides it (hook.rs `hosted_here`, #1713). Its hook sends only another id than the one Cue named
/// (`hosted_session`), with the agent's processes above it (`chain`, `|` between them, nearest first). A brand-new
/// Codex is named by the id Cue picked, whose marker is on this Mac (`marker`, as Cue writes it for a machine's too).
/// None named (an older hook): hosted, as before.
fn hosted_there(ev: &Value, marker: impl Fn(&str) -> Option<String>) -> bool {
    let named = ev["hosted_session"].as_str().filter(|n| !n.is_empty()).map(str::to_string);
    if named.is_none() {
        return true;
    }
    let named = crate::hosted::named_session(named, marker);
    let harness = ev["harness"].as_str().filter(|h| !h.is_empty()).unwrap_or("claude");
    let chain = ev["chain"].as_str().unwrap_or_default();
    crate::hook::hosted_here(true, &named, ev["input"]["session_id"].as_str().unwrap_or_default(), || crate::hook::chain_started_by_cue(chain, harness))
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
    let hosted = ev["hosted"] == "1" && hosted_there(&ev, |picked| std::fs::read_to_string(crate::hosted::codex_new_marker(picked)).ok());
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

#[cfg(test)]
mod hosted_tests {
    use super::*;

    /// #1713: a machine's hosted event goes to Cue only for another id than the one Cue named, and Cue decides from
    /// the agent's processes there; a brand-new Codex's id is read from its marker on this Mac.
    #[test]
    fn a_machines_hosted_event_is_silenced_only_for_the_session_cue_started() {
        let cue_host = "/bin/sh /home/me/.cue/cue-hook.sh stop codex|codex app-server|/home/me/.cue/bin/cue-host serve|";
        let inner = "/bin/sh /home/me/.cue/cue-hook.sh stop codex|codex exec fix|/bin/zsh -lc codex exec fix|codex app-server|cue-host|";
        let ev = |named: &str, sid: &str, chain: &str| json!({ "event": "stop", "harness": "codex", "hosted": "1", "hosted_session": named, "chain": chain, "input": { "session_id": sid } });
        let no_marker = |_: &str| None;
        assert!(hosted_there(&ev("", "th-1", ""), no_marker), "an older hook names none: hosted, as before");
        assert!(hosted_there(&ev("th-1", "th-1", ""), no_marker), "the session Cue started");
        assert!(!hosted_there(&ev("th-1", "inner-2", inner), no_marker), "an agent started inside it shows as its own session");
        assert!(hosted_there(&ev("th-1", "after-clear", cue_host), no_marker), "the same process under a new id");
        assert!(hosted_there(&ev("th-1", "after-clear", ""), no_marker), "its processes unknown: kept hosted");
        // A brand-new Codex on the machine: its marker is on this Mac.
        let new = format!("{}p-1", crate::hosted::CODEX_NEW);
        let marker = |picked: &str| (picked == "p-1").then(|| "th-9".to_string());
        assert!(hosted_there(&ev(&new, "th-9", inner), marker), "its own id, from its marker");
        assert!(!hosted_there(&ev(&new, "inner-2", inner), marker), "an agent started inside it isn't silenced");
        assert!(hosted_there(&ev(&new, "th-9", ""), |_: &str| Some(String::new())), "its id not known yet: any session is it");
        assert!(!hosted_there(&ev(&new, "inner-2", inner), no_marker), "no marker: its processes tell");
        assert!(hosted_there(&ev(&new, "th-9", cue_host), no_marker));
    }

    /// Ask me before on a machine: an agent started inside a hosted session is checked as its own, not as the hosted one.
    #[test]
    fn a_guard_from_an_agent_inside_a_hosted_session_is_its_own() {
        let inner = "/bin/sh /home/me/.cue/cue-hook.sh guard codex|codex exec fix|/bin/zsh -lc codex exec fix|codex app-server|cue-host|";
        let guard = json!({ "event": "guard", "harness": "codex", "hosted": "1", "hosted_session": "th-1", "chain": inner, "input": { "session_id": "inner-2" } });
        assert!(!hosted_there(&guard, |_: &str| None));
    }

    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    /// A home for the hook on a made-up machine, with a stub `ps` on PATH: above the hook, a Codex cue-host started.
    fn machine_home(name: &str) -> (PathBuf, PathBuf) {
        let home = std::env::temp_dir().join(format!("cue-mh-chain-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join(".cue/in")).unwrap();
        std::fs::create_dir_all(home.join(".cue/out")).unwrap();
        let bin = home.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let ps = "#!/bin/sh\nfor a; do last=$a; done\ncase \"$*\" in\n  *args=*) case $last in 2001) echo 'codex app-server' ;; 2002) echo '/home/me/.cue/bin/cue-host serve' ;; *) echo '/bin/sh /home/me/.cue/cue-hook.sh stop codex' ;; esac ;;\n  *ppid=*) case $last in 2001) echo 2002 ;; 2002) echo 1 ;; *) echo 2001 ;; esac ;;\nesac\n";
        std::fs::write(bin.join("ps"), ps).unwrap();
        std::fs::set_permissions(bin.join("ps"), std::fs::Permissions::from_mode(0o755)).unwrap();
        (home, bin)
    }

    /// The hook run for `event` with `input`, in a hosted session Cue named `named`; for a guard, Cue watching (it
    /// waits on an answer: left running, and ended once its question is in).
    /// #1718: what it sent is told by the hook itself, never by a clock: its own file (named `<time>-<its pid>`,
    /// put in place whole) or its end without one. A fixed 5 seconds read a run slowed by the full test run (up to 7
    /// seconds while other tests start processes) as "nothing sent". Its input is a file, not a pipe: on macOS a
    /// process another test starts just as the pipe is made can keep its write end, and `cat` would wait on it.
    fn run_hook(home: &Path, bin: &Path, event: &str, named: &str, input: &Value) -> Option<Value> {
        if event == "guard" {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
            std::fs::write(home.join(".cue/watching"), format!("{now}\n")).unwrap();
        }
        let input_file = home.join("input.json");
        std::fs::write(&input_file, input.to_string()).unwrap();
        let path = format!("{}:/usr/bin:/bin", bin.display());
        let mut c = Command::new("/bin/sh").arg("-c").arg(super::super::scripts::SCRIPT).arg("cue-hook").args([event, "codex"]).env("HOME", home).env("PATH", path).env("CUE_HOSTED", "1").env("CUE_HOSTED_SESSION", named).stdin(std::fs::File::open(&input_file).unwrap()).stdout(Stdio::null()).spawn().unwrap();
        let ours = format!("-{}.json", c.id());
        // Only so a broken hook can't hang the test: never what decides whether it sent.
        let stuck = Instant::now() + Duration::from_secs(120);
        let found = loop {
            // Whether it had ended, asked before looking: one that wrote and then ended is still seen.
            let ended = c.try_wait().unwrap().is_some();
            let written = std::fs::read_dir(home.join(".cue/in")).unwrap().flatten().map(|e| e.path()).find(|p| p.to_string_lossy().ends_with(&ours));
            if let Some(p) = written {
                let ev: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).expect("the hook writes JSON");
                std::fs::remove_file(&p).unwrap();
                break Some(ev);
            }
            if ended {
                break None;
            }
            assert!(Instant::now() < stuck, "the hook for {event} neither wrote nor ended in 2 minutes");
            std::thread::sleep(Duration::from_millis(20));
        };
        let _ = c.kill();
        let _ = c.wait();
        found
    }

    /// #1713, the hook itself run under sh: the very session Cue named leaves at once; another id goes to Cue with
    /// who Cue named and the processes above it (from `ps`); a guard goes either way, with them when the id differs.
    /// Its id is the top-level one: a "session_id" in its tool's input doesn't fool it.
    #[test]
    fn the_machines_hook_sends_the_named_session_and_its_processes() {
        let (home, bin) = machine_home("run");
        let stop = |sid: &str| json!({ "session_id": sid, "cwd": "", "last_assistant_message": "done" });
        assert_eq!(run_hook(&home, &bin, "stop", "th-1", &stop("th-1")), None, "the session Cue named: nothing sent");
        let ev = run_hook(&home, &bin, "stop", "th-1", &stop("inner-2")).expect("another id: sent to Cue");
        assert_eq!(ev["hosted"], "1");
        assert_eq!(ev["hosted_session"], "th-1");
        assert_eq!(ev["chain"], "/bin/sh /home/me/.cue/cue-hook.sh stop codex|codex app-server|/home/me/.cue/bin/cue-host serve|");
        assert_eq!(crate::hook::chain_started_by_cue(ev["chain"].as_str().unwrap(), "codex"), Some(true));
        // A session_id inside its tool's input, before and after the top-level one.
        let tricky = json!({ "tool_input": { "command": "echo", "session_id": "th-1" }, "session_id": "inner-2", "cwd": "", "tool_name": "Bash", "x": [{ "session_id": "th-1" }] });
        let guard = run_hook(&home, &bin, "guard", "th-1", &tricky).expect("a guard always goes");
        assert_eq!(guard["hosted_session"], "th-1");
        assert!(!guard["chain"].as_str().unwrap_or_default().is_empty(), "its id isn't the one Cue named (the tool's input doesn't count): sent with its processes");
        let own = json!({ "session_id": "th-1", "cwd": "", "tool_name": "Bash", "tool_input": { "command": "echo", "session_id": "other" } });
        let guard = run_hook(&home, &bin, "guard", "th-1", &own).expect("a guard always goes");
        assert_eq!(guard["chain"], "", "the session Cue named: no processes needed");
        let _ = std::fs::remove_dir_all(&home);
    }
}
