//! A hosted Codex's own commands (#1713): Compact is Codex's `thread/compact/start`, never a message; its "/" menu
//! offers what works; pictures go as pictures on the model picked; a rename names Codex's conversation, a resting
//! one's once it runs again; + New's name and a fork's reach Codex.

use super::hosted_agents::started_as;
use crate::hosted::{HostedEvent, Start};
use crate::ipc::{start_session_with, StartOpts};
use crate::testing::World;
use serde_json::{json, Value};

/// Codex's requests Cue made of session `sid`, by `method`.
fn asked(w: &World, sid: &str, method: &str) -> Vec<Value> {
    w.hosted.controls().into_iter().filter(|(s, b)| s == sid && b["method"] == method).map(|(_, b)| b).collect()
}

fn named(name: &str) -> Value {
    json!({ "method": "thread/name/set", "params": { "name": name } })
}

fn compacting(w: &World, sid: &str) -> bool {
    w.snapshot().session(sid)["compacting_ms"].as_u64().unwrap_or(0) > 0
}

#[test]
fn compact_asks_codex_itself_and_is_never_sent_as_a_message() {
    let w = World::new();
    let codex = started_as(&w, "codex");
    let before = w.hosted.sent().len();
    let said = w.hub().session_command(&codex, "compact").unwrap();
    assert!(said.starts_with("Compacting"), "{said}");
    assert_eq!(asked(&w, &codex, "thread/compact/start"), vec![json!({ "method": "thread/compact/start" })]);
    assert!(!compacting(&w, &codex), "Codex says when it compacts, not Cue");
    w.hosted_says(&codex, HostedEvent::Compacting { done: false });
    w.settle();
    assert!(compacting(&w, &codex));
    w.hosted_says(&codex, HostedEvent::Compacting { done: true });
    w.settle();
    assert!(!compacting(&w, &codex));
    // The Desk's compact (what to keep isn't Codex's to take), and typed in the box, shown as not sent.
    w.hub().session_command_line(&codex, "/compact Keep: the plan").unwrap();
    assert_eq!(asked(&w, &codex, "thread/compact/start").last(), Some(&json!({ "method": "thread/compact/start" })));
    // (That one ends without a summary.)
    w.hosted_says(&codex, HostedEvent::CompactFailed);
    w.settle();
    let typed = w.send_to(&codex, "/compact").to_string();
    assert!(typed.contains("not sent: Compacting"), "{typed}");
    assert_eq!(asked(&w, &codex, "thread/compact/start").len(), 3);
    w.hosted_says(&codex, HostedEvent::Compacting { done: false });
    w.hosted_says(&codex, HostedEvent::Compacting { done: true });
    w.settle();
    assert_eq!(w.hosted.sent().len(), before, "none went to its model as a message");
    w.hosted.answers_control("thread/compact/start", Err("no thread".into()));
    let refused = w.hub().session_command(&codex, "compact").unwrap_err();
    assert!(refused.contains("Codex didn't compact: no thread"), "{refused}");
    w.hosted.mid_turn(&codex, true);
    assert!(w.hub().session_command(&codex, "compact").unwrap_err().contains("when its turn ends"));
}

/// What `sid` was last handed (Cue's fake host keeps each message as it went).
fn last_sent(w: &World, sid: &str) -> String {
    w.hosted.sent().into_iter().filter(|(s, _)| s == sid).map(|(_, t)| t).next_back().unwrap_or_default()
}

/// `text` sent to `sid`, and its turn over, so it's at its prompt again.
fn send_and_reply(w: &World, sid: &str, text: &str) {
    w.send_to(sid, text);
    w.hosted_says(sid, HostedEvent::TurnEnded { text: "Done.".into(), failed: false, cost_usd: 0.0, unprompted: false });
    w.settle();
}

/// A compaction Codex runs: started, then done with its summary.
fn compacts(w: &World, sid: &str) {
    w.hosted_says(sid, HostedEvent::Compacting { done: false });
    w.hosted_says(sid, HostedEvent::Compacting { done: true });
    w.settle();
}

#[test]
fn the_desks_compact_with_words_to_keep_compacts_and_says_they_werent_passed_on() {
    let w = World::new();
    let codex = started_as(&w, "codex");
    let before = w.hosted.sent().len();
    let said = w.hub().session_command_line(&codex, "/compact Keep: x marks the spot").unwrap();
    assert_eq!(said, "Compacting · Codex summarizes in its own way: what to keep wasn't passed to it");
    assert_eq!(asked(&w, &codex, "thread/compact/start"), vec![json!({ "method": "thread/compact/start" })], "Codex's compact takes no words");
    assert_eq!(w.hosted.sent().len(), before, "nothing sent on asking");
    compacts(&w, &codex);
    assert_eq!(w.hosted.sent().len(), before, "nothing sent once it compacted either");
    // The next message goes as it is, and nothing anywhere carries the words.
    send_and_reply(&w, &codex, "carry on");
    assert_eq!(last_sent(&w, &codex), "carry on");
    assert_eq!(w.hosted.sent().len(), before + 1);
    assert!(w.hosted.sent().iter().all(|(_, t)| !t.contains("marks the spot") && !t.contains("keep in mind")), "{:?}", w.hosted.sent());
}

