//! No connection, with other machines (#2126, the table in docs/reviews/connection-drops.md): a machine that lost its own
//! internet, the link to one cut for seconds, minutes or hours, two away at once, this Mac asleep; and what goes on
//! meanwhile: files sent, a session started, questions, helpers, loops, limits.

use super::desk_machine_away as away;
use super::drops::{doing, fails, gives_up, goes_by, quiet, sent};
use super::hosted::{running, started, takes, turn_ends};
use super::loops::loops_more as lo;
use crate::hosted::{Ask, AskKind, HostedEvent};
use crate::ipc::{start_session_with, StartOpts};
use crate::logs::usage::Retry;
use crate::reach::Reach;
use crate::sessions::no_link::CARRY_ON;
use crate::testing::{FakeSsh, World, RUNS_IT};
use serde_json::json;

const MINUTE: u64 = 60_000;
const HOUR: u64 = 60 * MINUTE;

/// Machines `names`, answering, and a session at work on each.
fn at_work_on(names: &[&str]) -> (World, FakeSsh, Vec<String>) {
    let (w, ssh) = (World::new(), FakeSsh::new());
    let sids = names
        .iter()
        .map(|m| {
            ssh.host(m, RUNS_IT);
            crate::machines::add(m, "").unwrap();
            trusts(&w, &ssh, m);
            let opts = StartOpts { hosted: true, perm: "auto".into(), machine: m.to_string(), trust: true, ..Default::default() };
            let r = start_session_with(w.hub(), "claude", &w.home().to_string_lossy(), "go", "", &opts).unwrap();
            let sid = r["session_id"].as_str().unwrap().to_string();
            takes(&w, &sid, "go");
            sid
        })
        .collect();
    (w, ssh, sids)
}

/// Claude Code on `machine` trusts the World's folder already: Cue puts no card about it.
fn trusts(w: &World, ssh: &FakeSsh, machine: &str) {
    let dir = std::fs::canonicalize(w.home()).unwrap().to_string_lossy().to_string();
    let config = ssh.home(machine).join(".claude.json");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(&config, json!({ "projects": { (dir): { "hasTrustDialogAccepted": true }, (w.home().to_string_lossy()): { "hasTrustDialogAccepted": true } } }).to_string()).unwrap();
}

/// The link to `machine` cut, or there again, as the sweep of the machines finds it.
fn cut(w: &World, ssh: &FakeSsh, machine: &str, cut: bool) {
    if cut {
        ssh.unplug(machine);
        w.net.is(machine, Reach::Unknown);
    } else {
        ssh.host(machine, RUNS_IT);
    }
    let now = crate::clock::now_ms();
    w.hub().write(|st| if cut { crate::hub::machine_quiet_from(st, machine, now) } else { crate::hub::machine_back(st, machine) });
}

#[test]
fn a_machine_that_lost_its_own_internet_is_named_and_only_its_sessions_wait() {
    let (w, _ssh, sids) = at_work_on(&["box", "den"]);
    let here = running(&w, "go");
    w.net.is("box", Reach::Offline);
    w.hosted_says(&sids[0], HostedEvent::Retrying(Retry::new("unknown".into(), 3, 10, 0, true, 0)));
    goes_by(&w, 2000);
    assert_eq!(doing(&w, &sids[0]), "box has no internet · try 3 of 10");
    gives_up(&w, &sids[0]);
    goes_by(&w, 20 * MINUTE);
    assert_eq!(doing(&w, &sids[0]), "box has no internet");
    quiet(&w, &sids[0]);
    assert!(w.net.looks().iter().all(|(m, _)| m == "box"), "nowhere else looked at: {:?}", w.net.looks());
    assert!(w.snapshot().session(&here)["retry"].is_null() && w.snapshot().session(&sids[1])["retry"].is_null());
    assert_eq!(w.snapshot().0["offline"], false);
    w.net.is("box", Reach::Up);
    goes_by(&w, 75_000);
    assert_eq!((sent(&w, &sids[0], CARRY_ON), sent(&w, &sids[1], CARRY_ON), sent(&w, &here, CARRY_ON)), (1, 0, 0));
}

