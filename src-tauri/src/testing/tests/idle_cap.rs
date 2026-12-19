//! At most so many idle sessions on a Desk (hub/idle_cap.rs, #1715): past its limit (12 unless its Limits say), the
//! longest idle close as Close does, never one holding an item that isn't done (#1738: one waiting for your check
//! too), nor one that just answered you; a holder closed anyway (Close) comes back for a Send back, the lead's note
//! or your question, in that same conversation, and your words stay in its chat.

use super::desk_commit::{done_with, ends, item, log_edit};
use crate::desk::{DeskItem, Holder};
use crate::hosted::HostedEvent;
use crate::hub::idle_cap::CAP_GRACE_MS;
use crate::ipc::{start_session_with, StartOpts};
use crate::testing::{Transcript, World};
use serde_json::json;

/// A session Cue runs on the Desk's project, idle at the end of a turn: its id.
fn idle(w: &World) -> String {
    let opts = StartOpts { hosted: true, perm: "auto".into(), ..Default::default() };
    let r = start_session_with(w.hub(), "claude", &w.home().to_string_lossy(), "go", "extra", &opts).unwrap();
    let sid = r["session_id"].as_str().unwrap().to_string();
    w.hosted_says(&sid, HostedEvent::Taken { text: "go".into() });
    Transcript::at(&w.hub().session_origin(&sid).unwrap().transcript_path).prompt("go");
    w.hosted_says(&sid, HostedEvent::TurnEnded { text: "Done.".into(), failed: false, cost_usd: 0.1, unprompted: false });
    w.settle();
    w.advance(60_000);
    sid
}

fn open(w: &World, sid: &str) -> bool {
    w.hub().session_origin(sid).is_some()
}

fn sent_to(w: &World, sid: &str) -> Vec<String> {
    w.hosted.sent().into_iter().filter(|(s, _)| s == sid).map(|(_, t)| t).collect()
}

/// A Desk with item "Header jumps" to check, held by cue-teams, its limit `cap`, and Cue's yes to close sessions:
/// (project, item, holder).
fn desk_capped(w: &World, cap: u32) -> (String, String, String) {
    // Its holder edits a.txt itself (no crew, whose review would still be going), then says DONE.
    let (_, project, id) = done_with(w, |_, _, _| {}, |w, h, dir| {
        std::fs::write(dir.join("a.txt"), "its work\n").unwrap();
        log_edit(w, h, &dir.join("a.txt"));
    });
    let h = item(w, &project, "Header jumps")["holder"]["sid"].as_str().unwrap().to_string();
    assert_eq!(item(w, &project, "Header jumps")["state"], "to_check");
    // The messages Cue sent it, taken and answered (the fake agent never says so by itself): nothing going in it.
    let pending = |w: &World| w.hub().read(|st| st.sessions.get(&h).unwrap().thread.iter().filter(|e| e.role == "you" && e.pending).map(|e| e.text.clone()).collect::<Vec<_>>());
    let reviewing = |w: &World| w.hub().read(|st| st.sessions.get(&h).unwrap().team.iter().any(|t| matches!(t.state.as_str(), "working" | "queued" | "reviewing")));
    for _ in 0..20 {
        w.advance(1000);
        w.tick(true);
        let texts = pending(w);
        if texts.is_empty() && !reviewing(w) {
            break;
        }
        for text in texts {
            w.hosted_says(&h, HostedEvent::Taken { text });
            ends(w, &h, "Noted.");
        }
    }
    assert!(pending(w).is_empty() && !reviewing(w), "nothing going in it");
    assert_eq!(item(w, &project, "Header jumps")["state"], "to_check");
    w.hub().desk_lands_set(&project, &json!({ "idle_max": cap })).unwrap();
    crate::config::set("hosted.close_cold", json!(true)).unwrap();
    w.advance(60_000);
    (project, id, h)
}

#[test]
fn past_its_limit_the_longest_idle_close_and_never_one_with_an_item_at_work() {
    let w = World::new();
    let (project, _, h) = desk_capped(&w, 5);
    let busy: Vec<String> = (0..3).map(|_| idle(&w)).collect();
    let rest: Vec<String> = (0..4).map(|_| idle(&w)).collect();
    let held = |n: &str, sid: &str, state: &str| DeskItem { id: format!("90{n}"), project: project.clone(), kind: "task".into(), title: format!("busy {n}"), state: state.into(), holder: Some(Holder { kind: "session".into(), sid: sid.into(), name: format!("busy-{n}"), ..Default::default() }), ..Default::default() };
    w.hub().write(|st| {
        for (n, (sid, state)) in busy.iter().zip(["working", "paused", "needs_you"]).enumerate() {
            st.desk.items.push(held(&n.to_string(), sid, state));
        }
    });
    // Idle on the Desk: the holder of the item to check, the 3 busy and 4 more; over its limit of 5 by 3.
    w.tick(true);
    assert!(rest.iter().all(|s| open(&w, s)), "each answered within the last few minutes: none closes yet");
    w.advance(CAP_GRACE_MS);
    w.tick(true);
    for (sid, why) in busy.iter().map(|s| (s, "it holds an item at work, paused or asking")) {
        assert!(open(&w, sid), "{why}: stays open");
    }
    assert!(open(&w, &h), "its item waits for your check: it stays open, the longest idle though it is (#1738)");
    assert!(!open(&w, &rest[0]) && !open(&w, &rest[1]) && !open(&w, &rest[2]), "the longest idle of the others close");
    assert!(open(&w, &rest[3]), "the newest stays: the Desk is back at its limit");
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["holder"]["name"].as_str()), (Some("to_check"), Some("cue-teams")), "the item keeps its place and its holder: {it}");
    w.tick(true);
    assert!(open(&w, &h) && open(&w, &rest[3]), "nothing more closes at the limit");
}

