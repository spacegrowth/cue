//! Pi's gate and asks are always there (#1679). A Pi holder was never stopped from leaving its copy or running tests
//! its Desk rules out: the checks matched Claude's tool names ("Bash", "Edit") and Pi's are "bash", "edit" and "write";
//! a hosted Pi skipped both checks; and Pi's edits never reached Cue at all (pi/cue.ts now sends them, with only
//! where they write).

use super::desk_commit::{item, routed_with};
use crate::desk::lands::{save, Place};
use crate::hosted::{Answer, Ask, AskKind, HostedEvent};
use crate::testing::{until, World};
use serde_json::{json, Value};

/// What a stopped call was told at once: its "deny" and why.
fn denied(ask: Option<crate::testing::Ask>) -> String {
    let told: Value = ask.expect("stopped").told().expect("answered at once");
    assert_eq!(told["behavior"], "deny", "{told}");
    told["message"].as_str().unwrap().to_string()
}

#[test]
fn a_pi_holder_stays_in_its_copy_and_tests_as_its_desk_says() {
    let w = World::new();
    let (dir, project, id, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let copy = item(&w, &project, "Header jumps")["tree"]["path"].as_str().expect("given a copy").to_string();
    let s = w.session(&h).pi().in_folder(&dir);
    // Pi's edit and write tools, as its extension sends them (pi/cue.ts: the whole path, nothing else).
    let why = denied(s.guard_tool("edit", json!({ "path": dir.join("a.txt") })));
    assert!(why.contains("a.txt is outside it") && why.contains(&copy) && why.contains(&format!("#{id}")), "{why}");
    denied(s.guard_tool("write", json!({ "path": dir.join("src/new.rs") })));
    assert!(s.guard_tool("edit", json!({ "path": format!("{copy}/a.txt") })).is_none(), "in its copy");
    // Its bash: git outside its copy, or a worktree of its own.
    denied(s.guard_tool("bash", json!({ "command": "git commit -am 'The fix'" })));
    assert!(denied(s.guard_tool("bash", json!({ "command": "git worktree add ../mine" }))).contains("a worktree of your own"));
    assert!(s.guard_tool("bash", json!({ "command": format!("cd {copy} && git commit -am 'The fix'") })).is_none());
    // Tests its Desk rules out, pytest and go test among them.
    save(&project, Place::Repo, &json!({ "tests": "none" })).unwrap();
    for c in ["pytest", "go test ./...", "cargo test"] {
        assert!(denied(s.guard_tool("bash", json!({ "command": c }))).contains("tests are off on this Desk"), "{c}");
    }
    assert!(s.guard_tool("bash", json!({ "command": "ls" })).is_none());
}

fn pi_ask(request_id: &str, tool: &str, input: Value) -> HostedEvent {
    HostedEvent::Ask(Ask { request_id: request_id.into(), kind: AskKind::Guard, tool_name: tool.into(), input, suggestions: json!([]), agent_id: String::new(), tool_use_id: String::new(), server: String::new(), message: String::new(), form: Value::Null })
}

/// The decision a hosted session's request got, and its message.
fn answered(w: &World, request_id: &str) -> Option<(String, String)> {
    w.hosted.answers().into_iter().find(|(_, r, _)| r == request_id).map(|(_, _, a)| match a {
        Answer::Decision(d) => (d.behavior, d.message.unwrap_or_default()),
        Answer::Input { .. } => ("input".into(), String::new()),
    })
}

/// A hosted holder asked about Pi's own tool names ("edit", "write", "bash") is checked as the terminal one is. The
/// holder here is the World's stand-in; a hosted Pi through Pi's real protocol is in parity_desk.rs
/// (`a_pi_holders_delete_and_push_are_held_while_away`).
#[test]
fn a_hosted_holder_is_checked_on_pis_tool_names_the_same_way() {
    let w = World::new();
    let (dir, project, _, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let copy = item(&w, &project, "Header jumps")["tree"]["path"].as_str().expect("given a copy").to_string();
    w.hosted_says(&h, pi_ask("e1", "edit", json!({ "path": dir.join("a.txt") })));
    until("the edit answered", || answered(&w, "e1").is_some());
    let (behavior, why) = answered(&w, "e1").unwrap();
    assert_eq!(behavior, "deny");
    assert!(why.contains("a.txt is outside it") && why.contains(&copy), "{why}");
    w.hosted_says(&h, pi_ask("e2", "write", json!({ "path": format!("{copy}/a.txt") })));
    until("the edit in its copy answered", || answered(&w, "e2").is_some());
    assert_eq!(answered(&w, "e2").unwrap().0, "pass");
    save(&project, Place::Repo, &json!({ "tests": "none" })).unwrap();
    w.hosted_says(&h, pi_ask("t1", "bash", json!({ "command": "pytest" })));
    until("the test run answered", || answered(&w, "t1").is_some());
    let (behavior, why) = answered(&w, "t1").unwrap();
    assert!(behavior == "deny" && why.contains("tests are off on this Desk"), "{behavior}: {why}");
}
