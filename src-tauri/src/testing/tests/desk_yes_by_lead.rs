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
    let (h, project) = holder(w);
    let l = new_lead(w, &project);
    w.hub().ask_before_set(&project, Some(&["main".into(), "release".into(), "data".into()])).unwrap();
    w.settle();
    ends(w, &l, "ITEM: task | Release 0.2.0 | done when: it's out\nROUTE: #new -> cue-teams | why: it made the build");
    w.advance(1000);
    let id = item(&desk(w, &project), "Release 0.2.0")["id"].as_str().unwrap().to_string();
    (h, project, l, id)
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
