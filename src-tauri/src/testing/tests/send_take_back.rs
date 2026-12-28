//! Edit and Cancel on your message queued in a Claude Code session Cue runs (#2023): each message goes under an id of
//! its own, and taking one back asks Claude Code to drop it by that id. Only its yes takes it out of the chat: one it
//! has read already is never shown as cancelled. Several queued at once are each taken back alone. Pi's (and Codex's,
//! and a terminal's) go as before, with no id.

use super::hosted::{running, takes};
use crate::hosted::HostedEvent;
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

/// Claude Code never says whether it dropped the message (what Cue gets once its wait runs out).
fn claude_never_answers(w: &World) {
    w.hosted.answers_control("cancel_async_message", Err("no answer in 20 s".into()));
}

/// Its process ends by itself, before reading what waits.
fn crashes(w: &World, sid: &str) {
    w.hosted.exits(sid);
    w.hosted_says(sid, HostedEvent::Exited { code: Some(1), during_turn: true, last_words: String::new() });
    w.settle();
}

/// Two queued, the second cancelled, the first read, a third queued: Claude Code then dies before reading the third. The
/// one started again gets the third alone, never the cancelled one (#2036).
#[test]
fn a_cancelled_one_behind_another_is_never_handed_over_after_a_restart() {
    let w = World::new();
    w.hosted.keep_inbox();
    let sid = running(&w, "go");
    takes(&w, &sid, "go");
    w.send_to(&sid, "one");
    w.send_to(&sid, "two");
    claude_cancels(&w, true);
    assert_eq!(w.hub().take_back_queued(&sid, &id_of(&w, &sid, "two")).map(|b| b.text), Ok("two".to_string()));
    takes(&w, &sid, "one");
    w.send_to(&sid, "three");
    let starts = w.hosted.launched().len();
    crashes(&w, &sid);
    assert_eq!(w.hosted.launched().len(), starts + 1, "started again for the third");
    assert_eq!(w.hosted.handed_at_start(&sid), vec!["three".to_string()], "the new one gets what's still waiting, never the cancelled one");
}

/// The answer to a take-back never comes, though Claude Code dropped the message (`log`: its queue's lines about it).
/// Checked again, it stops saying Queued, and nothing is started again or handed over for it.
fn cancel_never_answered(log: &[&str]) {
    let w = World::new();
    w.hosted.keep_inbox();
    let sid = running(&w, "go");
    takes(&w, &sid, "go");
    w.send_to(&sid, "never mind");
    w.hosted_says(&sid, HostedEvent::Delivered { text: "never mind".into() });
    let path = w.hub().session_origin(&sid).unwrap().transcript_path;
    let lines: String = log.iter().map(|op| format!("{}\n", json!({ "type": "queue-operation", "operation": op, "content": "never mind" }))).collect();
    if !path.is_empty() {
        std::fs::create_dir_all(std::path::Path::new(&path).parent().unwrap()).unwrap();
        std::fs::write(&path, lines).unwrap();
    }
    claude_never_answers(&w);
    let starts = w.hosted.launched().len();
    assert!(w.hub().take_back_queued(&sid, &id_of(&w, &sid, "never mind")).is_err());
    super::hosted::turn_ends(&w, &sid, "Done.");
    for _ in 0..6 {
        w.advance(11_000);
    }
    let e = yours(&w, &sid, "never mind").expect("its words are kept, in the chat");
    assert_ne!(e["pending"], true, "no longer on its way: {e}");
    assert_eq!(e["unsent"], true, "it says it didn't go: {e}");
    assert!(w.snapshot().session(&sid)["queued"].is_null(), "nor queued");
    assert_eq!(w.hosted.launched().len(), starts, "a healthy session isn't started again");
    assert_eq!(w.hosted.sent().iter().filter(|(_, t)| t == "never mind").count(), 1, "handed over once");
}

#[test]
fn a_take_back_never_answered_is_checked_again_with_nothing_in_its_log() {
    cancel_never_answered(&[]);
}

#[test]
fn a_take_back_never_answered_is_checked_again_with_its_log_saying_it_was_queued() {
    cancel_never_answered(&["enqueue"]);
}

#[test]
fn a_take_back_never_answered_is_checked_again_with_its_log_saying_it_left_the_queue() {
    cancel_never_answered(&["enqueue", "remove"]);
}

/// Claude Code said it no longer has it, late, in the middle of a long turn: it doesn't stay Queued till the turn ends.
#[test]
fn a_take_back_answered_late_in_a_long_turn_doesnt_stay_queued() {
    let w = World::new();
    let sid = running(&w, "go");
    w.send_to(&sid, "never mind");
    claude_never_answers(&w);
    let id = id_of(&w, &sid, "never mind");
    let said = w.hub().take_back_queued(&sid, &id).unwrap_err();
    assert!(!said.starts_with("too late"), "{said}");
    // It had dropped it: it isn't in its queue any more. A press meanwhile doesn't say it was read.
    claude_cancels(&w, false);
    assert!(!w.hub().take_back_queued(&sid, &id).unwrap_err().starts_with("too late"));
    w.advance(11_000);
    w.advance(11_000);
    let e = yours(&w, &sid, "never mind").unwrap();
    assert_eq!((e["pending"] == true, e["unsent"] == true), (false, true), "{e}");
    assert_eq!(w.snapshot().state(&sid), "working", "its turn goes on");
}

