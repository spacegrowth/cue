//! One day on a Desk, the same for each kind of Desk (`whole_day`): work added, routed, asked about, answered, checked,
//! landed, sent back and done; two items on one file; one waiting on another; a failed check and a failed step after
//! landing; a session dying, a hand-off, Cue restarting; a setting changed by chat; Away on and off. After each step
//! `Day::look` reads the Desk as you'd see it.

use super::rig::{Day, Road, Setup};
use crate::hosted::HostedEvent;
use serde_json::json;

/// What a Desk's settings make of the day.
struct Has {
    check: bool,
    deploy: bool,
}

fn has(d: &Day) -> Has {
    let set = d.desk()["lands"]["set"].clone();
    Has { check: set["check"] == "command", deploy: set["after"] == "command" }
}

/// The whole day on `s`: the Desk as it ends.
pub(super) fn whole_day(s: Setup) -> Day {
    let mut d = Day::start(s);
    settings_by_chat(&d);
    let has = has(&d);
    let shared = d.s.shared;
    let (header, footer, menu) = morning(&d);
    question(&d, &header);
    d.writes(&header, shared, "top, fixed\nmiddle\nend\n");
    if has.check {
        failed_check(&d, &header, shared);
    }
    d.done(&header);
    lands(&d, &header, "Header jumps");
    d.look("the first item landed");
    d.restart();
    d.look("Cue restarted");
    clash(&d, &footer, shared);
    d.is(&header, "to_check", "the second item built on its line: it stays where you check it");
    sent_back_then_right(&d, &header);
    menu_after_it(&d, &menu, &has);
    lead_asks_you(&d);
    setting_midday(&d);
    away(&d);
    let cart = low_disk(&d);
    evening(&d, &[&header, &footer, &menu, &cart]);
    d
}

/// The settings you ask for in the lead's chat are saved, and Settings shows them.
fn settings_by_chat(d: &Day) {
    for line in d.s.by_chat {
        let before = d.desk()["lands"]["set"].clone();
        d.you_tell_lead(&format!("Change how this Desk works: {line}"), &format!("Changed.\n{}", d.home(line)));
        assert_ne!(d.desk()["lands"]["set"], before, "{}: the lead's {line} was saved: {:?}", d.s.name, d.sent(&d.lead()).last());
    }
    d.look("settings changed by chat");
}

/// Three items: two that change the same file, at once in sessions of their own, and one after the first.
fn morning(d: &Day) -> (String, String, String) {
    let header = d.files("Header jumps", None);
    d.is(&header, "working", "a new session took it");
    let footer = d.files("Footer is cut off", None);
    d.look("two items filed");
    let menu = d.files("Menu flickers", Some(&header));
    d.is(&menu, "queued", "it waits on the first");
    d.look("three items filed");
    (header, footer, menu)
}

/// Its session asks you something: it's with you, once; your answer goes to it once, and it's at work again.
pub(super) fn question(d: &Day, id: &str) {
    let q = "Should the header stay on small screens too?";
    d.holder_says(id, &format!("I found it.\n\n{q}"));
    d.is(id, "needs_you", "its question waits on you");
    d.look("it asked you");
    d.act(id, "note", "Yes, on small screens too");
    let got = d.sent(&d.holder(id)).iter().filter(|t| t.contains("Yes, on small screens too")).count();
    assert_eq!(got, 1, "{}: your answer reached it once", d.s.name);
    d.takes(&d.holder(id));
    d.is(id, "working", "answered, it's at work");
    d.look("you answered");
}

/// Its DONE with work the project's check fails: nothing lands, its session is told, and it fixes it.
fn failed_check(d: &Day, id: &str, file: &str) {
    let good = d.read(&d.place(id).join(file)).unwrap();
    d.writes(id, file, "BROKEN\n");
    let before = d.sent(&d.holder(id)).len();
    d.done(id);
    assert_ne!(d.state(id), "to_check", "{}: a failed check is never to check", d.s.name);
    told_once(d, id, before, "Tests");
    d.look("its check failed");
    d.writes(id, file, &good);
}

