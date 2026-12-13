//! How many of a Desk's items work on each machine at once (#711, Desk settings → Machines): a machine at its number
//! takes no more; a new item goes to another place ticked, or waits and starts by itself once there's room. This
//! Mac's number is its folders for items of their own. Played with a machine ("box") whose git runs in place.

use super::desk_commit::{ends, item};
use super::desk_remote::{routed_there, with_remote};
use crate::testing::World;

// How many items at once on each machine (#711): a machine with its number at work takes no more; a new item goes to
// another place ticked, or waits and starts there by itself once one is done.

#[test]
fn a_machine_set_to_one_at_once_takes_one_item_and_the_next_waits_then_starts_there() {
    let w = World::new();
    let ((_, _, _, project, id, _), _ssh) = routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    w.hub().desk_lands_set(&project, &serde_json::json!({ "machines": ["box"], "machine_folders": { "box": "~/code/app" }, "machine_at_once": { "box": 1 } })).unwrap();
    let c: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(crate::server::cue_dir().join("config.json")).unwrap()).unwrap();
    assert_eq!(c.pointer(&format!("/project/machine/{project}/at_once/box")), Some(&serde_json::json!(1)), "{c}");
    let d = super::desk::desk(&w, &project);
    assert_eq!(d["machines"]["machines"][0]["at_once"], 1, "{}", d["machines"]);
    // Out of range is refused.
    assert!(w.hub().desk_lands_set(&project, &serde_json::json!({ "machine_at_once": { "box": 10 } })).is_err());
    // Box has one at work already (Header jumps): both new ones wait for room there, and the lead is told why.
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> new | why: next\nITEM: bug | Sidebar jumps | done when: it stays put\nROUTE: #new -> new | why: next");
    w.advance(1000);
    for t in ["Footer jumps", "Sidebar jumps"] {
        let it = item(&w, &project, t);
        assert!(it["holder"].is_null(), "box is full: {it}");
        assert_eq!((it["state"].as_str(), it["machine_wait"].as_str()), (Some("queued"), Some("box")), "{it}");
    }
    let summary = w.hub().desk_summary(&project, "", false).0;
    assert!(summary.contains("waiting for room on box"), "the lead is told why it waits: {summary}");
    // Started again meanwhile: it still waits.
    w.hub().desk_queue_tick();
    w.advance(1000);
    assert!(item(&w, &project, "Footer jumps")["holder"].is_null());
    let done = |id: &str| {
        let id = id.to_string();
        w.hub().write(|st| st.desk.item_mut(&id).unwrap().state = "done".into());
        w.hub().desk_queue_tick();
        w.advance(1000);
    };
    let started = |t: &str| item(&w, &project, t)["holder"]["sid"].as_str().is_some();
    // Header jumps is done: one of them starts on box by itself, the first waiting; the other still waits.
    done(&id);
    let (first, second) = if started("Footer jumps") { ("Footer jumps", "Sidebar jumps") } else { ("Sidebar jumps", "Footer jumps") };
    let now = item(&w, &project, first);
    assert!(started(first), "started once there was room: {now}");
    assert_eq!(now["machine"].as_str(), Some("box"), "{now}");
    assert!(now["machine_wait"].is_null(), "{now}");
    assert!(!started(second), "only one at once on box: {}", item(&w, &project, second));
    // That one is done too: the other starts.
    done(now["id"].as_str().unwrap());
    assert!(started(second), "{}", item(&w, &project, second));
}

#[test]
fn a_full_machine_sends_the_next_item_to_another_place_ticked() {
    let w = World::new();
    let ((_, _, _, project, id, _), _ssh) = routed_there(&w);
    // Box free: the item it had is done.
    w.hub().write(|st| st.desk.item_mut(&id).unwrap().state = "done".into());
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    w.hub().desk_lands_set(&project, &serde_json::json!({ "machines": ["box", ""], "machine_folders": { "box": "~/code/app" }, "machine_at_once": { "box": 1 } })).unwrap();
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> new | why: next\nITEM: bug | Sidebar jumps | done when: it stays put\nROUTE: #new -> new | why: next\nITEM: bug | Menu jumps | done when: it stays put\nROUTE: #new -> new | why: next");
    w.advance(1000);
    let on: Vec<String> = ["Footer jumps", "Sidebar jumps", "Menu jumps"]
        .iter()
        .map(|t| {
            let it = item(&w, &project, t);
            assert!(it["holder"]["sid"].as_str().is_some(), "started: {it}");
            it["machine"].as_str().unwrap_or("").to_string()
        })
        .collect();
    assert_eq!(on.iter().filter(|m| *m == "box").count(), 1, "one on box, the rest here: {on:?}");
}