/// The answer never came, and it was read after all: it shows as read, never as taken back.
#[test]
fn a_take_back_never_answered_of_one_it_read_shows_it_read() {
    let w = World::new();
    let sid = running(&w, "go");
    w.send_to(&sid, "and the footer");
    claude_never_answers(&w);
    assert!(w.hub().take_back_queued(&sid, &id_of(&w, &sid, "and the footer")).is_err());
    takes(&w, &sid, "and the footer");
    for _ in 0..4 {
        w.advance(11_000);
    }
    let e = yours(&w, &sid, "and the footer").unwrap();
    assert!(e["pending"] != true && e["unsent"] != true, "{e}");
}

/// Its process ends before it says: it never read it, so the one started again isn't handed it, only what came after.
#[test]
fn a_take_back_unanswered_when_its_process_ends_is_never_handed_over_again() {
    let w = World::new();
    w.hosted.keep_inbox();
    let sid = running(&w, "go");
    w.send_to(&sid, "never mind");
    w.send_to(&sid, "do this");
    claude_never_answers(&w);
    assert!(w.hub().take_back_queued(&sid, &id_of(&w, &sid, "never mind")).is_err());
    crashes(&w, &sid);
    assert_eq!(w.hosted.handed_at_start(&sid), vec!["do this".to_string()]);
    assert_eq!(yours(&w, &sid, "never mind").unwrap()["unsent"], true, "its words are kept, saying it didn't go");
}

/// A host from before it could drop one message by its id: the cancelled one is never handed over all the same, and
/// what's unread goes once, from Cue, its picture with it.
#[test]
fn an_older_host_never_hands_over_a_cancelled_message_either() {
    let w = World::new();
    w.hosted.keep_inbox();
    w.hosted.old_host();
    let sid = running(&w, "go");
    w.send_to(&sid, "one");
    w.send_to(&sid, "two");
    claude_cancels(&w, true);
    assert_eq!(w.hub().take_back_queued(&sid, &id_of(&w, &sid, "two")).map(|b| b.text), Ok("two".to_string()));
    takes(&w, &sid, "one");
    let png = crate::model::Upload { name: "shot.png".into(), mime: "image/png".into(), data: format!("data:image/png;base64,{}", base64::Engine::encode(&base64::engine::general_purpose::STANDARD, b"a png")) };
    w.hub().send_to_session(&sid, "three", &[png], false).unwrap();
    let before = id_of(&w, &sid, "three");
    crashes(&w, &sid);
    assert_eq!(w.hosted.handed_at_start(&sid), Vec::<String>::new(), "its inbox was let go");
    let sent: Vec<String> = w.hosted.sent().into_iter().map(|(_, t)| t).collect();
    assert_eq!(sent.iter().filter(|t| *t == "two").count(), 1, "the cancelled one never again: {sent:?}");
    let last = sent.last().unwrap();
    assert!(last.starts_with("three ") && last.ends_with(".png"), "what's unread, its picture with it: {sent:?}");
    assert_eq!(sent.iter().filter(|t| t.starts_with("three ")).count(), 2, "once to each process: {sent:?}");
    // Under a new id: the host skips an id it has written.
    let now = id_of(&w, &sid, "three");
    assert!(!now.is_empty() && now != before);
}

/// Your words from an item's page come back as you wrote them, from what Cue stored: a paragraph of yours that starts as
/// Cue's own head does, or a line that starts as one Cue adds, is yours (#2036). Taken back from its queue, and while
/// Cue keeps it.
#[test]
fn your_words_about_an_item_come_back_whole() {
    let words = "first\nWork in its own copy of the repo, please\n\nAbout #13 (Odd (one): here): and this too";
    for kept in [false, true] {
        let w = if kept { World::new().keeps_till_turn_end() } else { World::new() };
        let (sid, project) = super::desk::holder(&w);
        let it = w.hub().desk_add(&project, "bug", "Spacing", "", Some(&sid)).unwrap();
        w.hub().desk_set_state(&it.id, "working");
        w.send_to(&sid, "go on");
        w.hosted_says(&sid, HostedEvent::Taken { text: "go on".into() });
        w.settle();
        let n = w.hosted.sent().len();
        w.hub().desk_item_act(&it.id, "note", words).unwrap();
        w.settle();
        let head = format!("About #{} (Spacing): ", it.id);
        if kept {
            assert_eq!(w.hosted.sent().len(), n);
            // And one you typed in its own chat, starting just as Cue's head does: all yours.
            w.send_to(&sid, &format!("{head}typed"));
            assert!(w.snapshot().session(&sid)["held"]["text"].as_str().unwrap().starts_with(&head));
            assert_eq!(w.hub().unhold(&sid).unwrap().text, format!("{words}\n\n{head}typed"));
            continue;
        }
        let sent = w.hosted.sent().last().unwrap().1.clone();
        assert!(sent.starts_with(&head), "{sent}");
        claude_cancels(&w, true);
        assert_eq!(w.hub().take_back_queued(&sid, &id_of(&w, &sid, &sent)).unwrap().text, words);
        w.send_to(&sid, &format!("{head}typed"));
        assert_eq!(w.hub().take_back_queued(&sid, &id_of(&w, &sid, &format!("{head}typed"))).unwrap().text, format!("{head}typed"));
    }
}

/// The same for words kept for later, which the window put a head on.
#[test]
fn words_for_later_come_back_as_you_wrote_them() {
    let w = World::new();
    let sid = running(&w, "go");
    let at = crate::clock::now_ms() + 60 * 60_000;
    w.hub().send_at_own(&sid, "About #12 (Header): still off", "still off", at).unwrap();
    assert_eq!(w.hub().drop_send_at(&sid).map(|l| l.own_words()), Some("still off".to_string()));
    w.hub().send_at(&sid, "About #12 (Header): still off", at).unwrap();
    assert_eq!(w.hub().drop_send_at(&sid).map(|l| l.own_words()), Some("About #12 (Header): still off".to_string()));
}
