//! Opening or continuing a session brings it back on the machine it ran on (#2093), however it's opened: search's
//! Resume, Resume of a closed or parked one, Restart, a message to one at rest, a hand-off, a fork, a closed Desk's
//! lead, a done Desk item reopened. With that machine away, Cue says so and starts nothing anywhere.

use super::desk::desk;
use super::desk_commit::{item, ready};
use super::hosted_agents::started_as;
use crate::hosted::Agent;
use crate::ipc::{closed_record, end_session, park, restart_session_now, resume_older, resume_parked_session, resume_record, start_session_with, StartOpts};
use crate::testing::{FakeSsh, Transcript, World, RUNS_IT};
use serde_json::json;

const AWAY: &str = "ssh: connect to host box port 22: Operation timed out";

/// A World with machine "box", which answers.
fn with_box() -> (World, FakeSsh) {
    let w = World::new();
    let ssh = FakeSsh::new();
    ssh.host("box", RUNS_IT);
    crate::machines::add("box", "").unwrap();
    (w, ssh)
}

/// `agent` started on box by + New, at its prompt: its id.
fn on_box(w: &World, ssh: &FakeSsh, agent: &str) -> String {
    let dir = ssh.dir().join("app");
    std::fs::create_dir_all(&dir).unwrap();
    let opts = StartOpts { hosted: true, trust: true, machine: "box".into(), ..Default::default() };
    let r = start_session_with(w.hub(), agent, &dir.to_string_lossy(), "", "trial", &opts).unwrap();
    let sid = r["session_id"].as_str().unwrap().to_string();
    w.settle();
    no_cards(w, &sid);
    sid
}

/// Any card of its own (box's trust question) set aside: Close, Park and Restart wait on an open one.
fn no_cards(w: &World, sid: &str) {
    let cards: Vec<String> = w.snapshot().cards_of(sid).iter().filter_map(|c| c["id"].as_str().map(str::to_string)).collect();
    for id in cards {
        w.answer(&id, json!({ "behavior": "deny" }));
    }
    w.settle();
}

fn close(w: &World, sid: &str) {
    no_cards(w, sid);
    end_session(w.hub(), sid).unwrap();
    w.settle();
    assert!(w.hub().session_origin(sid).is_none(), "{sid} closed");
}

/// The machine each start since the `n`th went to.
fn started_on(w: &World, n: usize) -> Vec<String> {
    w.hosted.launched()[n..].iter().map(|l| l.machine.clone()).collect()
}

/// Search's Resume of a closed session that ran on box: there, though a conversation file of that id is on this Mac too.
#[test]
fn searchs_resume_opens_a_closed_session_on_the_machine_it_ran_on() {
    for agent in ["claude", "codex", "pi"] {
        let (w, ssh) = with_box();
        let sid = on_box(&w, &ssh, agent);
        close(&w, &sid);
        let here = w.home().join("shop");
        std::fs::create_dir_all(&here).unwrap();
        let log = crate::live::claude_transcript_path(&here.to_string_lossy(), &sid);
        Transcript::at(&log).entry(json!({"type": "user", "cwd": here.to_string_lossy(), "message": {"content": "hi"}})).entry(json!({"type": "last-prompt", "lastPrompt": "hi"}));
        crate::logs::archive::refresh_from(log.parent().unwrap().parent().unwrap(), &w.home().join("no-pi"), &w.home().join("no-codex"));
        let n = w.hosted.launched().len();
        let r = resume_older(w.hub(), &sid).unwrap_or_else(|e| panic!("{agent}: {e}"));
        assert_eq!(started_on(&w, n), ["box"], "{agent}");
        let o = w.hub().session_origin(&sid).unwrap();
        assert_eq!((o.machine.as_str(), o.harness.as_str()), ("box", agent));
        assert_eq!((r["session_id"].as_str(), r["detail"].as_str()), (Some(sid.as_str()), Some("Resumed, hosted in Cue on box")), "it says where");
    }
}

