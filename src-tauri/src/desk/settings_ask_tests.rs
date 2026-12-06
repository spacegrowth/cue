//! The lead's proposed change to the Desk's other settings (#1227): each read into what your yes saves and its plain
//! words, or refused saying why. Nothing here saves.

use super::*;
use serde_json::json;

fn models() -> Option<Vec<(String, String)>> {
    crate::desk::model_pick::listed()
}

fn boxes() -> Vec<(String, String)> {
    vec![("box".into(), "Build box".into()), ("lab".into(), String::new())]
}

/// Desk "d" with a folder on box (not on lab), its items in their own copies.
fn config() -> serde_json::Value {
    json!({ "project": { "machine": { "d": { "machine": "", "folders": { "box": "~/code/d" } } }, "lands": { "d": { "where": "copy", "how": "squash" } } } })
}

fn ask(part: &str, to: &str) -> Result<(serde_json::Value, String), String> {
    propose(&config(), "d", Place::Repo, part, to, &boxes(), models).expect("one of this file's parts")
}

#[test]
fn other_parts_are_left_to_how_work_lands() {
    for part in ["check", "where", "at once", "push", "crew split"] {
        assert!(propose(&config(), "d", Place::Repo, part, "none", &boxes(), models).is_none(), "{part}");
    }
}

#[test]
fn model_for_new_sessions() {
    assert_eq!(ask("model", "Opus").unwrap(), (json!({ "kind": "model", "model": "opus" }), "model for new sessions → Opus".into()));
    assert_eq!(ask("model for new sessions", "default").unwrap().0, json!({ "kind": "model", "model": "" }));
    assert_eq!(ask("model", "default").unwrap().1, "model for new sessions → Claude Code's own pick");
    assert!(ask("model", "gpt").unwrap_err().contains("no model called gpt"));
}

#[test]
fn machines_new_sessions_start_on() {
    assert_eq!(ask("machines", "only this Mac").unwrap(), (json!({ "kind": "machines", "machines": [""] }), "new sessions start on → this Mac only".into()));
    let (set, words) = ask("machines", "this Mac, Build box").unwrap();
    assert_eq!(set["machines"], json!(["", "box"]));
    assert!(words.starts_with("new sessions start on → this Mac, Build box"), "{words}");
    assert!(ask("machines", "lab").unwrap_err().contains("no folder on lab"), "a folder is given once on the settings screen");
    assert!(ask("machines", "nowhere").unwrap_err().contains("no machine called nowhere"));
}

#[test]
fn items_at_once_on_a_machine() {
    assert_eq!(ask("at once on box", "4").unwrap(), (json!({ "kind": "machine_at_once", "machine": "box", "n": 4 }), "items at once on Build box → 4".into()));
    assert!(ask("at once on box", "12").is_err(), "out of range");
    assert!(ask("at once on nowhere", "2").is_err());
    // This Mac's is Items at once, how work lands' own.
    let (set, words) = ask("at once on this Mac", "5").unwrap();
    assert_eq!((set["at_once"].clone(), set.get("kind").is_none(), words.as_str()), (json!(5), true, "items at once → 5"));
}

/// A machine whose name has dashes and dots (#1419): named as it is, never read as "build box" and refused.
#[test]
fn items_at_once_on_a_machine_named_with_dashes_and_dots() {
    let named = vec![("build-box".to_string(), String::new()), ("lab-2.tail0000.ts.net".to_string(), String::new())];
    let ask = |part: &str| propose(&config(), "d", Place::Repo, part, "5", &named, models).expect("one of this file's parts");
    assert_eq!(ask("at once on build-box").unwrap(), (json!({ "kind": "machine_at_once", "machine": "build-box", "n": 5 }), "items at once on build-box → 5".into()));
    assert_eq!(ask("items at once on lab-2.tail0000.ts.net").unwrap().0["machine"], json!("lab-2.tail0000.ts.net"));
    assert_eq!(ask("at_once_on Build-Box").unwrap().0["machine"], json!("build-box"), "the part's own words may be written with _ and any case");
    assert!(ask("at once on build box").unwrap_err().contains("no machine called build box"), "a space isn't its dash");
}

#[test]
fn branch_finished_work_goes_on() {
    let (set, words) = ask("branch", "web").unwrap();
    assert_eq!((set["onto"].clone(), set["where"].clone(), set.get("kind").is_none()), (json!("web"), json!("copy"), true), "saved with how work lands, as it is");
    assert_eq!(words, "finished work goes on → the web branch");
    assert_eq!(ask("branch", "main").unwrap(), (json!({ "where": "copy", "how": "squash", "onto": "" }), "finished work goes on → main".into()));
    assert!(ask("branch", "desk/x").is_err(), "Cue's own branches");
    let shared = json!({ "project": { "lands": { "d": { "where": "shared", "how": "owner" } } } });
    let r = propose(&shared, "d", Place::Repo, "branch", "web", &boxes(), models).unwrap();
    assert!(r.unwrap_err().contains("its own copy"));
}

#[test]
fn away_on_off_and_its_limit() {
    assert_eq!(ask("away", "on").unwrap(), (json!({ "kind": "away", "on": true, "budget": null }), "Away → on, no spending limit".into()));
    assert_eq!(ask("away", "on $20").unwrap(), (json!({ "kind": "away", "on": true, "budget": 20.0 }), "Away → on, until $20 is spent".into()));
    assert_eq!(ask("away", "off").unwrap(), (json!({ "kind": "away", "on": false, "budget": null }), "Away → off".into()));
    assert!(ask("away", "soon").is_err());
}
