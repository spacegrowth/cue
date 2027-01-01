//! #2176: an item sent back with every copy in use. Its session gets your words once, at once, told to change nothing
//! till its copy is ready; the copy's message says where to work, without your words again. Words that never reached
//! that session go whole with the copy (desk/hub/landing/back_words.rs).

use super::desk::{desk, item, sent_to};
use crate::testing::World;
use serde_json::{json, Value};

const WORDS: &str = "It still jumps on a slow page";
const WAIT: &str = "Don't change any files until Cue sends you where its copy is";

/// An item to check with no copy left, every copy of its repository in use: (project, id, holder, main checkout).
fn all_in_use(w: &World) -> (String, String, String, String) {
    let (_, project, id) = super::desk_commit::ready(w);
    let h = w.hub().read(|st| st.desk.item(&id).unwrap().holder.clone()).unwrap().sid;
    let top = super::desk_unstick::top(w);
    w.hub().desk_hold_copies(&top, &[1, 2, 3]);
    (project, id, h, top)
}

fn header(w: &World, project: &str) -> Value {
    item(&desk(w, project), "Header jumps").clone()
}

fn waits(w: &World, project: &str) {
    let it = header(w, project);
    assert_eq!((it["state"].as_str(), it["tree_wait"].as_bool()), (Some("queued"), Some(true)), "waits for a copy: {it}");
}

/// What `h` was sent that has `has` in it.
fn with(w: &World, h: &str, has: &str) -> Vec<String> {
    sent_to(w, h).into_iter().filter(|t| t.contains(has)).collect()
}

/// Its copy came: at work there, told where once, with nothing of it left waiting.
fn has_its_copy(w: &World, project: &str, h: &str) -> String {
    let it = header(w, project);
    assert_eq!((it["state"].as_str(), it["tree"]["slot"].as_u64()), (Some("working"), Some(2)), "{it}");
    assert!(it["back_waiting"].is_null(), "{it}");
    let told = with(w, h, it["tree"]["path"].as_str().unwrap());
    assert_eq!(told.len(), 1, "told where its copy is once: {:?}", sent_to(w, h));
    told[0].clone()
}

#[test]
fn your_words_go_once_at_once_and_nothing_is_changed_before_its_copy() {
    let w = World::new();
    let (project, id, h, top) = all_in_use(&w);
    w.hub().desk_item_act(&id, "send_back", WORDS).unwrap();
    w.settle();
    waits(&w, &project);
    let now = with(&w, &h, WORDS);
    assert!(now.len() == 1 && now[0].contains(WAIT), "your words, told to wait: {now:?}");
    let edit = || json!({ "file_path": format!("{top}/a.txt") });
    assert!(w.session(&h).in_folder(top.as_ref()).guard_tool("Edit", edit()).is_some(), "no change before its copy");
    w.hub().desk_let_go_copy(&top, 2);
    w.settle();
    let told = has_its_copy(&w, &project, &h);
    assert!(told.contains("You have the user's words on it already"), "pointed to them: {told}");
    assert_eq!(with(&w, &h, WORDS).len(), 1, "once: {:?}", sent_to(&w, &h));
}

#[test]
fn a_picture_with_your_words_goes_once() {
    let w = World::new();
    let (project, id, h, top) = all_in_use(&w);
    let png = w.home().join("shot.png");
    std::fs::write(&png, [0x89, b'P', b'N', b'G']).unwrap();
    w.hub().desk_item_act(&id, "send_back", &format!("{WORDS}{}`{}`", crate::desk::YOUR_PICTURES, png.display())).unwrap();
    w.settle();
    waits(&w, &project);
    w.hub().desk_let_go_copy(&top, 2);
    w.settle();
    has_its_copy(&w, &project, &h);
    assert_eq!(with(&w, &h, WORDS).len(), 1, "{:?}", sent_to(&w, &h));
    assert_eq!(with(&w, &h, "shot.png").len(), 1, "{:?}", sent_to(&w, &h));
}

#[test]
fn cue_restarted_while_it_waits_your_words_arent_sent_again() {
    let mut w = World::new();
    let (project, id, h, top) = all_in_use(&w);
    w.hub().desk_item_act(&id, "send_back", WORDS).unwrap();
    w.settle();
    w.relaunch();
    // (The stand-in items holding the copies aren't saved: held again.)
    w.hub().desk_hold_copies(&top, &[1, 2, 3]);
    waits(&w, &project);
    w.hub().desk_let_go_copy(&top, 2);
    w.settle();
    has_its_copy(&w, &project, &h);
    assert_eq!(with(&w, &h, WORDS).len(), 1, "{:?}", sent_to(&w, &h));
}

