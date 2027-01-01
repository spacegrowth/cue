//! A machine that goes away just before a Desk's new item starts there, or in the middle of its start (#2118): the
//! item waits, says the machine doesn't answer, and starts by itself once when it's back, a restart of Cue in between
//! or not. A start that fails for another reason still says so, and waits for nothing.

use super::desk_commit::{ends, item};
use super::desk_health::{free_on_box, set_disk};
use super::desk_remote::routed_there;
use crate::testing::{FakeSsh, World};
use serde_json::{json, Value};

/// A Desk whose new items start on `machines` (box's clone known), with an item started on box a moment ago, so Cue
/// has just heard from it: (its project, its lead, box).
pub(super) fn just_heard_from_box(w: &World, machines: Value) -> (String, String, FakeSsh) {
    let ((_, _, there, project, _, _), ssh) = routed_there(w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    free_on_box(&ssh, 50 * 1024 * 1024);
    ssh.host("box", &set_disk());
    let on = |m: Value| w.hub().desk_lands_set(&project, &json!({ "machines": m, "machine_folders": { "box": there.to_string_lossy() } })).unwrap();
    on(json!(["box"]));
    let it = files(w, &project, &lead, "Menu jumps");
    assert_eq!(it["machine"], "box", "{it}");
    on(machines);
    (project, lead, ssh)
}

pub(super) fn files(w: &World, project: &str, lead: &str, title: &str) -> Value {
    ends(w, lead, &format!("ITEM: bug | {title} | done when: it stays put\nROUTE: #new -> new | why: next"));
    w.advance(1000);
    item(w, project, title)
}

/// `n` minutes and a bit on, with Cue's ticks.
pub(super) fn minutes(w: &World, n: usize) {
    for _ in 0..n {
        w.advance(61_000);
        for _ in 0..2 {
            w.hub().desk_finish_tick();
            w.advance(1000);
        }
    }
}

pub(super) fn started(it: &Value) -> bool {
    it["holder"]["sid"].is_string()
}

/// Box answers Cue's next ask of what it has, and is gone right after.
fn gone_after_the_next_ask(ssh: &FakeSsh) {
    let host = crate::machines::shq(&ssh.dir().join("hosts/box").to_string_lossy());
    ssh.host("box", &format!("case \"$1\" in *CUEFIT:git*) rm -f {host};; esac\n{}", set_disk()));
}

/// `it` waits for box and says it doesn't answer, not that its start failed.
fn waits_for_box(it: &Value) {
    assert!(!started(it) && it["state"] == "queued" && it["room_wait"] == true, "it waits: {it}");
    assert!(it["start_failed"].as_str().unwrap_or("").is_empty(), "not said as failed: {it}");
    assert!(it["machine_off"].as_str().unwrap_or("").starts_with("box isn't taking work: it didn't answer"), "its row says why: {it}");
}

/// The rows about box itself `lead` was told or will be that say `words`, its
/// messages' lines, then its Desk's rows not sent yet. Not an item's own "won't start on box", which gives the reason too.
pub(super) fn told(w: &World, project: &str, lead: &str, words: &str) -> usize {
    let sent: Vec<String> = w.hosted.sent().into_iter().filter(|(s, _)| s == lead).map(|(_, t)| t).collect();
    let rows: Vec<String> = w.hub().read(|st| st.desk.feed.get(project).map(|f| f.rows.iter().map(|r| r.words.clone()).collect()).unwrap_or_default());
    let lines = sent.iter().flat_map(|t| t.lines()).filter(|l| l.contains(words) && !l.contains("won't start on")).count();
    lines + rows.iter().filter(|r| r.contains(words) && !r.contains("won't start on") && !sent.iter().any(|t| t.contains(r.as_str()))).count()
}

const BACK: &str = "box is taking work again";

#[test]
fn an_item_filed_just_after_its_only_machine_went_away_starts_once_when_its_back() {
    let w = World::new();
    let (project, lead, ssh) = just_heard_from_box(&w, json!(["box"]));
    let before = w.hosted.launched().len();
    ssh.unplug("box");
    waits_for_box(&files(&w, &project, &lead, "Footer jumps"));
    minutes(&w, 3);
    waits_for_box(&item(&w, &project, "Footer jumps"));
    ssh.host("box", &set_disk());
    minutes(&w, 4);
    let it = item(&w, &project, "Footer jumps");
    assert!(started(&it) && it["machine"] == "box", "started by itself: {it}");
    assert_eq!(w.hosted.launched().len(), before + 1, "once");
    assert_eq!(told(&w, &project, &lead, BACK), 1, "its lead is told box is back");
}

#[test]
fn a_machine_gone_in_the_middle_of_a_start_is_waited_for_too() {
    let w = World::new();
    let (project, lead, ssh) = just_heard_from_box(&w, json!(["box"]));
    let before = w.hosted.launched().len();
    gone_after_the_next_ask(&ssh);
    waits_for_box(&files(&w, &project, &lead, "Footer jumps"));
    let inbox: Vec<String> = w.hub().inbox_list().into_iter().filter(|m| m.id.starts_with(crate::db::MACHINE_MSG)).map(|m| m.title).collect();
    assert!(inbox.is_empty(), "nothing for you to fix: {inbox:?}");
    ssh.host("box", &set_disk());
    minutes(&w, 4);
    let it = item(&w, &project, "Footer jumps");
    assert!(started(&it) && it["machine"] == "box", "{it}");
    assert_eq!(w.hosted.launched().len(), before + 1, "once");
}

#[test]
fn with_another_machine_allowed_it_starts_there() {
    for mid_start in [false, true] {
        let w = World::new();
        let (project, lead, ssh) = just_heard_from_box(&w, json!(["box", ""]));
        // As many at work on this Mac as on box (two), so box, ticked first, is the next one's place.
        for title in ["Header is cut off", "Cart is slow"] {
            assert_eq!(files(&w, &project, &lead, title)["machine"], "This Mac");
        }
        let before = w.hosted.launched().len();
        if mid_start {
            gone_after_the_next_ask(&ssh);
        } else {
            ssh.unplug("box");
        }
        files(&w, &project, &lead, "Footer jumps");
        assert_eq!(told(&w, &project, &lead, "box isn't taking work: it didn't answer"), 1, "box was asked, and is off");
        minutes(&w, 1);
        let it = item(&w, &project, "Footer jumps");
        assert!(started(&it) && it["machine"] == "This Mac", "mid start {mid_start}: {it}");
        ssh.host("box", &set_disk());
        minutes(&w, 3);
        assert_eq!(w.hosted.launched().len(), before + 1, "once, mid start {mid_start}");
    }
}

#[test]
fn a_restart_while_the_machine_is_away_keeps_the_wait_and_what_the_lead_hears() {
    let mut w = World::new();
    let (project, lead, ssh) = just_heard_from_box(&w, json!(["box"]));
    ssh.unplug("box");
    waits_for_box(&files(&w, &project, &lead, "Footer jumps"));
    // Its lead hears so, its turn over: what it hasn't heard yet is sent again after a restart, as any row is.
    w.hub().desk_feed_send();
    w.settle();
    let (_, heard) = w.hosted.sent().into_iter().rfind(|(s, t)| *s == lead && t.contains("box isn't taking work")).expect("its lead is told");
    w.hosted_says(&lead, crate::hosted::HostedEvent::Taken { text: heard });
    ends(&w, &lead, "Noted.");
    w.settle();
    let off = told(&w, &project, &lead, "box isn't taking work");
    assert_eq!(off, 1);
    let before = w.hosted.launched().len();
    for s in w.snapshot().0["sessions"].as_array().unwrap() {
        w.hosted.under_host(s["session_id"].as_str().unwrap());
    }
    w.relaunch();
    w.settle();
    waits_for_box(&item(&w, &project, "Footer jumps"));
    minutes(&w, 2);
    waits_for_box(&item(&w, &project, "Footer jumps"));
    assert_eq!(told(&w, &project, &lead, "box isn't taking work"), off, "not said again after the restart");
    // Back while Cue is closed: the first it hears is box answering.
    ssh.host("box", &set_disk());
    w.relaunch();
    minutes(&w, 4);
    let it = item(&w, &project, "Footer jumps");
    assert!(started(&it) && it["machine"] == "box", "{it}");
    assert_eq!(w.hosted.launched().len(), before + 1, "once");
    assert_eq!(told(&w, &project, &lead, BACK), 1, "its lead is told box is back");
}

#[test]
fn a_start_that_fails_on_a_machine_that_answers_says_so_and_waits_for_nothing() {
    // The second one's words are of another server, as a download on box says them: box itself answers.
    for why in ["claude exited: Not logged in", "ssh: connect to host example.com port 22: Connection refused"] {
        let w = World::new();
        let (project, lead, _ssh) = just_heard_from_box(&w, json!(["box"]));
        let before = w.hosted.launched().len();
        w.hosted.refuse_once(why);
        let it = files(&w, &project, &lead, "Footer jumps");
        assert!(!started(&it) && it["room_wait"].is_null() && it["start_failed"].as_str().is_some_and(|e| e.contains(why)), "{it}");
        assert_eq!(told(&w, &project, &lead, "couldn't start a new session"), 1, "{why}");
        minutes(&w, 3);
        assert_eq!(w.hosted.launched().len(), before, "not tried again by itself");
    }
}
