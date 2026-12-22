//! What you write on an item's page reaches its holder, at every stage, or its Thread says it didn't and offers
//! Retry (#437).

use super::desk::{desk, holder, sent_to};
use crate::hosted::HostedEvent;
use crate::testing::World;
use serde_json::Value;

/// Your step on item `id` (why starting `why`), as the window has it.
fn step(w: &World, project: &str, id: &str, why: &str) -> Value {
    desk(w, project)["decisions"].as_array().unwrap().iter()
        .find(|d| d["item_id"] == id && d["by"] == "You" && d["why"].as_str().unwrap_or("").starts_with(why))
        .cloned().unwrap_or_else(|| panic!("no step {why} on #{id}: {}", desk(w, project)["decisions"]))
}

/// An item held by a session at its prompt, put in `state`, with a note written on its page: what the session was
/// sent, and the note's step.
fn note_in(state: &str) -> (World, String, String, Value) {
    let w = World::new();
    let (sid, project) = holder(&w);
    let it = w.hub().desk_add(&project, "bug", "Spacing", "", Some(&sid)).unwrap();
    w.hub().desk_set_state(&it.id, state);
    w.hub().desk_item_act(&it.id, "note", "Use 8px, not 6").unwrap();
    w.settle();
    let s = step(&w, &project, &it.id, "to ");
    (w, sid, it.id, s)
}

#[test]
fn a_note_reaches_its_holder_at_every_stage() {
    for state in ["working", "finishing", "queued", "needs_you"] {
        let (w, sid, id, s) = note_in(state);
        let sent = sent_to(&w, &sid);
        assert!(sent.iter().any(|t| t.starts_with(&format!("About #{id} (Spacing): Use 8px, not 6"))), "{state}: {sent:?}");
        assert_eq!((s["text"].as_str(), s["delivery"]["session_id"].as_str(), s["delivery"]["went"].as_str()), (Some("Use 8px, not 6"), Some(sid.as_str()), Some("sent")), "{state}: {s}");
    }
}

/// A note on an item to check (#584: "ok testing now"): to its holder as a note, the item still to check. Only Send
/// back reopens it.
#[test]
fn a_note_on_an_item_to_check_reaches_its_holder_and_it_stays_to_check() {
    let w = World::new();
    let (sid, project) = holder(&w);
    let it = w.hub().desk_add(&project, "bug", "Spacing", "", Some(&sid)).unwrap();
    w.hub().desk_set_state(&it.id, "to_check");
    let after = w.hub().desk_item_act(&it.id, "note", "Still 6px on the left").unwrap();
    w.settle();
    assert_eq!(after.state, "to_check");
    let sent = sent_to(&w, &sid);
    assert!(sent.iter().any(|t| t.starts_with(&format!("About #{} (Spacing): Still 6px on the left", it.id))), "{sent:?}");
    assert!(!sent.iter().any(|t| t.contains("isn't done")), "{sent:?}");
    assert_eq!(step(&w, &project, &it.id, "to ")["delivery"]["went"], "sent");
}

/// A quick phrase clicked on the page of an item to check (#488): to its holder as a note, the item still to check.
#[test]
fn a_quick_phrase_on_an_item_to_check_is_a_note_and_it_stays_to_check() {
    let w = World::new();
    let (sid, project) = holder(&w);
    let it = w.hub().desk_add(&project, "bug", "Spacing", "", Some(&sid)).unwrap();
    w.hub().desk_set_state(&it.id, "to_check");
    let after = w.hub().desk_item_act(&it.id, "phrase", "Go ahead").unwrap();
    w.settle();
    assert_eq!(after.state, "to_check");
    let sent = sent_to(&w, &sid);
    assert!(sent.iter().any(|t| t.starts_with(&format!("About #{} (Spacing): Go ahead", it.id))), "{sent:?}");
    assert!(!sent.iter().any(|t| t.contains("isn't done")), "{sent:?}");
    assert_eq!(step(&w, &project, &it.id, "to ")["delivery"]["went"], "sent");
    assert_eq!(desk(&w, &project)["items"].as_array().unwrap().iter().find(|i| i["id"] == it.id.as_str()).unwrap()["state"], "to_check");
}