#[test]
fn a_compaction_stopped_or_failed_is_not_noted_compacted_and_a_real_one_is() {
    let w = World::new();
    let codex = started_as(&w, "codex");
    w.hub().session_command_line(&codex, "/compact Keep: the plan").unwrap();
    w.hosted_says(&codex, HostedEvent::Compacting { done: false });
    w.settle();
    assert!(compacting(&w, &codex));
    w.hosted_says(&codex, HostedEvent::CompactStopped);
    w.settle();
    let row = w.snapshot().session(&codex).clone();
    assert!(!compacting(&w, &codex), "its compacting is over: {row}");
    assert_eq!(row["compacted_ms"].as_u64().unwrap_or(0), 0, "but nothing was compacted: {row}");
    send_and_reply(&w, &codex, "next");
    assert_eq!(last_sent(&w, &codex), "next");
    // Failed: the same.
    w.hub().session_command_line(&codex, "/compact Keep: x").unwrap();
    w.hosted_says(&codex, HostedEvent::Compacting { done: false });
    w.hosted_says(&codex, HostedEvent::CompactFailed);
    w.settle();
    send_and_reply(&w, &codex, "again");
    assert_eq!(last_sent(&w, &codex), "again");
    // A real one: noted compacted (the field the checks above read is there and set).
    w.hub().session_command(&codex, "compact").unwrap();
    compacts(&w, &codex);
    let row = w.snapshot().session(&codex).clone();
    assert!(row["compacted_ms"].as_u64().is_some_and(|ms| ms > 0), "compacted: {row}");
}

#[test]
fn words_to_keep_never_reach_codex_whatever_compaction_follows() {
    let w = World::new();
    let codex = started_as(&w, "codex");
    // Asked, but no compaction came; later Codex compacts by itself mid-turn, its context full.
    w.hub().session_command_line(&codex, "/compact Keep: stale words").unwrap();
    w.hosted.mid_turn(&codex, true);
    compacts(&w, &codex);
    w.hosted.mid_turn(&codex, false);
    compacts(&w, &codex);
    send_and_reply(&w, &codex, "first");
    assert_eq!(last_sent(&w, &codex), "first", "Codex's own compaction is no answer to Cue's ask");
    // Compacted with words to keep, then its process ended before another message.
    w.hub().session_command_line(&codex, "/compact Keep: gone words").unwrap();
    compacts(&w, &codex);
    w.hosted_says(&codex, HostedEvent::Exited { code: Some(1), during_turn: false, last_words: String::new() });
    w.settle();
    w.send_to(&codex, "second");
    w.settle();
    assert!(w.hosted.sent().iter().all(|(_, t)| !t.contains("stale words") && !t.contains("gone words")), "{:?}", w.hosted.sent());
}

#[test]
fn a_second_compact_is_refused_while_one_is_asked_or_running() {
    let w = World::new();
    let codex = started_as(&w, "codex");
    w.hub().session_command_line(&codex, "/compact Keep: the plan").unwrap();
    let again = w.hub().session_command_line(&codex, "/compact Keep: other words").unwrap_err();
    assert!(again.contains("compacting already"), "{again}");
    w.hosted_says(&codex, HostedEvent::Compacting { done: false });
    w.settle();
    assert!(w.hub().session_command(&codex, "compact").unwrap_err().contains("compacting already"), "running");
    assert!(w.send_to(&codex, "/compact").to_string().contains("compacting already"));
    assert_eq!(asked(&w, &codex, "thread/compact/start").len(), 1, "one request only");
    w.hosted_says(&codex, HostedEvent::Compacting { done: true });
    w.settle();
    send_and_reply(&w, &codex, "go on");
    assert_eq!(last_sent(&w, &codex), "go on");
    assert!(w.hub().session_command(&codex, "compact").is_ok(), "done: another may be asked");
}

#[test]
fn a_compact_that_never_starts_stops_holding_messages() {
    let w = World::new();
    let codex = started_as(&w, "codex");
    w.hub().session_command_line(&codex, "/compact Keep: the plan").unwrap();
    w.advance(59_000);
    assert!(w.hosted.overdue().is_empty(), "still within its time");
    w.advance(2_000);
    assert_eq!(w.hosted.overdue(), vec![codex.clone()], "Codex stops holding what it held for it");
    // A compaction coming after all isn't taken for that one: its words never go.
    compacts(&w, &codex);
    send_and_reply(&w, &codex, "next");
    assert_eq!(last_sent(&w, &codex), "next");
    // One that starts in time is never overdue.
    w.hub().session_command_line(&codex, "/compact Keep: again").unwrap();
    w.hosted_says(&codex, HostedEvent::Compacting { done: false });
    w.settle();
    w.advance(120_000);
    assert_eq!(w.hosted.overdue().len(), 1);
    w.hosted_says(&codex, HostedEvent::Compacting { done: true });
    w.settle();
    send_and_reply(&w, &codex, "then");
    assert_eq!(last_sent(&w, &codex), "then");
}

