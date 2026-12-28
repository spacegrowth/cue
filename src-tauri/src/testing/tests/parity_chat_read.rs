//! The agent parity table's chat rows that read what a hosted session wrote (#1714, tests/parity/chat.mjs): its
//! turn's INBOX:/ATTACH: lines from any message of it, its PREVIEW: line, a notification when it needs you, its
//! activity line, its earlier conversation and the pictures you sent in it, and nothing in its launch that keeps it from
//! its project's CLAUDE.md and skills. Each agent's file is written as that agent writes it: Claude Code's transcript,
//! Pi's log, Codex's rollout.

use super::hosted_agents::started_as;
use crate::hosted::{AskKind, HostedEvent};
use crate::testing::transcript::Transcript;
use crate::testing::World;
use serde_json::{json, Value};

/// Where session `sid`'s agent writes its conversation.
fn log_of(w: &World, sid: &str) -> String {
    let p = w.hub().session_origin(sid).unwrap().transcript_path;
    assert!(!p.is_empty(), "{sid}: no conversation file");
    p
}

/// The first line of `agent`'s file: Pi's and Codex's name the session and its folder; Claude Code's has none.
fn header(agent: &str, sid: &str, dir: &std::path::Path) -> Option<Value> {
    match agent {
        "pi" => Some(json!({ "type": "session", "version": 3, "id": sid, "cwd": dir })),
        "codex" => Some(json!({ "type": "session_meta", "payload": { "id": sid, "session_id": sid, "cwd": dir } })),
        _ => None,
    }
}

/// A message of yours as `agent` logs it, with a picture's bytes after the words when `picture` (Pi and Codex are
/// handed it; Claude Code opens it by the path in the words).
fn yours(agent: &str, text: &str, picture: bool) -> Value {
    let png = "iVBORw0KGgo=";
    match agent {
        "claude" => json!({ "type": "user", "message": { "role": "user", "content": text } }),
        "pi" => {
            let mut c = vec![json!({ "type": "text", "text": text })];
            if picture {
                c.push(json!({ "type": "image", "data": png, "mimeType": "image/png" }));
            }
            json!({ "type": "message", "message": { "role": "user", "content": c } })
        }
        _ => {
            let mut c = vec![json!({ "type": "text", "text": text, "text_elements": [] })];
            if picture {
                c.push(json!({ "type": "image", "url": format!("data:image/png;base64,{png}") }));
            }
            json!({ "type": "event_msg", "payload": { "type": "item_completed", "item": { "type": "UserMessage", "content": c } } })
        }
    }
}

/// Its `n`th message of a turn, saying `text`: a command run after it, or, `last`, the turn's end.
fn said(agent: &str, n: usize, text: &str, last: bool) -> Vec<Value> {
    let id = format!("c{n}");
    match agent {
        "claude" => {
            let mut content = vec![json!({ "type": "text", "text": text })];
            if !last {
                content.push(json!({ "type": "tool_use", "id": id, "name": "Bash", "input": { "command": "ls" } }));
            }
            let mut v = vec![json!({ "type": "assistant", "message": { "id": format!("m{n}"), "role": "assistant", "content": content, "stop_reason": if last { "end_turn" } else { "tool_use" } } })];
            if !last {
                v.push(json!({ "type": "user", "message": { "role": "user", "content": [{ "type": "tool_result", "tool_use_id": id, "content": "ok" }] } }));
            }
            v
        }
        "pi" => {
            let mut content = vec![json!({ "type": "text", "text": text })];
            if !last {
                content.push(json!({ "type": "toolCall", "id": id, "name": "bash", "arguments": { "command": "ls" } }));
            }
            let mut v = vec![json!({ "type": "message", "message": { "role": "assistant", "content": content, "stopReason": if last { "stop" } else { "toolUse" } } })];
            if !last {
                v.push(json!({ "type": "message", "message": { "role": "toolResult", "toolCallId": id, "toolName": "bash", "content": [{ "type": "text", "text": "ok" }], "isError": false } }));
            }
            v
        }
        _ => {
            let mut v = vec![json!({ "type": "response_item", "payload": { "type": "message", "role": "assistant", "content": [{ "type": "output_text", "text": text }] } })];
            if !last {
                v.push(json!({ "type": "response_item", "payload": { "type": "function_call", "name": "exec_command", "arguments": json!({ "cmd": "ls" }).to_string(), "call_id": id } }));
                v.push(json!({ "type": "response_item", "payload": { "type": "function_call_output", "call_id": id, "output": "ok" } }));
            }
            v
        }
    }
}

