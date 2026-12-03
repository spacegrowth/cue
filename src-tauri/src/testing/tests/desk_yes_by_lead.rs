//! Your yes said to the Desk's lead counts as your Allow (#1293, desk/hub/away/yes_by_lead.rs): an item's held
//! release goes ahead when the lead passes your "ok, release it" on to that item, on its card and under Waiting on
//! you alike; a lead line with no yes of yours lets nothing through.

use super::desk::{desk, ends, holder, item, new_lead};
use super::desk_unstick::you_write;
use crate::testing::World;
use serde_json::json;

const RELEASE: &str = "scripts/release.sh 0.2.0 \"notes\"";

/// A holder at work on an item of a Desk that asks before a release: (holder, project, lead, item).
fn at_work(w: &World) -> (String, String, String, String) {
    at_work_on(w, "Release 0.2.0")
}

/// The same, on an item titled `title`.
fn at_work_on(w: &World, title: &str) -> (String, String, String, String) {
    let (h, project) = holder(w);
    let l = new_lead(w, &project);
    w.hub().ask_before_set(&project, Some(&["main".into(), "release".into(), "data".into()])).unwrap();
    w.settle();
    ends(w, &l, &format!("ITEM: task | {title} | done when: it's out\nROUTE: #new -> cue-teams | why: it made the build"));
    w.advance(1000);
    let id = item(&desk(w, &project), title)["id"].as_str().unwrap().to_string();
    (h, project, l, id)
}

const PUSH: &str = "git push origin main 2>&1 | tail -2";

/// Whether session `s`'s step `command` goes ahead at once, without a card.
fn goes(s: &crate::testing::agent::Agent<'_>, command: &str) -> bool {
    s.guard_bash(command, "main").and_then(|a| a.told()).is_some_and(|t| t["behavior"] == "allow")
}

/// #1296: your yes to the lead, given before the holder asked anything (it asked in its reply and ended its turn),
/// stands for its release: the push, the publish and a run again go ahead without a card; a delete still asks, and
/// after an hour the yes is used up.
#[test]
fn your_yes_to_the_lead_covers_the_releases_push_then_publish() {
    let w = World::new();
    let (h, project, l, id) = at_work(&w);
    let s = w.session(&h).in_folder(w.home());

    you_write(&w, &project, &l, "yes, release it");
    ends(&w, &l, &format!("ANSWER: #{id} | the user says go ahead and release"));
    w.advance(1000);
    w.settle();
    let steps: Vec<String> = desk(&w, &project)["decisions"].as_array().unwrap().iter().filter(|d| d["item_id"] == id.as_str()).map(|d| d["text"].as_str().unwrap_or("").to_string()).collect();
    assert!(steps.iter().any(|t| t.starts_with(&format!("#{id} may release on your word"))), "{steps:?}");

    assert!(goes(&s, PUSH), "the push goes ahead");
    assert!(goes(&s, RELEASE), "then the publish");
    w.advance(10 * 60_000);
    assert!(goes(&s, RELEASE), "and a run again after it failed");
    assert!(w.snapshot().cards_of(&h).iter().all(|c| c["kind"] != "permission"), "no Allow card for any of them");
    assert!(!goes(&s, "rm -rf dist"), "a delete still asks");
    let other = w.session("other-session").in_folder(w.home());
    assert!(!goes(&other, RELEASE), "only for the session releasing");
    w.advance(61 * 60_000);
    assert!(!goes(&s, PUSH), "an hour on, it asks again");
}

/// #1296: your Allow on a release item's push card stands for the publish that follows: one tap, not two.
#[test]
fn one_tap_on_the_releases_push_lets_its_publish_through() {
    let w = World::new();
    let (h, _project, _l, _id) = at_work(&w);
    let s = w.session(&h).in_folder(w.home());
    let push = s.guard_bash(PUSH, "main").expect("the push asks first");
    w.answer(&push.id, json!({"behavior": "allow"}));
    assert_eq!(push.told().unwrap()["behavior"], "allow");
    assert!(goes(&s, RELEASE), "the publish goes ahead on that tap");
}

