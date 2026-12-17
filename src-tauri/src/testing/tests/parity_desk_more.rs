//! The Desk on Pi and Codex as on Claude (#1714), continued from parity_desk.rs: a hosted Pi's command your allowed
//! commands name runs without a card; a Pi or Codex holder started on a machine has its lead told which allowed
//! commands stayed on this Mac; a cold Pi or Codex holder is listed for new work while it's small enough to wake, and
//! woken for it; a loop on Pi stops past its spend.

use super::desk::{ends, sent_to, summary};
use super::desk_commit::item;
use super::desk_pi::desk_of;
use super::parity_desk::{answered, ask};
use crate::clock::now_ms;
use crate::hosted::{Agent, AskKind, HostedEvent, Start};
use crate::ipc::{start_session_with, StartOpts};
use crate::testing::{until, World};
use serde_json::json;

/// A hosted session of `agent` named `name` in the World's folder, at its prompt.
fn hosted(w: &World, agent: &str, name: &str) -> String {
    let opts = StartOpts { hosted: true, ..Default::default() };
    let r = start_session_with(w.hub(), agent, &w.home().to_string_lossy(), "hi", name, &opts).unwrap();
    let sid = r["session_id"].as_str().unwrap().to_string();
    w.hosted_says(&sid, HostedEvent::Taken { text: "hi".into() });
    ends(w, &sid, "Hi.");
    sid
}

#[test]
fn a_hosted_pis_command_your_allowed_commands_name_runs_without_a_card() {
    let w = World::new();
    let (project, _) = desk_of(&w, Agent::Claude);
    let here = w.hub().desk_folder(&project).expect("the Desk's folder here");
    std::fs::create_dir_all(std::path::Path::new(&here).join(".claude")).unwrap();
    std::fs::write(std::path::Path::new(&here).join(".claude/settings.local.json"), json!({ "permissions": { "allow": ["Bash(make check)"] } }).to_string()).unwrap();
    let sid = hosted(&w, "pi", "fixer");
    let it = w.hub().desk_add(&project, "bug", "Header", "", None).unwrap();
    w.hub().desk_give(&it.id, &sid).unwrap();
    w.settle();
    w.hosted_says(&sid, ask("p1", AskKind::Permission, "bash", json!({ "command": "make check" }), ""));
    until("the allowed command answered", || answered(&w, "p1").is_some());
    assert_eq!(answered(&w, "p1").unwrap().0, "allow", "answered yes at once");
    w.hosted_says(&sid, ask("p2", AskKind::Permission, "bash", json!({ "command": "make deploy" }), ""));
    w.hosted_says(&sid, ask("p3", AskKind::Permission, "bash", json!({ "command": "make check && rm -rf x" }), ""));
    w.settle();
    assert!(answered(&w, "p2").is_none(), "one they don't name waits on you");
    assert!(answered(&w, "p3").is_none(), "a chain with a part they don't name waits on you");
    assert_eq!(w.snapshot().cards_of(&sid).len(), 2, "both on cards");
}

/// An item routed to a new `agent` on another machine: the allowed commands naming this Mac's folders stay here and its
/// lead is told which; those that went with it answer its asks there.
fn machine_note(agent: &str, tool: &str) {
    let w = World::new();
    let ((dir, _, there, project, _, _), _ssh) = super::desk_remote::routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    std::fs::create_dir_all(dir.join(".claude")).unwrap();
    std::fs::write(dir.join(".claude/settings.local.json"), json!({ "permissions": { "allow": ["Bash(make check)", "Bash(cat ~/notes.txt)"] } }).to_string()).unwrap();
    ends(&w, &lead, &format!("ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> new | on: box | in: {} | agent: {agent} | why: there", there.display()));
    w.advance(1000);
    let it = item(&w, &project, "Footer jumps");
    let h = it["holder"]["sid"].as_str().unwrap_or_else(|| panic!("no holder: {it}")).to_string();
    let l = w.hosted.launched().pop().unwrap();
    assert_eq!((Some(l.agent), l.machine.as_str()), (Agent::named(agent), "box"), "{l:?}");
    let id = it["id"].as_str().unwrap();
    let told = sent_to(&w, &lead).into_iter().find(|t| t.contains(&format!("#{id} started on box"))).unwrap_or_else(|| panic!("its lead not told: {:?}", sent_to(&w, &lead)));
    let note = told.lines().find(|l| l.contains("kept here, so its sessions there ask before them")).unwrap_or_else(|| panic!("no note: {told}"));
    assert!(note.contains("Bash(cat ~/notes.txt)") && !note.contains("make check"), "{note}");
    w.hosted_says(&h, ask("m1", AskKind::Permission, tool, json!({ "command": "make check" }), ""));
    until("the allowed command answered", || answered(&w, "m1").is_some());
    assert_eq!(answered(&w, "m1").unwrap().0, "allow");
    w.hosted_says(&h, ask("m2", AskKind::Permission, tool, json!({ "command": "cat ~/notes.txt" }), ""));
    w.settle();
    assert!(answered(&w, "m2").is_none(), "kept here: it asks you");
}