/// The same of one parked: off Parked, on its machine.
#[test]
fn searchs_resume_opens_a_parked_session_on_the_machine_it_ran_on() {
    let (w, ssh) = with_box();
    let sid = on_box(&w, &ssh, "pi");
    park(w.hub(), &sid).unwrap();
    let n = w.hosted.launched().len();
    resume_older(w.hub(), &sid).unwrap();
    assert_eq!(started_on(&w, n), ["box"]);
    assert!(w.hub().parked(&sid).is_none(), "no longer parked");
}

/// One Cue closed on this Mac comes back here.
#[test]
fn searchs_resume_opens_a_closed_session_of_this_mac_here() {
    for agent in ["claude", "codex", "pi"] {
        let (w, _ssh) = with_box();
        let sid = started_as(&w, agent);
        close(&w, &sid);
        let n = w.hosted.launched().len();
        let r = resume_older(w.hub(), &sid).unwrap_or_else(|e| panic!("{agent}: {e}"));
        assert_eq!(started_on(&w, n), [""], "{agent}");
        assert_eq!(r["detail"], "Resumed, hosted in Cue");
    }
}

/// Its machine away: Search's Resume, Resume of a closed one and of a parked one each say so, naming it, and start
/// nothing; the session stays where it was, to resume later.
#[test]
fn with_its_machine_away_it_says_so_and_starts_nothing() {
    for agent in ["claude", "codex", "pi"] {
        let (w, ssh) = with_box();
        let (sid, kept) = (on_box(&w, &ssh, agent), on_box(&w, &ssh, agent));
        close(&w, &sid);
        park(w.hub(), &kept).unwrap();
        let n = w.hosted.launched().len();
        w.hosted.refuse(AWAY);
        let said = [
            resume_older(w.hub(), &sid).unwrap_err(),
            closed_record(w.hub(), &sid).and_then(|p| resume_record(w.hub(), p, "")).unwrap_err(),
            resume_parked_session(w.hub(), &kept, "").unwrap_err(),
        ];
        for e in said {
            assert!(e.starts_with("can't reach box, where it ran, so nothing was started"), "{agent}: {e}");
        }
        assert_eq!(started_on(&w, n), Vec::<String>::new(), "{agent}");
        assert!(w.hub().parked(&kept).is_some(), "still parked");
        w.hosted.accept();
        resume_older(w.hub(), &sid).unwrap();
        assert_eq!(started_on(&w, n), ["box"], "{agent}: back once it answers");
    }
}

/// A start that failed there for another reason says that, not that the machine is away.
#[test]
fn its_folder_gone_on_its_machine_says_that() {
    let (w, ssh) = with_box();
    let sid = on_box(&w, &ssh, "claude");
    close(&w, &sid);
    let n = w.hosted.launched().len();
    w.hosted.refuse("Claude Code didn't open the conversation: /srv/app isn't a folder there");
    let e = resume_older(w.hub(), &sid).unwrap_err();
    assert_eq!(e, "on box, where it ran: Claude Code didn't open the conversation: /srv/app isn't a folder there");
    assert_eq!(started_on(&w, n), Vec::<String>::new());
}

/// Parked from box while the same conversation runs on this Mac: a second copy isn't started there.
#[test]
fn a_parked_session_running_on_this_mac_is_not_started_on_its_machine_too() {
    let (w, ssh) = with_box();
    let sid = on_box(&w, &ssh, "claude");
    park(w.hub(), &sid).unwrap();
    let n = w.hosted.launched().len();
    // Claude Code's list of what runs here, as Cue keeps it.
    let here = crate::live::Quiet { session_id: sid.clone(), harness: "claude".into(), cwd: "/work/app".into(), pid: std::process::id() as i32, status: "idle".into(), name: String::new(), generated: false, waiting_for: String::new(), since_ms: 1 };
    crate::live::set_claude(vec![here]);
    let p = w.hub().parked(&sid).unwrap();
    let e = resume_record(w.hub(), p, "").unwrap_err();
    crate::live::set_claude(vec![]);
    assert_eq!(e, "it's running on this Mac already, so it wasn't started on box too");
    assert_eq!(started_on(&w, n), Vec::<String>::new());
}

