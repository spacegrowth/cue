//! A Codex session's permissions and checks work as Claude's and Pi's do (#1713): the mode picked at + New lasts past a
//! wake and a restart of Cue; its file edits (a patch, `apply_patch`) are held to its item's copy; a command your
//! allowed commands name runs without a card.

use super::desk_commit::{item, routed_with};
use crate::hosted::{Answer, Ask, AskKind, HostedEvent};
use crate::ipc::{start_session_with, StartOpts};
use crate::testing::{until, World};
use serde_json::{json, Value};

/// A marker last written an hour ago: left by an earlier Cue, whatever the clock of this test.
fn written_long_ago(path: &std::path::Path) {
    let hour_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    std::fs::File::options().write(true).open(path).unwrap().set_modified(hour_ago).unwrap();
}

#[test]
fn the_mode_picked_for_a_hosted_codex_lasts_when_it_wakes_and_when_cue_restarts() {
    let mut w = World::new();
    let opts = StartOpts { hosted: true, perm: "edits".into(), ..Default::default() };
    let r = start_session_with(w.hub(), "codex", &w.home().to_string_lossy(), "", "trial", &opts).unwrap();
    let sid = r["session_id"].as_str().unwrap().to_string();
    let picked = w.hosted.launched()[0].start.session_id().to_string();
    w.hosted.exits(&sid);
    w.send_to(&sid, "carry on");
    let launched = w.hosted.launched();
    assert_eq!(launched.len(), 2, "woken for the message");
    assert_eq!(launched[1].permissions, "edits", "resumed as it was started: Codex's thread/resume gets the same policy");
    // It runs under cue-host, so it goes on while Cue restarts; its marker is from before the restart.
    w.hosted.under_host(&sid);
    written_long_ago(&crate::hosted::codex_new_marker(&picked));
    w.relaunch();
    let picked_up = w.hosted.reattached_with();
    let ours: Vec<&String> = picked_up.iter().filter(|(s, _)| *s == sid).map(|(_, p)| p).collect();
    assert!(!ours.is_empty(), "picked up when Cue restarts: {picked_up:?}");
    assert!(ours.iter().all(|p| *p == "edits"), "picked up with its mode too: {picked_up:?}");
    assert!(crate::hosted::codex_new_marker(&picked).exists(), "still running under cue-host: its hook still reads its marker");
}