/// `agent`'s session `sid` wrote a turn to its file: your `prompt` (as Cue handed it), then each of `messages`, a
/// command run between them. Its file's path.
fn wrote_turn(w: &World, agent: &str, sid: &str, prompt: &str, picture: bool, messages: &[&str]) -> String {
    let path = log_of(w, sid);
    let log = Transcript::at(&path);
    if !std::path::Path::new(&path).exists() {
        if let Some(h) = header(agent, sid, w.home()) {
            log.entry(h);
        }
    }
    log.entry(yours(agent, prompt, picture));
    for (n, m) in messages.iter().enumerate() {
        for e in said(agent, n, m, n + 1 == messages.len()) {
            log.entry(e);
        }
    }
    path
}

fn ends(w: &World, sid: &str, text: &str) {
    w.hosted_says(sid, HostedEvent::TurnEnded { text: text.into(), failed: false, cost_usd: 0.0, unprompted: false });
    w.settle();
}

/// An INBOX: line in the first message of a turn, its ATTACH: line under it, and two messages after: it reaches the
/// Inbox with its file (its turn's every message read, not only its last).
fn inbox_line_from_any_message(agent: &str) {
    let w = World::new();
    let sid = started_as(&w, agent);
    std::fs::write(w.home().join("chart.png"), [0x89, b'P', b'N', b'G']).unwrap();
    w.send_to(&sid, "sweep the pool");
    w.hosted_says(&sid, HostedEvent::Taken { text: "sweep the pool".into() });
    w.settle();
    wrote_turn(&w, agent, &sid, "sweep the pool", false, &["INBOX: Sweep found a leak | The pool never frees its buffers.\nATTACH: chart.png", "Now the rest.", "Done."]);
    ends(&w, &sid, "Done.");
    let got = w.hub().inbox_list();
    let m = got.iter().find(|m| m.kind == "msg" && m.session_id == sid).unwrap_or_else(|| panic!("{agent}: nothing in the Inbox: {got:?}"));
    assert_eq!((m.title.as_str(), m.body.as_str()), ("Sweep found a leak", "The pool never frees its buffers."), "{agent}");
    assert_eq!(m.attachments.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["chart.png"], "{agent}");
}

#[test]
fn an_inbox_line_from_any_message_reaches_the_inbox_with_its_file_on_claude() {
    inbox_line_from_any_message("claude");
}
#[test]
fn an_inbox_line_from_any_message_reaches_the_inbox_with_its_file_on_pi() {
    inbox_line_from_any_message("pi");
}
#[test]
fn an_inbox_line_from_any_message_reaches_the_inbox_with_its_file_on_codex() {
    inbox_line_from_any_message("codex");
}

/// A holder's PREVIEW: line names the port its item's app answers on (desk/preview.rs).
fn preview_line(agent: &str) {
    let w = World::new();
    let (_, project, id, h, _) = super::parity_desk::routed_to(&w, agent);
    ends(&w, &h, &format!("It runs on my copy.\nPREVIEW: #{id} 5173"));
    assert_eq!(super::desk_commit::item(&w, &project, "Header jumps")["preview"], json!([5173]), "{agent}");
    ends(&w, &h, &format!("PREVIEW: #{id} stopped"));
    assert!(super::desk_commit::item(&w, &project, "Header jumps").get("preview").is_none(), "{agent}");
}

#[test]
fn a_preview_line_is_read_on_claude() {
    preview_line("claude");
}
#[test]
fn a_preview_line_is_read_on_pi() {
    preview_line("pi");
}
#[test]
fn a_preview_line_is_read_on_codex() {
    preview_line("codex");
}