/// A session that waits on a machine whose link is cut too: nothing goes to it till the link is there, then once.
#[test]
fn a_link_cut_for_seconds_minutes_or_hours_while_a_session_waits_there_carries_it_on_once() {
    for away in [5_000, 10 * MINUTE, 6 * HOUR] {
        let (w, ssh, sids) = at_work_on(&["box"]);
        let sid = &sids[0];
        w.net.is("box", Reach::Offline);
        gives_up(&w, sid);
        goes_by(&w, MINUTE);
        cut(&w, &ssh, "box", true);
        goes_by(&w, away);
        assert_eq!((sent(&w, sid, CARRY_ON), w.snapshot().state(sid).as_str()), (0, "working"), "{away}");
        quiet(&w, sid);
        w.net.is("box", Reach::Up);
        cut(&w, &ssh, "box", false);
        goes_by(&w, 2 * MINUTE);
        assert_eq!(sent(&w, sid, CARRY_ON), 1, "{away}");
        takes(&w, sid, CARRY_ON);
        turn_ends(&w, sid, "Done.");
        goes_by(&w, HOUR);
        assert_eq!((sent(&w, sid, CARRY_ON), w.snapshot().state(sid).as_str()), (1, "waiting"), "{away}");
    }
}

#[test]
fn two_machines_away_at_once_each_go_on_as_their_own_comes_back() {
    let (w, _ssh, sids) = at_work_on(&["box", "den"]);
    for (m, s) in ["box", "den"].iter().zip(&sids) {
        w.net.is(m, Reach::Offline);
        gives_up(&w, s);
    }
    goes_by(&w, 5 * MINUTE);
    assert_eq!((doing(&w, &sids[0]), doing(&w, &sids[1])), ("box has no internet".into(), "den has no internet".into()));
    w.net.is("den", Reach::Up);
    goes_by(&w, 75_000);
    assert_eq!((sent(&w, &sids[0], CARRY_ON), sent(&w, &sids[1], CARRY_ON)), (0, 1));
    w.net.is("box", Reach::Up);
    goes_by(&w, 75_000);
    assert_eq!((sent(&w, &sids[0], CARRY_ON), sent(&w, &sids[1], CARRY_ON)), (1, 1));
}

/// This Mac offline takes every machine with it: that's what's said, and nothing of theirs.
#[test]
fn a_machine_out_of_reach_only_because_this_mac_is_offline_isnt_to_blame() {
    let (w, ssh, _) = at_work_on(&["box"]);
    cut(&w, &ssh, "box", true);
    goes_by(&w, 3000);
    assert_eq!(w.snapshot().0["offline"], false, "this Mac is fine: the machine is away");
    w.net.is("", Reach::Offline);
    goes_by(&w, 70_000);
    assert_eq!(w.snapshot().0["offline"], true);
    w.net.is("", Reach::Up);
    goes_by(&w, 70_000);
    assert_eq!(w.snapshot().0["offline"], false);
}

#[test]
fn asleep_for_a_night_and_awake_on_a_network_again_it_goes_on_within_seconds_once() {
    let w = World::new();
    let sid = running(&w, "go");
    w.net.is("", Reach::Offline);
    gives_up(&w, &sid);
    goes_by(&w, 5 * MINUTE);
    w.sleep_mac(9 * HOUR);
    // Awake: its network takes a moment.
    goes_by(&w, 3000);
    w.net.is("", Reach::Up);
    w.net.moves_to("10.0.0.7");
    goes_by(&w, 10_000);
    assert_eq!(sent(&w, &sid, CARRY_ON), 1);
    takes(&w, &sid, CARRY_ON);
    goes_by(&w, 2 * MINUTE);
    assert_eq!(sent(&w, &sid, CARRY_ON), 1);
    quiet(&w, &sid);
}

#[test]
fn a_file_sent_while_it_waits_goes_with_your_message_once() {
    let w = World::new();
    let sid = running(&w, "fix the footer");
    w.net.is("", Reach::Offline);
    gives_up(&w, &sid);
    let image = json!([{ "name": "shot.png", "mime": "image/png", "data": "data:image/png;base64,AAAA" }]);
    let msg = json!({ "type": "send_to", "session_id": sid, "text": "like this", "images": image });
    w.drive(msg);
    w.settle();
    goes_by(&w, MINUTE);
    w.net.is("", Reach::Up);
    goes_by(&w, 5 * MINUTE);
    let with: Vec<String> = w.hosted.sent().into_iter().filter(|(s, t)| *s == sid && t.contains("like this")).map(|(_, t)| t).collect();
    assert_eq!(with.len(), 1, "{:?}", w.hosted.sent());
    assert!(with[0].contains(".png") || w.hosted.images().iter().any(|(s, i)| *s == sid && !i.is_empty()), "{with:?}");
}

/// Started with no connection: its first message is kept, and it goes on with it, not asked for again.
#[test]
fn a_session_started_with_no_connection_waits_and_goes_on_with_its_first_message() {
    let w = World::new();
    w.net.is("", Reach::Offline);
    let sid = started(&w, "make the header blue");
    takes(&w, &sid, "make the header blue");
    gives_up(&w, &sid);
    goes_by(&w, 10 * MINUTE);
    assert_eq!(doing(&w, &sid), "This Mac is offline");
    quiet(&w, &sid);
    assert!(w.snapshot().thread(&sid).iter().any(|(_, t)| t == "make the header blue"));
    w.net.is("", Reach::Up);
    goes_by(&w, 75_000);
    assert_eq!(sent(&w, &sid, CARRY_ON), 1);
}

