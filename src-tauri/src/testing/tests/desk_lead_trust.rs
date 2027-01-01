//! #2106 (found by #2100): the Desk's lead moved to another machine, to a folder of the project there no lead has run
//! in. Cue asks you in plain words whether to trust that folder, and the lead moves only on that yes: never on Cue's
//! or the lead's own assumption. On a no, or any other failure, the lead and Lead runs on stay where they were, with one
//! plain reason and no "Done". The settings screen's Move the lead asks the same way, and the question is still there
//! after Cue restarts.

use super::desk::{desk, ends, sent_to};
use super::desk_health::{free_on_box, set_disk};
use super::desk_remote::with_remote;
use super::desk_unstick::you_write;
use crate::hosted::HostedEvent;
use crate::testing::World;
use serde_json::{json, Value};
use std::path::PathBuf;

/// A Desk for the World's repository, its lead on this Mac, and "box" among its machines with the project's folder
/// there, where no lead has run: (clone on box, Desk, lead), and the machine.
fn desk_here_with_box(w: &World) -> ((PathBuf, String, String), crate::testing::FakeSsh) {
    let ssh = crate::testing::FakeSsh::new();
    ssh.host("box", &set_disk());
    free_on_box(&ssh, 50 * 1024 * 1024);
    crate::machines::add("box", "").unwrap();
    let dir = super::team::main_repo(w);
    crate::logs::repos::known_now(&w.home().to_string_lossy());
    let (_, there) = with_remote(&dir);
    let r = crate::ipc::desk_start_named(w.hub(), &w.home().to_string_lossy(), true, Some("Here")).unwrap();
    let (project, lead) = (r["id"].as_str().unwrap().to_string(), r["sid"].as_str().unwrap().to_string());
    let first = sent_to(w, &lead).pop().unwrap_or_default();
    w.hosted_says(&lead, HostedEvent::Taken { text: first });
    ends(w, &lead, "I run the Desk now.");
    w.hub().desk_lands_set(&project, &json!({ "machine": "box", "machine_folder": there.to_string_lossy() })).unwrap();
    w.settle();
    ((there, project, lead), ssh)
}

fn lead_now(w: &World, project: &str) -> String {
    desk(w, project)["lead"]["sid"].as_str().unwrap_or_default().to_string()
}

/// The open question about trusting the lead's folder on box, if there is one.
fn trust_card(w: &World) -> Option<Value> {
    w.snapshot().0["items"].as_array().cloned().unwrap_or_default().into_iter().find(|c| c["tool_input"]["desk_lead_trust"].is_object())
}

fn pick(w: &World, card: &Value, label: &str) {
    let q = card["tool_input"]["questions"][0]["question"].as_str().unwrap().to_string();
    let d = crate::model::Decision { behavior: "allow".into(), answers: Some(json!({ q: label })), ..Default::default() };
    assert!(w.hub().respond(card["id"].as_str().unwrap(), d));
    w.settle();
}

/// Everything sent to the Desk's leads, past and present.
fn all_said(w: &World, leads: &[&str]) -> String {
    leads.iter().flat_map(|l| sent_to(w, l)).collect::<Vec<_>>().join("\n---\n")
}