/// Over its limit with nothing else it may close, a session that just ended its turn stays open while you read its
/// answer (#1738), and closes once it has sat idle a while.
#[test]
fn a_session_that_just_answered_stays_open_past_the_limit_for_a_while() {
    let w = World::new();
    let (_, _, h) = desk_capped(&w, 3);
    let plain: Vec<String> = (0..3).map(|_| idle(&w)).collect();
    w.tick(true);
    assert!(open(&w, &h) && plain.iter().all(|s| open(&w, s)), "4 idle, over 3, but each answered within minutes");
    w.advance(CAP_GRACE_MS);
    w.tick(true);
    assert!(!open(&w, &plain[0]), "idle past the grace, the longest idle closes");
    assert!(open(&w, &plain[1]) && open(&w, &plain[2]), "the Desk is back at its limit");
    assert!(open(&w, &h), "the holder of the item to check stays");
}

/// You ask on an item's page while its holder is closed (by Close): it's resumed, your question reaches it and stays in
/// its chat as yours with its answer under it, and the limit doesn't close it again as that answer ends (#1738).
#[test]
fn your_question_to_a_closed_holder_reopens_it_and_stays_in_its_chat() {
    let w = World::new();
    let (project, id, h) = desk_capped(&w, 3);
    let _extra: Vec<String> = (0..3).map(|_| idle(&w)).collect();
    crate::hub::end_session(w.hub(), &h).unwrap();
    w.settle();
    assert!(!open(&w, &h), "closed");
    let launched = w.hosted.launched().len();
    w.hub().desk_item_act(&id, "note", "Why is there a microphone icon?").unwrap();
    w.settle();
    assert!(open(&w, &h), "its session is open again");
    assert!(w.hosted.launched()[launched..].iter().any(|l| l.start == crate::hosted::Start::Resume(h.clone())), "its own conversation resumed");
    let q = sent_to(&w, &h).into_iter().find(|t| t.contains("Why is there a microphone icon?")).expect("your question reaches it");
    w.hosted_says(&h, HostedEvent::Taken { text: q });
    ends(&w, &h, "The microphone marks your own voice message.");
    w.advance(CAP_GRACE_MS * 2);
    w.tick(true);
    assert!(open(&w, &h), "still open after its answer: its item waits for your check");
    let thread = w.hub().read(|st| st.sessions.get(&h).unwrap().thread.clone());
    let at = thread.iter().position(|e| e.role == "you" && e.text.contains("Why is there a microphone icon?")).expect("your question in its chat");
    assert!(!thread[at].cue && !thread[at].pending, "yours, delivered, not Cue's: {:?}", thread[at]);
    assert!(thread[at..].iter().any(|e| e.role == "agent" && e.text.contains("marks your own voice message")), "its answer under it");
    assert_eq!(item(&w, &project, "Header jumps")["state"], "to_check", "no code changed: back to check");
}

#[test]
fn under_its_limit_or_before_your_yes_nothing_closes() {
    let w = World::new();
    let (project, _, h) = desk_capped(&w, 12);
    let extra: Vec<String> = (0..5).map(|_| idle(&w)).collect();
    w.tick(true);
    assert!(open(&w, &h) && extra.iter().all(|s| open(&w, s)), "6 idle, under 12");
    w.hub().desk_lands_set(&project, &json!({ "idle_max": 3 })).unwrap();
    crate::config::set("hosted.close_cold", json!(false)).unwrap();
    w.tick(true);
    assert!(open(&w, &h) && extra.iter().all(|s| open(&w, s)), "Cue closes nothing by itself: you said no");
}

#[test]
fn send_back_after_its_session_closed_resumes_that_same_conversation() {
    let w = World::new();
    let (project, id, h) = desk_capped(&w, 3);
    crate::hub::end_session(w.hub(), &h).unwrap();
    w.settle();
    assert!(!open(&w, &h), "closed");
    let launched = w.hosted.launched().len();
    let it = w.hub().desk_item_act(&id, "send_back", "It still jumps on a slow scroll").unwrap();
    w.settle();
    assert!(open(&w, &h), "its session is open again");
    let l = w.hosted.launched()[launched..].to_vec();
    assert!(l.iter().any(|l| l.start == crate::hosted::Start::Resume(h.clone())), "its own conversation resumed, no new one: {l:?}");
    assert_eq!(it.holder.as_ref().map(|x| x.sid.as_str()), Some(h.as_str()), "the same holder");
    assert_eq!(item(&w, &project, "Header jumps")["state"], "working");
    assert!(sent_to(&w, &h).iter().any(|t| t.contains("It still jumps on a slow scroll")), "your words reach it: {:?}", sent_to(&w, &h));
}

#[test]
fn the_leads_note_to_a_closed_holder_resumes_it() {
    let w = World::new();
    let (project, id, h) = desk_capped(&w, 3);
    crate::hub::end_session(w.hub(), &h).unwrap();
    w.settle();
    assert!(!open(&w, &h));
    let lead = super::desk::desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    ends(&w, &lead, &format!("NOTE: #{id} | the footer jumps too"));
    assert!(open(&w, &h), "resumed for the note");
    assert!(sent_to(&w, &h).iter().any(|t| t.contains("the footer jumps too")), "{:?}", sent_to(&w, &h));
    assert_eq!(item(&w, &project, "Header jumps")["state"], "to_check", "a note leaves it to check");
}