#[test]
fn its_slash_menu_offers_the_codex_commands_cue_runs() {
    let w = World::new();
    let codex = started_as(&w, "codex");
    w.hosted.answers_control("model/list", Ok(json!({ "data": [{ "model": "test-model", "displayName": "Test model" }], "nextCursor": null })));
    let menu = crate::ipc::commands_of(w.hub(), &codex, false);
    let list = menu["list"].as_array().unwrap();
    let kind = |n: &str| list.iter().find(|c| c["name"] == n).map(|c| c["kind"].clone());
    for cue in ["compact", "model", "rename"] {
        assert_eq!(kind(cue), Some(json!("cue")), "/{cue}: {menu}");
    }
    for gone in ["fork", "quit"] {
        assert!(kind(gone).is_none(), "/{gone} is refused in a hosted Codex, so it isn't offered: {menu}");
    }
}

#[test]
fn a_picture_reaches_a_hosted_codex_as_a_picture_on_the_model_picked() {
    let w = World::new();
    let codex = started_as(&w, "codex");
    w.hosted.answers_control("model/list", Ok(json!({ "data": [{ "model": "test-model", "displayName": "Test model" }], "nextCursor": null })));
    w.send_to(&codex, "/model test-model");
    let png = w.home().join("shot.png");
    std::fs::write(&png, [0x89, b'P', b'N', b'G']).unwrap();
    let saved = vec![crate::uploads::Saved { path: png.to_string_lossy().into_owned(), mime: "image/png".into() }];
    w.hub().send_saved(&codex, "what's wrong here?", saved, false, crate::sessions::Said::You).unwrap();
    w.settle();
    assert_eq!(w.hosted.images(), vec![(codex.clone(), vec!["image/png".to_string()])]);
    assert_eq!(w.hosted.models().last(), Some(&(codex.clone(), "test-model".to_string())), "on the model picked with /model");
    assert!(w.hosted.sent().last().is_some_and(|(_, t)| t.starts_with("what's wrong here?") && t.contains("shot.png")), "its path stays in the words");
}

#[test]
fn rename_names_codexs_conversation_by_its_own_request() {
    let w = World::new();
    let codex = started_as(&w, "codex");
    w.settle();
    let before = asked(&w, &codex, "thread/name/set").len();
    let said = w.send_to(&codex, "/rename login fix").to_string();
    assert!(said.contains("not sent: Renamed"), "{said}");
    w.settle();
    assert_eq!(asked(&w, &codex, "thread/name/set")[before..], [named("login fix")]);
    assert_eq!(w.snapshot().session(&codex)["name"], "login fix");
    assert!(w.hosted.sent().iter().all(|(_, t)| !t.contains("/rename")), "never sent as a message");
    assert!(w.send_to(&codex, "/rename").to_string().contains("/rename <name>"));
    w.hosted_says(&codex, HostedEvent::Named { name: "from its app".into() });
    w.settle();
    assert_eq!(w.snapshot().session(&codex)["name"], "from its app", "Codex's own name for it, followed");
}

#[test]
fn renaming_a_resting_codex_keeps_the_name_and_codex_gets_it_when_it_starts_again() {
    let w = World::new();
    let codex = started_as(&w, "codex");
    w.settle();
    w.hosted.exits(&codex);
    w.settle();
    let launches = w.hosted.launched().len();
    let before = asked(&w, &codex, "thread/name/set").len();
    assert_eq!(w.hub().rename(&codex, "login fix"), Ok("Renamed · Codex gets it when it starts again".to_string()));
    assert_eq!(w.hosted.launched().len(), launches, "not started just to be named");
    let row = w.snapshot().session(&codex).clone();
    assert_eq!(row["name"], "login fix");
    assert!(row["rename_error"].as_str().unwrap_or_default().is_empty(), "no notice: nothing failed: {row}");
    w.send_to(&codex, "carry on");
    w.settle();
    assert_eq!(w.hosted.launched().len(), launches + 1);
    assert_eq!(asked(&w, &codex, "thread/name/set")[before..], [named("login fix")], "once its conversation is open");
}

#[test]
fn a_new_codex_and_a_fork_of_it_get_their_names_from_new() {
    let w = World::new();
    let codex = started_as(&w, "codex");
    w.settle();
    assert_eq!(asked(&w, &codex, "thread/name/set"), vec![named("trial")]);
    let opts = StartOpts { hosted: true, fork_of: codex.clone(), ..Default::default() };
    let r = start_session_with(w.hub(), "codex", &w.home().to_string_lossy(), "", "trial fork", &opts).unwrap();
    let fork = r["session_id"].as_str().unwrap().to_string();
    w.settle();
    let l = w.hosted.launched().pop().unwrap();
    assert!(matches!(&l.start, Start::Fork { from, .. } if *from == codex), "{:?}", l.start);
    assert_eq!(asked(&w, &fork, "thread/name/set"), vec![named("trial fork")]);
    assert_eq!(w.snapshot().session(&fork)["name"], "trial fork");
}
