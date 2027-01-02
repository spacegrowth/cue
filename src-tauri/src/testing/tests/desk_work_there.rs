//! An item whose work is on another machine, started again (#2194): it goes back to that work, never on from nothing
//! somewhere else. With the machine away it waits for it and its row says so, a restart of Cue in between or not; sent
//! elsewhere by name, its lead and its new session are told what stays behind (desk/hub/landing/work_there.rs).

use super::desk_commit::{ends, item};
use super::desk_health::set_disk;
use super::desk_machine_away::{just_heard_from_box, minutes, started, told};
use super::desk_remote::{routed_there, works_there};
use crate::testing::{FakeSsh, World};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const TITLE: &str = "Menu jumps";

/// A Desk whose new items start on this Mac or box, and "Menu jumps" at work on box, in its own copy there, with a file
/// written and not committed: (project, lead, the item's id, its copy there, box).
fn at_work_there(w: &World) -> (String, String, String, PathBuf, FakeSsh) {
    let (project, lead, ssh) = just_heard_from_box(w, json!(["", "box"]));
    let it = item(w, &project, TITLE);
    let copy = folder_of(w, &it);
    std::fs::write(copy.join("menu.txt"), "half of it\n").unwrap();
    // Past its first minutes, when a route to new leaves it where it just started (route.rs `fresh_already`).
    minutes(w, 11);
    (project, lead, it["id"].as_str().unwrap().to_string(), copy, ssh)
}

/// The folder `it`'s holder works in.
fn folder_of(w: &World, it: &Value) -> PathBuf {
    let sid = it["holder"]["sid"].as_str().unwrap_or_else(|| panic!("held: {it}"));
    PathBuf::from(w.hub().session_origin(sid).unwrap().cwd)
}

fn route(w: &World, lead: &str, id: &str, more: &str) {
    ends(w, lead, &format!("ROUTE: #{id} -> new {more}| why: its session stalled"));
    w.advance(1000);
}

fn waits_for_its_work(it: &Value, copy: &Path) {
    assert!(!started(it) && it["state"] == "queued" && it["room_wait"] == true, "it waits: {it}");
    let why = it["machine_off"].as_str().unwrap_or("");
    assert!(why.starts_with("box isn't taking work: it didn't answer") && why.ends_with("; its work so far is there"), "its row says why: {it}");
    assert_eq!((it["machine"].as_str(), it["remote"]["folder"].as_str()), (Some("box"), copy.to_str()), "{it}");
    assert_eq!(std::fs::read_to_string(copy.join("menu.txt")).unwrap(), "half of it\n");
}

/// What `it`'s holder was sent.
fn briefs(w: &World, it: &Value) -> String {
    w.hosted.sent().into_iter().filter(|(s, _)| Some(s.as_str()) == it["holder"]["sid"].as_str()).map(|(_, t)| t).collect::<Vec<_>>().join("\n")
}

#[test]
fn started_again_while_its_machine_is_away_it_waits_for_its_work_and_goes_on_in_it() {
    for restart in [false, true] {
        let mut w = World::new();
        let (project, lead, id, copy, ssh) = at_work_there(&w);
        let before = w.hosted.launched().len();
        ssh.unplug("box");
        route(&w, &lead, &id, "");
        waits_for_its_work(&item(&w, &project, TITLE), &copy);
        assert_eq!(told(&w, &project, &lead, "It starts on this Mac"), 0);
        // Your Start now doesn't send it off without its work either.
        w.hub().desk_item_act(&id, "start_now", "").unwrap();
        w.advance(1000);
        waits_for_its_work(&item(&w, &project, TITLE), &copy);
        if restart {
            for s in w.snapshot().0["sessions"].as_array().unwrap() {
                w.hosted.under_host(s["session_id"].as_str().unwrap());
            }
            w.relaunch();
            w.settle();
        }
        minutes(&w, 3);
        waits_for_its_work(&item(&w, &project, TITLE), &copy);
        let summary = w.hub().desk_summary(&project, "", false).0;
        assert!(summary.contains("its work so far is on box"), "its lead is told why it waits: {summary}");
        ssh.host("box", &set_disk());
        minutes(&w, 4);
        let it = item(&w, &project, TITLE);
        assert!(started(&it) && it["machine"] == "box", "restart {restart}: {it}");
        assert_eq!(w.hosted.launched().len(), before + 1, "once, restart {restart}");
        assert_eq!(folder_of(&w, &it), copy, "where its work is");
        assert_eq!(std::fs::read_to_string(copy.join("menu.txt")).unwrap(), "half of it\n");
        assert!(briefs(&w, &it).contains(copy.to_str().unwrap()), "told where: {}", briefs(&w, &it));
    }
}