// This Mac's slots are its folders for items of their own (#711): an item a new session took here waits in line for
// one; with a machine ticked for the Desk that has room, it goes to a new session there instead. One the lead routed
// to a session by name stays with it and waits there (#1240).

#[test]
fn an_item_waiting_for_a_folder_on_this_mac_moves_to_a_ticked_machine_with_room() {
    let w = World::new();
    let ssh = crate::testing::FakeSsh::new();
    ssh.host("box", crate::testing::RUNS_IT);
    crate::machines::add("box", "").unwrap();
    let top = |w: &World| {
        let out = String::from_utf8(std::process::Command::new(crate::safe_git::git_bin()).arg("-C").arg(w.home()).args(["worktree", "list", "--porcelain"]).output().unwrap().stdout).unwrap();
        out.lines().next().and_then(|l| l.strip_prefix("worktree ")).unwrap().to_string()
    };
    // This Mac's 3 folders all held: Header jumps, routed by name to cue-teams here, waits in line for one.
    let (_, project, id, h) = super::desk_commit::routed_with(&w, |w, _, dir| {
        with_remote(dir);
        w.hub().desk_hold_copies(&top(w), &[1, 2, 3]);
    }, |_, _, _| {});
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["tree_wait"].as_bool()), (Some("queued"), Some(true)), "{it}");
    let summary = w.hub().desk_summary(&project, "", false).0;
    assert!(summary.contains("waiting for a free copy of its repository on this Mac (3 of 3 held"), "the line names the machine: {summary}");
    // box ticked, one at once there: Header jumps still stays with cue-teams, in line here (#1240), and the lead's
    // Desk says why it waits; cue-teams isn't told to leave it.
    w.hub().desk_lands_set(&project, &serde_json::json!({ "machines": ["", "box"], "machine_folders": { "box": "~/code/app" }, "machine_at_once": { "box": 1 } })).unwrap();
    for _ in 0..4 {
        w.hub().desk_queue_tick();
        w.advance(1000);
    }
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["holder"]["sid"].as_str(), Some(h.as_str()), "a route by name stays with that session: {it}");
    assert_eq!((it["state"].as_str(), it["tree_wait"].as_bool()), (Some("queued"), Some(true)), "{it}");
    assert!(!w.hosted.sent().iter().any(|(s, t)| *s == h && t.contains(&format!("Desk item #{id}")) && t.contains("moved to a new session")), "cue-teams not moved off it");
    let summary = w.hub().desk_summary(&project, "", false).0;
    assert!(summary.contains("waiting for a free copy of its repository on this Mac"), "the lead sees why it waits: {summary}");
    // A new item Cue starts a session for here (box not ticked) waits in line too; ticking box moves it there.
    w.hub().desk_lands_set(&project, &serde_json::json!({ "machines": [""] })).unwrap();
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> new | why: next");
    w.advance(1000);
    let it = item(&w, &project, "Footer jumps");
    let started = it["holder"]["sid"].as_str().map(str::to_string);
    assert!(started.is_some() && it["tree_wait"] == true, "started here, in line for a folder: {it}");
    w.hub().desk_lands_set(&project, &serde_json::json!({ "machines": ["", "box"] })).unwrap();
    w.hub().desk_queue_tick();
    w.advance(1000);
    let it = item(&w, &project, "Footer jumps");
    assert!(it["holder"]["sid"].as_str().is_some() && it["holder"]["sid"].as_str() != started.as_deref(), "a new session took it: {it}");
    assert_eq!(it["machine"].as_str(), Some("box"), "{it}");
    let first = started.unwrap();
    assert!(w.hosted.sent().iter().any(|(s, t)| *s == first && t.contains("moved to a new session on box")), "its first session told");
    assert_eq!(item(&w, &project, "Header jumps")["holder"]["sid"].as_str(), Some(h.as_str()), "the named one still stays");
}

