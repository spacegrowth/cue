//! The Desk's lead and each session's context (desk/hub/core/desk.rs, desk/hub/lead/run.rs): what the lead sees of each session's
//! size and cache, that Cue hands none of them off by itself (#1071), and the lead's CONTEXT lines.

use super::desk::desk;
use crate::desk::parse::{lines, Line};
use crate::testing::World;
use serde_json::{json, Value};

#[test]
fn a_context_line_names_a_session_or_me_and_what_to_do() {
    let text = "CONTEXT: web-ui -> keep | why: its next item needs the detail\n- **CONTEXT: me → Keep**\nCONTEXT: <session|me> -> keep | why: …\nCONTEXT: web-ui";
    assert_eq!(
        lines(text),
        vec![
            Line::Context { who: "web-ui".into(), what: "keep".into(), why: "its next item needs the detail".into() },
            Line::Context { who: "me".into(), what: "keep".into(), why: String::new() },
        ]
    );
}

/// Project "shop"'s folder, made in the World's home (a fresh session is started in it).
fn shop_dir(w: &World) -> std::path::PathBuf {
    let d = w.home().join("shop");
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A hook session `sid` of project "shop" in tmux pane %`sid` (its box empty), its last reply `left_ms` before its
/// hour's cache runs out with `context` tokens, at its prompt.
fn shop_session(w: &World, sid: &str, left_ms: u64, context: u64) {
    let a = w.session(sid).in_folder(&shop_dir(w)).in_tmux(&format!("%{sid}"));
    a.transcript().cached_reply(3_600_000 - left_ms, context, 3600);
    a.stop("Still to do: the rest of it.");
    w.terminal.pane(sid, |p| p.screen = Some("────────\n❯ \n────────".into()));
}

/// "shop"'s lead (lead01) says `text` at its turn's end.
fn shop_lead_says(w: &World, text: &str) {
    w.session("lead01").in_folder(&shop_dir(w)).in_tmux("%lead01").stop(text);
}

/// The project "shop"'s sessions go under, with its lead (lead01), an item held by webui1, and idle01 on the Desk too
/// (holding nothing), when it was started.
fn shop_desk(w: &World) -> String {
    let project = w.snapshot().session("lead01")["project"].as_str().unwrap().to_string();
    w.hub().desk_put_lead(&project, "lead01", "lead");
    w.hub().desk_add(&project, "bug", "Header", "", Some("webui1")).unwrap();
    if w.snapshot().find("idle01").is_some() {
        w.hub().desk_set_member(&project, "idle01", true).unwrap();
    }
    project
}

fn decisions(w: &World, project: &str) -> Vec<Value> {
    desk(w, project)["decisions"].as_array().cloned().unwrap_or_default()
}

/// Cue hands no Desk session off by itself (#1071): the lead sees sizes, never "Cue will hand off".
const WILL_HAND_OFF: &str = "Cue will hand off";

#[test]
fn the_lead_sees_sizes_with_no_hand_off_by_cue_and_can_say_keep() {
    let w = World::new();
    shop_session(&w, "lead01", 20 * 60_000, 90_000);
    shop_session(&w, "webui1", 12 * 60_000, 142_000);
    shop_session(&w, "idle01", 30 * 60_000, 160_000);
    let project = shop_desk(&w);
    let lead_summary = || w.hub().desk_summary(&project, "lead01", false).0;
    w.tick(true);
    let s = lead_summary();
    assert!(s.contains("sid:webui1, idle, 142k)"), "{s}");
    assert!(s.contains("sid:idle01, idle, 160k)"), "{s}");
    assert!(!s.contains("90k") && !s.contains(WILL_HAND_OFF), "{s}");

    // The lead's CONTEXT line still works: recorded, and its call can be undone.
    shop_lead_says(&w, "Leave it.\nCONTEXT: webui1 -> keep | why: its next item needs the detail");
    let d = decisions(&w, &project);
    assert_eq!((d[0]["by"].as_str(), d[0]["text"].as_str(), d[0]["why"].as_str(), d[0]["undo"].as_str()), (Some("shop"), Some("Kept shop's context as it is"), Some("its next item needs the detail"), Some("can")), "{d:?}");
    assert!(lead_summary().contains("sid:webui1, idle, 142k)"), "{}", lead_summary());
    w.hub().desk_undo(d[0]["id"].as_str().unwrap()).unwrap();
    w.settle();
    assert!(lead_summary().contains("sid:webui1, idle, 142k)") && !lead_summary().contains(WILL_HAND_OFF), "undone: still no hand-off by Cue: {}", lead_summary());

    // Its next turns, with the keep over: still nothing says Cue will hand it off.
    w.advance(50 * 60_000); // (its reply is dated 48 minutes back)
    next_turn(&w, "webui1", "m2", 12 * 60_000, 142_000);
    w.tick(true);
    assert!(lead_summary().contains("sid:webui1, idle, 142k)") && !lead_summary().contains(WILL_HAND_OFF), "{}", lead_summary());
}

/// Session `sid` works a turn and ends it with reply `id`, `left_ms` before its hour's cache runs out.
fn next_turn(w: &World, sid: &str, id: &str, left_ms: u64, context: u64) {
    let a = w.session(sid).in_folder(&shop_dir(w)).in_tmux(&format!("%{sid}"));
    a.prompt("go on");
    a.transcript().cached_reply_as(id, 3_600_000 - left_ms, context, 3600);
    a.stop("Still to do: the rest of it.");
}

#[test]
fn a_keep_said_while_a_session_works_is_recorded_and_cue_still_hands_nothing_off() {
    let w = World::new();
    shop_session(&w, "lead01", 20 * 60_000, 90_000);
    shop_session(&w, "webui1", 12 * 60_000, 142_000);
    let project = shop_desk(&w);
    let lead_summary = || w.hub().desk_summary(&project, "lead01", false).0;
    w.session("webui1").in_folder(&shop_dir(&w)).in_tmux("%webui1").prompt("go on");
    w.advance(1_000);
    shop_lead_says(&w, "CONTEXT: webui1 -> keep | why: next item builds on it");
    assert_eq!(decisions(&w, &project)[0]["undo"], "can");
    for id in ["m2", "m3"] {
        w.advance(50 * 60_000); // (its reply is dated 48 minutes back)
        next_turn(&w, "webui1", id, 12 * 60_000, 142_000);
        w.tick(true);
        assert!(lead_summary().contains("sid:webui1, idle, 142k)") && !lead_summary().contains(WILL_HAND_OFF), "{}", lead_summary());
    }
}

/// Waits (up to 5s) for Cue's ask for a note typed into `sid`'s pane, off the tick's thread.
fn asked_for_a_note(w: &World, sid: &str) -> Option<String> {
    let t0 = std::time::Instant::now();
    loop {
        let typed = w.terminal.typed(sid).into_iter().find(|t| t.contains("Hand off: write a short note"));
        if typed.is_some() || t0.elapsed().as_secs() >= 5 {
            w.settle();
            return typed;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// Nothing Cue did by itself on the Desk: no "Asked … for a hand-off note", no "Handed … off".
fn by_cue(w: &World, project: &str) -> Vec<Value> {
    decisions(w, project).into_iter().filter(|d| d["by"] == "Cue").collect()
}

#[test]
fn cue_never_asks_a_desk_session_or_its_lead_for_a_note_as_their_cache_runs_out() {
    let w = World::new();
    shop_session(&w, "lead01", 60_000, 150_000);
    shop_session(&w, "webui1", 60_000, 142_000);
    shop_session(&w, "idle01", 60_000, 160_000);
    let project = shop_desk(&w);
    // Working on its item, at the size the old rule asked from (50k).
    w.hub().desk_add(&project, "bug", "Footer", "", Some("idle01")).unwrap();
    w.tick(true);
    for sid in ["webui1", "lead01", "idle01"] {
        assert!(asked_for_a_note(&w, sid).is_none(), "{sid}: {:?}", w.terminal.typed(sid));
        assert!(crate::db::handoff(sid).is_none(), "{sid}");
    }
    w.tick(true);
    assert!(by_cue(&w, &project).is_empty(), "{:?}", by_cue(&w, &project));
    assert!(!w.hub().desk_summary(&project, "lead01", false).0.contains(WILL_HAND_OFF));
}

#[test]
fn without_a_lead_a_session_holding_an_item_is_left_as_before() {
    let w = World::new();
    shop_session(&w, "webui1", 60_000, 142_000);
    let project = w.snapshot().session("webui1")["project"].as_str().unwrap().to_string();
    w.hub().desk_add(&project, "bug", "Header", "", Some("webui1")).unwrap();
    w.tick(true);
    w.settle();
    assert!(w.terminal.typed("webui1").is_empty() && crate::db::handoff("webui1").is_none());
}

#[test]
fn a_desk_session_and_its_lead_over_the_old_mark_go_on_in_their_own_chat() {
    let w = World::new();
    shop_session(&w, "lead01", 40 * 60_000, 190_000);
    shop_session(&w, "webui1", 40 * 60_000, 185_000);
    let project = shop_desk(&w);
    w.tick(true);
    assert!(asked_for_a_note(&w, "webui1").is_none(), "{:?}", w.terminal.typed("webui1"));
    assert!(asked_for_a_note(&w, "lead01").is_none(), "{:?}", w.terminal.typed("lead01"));
    w.tick(true);
    assert!(by_cue(&w, &project).is_empty(), "{:?}", by_cue(&w, &project));
    assert_eq!(desk(&w, &project)["items"][0]["holder"]["sid"], "webui1");
    assert_eq!(desk(&w, &project)["lead"]["sid"], "lead01");
}

#[test]
fn a_hand_off_note_a_desk_session_writes_starts_no_new_session() {
    let w = World::new();
    shop_session(&w, "lead01", 40 * 60_000, 90_000);
    shop_session(&w, "webui1", 40 * 60_000, 185_000);
    let project = shop_desk(&w);
    // Its chat talks of a hand-off and it writes a note, unasked by Cue.
    let a = w.session("webui1").in_folder(&shop_dir(&w)).in_tmux("%webui1");
    a.prompt("Getting long: hand off when you're ready.");
    a.transcript().prompt("Getting long: hand off when you're ready.").tool_use("w1", "Write", json!({"file_path": "/r/HANDOFF-webui1.md", "content": "note"})).tool_result("w1");
    a.stop("Hand-off note in HANDOFF-webui1.md.");
    w.advance(2_000);
    w.tick(true);
    w.settle();
    assert!(crate::db::handoff("webui1").is_none_or(|k| k.next.is_empty()), "it didn't go on in a new session");
    assert!(w.hosted.sent().iter().all(|(sid, _)| sid == "webui1" || sid == "lead01"), "no session started: {:?}", w.hosted.sent());
    assert_eq!(desk(&w, &project)["items"][0]["holder"]["sid"], "webui1");
    assert!(by_cue(&w, &project).is_empty(), "{:?}", by_cue(&w, &project));
}


/// A session whose cache ran out over 60k is marked so the lead gives it no new work; a cold small one and a warm big
/// one (webui1) are not (docs/desk-routing-merged.md, rule 17).
#[test]
fn a_big_cold_session_is_marked_for_no_new_work() {
    let w = World::new();
    shop_session(&w, "lead01", 20 * 60_000, 90_000);
    shop_session(&w, "webui1", 30 * 60_000, 142_000);
    let d = shop_dir(&w);
    for (sid, context) in [("idle01", 95_000), ("small1", 40_000)] {
        let a = w.session(sid).in_folder(&d).in_tmux(&format!("%{sid}"));
        a.transcript().cached_reply(2 * 3_600_000, context, 3600);
        a.stop("Done.");
        w.terminal.pane(sid, |p| p.screen = Some("────────\n❯ \n────────".into()));
    }
    let project = shop_desk(&w);
    w.hub().desk_set_member(&project, "small1", true).unwrap();
    w.tick(true);
    let s = w.hub().desk_summary(&project, "lead01", false).0;
    // A session's route: its line, or its part of the one Older line (#363).
    let line = |sid: &str| s.lines().flat_map(|l| l.split("; ")).find(|l| l.contains(&format!("sid:{sid}"))).unwrap_or_default().to_string();
    // Holding nothing, it's only counted (#818): the lead can't route new work to it.
    assert!(line("idle01").is_empty() && s.contains("Also 1 cold sessions too big for new work, holding nothing"), "{s}");
    assert!(!line("small1").contains("cold") && !line("webui1").contains("cold"), "a small cold one and a warm one aren't marked: {s}");
    // Holding an item, it's listed and marked: its own send-backs can still go to it.
    w.hub().desk_add(&project, "bug", "Footer", "", Some("idle01")).unwrap();
    let s = w.hub().desk_summary(&project, "lead01", false).0;
    let line = |sid: &str| s.lines().find(|l| l.contains(&format!("sid:{sid}"))).unwrap_or_default().to_string();
    assert!(line("idle01").ends_with("sid:idle01, idle, 95k, cold: no new work)"), "{s}");
    assert!(crate::desk::LEAD_SKILL.contains("A session marked cold takes no new work"), "the lead's rules say what the mark means");
}
