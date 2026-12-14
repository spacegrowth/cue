//! Cold sessions close by themselves (hub/close_cold.rs, #1604): a session Cue runs, idle 3 days (1 day at the Desk's
//! cold mark) with no open item, closes as Close does, its chat kept under Closed. Not until you said yes once; never
//! one starred, pinned, a Desk's lead, asking you, holding an item, or in a terminal.

use crate::desk::{DeskItem, Holder};
use crate::hosted::HostedEvent;
use crate::ipc::{start_session_with, StartOpts};
use crate::testing::{Transcript, World};
use serde_json::json;

const HOUR: u64 = 3_600_000;
const DAY: u64 = 24 * HOUR;

/// A session Cue runs, idle at the end of a turn: its id.
fn idle(w: &World) -> String {
    let opts = StartOpts { hosted: true, perm: "auto".into(), ..Default::default() };
    let r = start_session_with(w.hub(), "claude", &w.home().to_string_lossy(), "go", "trial", &opts).unwrap();
    let sid = r["session_id"].as_str().unwrap().to_string();
    w.hosted_says(&sid, HostedEvent::Taken { text: "go".into() });
    Transcript::at(&w.hub().session_origin(&sid).unwrap().transcript_path).prompt("go");
    w.hosted_says(&sid, HostedEvent::TurnEnded { text: "Done.".into(), failed: false, cost_usd: 0.1, unprompted: false });
    w.settle();
    sid
}

fn yes() {
    crate::config::set("hosted.close_cold", json!(true)).unwrap();
}

fn open(w: &World, sid: &str) -> bool {
    w.hub().session_origin(sid).is_some()
}

#[test]
fn nothing_closes_until_you_say_yes_and_the_window_is_told_how_many_would() {
    let w = World::new();
    let sid = idle(&w);
    w.advance(4 * DAY);
    w.tick(true);
    assert!(open(&w, &sid), "not asked yet: nothing closes");
    assert_eq!(w.snapshot().0["close_due"], 1, "the window has the count to ask you with");
    crate::config::set("hosted.close_cold", json!(false)).unwrap();
    w.tick(true);
    w.hub().changed();
    assert!(open(&w, &sid), "you said no");
    assert_eq!(w.snapshot().0["close_due"], 0, "answered: not asked again");
    yes();
    w.tick(true);
    assert!(!open(&w, &sid), "closed");
    assert!(w.snapshot().ended().contains(&sid), "under Closed, its record kept");
}

#[test]
fn a_cold_session_closes_after_three_days_or_one_at_the_desks_cold_mark() {
    let w = World::new();
    yes();
    let small = idle(&w);
    let big = idle(&w);
    w.advance(DAY + HOUR);
    let gone = crate::clock::now_ms() - 1;
    w.hub().write(|st| {
        st.insight.insert(small.clone(), json!({ "tokens": 80_000, "until_ms": gone }));
        st.insight.insert(big.clone(), json!({ "tokens": 240_000, "until_ms": gone }));
    });
    // (Not the whole tick: its cache read puts the sizes its logs say back.)
    w.hub().close_cold();
    assert!(!open(&w, &big), "a day idle and too big to wake for new work: closed");
    assert!(open(&w, &small), "a day idle and small: the Desk may still wake it");
    w.advance(2 * DAY);
    w.tick(true);
    assert!(!open(&w, &small), "three days idle: closed");
}

#[test]
fn starred_pinned_a_leads_asking_or_holding_an_item_never_closes() {
    let w = World::new();
    yes();
    let (starred, pinned, lead, holder, checking, done) = (idle(&w), idle(&w), idle(&w), idle(&w), idle(&w), idle(&w));
    w.hub().set_starred(&starred, true);
    w.hub().set_pinned(&pinned, true);
    let held = |id: &str, sid: &str, state: &str| DeskItem { id: id.into(), project: "trial".into(), kind: "task".into(), title: id.into(), state: state.into(), holder: Some(Holder { kind: "session".into(), sid: sid.into(), ..Default::default() }), ..Default::default() };
    w.hub().write(|st| {
        st.desk.lead.insert("trial".into(), crate::desk::Lead { sid: lead.clone(), name: "lead".into(), ..Default::default() });
        st.desk.items.push(held("1", &holder, "working"));
        st.desk.items.push(held("2", &checking, "to_check"));
        st.desk.items.push(held("3", &done, "done"));
    });
    w.advance(5 * DAY);
    w.tick(true);
    for (sid, why) in [(&starred, "starred"), (&pinned, "pinned"), (&lead, "a Desk's lead"), (&holder, "holds an open item"), (&checking, "its item waits for your check")] {
        assert!(open(&w, sid), "{why}: stays open");
    }
    assert!(!open(&w, &done), "its item is done: closes");
}

/// #1640: a session pinned on the Desk stays pinned when Cue restarts, and still never closes by itself.
#[test]
fn a_pin_is_kept_across_a_restart_and_still_keeps_it_open() {
    let mut w = World::new();
    yes();
    let sid = idle(&w);
    w.hub().set_pinned(&sid, true);
    let pinned = |w: &World| w.hub().read(|st| st.sessions.get(&sid).map(|s| s.pinned_ms).unwrap_or(0));
    let at = pinned(&w);
    assert!(at > 0);
    w.relaunch();
    assert_eq!(pinned(&w), at, "kept with the session, from when it was pinned");
    w.advance(5 * DAY);
    w.tick(true);
    assert!(open(&w, &sid), "pinned: stays open");
    w.hub().set_pinned(&sid, false);
    assert_eq!(pinned(&w), 0, "unpinned");
}

#[test]
fn a_session_in_a_terminal_never_closes_by_itself() {
    let w = World::new();
    w.session("t").running_as(4242).prompt("one").stop("Done.");
    w.advance(5 * DAY);
    w.hub().changed();
    let s = w.snapshot();
    assert!(s.session_ids().contains(&"t".to_string()));
    assert_eq!(s.0["close_due"], 0, "its process is its terminal's: never one to close");
}

#[test]
fn closing_ends_its_agent_by_the_port_that_started_it() {
    let w = World::new();
    yes();
    let sid = idle(&w);
    w.advance(4 * DAY);
    w.tick(true);
    assert!(!open(&w, &sid));
    assert!(w.hosted.closed().contains(&sid), "its agent was ended by the port that started it");
}

#[test]
fn closed_counts_every_closed_session_though_only_the_newest_thirty_are_listed() {
    let w = World::new();
    yes();
    let sids: Vec<String> = (0..35).map(|_| idle(&w)).collect();
    let project = w.snapshot().session(&sids[0])["project"].as_str().unwrap().to_string();
    w.advance(4 * DAY);
    w.tick(true);
    w.tick(true);
    assert!(sids.iter().all(|s| !open(&w, s)), "all 35 closed, 20 a tick");
    assert_eq!(w.snapshot().ended().len(), 30, "Closed lists the newest thirty");
    let ids = w.hub().closed_ids(30 * DAY);
    assert!(sids.iter().all(|s| ids.iter().any(|[id, p]| id == s && *p == project)), "its count has every one, by project: {}", ids.len());
}
