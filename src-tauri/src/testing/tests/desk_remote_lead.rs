//! A Desk's lead on another machine (#1719, desk/hub/lead/lead_place.rs, docs/reviews/remote-lead.md): the Desk's folder
//! and landing stay on this Mac; the lead runs on "box" in the Desk's clone there. It routes and its items land here;
//! box dropping off, or its disk filling, puts a stand-in lead on this Mac with the away lead's last reply, and box
//! coming back hands the Desk back with the stand-in's. A lead on this Mac never asks a machine or gets a stand-in.

use super::desk::{desk, ends, sent_to};
use super::desk_commit::item;
use super::desk_health::{free_on_box, set_disk};
use super::desk_remote::with_remote;
use super::desk_spec_copies::{copy_of, subject};
use crate::hosted::{Agent, HostedEvent};
use crate::testing::World;
use std::path::PathBuf;

/// A Desk for the World's repository, its lead on "box" in its clone there, at its prompt: (repo, clone on box, Desk,
/// lead), and the machine (kept for the test). Box answers with plenty of room.
pub(super) fn desk_led_from_box(w: &World) -> ((PathBuf, PathBuf, String, String), crate::testing::FakeSsh) {
    let ssh = crate::testing::FakeSsh::new();
    ssh.host("box", &set_disk());
    free_on_box(&ssh, 50 * 1024 * 1024);
    crate::machines::add("box", "").unwrap();
    let dir = super::team::main_repo(w);
    crate::logs::repos::known_now(&w.home().to_string_lossy());
    let (_, there) = with_remote(&dir);
    let r = crate::desk::hub::lead::desk_start_with_lead(w.hub(), &w.home().to_string_lossy(), true, Some("Away"), Agent::Claude, None, None, ("box", &there.to_string_lossy())).unwrap();
    let (project, lead) = (r["id"].as_str().unwrap().to_string(), r["sid"].as_str().unwrap().to_string());
    let first = sent_to(w, &lead).pop().unwrap_or_default();
    w.hosted_says(&lead, HostedEvent::Taken { text: first });
    ends(w, &lead, "I run the Desk now: nothing open yet.");
    ((dir, there, project, lead), ssh)
}

/// Cue's tick, a minute on each time, `n` times: the lead's machine asked, and what follows from its answer.
fn minutes(w: &World, n: u32) {
    for _ in 0..n {
        w.advance(61_000);
        w.tick(true);
        w.settle();
    }
}

fn lead_of(w: &World, project: &str) -> String {
    desk(w, project)["lead"]["sid"].as_str().unwrap_or_default().to_string()
}

fn machine_of(w: &World, sid: &str) -> String {
    w.hub().session_origin(sid).map(|o| o.machine).unwrap_or_default()
}

#[test]
fn a_lead_on_another_machine_routes_and_its_items_land_on_this_macs_checkout() {
    let w = World::new();
    let ((dir, there, project, lead), _ssh) = desk_led_from_box(&w);
    // The lead runs on box, in the Desk's clone there; the Desk's folder stays this Mac's.
    let o = w.hub().session_origin(&lead).unwrap();
    assert_eq!((o.machine.as_str(), o.cwd.as_str()), ("box", there.to_string_lossy().as_ref()), "{o:?}");
    // Its chat log is read from its copy on this Mac, kept over the machine's link (machines/log_mirror.rs): what crew
    // reviews (hub/team/review.rs) read, as for a lead here.
    assert!(o.transcript_path.contains("/machines/box/"), "{}", o.transcript_path);
    let d = desk(&w, &project);
    assert_eq!(d["lead_machine"], "box", "{d}");
    assert_eq!(d["machine"], "", "its folder is on this Mac");
    // Its Desk block says where it runs.
    crate::ipc::desk_send_with(w.hub(), &project, "What's open?").unwrap();
    w.settle();
    let said = sent_to(&w, &lead).pop().unwrap_or_default();
    assert!(said.contains("Where you run: on box") && said.contains("landing and the Inbox are on this Mac"), "{said}");
    ends(&w, &lead, "Nothing open.");

    // It routes an item to a new session: that starts on this Mac, in a copy of its own here.
    ends(&w, &lead, "ITEM: bug | Header jumps | done when: it stays put\nROUTE: #new -> new | why: next");
    w.advance(1000);
    let it = item(&w, &project, "Header jumps");
    let (id, h) = (it["id"].as_str().unwrap().to_string(), it["holder"]["sid"].as_str().unwrap_or_else(|| panic!("nobody took it: {it}")).to_string());
    assert_eq!(machine_of(&w, &h), "", "the item's session runs on this Mac: {it}");
    let copy = copy_of(&w, &project, "Header jumps");
    assert!(copy.starts_with(std::fs::canonicalize(&dir).unwrap()), "its copy is of this Mac's checkout: {copy:?}");
    std::fs::write(copy.join("a.txt"), "header\n").unwrap();
    // Its DONE lands on this Mac's main line, as for a lead here.
    ends(&w, &h, &format!("Fixed the header.\nDONE: #{id}"));
    assert_eq!(subject(&dir, "HEAD"), format!("Header jumps (#{id})"));
    assert_eq!(item(&w, &project, "Header jumps")["state"], "to_check");
}

