//! The Desk lead's high-risk calls in your Inbox (#1610, desk/hub/lead/risk_inbox.rs): its DECIDED line about a push,
//! a release or deleted data files one Inbox message linked to the call (Medium and Low ones don't); your reply in its
//! chat, the call's Undo, your answer on the Decisions list and your Keep each mark it read. Your reply in its chat
//! also answers the lead's Inbox message that asked you something.

use super::desk::{desk, ends, holder, new_lead};
use super::desk_unstick::you_write;
use crate::db::InboxMsg;
use crate::testing::World;

/// The Inbox's messages ("msg"), the newest first.
fn msgs(w: &World) -> Vec<InboxMsg> {
    w.hub().inbox_list().into_iter().filter(|m| m.kind == "msg").collect()
}

/// A Desk, its lead, and the lead's turn that made three calls, one of them high risk: (project, lead, its id).
fn high_call(w: &World) -> (String, String, String) {
    let (_, project) = holder(w);
    let l = new_lead(w, &project);
    w.advance(1000);
    let calls = "DECIDED: Push the header fix to main tonight — it's ready and tested\nDECIDED: Use a softer grey for the badge — it reads calmer\nDECIDED: Give the header to a new session — the others are busy";
    ends(w, &l, calls);
    w.settle();
    // The same turn read again files nothing more.
    ends(w, &l, calls);
    w.settle();
    let id = desk(w, &project)["decisions"].as_array().unwrap().iter().find(|c| c["text"] == "Push the header fix to main tonight").unwrap()["id"].as_str().unwrap().to_string();
    (project, l, id)
}

#[test]
fn a_high_risk_call_of_the_leads_files_one_inbox_message_linked_to_it() {
    let w = World::new();
    let (project, l, id) = high_call(&w);
    let got = msgs(&w);
    assert_eq!(got.len(), 1, "only the high-risk one: {got:?}");
    let m = &got[0];
    assert_eq!(m.id, format!("desk:{project}:decision:{id}"));
    assert_eq!((m.title.as_str(), m.session_id.as_str()), ("High risk: Push the header fix to main tonight", l.as_str()));
    assert!(m.body.starts_with("Why: it's ready and tested") && m.read_ms.is_none() && m.done_ms.is_none(), "{m:?}");
}

#[test]
fn your_reply_in_the_leads_chat_marks_it_read_and_answers_its_question() {
    let w = World::new();
    let (project, l, _) = high_call(&w);
    w.advance(1000);
    ends(&w, &l, "INBOX: Ship tonight? | Say yes and it goes out.\nINBOX: Badge is grey now | Nothing to do.");
    w.settle();
    assert!(msgs(&w).iter().all(|m| m.read_ms.is_none()), "{:?}", msgs(&w));
    w.advance(1000);
    you_write(&w, &project, &l, "Wait on the push until the morning");
    let got = msgs(&w);
    let of = |t: &str| got.iter().find(|m| m.title.starts_with(t)).unwrap();
    assert!(of("High risk:").read_ms.is_some() && of("High risk:").done_ms.is_none(), "read, kept in New: {got:?}");
    assert!(of("Ship tonight?").read_ms.is_some() && of("Ship tonight?").done_ms.is_some(), "its question answered: {got:?}");
    assert!(of("Badge is grey now").read_ms.is_none(), "a message that asked nothing stays new: {got:?}");
}

#[test]
fn undo_an_answer_or_keep_on_the_decisions_list_marks_it_read() {
    for how in ["undo", "answer", "keep"] {
        let w = World::new();
        let (_, _, id) = high_call(&w);
        match how {
            "undo" => drop(w.hub().desk_undo(&id).unwrap()),
            "answer" => drop(w.hub().desk_undo_with(&id, "Push it in the morning instead").unwrap()),
            _ => w.hub().desk_calls_keep(std::slice::from_ref(&id)).unwrap(),
        }
        w.settle();
        let got = msgs(&w);
        assert!(got.len() == 1 && got[0].read_ms.is_some(), "{how}: {got:?}");
    }
}

#[test]
fn a_call_that_only_holds_work_until_you_answer_files_nothing() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    w.advance(1000);
    ends(&w, &l, "DECIDED: Leave #12 until you're back — pushing its branch needs your yes");
    w.settle();
    assert!(desk(&w, &project)["decisions"].as_array().unwrap().iter().any(|c| c["text"] == "Leave #12 until you're back"), "still on the Decisions list");
    assert!(msgs(&w).is_empty(), "{:?}", msgs(&w));
}

#[test]
fn a_second_high_risk_call_folds_the_first_into_one_message() {
    let w = World::new();
    let (project, l, _) = high_call(&w);
    w.advance(60_000);
    ends(&w, &l, "DECIDED: Release 0.2 tonight — every test passed");
    w.settle();
    let got = msgs(&w);
    assert_eq!(got.len(), 1, "one message: {got:?}");
    assert_eq!(got[0].title, "High risk: Release 0.2 tonight");
    assert_eq!(got[0].earlier.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(), ["High risk: Push the header fix to main tonight"]);
    assert!(got[0].id.starts_with(&format!("desk:{project}:decision:")) && got[0].read_ms.is_none());
}
