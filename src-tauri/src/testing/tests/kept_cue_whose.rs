//! #1725: Cue's own messages kept for a busy session or its Desk's lead are known as Cue's in the kept message the
//! window gets (`cue_parts`), each one, so its chat draws them as Cue's; words of yours kept with them never are.
//! (ui/chat/render.js chatWaitRows draws from these; tests/ui/specs/kept-cue-whose.spec.mjs, the same shapes drawn.)

use super::desk::{ends, holder, new_lead};
use crate::hosted::HostedEvent;
use crate::sessions::Kind;
use crate::testing::World;
use serde_json::Value;

/// Session `sid`'s kept message as the window gets it: its text, and Cue's parts of it without the Desk's block.
fn kept(w: &World, sid: &str) -> (String, Vec<String>) {
    let h = w.snapshot().session(sid)["held"].clone();
    let parts = h["cue_parts"].as_array().cloned().unwrap_or_default();
    let parts = parts.iter().filter_map(Value::as_str).map(|p| crate::desk::without_block(p).trim().to_string()).collect();
    (h["text"].as_str().unwrap_or_default().to_string(), parts)
}

#[test]
fn cues_messages_kept_for_a_busy_lead_are_cues_each_one_and_yours_kept_with_them_stay_yours() {
    let w = World::new();
    let (sid, project) = holder(&w);
    let lead = new_lead(&w, &project);
    w.hosted_says(&lead, HostedEvent::Taken { text: "Keep working".into() });
    assert_eq!(w.snapshot().session(&lead)["state"], "working");
    // A session's words for the lead, a band from another Desk's lead, and the Desk's news: all kept, all Cue's.
    ends(&w, &sid, "Looked at it.\nTO LEAD: Should the footer move too?");
    w.settle();
    let band = crate::desk::tell::band_text("Feature B", "feature-b-lead", None, "The header moved to the top bar.");
    crate::desk::hub::lead::desk_send_cue(w.hub(), &project, &band, Kind::Peer).unwrap();
    crate::desk::hub::lead::desk_send_cue(w.hub(), &project, "The Desk is paused: stop at a safe point.", Kind::Desk).unwrap();
    w.settle();
    let (text, parts) = kept(&w, &lead);
    for words in ["Should the footer move too?", "The header moved to the top bar.", "The Desk is paused: stop at a safe point."] {
        assert!(text.contains(words), "kept: {text}");
        assert!(parts.iter().any(|p| p.contains(words)), "{words} is Cue's: {parts:?}");
    }
    // Your words kept with them: yours, in no part of Cue's.
    crate::desk::hub::lead::desk_send_with(w.hub(), &project, "and check the dark theme").unwrap();
    w.settle();
    let (text, parts) = kept(&w, &lead);
    assert!(text.contains("and check the dark theme"), "kept: {text}");
    assert!(parts.iter().all(|p| !p.contains("dark theme")), "yours stay yours: {parts:?}");
    assert!(parts.iter().any(|p| p.contains("The header moved to the top bar.")), "Cue's still Cue's: {parts:?}");
}

#[test]
fn a_note_kept_for_a_busy_session_is_cues_and_your_message_kept_for_it_is_yours() {
    let w = World::new();
    let (sid, _) = holder(&w);
    w.hosted_says(&sid, HostedEvent::Taken { text: "Keep working".into() });
    w.hub().tell(&sid, "Note from the Desk lead: use 8px, not 6.", Kind::Note).unwrap();
    w.settle();
    let (text, parts) = kept(&w, &sid);
    assert_eq!((text.as_str(), parts), ("Note from the Desk lead: use 8px, not 6.", vec![text.clone()]), "all Cue's");
    w.hub().send_to_session(&sid, "fix the footer", &[], false).unwrap();
    w.settle();
    let (text, parts) = kept(&w, &sid);
    assert_eq!(text, "Note from the Desk lead: use 8px, not 6.\n\nfix the footer");
    assert_eq!(parts, vec!["Note from the Desk lead: use 8px, not 6.".to_string()], "yours aren't Cue's");
}

/// #1909: Cue's answer to the lead's INSTALL line, kept while the lead worked, then Cue restarted (the install): when it
/// goes, its copy in the lead's chat is Cue's answer (Activity's), never a message of yours.
#[test]
fn cues_answer_kept_through_a_restart_still_goes_as_cues() {
    let mut w = World::new();
    let (_, project) = holder(&w);
    let lead = new_lead(&w, &project);
    w.hosted_says(&lead, HostedEvent::Taken { text: "Keep working".into() });
    let words = "INSTALL: Installing main (82e8e45) through Cue now: the Desk shows it.";
    crate::desk::hub::lead::desk_send_cue(w.hub(), &project, words, Kind::Answer).unwrap();
    w.settle();
    assert!(kept(&w, &lead).1.iter().any(|p| p == words), "kept, Cue's");
    w.relaunch();
    w.hub().send_held(&lead, false).unwrap();
    w.settle();
    let snap = w.snapshot();
    let s = snap.session(&lead);
    let copy = s["thread"].as_array().unwrap().iter().rev().find(|e| e["text"].as_str().is_some_and(|t| t.contains(words))).cloned().unwrap_or_default();
    assert_eq!(copy["cue"], true, "Cue's, not yours: {copy}");
    assert_eq!(copy["kind"], "answer", "{copy}");
}