/// A question waits for you through a drop as it was, and your answer goes once.
#[test]
fn a_question_asked_before_the_drop_stays_one_card_and_is_answered_once() {
    let w = World::new();
    let sid = running(&w, "go");
    let input = json!({ "command": "rm -rf build" });
    w.hosted_says(&sid, HostedEvent::Ask(Ask { request_id: "r1".into(), kind: AskKind::Permission, tool_name: "Bash".into(), input, suggestions: json!([]), agent_id: String::new(), tool_use_id: "t1".into(), server: String::new(), message: String::new(), form: json!({}) }));
    w.net.is("", Reach::Offline);
    goes_by(&w, 30 * MINUTE);
    assert_eq!(w.snapshot().cards_of(&sid).len(), 1);
    let card = w.snapshot().card(&sid)["id"].as_str().unwrap().to_string();
    w.answer(&card, json!({ "behavior": "allow" }));
    w.settle();
    gives_up(&w, &sid);
    w.net.is("", Reach::Up);
    goes_by(&w, 2 * MINUTE);
    assert_eq!((w.hosted.answers().len(), w.snapshot().cards_of(&sid).len(), sent(&w, &sid, CARRY_ON)), (1, 0, 1));
}

/// The round of a loop whose lead has no connection goes on with it: not failed, no second round.
#[test]
fn a_loops_round_waits_for_its_leads_connection() {
    let w = World::new();
    let dir = lo::repo(&w, "app", "main");
    let run = lo::start(&w, &dir, |_| {});
    let sid = &run.session_id;
    w.net.is("", Reach::Offline);
    gives_up(&w, sid);
    goes_by(&w, 25 * MINUTE);
    let r = lo::now(&run.id);
    assert_eq!((r.status.as_str(), r.round), ("working", run.round), "{}", r.why);
    w.net.is("", Reach::Up);
    goes_by(&w, 75_000);
    assert_eq!(sent(&w, sid, CARRY_ON), 1);
    takes(&w, sid, CARRY_ON);
    std::fs::write(std::path::Path::new(&dir).join("fixed"), "").unwrap();
    lo::turn_ends(&w, sid);
    crate::testing::until("its check passed", || lo::now(&run.id).status != "working");
    assert_ne!(lo::now(&run.id).status, "stopped", "{}", lo::now(&run.id).why);
}

/// Cue's carry-on was handed over and never taken (the link went as it did): it isn't sent over and over.
#[test]
fn a_carry_on_that_is_never_taken_isnt_sent_again_and_again() {
    let w = World::new();
    let sid = running(&w, "go");
    w.net.is("", Reach::Offline);
    gives_up(&w, &sid);
    goes_by(&w, MINUTE);
    w.net.is("", Reach::Up);
    goes_by(&w, 3 * HOUR);
    assert_eq!(sent(&w, &sid, CARRY_ON), 1);
}

/// A plan's own refusals aren't a drop: what you must see to is still yours.
#[test]
fn out_of_usage_and_a_sign_in_that_ran_out_are_never_taken_for_a_drop() {
    let w = World::new();
    w.net.is("", Reach::Offline);
    let (a, b) = (running(&w, "go"), running(&w, "go too"));
    fails(&w, &a, "rate_limit", "You've hit your session limit · resets 4:10am (America/Los_Angeles)");
    fails(&w, &b, "authentication_failed", "Please run /login");
    assert_eq!((w.snapshot().state(&a), w.snapshot().state(&b)), ("limited".into(), "waiting".into()));
}

/// A Desk that starts its items on box, this Mac offline: a new item waits saying so, its lead hears nothing bad of box,
/// and it starts once, by itself.
#[test]
fn with_this_mac_offline_an_item_for_a_machine_waits_and_the_machine_isnt_called_away() {
    let w = World::new();
    let (project, lead, ssh) = away::just_heard_from_box(&w, json!(["box"]));
    let before = w.hosted.launched().len();
    ssh.unplug("box");
    w.net.is("", Reach::Offline);
    let it = away::files(&w, &project, &lead, "Footer jumps");
    assert!(!away::started(&it) && it["start_failed"].as_str().unwrap_or("").is_empty(), "{it}");
    assert_eq!(it["machine_off"], "box isn't taking work: this Mac is offline", "{it}");
    away::minutes(&w, 40);
    assert_eq!((away::told(&w, &project, &lead, "isn't taking work"), away::told(&w, &project, &lead, "hasn't answered")), (0, 0));
    ssh.host("box", &super::desk_health::set_disk());
    w.net.is("", Reach::Up);
    away::minutes(&w, 4);
    let it = super::desk_commit::item(&w, &project, "Footer jumps");
    assert!(away::started(&it) && it["machine"] == "box", "{it}");
    assert_eq!(w.hosted.launched().len(), before + 1, "once");
    assert_eq!(away::told(&w, &project, &lead, "is taking work again"), 0, "it was never said to have stopped");
}