#[test]
fn a_note_to_a_busy_holder_is_queued_and_says_so() {
    let w = World::new();
    let (sid, project) = holder(&w);
    let it = w.hub().desk_add(&project, "bug", "Spacing", "", Some(&sid)).unwrap();
    w.hosted_says(&sid, HostedEvent::Taken { text: "Keep working".into() });
    w.hub().desk_item_act(&it.id, "note", "Use 8px").unwrap();
    w.settle();
    // Handed over mid-turn, read at its next step (#1868): queued, not kept in Cue.
    let s = w.snapshot();
    assert!(s.session(&sid)["held"].is_null(), "{}", s.session(&sid));
    assert!(s.session(&sid)["queued"]["text"].as_str().unwrap_or("").contains("Use 8px"), "{}", s.session(&sid));
    // Its step says it went (handed over); the item's chat says Queued from the session's own state.
    assert_eq!(step(&w, &project, &it.id, "to ")["delivery"]["went"], "sent");
}

#[test]
fn a_note_that_cannot_go_says_why_and_retry_sends_it() {
    let w = World::new();
    let (sid, project) = holder(&w);
    let it = w.hub().desk_add(&project, "bug", "Spacing", "", Some(&sid)).unwrap();
    // Its session gone, and it won't start again.
    w.hosted.exits(&sid);
    w.settle();
    w.hosted.refuse("it won't start");
    w.hub().desk_set_state(&it.id, "working");
    w.hub().desk_item_act(&it.id, "note", "Use 8px").unwrap();
    w.settle();
    let s = step(&w, &project, &it.id, "to ");
    assert!(s["delivery"]["went"].as_str().unwrap().starts_with("failed: "), "{s}");
    // Back again: Retry sends the same message.
    w.hosted.accept();
    let before = sent_to(&w, &sid).len();
    w.hub().desk_item_act(&it.id, "retry", s["id"].as_str().unwrap()).unwrap();
    w.settle();
    let after = step(&w, &project, &it.id, "to ");
    assert_ne!(after["delivery"]["went"], s["delivery"]["went"], "{after}");
    assert!(!after["delivery"]["went"].as_str().unwrap().starts_with("failed"), "{after}");
    assert!(sent_to(&w, &sid).len() > before || w.snapshot().session(&sid)["held"]["text"].as_str().unwrap_or("").contains("Use 8px"));
    // One that went isn't sent twice.
    assert!(w.hub().desk_item_act(&it.id, "retry", s["id"].as_str().unwrap()).is_err());
}

#[test]
fn a_note_still_going_when_cue_stopped_offers_retry() {
    let (mut w, _, id, s) = note_in("working");
    // As if Cue stopped between keeping the note and sending it.
    crate::db::desk_put_decision(&{
        let mut d: crate::desk::DeskDecision = serde_json::from_value(s.clone()).unwrap();
        d.delivery.as_mut().unwrap().went = "sending".into();
        d
    });
    w.relaunch();
    let project = desk_project(&w, &id);
    let after = step(&w, &project, &id, "to ");
    assert_eq!(after["delivery"]["went"], crate::desk::hub::core::desk::STOPPED, "{after}");
}

/// Cancel beside Send again (#1657): a note that couldn't go is let go, nothing sent, and Send again refuses it after;
/// no copy of it left in the holder's chat offering Send again.
#[test]
fn a_note_that_cannot_go_cancelled_is_never_sent_again() {
    let w = World::new();
    let (sid, project) = holder(&w);
    let it = w.hub().desk_add(&project, "bug", "Spacing", "", Some(&sid)).unwrap();
    w.hosted.exits(&sid);
    w.settle();
    w.hosted.refuse("it won't start");
    w.hub().desk_set_state(&it.id, "working");
    w.hub().desk_item_act(&it.id, "note", "Use 8px").unwrap();
    w.settle();
    let s = step(&w, &project, &it.id, "to ");
    assert!(s["delivery"]["went"].as_str().unwrap().starts_with("failed: "), "{s}");
    w.hosted.accept();
    let before = sent_to(&w, &sid).len();
    w.hub().desk_item_act(&it.id, "cancel_msg", s["id"].as_str().unwrap()).unwrap();
    w.settle();
    assert_eq!(step(&w, &project, &it.id, "to ")["delivery"]["went"], crate::desk::hub::turn::resend::CANCELLED);
    assert_eq!(w.hub().desk_item_act(&it.id, "retry", s["id"].as_str().unwrap()).unwrap_err(), "you cancelled it");
    assert!(w.hub().desk_item_act(&it.id, "cancel_msg", s["id"].as_str().unwrap()).is_err(), "cancelled once");
    w.settle();
    assert_eq!(sent_to(&w, &sid).len(), before, "nothing sent");
    let snap = w.snapshot();
    let thread = snap.session(&sid)["thread"].as_array().cloned().unwrap_or_default();
    assert!(!thread.iter().any(|e| e["unsent"] == true && e["text"].as_str().unwrap_or("").contains("Use 8px")), "{thread:?}");
}

