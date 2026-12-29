//! Your yes said to the Desk's lead counts as your Allow (#1293, desk/hub/away/yes_by_lead.rs): an item's held
//! release goes ahead when the lead passes your "ok, release it" on to that item, on its card and under Waiting on
//! you alike; a lead line with no yes of yours lets nothing through.

use super::desk::{desk, ends, holder, item, new_lead};
use super::desk_unstick::you_write;
use crate::testing::World;
use serde_json::json;

const RELEASE: &str = "scripts/release.sh 0.2.0 \"notes\"";

/// A holder at work on an item of a Desk that asks before a release: (holder, project, lead, item).
pub(super) fn at_work(w: &World) -> (String, String, String, String) {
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

pub(super) const PUSH: &str = "git push origin main 2>&1 | tail -2";

/// Whether session `s`'s step `command` goes ahead at once, without a card.
pub(super) fn goes(s: &crate::testing::agent::Agent<'_>, command: &str) -> bool {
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
    // #1297: a release that's fixed and run again takes hours: the yes stands while it holds its release item.
    w.advance(3 * 60 * 60_000);
    assert!(goes(&s, PUSH), "three hours on, still the same release");
    w.advance(10 * 60 * 60_000);
    assert!(!goes(&s, PUSH), "half a day on, it asks again");
}

/// #1297: a whole release as 0.1.91 went (2 Dec), replayed with nothing pushed or published: its push, the release
/// run, two runs again after failed tests, a push of the fixes, the release from a fresh copy, the version's push and
/// the notes edited. One Allow, the first push's; before, every one of them asked. A dry run asks nothing at all.
#[test]
fn a_whole_release_with_its_reruns_takes_one_allow() {
    let w = World::new();
    let (h, _project, _l, _id) = at_work_on(&w, "Publish Cue 0.2.0 on GitHub");
    let s = w.session(&h).in_folder(w.home());
    let dry = "scripts/release.sh 0.2.0 \"notes\" --publish --dry-run";
    assert!(s.guard_bash(dry, "main").is_none(), "a dry run is no release: nothing to ask");
    assert!(s.guard_bash("S=/private/tmp/claude-501/-p/s1/scratchpad; rm -rf $S/rel-0.2.0; git clone -q . $S/rel-0.2.0", "main").is_none(), "nor is clearing its own scratch copy");

    let mut allows = 0;
    let rel = "/private/tmp/claude-501/-p/s1/scratchpad/rel-0.2.0/scripts/release.sh 0.2.0 \"notes; no more rm or git push asks\" --publish";
    let steps = [
        "git push origin main",
        rel,
        rel,
        rel,
        "git push origin 072c998c390:main",
        "/private/tmp/claude-501/-p/s1/scratchpad/rel-0.2.0b/scripts/release.sh 0.2.0 \"notes\" --publish",
        "git push origin 013f097ea10:main",
        "gh release edit v0.2.0 --repo o/r --notes-file /tmp/notes.md",
    ];
    for step in steps {
        let ask = s.guard_bash(step, "main").expect("a release step is checked");
        // What its hook is told at once (read once: it's taken), else after your Allow on its card.
        let told = ask.told().or_else(|| {
            w.answer(&ask.id, json!({"behavior": "allow"}));
            allows += 1;
            ask.told()
        });
        assert_eq!(told.unwrap_or_else(|| panic!("no answer to {step}"))["behavior"], "allow", "{step}");
        w.advance(20 * 60_000);
    }
    assert_eq!(allows, 1, "one Allow for the whole release");
    assert!(!goes(&s, "rm -rf dist"), "a delete is no part of it: still asks");
}

/// #1297: your yes to a release is kept with its session, so Cue restarted mid-release (an update installed)
/// doesn't ask again.
#[test]
fn a_release_yes_outlives_a_restart() {
    let mut w = World::new();
    let (h, _project, _l, _id) = at_work(&w);
    {
        let s = w.session(&h).in_folder(w.home());
        let push = s.guard_bash(PUSH, "main").expect("the push asks first");
        w.answer(&push.id, json!({"behavior": "allow"}));
    }
    w.relaunch();
    let s = w.session(&h).in_folder(w.home());
    assert!(goes(&s, RELEASE), "the publish goes ahead after the restart");
    assert!(!goes(&s, "rm -rf dist"), "a delete still asks");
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

/// #1305: you ask the lead for a release ("ok lets do a release finally!") and it files the release as a new item,
/// routed in the same reply: your yes is kept on the item, so the session that takes it pushes and publishes
/// without a card. A delete still asks, and so does another session.
#[test]
fn a_release_you_asked_the_lead_for_goes_out_without_an_allow() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    w.hub().ask_before_set(&project, Some(&["main".into(), "release".into(), "data".into()])).unwrap();
    w.settle();
    you_write(&w, &project, &l, "ok lets do a release finally!");
    ends(&w, &l, "ITEM: task | Release Cue 0.2.0 | done when: it's on GitHub\nROUTE: #new -> cue-teams | why: it made the build");
    w.advance(1000);
    let id = item(&desk(&w, &project), "Release Cue 0.2.0")["id"].as_str().unwrap().to_string();
    let steps: Vec<String> = desk(&w, &project)["decisions"].as_array().unwrap().iter().filter(|d| d["item_id"] == id.as_str()).map(|d| d["text"].as_str().unwrap_or("").to_string()).collect();
    assert!(steps.iter().any(|t| t.starts_with(&format!("#{id} may release on your word")) && t.contains("ok lets do a release finally!")), "{steps:?}");

    let s = w.session(&h).in_folder(w.home());
    assert!(goes(&s, "git push origin main"), "its push goes ahead");
    assert!(goes(&s, RELEASE), "then its publish");
    assert!(w.snapshot().cards_of(&h).iter().all(|c| c["kind"] != "permission"), "no Allow card");
    assert!(!goes(&s, "rm -rf dist"), "a delete still asks");
    let other = w.session("other-session").in_folder(w.home());
    assert!(!goes(&other, "git push origin main"), "only for the session holding the release");
}

/// #1305: a plain yes answered with a new item that happens to say release isn't a yes to releasing; nor is a release
/// item the lead files with no message of yours.
#[test]
fn a_new_release_item_without_your_ask_for_it_still_asks() {
    for (yours, title) in [(Some("yes go ahead"), "Release notes page is blank"), (None, "Release Cue 0.2.0")] {
        let w = World::new();
        let (h, project) = holder(&w);
        let l = new_lead(&w, &project);
        w.hub().ask_before_set(&project, Some(&["main".into(), "release".into(), "data".into()])).unwrap();
        w.settle();
        if let Some(m) = yours {
            you_write(&w, &project, &l, m);
        }
        ends(&w, &l, &format!("ITEM: task | {title} | done when: done\nROUTE: #new -> cue-teams | why: it made the build"));
        w.advance(1000);
        let s = w.session(&h).in_folder(w.home());
        assert!(!goes(&s, "git push origin main"), "{title}: the push asks");
        assert!(!goes(&s, RELEASE), "{title}: and the publish");
    }
}

/// #1305: a yes passed on with a NOTE to a release item nobody holds yet stands for whoever takes it.
#[test]
fn a_yes_noted_on_an_unheld_release_stands_for_whoever_takes_it() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    w.hub().ask_before_set(&project, Some(&["main".into(), "release".into(), "data".into()])).unwrap();
    w.settle();
    ends(&w, &l, "ITEM: task | Release Cue 0.2.0 | done when: it's on GitHub");
    w.advance(1000);
    let id = item(&desk(&w, &project), "Release Cue 0.2.0")["id"].as_str().unwrap().to_string();
    you_write(&w, &project, &l, &format!("yes, release #{id}"));
    ends(&w, &l, &format!("NOTE: #{id} | the user says release\nROUTE: #{id} -> cue-teams | why: it made the build"));
    w.advance(1000);
    let s = w.session(&h).in_folder(w.home());
    assert!(goes(&s, "git push origin main"), "its push goes ahead");
    assert!(goes(&s, RELEASE), "then its publish");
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

/// #1982: the lead's ANSWER that puts a held delete off ("it waits for the user") lets nothing through, even in a turn
/// answering a yes of yours; your own Allow on it is what lets it run, and it's noted on the item for the lead to see.
#[test]
fn a_leads_answer_that_says_wait_leaves_the_held_delete_held() {
    let w = World::new();
    let (h, project, l, id) = at_work(&w);
    w.hub().desk_away_set(&project, &json!({ "on": true, "until": null, "budget": null, "rules": {} })).unwrap();
    w.settle();
    let s = w.session(&h).in_folder(w.home());
    let rm = "rm -rf Packages/App/.build";
    assert_eq!(s.guard_bash(rm, "main").unwrap().told().unwrap()["behavior"], "deny", "held");

    you_write(&w, &project, &l, "ok, carry on");
    ends(&w, &l, &format!("ANSWER: #{id} | That's a delete, so it waits for the user with the disk question. Don't ask again. Wait at your prompt for my note."));
    w.advance(1000);
    w.settle();
    let held = desk(&w, &project)["held"].as_array().cloned().unwrap_or_default();
    assert_eq!(held.len(), 1, "still under Waiting on you");
    assert_eq!(s.guard_bash(rm, "main").unwrap().told().unwrap()["behavior"], "deny", "its run is still held");
    let steps = |w: &World| -> Vec<String> { desk(w, &project)["decisions"].as_array().unwrap().iter().filter(|d| d["item_id"] == id.as_str()).map(|d| d["text"].as_str().unwrap_or("").to_string()).collect() };
    assert!(!steps(&w).iter().any(|t| t.contains("on your word")), "{:?}", steps(&w));

    w.hub().desk_held_answer(held[0]["id"].as_str().unwrap(), true).unwrap();
    w.settle();
    assert!(steps(&w).iter().any(|t| t.starts_with(&format!("You allowed #{id}'s held step to delete files"))), "{:?}", steps(&w));
    assert_eq!(s.guard_bash(rm, "main").unwrap().told().unwrap()["behavior"], "allow", "your Allow lets it run");
}
