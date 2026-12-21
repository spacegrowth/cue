//! The Desk's lead and each session's context (desk/hub/core/desk.rs, desk/hub/lead/run.rs): what the lead sees of each session's
//! size and cache, what Cue will do with it, and the lead's CONTEXT lines.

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

#[test]
fn the_lead_sees_context_for_pending_handoffs_and_can_say_keep() {
    let w = World::new();
    shop_session(&w, "lead01", 20 * 60_000, 90_000);
    shop_session(&w, "webui1", 12 * 60_000, 242_000);
    shop_session(&w, "idle01", 30 * 60_000, 260_000);
    let project = shop_desk(&w);
    let lead_summary = || w.hub().desk_summary(&project, "lead01", false).0;
    w.tick(true);
    let s = lead_summary();
    assert!(s.contains("sid:webui1, idle, 242k, Cue will compact it when its cache runs out)"), "{s}");
    assert!(s.contains("sid:idle01, idle, 260k)"), "{s}");
    assert!(!s.contains("90k"), "{s}");

    // The lead says keep: Cue won't, and the lead's call can be undone.
    shop_lead_says(&w, "Leave it.\nCONTEXT: webui1 -> keep | why: its next item needs the detail");
    let d = decisions(&w, &project);
    assert_eq!((d[0]["by"].as_str(), d[0]["text"].as_str(), d[0]["why"].as_str(), d[0]["undo"].as_str()), (Some("shop"), Some("Kept shop's context as it is"), Some("its next item needs the detail"), Some("can")), "{d:?}");
    assert!(lead_summary().contains("sid:webui1, idle, 242k)"), "{}", lead_summary());
    w.hub().desk_undo(d[0]["id"].as_str().unwrap()).unwrap();
    w.settle();
    assert!(lead_summary().contains("242k, Cue will compact it when its cache runs out)"), "undone: Cue's rule again");

    // Kept again while it waits: for this wait only; its next turn ends it.
    shop_lead_says(&w, "CONTEXT: webui1 -> keep");
    assert!(lead_summary().contains("sid:webui1, idle, 242k)"), "{}", lead_summary());
    w.advance(50 * 60_000); // (its reply is dated 48 minutes back: after the keep)
    next_turn(&w, "webui1", "m2", 12 * 60_000, 242_000);
    w.tick(true);
    assert!(lead_summary().contains("242k, Cue will compact it when its cache runs out)"), "{}", lead_summary());
}

/// Session `sid` works a turn and ends it with reply `id`, `left_ms` before its hour's cache runs out.
fn next_turn(w: &World, sid: &str, id: &str, left_ms: u64, context: u64) {
    let a = w.session(sid).in_folder(&shop_dir(w)).in_tmux(&format!("%{sid}"));
    a.prompt("go on");
    a.transcript().cached_reply_as(id, 3_600_000 - left_ms, context, 3600);
    a.stop("Still to do: the rest of it.");
}

#[test]
fn a_keep_said_while_a_session_works_covers_its_wait_after_that_turn() {
    let w = World::new();
    shop_session(&w, "lead01", 20 * 60_000, 90_000);
    shop_session(&w, "webui1", 12 * 60_000, 242_000);
    let project = shop_desk(&w);
    let lead_summary = || w.hub().desk_summary(&project, "lead01", false).0;
    w.session("webui1").in_folder(&shop_dir(&w)).in_tmux("%webui1").prompt("go on");
    w.advance(1_000);
    shop_lead_says(&w, "CONTEXT: webui1 -> keep | why: next item builds on it");
    assert_eq!(decisions(&w, &project)[0]["undo"], "can");
    // Its turn ends after the keep: the wait that follows is the one kept.
    w.advance(50 * 60_000); // (its reply is dated 48 minutes back: after the keep)
    next_turn(&w, "webui1", "m2", 12 * 60_000, 242_000);
    w.tick(true);
    assert!(lead_summary().contains("sid:webui1, idle, 242k)"), "{}", lead_summary());
    // The turn after that ends it.
    w.advance(50 * 60_000); // (its reply is dated 48 minutes back: after the keep)
    next_turn(&w, "webui1", "m3", 12 * 60_000, 242_000);
    w.tick(true);
    assert!(lead_summary().contains("sid:webui1, idle, 242k, Cue will compact it when its cache runs out)"), "{}", lead_summary());
}