/// The sweep at Cue's start (`reattach_hosted`, on its own thread) takes only what an earlier Cue left: a Codex
/// still running under cue-host keeps its marker, and one started since this Cue started is never touched.
#[test]
fn markers_left_by_an_earlier_cue_are_cleared_when_cue_starts() {
    let mut w = World::new();
    let opts = StartOpts { hosted: true, ..Default::default() };
    let start = |w: &World| {
        let r = start_session_with(w.hub(), "codex", &w.home().to_string_lossy(), "", "trial", &opts).unwrap();
        (r["session_id"].as_str().unwrap().to_string(), w.hosted.launched().last().unwrap().start.session_id().to_string())
    };
    let (kept_sid, kept) = start(&w);
    w.hosted.under_host(&kept_sid);
    let (_, gone) = start(&w);
    crate::hosted::mark_codex_new("never-told", "");
    for picked in [&kept, &gone, &"never-told".to_string()] {
        written_long_ago(&crate::hosted::codex_new_marker(picked));
    }
    w.relaunch();
    // A Codex started by this Cue, its marker written after this Cue started: the sweep may run after it.
    crate::hosted::mark_codex_new("started-since", "");
    w.hub().reattach_hosted();
    assert!(crate::hosted::codex_new_marker(&kept).exists(), "its Codex still running under cue-host: its hook reads it");
    assert!(!crate::hosted::codex_new_marker(&gone).exists(), "its Codex ended with the Cue before");
    assert!(!crate::hosted::codex_new_marker("never-told").exists(), "never told its id: its start never finished");
    assert!(crate::hosted::codex_new_marker("started-since").exists(), "written since this Cue started: never swept");
    // Each written whole and renamed into place: nothing half-written left beside them.
    let names: Vec<String> = std::fs::read_dir(crate::server::cue_dir().join("hosted")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    assert!(!names.iter().any(|n| n.starts_with(".codex-new-")), "{names:?}");
}

#[test]
fn a_brand_new_hosted_codex_is_known_by_the_id_codex_picked_not_cues() {
    let w = World::new();
    let opts = StartOpts { hosted: true, perm: "edits".into(), ..Default::default() };
    let r = start_session_with(w.hub(), "codex", &w.home().to_string_lossy(), "", "trial", &opts).unwrap();
    let sid = r["session_id"].as_str().unwrap().to_string();
    let launched = w.hosted.launched();
    let picked = launched[0].start.session_id().to_string();
    // The stand-in Codex answers thread/start with an id of its own (testing/hosted.rs: codex-<n>).
    assert_ne!(picked, sid, "Codex picked its own id");
    let marker = std::fs::read_to_string(crate::hosted::codex_new_marker(&picked)).expect("its marker written");
    assert_eq!(marker, sid, "its id, once known: its hook takes it as hosted, not a terminal session");
    let named = crate::hosted::named_session(Some(format!("{}{picked}", crate::hosted::CODEX_NEW)), |p| std::fs::read_to_string(crate::hosted::codex_new_marker(p)).ok());
    assert_eq!(named, crate::hosted::Named::Id(sid.clone()));
    assert_eq!(crate::config::load()["codex_permissions"][&sid], "edits", "its mode kept under Codex's id, for its wakes");
    // Woken under Codex's id, with its mode.
    w.hosted.exits(&sid);
    w.send_to(&sid, "carry on");
    let woke = w.hosted.launched();
    assert_eq!(woke.last().map(|l| (l.start.clone(), l.permissions.clone())), Some((crate::hosted::Start::Resume(sid.clone()), "edits".into())));
}

#[test]
fn a_codex_that_fails_to_start_leaves_no_marker() {
    let w = World::new();
    w.hosted.refuse_once("codex isn't there");
    let opts = StartOpts { hosted: true, perm: "edits".into(), ..Default::default() };
    // However + New reports it, the start failed and its marker went with it.
    let _ = start_session_with(w.hub(), "codex", &w.home().to_string_lossy(), "", "trial", &opts);
    let tried = w.hosted.codex_markers_at_start();
    assert_eq!(tried.len(), 1, "one start tried: {tried:?}");
    assert!(tried[0].1, "its marker was there as it started");
    assert!(!crate::hosted::codex_new_marker(&tried[0].0).exists(), "and gone once it failed");
    let markers = || -> Vec<String> {
        let dir = crate::server::cue_dir().join("hosted");
        std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.starts_with("codex-new-")).collect()
    };
    assert!(markers().is_empty(), "{:?}", markers());
    // The next start goes through: its marker alone is there, and it goes when the session is closed. Its kept mode
    // stays while it's closed (it can be reopened) and goes when it's deleted.
    let r = start_session_with(w.hub(), "codex", &w.home().to_string_lossy(), "", "trial", &opts).unwrap();
    let sid = r["session_id"].as_str().unwrap().to_string();
    assert_eq!(markers().len(), 1, "{:?}", markers());
    assert_eq!(crate::config::load()["codex_permissions"][&sid], "edits");
    crate::ipc::end_session(w.hub(), &sid).unwrap();
    assert!(markers().is_empty(), "gone with its session: {:?}", markers());
    assert_eq!(crate::config::load()["codex_permissions"][&sid], "edits", "closed, it can be reopened: its mode kept");
    w.hub().purge(&sid);
    assert!(crate::config::load()["codex_permissions"][&sid].is_null(), "deleted: its kept mode gone with it");
}