/// A turn that finished posts nothing on the Mac; a permission it waits on (Claude's prompt, Pi's gate, Codex's
/// approval) is posted once, as its card.
fn notified_when_it_needs_you(agent: &str) {
    let w = World::new();
    let sid = started_as(&w, agent);
    w.send_to(&sid, "fix it");
    w.hosted_says(&sid, HostedEvent::Taken { text: "fix it".into() });
    ends(&w, &sid, "Fixed.");
    assert!(w.notes.shown().is_empty(), "{agent}: {:?}", w.notes.shown());
    w.send_to(&sid, "clean up");
    w.hosted_says(&sid, HostedEvent::Taken { text: "clean up".into() });
    let tool = if agent == "pi" { "bash" } else { "Bash" };
    w.hosted_says(&sid, super::parity_desk::ask("r1", AskKind::Permission, tool, json!({ "command": "rm -rf build" }), ""));
    w.settle();
    let card = w.snapshot().card(&sid)["id"].as_str().unwrap_or_default().to_string();
    assert_eq!(w.notes.shown(), [card], "{agent}");
}

#[test]
fn notified_when_it_needs_you_on_pi() {
    notified_when_it_needs_you("pi");
}
#[test]
fn notified_when_it_needs_you_on_codex() {
    notified_when_it_needs_you("codex");
}

/// A working Pi's activity line and its own words, read from its log as a Claude Code transcript's are.
#[test]
fn the_activity_line_reads_a_pi_log() {
    let w = World::new();
    let sid = started_as(&w, "pi");
    let path = log_of(&w, &sid);
    let log = Transcript::at(&path);
    log.entry(header("pi", &sid, w.home()).unwrap()).entry(yours("pi", "fix it", false));
    log.entry(json!({ "type": "message", "message": { "role": "assistant", "content": [{ "type": "text", "text": "The filter drops rows. Running the tests." }, { "type": "toolCall", "id": "c1", "name": "bash", "arguments": { "command": "cargo test\n" } }], "stopReason": "toolUse" } }));
    let doing = || crate::transcript::activity_of("pi", &path).map(|a| a.0);
    assert_eq!(doing().as_deref(), Some("Running: cargo test"));
    assert_eq!(crate::transcript::gist_of("pi", &path).as_deref(), Some("Running the tests"));
    log.entry(json!({ "type": "message", "message": { "role": "toolResult", "toolCallId": "c1", "toolName": "bash", "content": [{ "type": "text", "text": "ok" }], "isError": false } }));
    assert_eq!(doing().as_deref(), Some("Thinking…"), "a step finished");
    log.entry(yours("pi", "next task", false));
    assert_eq!(doing().as_deref(), Some(""), "nothing from the last turn");
}

/// "Load earlier" reads the session's file: your messages and each turn's last reply.
fn earlier_conversation(agent: &str) {
    let w = World::new();
    let sid = started_as(&w, agent);
    wrote_turn(&w, agent, &sid, "fix the bar", false, &["Looking.", "Fixed: the bar fills."]);
    let path = wrote_turn(&w, agent, &sid, "now commit", false, &["Committed."]);
    let chat: Vec<String> = crate::transcript::conversation_before(&path, u64::MAX, 10).iter().map(|e| format!("{}: {}", e["role"].as_str().unwrap(), e["text"].as_str().unwrap())).collect();
    assert_eq!(chat, ["you: fix the bar", "agent: Fixed: the bar fills.", "you: now commit", "agent: Committed."], "{agent}");
}

#[test]
fn earlier_conversation_is_read_on_pi() {
    earlier_conversation("pi");
}

/// A picture you sent, rebuilt from the session's file: your words, the picture apart from them (as Cue's own log
/// keeps it), its path with a space in it read whole.
fn pictures_shown_when_rebuilt(agent: &str) {
    let w = World::new();
    let sid = started_as(&w, agent);
    // Saved where Cue saves what you attach (uploads::save), a space in its name.
    let dir = crate::server::cue_dir().join("uploads");
    std::fs::create_dir_all(&dir).unwrap();
    let png = dir.join("my shot.png").to_string_lossy().into_owned();
    std::fs::write(&png, [0x89, b'P', b'N', b'G']).unwrap();
    let saved = vec![crate::uploads::Saved { path: png.clone(), mime: "image/png".into() }];
    w.hub().send_saved(&sid, "what's wrong here?", saved, false, crate::sessions::Said::You).unwrap();
    w.settle();
    let (_, handed) = w.hosted.sent().last().cloned().unwrap();
    let path = wrote_turn(&w, agent, &sid, &handed, true, &["The bar overlaps the footer."]);
    let chat = crate::transcript::conversation_before(&path, u64::MAX, 10);
    assert_eq!((chat[0]["role"].as_str(), chat[0]["text"].as_str()), (Some("you"), Some("what's wrong here?")), "{agent}: {chat:?}");
    assert_eq!(chat[0]["images"], json!([png]), "{agent}");
    assert_eq!(chat[1]["text"], "The bar overlaps the footer.", "{agent}");
}