/// #1296: a push allowed for an item that isn't a release is a yes to that push only: a release after it still asks.
#[test]
fn a_push_allowed_elsewhere_is_no_yes_to_a_release() {
    let w = World::new();
    let (h, _project, _l, _id) = at_work_on(&w, "Fix the header");
    let s = w.session(&h).in_folder(w.home());
    let push = s.guard_bash(PUSH, "main").expect("the push asks first");
    w.answer(&push.id, json!({"behavior": "allow"}));
    assert!(!goes(&s, RELEASE), "a release still asks");
    assert!(!goes(&s, PUSH), "and so does the next push");
}

fn cards(w: &World, h: &str) -> usize {
    w.snapshot().cards_of(h).len()
}

#[test]
fn your_yes_to_the_lead_lets_the_held_release_through_on_its_card() {
    let w = World::new();
    let (h, project, l, id) = at_work(&w);
    let s = w.session(&h).in_folder(w.home());
    let ask = s.guard_bash(RELEASE, "main").expect("asked first");
    assert!(ask.told().is_none(), "waits on a card");
    assert_eq!(cards(&w, &h), 1);

    you_write(&w, &project, &l, "ok can we release now");
    ends(&w, &l, &format!("ANSWER: #{id} | the user says go ahead and release"));
    w.advance(1000);
    w.settle();
    assert_eq!(ask.told().expect("answered")["behavior"], "allow", "your yes to the lead is your Allow");
    assert_eq!(cards(&w, &h), 0, "its card is gone at once");
    let steps: Vec<String> = desk(&w, &project)["decisions"].as_array().unwrap().iter().filter(|d| d["item_id"] == id.as_str()).map(|d| d["text"].as_str().unwrap_or("").to_string()).collect();
    assert!(steps.iter().any(|t| t == &format!("Allowed #{id}'s held step on your word: “ok can we release now”")), "{steps:?}");
}

#[test]
fn the_leads_line_without_your_yes_lets_nothing_through() {
    let w = World::new();
    let (h, project, l, id) = at_work(&w);
    let s = w.session(&h).in_folder(w.home());
    let ask = s.guard_bash(RELEASE, "main").expect("asked first");

    // The lead on its own judgment: no message of yours this turn answers.
    ends(&w, &l, &format!("NOTE: #{id} | go ahead and release"));
    w.advance(1000);
    w.settle();
    assert!(ask.told().is_none(), "still waits on you");
    assert_eq!(cards(&w, &h), 1);

    // A message of yours that isn't a yes: still waits.
    you_write(&w, &project, &l, "don't release yet, wait for the tests");
    ends(&w, &l, &format!("ANSWER: #{id} | the user says release"));
    w.advance(1000);
    w.settle();
    assert!(ask.told().is_none(), "a no isn't a yes");
    assert_eq!(cards(&w, &h), 1);
}

#[test]
fn while_away_your_yes_to_the_lead_allows_the_held_release() {
    let w = World::new();
    let (h, project, l, id) = at_work(&w);
    w.hub().desk_away_set(&project, &json!({ "on": true, "until": null, "budget": null, "rules": {} })).unwrap();
    w.settle();
    let s = w.session(&h).in_folder(w.home());
    assert_eq!(s.guard_bash(RELEASE, "main").unwrap().told().unwrap()["behavior"], "deny", "held");
    assert_eq!(desk(&w, &project)["held"].as_array().map_or(0, Vec::len), 1);

    you_write(&w, &project, &l, "yes, release it");
    ends(&w, &l, &format!("NOTE: #{id} | the user says release"));
    w.advance(1000);
    w.settle();
    assert_eq!(desk(&w, &project)["held"].as_array().map_or(0, Vec::len), 0, "gone from Waiting on you at once");
    assert_eq!(s.guard_bash(RELEASE, "main").unwrap().told().unwrap()["behavior"], "allow", "its run goes through");
}
