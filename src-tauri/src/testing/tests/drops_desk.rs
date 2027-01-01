//! No connection, on a Desk, in a crew and in a loop (#2126, the table in docs/reviews/connection-drops.md): whoever
//! waits on a session that has none isn't told it stopped, and pushes and pull requests wait and go by themselves.

use super::desk::{desk, ends, holder, item, new_lead, sent_to};
use super::desk_pr::{done, fin};
use super::drops::{doing, gives_up, goes_by, quiet, sent};
use super::hosted::takes;
use super::hosted_agents::started_as;
use super::team::git;
use crate::desk::hub::landing::no_link::{PUSH_WAITS, WAITS};
use crate::reach::Reach;
use crate::sessions::no_link::CARRY_ON;
use crate::testing::World;
use serde_json::json;
use std::path::Path;

const MINUTE: u64 = 60_000;
/// git's and gh's own words with no connection.
const GH_DOWN: &str = "error connecting to api.github.com\ncheck your internet connection or https://githubstatus.com";

/// Nothing listens there: git fails as it does with no connection, and nothing leaves this machine.
fn cut(dir: &Path) {
    git(dir, &["remote", "set-url", "origin", "git://127.0.0.1:1/r.git"]);
}

fn mended(dir: &Path, bare: &Path) {
    git(dir, &["remote", "set-url", "origin", &bare.to_string_lossy()]);
}

/// `n` minutes of the Desk's finishing tick, which looks several times in each.
fn desk_goes_by(w: &World, n: u64) {
    for _ in 0..n {
        w.hub().desk_finish_tick();
        w.advance(MINUTE);
        w.hub().desk_finish_tick();
        w.settle();
    }
}

#[test]
fn an_item_whose_session_has_no_connection_says_so_its_lead_hears_nothing_and_its_done_counts() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    ends(&w, &l, "ITEM: Header\nROUTE: #new -> cue-teams | why: it knows");
    let id = item(&desk(&w, &project), "Header")["id"].as_str().unwrap().to_string();
    let words = sent_to(&w, &h).pop().unwrap();
    takes(&w, &h, &words);
    let told = sent_to(&w, &l).len();
    w.net.is("", Reach::Offline);
    gives_up(&w, &h);
    goes_by(&w, 35 * MINUTE);
    assert_eq!(sent_to(&w, &l).len(), told, "its lead isn't woken: {:?}", &sent_to(&w, &l)[told..]);
    let it = item(&desk(&w, &project), "Header").clone();
    assert_eq!((it["state"].as_str(), it["stopped"].as_bool().unwrap_or(false)), (Some("working"), false), "{it}");
    assert_eq!(doing(&w, &h), "This Mac is offline");
    quiet(&w, &h);
    w.net.is("", Reach::Up);
    goes_by(&w, 75_000);
    takes(&w, &h, CARRY_ON);
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    assert_ne!(item(&desk(&w, &project), "Header")["state"], "working", "its DONE is heard as ever");
}

#[test]
fn a_lead_with_no_connection_waits_and_its_lines_from_before_count_once() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    takes(&w, &l, "look at the board");
    w.net.is("", Reach::Offline);
    gives_up(&w, &l);
    goes_by(&w, 2000);
    assert_eq!(doing(&w, &l), "This Mac is offline");
    // What its Desk has for it meanwhile is kept, and told once it can hear.
    w.hub().desk_add(&project, "bug", "Footer", "", None).unwrap();
    goes_by(&w, 20 * MINUTE);
    assert!(!sent_to(&w, &l).iter().any(|t| t.contains("Footer")), "nothing sent into the drop");
    quiet(&w, &l);
    w.net.is("", Reach::Up);
    goes_by(&w, 75_000);
    takes(&w, &l, CARRY_ON);
    ends(&w, &l, "Looked.");
    goes_by(&w, 2 * MINUTE);
    assert_eq!((sent(&w, &l, CARRY_ON), sent_to(&w, &l).iter().filter(|t| t.contains("Footer")).count()), (1, 1));
}

#[test]
fn a_crew_member_with_no_connection_says_so_and_its_lead_isnt_told_it_stopped_or_is_stuck() {
    for agent in ["pi", "codex"] {
        let w = World::new();
        let lead = started_as(&w, agent);
        super::hosted::turn_ends(&w, &lead, "Splitting this.\nCREW: parser | Build the parser.");
        w.settle();
        let team = w.snapshot().session(&lead)["team"].clone();
        let m = team[0]["session"].as_str().unwrap().to_string();
        w.turn_starts(&m);
        w.settle();
        let told = sent_to(&w, &lead).len();
        w.net.is("", Reach::Offline);
        gives_up(&w, &m);
        goes_by(&w, 25 * MINUTE);
        let t = w.snapshot().session(&lead)["team"][0].clone();
        assert_eq!((t["step"].as_str(), t["quiet"].as_str().unwrap_or("")), (Some("This Mac is offline"), ""), "{agent}: {t}");
        assert_eq!(sent_to(&w, &lead).len(), told, "{agent}: {:?}", sent_to(&w, &lead));
    }
}

