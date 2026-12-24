//! A crew member its lead is done with (#1945): its review came back asking for fixes after its round of fixes, so it
//! waited on you, while its lead had already carried its work on in its own copy with a fresh teammate. Its worktree
//! stays changed (its work copied out, never committed), so nothing in git ever settles it; the lead's
//! `Done with <name>` line lets it go.

use super::team::{lead, main_repo, mate, says, writes};
use crate::hosted::HostedEvent;
use crate::testing::World;
use serde_json::json;

fn ends(w: &World, sid: &str, text: &str, unprompted: bool) {
    w.hosted_says(sid, HostedEvent::TurnEnded { text: text.into(), failed: false, cost_usd: 0.0, unprompted });
    w.settle();
}

/// Member `name`'s review goes to its free lead, and comes back as `text`.
fn reviewed(w: &World, sid: &str, name: &str, text: &str) {
    ends(w, sid, "on it", false);
    w.advance(60_000);
    w.hub().drain_reviews();
    w.settle();
    ends(w, sid, &format!("Review of {name}:\n{text}"), false);
}

#[test]
fn a_member_out_of_fix_rounds_that_its_lead_says_it_is_done_with_leaves_the_crew() {
    let w = World::new();
    let dir = main_repo(&w);
    let sid = lead(&w, "the client, in steps");
    let file = dir.join("a.txt").to_string_lossy().to_string();
    std::fs::write(&file, "its part\n").unwrap();
    says(&w, &sid, writes("toolu_A", "agentA", "client", std::slice::from_ref(&file)));
    reviewed(&w, &sid, "client", "1. a.txt:1 — should-fix — the reconnect is missing\nRecommendation: send fixes");
    w.hosted_says(&sid, HostedEvent::Task { what: "task_notification".into(), detail: json!({ "task_id": "agentA", "status": "completed", "summary": "Fixed some." }) });
    w.settle();
    reviewed(&w, &sid, "client", "1. a.txt:1 — should-fix — the reconnect still drops a message\nRecommendation: send fixes");
    assert_eq!(mate(&w, &sid, "client")["state"], "reviewed", "out of rounds: it waits on you");
    // Its lead carries the work on with a fresh teammate in its own copy; a mention of the name alone lets nothing go.
    ends(&w, &sid, "client's reconnect goes to client-2, which works in my copy.", true);
    assert_eq!(mate(&w, &sid, "client")["state"], "reviewed");
    ends(&w, &sid, "client-2 took it from here.\n\nDone with client — its work is in my copy.", true);
    let t = mate(&w, &sid, "client");
    assert_eq!((t["state"].as_str(), t["step"].as_str()), (Some("aside"), Some("Its lead took its work on")), "{t}");
    // Its file still changed in git: the crew's tidy leaves it gone, not back as waiting.
    w.hub().team_tidy();
    assert_eq!(mate(&w, &sid, "client")["state"], "aside");
}

#[test]
fn done_with_lines_name_a_member_whole_and_never_one_at_work() {
    use crate::sessions::team::read_done_with;
    assert!(read_done_with("Done with smtp-client", "smtp-client"));
    assert!(read_done_with("ok\n- **Done with `jmap`**: carried on by jmap-2", "jmap"));
    assert!(read_done_with("done with Rows.", "rows"));
    assert!(!read_done_with("Done with client-2", "client"), "another member's name that starts with it");
    assert!(!read_done_with("I'm done with client now", "client"), "only a line of its own");
    assert!(!read_done_with("Done with ", ""));
    let w = World::new();
    let dir = main_repo(&w);
    let sid = lead(&w, "two parts");
    says(&w, &sid, writes("toolu_A", "agentA", "rows", &[dir.join("a.txt").to_string_lossy().to_string()]));
    says(&w, &sid, vec![HostedEvent::ToolCall { id: "toolu_B".into(), name: "Agent".into(), input: json!({ "name": "busy", "description": "busy", "prompt": "go" }), agent: None }]);
    ends(&w, &sid, "Done with busy", true);
    assert_eq!(mate(&w, &sid, "busy")["state"], "working", "one still at work stays");
}