/// "Cue stopped before it went" on a note its holder had already (#1657 review): Cancel refuses, and the step says sent.
#[test]
fn a_note_cue_stopped_on_that_reached_its_holder_is_not_cancelled() {
    let (mut w, sid, id, s) = note_in("working");
    crate::db::desk_put_decision(&{
        let mut d: crate::desk::DeskDecision = serde_json::from_value(s.clone()).unwrap();
        d.delivery.as_mut().unwrap().went = "sending".into();
        d
    });
    w.relaunch();
    let project = desk_project(&w, &id);
    assert_eq!(step(&w, &project, &id, "to ")["delivery"]["went"], crate::desk::hub::core::desk::STOPPED);
    let err = w.hub().desk_item_act(&id, "cancel_msg", s["id"].as_str().unwrap()).unwrap_err();
    assert_eq!(err, "it went after all: its session has it");
    assert_eq!(step(&w, &project, &id, "to ")["delivery"]["went"], "sent");
    let snap = w.snapshot();
    assert!(snap.session(&sid)["thread"].as_array().unwrap().iter().any(|e| e["text"].as_str().unwrap_or("").contains("Use 8px, not 6")), "its copy stays");
}

fn desk_project(w: &World, id: &str) -> String {
    let snap = w.snapshot();
    snap.0["desk"]["projects"].as_array().unwrap().iter()
        .find(|p| p["items"].as_array().unwrap().iter().any(|i| i["id"] == id)).unwrap()["project"].as_str().unwrap().to_string()
}

/// With no holder, a note is kept for whoever takes it (#1260), except on an item that's closed or waiting on your
/// answer to the lead: refused, so the window sends it to the lead.
#[test]
fn a_note_with_no_holder_on_a_closed_or_asking_item_is_refused_for_the_lead() {
    let w = World::new();
    let (_, project) = holder(&w);
    for state in ["done", "needs_you"] {
        let it = w.hub().desk_add(&project, "bug", "Spacing", "", None).unwrap();
        w.hub().desk_set_state(&it.id, state);
        assert!(w.hub().desk_item_act(&it.id, "note", "Use 8px").is_err(), "{state}");
    }
}

/// #861: ⌘↵ in an item's box. With its holder at work, a plain note is kept in Cue for its turn's end; one sent now
/// ("note_now") stops the turn it's on and goes the moment that turn ends (#1125), so it reads it next.
#[test]
fn a_note_sent_now_to_a_holder_at_work_goes_at_once() {
    let w = World::new().keeps_till_turn_end();
    let (sid, project) = holder(&w);
    let it = w.hub().desk_add(&project, "bug", "Spacing", "", Some(&sid)).unwrap();
    w.hub().desk_set_state(&it.id, "working");
    // It takes your message and is at work on it.
    w.send_to(&sid, "go on");
    w.hosted_says(&sid, HostedEvent::Taken { text: "go on".into() });
    w.hosted_says(&sid, HostedEvent::TurnStarted);
    w.settle();
    assert_eq!(w.snapshot().state(&sid), "working");
    let before = sent_to(&w, &sid).len();
    w.hub().desk_item_act(&it.id, "note", "Use 8px, not 6").unwrap();
    w.settle();
    assert_eq!(sent_to(&w, &sid).len(), before, "kept for its turn's end");
    assert!(w.hosted.interrupted().is_empty());
    w.hub().unhold(&sid);
    w.hub().desk_item_act(&it.id, "note_now", "Stop, 6px is right").unwrap();
    w.settle();
    // Sent now to a Cue-run session at work (#1125): its turn is stopped first, nothing is handed over into it, and
    // the note goes the moment that turn ends (as a stopped turn ends: failed, "[ede_diagnostic]").
    assert_eq!(w.hosted.interrupted(), [sid.clone()], "the turn it was on is stopped");
    assert_eq!(sent_to(&w, &sid).len(), before, "not into the turn being stopped");
    w.hosted_says(&sid, HostedEvent::TurnEnded { text: "[ede_diagnostic] stopped".into(), failed: true, cost_usd: 0.0, unprompted: false });
    w.settle();
    let sent = sent_to(&w, &sid);
    assert_eq!(sent.len(), before + 1, "handed over as the turn ends: {sent:?}");
    assert!(sent.last().unwrap().starts_with(&format!("About #{} (Spacing): Stop, 6px is right", it.id)), "{sent:?}");
    // On its Thread as a note of yours, as any other.
    assert_eq!(step(&w, &project, &it.id, "to ")["text"], "Stop, 6px is right");
}

