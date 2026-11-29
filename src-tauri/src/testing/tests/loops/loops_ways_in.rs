//! The ways into a loop agree (docs/loops-review.md §5 A): a chat's loop card starts its loop in that same chat, the
//! chat its lead, as "Make this a loop" does, and a new session only where the chat can't lead it; and every way in
//! (New loop's form, Make this a loop, the chat's card) starts from one set of limits, 5 rounds, 45 minutes, $10.

use super::loops_more::repo;
use crate::db;
use crate::hosted::HostedEvent;
use crate::testing::{Transcript, World};
use serde_json::{json, Value};

/// A hosted Claude chat in `dir` that ran a test and edited a file: its session id.
fn chat(w: &World, dir: &str) -> String {
    let opts = crate::ipc::StartOpts { hosted: true, perm: "auto".into(), ..Default::default() };
    let r = crate::ipc::start_session_with(w.hub(), "claude", dir, "Fix the date parser so the suite passes", "dates", &opts).unwrap();
    let sid = r["session_id"].as_str().unwrap().to_string();
    w.hosted_says(&sid, HostedEvent::Taken { text: "Fix the date parser so the suite passes".into() });
    let log = w.hub().session_origin(&sid).unwrap().transcript_path;
    Transcript::at(&log).prompt("Fix the date parser so the suite passes").tool_use("t1", "Bash", json!({ "command": "cargo test --lib dates" }));
    sid
}

/// What a lead writes in its ```cue-loop block for a loop in `folder`, with no setup and no limits said.
fn card(folder: &str) -> Value {
    json!({ "name": "date fixes", "goal": "Fix the date parser", "done_when": "the suite passes", "project": "proj", "folder": folder, "check": "true" })
}

#[test]
fn a_chats_loop_card_starts_its_loop_in_that_chat_with_the_chat_as_its_lead() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let sid = chat(&w, &dir);
    let run = w.hub().loop_start_draft(&sid, &card(&dir), false).unwrap().run;
    // No new session: the chat is the loop's lead, and round 1 goes to it.
    assert_eq!(run.session_id, sid);
    assert_eq!(w.hosted.launched().len(), 1, "only the chat itself was ever started");
    let (to, text) = w.hosted.sent().last().cloned().unwrap();
    assert!(to == sid && text.contains("This is a loop Cue runs"), "{to}: {text}");
    // Saved as Make this a loop saves one: its session is the chat.
    let saved = db::loops().into_iter().find(|l| l.id == run.loop_id).unwrap();
    assert_eq!(saved.session_id.as_deref(), Some(sid.as_str()));
}

#[test]
fn a_chats_loop_card_gets_its_own_session_only_where_the_chat_cant_lead_it() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let other = repo(&w, "elsewhere", "feature");
    let sid = chat(&w, &dir);
    // A loop in another folder (as a draft that makes its own worktree): the chat works in its own, so a new session.
    let away = w.hub().loop_start_draft(&sid, &card(&other), false).unwrap().run;
    assert_ne!(away.session_id, sid);
    assert_eq!((w.hosted.launched().len(), w.hosted.launched()[1].cwd.as_str()), (2, other.as_str()));
    assert_eq!(db::loops().into_iter().find(|l| l.id == away.loop_id).unwrap().session_id, None);
    // In its folder, the chat leads it; a second card while that loop runs gets its own session.
    let here = w.hub().loop_start_draft(&sid, &card(&dir), false).unwrap().run;
    assert_eq!(here.session_id, sid);
    let busy = w.hub().loop_start_draft(&sid, &card(&dir), false).unwrap().run;
    assert_ne!(busy.session_id, sid);
    assert_eq!(w.hosted.launched().len(), 3);
}

#[test]
fn a_chats_loop_card_gets_its_own_session_while_the_chats_loop_waits_on_a_question_for_you() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let sid = chat(&w, &dir);
    let first = w.hub().loop_start_draft(&sid, &card(&dir), false).unwrap().run;
    assert_eq!(first.session_id, sid);
    for kind in ["decide", "check", "ask"] {
        // Stopped on a question for you: its answer goes on in this chat, so a second loop isn't put in it.
        db::update_run(&first.id, |r| {
            r.status = "stopped".into();
            r.stop = kind.into();
        });
        let launched = w.hosted.launched().len();
        let next = w.hub().loop_start_draft(&sid, &card(&dir), false).unwrap().run;
        assert_ne!(next.session_id, sid, "{kind}");
        assert_eq!(w.hosted.launched().len(), launched + 1, "{kind}");
        db::update_run(&next.id, |r| r.status = "discarded".into());
    }
}

#[test]
fn a_chats_loop_card_gets_its_own_session_from_a_chat_on_a_machine_or_one_that_isnt_claude() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let folder = std::path::Path::new(&dir);
    w.session("far").claude().hosted().in_folder(folder).on_machine("box").started();
    w.session("cx").codex().hosted().in_folder(folder).started();
    for sid in ["far", "cx"] {
        let launched = w.hosted.launched().len();
        let run = w.hub().loop_start_draft(sid, &card(&dir), false).unwrap().run;
        assert_ne!(run.session_id, sid, "{sid}");
        assert_eq!(w.hosted.launched().len(), launched + 1, "{sid}");
        assert_eq!(w.hosted.launched().last().unwrap().cwd, dir, "{sid}");
        assert_eq!(db::loops().into_iter().find(|l| l.id == run.loop_id).unwrap().session_id, None, "{sid}");
    }
}

#[test]
fn every_way_into_a_loop_starts_with_5_rounds_45_minutes_and_10_dollars_and_a_template_keeps_its_own() {
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let sid = chat(&w, &dir);
    let limits = |l: &db::Loop| (l.max_rounds, l.more.time_min, l.more.spend_usd);
    let want = (db::DEFAULT_ROUNDS, db::DEFAULT_TIME_MIN, db::DEFAULT_SPEND_USD);
    assert_eq!(want, (5, 45, 10.0));
    // Make this a loop.
    assert_eq!(limits(&w.hub().loop_draft(&sid).unwrap()), want);
    // A chat's card that says no limits.
    let run = w.hub().loop_start_draft(&sid, &card(&dir), false).unwrap().run;
    assert_eq!(limits(&db::loops().into_iter().find(|l| l.id == run.loop_id).unwrap()), want);
    // New loop's form: the window's own three are the same numbers.
    let js = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../ui/loops/core.js")).unwrap();
    let line = js.lines().find(|l| l.starts_with("const LP_ROUNDS")).expect("the form's defaults");
    assert!(line.contains(&format!("LP_ROUNDS = {}, LP_TIME = {}, LP_SPEND = {},", want.0, want.1, want.2)), "{line}");
    // Templates fill in their own.
    let fix = db::templates().into_iter().find(|t| t.more.template == "Fix until green").unwrap();
    assert_eq!(limits(&fix), (3, 30, 6.0));
}
