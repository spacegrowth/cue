//! #2009: your yes to a delete, push or release, passed on by the lead before the item's session tried the step, lets
//! that step go ahead when it comes. The cause: Cue let through only what already waited (a held step, an open card) as
//! the lead's NOTE was read; a yes given first was dropped, so the delete tried afterwards was held, Away on, as if you'd
//! said nothing. Your yes is now kept on the item, used once by its holder's next step of that kind, Away on or off. Never
//! for another item's step, another kind of step, or a line with no words of yours behind it.

use super::desk::{desk, ends, holder, item, new_lead};
use super::desk_unstick::you_write;
use crate::testing::World;
use serde_json::json;

const RM: &str = "rm -rf Packages/App/.build";
const PUSH: &str = "git push origin main";

/// A Desk that asks before a push, a release and a delete, with item "Clear old builds" routed to its holder (and
/// "Notes page", routed to nobody): (holder, project, lead, the routed item, the other one). `away`: Away on.
fn desk_at_work(w: &World, away: bool) -> (String, String, String, String, String) {
    let (h, project) = holder(w);
    let l = new_lead(w, &project);
    w.hub().ask_before_set(&project, Some(&["main".into(), "release".into(), "data".into()])).unwrap();
    w.settle();
    ends(w, &l, "ITEM: task | Clear old builds | done when: they're gone\nROUTE: #new -> cue-teams | why: it made them\nITEM: task | Notes page | done when: it shows");
    w.advance(1000);
    let d = desk(w, &project);
    let (id, other) = (item(&d, "Clear old builds")["id"].as_str().unwrap().to_string(), item(&d, "Notes page")["id"].as_str().unwrap().to_string());
    if away {
        away_on(w, &project);
    }
    (h, project, l, id, other)
}

fn away_on(w: &World, project: &str) {
    w.hub().desk_away_set(project, &json!({ "on": true, "until": null, "budget": null, "rules": {} })).unwrap();
    w.settle();
}

/// What session `s`'s step `command` is told at once: "allow", "deny" (held), or "" (it waits on a card).
fn told(s: &crate::testing::agent::Agent<'_>, command: &str) -> String {
    s.guard_bash(command, "main").and_then(|a| a.told()).map(|t| t["behavior"].as_str().unwrap_or("").to_string()).unwrap_or_default()
}

fn steps(w: &World, project: &str, id: &str) -> Vec<String> {
    desk(w, project)["decisions"].as_array().unwrap().iter().filter(|d| d["item_id"] == id).map(|d| d["text"].as_str().unwrap_or("").to_string()).collect()
}

fn held(w: &World, project: &str) -> usize {
    desk(w, project)["held"].as_array().map_or(0, Vec::len)
}

/// The case on 26 Dec: you answer the lead's ASK about the delete "Yes, delete it", the lead passes it on in a NOTE
/// quoting you, you turn Away on, and only then does the session try the delete: it goes ahead, not held; once.
#[test]
fn your_yes_on_an_ask_lets_the_delete_tried_after_it_go_ahead_while_away() {
    let w = World::new();
    let (h, project, l, id, _) = desk_at_work(&w, false);
    ends(&w, &l, &format!("ASK: #{id} | May #{id} delete Packages/App/.build? | choices: Yes, delete it / No"));
    let card = w.snapshot().cards_of(&l).into_iter().find(|c| c["kind"] == "question").cloned().expect("asked");
    w.answer(card["id"].as_str().unwrap(), json!({ "behavior": "allow", "answers": { format!("May #{id} delete Packages/App/.build?"): "Yes, delete it" } }));
    w.settle();
    let to_lead = super::desk::sent_to(&w, &l).last().cloned().unwrap_or_default();
    assert!(to_lead.contains("Yes, delete it"), "{to_lead}");
    w.advance(1000);
    w.hosted_says(&l, crate::hosted::HostedEvent::Taken { text: to_lead });
    w.settle();
    ends(&w, &l, &format!("NOTE: #{id} | The user said “Yes, delete it”: go ahead with the delete."));
    w.advance(1000);
    w.settle();
    assert!(steps(&w, &project, &id).iter().any(|t| t.starts_with(&format!("#{id} may delete files on your word"))), "{:?}", steps(&w, &project, &id));
    away_on(&w, &project);

    let s = w.session(&h).in_folder(w.home());
    assert_eq!(told(&s, RM), "allow", "the delete goes ahead");
    assert_eq!(held(&w, &project), 0, "nothing under Waiting on you");
    assert!(steps(&w, &project, &id).iter().any(|t| t.starts_with(&format!("#{id}'s step to delete files went ahead on your word")) && t.contains(RM)), "{:?}", steps(&w, &project, &id));
    assert_eq!(told(&s, "rm -rf dist"), "allow", "the next folder's delete too: one yes, several commands");
    assert_eq!(told(&s, PUSH), "deny", "a push is no part of it: held");
}