#[test]
fn a_lead_whose_machine_drops_is_stood_in_for_here_and_gets_the_desk_back_when_it_returns() {
    let w = World::new();
    let ((dir, _, project, lead), ssh) = desk_led_from_box(&w);
    minutes(&w, 2);
    assert_eq!(lead_of(&w, &project), lead, "box answers: no stand-in");

    // Box drops off: a minute or two on, a stand-in leads the Desk from this Mac, in its folder.
    ssh.unplug("box");
    minutes(&w, 3);
    let stand = lead_of(&w, &project);
    assert_ne!(stand, lead, "a stand-in runs the Desk: {}", desk(&w, &project));
    let o = w.hub().session_origin(&stand).unwrap();
    assert_eq!((o.machine.as_str(), o.cwd.as_str()), ("", std::fs::canonicalize(&dir).unwrap().to_string_lossy().as_ref()), "on this Mac, in the Desk's folder");
    let d = desk(&w, &project);
    assert_eq!(d["stand_in"]["away"], lead.as_str(), "{d}");
    // It's sent the away lead's last reply as its hand-off; the away lead isn't told it was replaced.
    let note = sent_to(&w, &stand).into_iter().find(|t| t.contains("You stand in for")).unwrap_or_else(|| panic!("{:?}", sent_to(&w, &stand)));
    assert!(note.contains("which is away") && note.contains("I run the Desk now: nothing open yet."), "{note}");
    assert!(!sent_to(&w, &lead).iter().any(|t| t.contains("You no longer run")), "{:?}", sent_to(&w, &lead));
    assert!(d["decisions"].to_string().contains("to stand in for"), "{}", d["decisions"]);
    // Your messages go to the stand-in, whose block says it stands in.
    let first = sent_to(&w, &stand).into_iter().next().unwrap_or_default();
    w.hosted_says(&stand, HostedEvent::Taken { text: first });
    ends(&w, &stand, "Standing in: nothing open.");
    crate::ipc::desk_send_with(w.hub(), &project, "Who runs this?").unwrap();
    w.settle();
    let all = sent_to(&w, &stand);
    let said = all.last().cloned().unwrap_or_default();
    assert!(said.contains("Who runs this?"), "{said}");
    // Its last Desk block says it stands in: with your message, or in the Desk's summary sent just before it (the
    // feed's note that box takes no work reached it first, #2181, so your message carries no block: nothing changed).
    let block = all.iter().rev().find(|t| t.contains("<desk ")).unwrap_or_else(|| panic!("{all:?}"));
    assert!(block.contains("standing in for"), "{block}");
    ends(&w, &stand, "I stand in for the lead on box. One item waits on you.");

    // Box back: the lead there runs the Desk again, sent the stand-in's last reply; the stand-in is told.
    ssh.host("box", &set_disk());
    minutes(&w, 3);
    assert_eq!(lead_of(&w, &project), lead, "handed back: {}", desk(&w, &project));
    assert!(desk(&w, &project)["stand_in"].is_null());
    let back = sent_to(&w, &lead).into_iter().find(|t| t.contains("box is back")).unwrap_or_else(|| panic!("{:?}", sent_to(&w, &lead)));
    assert!(back.contains("I stand in for the lead on box. One item waits on you."), "{back}");
    assert!(sent_to(&w, &stand).iter().any(|t| t.contains("You no longer run")), "{:?}", sent_to(&w, &stand));
    assert!(desk(&w, &project)["decisions"].to_string().contains("Handed the Desk back"));
}

