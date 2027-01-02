//! What you answer while the Desk is paused, its session then handed off to a fresh one before the Desk resumes
//! (#2195, the long test's fault 6: file, ask, stop, answer, hands-off, go, wait 15): it's kept, and goes once, to
//! the session that took over, as the Desk resumes. Never to the one handed off, never twice.

use super::rig::{Day, Setup};
use base64::Engine;

fn pause(d: &Day, on: bool) {
    assert!(d.w.hub().desk_pause_set(&d.project, on, ("You", ""), "").unwrap(), "{}: the Desk was already so", d.s.name);
    d.w.settle();
}

/// `id`'s holder asks you something as its turn ends, and waits on you.
fn asks(d: &Day, id: &str) {
    d.holder_says(id, "I found it.\n\nShould the header stay on small screens too?");
    d.is(id, "needs_you", "its question waits on you");
}

/// `id`'s session writes its hand-off note as Cue asks and goes on in a fresh one, the Desk still paused: the fresh
/// one holds the item. Its id.
fn hands_off(d: &Day, id: &str) -> String {
    let old = d.holder(id);
    let at = d.w.hub().session_origin(&old).unwrap();
    crate::ipc::handoff_cue_now(d.w.hub(), &old).unwrap();
    d.says(&old, "The note is in HANDOFF.md.");
    crate::db::handoff_noted(&old, crate::ipc::CUE_HANDOFF, &format!("{}/HANDOFF.md", at.cwd), crate::model::now_ms() + 1, true);
    let r = crate::ipc::handoff_continue_now(d.w.hub(), &old).unwrap();
    let new = r["session_id"].as_str().unwrap().to_string();
    d.w.settle();
    assert_eq!(d.holder(id), new, "{}: the fresh session has it: {}", d.s.name, d.it(id));
    new
}

/// How many messages to `sid` carry `words`.
fn got(d: &Day, sid: &str, words: &str) -> usize {
    d.sent(sid).iter().filter(|t| t.contains(words)).count()
}

/// Fault 6: your answer on a paused Desk reaches the session that took over, once, as the Desk resumes.
#[test]
fn an_answer_on_a_paused_desk_goes_to_the_session_that_took_over() {
    let d = Day::start(Setup::alone("Answered, then handed off, while paused"));
    let id = d.files("Header jumps", None);
    let old = d.holder(&id);
    asks(&d, &id);
    pause(&d, true);
    d.act(&id, "note", "Yes, on small screens too");
    let new = hands_off(&d, &id);
    assert_eq!(got(&d, &new, "Yes, on small screens too"), 0, "{}: held till the Desk resumes", d.s.name);
    pause(&d, false);
    d.ticks(15);
    assert_eq!(got(&d, &new, "Yes, on small screens too"), 1, "{}: your answer reached the one that took over, once: {:?}", d.s.name, d.sent(&new));
    assert_eq!(got(&d, &old, "Yes, on small screens too"), 0, "{}: never to the one handed off", d.s.name);
    d.takes(&new);
    d.is(&id, "working", "at work once the Desk resumed");
}

/// Two answers, the second with a picture: each goes once to the one that took over, the picture as a picture.
#[test]
fn several_answers_and_a_picture_on_a_paused_desk_go_to_the_session_that_took_over() {
    let d = Day::start(Setup::alone("Answers and a picture, then handed off, while paused"));
    let id = d.files("Header jumps", None);
    let old = d.holder(&id);
    asks(&d, &id);
    pause(&d, true);
    d.act(&id, "note", "Yes, on small screens too");
    let png = crate::model::Upload { name: "top.png".into(), mime: "image/png".into(), data: format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(b"not really a png")) };
    let pic = crate::uploads::save(&[png]).unwrap().remove(0).path;
    d.act(&id, "note", &format!("Like this one{}`{pic}`", crate::desk::YOUR_PICTURES));
    let new = hands_off(&d, &id);
    pause(&d, false);
    d.ticks(15);
    for words in ["Yes, on small screens too", "Like this one"] {
        assert_eq!(got(&d, &new, words), 1, "{}: {words:?} reached the one that took over, once: {:?}", d.s.name, d.sent(&new));
        assert_eq!(got(&d, &old, words), 0, "{}: {words:?} never to the one handed off", d.s.name);
    }
    // In its chat: your words with the picture as a picture, as the item's page sent it.
    let thread = d.w.snapshot().session(&new)["thread"].clone();
    let mine = thread.as_array().unwrap().iter().find(|e| e["role"] == "you" && e["text"].as_str().unwrap_or("").contains("Like this one")).cloned();
    assert_eq!(mine.as_ref().map(|m| m["images"].clone()), Some(serde_json::json!([pic])), "{}: the picture went with it, as a picture: {thread}", d.s.name);
}

/// Cue restarts while the Desk is paused, after the hand-off: the answer is still kept, and goes once, to the one
/// that took over.
#[test]
fn an_answer_on_a_paused_desk_survives_a_restart_and_goes_to_the_session_that_took_over() {
    let mut d = Day::start(Setup::alone("Answered, handed off, restarted, while paused"));
    let id = d.files("Header jumps", None);
    let old = d.holder(&id);
    asks(&d, &id);
    pause(&d, true);
    d.act(&id, "note", "Yes, on small screens too");
    let new = hands_off(&d, &id);
    d.restart();
    assert_eq!(d.holder(&id), new, "{}: still the fresh one's after the restart", d.s.name);
    pause(&d, false);
    d.ticks(15);
    assert_eq!(got(&d, &new, "Yes, on small screens too"), 1, "{}: your answer reached the one that took over, once: {:?}", d.s.name, d.sent(&new));
    assert_eq!(got(&d, &old, "Yes, on small screens too"), 0, "{}: never to the one handed off", d.s.name);
}