/// Every other way on: Restart, a message to one at rest, Fork and a hand-off's next session stay on its machine.
#[test]
fn restart_a_message_a_fork_and_a_hand_off_stay_on_its_machine() {
    for agent in ["claude", "codex", "pi"] {
        let (w, ssh) = with_box();
        let sid = on_box(&w, &ssh, agent);
        let n = w.hosted.launched().len();
        restart_session_now(w.hub(), &sid).unwrap_or_else(|e| panic!("{agent}: {e}"));
        w.settle();
        w.hosted.exits(&sid);
        w.send_to(&sid, "go on");
        crate::ipc::fork(w.hub(), &sid, "").unwrap_or_else(|e| panic!("{agent}: {e}"));
        crate::ipc::handoff_fresh_now(w.hub(), &sid).unwrap_or_else(|e| panic!("{agent}: {e}"));
        w.settle();
        assert_eq!(started_on(&w, n), ["box", "box", "box", "box"], "{agent}");
    }
}

/// What search finds says which machine each session ran on ("" for this Mac): a session, and a message of one.
#[test]
fn search_says_which_machine_a_session_ran_on() {
    let (w, ssh) = with_box();
    let sid = on_box(&w, &ssh, "claude");
    w.send_to(&sid, "speed up the invoices");
    let here = started_as(&w, "claude");
    w.settle();
    let of = |q: &str, kind: &str, sid: &str| crate::ipc::search_all(q).into_iter().find(|r| r["kind"] == kind && r["session_id"] == sid).unwrap_or_else(|| panic!("{kind} {q}"))["machine"].clone();
    assert_eq!(of("trial", "session", &sid), "box");
    assert_eq!(of("trial", "session", &here), "");
    assert_eq!(of("invoices", "message", &sid), "box");
}

/// A closed Desk whose lead ran on box, which is away: reopening says so, starts no lead here, and leaves the Desk closed.
#[test]
fn a_closed_desk_whose_leads_machine_is_away_starts_no_lead_here() {
    let w = World::new();
    let ((_, _, project, lead), _ssh) = super::desk_remote_lead::desk_led_from_box(&w);
    no_cards(&w, &lead);
    w.hub().desk_close(&project).unwrap();
    w.settle();
    assert_eq!((desk(&w, &project)["closed"].as_bool(), w.hub().session_origin(&lead).is_none()), (Some(true), true), "closed, its lead too");
    let n = w.hosted.launched().len();
    w.hosted.not_on(Agent::Claude, "box", AWAY);
    let e = crate::desk::hub::lead::desk_reopen_closed(w.hub(), &project, true, Agent::Claude).unwrap_err();
    assert!(e.contains("can't reach box"), "{e}");
    assert_eq!(started_on(&w, n), Vec::<String>::new());
    assert_eq!(desk(&w, &project)["closed"], true, "still closed");
    // Its lead resumed from search instead: the same, and its Desk isn't opened (its held work would start).
    assert!(resume_older(w.hub(), &lead).unwrap_err().contains("can't reach box"));
    assert_eq!(desk(&w, &project)["closed"], true);
}

/// A done item reopened once its session has closed: its fresh session starts where that one ran, though the Desk's
/// next new item would go to another machine.
#[test]
fn a_reopened_items_fresh_session_starts_where_its_last_one_ran() {
    let w = World::new();
    let (_, project, id) = ready(&w);
    let ssh = FakeSsh::new();
    ssh.host("box", RUNS_IT);
    crate::machines::add("box", "").unwrap();
    let h = item(&w, &project, "Header jumps")["holder"]["sid"].as_str().unwrap().to_string();
    w.hub().desk_looks_right(&id).unwrap();
    w.settle();
    close(&w, &h);
    w.hub().desk_lands_set(&project, &json!({ "machines": ["box", ""], "machine_folders": { "box": "~/code/app" } })).unwrap();
    let n = w.hosted.launched().len();
    w.hub().desk_item_act(&id, "send_back", "It still jumps").unwrap();
    w.settle();
    assert_eq!(started_on(&w, n), [""], "{}", item(&w, &project, "Header jumps"));
}
