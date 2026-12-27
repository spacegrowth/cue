//! The Desk and the Inbox (#1523): the Desk lead's `INBOX:` line is a message from it, sent at once; its `INBOX: when
//! #<id> lands | …` waits on that item and goes once the item is done; a Desk session's permission waits in the Inbox
//! as any other does (the window lists the pending card), and answering it there answers it on the Desk.

use super::desk::{desk, ends, holder, item, new_lead, sent_to};
use super::desk_unstick::you_write;
use crate::db::InboxMsg;
use crate::hosted::HostedEvent;
use crate::testing::World;
use serde_json::json;

/// The Inbox's messages ("msg"), the newest first.
fn msgs(w: &World) -> Vec<InboxMsg> {
    w.hub().inbox_list().into_iter().filter(|m| m.kind == "msg").collect()
}

/// Lead `l` ends its turn writing `text`: what Cue told it back since.
fn says(w: &World, l: &str, text: &str) -> String {
    let before = sent_to(w, l).len();
    w.advance(1000);
    ends(w, l, text);
    w.settle();
    sent_to(w, l)[before..].join("\n---\n")
}

#[test]
fn the_desk_leads_inbox_line_is_a_message_from_it_sent_once() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    let told = says(&w, &l, "Release is built.\nINBOX: Release ready for your yes | Say yes in the Desk chat and it ships. | needs: say yes to the release");
    let got = msgs(&w);
    assert_eq!(got.len(), 1, "{got:?}");
    let m = &got[0];
    assert_eq!((m.title.as_str(), m.body.as_str(), m.session_id.as_str(), m.run_id.as_str()), ("Release ready for your yes", "Say yes in the Desk chat and it ships.\n\nNeeds you: say yes to the release", l.as_str(), ""));
    assert!(m.id.starts_with(&format!("desk:{project}:")) && m.read_ms.is_none() && m.done_ms.is_none(), "from the Desk lead, new: {m:?}");
    assert!(!told.contains("INBOX"), "nothing to answer: {told}");
}

#[test]
fn a_message_set_for_when_an_item_is_done_goes_then_and_not_before() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    ends(&w, &l, "ITEM: Header stays put\nROUTE: #new -> cue-teams | why: it knows");
    let id = item(&desk(&w, &project), "Header stays put")["id"].as_str().unwrap().to_string();
    w.advance(1000);
    w.hosted_says(&h, HostedEvent::Taken { text: format!("Desk item #{id}: Header stays put") });
    w.settle();
    you_write(&w, &project, &l, "message me when that's in");
    let told = says(&w, &l, &format!("On it.\nINBOX: when #{id} lands | Header fix is in | Scroll any chat: the header stays at the top.\nINBOX: when #{id} lands"));
    assert!(msgs(&w).is_empty(), "nothing yet: {:?}", msgs(&w));
    assert!(!told.contains("Refused"), "{told}");
    assert_eq!(item(&desk(&w, &project), "Header stays put")["inbox_when"].as_array().map(Vec::len), Some(2), "kept on the item");
    // Its holder says DONE: it's to check, and both go now, once, folded into one (#1674: both about #id).
    w.advance(1000);
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    assert_eq!(item(&desk(&w, &project), "Header stays put")["state"], "to_check");
    let got = msgs(&w);
    assert_eq!(got.iter().map(|m| (m.title.clone(), m.body.clone())).collect::<Vec<_>>(), [(format!("Task #{id} is done"), "Header stays put. It's ready for your check.".to_string())]);
    assert_eq!(got[0].earlier.iter().map(|e| (e.title.as_str(), e.body.as_str())).collect::<Vec<_>>(), [("Header fix is in", "Scroll any chat: the header stays at the top.")]);
    assert!(got.iter().all(|m| m.session_id == l && m.id.starts_with(&format!("desk:{project}:when:{id}:"))), "{got:?}");
    assert!(item(&desk(&w, &project), "Header stays put").get("inbox_when").is_none(), "taken off the item");
    w.advance(1000);
    ends(&w, &h, "Anything else?");
    assert_eq!(msgs(&w).len(), 1, "sent once");
}

#[test]
fn a_message_for_an_item_done_already_goes_at_once_and_one_for_no_item_is_refused() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    ends(&w, &l, "ITEM: Dark mode\nROUTE: #new -> cue-teams | why: it knows");
    let id = item(&desk(&w, &project), "Dark mode")["id"].as_str().unwrap().to_string();
    w.advance(1000);
    w.hosted_says(&h, HostedEvent::Taken { text: format!("Desk item #{id}: Dark mode") });
    w.settle();
    w.advance(1000);
    ends(&w, &h, &format!("Done.\nDONE: #{id}"));
    you_write(&w, &project, &l, "tell me when I can try dark mode");
    let told = says(&w, &l, &format!("INBOX: when #{id} lands | Dark mode is in\nINBOX: when #999 lands | Never"));
    let got = msgs(&w);
    assert_eq!(got.iter().map(|m| (m.title.as_str(), m.body.as_str())).collect::<Vec<_>>(), [("Dark mode is in", "Dark mode. It's ready for your check.")]);
    assert!(told.contains("Refused: INBOX: when #999") && told.contains("INBOX: <title> | <message>"), "{told}");
}

#[test]
fn a_desk_sessions_permission_waits_in_the_window_and_answering_it_answers_it_on_the_desk() {
    let w = World::new();
    let (h, project) = holder(&w);
    let _l = new_lead(&w, &project);
    w.hosted_says(&h, HostedEvent::Ask(crate::hosted::Ask {
        request_id: "p1".into(), kind: crate::hosted::AskKind::Permission, tool_name: "Bash".into(), input: json!({"command": "make build"}),
        suggestions: json!([]), agent_id: String::new(), tool_use_id: "t1".into(), server: String::new(), message: String::new(), form: serde_json::Value::Null,
    }));
    w.settle();
    // The card the window's Inbox lists: the session's own, pending, its Desk's (no ASK of the lead's).
    let snap = w.snapshot();
    let card = snap.0["items"].as_array().unwrap().iter().find(|i| i["session_id"] == h.as_str() && i["kind"] == "permission").cloned().expect("its card");
    assert_eq!((card["status"].as_str(), card.get("desk").and_then(|d| d.as_bool()).unwrap_or(false)), (Some("pending"), false), "{card}");
    // Answered with the same respond the Desk's Allow uses: gone from both, and kept in the Archive.
    w.answer(card["id"].as_str().unwrap(), json!({"behavior": "allow"}));
    let snap = w.snapshot();
    assert!(!snap.0["items"].as_array().unwrap().iter().any(|i| i["id"] == card["id"] && i["status"] == "pending"));
    let kept: Vec<(String, String)> = w.hub().inbox_list().into_iter().filter(|m| m.kind == "ask").map(|m| (m.body, m.said)).collect();
    assert_eq!(kept, [("make build".to_string(), "Allowed".to_string())]);
}