#[test]
fn a_pi_holder_on_a_machine_has_its_lead_told_which_allowed_commands_stayed_here() {
    machine_note("pi", "bash");
}

#[test]
fn a_codex_holder_on_a_machine_has_its_lead_told_which_allowed_commands_stayed_here() {
    machine_note("codex", "Bash");
}

/// Session `sid`'s cache ran out a minute ago, at `tokens`.
fn cold(w: &World, sid: &str, tokens: u64) {
    w.hub().write(|st| st.insight.insert(sid.to_string(), json!({ "tokens": tokens, "until_ms": now_ms() - 60_000 })));
}

/// A cold holder of `agent` small enough to wake is listed for new work, and woken for the item routed to it; one too
/// big is counted, not listed, and marked when it holds an item.
fn cold_holder(agent: &str) {
    let w = World::new();
    let (project, lead) = desk_of(&w, Agent::Claude);
    let h = hosted(&w, agent, "fixer");
    w.hub().desk_set_member(&project, &h, true).unwrap();
    let short: String = h.chars().take(8).collect();
    cold(&w, &h, 150_000);
    let s = summary(&w, &project);
    assert!(s.contains(&format!("sid:{short}")) && !s.contains("cold: no new work"), "small enough to wake: {s}");
    // Its process ended with its cache; routed new work, it's woken where it left off.
    w.hosted.exits(&h);
    w.settle();
    let before = w.hosted.launched().len();
    ends(&w, &lead, "ITEM: bug | Header jumps | done when: it stays put\nROUTE: #new -> fixer | why: it knows the header");
    w.advance(1000);
    w.settle();
    let launched = w.hosted.launched();
    assert!(launched.len() > before, "woken for its item");
    let l = launched.last().unwrap();
    assert_eq!(Some(l.agent), Agent::named(agent));
    assert!(matches!(l.start, Start::Resume(_)), "resumed, not a new one: {:?}", l.start);
    let id = item(&w, &project, "Header jumps")["id"].as_str().unwrap().to_string();
    assert!(sent_to(&w, &h).iter().any(|t| t.contains(&format!("#{id}"))), "its item reached it");

    // Too big: holding an item, listed and marked; holding nothing, only counted.
    cold(&w, &h, 205_000);
    let s = summary(&w, &project);
    let line = s.lines().find(|l| l.contains(&format!("sid:{short}"))).unwrap_or_else(|| panic!("listed: {s}"));
    assert!(line.contains("cold: no new work"), "{line}");
    w.hub().write(|st| st.desk.item_mut(&id).unwrap().holder = None);
    let s = summary(&w, &project);
    assert!(!s.contains(&format!("sid:{short}")) && s.contains("cold sessions too big for new work"), "{s}");
}

#[test]
fn a_cold_pi_holder_is_woken_for_new_work_unless_its_too_big() {
    cold_holder("pi");
}

#[test]
fn a_cold_codex_holder_is_woken_for_new_work_unless_its_too_big() {
    cold_holder("codex");
}

/// Pi says what each reply cost (hosted/pi.rs adds them up): a loop on Pi counts it and stops past its spend.
#[test]
fn a_loop_on_pi_stops_past_its_spend() {
    use super::loops::loops_more::{now, repo, start, takes, turn_ends_at};
    let w = World::new();
    let dir = repo(&w, "proj", "feature");
    let run = start(&w, &dir, |l| {
        l.more.agent = "pi".into();
        l.more.spend_usd = 5.0;
    });
    assert_eq!(w.hosted.launched().last().unwrap().agent, Agent::Pi);
    turn_ends_at(&w, &run.session_id, 2.0);
    assert_eq!(now(&run.id).round, 2);
    takes(&w, &run.session_id);
    std::fs::write(std::path::Path::new(&dir).join("a.txt"), "x").unwrap();
    turn_ends_at(&w, &run.session_id, 5.5);
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.stop.as_str()), ("stopped", "spend"), "{}", r.why);
    assert!((r.spent_usd - 5.5).abs() < 1e-9, "{}", r.spent_usd);
}