/// The lead's NOTE said again before its holder answered (#1147: a fresh session answered the same note three times):
/// it goes once, and the lead is told it went already; once the holder's turn has ended, the same words go again.
#[test]
fn the_leads_same_note_goes_once_until_its_holder_answers() {
    let w = World::new();
    let (sid, project) = holder(&w);
    let lead = super::desk::new_lead(&w, &project);
    let it = w.hub().desk_add(&project, "bug", "Spacing", "", None).unwrap();
    w.hub().desk_give(&it.id, &sid).unwrap();
    w.settle();
    // At work on it.
    let hand = sent_to(&w, &sid).last().cloned().unwrap();
    w.hosted_says(&sid, HostedEvent::Taken { text: hand });
    w.settle();
    let notes = |w: &World| desk(w, &project)["decisions"].as_array().unwrap().iter().filter(|d| d["item_id"] == it.id.as_str() && d["text"] == "Use 8px, not 6").count();
    for k in 0..3 {
        super::desk::ends(&w, &lead, &format!("Turn {k}.\nNOTE: #{} | Use 8px, not 6", it.id));
        let last = sent_to(&w, &lead).last().cloned().unwrap_or_default();
        w.hosted_says(&lead, HostedEvent::Taken { text: last });
        w.settle();
    }
    assert_eq!(notes(&w), 1, "one note step: {}", desk(&w, &project)["decisions"]);
    let held = w.snapshot().session(&sid)["held"]["text"].as_str().unwrap_or("").matches("Use 8px, not 6").count();
    let went = sent_to(&w, &sid).iter().filter(|t| t.contains("Use 8px, not 6")).count();
    assert_eq!(held + went, 1, "delivered once: held {held}, sent {went}");
    assert!(sent_to(&w, &lead).iter().any(|t| t.contains("already sent to") && t.contains("hasn't answered yet")), "the lead is told: {:?}", sent_to(&w, &lead));
    // The holder's turn ends (the note goes then): the same words again are a new note.
    super::desk::ends(&w, &sid, "Still on it.");
    super::desk::ends(&w, &lead, &format!("NOTE: #{} | Use 8px, not 6", it.id));
    assert_eq!(notes(&w), 2, "{}", desk(&w, &project)["decisions"]);
}

/// #1399: a lead's old turn read again (its reply looked up from the transcript after a compaction, a restart or a
/// replay: hook `final_turn`) sends its NOTE again, days later, to the finished item's old holder, with ", done" in the
/// title. Both guards against a second send are gone by then: the turn's sent list (`turn_read` starts a new turn,
/// with nothing sent, for any text that doesn't go on from the last one read with a Desk line) and the note's own (`notes_sent`,
/// cleared once the holder's turn ends); both live only in memory too, so a restart clears them as well. And `note`
/// sent to a done item's holder. #1415: an older turn read again keeps what it sent, and a done item takes no note.
#[test]
fn a_leads_old_turn_read_again_doesnt_send_its_note_again() {
    let w = World::new();
    let (sid, project) = holder(&w);
    let lead = super::desk::new_lead(&w, &project);
    let it = w.hub().desk_add(&project, "bug", "Spacing", "", None).unwrap();
    w.hub().desk_give(&it.id, &sid).unwrap();
    w.settle();
    let hand = sent_to(&w, &sid).last().cloned().unwrap();
    w.hosted_says(&sid, HostedEvent::Taken { text: hand });
    w.settle();
    // The lead's NOTE while it's at work: it goes, once.
    let old_turn = format!("Passing on what the owner said.\nNOTE: #{} | The trouble began with the new setting", it.id);
    super::desk::ends(&w, &lead, &old_turn);
    let words = "The trouble began with the new setting";
    let went = |w: &World| sent_to(w, &sid).into_iter().filter(|t| t.contains(words)).collect::<Vec<_>>();
    assert_eq!(reached(&w, &sid, words), 1, "sent once: {:?}", went(&w));
    // Its holder answers, the lead goes on to other things, and the item is finished.
    super::desk::ends(&w, &sid, "Noted.");
    // A later turn of the lead's with a Desk line of its own (a turn with none is never read as one).
    super::desk::ends(&w, &lead, "Filing it.\nITEM: task | Something else | you'll see: it | done when: it's there");
    w.hub().desk_set_state(&it.id, "done");
    w.settle();
    // Days later the lead's old turn is read again as if it had just ended.
    super::desk::ends(&w, &lead, &old_turn);
    // Today: a second note, "(Spacing, done): The trouble began…".
    assert_eq!(reached(&w, &sid, words), 1, "the old turn's note went again: {:#?}", went(&w));
}

