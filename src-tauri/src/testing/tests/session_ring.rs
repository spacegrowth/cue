//! A sound asked for in words in any session's own chat (#2182, hub/ring.rs): "when you're done" rides the turn-done
//! Tell me and follows the real end of the work; a moment you name is rung by the session's `RING:` line. Once, unless
//! every time; said once when it stops first; taken back by Undo or words; kept across a restart; never unasked.

use crate::testing::World;

/// The told-you-so notifications so far: (id, sound).
fn heard(w: &World) -> Vec<(String, String)> {
    w.settle();
    w.notes.asked_for()
}

fn ring_of(w: &World, sid: &str) -> Option<crate::sessions::ring::Ring> {
    w.hub().read(|st| st.sessions.ring(sid))
}

#[test]
fn when_youre_done_rings_once_at_the_turns_real_end_in_every_kind_of_session() {
    let w = World::new();
    for (sid, s) in [("cc", w.session("cc")), ("cx", w.session("cx").codex()), ("pi", w.session("pi").pi()), ("far", w.session("far").on_machine("box"))] {
        s.prompt("hello").stop("Hi.");
        let before = heard(&w).len();
        w.send_to(sid, "play a sound when you're done");
        assert!(w.hub().read(|st| st.sessions.get(sid).map(|s| s.watch_ms)).unwrap_or(0) > 0, "{sid}: the turn-done Tell me is on, its quiet line with Undo shows");
        s.stop("Built.");
        let now = heard(&w);
        assert_eq!(now.len(), before + 1, "{sid}: rang once");
        assert_eq!(now.last().unwrap().1, crate::notify::sounds::TADA);
        s.prompt("next").stop("Next done.");
        assert_eq!(heard(&w).len(), before + 1, "{sid}: asked once, rings once");
        assert_eq!(ring_of(&w, sid), None);
    }
}

#[test]
fn a_turn_that_ends_with_its_background_work_still_going_doesnt_ring_yet() {
    let w = World::new();
    let s = w.session("bg");
    s.prompt("run the suite");
    w.send_to("bg", "ring me when you're done");
    w.hub().write(|st| st.sessions.set_background("bg", 1));
    // Its turn's end as Cue sees it with a command still running in the background.
    w.hub().write(|st| assert!(!st.sessions.take_watch("bg"), "its tests still run: not done"));
    w.hub().write(|st| st.sessions.set_background("bg", 0));
    s.stop("Suite passed.");
    assert_eq!(heard(&w).len(), 1, "rang once its work was over");
}

#[test]
fn every_time_rings_at_each_end() {
    let w = World::new();
    let s = w.session("ev");
    s.prompt("go");
    w.send_to("ev", "ring every time you're done");
    s.stop("One.");
    s.prompt("again").stop("Two.");
    assert_eq!(heard(&w).len(), 2);
    assert!(ring_of(&w, "ev").is_some_and(|r| r.every));
}

#[test]
fn a_moment_you_name_is_rung_by_the_sessions_own_line_once() {
    let w = World::new();
    let s = w.session("mo");
    s.prompt("fix the tests");
    w.send_to("mo", "ring when the tests pass");
    assert_eq!(ring_of(&w, "mo").map(|r| r.moment), Some("the tests pass".into()));
    s.stop("All green.\nRING: the tests pass");
    let h = heard(&w);
    assert_eq!(h.len(), 1);
    assert!(h[0].0.starts_with("ring:mo:"), "{h:?}");
    s.prompt("more").stop("Still green.\nRING: the tests pass");
    assert_eq!(heard(&w).len(), 1, "once");
    let c = w.session("cx2").codex();
    c.prompt("push it");
    w.send_to("cx2", "play a sound when it's pushed");
    c.stop("Pushed.\nRING: pushed");
    assert_eq!(heard(&w).len(), 2, "a Codex session the same");
}

