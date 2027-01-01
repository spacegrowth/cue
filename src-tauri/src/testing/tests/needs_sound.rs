//! The sound when a session needs you (hub/needs_sound.rs, #2010), on the World's Notification Center (`FakeNotes`):
//! off till switched on; then once for each permission prompt, question and Desk lead's ASK, wherever the session runs;
//! never for one you're reading, one from before a relaunch, or a turn that only finished.

use super::desk::{ends, new_lead};
use super::desk_commit::routed_with;
use super::desk_unstick::you_write;
use crate::testing::World;
use serde_json::json;

fn on() -> World {
    let w = World::new();
    crate::config::set("notify.needs_sound", json!(true)).unwrap();
    w
}

/// How many times it has rung.
fn rings(w: &World) -> usize {
    w.settle();
    w.notes.rang().len()
}

#[test]
fn it_is_off_until_you_switch_it_on_and_then_rings_only_for_what_comes_after() {
    let w = World::new();
    assert_eq!(crate::config::effective()["notify"]["needs_sound"], false);
    w.session("a").prompt("clean").ask_bash("rm -rf build");
    w.session("b").prompt("plan").stop("Which one do you want?");
    assert_eq!(rings(&w), 0, "off");
    crate::config::set("notify.needs_sound", json!(true)).unwrap();
    w.session("c").prompt("hello").stop("Hi.");
    assert_eq!(rings(&w), 0, "what waited already doesn't ring late");
    let ask = w.session("d").prompt("clean").ask_bash("make clean");
    assert_eq!((rings(&w), w.notes.rang()), (1, vec![vec![ask.id.clone()]]));
}

#[test]
fn each_prompt_and_question_rings_once_wherever_it_runs() {
    let w = on();
    let ask = w.session("p").prompt("clean").ask_bash("rm -rf build");
    assert_eq!(rings(&w), 1, "a permission");
    w.session("other").prompt("go").stop("Done.");
    w.tick(false);
    assert_eq!(rings(&w), 1, "not again by the draws after, nor for a finished turn");
    w.answer(&ask.id, json!({"behavior": "allow"}));
    assert_eq!(rings(&w), 1);
    w.session("p").ask_bash("rm -rf dist");
    assert_eq!(rings(&w), 2, "its next prompt");
    w.session("q").prompt("plan it").ask_question("Which database?", &["Postgres", "SQLite"]);
    assert_eq!(rings(&w), 3, "a question");
    w.session("t").prompt("fetch").terminal_ask("Claude needs your permission to use Bash");
    assert_eq!(rings(&w), 4, "a prompt in its terminal");
    w.session("e").prompt("tidy").stop("Two ways to do it.\nShall I take the first?");
    assert_eq!(rings(&w), 5, "a turn that ends asking you");
    w.session("far").on_machine("box").prompt("clean").ask_bash("rm -rf build");
    assert_eq!(rings(&w), 6, "on another machine");
}

/// The same turn ending twice (a Stop hook sent it back, and it said the same again) asks once.
#[test]
fn a_question_whose_turn_ends_twice_rings_once() {
    let w = on();
    let s = w.session("twice");
    s.prompt("tidy").stop("Shall I go on?");
    assert_eq!(rings(&w), 1);
    s.stop("Shall I go on?");
    assert_eq!(rings(&w), 1);
}

#[test]
fn a_chat_you_are_reading_never_rings_not_even_once_you_leave_it() {
    let w = on();
    crate::notify::reading("mini-2010", Some("seen-2010".into()));
    w.session("seen-2010").prompt("clean").ask_bash("make");
    assert_eq!(rings(&w), 0, "you're looking at it");
    crate::notify::reading("mini-2010", None);
    w.session("other").prompt("go").stop("Done.");
    assert_eq!(rings(&w), 0, "you saw it");
}

/// "Permission prompts" switched off silences those; a question still rings. A session put off for later doesn't.
#[test]
fn it_keeps_to_your_other_settings() {
    let w = on();
    crate::config::set("notify.decisions", json!(false)).unwrap();
    w.session("p").prompt("clean").ask_bash("rm -rf build");
    assert_eq!(rings(&w), 0);
    w.session("q").prompt("plan it").ask_question("Which database?", &["Postgres", "SQLite"]);
    assert_eq!(rings(&w), 1);
    w.session("l").prompt("tidy").stop("Done.");
    w.hub().set_later("l", true);
    w.session("l").stop("One more thing: shall I push it?");
    assert_eq!(rings(&w), 1);
}

#[test]
fn a_relaunch_doesnt_ring_again_for_what_waited() {
    let mut w = on();
    w.session("e").prompt("tidy").stop("Shall I take the first?");
    assert_eq!(rings(&w), 1);
    w.relaunch();
    w.session("other").prompt("go").stop("Done.");
    assert_eq!(rings(&w), 1);
}

/// On a Desk: a holder's question and the lead's ASK ring; while you're Away the lead settles the holder's.
#[test]
fn a_desk_leads_ask_and_a_holders_question_ring() {
    let w = on();
    let (_, project, id, h) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let before = rings(&w);
    ends(&w, &h, "Both work.\nWhich one: A or B?");
    let it = super::desk::desk(&w, &project)["items"].as_array().unwrap().iter().find(|i| i["id"] == id).cloned().unwrap();
    assert_eq!(it["pick_held"], true, "held: {it}");
    assert_eq!(rings(&w), before, "a pick of bare options is held back, quiet (#2149)");
    w.advance(1000);
    // Its next turn sends it on (asked once), here with what each option is.
    ends(&w, &h, "Which header the list gets.\nA: compact rows\nB: a strip across the top\nWhich one: A or B?");
    assert_eq!(rings(&w), before + 1, "released: its holder's question rings");
    let l = new_lead(&w, &project);
    you_write(&w, &project, &l, "what's open?");
    ends(&w, &l, "Nothing yet.");
    let before = rings(&w);
    ends(&w, &l, "ASK: Which header? | choices: A — compact rows / B — a strip / C — a calm list");
    assert_eq!(rings(&w), before + 1, "the lead's ASK, once");
    w.hub().desk_away_set(&project, &json!({ "on": true })).unwrap();
    let before = rings(&w);
    w.advance(1000);
    ends(&w, &h, "Fine.\nShall I use the small one?");
    assert_eq!(rings(&w), before, "Away: the lead's to settle");
}
