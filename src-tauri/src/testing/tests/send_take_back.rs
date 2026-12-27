//! Edit and Cancel on your message queued in a Claude Code session Cue runs (#2023): each message goes under an id of
//! its own, and taking one back asks Claude Code to drop it by that id. Only its yes takes it out of the chat: one it
//! has read already is never shown as cancelled. Several queued at once are each taken back alone. Pi's (and Codex's,
//! and a terminal's) go as before, with no id.

use super::hosted::{running, takes};
use crate::ipc::{start_session_with, StartOpts};
use crate::testing::World;
use serde_json::json;

/// Your message with these words in its chat, as the window gets it.
fn yours(w: &World, sid: &str, text: &str) -> Option<serde_json::Value> {
    w.snapshot().session(sid)["thread"].as_array().unwrap().iter().find(|e| e["role"] == "you" && e["text"] == text).cloned()
}

/// The id your message with these words went under.
fn id_of(w: &World, sid: &str, text: &str) -> String {
    yours(w, sid, text).and_then(|e| e["msg_id"].as_str().map(str::to_string)).unwrap_or_default()
}

/// Claude Code answers a cancel request with `cancelled`.
fn claude_cancels(w: &World, cancelled: bool) {
    w.hosted.answers_control("cancel_async_message", Ok(json!({ "cancelled": cancelled })));
}

fn cancels_asked(w: &World) -> Vec<String> {
    w.hosted.controls().into_iter().filter(|(_, b)| b["subtype"] == "cancel_async_message").map(|(_, b)| b["message_uuid"].as_str().unwrap_or_default().to_string()).collect()
}

#[test]
fn a_queued_message_goes_under_its_own_id_and_comes_back_whole_on_edit() {
    let w = World::new();
    let sid = running(&w, "go");
    w.send_to(&sid, "and fix the footer");
    let id = id_of(&w, &sid, "and fix the footer");
    assert!(!id.is_empty(), "under an id: {:?}", yours(&w, &sid, "and fix the footer"));
    assert_eq!(w.hosted.marked().pop(), Some((sid.clone(), "and fix the footer".to_string(), id.clone())), "handed to Claude Code with it");
    assert_eq!(yours(&w, &sid, "and fix the footer").unwrap()["step"], "queued");
    assert_eq!(w.snapshot().session(&sid)["queued"]["msg_id"], id.as_str(), "the queued one carries it too");
    claude_cancels(&w, true);
    let back = w.hub().take_back_queued(&sid, &id).expect("taken back");
    assert_eq!(back.text, "and fix the footer");
    assert_eq!(cancels_asked(&w), vec![id], "by Claude Code's own cancel, with its id");
    assert!(yours(&w, &sid, "and fix the footer").is_none(), "out of the chat");
    assert!(w.snapshot().session(&sid)["queued"].is_null(), "and no longer queued");
}

#[test]
fn one_claude_code_already_read_is_never_shown_as_cancelled() {
    let w = World::new();
    let sid = running(&w, "go");
    w.send_to(&sid, "also the header");
    let id = id_of(&w, &sid, "also the header");
    // It took it in between two steps: Claude Code says it wasn't in its queue.
    claude_cancels(&w, false);
    assert_eq!(w.hub().take_back_queued(&sid, &id), Err(crate::hub::TAKE_BACK_TOO_LATE.into()));
    assert_eq!(yours(&w, &sid, "also the header").unwrap()["pending"], true, "still in the chat, on its way");
    // Read, as Cue sees it: too late without asking Claude Code again.
    takes(&w, &sid, "also the header");
    let asked = cancels_asked(&w).len();
    assert_eq!(w.hub().take_back_queued(&sid, &id), Err(crate::hub::TAKE_BACK_TOO_LATE.into()));
    assert_eq!(cancels_asked(&w).len(), asked, "nothing asked of a message already read");
    assert!(yours(&w, &sid, "also the header").is_some(), "it stays, read");
}

#[test]
fn of_several_queued_at_once_cancel_takes_back_only_the_one() {
    let w = World::new();
    let sid = running(&w, "go");
    for t in ["one", "two", "three"] {
        w.send_to(&sid, t);
    }
    let ids: Vec<String> = ["one", "two", "three"].iter().map(|t| id_of(&w, &sid, t)).collect();
    assert!(ids.iter().all(|i| !i.is_empty()) && ids[0] != ids[1] && ids[1] != ids[2], "each its own id: {ids:?}");
    claude_cancels(&w, true);
    assert_eq!(w.hub().take_back_queued(&sid, &ids[1]).map(|b| b.text), Ok("two".to_string()));
    assert!(yours(&w, &sid, "two").is_none());
    for t in ["one", "three"] {
        assert_eq!(yours(&w, &sid, t).unwrap()["step"], "queued", "{t} stays queued");
    }
    // The last one, the queued slot's, goes off it too.
    assert_eq!(w.hub().take_back_queued(&sid, &ids[2]).map(|b| b.text), Ok("three".to_string()));
    assert!(w.snapshot().session(&sid)["queued"].is_null());
    assert_eq!(cancels_asked(&w), vec![ids[1].clone(), ids[2].clone()]);
}

#[test]
fn edit_gives_back_its_pictures_too() {
    let w = World::new();
    let sid = running(&w, "go");
    let png = crate::model::Upload { name: "shot.png".into(), mime: "image/png".into(), data: format!("data:image/png;base64,{}", base64::Engine::encode(&base64::engine::general_purpose::STANDARD, b"a png")) };
    w.hub().send_to_session(&sid, "look at this", &[png], false).unwrap();
    let e = w.snapshot().session(&sid)["thread"].as_array().unwrap().iter().rev().find(|e| e["role"] == "you").cloned().unwrap();
    let id = e["msg_id"].as_str().unwrap().to_string();
    claude_cancels(&w, true);
    let back = w.hub().take_back_queued(&sid, &id).unwrap();
    assert_eq!(back.images.len(), 1, "its picture comes back with it: {back:?}");
    assert!(back.images[0].ends_with(".png"), "{back:?}");
    assert!(!back.text.contains("shot.png") && back.text.starts_with("look at this"), "your words, not the path Cue added: {back:?}");
}

#[test]
fn one_not_queued_in_claude_code_is_never_asked_after() {
    let w = World::new();
    let sid = running(&w, "go");
    super::hosted::turn_ends(&w, &sid, "Done.");
    // At rest, it goes straight in: delivered, not queued, so nothing waits in Claude Code's queue to drop.
    w.send_to(&sid, "next thing");
    let id = id_of(&w, &sid, "next thing");
    assert_ne!(yours(&w, &sid, "next thing").unwrap()["step"], "queued");
    assert_eq!(w.hub().take_back_queued(&sid, &id), Err(crate::hub::TAKE_BACK_TOO_LATE.into()));
    assert!(cancels_asked(&w).is_empty(), "Claude Code isn't asked");
}

#[test]
fn a_pi_sessions_message_goes_as_before_with_no_id() {
    let w = World::new();
    let opts = StartOpts { hosted: true, ..Default::default() };
    let r = start_session_with(w.hub(), "pi", &w.home().to_string_lossy(), "", "trial", &opts).unwrap();
    let pi = r["session_id"].as_str().unwrap().to_string();
    w.send_to(&pi, "carry on");
    assert!(w.hosted.marked().is_empty(), "nothing sent under an id");
    assert_eq!(id_of(&w, &pi, "carry on"), "", "nothing to take back by");
}