/// `id`'s holder was told `why` in one message since its first `before`.
fn told_once(d: &Day, id: &str, before: usize, why: &str) {
    let since: Vec<String> = d.sent(&d.holder(id)).split_off(before);
    assert_eq!(since.iter().filter(|t| t.contains(why)).count(), 1, "{}: its session is told once of \"{why}\": {since:?}: {}", d.s.name, d.it(id));
}

/// Item `id`, said DONE, goes the Desk's road to where you check it.
pub(super) fn lands(d: &Day, id: &str, title: &str) {
    if d.s.road == Road::You {
        return you_commit(d, id, title);
    }
    let commit = goes_in(d, id, title);
    checked_next(d, id, &commit);
}

/// Where you commit: its work waits in the folder for you to look at, and you commit it (nothing to commit in a folder
/// that isn't a repository).
fn you_commit(d: &Day, id: &str, title: &str) {
    d.ticks(2);
    d.is(id, "to_check", "its work is in the folder for you");
    if d.s.git {
        d.git(&d.dir, &["add", "-A", "--", ".", ":!.claude"]);
        d.git(&d.dir, &["commit", "-q", "-m", &format!("{title} (#{id})")]);
    }
    d.landed_as(id, &format!("{title} (#{id})"));
}

/// `id` gets onto the Desk's line the Desk's way: the commit it makes there.
fn goes_in(d: &Day, id: &str, title: &str) -> String {
    match d.s.road {
        Road::GitHub => super::github::merges(d, id),
        // In the shared folder a commit is the item's title alone.
        Road::Cue if d.desk()["lands"]["set"]["where"] == "shared" => title.to_string(),
        Road::Cue | Road::You => format!("{title} (#{id})"),
    }
}

/// `id`, on the line as `commit`, is where you check it.
fn checked_next(d: &Day, id: &str, commit: &str) {
    d.ticks(2);
    d.is(id, "to_check", "landed");
    d.landed_as(id, commit);
}

/// The second item on the same file, made from the code before the first: it clashes, its session is told, takes the
/// first one's work in, and lands with both.
pub(super) fn clash(d: &Day, id: &str, file: &str) {
    // In one shared folder the first one's work is there already: nothing to clash with.
    if d.in_the_folder(id) {
        d.writes(id, file, "top, fixed and higher\nmiddle\nend\n");
        d.done(id);
        lands(d, id, "Footer is cut off");
        return d.look("the second item landed");
    }
    d.writes(id, file, "top, higher\nmiddle\nend\n");
    let before = d.sent(&d.holder(id)).len();
    d.done(id);
    d.is(id, "working", "a clash isn't landed: it's back with its session");
    told_once(d, id, before, "clash");
    d.look("the second item clashed");
    let both = "top, fixed and higher\nmiddle\nend\n";
    d.git(&d.place(id), &["reset", "-q", "--hard", &d.newest(id)]);
    d.writes(id, file, both);
    d.done(id);
    lands(d, id, "Footer is cut off");
    d.look("the second item landed");
}

/// You send the first one back with words; it lands again as a second commit; Looks right closes it.
pub(super) fn sent_back_then_right(d: &Day, id: &str) {
    d.act(id, "send_back", "It still jumps on a slow page");
    d.is(id, "working", "sent back");
    d.look("sent back");
    d.catches_up(id);
    d.writes(id, "slow.txt", "slow page\n");
    d.done(id);
    lands(d, id, "Header jumps");
    d.w.hub().desk_looks_right(id).unwrap();
    d.w.settle();
    d.is(id, "done", "Looks right closes it");
    d.look("the first item is done");
}