#[test]
fn sent_back_on_a_paused_desk_your_words_go_once_as_it_resumes_told_to_wait() {
    let w = World::new();
    let (project, id, h, top) = all_in_use(&w);
    w.hub().desk_pause_set(&project, true, ("You", ""), "").unwrap();
    w.settle();
    w.hub().desk_item_act(&id, "send_back", WORDS).unwrap();
    w.settle();
    assert!(with(&w, &h, WORDS).is_empty(), "nothing while paused: {} {:?}", header(&w, &project), desk(&w, &project)["decisions"]);
    w.hub().desk_pause_set(&project, false, ("You", ""), "").unwrap();
    w.settle();
    waits(&w, &project);
    let now = with(&w, &h, WORDS);
    assert!(now.len() == 1 && now[0].contains(WAIT), "your words, told to wait: {now:?}");
    w.hub().desk_let_go_copy(&top, 2);
    w.settle();
    has_its_copy(&w, &project, &h);
    assert_eq!(with(&w, &h, WORDS).len(), 1, "{:?}", sent_to(&w, &h));
}

#[test]
fn a_copy_that_frees_while_the_desk_is_paused_is_told_after_your_words_as_it_resumes() {
    let w = World::new();
    let (project, id, h, top) = all_in_use(&w);
    w.hub().desk_pause_set(&project, true, ("You", ""), "").unwrap();
    w.settle();
    w.hub().desk_item_act(&id, "send_back", WORDS).unwrap();
    w.settle();
    let before = sent_to(&w, &h).len();
    w.hub().desk_let_go_copy(&top, 2);
    w.settle();
    assert_eq!(sent_to(&w, &h).len(), before, "nothing while paused: {:?}", sent_to(&w, &h));
    w.hub().desk_pause_set(&project, false, ("You", ""), "").unwrap();
    w.settle();
    has_its_copy(&w, &project, &h);
    let now = with(&w, &h, WORDS);
    assert!(now.len() == 1 && !now[0].contains(WAIT), "once, its copy there already: {now:?}");
}

#[test]
fn your_words_that_never_reached_it_go_whole_with_its_copy_and_are_said_as_sent() {
    let w = World::new();
    let (project, id, h, top) = all_in_use(&w);
    // Its session gone, and it won't start again till later.
    w.hosted.exits(&h);
    w.settle();
    w.hosted.refuse("it won't start");
    w.hub().desk_item_act(&id, "send_back", WORDS).unwrap();
    w.settle();
    let step = || desk(&w, &project)["decisions"].as_array().unwrap().iter().find(|d| d["item_id"] == id.as_str() && d["text"] == WORDS).cloned().unwrap();
    assert!(step()["delivery"]["went"].as_str().unwrap().starts_with("failed"), "{}", step());
    w.hosted.accept();
    w.hub().desk_let_go_copy(&top, 2);
    w.settle();
    let now: Vec<String> = with(&w, &h, WORDS);
    assert!(now.last().is_some_and(|t| t.contains("isn't done") && !t.contains(WAIT)), "whole, nothing to wait for: {now:?}");
    assert_eq!(step()["delivery"]["went"], "sent", "no Send again left on it: {}", step());
}

/// Another session took it while it waited: that one has only its brief, so your words go to it whole.
#[test]
fn another_session_that_gets_it_reads_your_words() {
    let w = World::new();
    let (project, id, _, top) = all_in_use(&w);
    w.hub().desk_item_act(&id, "send_back", WORDS).unwrap();
    w.settle();
    let other = super::desk::second(&w, "cue-two");
    w.hub().write(|st| {
        let holder = crate::desk::hub::core::desk::holder_of(st, &other);
        st.desk.item_mut(&id).unwrap().holder = holder;
    });
    w.hub().desk_let_go_copy(&top, 2);
    w.settle();
    assert_eq!(header(&w, &project)["state"], "working");
    assert_eq!(with(&w, &other, WORDS).len(), 1, "{:?}", sent_to(&w, &other));
}

/// A session on another machine works in a folder there, whatever copies are in use here: your words go once.
#[test]
fn a_session_on_another_machine_gets_your_words_once() {
    let w = World::new();
    let ((dir, _, there, project, id, h), _ssh) = super::desk_remote::routed_there(&w);
    super::desk_remote::works_there(&there, &id, "a.txt", "a\n", "first go");
    super::desk_commit::ends(&w, &h, &super::desk_remote::done_there(&there, &id));
    w.advance(1000);
    assert_eq!(header(&w, &project)["state"], "to_check", "{}", header(&w, &project));
    let top = dir.canonicalize().unwrap().to_string_lossy().to_string();
    w.hub().desk_hold_copies(&top, &[1, 2, 3]);
    w.hub().desk_item_act(&id, "send_back", WORDS).unwrap();
    w.settle();
    w.advance(1000);
    w.hub().desk_let_go_copy(&top, 2);
    w.hub().desk_tick_now();
    w.settle();
    assert_eq!(header(&w, &project)["state"], "working");
    let now = with(&w, &h, WORDS);
    assert_eq!(now.len(), 1, "{now:?}");
}