#[test]
fn a_lead_moved_to_a_folder_no_lead_ran_in_waits_for_your_yes_to_trusting_it() {
    let mut w = World::new();
    let ((there, project, lead), _ssh) = desk_here_with_box(&w);
    you_write(&w, &project, &lead, "Run the lead on box");
    ends(&w, &lead, "Moving.\nLANDS: lead runs on -> box | why: they asked");
    w.advance(3000);
    w.settle();
    // Nobody assumed the trust: the lead stays here, the setting stays this Mac, and no "Done".
    assert_eq!(lead_now(&w, &project), lead);
    assert_eq!(desk(&w, &project)["lead_machine"], "", "Lead runs on stays where the lead is");
    assert!(!all_said(&w, &[&lead]).contains("Done: lead runs on"), "{}", all_said(&w, &[&lead]));
    // You're asked, in plain words, naming the folder and the machine.
    let card = trust_card(&w).expect("you're asked whether to trust the folder");
    let q = card["tool_input"]["questions"][0]["question"].as_str().unwrap();
    assert!(q.contains(&*there.to_string_lossy()) && q.contains("box"), "{q}");
    // The lead hears why it's still here, once.
    assert!(all_said(&w, &[&lead]).contains("waits for the user's yes"), "{}", all_said(&w, &[&lead]));

    // Cue restarts with the question open: it's asked again, nothing moved.
    w.relaunch();
    w.tick(true);
    w.advance(61_000);
    w.tick(true);
    let card = trust_card(&w).expect("still asked after a restart");
    assert_eq!(lead_now(&w, &project), lead);

    // Your no: nothing moves, one plain reason, no "Done".
    pick(&w, &card, "Don't move it");
    w.advance(3000);
    w.settle();
    assert!(trust_card(&w).is_none());
    assert_eq!(lead_now(&w, &project), lead);
    assert_eq!(desk(&w, &project)["lead_machine"], "");
    let said = all_said(&w, &[&lead]);
    assert!(said.contains("didn't trust") && !said.contains("Done: lead runs on"), "{said}");

    // Asked again, and your yes: the lead moves there, and only now is it told it's done.
    ends(&w, &lead, "LANDS: lead runs on -> box | why: they asked again");
    w.advance(3000);
    w.settle();
    let card = trust_card(&w).expect("asked again");
    pick(&w, &card, "Trust and move");
    w.advance(3000);
    w.settle();
    // It answers Cue's word that its move waited on you, then moves: as its turn ends.
    assert_eq!(lead_now(&w, &project), lead, "not mid-way through what it was told");
    let last = sent_to(&w, &lead).pop().unwrap();
    assert!(last.contains("waits for the user's yes"), "{last}");
    w.hosted_says(&lead, HostedEvent::Taken { text: last });
    ends(&w, &lead, "Waiting for their yes.");
    w.advance(3000);
    w.settle();
    let new = lead_now(&w, &project);
    assert_ne!(new, lead, "moved on your yes: {}", all_said(&w, &[&lead]));
    assert_eq!(w.hub().session_origin(&new).unwrap().machine, "box");
    assert_eq!(desk(&w, &project)["lead_machine"], "box");
    assert!(sent_to(&w, &new).join("\n").contains("Done: lead runs on → box"), "{:?}", sent_to(&w, &new));
}

/// Claude Code's own trust of `dir` on box, as its ~/.claude.json there says.
fn agent_trusts(ssh: &crate::testing::FakeSsh, dir: &std::path::Path) -> bool {
    let key = std::fs::canonicalize(dir).unwrap().to_string_lossy().into_owned();
    let config = std::fs::read_to_string(ssh.home("box").join(".claude.json")).unwrap_or_default();
    serde_json::from_str::<Value>(&config).is_ok_and(|v| v["projects"][&key]["hasTrustDialogAccepted"] == true)
}

/// Claude Code's own "Trust this folder on box?" card, open in session `sid`'s chat.
fn agent_card(w: &World, sid: &str) -> Option<Value> {
    w.snapshot().cards_of(sid).into_iter().find(|c| c["tool_input"]["machine_trust"].is_object()).cloned()
}

#[test]
fn one_yes_covers_cue_and_the_agent_for_that_folder_on_that_machine_for_that_move_only() {
    let w = World::new();
    let ((there, project, lead), ssh) = desk_here_with_box(&w);
    ends(&w, &lead, "LANDS: lead runs on -> box | why: they asked");
    w.advance(3000);
    w.settle();
    // The one question says plainly what a yes covers: Cue and the agent, that folder, that machine.
    let card = trust_card(&w).expect("asked once");
    let words = card["tool_input"]["questions"][0].to_string();
    assert!(words.contains("Cue and Claude Code") && words.contains("only"), "{words}");
    // Your no: nothing trusted, by Cue or by the agent.
    pick(&w, &card, "Don't move it");
    w.settle();
    assert!(!agent_trusts(&ssh, &there), "a no trusts nothing");
    assert_eq!(lead_now(&w, &project), lead);

    // Asked again, your yes: the lead moves there and isn't asked about the same folder a second time.
    ends(&w, &lead, "LANDS: lead runs on -> box | why: they asked again");
    w.advance(3000);
    w.settle();
    pick(&w, &trust_card(&w).expect("asked again"), "Trust and move");
    w.advance(3000);
    w.settle();
    let last = sent_to(&w, &lead).pop().unwrap();
    w.hosted_says(&lead, HostedEvent::Taken { text: last });
    ends(&w, &lead, "Waiting for their yes.");
    w.advance(3000);
    w.settle();
    let new = lead_now(&w, &project);
    assert_ne!(new, lead);
    assert!(agent_card(&w, &new).is_none(), "asked twice about {}: {:?}", there.display(), agent_card(&w, &new));
    assert!(agent_trusts(&ssh, &there), "your yes trusted the folder for the agent there too");

    // Another folder there, on a later start, is still asked on its own.
    let other = ssh.dir().join("other");
    std::fs::create_dir_all(&other).unwrap();
    w.session("o1").claude().hosted().on_machine("box").in_folder(&other).started();
    w.hub().machine_trust_check(&w.hub().session_origin("o1").unwrap());
    assert!(agent_card(&w, "o1").is_some(), "another folder isn't covered");
}