/// The one that waited started by itself. Its session dies mid-turn and is started again, then hands off to a fresh
/// one, whose work lands; a deploy that fails says so and goes out on Run again.
fn menu_after_it(d: &Day, id: &str, has: &Has) {
    d.is(id, "working", "it started once the first had landed");
    let h = d.holder(id);
    d.takes(&h);
    d.writes(id, "menu.txt", "half\n");
    match d.far_sid(&h) {
        Some(b) => d.dies_there(b, &h),
        None => {
            d.w.hosted.exits(&h);
            d.w.hosted_says(&h, HostedEvent::Exited { code: Some(1), during_turn: true, last_words: String::new() });
        }
    }
    d.ticks(1);
    d.look("its session died");
    // A note kept for it goes once its turn is over, which starts it again by itself (a real one's is kept till then).
    if d.far_sid(&h).is_none() || d.w.snapshot().session(&h)["state"] != "working" {
        d.act(id, "start_now", "");
    }
    d.ticks(1);
    d.is(id, "working", "started again");
    d.look("started again");
    goes_quiet(d, id);
    handed_off(d, id);
    d.writes(id, "menu.txt", "steady\n");
    if has.deploy {
        std::fs::write(d.w.home().join("deploy-down"), "").unwrap();
    }
    d.done(id);
    if has.deploy {
        let commit = goes_in(d, id, "Menu flickers");
        assert_eq!(d.state(id), "finishing", "{}: landed, its deploy failed: {}", d.s.name, d.it(id));
        assert!(d.it(id)["finish"]["question"].as_str().is_some_and(|q| q.contains("Deploy")), "{}: says which step: {}", d.s.name, d.it(id));
        std::fs::remove_file(d.w.home().join("deploy-down")).unwrap();
        d.act(id, "rerun", "");
        checked_next(d, id, &commit);
    } else {
        lands(d, id, "Menu flickers");
    }
    d.look("the waiting item landed");
}

/// Its session's turn ends with neither a DONE nor a question: its row says it stopped, or Cue has asked it about it,
/// at once and after a while; asked, it goes on.
fn goes_quiet(d: &Day, id: &str) {
    d.holder_says(id, "I looked at the menu.");
    d.look("its turn ended, not done");
    d.w.advance(11 * 60_000);
    d.ticks(3);
    d.look("it stayed quiet");
    d.act(id, "note", "Go on with it");
    d.takes(&d.holder(id));
    d.is(id, "working", "going on");
    d.look("it went on");
}

/// Its session writes its hand-off note as Cue asks, and goes on from it in a fresh one: the item goes with it, its
/// work kept, and the old session closes.
pub(super) fn handed_off(d: &Day, id: &str) {
    let old = d.holder(id);
    let at = d.w.hub().session_origin(&old).unwrap();
    crate::ipc::handoff_cue_now(d.w.hub(), &old).unwrap();
    d.says(&old, "The note is in HANDOFF.md.");
    crate::db::handoff_noted(&old, crate::ipc::CUE_HANDOFF, &format!("{}/HANDOFF.md", at.cwd), crate::model::now_ms() + 1, true);
    let r = crate::ipc::handoff_continue_now(d.w.hub(), &old).unwrap();
    let new = r["session_id"].as_str().unwrap().to_string();
    d.w.settle();
    assert_eq!(d.holder(id), new, "{}: the fresh session has it: {}", d.s.name, d.it(id));
    let now = d.w.hub().session_origin(&new).unwrap();
    assert_eq!((now.cwd, now.machine), (at.cwd, at.machine), "{}: where the old one worked", d.s.name);
    assert!(d.sent(&new).iter().any(|t| t.contains("HANDOFF.md")), "{}: it starts from the note: {:?}", d.s.name, d.sent(&new));
    d.takes(&new);
    d.is(id, "working", "handed off");
    d.look("handed off");
}