#[test]
fn cue_compacts_a_session_holding_an_item_in_place_as_its_cache_runs_out_and_its_desk_says_so() {
    let w = World::new();
    shop_session(&w, "lead01", 20 * 60_000, 90_000);
    shop_session(&w, "webui1", 60_000, 242_000);
    shop_session(&w, "idle01", 60_000, 260_000);
    let project = shop_desk(&w);
    w.tick(true);
    assert!(compacted(&w, "webui1").is_some(), "{:?}", w.terminal.typed("webui1"));
    assert!(compacted(&w, "idle01").is_none(), "it holds nothing");
    assert!(w.terminal.typed("webui1").iter().all(|t| !t.contains("Hand off:")), "no note asked");
    assert!(crate::db::handoff("webui1").is_none());
    assert!(w.hub().read(|st| st.sessions.compacting_since("webui1")) > 0, "shown as compacting");
    let by_cue = |w: &World| decisions(w, &project).into_iter().filter(|d| d["by"] == "Cue").collect::<Vec<_>>();
    let cue = by_cue(&w);
    assert_eq!(cue.len(), 1, "{cue:?}");
    assert_eq!((cue[0]["text"].as_str(), cue[0]["why"].as_str(), cue[0]["undo"].as_str()), (Some("Compacted shop in place"), Some("242k, cache ending"), Some("none")));
    w.tick(true);
    assert_eq!(by_cue(&w).len(), 1, "once per idle stretch");
    // Asked: its lead isn't told Cue will ask (again).
    let s = w.hub().desk_summary(&project, "lead01", false).0;
    assert!(!s.contains("→ Cue will"), "{s}");
}

#[test]
fn once_cue_has_tried_this_expiry_the_lead_is_not_told_it_will() {
    let w = World::new();
    shop_session(&w, "lead01", 20 * 60_000, 90_000);
    shop_session(&w, "webui1", 60_000, 242_000);
    let project = shop_desk(&w);
    // A draft of yours in Cue's box for it: the ask is held, and not tried again before its cache runs out.
    crate::db::set_draft("s:webui1", "half a thought", &json!([]));
    w.tick(true);
    w.settle();
    assert!(w.terminal.typed("webui1").is_empty());
    let s = w.hub().desk_summary(&project, "lead01", false).0;
    assert!(s.contains("sid:webui1, idle, 242k)"), "{s}");
}

#[test]
fn once_a_hand_off_was_sent_this_wait_the_lead_is_not_told_cue_will() {
    let w = World::new();
    shop_session(&w, "lead01", 20 * 60_000, 90_000);
    shop_session(&w, "webui1", 12 * 60_000, 242_000);
    let project = shop_desk(&w);
    w.tick(true);
    assert!(w.hub().desk_summary(&project, "lead01", false).0.contains("242k, Cue will compact it when its cache runs out"));
    crate::db::handoff_sent("webui1", "", false, 0);
    w.tick(true);
    let s = w.hub().desk_summary(&project, "lead01", false).0;
    assert!(s.contains("sid:webui1, idle, 242k)"), "{s}");
}

#[test]
fn without_a_lead_a_session_holding_an_item_is_left_as_before() {
    let w = World::new();
    shop_session(&w, "webui1", 60_000, 242_000);
    let project = w.snapshot().session("webui1")["project"].as_str().unwrap().to_string();
    w.hub().desk_add(&project, "bug", "Header", "", Some("webui1")).unwrap();
    w.tick(true);
    w.settle();
    assert!(w.terminal.typed("webui1").is_empty() && crate::db::handoff("webui1").is_none());
}