#[test]
fn your_yes_still_moves_the_lead_after_a_restart_and_is_not_asked_again() {
    let mut w = World::new();
    let ((there, project, lead), ssh) = desk_here_with_box(&w);
    ends(&w, &lead, "LANDS: lead runs on -> box | why: they asked");
    w.advance(3000);
    w.settle();
    // The lead is at work on Cue's word that its move waits for you when you say yes.
    let last = sent_to(&w, &lead).pop().unwrap();
    w.hosted_says(&lead, HostedEvent::Taken { text: last });
    pick(&w, &trust_card(&w).expect("asked"), "Trust and move");
    w.settle();
    assert_eq!(lead_now(&w, &project), lead, "waits for its turn to end");

    // Cue restarts before that turn ends: your yes is kept, and the move goes ahead once it does.
    w.relaunch();
    w.tick(true);
    w.advance(61_000);
    w.tick(true);
    assert!(trust_card(&w).is_none(), "not asked again");
    ends(&w, &lead, "Waiting for their yes.");
    w.advance(3000);
    w.tick(true);
    w.settle();
    let new = lead_now(&w, &project);
    assert_ne!(new, lead, "{}", all_said(&w, &[&lead]));
    assert_eq!(w.hub().session_origin(&new).unwrap().machine, "box");
    assert!(agent_card(&w, &new).is_none(), "asked a second time");
    assert!(agent_trusts(&ssh, &there));
    assert!(trust_card(&w).is_none());
}

#[test]
fn a_folder_you_trusted_for_a_session_there_moves_the_lead_without_asking() {
    let w = World::new();
    let ((there, project, lead), _ssh) = desk_here_with_box(&w);
    // + New on box in the project's folder, with your Trust.
    let opts = crate::hub::StartOpts { machine: "box".into(), trust: true, ..Default::default() };
    crate::hub::start_hosted(w.hub(), crate::hosted::Agent::Claude, &there.to_string_lossy(), "", "", &opts, &[]).unwrap();
    w.settle();
    ends(&w, &lead, "LANDS: lead runs on -> box | why: they asked");
    w.advance(3000);
    w.settle();
    assert!(trust_card(&w).is_none(), "trusted already: not asked");
    let new = lead_now(&w, &project);
    assert_ne!(new, lead, "{}", all_said(&w, &[&lead]));
    assert_eq!(w.hub().session_origin(&new).unwrap().machine, "box");
}

#[test]
fn move_the_lead_on_the_settings_screen_asks_the_same_way() {
    let w = World::new();
    let ((_there, project, lead), _ssh) = desk_here_with_box(&w);
    let r = crate::desk::hub::lead::lead_trust::desk_set_lead_machine_asking(w.hub(), &project, "box", "", false).expect("asked, not failed");
    w.settle();
    assert!(r["asked"].as_str().is_some_and(|d| !d.is_empty()), "{r}");
    assert_eq!(lead_now(&w, &project), lead);
    assert_eq!(desk(&w, &project)["lead_machine"], "", "nothing moved yet");
    let card = trust_card(&w).expect("you're asked");
    pick(&w, &card, "Trust and move");
    w.advance(3000);
    w.settle();
    let new = lead_now(&w, &project);
    assert_ne!(new, lead);
    assert_eq!(w.hub().session_origin(&new).unwrap().machine, "box");
}