// Start now on an item waiting for room on a machine (#712): never past its number there unless you raise it first.
#[test]
fn start_now_on_an_item_waiting_for_room_on_a_machine_starts_it_only_once_you_raise_the_number() {
    let w = World::new();
    let ((_, _, _, project, _, _), _ssh) = routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    w.hub().desk_lands_set(&project, &serde_json::json!({ "machines": ["box"], "machine_folders": { "box": "~/code/app" }, "machine_at_once": { "box": 1 } })).unwrap();
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> new | why: next");
    w.advance(1000);
    let it = item(&w, &project, "Footer jumps");
    let id = it["id"].as_str().unwrap().to_string();
    assert_eq!((it["state"].as_str(), it["machine_wait"].as_str()), (Some("queued"), Some("box")), "{it}");
    assert_eq!((it["start_full"]["on"].as_str(), it["start_full"]["n"].as_u64()), (Some("box"), Some(1)), "the window warns first: {it}");
    // Start now anyway: refused, and it keeps waiting its turn.
    let no = w.hub().desk_item_act(&id, "start_now", "").unwrap_err();
    assert!(no.contains("box already has 1 of this Desk's items working at once"), "{no}");
    w.advance(1000);
    let it = item(&w, &project, "Footer jumps");
    assert!(it["holder"].is_null(), "{it}");
    assert_eq!((it["state"].as_str(), it["machine_wait"].as_str()), (Some("queued"), Some("box")), "{it}");
    // Raised: 2 at once on box, saved as Desk settings says it, and it starts there now.
    w.hub().desk_item_act(&id, "start_now_raise", "").unwrap();
    w.advance(1000);
    let c: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(crate::server::cue_dir().join("config.json")).unwrap()).unwrap();
    assert_eq!(c.pointer(&format!("/project/machine/{project}/at_once/box")), Some(&serde_json::json!(2)), "{c}");
    let it = item(&w, &project, "Footer jumps");
    assert!(it["holder"]["sid"].as_str().is_some(), "started: {it}");
    assert_eq!(it["machine"].as_str(), Some("box"), "{it}");
    assert!(it["start_full"].is_null(), "{it}");
}

// Where a waiting item starts is picked as it leaves the queue, not when it joined it (#776): it keeps only that it
// waits for room, and goes to whichever place frees up, not the one that looked best when it was queued.
#[test]
fn an_item_queued_while_its_first_machine_is_full_starts_on_another_that_frees_up() {
    let w = World::new();
    let ssh = crate::testing::FakeSsh::new();
    ssh.host("box", crate::testing::RUNS_IT);
    crate::machines::add("box", "").unwrap();
    let top = |w: &World| {
        let out = String::from_utf8(std::process::Command::new(crate::safe_git::git_bin()).arg("-C").arg(w.home()).args(["worktree", "list", "--porcelain"]).output().unwrap().stdout).unwrap();
        out.lines().next().and_then(|l| l.strip_prefix("worktree ")).unwrap().to_string()
    };
    // This Mac's 3 folders held; box (ticked first, one at once) takes Menu jumps: both full. (Header jumps, routed
    // to cue-teams by name, would stay with it first in line here, #1240: it's done.)
    let (_, project, header, _) = super::desk_commit::routed_with(&w, |w, _, dir| {
        with_remote(dir);
        w.hub().desk_hold_copies(&top(w), &[1, 2, 3]);
    }, |_, _, _| {});
    w.hub().write(|st| st.desk.item_mut(&header).unwrap().state = "done".into());
    w.hub().desk_lands_set(&project, &serde_json::json!({ "machines": ["box", ""], "machine_folders": { "box": "~/code/app" }, "machine_at_once": { "box": 1 } })).unwrap();
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    fill_box(&w, &project, &lead);
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> new | why: next");
    w.advance(1000);
    let it = item(&w, &project, "Footer jumps");
    let id = it["id"].as_str().unwrap().to_string();
    assert!(it["holder"].is_null(), "no room anywhere: {it}");
    assert_eq!((it["state"].as_str(), it["room_wait"].as_bool()), (Some("queued"), Some(true)), "{it}");
    // Shown: where it may start, in words, and no machine of its own.
    assert_eq!(it["machine_wait"].as_str(), Some("box or This Mac"), "{it}");
    assert!(it["machine"].as_str().unwrap_or("").is_empty(), "no machine picked while it waits: {it}");
    // Kept: only that it waits for room, no machine or session.
    let kept = w.hub().read(|st| st.desk.item(&id).cloned()).unwrap();
    assert!(kept.room_wait && kept.machine_wait.is_empty() && kept.next_for.is_none() && kept.on_machine.is_none() && kept.start_on.is_none(), "{kept:?}");
    assert!(w.hub().read(|st| !st.desk.run.start_machine.contains_key(&id)), "no start claimed while it waits");
    let summary = w.hub().desk_summary(&project, "", false).0;
    assert!(summary.contains("waiting for room on box or this Mac"), "{summary}");
    // A folder here is let go of (box, the first ticked, still full): it starts on this Mac.
    w.hub().desk_let_go_copy_quietly(2);
    w.hub().desk_queue_tick();
    w.advance(1000);
    let it = item(&w, &project, "Footer jumps");
    assert!(it["holder"]["sid"].as_str().is_some(), "started on the place that freed up: {it}");
    assert_eq!(it["machine"].as_str(), Some("This Mac"), "{it}");
    assert!(it["room_wait"].is_null() && it["machine_wait"].is_null(), "{it}");
}

