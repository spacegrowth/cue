//! Claude Code's protocol (protocol.rs `Claude`) reading back what Cue wrote to it: on a machine the host logs Cue's
//! own lines and Cue reads them back (remote.rs), maybe more than once. Each counts once.

use super::protocol::{Claude, Protocol};
use super::{Answer, HostedEvent};
use crate::model::Decision;
use serde_json::json;

fn bash_ask(id: &str) -> String {
    json!({ "type": "control_request", "request_id": id, "request": { "subtype": "can_use_tool", "tool_name": "Bash", "input": { "command": "ls" }, "tool_use_id": "t1" } }).to_string()
}

fn allow() -> Answer {
    Answer::Decision(Decision { behavior: "allow".into(), message: None, answers: None, permission: None })
}

/// Claude's `wrote` keeps nothing that a second reading could count again (a request number taken as the largest
/// seen, an answered ask removed), so this passes as it stands: it guards against a change that makes reading back
/// count, as Pi's and Codex's did (pi_tests.rs, codex_cue_tests.rs).
#[test]
fn cues_own_lines_read_back_from_a_machine_count_once() {
    let mut c = Claude::default();
    let mut lines = c.opening();
    let setup: u64 = serde_json::from_str::<serde_json::Value>(&lines[0]).unwrap()["request_id"].as_str().and_then(|i| i.strip_prefix("cue-")).unwrap().parse().unwrap();
    lines.extend(c.message("go on"));
    let (es, _) = c.read(&bash_ask("r1"));
    assert!(es.iter().any(|e| matches!(e, HostedEvent::Ask(_))), "{es:?}");
    lines.extend(c.answer("r1", &allow()).unwrap());
    lines.extend(c.interrupt());
    // Read back twice, the second time after Claude asked again.
    for l in &lines {
        c.wrote(l);
    }
    c.read(&bash_ask("r2"));
    for l in &lines {
        c.wrote(l);
    }
    assert!(!c.waits_on("r1"), "answered once, still answered");
    assert!(c.waits_on("r2"), "the new ask still waits: the old answer read back isn't its answer");
    assert!(c.answer("r2", &allow()).is_ok());
    let (id, _) = c.control(json!({ "subtype": "mcp_status" })).unwrap();
    // Made since the setup's: the stop's, then this one.
    assert_eq!(id, format!("cue-{}", setup + 2), "Cue's own requests numbered on from the last it made (setup, stop), not past them again");
    assert!(!c.in_turn(), "a message read back starts no turn");
}