/// Waits (up to 5s) for Cue's compaction (cache_tick COMPACT_ASK) typed into `sid`'s pane, off the tick's thread.
fn compacted(w: &World, sid: &str) -> Option<String> {
    let t0 = std::time::Instant::now();
    loop {
        let typed = w.terminal.typed(sid).into_iter().find(|t| t.starts_with("/compact Keep:"));
        if typed.is_some() || t0.elapsed().as_secs() >= 5 {
            w.settle();
            return typed;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// Session `sid`'s compaction fails as Claude Code writes it (its command, then an error), and Cue sees it.
fn compaction_fails(w: &World, sid: &str) {
    let t = w.session(sid).in_folder(&shop_dir(w)).in_tmux(&format!("%{sid}")).transcript();
    t.prompt("<command-name>/compact</command-name>").prompt("<local-command-stderr>Error: Conversation too long to compact.</local-command-stderr>");
    w.advance(2_000);
    w.tick(true);
    assert!(w.hub().read(|st| st.desk.run.compact_failed.contains_key(sid)), "Cue saw it fail");
    w.tick(true);
}

/// Claude Code's own /compact fires no prompt hook: what's typed into `sid`'s pane is taken without one.
fn no_prompt_hook(w: &World, sid: &str) {
    w.terminal.pane(sid, |p| p.takes = crate::testing::terminal::Takes::Nothing);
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

/// Nothing for a session holding no work (#1132): one only on the Desk's list, and one whose item is done, are
/// left alone over the mark; the one holding an item not done is compacted.
#[test]
fn a_desk_session_holding_nothing_or_only_done_items_is_never_compacted_or_handed_off() {
    let w = World::new();
    shop_session(&w, "lead01", 20 * 60_000, 90_000);
    shop_session(&w, "webui1", 40 * 60_000, 405_000);
    shop_session(&w, "idle01", 40 * 60_000, 410_000);
    shop_session(&w, "done01", 40 * 60_000, 410_000);
    let project = shop_desk(&w);
    let id = w.hub().desk_add(&project, "bug", "Footer", "", Some("done01")).unwrap().id;
    w.hub().write(|st| st.desk.item_mut(&id).unwrap().state = "done".into());
    w.tick(true);
    assert!(compacted(&w, "webui1").is_some(), "it holds an item not done");
    for sid in ["idle01", "done01"] {
        assert!(w.terminal.typed(sid).is_empty(), "{sid}: {:?}", w.terminal.typed(sid));
        assert!(crate::db::handoff(sid).is_none(), "{sid}");
    }
}

/// #1291: under the worker's mark (400k) with its cache far from ending, nothing; over it, compacted in place, not
/// handed off; only once that compaction fails is it asked for a note and handed to a fresh session holding its item.
#[test]
fn a_desk_session_over_the_mark_compacts_in_place_and_is_handed_off_only_when_that_fails() {
    let w = World::new();
    shop_session(&w, "lead01", 20 * 60_000, 90_000);
    shop_session(&w, "webui1", 40 * 60_000, 405_000);
    shop_session(&w, "near01", 40 * 60_000, 390_000);
    let project = shop_desk(&w);
    w.hub().desk_add(&project, "bug", "Footer", "", Some("near01")).unwrap();
    no_prompt_hook(&w, "webui1");
    w.tick(true);
    assert!(compacted(&w, "webui1").is_some(), "over the mark: compacted in place");
    assert!(w.terminal.typed("near01").is_empty(), "390k, its cache warm: left as it is");
    assert!(crate::db::handoff("webui1").is_none(), "no note asked");
    let cue: Vec<Value> = decisions(&w, &project).into_iter().filter(|d| d["by"] == "Cue").collect();
    assert_eq!((cue[0]["text"].as_str(), cue[0]["why"].as_str(), cue[0]["item_id"].is_string()), (Some("Compacted shop in place"), Some("405k, over the 400k mark"), true), "{cue:?}");
    w.tick(true);
    w.settle();
    assert_eq!(w.terminal.typed("webui1").len(), 1, "compacted once");

    // Its compaction fails: now it's asked for a note, as Cue's fallback.
    compaction_fails(&w, "webui1");
    let ask = asked_for_a_note(&w, "webui1").expect("asked: its compacting failed");
    assert_eq!(crate::db::handoff("webui1").map(|k| k.ahead), Some(crate::ipc::AHEAD_FULL));
    let cue: Vec<Value> = decisions(&w, &project).into_iter().filter(|d| d["by"] == "Cue").collect();
    assert_eq!((cue[0]["text"].as_str(), cue[0]["why"].as_str()), (Some("Asked shop for a hand-off note"), Some("405k, compacting failed")), "{cue:?} (newest first)");

    // Its ask's turn: it writes the note, and its turn ends.
    let a = w.session("webui1").in_folder(&shop_dir(&w)).in_tmux("%webui1");
    a.prompt(&ask);
    let t = a.transcript();
    t.prompt(&ask).tool_use("w1", "Write", json!({"file_path": "/r/HANDOFF-webui1.md", "content": "note"})).tool_result("w1").final_reply("Note in HANDOFF-webui1.md.");
    a.stop("Note in HANDOFF-webui1.md.");
    w.advance(2_000);
    let k = crate::db::handoff("webui1").unwrap();
    assert!(!k.next.is_empty(), "it went on in a new session: {:?} {:?} {:?}", k.note, crate::db::insight_events_of("webui1"), decisions(&w, &project));
    let first = w.hosted.sent().into_iter().filter(|(s, _)| *s == k.next).map(|(_, t)| t).next().unwrap_or_default();
    assert!(first.contains("HANDOFF-webui1.md"), "started from its note: {first}");
    let item = &desk(&w, &project)["items"][0];
    assert_eq!(item["holder"]["sid"], k.next.as_str(), "the new session holds the item: {item}");
    let handed: Vec<Value> = decisions(&w, &project).into_iter().filter(|d| d["text"].as_str().is_some_and(|t| t.starts_with("Handed shop off to"))).collect();
    assert_eq!(handed.len(), 1, "{:?}", decisions(&w, &project));
    assert_eq!((handed[0]["call"].as_bool(), handed[0]["undo"].as_str()), (Some(true), Some("none")));
}

/// #1290, as on 12-02 at 10:48: the turn before Cue's ask ended just as the ask was typed, and that stop was taken for the
/// ask's own. A fresh session started while the old one was still writing its note; the lead then routed the item back
/// to the old one by name, which made it the holder again, and once its turn ended it was handed off a second time.
/// Now: only the ask's own turn's end hands it on, once; a route naming the old session goes to the one that took
/// over; and the old one, its later note aside, is never asked again.
#[test]
fn a_session_handed_off_is_handed_off_once_and_routes_to_it_go_to_its_successor() {
    let w = World::new();
    shop_session(&w, "lead01", 20 * 60_000, 90_000);
    shop_session(&w, "webui1", 40 * 60_000, 185_000);
    let project = shop_desk(&w);
    // Its compacting failed (#1291: the only way a worker is handed off now).
    w.hub().write(|st| st.desk.run.compact_failed.insert("webui1".into(), 1));
    let id = desk(&w, &project)["items"][0]["id"].as_str().unwrap().to_string();
    let handed = |w: &World| decisions(w, &project).into_iter().filter(|d| d["text"].as_str().is_some_and(|t| t.starts_with("Handed shop off to"))).count();
    let asks = |w: &World| w.terminal.typed("webui1").iter().filter(|t| t.contains("Hand off: write a short note")).count();
    w.tick(true);
    let ask = asked_for_a_note(&w, "webui1").expect("over the mark: asked");

    // The ask is in its log, and the stop of the turn before lands now: not the ask's turn, nothing is handed on.
    let a = w.session("webui1").in_folder(&shop_dir(&w)).in_tmux("%webui1");
    let t = a.transcript();
    t.prompt(&ask);
    a.stop("Review of the rig: commit.");
    w.advance(2_000);
    assert!(crate::db::handoff("webui1").is_some_and(|k| k.next.is_empty()), "still writing its note: no fresh session yet");
    assert_eq!(handed(&w), 0, "{:?}", decisions(&w, &project));
    assert_eq!(desk(&w, &project)["items"][0]["holder"]["sid"], "webui1");

    // The ask's own turn ends, its note written (a background agent of its still at work keeps it open): it goes on in
    // one fresh session, which holds the item.
    t.background_agent("ag1", "review the rig").tool_use("w1", "Write", json!({"file_path": "/r/HANDOFF-webui1.md", "content": "note"})).tool_result("w1").final_reply("Note in HANDOFF-webui1.md.");
    a.stop("Note in HANDOFF-webui1.md.");
    w.advance(2_000);
    let next = crate::db::handoff("webui1").map(|k| k.next).unwrap_or_default();
    assert!(!next.is_empty(), "went on in a fresh session: {:?}", decisions(&w, &project));
    assert_eq!(handed(&w), 1);
    assert_eq!(desk(&w, &project)["items"][0]["holder"]["sid"], next.as_str());
    assert!(w.snapshot().find("webui1").is_some(), "the old one is still open, as it was that day");

    // The lead routes the item to the old session by its id: it goes to the one that took over.
    shop_lead_says(&w, &format!("ROUTE: #{id} -> sid:webui1 | why: commit now"));
    w.settle();
    assert_eq!(desk(&w, &project)["items"][0]["holder"]["sid"], next.as_str(), "{}", desk(&w, &project)["items"][0]);

    // The old session goes on in its own chat, writes its note again and its turn ends: not handed off a second time.
    t.prompt("Note from the Desk lead: thanks.").tool_use("w2", "Write", json!({"file_path": "/r/HANDOFF-webui1.md", "content": "note 2"})).tool_result("w2").final_reply("Note updated.");
    a.stop("Note updated.");
    w.advance(2_000);
    w.tick(true);
    w.settle();
    assert_eq!(asks(&w), 1, "asked once: {:?}", w.terminal.typed("webui1"));
    assert_eq!(handed(&w), 1, "{:?}", decisions(&w, &project));
    assert_eq!(crate::db::handoff("webui1").map(|k| k.next), Some(next), "still linked to the one that took over");
}

#[test]
fn the_lead_compacts_in_place_at_200k_and_hands_its_desk_on_only_when_that_fails() {
    let w = World::new();
    shop_session(&w, "lead01", 40 * 60_000, 205_000);
    shop_session(&w, "webui1", 40 * 60_000, 90_000);
    let project = shop_desk(&w);
    no_prompt_hook(&w, "lead01");
    w.tick(true);
    assert!(compacted(&w, "lead01").is_some(), "the lead's own mark, 200k: compacted in place");
    assert!(compacted(&w, "webui1").is_none(), "under the mark");
    assert!(crate::db::handoff("lead01").is_none(), "no note asked");
    compaction_fails(&w, "lead01");
    let ask = asked_for_a_note(&w, "lead01").expect("its compacting failed: asked for a note");
    let a = w.session("lead01").in_folder(&shop_dir(&w)).in_tmux("%lead01");
    a.prompt(&ask);
    a.transcript().prompt(&ask).final_reply("I couldn't write it.");
    a.stop("I couldn't write it.");
    w.advance(2_000);
    let next = crate::db::handoff("lead01").map(|k| k.next).unwrap_or_default();
    assert!(!next.is_empty(), "no note: it starts fresh from its last reply, linked so it isn't asked again");
    assert_eq!(desk(&w, &project)["lead"]["sid"], next.as_str(), "{}", desk(&w, &project)["lead"]);
}

/// (#1362) The lead over its mark is compacted as soon as its turn ends, its cache still warm (it never goes quiet long
/// enough for its cache to run out), and once that's done it's sent the Desk's whole summary there and then, not with
/// your next message.
#[test]
fn the_lead_over_its_mark_compacts_between_turns_and_gets_its_desk_at_once() {
    let w = World::new();
    // Its last reply a minute ago: its hour's cache has 59 minutes left.
    shop_session(&w, "lead01", 59 * 60_000, 230_000);
    shop_session(&w, "webui1", 40 * 60_000, 90_000);
    let _project = shop_desk(&w);
    no_prompt_hook(&w, "lead01");
    w.tick(true);
    assert!(compacted(&w, "lead01").is_some(), "over 200k: compacted between turns, cache warm");
    let a = w.session("lead01").in_folder(&shop_dir(&w)).in_tmux("%lead01");
    a.compacting();
    w.advance(1_000);
    a.transcript().compact_boundary();
    w.tick(false);
    w.settle();
    let told: Vec<String> = w.terminal.typed("lead01").into_iter().filter(|t| t.contains(crate::desk::hub::lead::feed::LEAD_COMPACTED)).collect();
    assert_eq!(told.len(), 1, "{:?}", w.terminal.typed("lead01"));
    assert!(told[0].contains(crate::desk::ROUTING_GUIDANCE), "the whole Desk with its rules: {}", told[0]);
    w.tick(false);
    w.settle();
    assert_eq!(w.terminal.typed("lead01").iter().filter(|t| t.contains(crate::desk::hub::lead::feed::LEAD_COMPACTED)).count(), 1, "once");
}

/// A session whose cache ran out at 200k or more is marked so the lead gives it no new work; a cold one under 200k
/// (#1291: it was 60k) and a warm big one are not (docs/desk-routing-merged.md, rule 17).
#[test]
fn a_big_cold_session_is_marked_for_no_new_work() {
    let w = World::new();
    shop_session(&w, "lead01", 20 * 60_000, 90_000);
    shop_session(&w, "webui1", 30 * 60_000, 242_000);
    let d = shop_dir(&w);
    for (sid, context) in [("idle01", 205_000), ("small1", 195_000)] {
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
    assert!(line("idle01").ends_with("sid:idle01, idle, 205k, cold: no new work)"), "{s}");
    assert!(crate::desk::LEAD_SKILL.contains("A session marked cold takes no new work"), "the lead's rules say what the mark means");
}

/// #1853: one Limits value, the size from which a fresh session is cheaper, moves the lead's compaction mark and the
/// cold mark together; the holder's own row moves the size it's compacted at whatever its cache.
#[test]
fn the_desks_limits_move_where_sessions_are_compacted_and_marked_cold() {
    let w = World::new();
    shop_session(&w, "lead01", 40 * 60_000, 250_000);
    shop_session(&w, "webui1", 40 * 60_000, 450_000);
    let a = w.session("idle01").in_folder(&shop_dir(&w)).in_tmux("%idle01");
    a.transcript().cached_reply(2 * 3_600_000, 260_000, 3600);
    a.stop("Done.");
    w.terminal.pane("idle01", |p| p.screen = Some("────────\n❯ \n────────".into()));
    let project = shop_desk(&w);
    no_prompt_hook(&w, "lead01");
    no_prompt_hook(&w, "webui1");
    let too_big = |w: &World| w.hub().desk_summary(&project, "lead01", false).0.contains("Also 1 cold sessions too big for new work");

    // Raised: 250k is under the fresh-session size, 450k under the holder's mark.
    w.hub().desk_lands_set(&project, &json!({ "cold_max_k": 300, "compact_at_k": 500 })).unwrap();
    w.tick(true);
    w.settle();
    assert!(w.terminal.typed("lead01").is_empty() && w.terminal.typed("webui1").is_empty(), "under both marks: left as they are");
    assert!(!too_big(&w), "a 260k cold session isn't too big at 300k");

    // Lowered: the one value compacts the lead and marks the cold session; the holder's row compacts the holder.
    w.hub().desk_lands_set(&project, &json!({ "cold_max_k": 250, "compact_at_k": 425 })).unwrap();
    w.tick(true);
    assert!(compacted(&w, "lead01").is_some(), "the lead at the fresh-session size");
    assert!(compacted(&w, "webui1").is_some(), "the holder at its own mark");
    assert!(too_big(&w), "the cold session at the fresh-session size");
    let why: Vec<String> = decisions(&w, &project).into_iter().filter_map(|d| d["why"].as_str().map(String::from)).collect();
    assert!(why.iter().any(|y| y == "450k, over the 425k mark") && why.iter().any(|y| y == "250k, over the 250k mark"), "{why:?}");
}