#[test]
fn pictures_shown_when_rebuilt_on_claude() {
    pictures_shown_when_rebuilt("claude");
}
#[test]
fn pictures_shown_when_rebuilt_on_pi() {
    pictures_shown_when_rebuilt("pi");
}
#[test]
fn pictures_shown_when_rebuilt_on_codex() {
    pictures_shown_when_rebuilt("codex");
}

/// The whole command a new hosted `agent` session runs (as cue-host is handed it): its words and environment.
fn launch_of(w: &World, agent: &str) -> (Vec<String>, Vec<(String, String)>) {
    started_as(w, agent);
    let l = w.hosted.launched().into_iter().last().unwrap();
    let spec = crate::hosted::Spec { agent: l.agent, cwd: l.cwd.into(), start: l.start, permissions: l.permissions, model: l.model, args: l.args, program: crate::hosted::Program::Agent, machine: l.machine };
    let c = crate::hosted::for_host(&spec).unwrap();
    (c.argv, c.env)
}

/// Claude Code and Pi read the project's CLAUDE.md (Pi: its context files, AGENTS.md or CLAUDE.md) and its skills
/// themselves, from the folder they start in. What Cue can stop is that: so the check is that a hosted one starts in
/// the project's folder, and its launch has none of the switches that turn those off (`off` its words, `off_env` its
/// variables: Claude Code's --bare and CLAUDE_CODE_SIMPLE skip CLAUDE.md and skills, --disable-slash-commands skills;
/// Pi's --no-context-files and --no-skills). Their words, for what Cue adds on its own.
fn launched_with_its_project_on(agent: &str, off: &[&str], off_env: &[&str]) -> Vec<String> {
    let w = World::new();
    let (argv, env) = launch_of(&w, agent);
    let var = |k: &str| env.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
    assert_eq!(var("CUE_CWD").as_deref(), Some(&*w.home().to_string_lossy()), "{agent}: started in its project's folder");
    assert!(argv.iter().any(|a| a.contains("cd -- \"$CUE_CWD\" && ")), "{agent}: {argv:?}");
    for f in off {
        assert!(!argv.iter().any(|a| a == f || a.starts_with(&format!("{f}="))), "{agent}: {f} in {argv:?}");
    }
    for k in off_env {
        assert_eq!(var(k), None, "{agent}: {k}");
    }
    argv
}

/// Claude Code finds CLAUDE.md and .claude/skills itself, from the folder it starts in (the project's, checked above):
/// Cue passes nothing for them (no --add-dir, no setting sources), so starting there with none of the switches that
/// turn them off is all of Cue's part.
#[test]
fn a_hosted_claude_starts_in_its_project_with_claude_md_and_skills_on() {
    launched_with_its_project_on("claude", &["--bare", "--disable-slash-commands", "--setting-sources"], &["CLAUDE_CODE_SIMPLE", "CLAUDE_CODE_DISABLE_CLAUDE_MDS"]);
}
/// Pi reads its context files (CLAUDE.md among them) itself; the project's skills Cue names: `--skill .claude/skills`
/// on every Pi it starts (hub/team/out.rs `with_skill`), Pi reading only its own skill folders otherwise.
#[test]
fn a_hosted_pi_starts_in_its_project_with_its_context_files_and_skills_on() {
    let argv = launched_with_its_project_on("pi", &["--no-context-files", "-nc", "--no-skills", "-ns"], &[]);
    assert!(argv.windows(2).any(|p| p == ["--skill", ".claude/skills"]), "{argv:?}");
}