/// What a stopped call was told at once: its "deny" and why.
fn denied(ask: Option<crate::testing::Ask>) -> String {
    let told: Value = ask.expect("stopped").told().expect("answered at once");
    assert_eq!(told["behavior"], "deny", "{told}");
    told["message"].as_str().unwrap().to_string()
}

/// A patch as Codex's PreToolUse hook sends it (its header lines `heads`, each with text under it), cut to its file
/// lines by Cue's own hook (hook/patch.rs `file_lines`), as the guard gets it.
fn patch(heads: &[&str]) -> Value {
    let whole = format!("*** Begin Patch\n{}\n*** End Patch\n", heads.iter().map(|h| format!("{h}\n@@\n-old\n+new")).collect::<Vec<_>>().join("\n"));
    json!({ "command": crate::hook::patch::file_lines(&whole) })
}

#[test]
fn a_codex_holders_patch_stays_in_its_copy() {
    let w = World::new();
    let (dir, project, id, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let copy = item(&w, &project, "Header jumps")["tree"]["path"].as_str().expect("given a copy").to_string();
    let s = w.session(&h).codex().in_folder(&dir);
    // Written relative to its folder (the project's, not its copy), as Codex's model often does.
    let why = denied(s.guard_tool("apply_patch", patch(&["*** Add File: a.txt"])));
    assert!(why.contains("a.txt is outside it") && why.contains(&copy) && why.contains(&format!("#{id}")), "{why}");
    // A move writes both its paths: out of its copy, or into it from outside, is stopped; within it, not.
    denied(s.guard_tool("apply_patch", patch(&[&format!("*** Update File: {copy}/a.txt"), &format!("*** Move to: {}", dir.join("b.txt").display())])));
    denied(s.guard_tool("apply_patch", patch(&[&format!("*** Update File: {}", dir.join("b.txt").display()), &format!("*** Move to: {copy}/b.txt")])));
    assert!(s.guard_tool("apply_patch", patch(&[&format!("*** Update File: {copy}/a.txt"), &format!("*** Move to: {copy}/src/a.txt")])).is_none(), "moved within its copy");
    assert!(s.guard_tool("apply_patch", patch(&[&format!("*** Update File: {copy}/a.txt"), &format!("*** Add File: {copy}/src/new.rs")])).is_none(), "all in its copy");
    // Climbing out of its copy with `..` is out of it: up to the root (more `..` stay there), then to the project's own folder.
    let up = "../".repeat(copy.matches('/').count() + 2);
    let why = denied(s.guard_tool("apply_patch", patch(&[&format!("*** Add File: {copy}/{up}{}/f.txt", dir.display().to_string().trim_start_matches('/'))])));
    assert!(why.contains("outside it"), "{why}");
    assert!(s.guard_tool("apply_patch", patch(&[&format!("*** Add File: {copy}/src/../b.txt")])).is_none(), "`..` that stays in its copy");
}

#[test]
fn a_codex_edit_naming_its_files_outright_stays_in_its_copy_too() {
    let w = World::new();
    let (dir, project, _, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let copy = item(&w, &project, "Header jumps")["tree"]["path"].as_str().expect("given a copy").to_string();
    let s = w.session(&h).codex().in_folder(&dir);
    let out = dir.join("b.txt").to_string_lossy().to_string();
    denied(s.guard_tool("apply_patch", json!({ "file_path": out })));
    denied(s.guard_tool("apply_patch", json!({ "files": [format!("{copy}/a.txt"), out] })));
    denied(s.guard_tool("apply_patch", json!({ "files": [{ "path": out }] })));
    assert!(s.guard_tool("apply_patch", json!({ "file_path": format!("{copy}/a.txt"), "files": [{ "path": format!("{copy}/c.txt") }] })).is_none(), "all in its copy");
}

/// A hosted Codex's command request, as hosted/codex.rs makes it a card: Bash, its bare command.
fn command_ask(request_id: &str, command: &str) -> HostedEvent {
    HostedEvent::Ask(Ask { request_id: request_id.into(), kind: AskKind::Permission, tool_name: "Bash".into(), input: json!({ "command": command }), suggestions: json!([]), agent_id: String::new(), tool_use_id: String::new(), server: String::new(), message: String::new(), form: Value::Null })
}

/// The same, with the reason Codex gave (it asks for network access, say), where hosted/codex.rs puts it: the input's
/// `description`.
fn command_ask_why(request_id: &str, command: &str, reason: &str) -> HostedEvent {
    let mut a = match command_ask(request_id, command) { HostedEvent::Ask(a) => a, _ => unreachable!() };
    a.input["description"] = json!(reason);
    HostedEvent::Ask(a)
}

#[test]
fn a_hosted_codexs_command_your_allowed_commands_name_runs_without_a_card() {
    let w = World::new();
    let (_, project) = super::desk::holder(&w);
    let here = w.hub().desk_folder(&project).expect("the Desk's folder here");
    std::fs::create_dir_all(std::path::Path::new(&here).join(".claude")).unwrap();
    std::fs::write(std::path::Path::new(&here).join(".claude/settings.local.json"), json!({ "permissions": { "allow": ["Bash(make check)"] } }).to_string()).unwrap();
    let opts = StartOpts { hosted: true, ..Default::default() };
    let r = start_session_with(w.hub(), "codex", &here, "", "fixer", &opts).unwrap();
    let sid = r["session_id"].as_str().unwrap().to_string();
    let it = w.hub().desk_add(&project, "bug", "Header", "", None).unwrap();
    w.hub().write(|st| st.desk.item_mut(&it.id).unwrap().holder = Some(crate::desk::Holder { kind: "session".into(), sid: sid.clone(), name: "fixer".into(), ..Default::default() }));
    w.hosted_says(&sid, command_ask("c1", "make check"));
    until("the allowed command answered", || w.hosted.answers().iter().any(|(_, r, _)| r == "c1"));
    let said = w.hosted.answers().into_iter().find(|(_, r, _)| r == "c1").map(|(_, _, a)| a).unwrap();
    assert!(matches!(said, Answer::Decision(ref d) if d.behavior == "allow"), "answered yes at once");
    w.hosted_says(&sid, command_ask("c2", "make deploy"));
    // One allowed command first never lets the rest through.
    w.hosted_says(&sid, command_ask("c3", "make check && rm -rf x"));
    // An allowed command Codex asks to run outside its sandbox: your rules say nothing of that.
    w.hosted_says(&sid, command_ask_why("c4", "make check", "needs network access to fetch its crates"));
    // A network ask, and input to a running terminal: neither answered from your rules either.
    let mut net = match command_ask("c5", "make check") { HostedEvent::Ask(a) => a, _ => unreachable!() };
    net.input["networkApprovalContext"] = json!({ "host": "crates.io", "protocol": "https" });
    w.hosted_says(&sid, HostedEvent::Ask(net));
    let mut stdin = match command_ask("c6", "make check") { HostedEvent::Ask(a) => a, _ => unreachable!() };
    stdin.input["kind"] = json!("writeStdin");
    w.hosted_says(&sid, HostedEvent::Ask(stdin));
    w.settle();
    assert!(!w.hosted.answers().iter().any(|(_, r, _)| r == "c2"), "one they don't name waits on you");
    assert!(!w.hosted.answers().iter().any(|(_, r, _)| r == "c3"), "a chain with a part they don't name waits on you");
    for r in ["c4", "c5", "c6"] {
        assert!(!w.hosted.answers().iter().any(|(_, id, _)| id == r), "{r}: more than its sandbox, it waits on you");
    }
    let reasons: Vec<Value> = w.hub().read(|st| st.items.iter().filter(|i| i.origin.session_id == sid).map(|i| i.tool_input["description"].clone()).collect());
    assert!(reasons.contains(&json!("needs network access to fetch its crates")), "its card says why: {reasons:?}");
}
