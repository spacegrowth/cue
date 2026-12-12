//! The lead adds a machine and its folder to the Desk itself (#1641): one Cue knows, or one you named in the message
//! it answers (added to Cue's machines too); saved at once, noted in the Decisions, whose Undo puts it back. A machine
//! nobody named and Cue doesn't know is refused, and the lead is told why.

use super::desk::{desk, ends, holder, new_lead, sent_to};
use super::desk_unstick::you_write;
use crate::testing::World;
use serde_json::Value;

/// Desk `project`'s decision whose words start `words`.
fn decision(w: &World, project: &str, words: &str) -> Option<Value> {
    desk(w, project)["decisions"].as_array().unwrap().iter().find(|d| d["text"].as_str().is_some_and(|t| t.starts_with(words))).cloned()
}

#[test]
fn the_lead_adds_a_machine_cue_knows_or_you_named_and_undo_puts_it_back() {
    let w = World::new();
    let (_h, project) = holder(&w);
    let l = new_lead(&w, &project);
    crate::machines::add("box", "").unwrap();
    let pref = || crate::desk::machine_pref::of(&project);

    // One Cue knows: the lead picks it, no word of yours needed.
    ends(&w, &l, "Adding it.\nLANDS: add machine -> box in ~/code/cue | why: more room");
    assert_eq!((pref().spread(), pref().folder("box")), (vec![String::new(), "box".to_string()], Some("~/code/cue")));
    let d = decision(&w, &project, "Added box to the Desk's machines").unwrap_or_else(|| panic!("in the Decisions: {}", desk(&w, &project)["decisions"]));
    assert_eq!(d["call"], true, "a key call, on the Decisions list");
    let said = w.hub().desk_undo(d["id"].as_str().unwrap()).unwrap();
    assert!(said.starts_with("Put back as it was"), "{said}");
    assert_eq!(pref().folder("box"), None, "undone: the Desk's machines as they were");
    ends(&w, &l, "Noted.");
    assert!(sent_to(&w, &l).iter().any(|t| t.starts_with("The user undid: added box")), "the lead is told: {:?}", sent_to(&w, &l));

    // One you named in the message it answers: added to Cue's machines and the Desk's.
    you_write(&w, &project, &l, "use demo-mac, in ~/development/cue");
    ends(&w, &l, "On it.\nLANDS: add machine -> demo-mac in ~/development/cue | why: the user named it");
    assert!(crate::machines::get("demo-mac").is_some(), "Cue knows it now");
    assert_eq!(pref().folder("demo-mac"), Some("~/development/cue"));
    assert!(decision(&w, &project, "Added demo-mac (new to Cue)").is_some());
}

#[test]
fn a_machine_nobody_named_and_cue_doesnt_know_is_refused() {
    let w = World::new();
    let (_h, project) = holder(&w);
    let l = new_lead(&w, &project);
    you_write(&w, &project, &l, "spread the work out a bit");
    ends(&w, &l, "Adding one.\nLANDS: add machine -> made-up-box in ~/cue | why: more room");
    assert!(crate::machines::get("made-up-box").is_none(), "not added to Cue");
    assert_eq!(crate::desk::machine_pref::of(&project).folder("made-up-box"), None, "nor to the Desk");
    let told = sent_to(&w, &l);
    assert!(told.iter().any(|t| t.starts_with("Not asked: LANDS: add machine -> made-up-box") && t.contains("doesn't name it")), "{told:?}");
    assert!(decision(&w, &project, "Added").is_none());
}