/// #1415: the lead's turn read again after it has ended others (its reply looked up again from the transcript) sends
/// nothing it sent, the item still at work: the turn's sent list is kept for its older turns too.
#[test]
fn a_leads_older_turn_read_again_after_others_sends_nothing_again() {
    let w = World::new();
    let (sid, project) = holder(&w);
    let lead = super::desk::new_lead(&w, &project);
    let it = w.hub().desk_add(&project, "bug", "Spacing", "", None).unwrap();
    w.hub().desk_give(&it.id, &sid).unwrap();
    w.settle();
    let hand = sent_to(&w, &sid).last().cloned().unwrap();
    w.hosted_says(&sid, HostedEvent::Taken { text: hand });
    w.settle();
    let words = "The trouble began with the new setting";
    let old_turn = format!("Passing it on.\nNOTE: #{} | {words}", it.id);
    super::desk::ends(&w, &lead, &old_turn);
    super::desk::ends(&w, &sid, "Noted.");
    super::desk::ends(&w, &lead, "Filing it.\nITEM: task | Something else | you'll see: it | done when: it's there");
    super::desk::ends(&w, &lead, &old_turn);
    assert_eq!(reached(&w, &sid, words), 1, "{:?}", sent_to(&w, &sid));
    // A new turn with the same note after the holder answered is a new note (#1147), still sent.
    super::desk::ends(&w, &lead, &format!("Again, as it's still open.\nNOTE: #{} | {words}", it.id));
    assert_eq!(reached(&w, &sid, words), 2, "{:?}", sent_to(&w, &sid));
}

/// #1415: the lead's note on an item its holder finished isn't sent; the lead is told it's done.
#[test]
fn the_leads_note_on_a_done_item_its_holder_finished_is_refused() {
    let w = World::new();
    let (sid, project) = holder(&w);
    let lead = super::desk::new_lead(&w, &project);
    let it = w.hub().desk_add(&project, "bug", "Spacing", "", Some(&sid)).unwrap();
    w.hub().desk_set_state(&it.id, "done");
    w.settle();
    super::desk::ends(&w, &lead, &format!("NOTE: #{} | Use 8px", it.id));
    w.settle();
    assert_eq!(reached(&w, &sid, "Use 8px"), 0, "{:?}", sent_to(&w, &sid));
    assert!(sent_to(&w, &lead).iter().any(|t| t.contains(&format!("#{} note not sent: it's done", it.id))), "{:?}", sent_to(&w, &lead));
}

/// What session `sid` has of `words`: sent to it, or kept in Cue for its turn's end.
fn reached(w: &World, sid: &str, words: &str) -> usize {
    let held = w.snapshot().session(sid)["held"]["text"].as_str().unwrap_or("").matches(words).count();
    held + sent_to(w, sid).iter().filter(|t| t.contains(words)).count()
}

