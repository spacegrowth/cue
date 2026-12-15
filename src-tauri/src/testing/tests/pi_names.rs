//! A Pi's name, both ways (#1702): /name typed in Pi shows in Cue's row and header, as a /rename typed into Claude
//! Code does; /name typed in a hosted Pi's box in Cue is Cue's rename, which Pi hears through its add-on.

use super::hosted_agents::started_as;
use crate::testing::World;
use serde_json::json;

fn name_of(w: &World, sid: &str) -> String {
    w.snapshot().session(sid)["name"].as_str().unwrap_or_default().to_string()
}

#[test]
fn a_name_typed_in_pi_shows_in_cue_and_cues_own_rename_heard_back_changes_nothing() {
    let w = World::new();
    let pi = w.session("pi-n1").pi();
    pi.prompt("tidy the footer").stop("Tidied.");
    let mut to_pi = pi.subscribe();

    pi.named("footer-work");
    assert_eq!(name_of(&w, "pi-n1"), "footer-work", "its row and header take Pi's name");
    pi.named("  two\nlines  ");
    assert_eq!(name_of(&w, "pi-n1"), "two lines", "cleaned as a name given in Cue is");
    pi.named("");
    assert_eq!(name_of(&w, "pi-n1"), "two lines", "Pi clearing its name doesn't wipe the one Cue shows");

    // Renamed in Cue: Pi is told, and the name it says back is the same one.
    w.hub().rename("pi-n1", "Checkout").unwrap();
    assert_eq!(to_pi.try_recv().unwrap(), json!({ "type": "rename", "name": "Checkout" }));
    pi.named("Checkout");
    assert_eq!(name_of(&w, "pi-n1"), "Checkout");
    assert!(to_pi.try_recv().is_err(), "nothing sent back to Pi: no loop");
    assert_eq!(w.snapshot().session("pi-n1")["state"], "waiting", "a name is no sign of a turn");
}

#[test]
fn a_rename_pi_missed_is_settled_once_pi_names_itself() {
    let w = World::new();
    let pi = w.session("pi-n2").pi();
    pi.prompt("go").stop("Done.");
    assert!(w.hub().rename("pi-n2", "Footer").is_err(), "not subscribed: Pi didn't get it");
    assert!(!w.snapshot().session("pi-n2")["rename_error"].as_str().unwrap_or_default().is_empty());
    pi.named("footer-pi");
    assert_eq!(name_of(&w, "pi-n2"), "footer-pi");
    assert_eq!(w.snapshot().session("pi-n2")["rename_error"].as_str().unwrap_or_default(), "", "Pi has a name now: no notice");
}

#[test]
fn name_typed_to_a_hosted_pi_in_cue_renames_it_and_never_reaches_its_model() {
    let w = World::new();
    let pi = started_as(&w, "pi");
    let mut to_pi = w.session(&pi).pi().hosted().subscribe();
    let before = w.hosted.sent().len();
    let said = w.send_to(&pi, "/name Release notes").to_string();
    assert!(said.contains("not sent: Renamed"), "{said}");
    w.settle();
    assert_eq!(name_of(&w, &pi), "Release notes");
    assert_eq!(to_pi.try_recv().unwrap(), json!({ "type": "rename", "name": "Release notes" }), "Pi gets it through its add-on");
    assert_eq!(w.hosted.sent().len(), before, "never sent to its model as a message");
    assert!(w.send_to(&pi, "/name").to_string().contains("/name <name>"));
    assert_eq!(name_of(&w, &pi), "Release notes");
}