/// The Desk's lead runs on box: with no internet here a stand-in could reach nothing either, so none starts.
#[test]
fn with_this_mac_offline_a_lead_on_a_machine_gets_no_stand_in() {
    let w = World::new();
    let ((_, _, project, lead), ssh) = super::desk_remote_lead::desk_led_from_box(&w);
    away::minutes(&w, 2);
    w.net.is("", Reach::Offline);
    ssh.unplug("box");
    away::minutes(&w, 20);
    assert_eq!(w.hub().desk_lead_sid(&project), Some(lead.clone()));
    // Back here, and box still doesn't answer: now it's box.
    w.net.is("", Reach::Up);
    away::minutes(&w, 5);
    assert_ne!(w.hub().desk_lead_sid(&project), Some(lead));
}

/// A DONE on a machine that lost its internet: its push waits however long, nobody is asked, and it goes once.
#[test]
fn a_done_on_a_machine_with_no_internet_waits_to_be_pushed_and_its_pull_request_opens_by_itself() {
    let w = World::new();
    let ((_, bare, there, project, id, h, fake), _ssh) = super::desk_remote_pr::routed(&w, "pr", true);
    super::desk_remote::works_there(&there, &id, "a.txt", "a\n", "first go");
    let reached_at = |at: &str, was: &str| {
        super::team::git(&there, &["config", "--unset", &format!("url.{was}.insteadOf")]);
        super::team::git(&there, &["config", &format!("url.{at}.insteadOf"), super::desk_remote_pr::ADDRESS]);
    };
    let (bare, nowhere) = (bare.to_string_lossy().to_string(), "git://127.0.0.1:1/r.git");
    reached_at(nowhere, &bare);
    super::desk_commit::ends(&w, &h, &super::desk_remote::done_there(&there, &id));
    for _ in 0..8 {
        w.advance(61_000);
        super::desk_commit::tick(&w);
    }
    let it = super::desk_commit::item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["finish"]["wait"].as_str()), (Some("finishing"), Some(crate::desk::hub::landing::no_link::WAITS)), "{it}");
    assert!(it["finish"]["question"].is_null(), "{it}");
    reached_at(&bare, nowhere);
    w.advance(61_000);
    super::desk_commit::tick(&w);
    assert_eq!(super::desk_commit::item(&w, &project, "Header jumps")["finish"]["step"], "review");
    assert_eq!(std::fs::read_to_string(fake.join("args")).unwrap().matches("pr create").count(), 1);
}

/// Asked something of its own while it waits (a helper's permission, a folder to trust): your answer leaves it waiting, its
/// line what it was, and it goes on once.
#[test]
fn a_question_that_comes_while_it_waits_is_answered_and_it_waits_on() {
    let w = World::new();
    let sid = running(&w, "go");
    w.net.is("", Reach::Offline);
    gives_up(&w, &sid);
    goes_by(&w, MINUTE);
    w.hosted_says(&sid, HostedEvent::Ask(Ask { request_id: "r1".into(), kind: AskKind::Permission, tool_name: "Bash".into(), input: json!({ "command": "rm -rf build" }), suggestions: json!([]), agent_id: "a1".into(), tool_use_id: "t1".into(), server: String::new(), message: String::new(), form: json!({}) }));
    w.net.is("", Reach::Up);
    goes_by(&w, 2 * MINUTE);
    assert_eq!(sent(&w, &sid, CARRY_ON), 0, "it asks you first");
    w.net.is("", Reach::Offline);
    goes_by(&w, MINUTE);
    let card = w.snapshot().card(&sid)["id"].as_str().unwrap().to_string();
    w.answer(&card, json!({ "behavior": "allow" }));
    goes_by(&w, 2 * MINUTE);
    assert_eq!((w.snapshot().state(&sid).as_str(), doing(&w, &sid).as_str()), ("working", "This Mac is offline"));
    w.net.is("", Reach::Up);
    goes_by(&w, 2 * MINUTE);
    assert_eq!(sent(&w, &sid, CARRY_ON), 1);
}