/// #1225: the lead's NOTE in the same reply as its ROUTE (to a new session, or written before the route to one of the
/// Desk's sessions) isn't refused for want of a holder: it's kept, and goes once to the session that takes the item.
#[test]
fn the_leads_note_with_its_route_reaches_whoever_takes_the_item() {
    let w = World::new();
    let (sid, project) = holder(&w);
    let lead = super::desk::new_lead(&w, &project);
    // Routed to a new session, the note after the route in the same reply.
    let a = w.hub().desk_add(&project, "bug", "Spacing", "", None).unwrap();
    super::desk::ends(&w, &lead, &format!("Routing it.\nROUTE: #{} -> new | why: nobody's near it\nNOTE: #{} | Use 8px, not 6", a.id, a.id));
    w.advance(1000);
    w.settle();
    let it = super::desk::item(&desk(&w, &project), "Spacing").clone();
    let took = it["holder"]["sid"].as_str().unwrap_or_else(|| panic!("a new session took it: {it}")).to_string();
    assert_ne!(took, sid);
    assert_eq!(reached(&w, &took, "Use 8px, not 6"), 1, "the note reached the new session once: {:?}", sent_to(&w, &took));
    assert!(it["notes_waiting"].is_null(), "nothing left waiting: {it}");
    assert!(!sent_to(&w, &lead).iter().any(|t| t.contains("note not sent")), "{:?}", sent_to(&w, &lead));
    let step = desk(&w, &project)["decisions"].as_array().unwrap().iter().find(|d| d["item_id"] == a.id.as_str() && d["text"] == "Use 8px, not 6").cloned();
    assert_eq!(step.unwrap_or_else(|| panic!("a note step on its Thread"))["delivery"]["session_id"], took.as_str());
    // The note written before the route, to one of the Desk's sessions at its prompt.
    let b = w.hub().desk_add(&project, "bug", "Footer", "", None).unwrap();
    super::desk::ends(&w, &lead, &format!("NOTE: #{} | Keep the links grey\nROUTE: #{} -> {sid} | why: it knows the footer", b.id, b.id));
    w.advance(1000);
    w.settle();
    let it = super::desk::item(&desk(&w, &project), "Footer").clone();
    assert_eq!(it["holder"]["sid"], sid.as_str(), "{it}");
    assert_eq!(reached(&w, &sid, "Keep the links grey"), 1, "{:?}", sent_to(&w, &sid));
    assert!(!sent_to(&w, &lead).iter().any(|t| t.contains("note not sent")), "{:?}", sent_to(&w, &lead));
}

/// #1225: a note on an item that's done and held by nobody is still refused: nobody will take it.
#[test]
fn the_leads_note_on_a_done_item_nobody_holds_is_refused() {
    let w = World::new();
    let (_, project) = holder(&w);
    let lead = super::desk::new_lead(&w, &project);
    let a = w.hub().desk_add(&project, "bug", "Spacing", "", None).unwrap();
    w.hub().desk_set_state(&a.id, "done");
    super::desk::ends(&w, &lead, &format!("NOTE: #{} | Use 8px", a.id));
    w.settle();
    assert!(sent_to(&w, &lead).iter().any(|t| t.contains(&format!("#{} note not sent: it's done", a.id))), "{:?}", sent_to(&w, &lead));
}

/// #1260: what you type into the chat of an item nobody holds yet is kept on it, its step marked waiting, not sent to
/// the lead; once a session takes the item, it reaches that session once and the step says where it went.
#[test]
fn your_words_on_an_item_nobody_holds_wait_and_reach_whoever_takes_it() {
    let w = World::new();
    let (_, project) = holder(&w);
    let lead = super::desk::new_lead(&w, &project);
    let a = w.hub().desk_add(&project, "bug", "Spacing", "", None).unwrap();
    w.hub().desk_item_act(&a.id, "note", "Use 8px, not 6").unwrap();
    w.settle();
    let s = step(&w, &project, &a.id, "to whoever");
    assert_eq!((s["text"].as_str(), s["delivery"]["went"].as_str()), (Some("Use 8px, not 6"), Some("waiting")), "{s}");
    let it = super::desk::item(&desk(&w, &project), "Spacing").clone();
    assert_eq!(it["notes_waiting"][0]["words"], "Use 8px, not 6", "kept on it: {it}");
    assert!(!sent_to(&w, &lead).iter().any(|t| t.contains("Use 8px, not 6")), "not to the lead: {:?}", sent_to(&w, &lead));
    super::desk::ends(&w, &lead, &format!("ROUTE: #{} -> new | why: nobody's near it", a.id));
    w.advance(1000);
    w.settle();
    let it = super::desk::item(&desk(&w, &project), "Spacing").clone();
    let took = it["holder"]["sid"].as_str().unwrap_or_else(|| panic!("a new session took it: {it}")).to_string();
    assert_eq!(reached(&w, &took, &format!("About #{} (Spacing): Use 8px, not 6", a.id)), 1, "{:?}", sent_to(&w, &took));
    assert!(it["notes_waiting"].is_null(), "nothing left waiting: {it}");
    let s = step(&w, &project, &a.id, "to ");
    assert_eq!(s["delivery"]["session_id"], took.as_str(), "{s}");
    assert!(!["waiting", "sending"].contains(&s["delivery"]["went"].as_str().unwrap_or("")), "{s}");
}