#[test]
fn a_pull_request_with_no_connection_waits_in_the_line_and_opens_by_itself_checked_once() {
    let w = World::new();
    let (_, project, id, _, r) = done(&w, json!({ "how": "pr" }), true, GH_DOWN);
    let (_, fake) = r.unwrap();
    let f = fin(&w, &project);
    assert_eq!((f["step"].as_str(), f["wait"].as_str()), (Some("line"), Some(WAITS)), "{f}");
    let asked = || std::fs::read_to_string(fake.join("args")).unwrap().matches("pr create").count();
    let was = asked();
    desk_goes_by(&w, 6);
    assert!(asked() - was <= 6, "tried each minute, not each tick: {}", asked() - was);
    let it = super::desk_commit::item(&w, &project, "Header jumps").clone();
    assert!(it["finish"]["question"].is_null() && it["state"] == "finishing", "nothing asked of anyone: {it}");
    assert!(w.notes.shown().is_empty(), "{:?}", w.notes.shown());
    std::fs::remove_file(fake.join("fail")).unwrap();
    desk_goes_by(&w, 2);
    assert_eq!(fin(&w, &project)["step"], "review", "#{id} opened by itself: {}", fin(&w, &project));
}

#[test]
fn an_open_pull_request_that_cant_be_read_says_no_connection_and_lands_when_its_back() {
    let w = World::new();
    let (_, project, _, _, r) = done(&w, json!({ "how": "pr" }), true, "");
    let (_, fake) = r.unwrap();
    let gh = fake.join("gh");
    let works = std::fs::read_to_string(&gh).unwrap();
    std::fs::write(&gh, format!("#!/bin/sh\necho '{}' >&2; exit 1\n", GH_DOWN.lines().next().unwrap())).unwrap();
    desk_goes_by(&w, 5);
    assert_eq!(fin(&w, &project)["wait"], WAITS);
    std::fs::write(&gh, works).unwrap();
    desk_goes_by(&w, 2);
    let f = fin(&w, &project);
    assert_ne!(f["wait"], WAITS, "{f}");
    assert_eq!(f["step"], "review");
}

#[test]
fn a_push_after_landing_with_no_connection_goes_by_itself_over_a_restart_once() {
    let mut w = World::new();
    let (dir, project, _, _, r) = {
        let (dir, project, id, h, r) = super::desk_pr::done_then(&w, json!({ "push": "after" }), cut);
        (dir, project, id, h, r)
    };
    let bare = r.unwrap().0;
    assert_eq!(fin(&w, &project)["pushed"], PUSH_WAITS, "{}", fin(&w, &project));
    desk_goes_by(&w, 3);
    w.relaunch();
    desk_goes_by(&w, 3);
    let main = git(&dir, &["rev-parse", "main"]);
    assert_ne!(git(&bare, &["rev-parse", "main"]), main);
    mended(&dir, &bare);
    desk_goes_by(&w, 2);
    assert_eq!(git(&bare, &["rev-parse", "main"]), main, "pushed by itself");
    assert_eq!(fin(&w, &project)["pushed"], "Pushed to origin");
    assert!(crate::db::push_waits().is_empty());
}

/// You said yes to what was on main then: with more landed since, you're asked again, never pushed for.
#[test]
fn a_push_you_said_yes_to_goes_only_as_you_said_yes_to_it() {
    for more in [false, true] {
        let w = World::new();
        let (dir, project, _, _, r) = done(&w, json!({ "push": "ask" }), true, "");
        let bare = r.unwrap().0;
        cut(&dir);
        let top = dir.to_string_lossy().to_string();
        w.hub().desk_push_answered(json!({ "desk": project, "top": top, "starts": [] }), true);
        w.settle();
        assert_eq!(crate::db::push_waits().len(), 1);
        let was = git(&bare, &["rev-parse", "main"]);
        if more {
            git(&dir, &["commit", "-q", "--allow-empty", "-m", "one more"]);
        }
        mended(&dir, &bare);
        desk_goes_by(&w, 2);
        assert_eq!(git(&bare, &["rev-parse", "main"]) != was, !more, "more landed: {more}");
        assert!(crate::db::push_waits().is_empty());
    }
}