#[test]
fn a_full_disk_on_the_leads_machine_brings_a_stand_in_until_there_is_room_again() {
    let w = World::new();
    let ((_, _, project, lead), ssh) = desk_led_from_box(&w);
    free_on_box(&ssh, 100 * 1024);
    minutes(&w, 3);
    let stand = lead_of(&w, &project);
    assert_ne!(stand, lead, "{}", desk(&w, &project));
    assert_eq!(machine_of(&w, &stand), "");
    let why = desk(&w, &project)["stand_in"]["why"].as_str().unwrap_or_default().to_string();
    assert!(why.contains("GB free"), "why it stands in: {why}");
    free_on_box(&ssh, 50 * 1024 * 1024);
    minutes(&w, 3);
    assert_eq!(lead_of(&w, &project), lead, "room again: handed back");
}

#[test]
fn a_lead_on_this_mac_asks_no_machine_and_never_gets_a_stand_in() {
    let w = World::new();
    let ssh = crate::testing::FakeSsh::new();
    ssh.host("box", &set_disk());
    crate::machines::add("box", "").unwrap();
    let r = crate::ipc::desk_start_with_agent(w.hub(), &w.home().to_string_lossy(), true, Some("Here"), Agent::Claude).unwrap();
    let (project, lead) = (r["id"].as_str().unwrap().to_string(), r["sid"].as_str().unwrap().to_string());
    ends(&w, &lead, "I run the Desk now.");
    ssh.unplug("box");
    minutes(&w, 3);
    assert_eq!(lead_of(&w, &project), lead);
    assert_eq!(desk(&w, &project)["lead_machine"], "");
    assert!(w.hub().read(|st| st.desk.run.lead_asked.is_empty()), "no machine asked");
    crate::ipc::desk_send_with(w.hub(), &project, "Hi").unwrap();
    w.settle();
    assert!(!sent_to(&w, &lead).pop().unwrap_or_default().contains("Where you run"), "nothing said of where it runs");
}

#[test]
fn lead_runs_on_in_the_desks_settings_moves_the_lead_there_with_its_hand_off_and_back() {
    let w = World::new();
    let ssh = crate::testing::FakeSsh::new();
    ssh.host("box", &set_disk());
    free_on_box(&ssh, 50 * 1024 * 1024);
    crate::machines::add("box", "").unwrap();
    let dir = super::team::main_repo(&w);
    let (_, there) = with_remote(&dir);
    let r = crate::ipc::desk_start_with_agent(w.hub(), &w.home().to_string_lossy(), true, Some("Moves"), Agent::Claude).unwrap();
    let (project, here) = (r["id"].as_str().unwrap().to_string(), r["sid"].as_str().unwrap().to_string());
    ends(&w, &here, "Two items at work.");
    // A folder is needed the first time.
    assert!(crate::desk::hub::lead::lead_place::desk_set_lead_machine(w.hub(), &project, "box", "", true).is_err());
    let v = crate::desk::hub::lead::lead_place::desk_set_lead_machine(w.hub(), &project, "box", &there.to_string_lossy(), true).unwrap();
    w.settle();
    let on_box = v["sid"].as_str().unwrap().to_string();
    assert_ne!(on_box, here);
    assert_eq!(machine_of(&w, &on_box), "box");
    assert!(sent_to(&w, &on_box).iter().any(|t| t.contains("You take over this Desk") && t.contains("Two items at work.")), "{:?}", sent_to(&w, &on_box));
    assert!(sent_to(&w, &here).iter().any(|t| t.contains("You no longer run")));
    // Back to this Mac: the folder box keeps is remembered, and a new lead starts here.
    ends(&w, &on_box, "Still two at work.");
    let v = crate::desk::hub::lead::lead_place::desk_set_lead_machine(w.hub(), &project, "", "", true).unwrap();
    w.settle();
    assert_eq!(machine_of(&w, v["sid"].as_str().unwrap()), "");
    assert_eq!(desk(&w, &project)["lead_machine"], "");
}