// A route that names the machine keeps it (#776): waiting for room there, it doesn't start elsewhere that frees up.
#[test]
fn an_item_routed_on_a_named_machine_waits_for_room_there_only() {
    let w = World::new();
    let ssh = crate::testing::FakeSsh::new();
    ssh.host("box", crate::testing::RUNS_IT);
    crate::machines::add("box", "").unwrap();
    let top = |w: &World| {
        let out = String::from_utf8(std::process::Command::new(crate::safe_git::git_bin()).arg("-C").arg(w.home()).args(["worktree", "list", "--porcelain"]).output().unwrap().stdout).unwrap();
        out.lines().next().and_then(|l| l.strip_prefix("worktree ")).unwrap().to_string()
    };
    let (_, project, _, _) = super::desk_commit::routed_with(&w, |w, _, dir| {
        with_remote(dir);
        w.hub().desk_hold_copies(&top(w), &[1, 2, 3]);
    }, |_, _, _| {});
    w.hub().desk_lands_set(&project, &serde_json::json!({ "machines": ["box", ""], "machine_folders": { "box": "~/code/app" }, "machine_at_once": { "box": 1 } })).unwrap();
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    fill_box(&w, &project, &lead);
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> new | on: box | why: there");
    w.advance(1000);
    let it = item(&w, &project, "Footer jumps");
    assert_eq!((it["state"].as_str(), it["room_wait"].as_bool(), it["machine_wait"].as_str()), (Some("queued"), Some(true), Some("box")), "{it}");
    // This Mac frees up: it stays waiting for box, as the route said.
    w.hub().desk_let_go_copy_quietly(2);
    w.hub().desk_queue_tick();
    w.advance(1000);
    let it = item(&w, &project, "Footer jumps");
    assert!(it["holder"].is_null(), "still waits for box: {it}");
    assert_eq!(it["machine_wait"].as_str(), Some("box"), "{it}");
}

// A fresh session in place of a session named for an item (#1243, #1240) starts on that session's machine, not where
// the Desk shares out its new items: at once when it only waits for your check, and after its 20 minutes busy.

#[test]
fn a_fresh_session_for_a_named_session_starts_on_its_machine() {
    let w = World::new();
    let ssh = crate::testing::FakeSsh::new();
    ssh.host("box", crate::testing::RUNS_IT);
    crate::machines::add("box", "").unwrap();
    // Header jumps, routed to cue-teams on this Mac, waits for your check; box is ticked first, with room.
    let (_, project, header, h) = super::desk_commit::routed_with(&w, |_, _, dir| { with_remote(dir); }, |_, _, _| {});
    w.hub().write(|st| st.desk.item_mut(&header).unwrap().state = "to_check".into());
    w.hub().desk_lands_set(&project, &serde_json::json!({ "machines": ["box", ""], "machine_folders": { "box": "~/code/app" }, "machine_at_once": { "box": 2 } })).unwrap();
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    let here = |t: &str| {
        let it = item(&w, &project, t);
        assert!(it["holder"]["sid"].as_str().is_some_and(|s| s != h), "a fresh session took it: {it}");
        assert!(it["machine"].as_str().unwrap_or("").is_empty() || it["machine"] == "This Mac", "on cue-teams' machine, not box: {it}");
    };
    // At once: its session only waits for your check.
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> cue-teams | why: knows the page");
    w.advance(1000);
    here("Footer jumps");
    // After 20 minutes: its session is at work on another.
    w.hub().write(|st| st.desk.item_mut(&header).unwrap().state = "working".into());
    ends(&w, &lead, "ITEM: bug | Menu jumps | done when: it stays put\nROUTE: #new -> cue-teams | why: knows the page");
    w.advance(1000);
    assert_eq!(item(&w, &project, "Menu jumps")["state"].as_str(), Some("queued"));
    w.advance(20 * 60_000 + 1000);
    w.hub().desk_queue_tick();
    w.advance(1000);
    here("Menu jumps");
}

/// Box, one at once there, takes a new item (Menu jumps): full.
fn fill_box(w: &World, project: &str, lead: &str) {
    ends(w, lead, "ITEM: bug | Menu jumps | done when: it stays put\nROUTE: #new -> new | why: fill box");
    w.advance(1000);
    let it = item(w, project, "Menu jumps");
    assert_eq!(it["machine"].as_str(), Some("box"), "{it}");
    // Its one slot there taken (asking to trust the folder there or at work alike).
    let taken = w.hub().read(|st| crate::desk::hub::turn::slots::load(st, project, "box", ""));
    assert_eq!(taken, 1, "box full: {it}");
}