/// The third time on 26 Dec: you said "Delete", and the lead's NOTE passing it on also put the Docker step off and named
/// the five folders, in quotes. Neither takes your yes back: the deletes go ahead.
#[test]
fn a_note_that_also_puts_another_step_off_still_passes_your_delete_on() {
    let w = World::new();
    let (h, project, l, id, _) = desk_at_work(&w, true);
    you_write(&w, &project, &l, "Delete");
    ends(&w, &l, &format!("NOTE: #{id} | The user said “Delete”. Go ahead and delete the five folders: “Packages/App/.build”, “dist”, “DerivedData”, “Caches”, “tmp”. The Docker step still waits for them."));
    w.advance(1000);
    w.settle();
    let s = w.session(&h).in_folder(w.home());
    assert_eq!(told(&s, RM), "allow", "{:?}", steps(&w, &project, &id));
    assert_eq!(told(&s, "rm -rf dist"), "allow");
    assert_eq!(held(&w, &project), 0);
}

/// A short "ok" typed in the lead's chat, passed on as a yes to the delete, Away off: no card for it.
#[test]
fn a_short_ok_passed_on_for_the_delete_lets_it_through_with_away_off() {
    let w = World::new();
    let (h, project, l, id, _) = desk_at_work(&w, false);
    you_write(&w, &project, &l, "ok");
    ends(&w, &l, &format!("NOTE: #{id} | The user said “ok” to the delete: go ahead."));
    w.advance(1000);
    w.settle();
    let s = w.session(&h).in_folder(w.home());
    assert_eq!(told(&s, RM), "allow", "no card for it");
    assert!(w.snapshot().cards_of(&h).iter().all(|c| c["kind"] != "permission"), "no Allow card");
}

/// Your yes kept for the delete is for that item's delete only: a push by its holder still asks, and so does a delete by
/// the holder of another item. A yes older than two hours is used up.
#[test]
fn a_kept_yes_is_for_its_items_step_of_that_kind_only() {
    let w = World::new();
    let (h, project, l, id, other) = desk_at_work(&w, true);
    // Kept on the item nobody holds: the holder of the other item gets nothing from it.
    you_write(&w, &project, &l, "Yes, delete it");
    ends(&w, &l, &format!("NOTE: #{other} | The user said “Yes, delete it”."));
    w.advance(1000);
    w.settle();
    let s = w.session(&h).in_folder(w.home());
    assert_eq!(told(&s, RM), "deny", "another item's yes: held");

    you_write(&w, &project, &l, "Yes, delete it");
    ends(&w, &l, &format!("NOTE: #{id} | The user said “Yes, delete it”."));
    w.advance(1000);
    w.settle();
    // That held one was answered by the yes (it waited already); a new one tried now isn't covered by a kept yes.
    assert_eq!(held(&w, &project), 0, "the held delete is allowed on your word, as before");
    assert_eq!(told(&s, PUSH), "deny", "a push is another kind: held");

    you_write(&w, &project, &l, "Yes, delete the old builds");
    ends(&w, &l, &format!("NOTE: #{id} | The user said “Yes, delete the old builds”."));
    assert!(steps(&w, &project, &id).iter().any(|t| t.starts_with(&format!("#{id} may delete files on your word"))), "kept: {:?}", steps(&w, &project, &id));
    w.advance(2 * 60 * 60_000 + 60_000);
    w.settle();
    assert_eq!(told(&s, "rm -rf dist"), "deny", "two hours on, it's held again");
}

/// No words of yours behind it: the lead's own NOTE keeps nothing; nor does a plain yes passed on with nothing naming
/// the step, or a line of the lead's that puts it off.
#[test]
fn no_yes_of_yours_keeps_nothing() {
    let cases: [(Option<&str>, &str); 3] = [(None, "go ahead with the delete"), (Some("ok"), "The user said “ok”."), (Some("yes, delete it"), "That's a delete, so it waits for the user.")];
    for (yours, note) in cases {
        let w = World::new();
        let (h, project, l, id, _) = desk_at_work(&w, true);
        if let Some(m) = yours {
            you_write(&w, &project, &l, m);
        }
        ends(&w, &l, &format!("NOTE: #{id} | {note}"));
        w.advance(1000);
        w.settle();
        let s = w.session(&h).in_folder(w.home());
        assert_eq!(told(&s, RM), "deny", "{note}: held");
        assert!(!steps(&w, &project, &id).iter().any(|t| t.contains("on your word")), "{note}: {:?}", steps(&w, &project, &id));
    }
}