/// The lead asks you with choices: one card, and your answer reaches it once.
pub(super) fn lead_asks_you(d: &Day) {
    d.you_tell_lead("What next?", "ASK: Which page is next? | choices: Cart / Checkout");
    let cards: Vec<_> = d.w.snapshot().cards_of(&d.lead()).into_iter().cloned().collect();
    assert_eq!(cards.len(), 1, "{}: one question: {cards:?}", d.s.name);
    d.look("the lead asked you");
    let q = cards[0]["tool_input"]["questions"][0]["question"].as_str().unwrap().to_string();
    assert!(d.w.hub().respond(cards[0]["id"].as_str().unwrap(), crate::model::Decision { behavior: "allow".into(), answers: Some(json!({ q: "Cart" })), ..Default::default() }));
    d.w.settle();
    d.w.advance(1000);
    assert_eq!(d.sent(&d.lead()).iter().filter(|t| t.contains("Cart")).count(), 1, "{}: your answer reached the lead once: {:?}", d.s.name, d.sent(&d.lead()).last());
    assert!(d.w.snapshot().cards_of(&d.lead()).is_empty(), "{}: the question is gone", d.s.name);
    d.lead_says("Cart it is.");
    d.look("you answered the lead");
}

/// Away on and off: said in Settings, and nothing moves by itself but what should.
pub(super) fn away(d: &Day) {
    d.w.hub().desk_away_set(&d.project, &json!({ "on": true, "rules": {} })).unwrap();
    d.w.settle();
    assert_eq!(d.desk()["away"]["active"], true);
    d.look("Away on");
    d.w.hub().desk_away_set(&d.project, &json!({ "on": false, "rules": {} })).unwrap();
    d.w.settle();
    assert_eq!(d.desk()["away"]["active"], false);
    d.look("Away off");
}

/// A setting changed in the lead's chat in the middle of the day: saved, shown, and nothing under way moves.
pub(super) fn setting_midday(d: &Day) {
    let states = |d: &Day| d.desk()["items"].as_array().unwrap().iter().map(|i| (i["id"].to_string(), i["state"].to_string())).collect::<Vec<_>>();
    let before = states(d);
    d.you_tell_lead("Only run the tests for what changed", "LANDS: tests -> changed | why: you asked");
    assert_eq!(d.desk()["lands"]["set"]["tests"], "changed", "{}: {:?}", d.s.name, d.sent(&d.lead()).last());
    assert_eq!(states(d), before, "{}: nothing moved", d.s.name);
    d.look("a setting changed midday");
}

/// This Mac's disk nearly full: a new item waits and says why; with room again it starts by itself, and lands.
pub(super) fn low_disk(d: &Day) -> String {
    d.room(100 * 1024);
    let id = d.files("Cart is slow", None);
    let it = d.it(&id);
    assert!(it["holder"].is_null() && it.to_string().contains("GB free"), "{}: it waits for room and says so: {it}", d.s.name);
    d.look("no room on the disk");
    d.room(100 * 1024 * 1024);
    // Cue looks again each minute.
    d.w.advance(61_000);
    d.ticks(6);
    d.is(&id, "working", "room again: it started by itself");
    d.look("room again");
    d.writes(&id, "cart.txt", "fast\n");
    d.done(&id);
    lands(d, &id, "Cart is slow");
    d.look("the one that waited for room landed");
    id
}

/// Everything looked right: all done, no copy left behind.
pub(super) fn evening(d: &Day, all: &[&str]) {
    for id in all.iter().filter(|id| d.state(id) != "done") {
        d.w.hub().desk_looks_right(id).unwrap_or_else(|e| panic!("{}: Looks right on #{id}: {e}: {}", d.s.name, d.it(id)));
        d.w.settle();
    }
    d.ticks(3);
    for id in all {
        d.is(id, "done", "at the end of the day");
    }
    let copies = d.dir.join(".claude/worktrees");
    let left: Vec<_> = std::fs::read_dir(&copies).into_iter().flatten().flatten().map(|e| e.file_name()).filter(|n| n.to_string_lossy().starts_with("desk-") && n != "desk-targets").collect();
    // On box a closed item's copy goes as the next one there is made, once its session is gone (desk_remote.rs).
    assert!(left.is_empty() || d.s.at == super::rig::At::Folder, "{}: copies left behind: {left:?}", d.s.name);
    d.look("the end of the day");
}