#[test]
fn a_session_never_rings_unasked_and_an_ordinary_sentence_sets_nothing() {
    let w = World::new();
    let s = w.session("un");
    s.prompt("go");
    w.send_to("un", "make the app play a sound when the export is finished");
    assert_eq!(ring_of(&w, "un"), None);
    s.stop("Added.\nRING: export finished");
    assert!(heard(&w).is_empty());
}

#[test]
fn stopping_or_asking_before_the_moment_is_said_once() {
    let w = World::new();
    let s = w.session("st");
    s.prompt("ship it");
    w.send_to("st", "ring when it's pushed");
    s.stop("Tests pass. Should I push to main?");
    let h = heard(&w);
    assert_eq!(h.len(), 1);
    assert!(h[0].0.starts_with("ring-before:st:") && h[0].1 == crate::notify::sounds::DOORBELL, "{h:?}");
    s.prompt("yes").stop("Waiting on CI.");
    assert_eq!(heard(&w).len(), 1, "said once");
    s.prompt("go on").stop("Pushed.\nRING: pushed");
    assert_eq!(heard(&w).len(), 2, "and still rings when it comes");
}

#[test]
fn undo_or_words_take_it_back() {
    let w = World::new();
    let s = w.session("ud");
    s.prompt("go");
    w.send_to("ud", "ring when the build is green");
    w.hub().set_watch("ud", false);
    assert_eq!(ring_of(&w, "ud"), None, "Undo");
    w.send_to("ud", "play a sound when you're done");
    w.send_to("ud", "never mind the sound");
    assert_eq!((ring_of(&w, "ud"), w.hub().read(|st| st.sessions.get("ud").map(|s| s.watch_ms))), (None, Some(0)));
    s.stop("Done.\nRING: build is green");
    assert!(heard(&w).is_empty());
}

#[test]
fn it_holds_across_a_restart_of_cue() {
    let mut w = World::new();
    w.session("rs").prompt("go");
    w.send_to("rs", "ring when the tests pass");
    w.relaunch();
    assert_eq!(ring_of(&w, "rs").map(|r| r.moment), Some("the tests pass".into()));
    w.session("rs").stop("RING: tests pass");
    assert_eq!(heard(&w).len(), 1);
}

#[test]
fn a_desk_leads_words_are_its_own_tell_me_never_a_ring_of_its_session() {
    let w = World::new();
    let (_h, project) = super::desk::holder(&w);
    let l = super::desk::new_lead(&w, &project);
    super::desk_unstick::you_write(&w, &project, &l, "play a sound when you're done");
    assert_eq!(ring_of(&w, &l), None, "asked of the lead, the Desk's own Tell me has it, as before");
}

#[test]
fn every_time_rings_in_a_turn_where_the_moment_came_and_says_nothing_about_stopping() {
    let w = World::new();
    let s = w.session("ea");
    s.prompt("go");
    w.send_to("ea", "ring each time a test fails");
    s.stop("One failed.\nRING: a test fails");
    let h = heard(&w);
    assert_eq!(h.len(), 1, "rang, and nothing about stopping: {h:?}");
    assert!(h[0].0.starts_with("ring:ea:"), "{h:?}");
    // A turn that ends without the moment: said once, as for a ring asked once; it stays set.
    s.prompt("again").stop("All passed.");
    let h = heard(&w);
    assert_eq!(h.len(), 2, "{h:?}");
    assert!(h[1].0.starts_with("ring-before:ea:"), "{h:?}");
    s.prompt("more").stop("Still all passed.");
    assert_eq!(heard(&w).len(), 2, "said once");
    s.prompt("last").stop("One failed.\nRING: a test fails");
    let h = heard(&w);
    assert_eq!(h.len(), 3, "and it rings again when it comes: {h:?}");
    assert!(h[2].0.starts_with("ring:ea:"), "{h:?}");
    assert!(ring_of(&w, "ea").is_some_and(|r| r.every));
}