#[test]
fn with_its_machine_there_it_goes_back_to_its_work_not_to_the_least_busy_place() {
    let w = World::new();
    let (project, lead, id, copy, _ssh) = at_work_there(&w);
    route(&w, &lead, &id, "");
    let it = item(&w, &project, TITLE);
    assert!(started(&it) && it["machine"] == "box", "{it}");
    assert_eq!(folder_of(&w, &it), copy);
}

/// Its session worked in the clone there itself, on the item's branch: a fresh one can't have that branch in a copy.
#[test]
fn work_in_the_clone_itself_is_gone_on_with_there() {
    let w = World::new();
    let ((_, _, there, project, id, _), _ssh) = routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    works_there(&there, &id, "a.txt", "a\n", "first go");
    w.hub().desk_lands_set(&project, &json!({ "machines": ["box"], "machine_folders": { "box": "~/code/app" } })).unwrap();
    route(&w, &lead, &id, "");
    let it = item(&w, &project, "Header jumps");
    assert!(started(&it) && it["start_failed"].as_str().unwrap_or("").is_empty(), "{it}");
    assert_eq!((it["machine"].as_str(), folder_of(&w, &it)), (Some("box"), there), "{it}");
    assert_eq!(crate::desk::machine_pref::of(&project).folder("box"), Some("~/code/app"), "the Desk's folder there stays as you set it");
}

#[test]
fn sent_to_this_mac_by_name_what_stays_behind_is_said() {
    let w = World::new();
    let (project, lead, id, copy, ssh) = at_work_there(&w);
    ssh.unplug("box");
    route(&w, &lead, &id, "| on: this Mac ");
    minutes(&w, 1);
    let it = item(&w, &project, TITLE);
    assert!(started(&it) && it["machine"] == "This Mac", "{it}");
    assert!(briefs(&w, &it).contains(&format!("None of what was done there reached Cue, so you start without it. It stays on box, in {}", copy.to_string_lossy())), "{}", briefs(&w, &it));
    w.hub().desk_feed_send();
    w.settle();
    assert_eq!(told(&w, &project, &lead, &format!("#{id} ({TITLE}) goes on without what was done on box")), 1);
    assert_eq!(std::fs::read_to_string(copy.join("menu.txt")).unwrap(), "half of it\n", "left as it was");
}

#[test]
fn waiting_half_an_hour_for_its_work_the_lead_asks_you_to_wait_or_move_it() {
    let w = World::new();
    let (project, lead, id, _, ssh) = at_work_there(&w);
    ssh.unplug("box");
    w.hub().write(|st| crate::hub::machine_quiet_from(st, "box", crate::clock::now_ms()));
    route(&w, &lead, &id, "");
    minutes(&w, 20);
    assert_eq!(told(&w, &project, &lead, &format!("ASK: #{id}")), 0, "not before half an hour");
    minutes(&w, 12);
    w.hub().desk_feed_send();
    w.settle();
    assert_eq!(told(&w, &project, &lead, &format!("ASK: #{id} | Wait for box, or move #{id}")), 1);
}

#[test]
fn an_item_in_another_repository_waits_for_its_work_there_too() {
    let w = World::new();
    let dir = super::team::main_repo(&w);
    let second = super::desk_other_repo::second_repo(&dir);
    let (there, ssh) = super::desk_other_repo::second_on_box(&w, &second);
    let (_, _, project, _, lead) = super::desk_other_repo::desk_routing_in(&w, &dir, &second, &format!("ROUTE: #new -> new | repo: {{repo}} | on: box | in: {} | why: its code is there", there.display()));
    minutes(&w, 11);
    let it = item(&w, &project, "Login screen");
    let (id, copy) = (it["id"].as_str().unwrap().to_string(), folder_of(&w, &it));
    ssh.unplug("box");
    route(&w, &lead, &id, "");
    let it = item(&w, &project, "Login screen");
    assert!(!started(&it) && it["machine_off"].as_str().unwrap_or("").ends_with("; its work so far is there"), "{it}");
    ssh.host("box", crate::testing::RUNS_IT);
    minutes(&w, 4);
    let it = item(&w, &project, "Login screen");
    assert!(started(&it), "{it}");
    assert_eq!(folder_of(&w, &it), copy, "where its work is");
}

/// Its work is in the repository it was in: routed to another, it starts there, and the lead hears what stays.
#[test]
fn routed_to_another_repository_it_doesnt_go_back_to_the_first_ones_copy() {
    let w = World::new();
    let (project, lead, id, copy, _ssh) = at_work_there(&w);
    let second = super::desk_other_repo::second_repo(w.home());
    route(&w, &lead, &id, &format!("| repo: {} ", second.display()));
    let it = item(&w, &project, TITLE);
    assert!(started(&it) && it["remote"].is_null(), "{it}");
    assert_eq!(it["tree"]["repo"].as_str(), second.to_str(), "{it}");
    assert_eq!(told(&w, &project, &lead, &format!("#{id}'s work on box stays there, in {}", copy.to_string_lossy())), 1);
}
