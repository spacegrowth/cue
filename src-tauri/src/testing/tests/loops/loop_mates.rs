//! A Pi or Codex loop's teammates (#1714): its lead starts each as a crew member (`CREW:`, #1711), a session of its own
//! on the same agent in the loop's folder, each owning its files; the round's check waits for all of them, a member's
//! news to its lead is Cue's (the round goes on, never paused as yours), a member writing another's files stops the
//! loop, and one gone quiet is woken once through its lead (with a CREW TO line), then stops the loop: as a Claude
//! loop's teammates do (loops_more.rs).

use super::loops_more::{now, repo, start, takes, write};
use crate::db::Mate;
use crate::hosted::{Agent, HostedEvent};
use crate::testing::World;
use serde_json::{json, Value};

/// The loop's teammates: alpha owns a.txt, beta b.txt.
fn mates() -> Vec<Mate> {
    vec![Mate { name: "alpha".into(), what: "the a side".into(), files: vec!["a.txt".into()] }, Mate { name: "beta".into(), what: "the b side".into(), files: vec!["b.txt".into()] }]
}

/// A loop on `agent` with `mates`, started; its lead took round 1.
fn loop_on(w: &World, agent: &str, check: &str, mates: Vec<Mate>) -> (String, crate::db::Run) {
    let dir = repo(w, "proj", "feature");
    let run = start(w, &dir, |l| {
        l.check_cmd = check.into();
        l.more.agent = agent.into();
        // Codex reports no cost: a loop on it has no spend limit.
        l.more.spend_usd = if agent == "codex" { 0.0 } else { 10.0 };
        l.more.mates = mates;
    });
    (dir, run)
}

/// Lead `sid`'s crew rows.
fn crew(w: &World, sid: &str) -> Vec<Value> {
    w.snapshot().session(sid)["team"].as_array().cloned().unwrap_or_default()
}

/// Its member `name`'s session, at work.
fn member(w: &World, lead: &str, name: &str) -> String {
    let row = crew(w, lead).into_iter().find(|t| t["name"] == name).unwrap_or_else(|| panic!("no {name} in {:?}", crew(w, lead)));
    let sid = row["session"].as_str().unwrap().to_string();
    w.turn_starts(&sid);
    w.settle();
    sid
}

/// Member `sid` writes `file` (absolute) with its agent's own edit tool.
fn edits(w: &World, agent: &str, sid: &str, file: &str) {
    let (name, input) = if agent == "codex" { ("apply_patch", json!({ "file_path": file, "files": [file] })) } else { ("edit", json!({ "path": file })) };
    w.hosted_says(sid, HostedEvent::ToolCall { id: format!("e-{file}"), name: name.into(), input, agent: None });
    w.settle();
}

/// Session `sid`'s turn ends saying `text`.
fn ends(w: &World, sid: &str, text: &str) {
    w.hosted_says(sid, HostedEvent::TurnEnded { text: text.into(), failed: false, cost_usd: 0.0, unprompted: false });
    w.settle();
}

/// Lead `sid` takes what Cue last sent it (its crew's news), and its turn ends saying `text`.
fn lead_hears(w: &World, sid: &str, text: &str) {
    takes(w, sid);
    w.turn_starts(sid);
    ends(w, sid, text);
}

/// Both teammates start from the lead's CREW lines, each on the lead's agent in the loop's folder, and each writes its
/// own file; the check waits for both and for the lead's turn after them, and passes.
fn teammates_own_their_files_and_the_check_waits_for_all(agent: &str, program: Agent) {
    let w = World::new();
    // Saved with teammates on Pi or Codex: taken, not refused.
    let mut m = crate::db::More { agent: agent.into(), mates: mates(), spend_usd: if agent == "codex" { 0.0 } else { 10.0 }, ..Default::default() };
    assert!(crate::ipc::check_more(&mut m).is_ok(), "{:?}", crate::ipc::check_more(&mut m));
    let (dir, run) = loop_on(&w, agent, "test -f a.txt && test -f b.txt", mates());
    let lead = run.session_id.clone();
    let first = w.hosted.sent().into_iter().find(|(s, _)| *s == lead).unwrap().1;
    assert!(first.contains("alpha: the a side — owns a.txt") && first.contains("beta: the b side — owns b.txt") && first.contains("no two touch the same file"), "{first}");
    assert!(first.contains("CREW: <its name> | <its part, and the files it owns>") && first.contains(&format!("here in {dir}, where Cue runs the check")) && !first.contains("Agent tool"), "a crew member, not Claude Code's Agent tool: {first}");

    // The lead asks for both and ends its turn: the round waits for them, even before Cue has them started.
    let launched = w.hosted.launched().len();
    w.hosted_says(&lead, HostedEvent::TurnEnded { text: "Splitting it.\nCREW: alpha | Write a.txt; you own a.txt.\nCREW: beta | Write b.txt; you own b.txt.".into(), failed: false, cost_usd: 0.0, unprompted: false });
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.step.as_str(), r.rounds[0].pass), ("working", "waiting for alpha, beta", None));
    w.settle();
    let l = w.hosted.launched();
    assert_eq!(l.len(), launched + 2, "two crew members started");
    assert!(l[launched..].iter().all(|s| s.agent == program), "on the loop's agent");
    let (a, b) = (member(&w, &lead, "alpha"), member(&w, &lead, "beta"));
    assert_eq!(w.snapshot().session(&a)["cwd"].as_str(), Some(dir.as_str()), "in the loop's folder");

    // Alpha writes its file and finishes: its news goes to the lead, the round still waits for beta.
    edits(&w, agent, &a, &format!("{dir}/a.txt"));
    write(&dir, "a.txt", "x");
    ends(&w, &a, "Wrote a.txt.");
    assert_eq!(now(&run.id).step, "waiting for beta");
    let row = crew(&w, &lead).into_iter().find(|t| t["name"] == "alpha").unwrap();
    assert_eq!((row["state"].as_str(), row["files"].clone()), (Some("done"), json!(["a.txt"])), "{row}");
    lead_hears(&w, &lead, "Alpha is done; waiting for beta.");
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.step.as_str(), r.round), ("working", "waiting for beta", 1), "the news was Cue's: the round goes on, unchecked: {}", r.why);

    // Beta too: the lead's turn after it is the round's end, and the check passes.
    edits(&w, agent, &b, &format!("{dir}/b.txt"));
    write(&dir, "b.txt", "x");
    ends(&w, &b, "Wrote b.txt.");
    assert_eq!(now(&run.id).status, "working", "the check waits for the lead's turn after its teammates");
    lead_hears(&w, &lead, "Both done.");
    let r = now(&run.id);
    assert_eq!((r.status.as_str(), r.rounds[0].pass), ("green", Some(true)), "{}", r.why);
}

#[test]
fn a_pi_loop_s_teammates_each_own_their_files_and_the_check_waits_for_all() {
    teammates_own_their_files_and_the_check_waits_for_all("pi", Agent::Pi);
}

#[test]
fn a_codex_loop_s_teammates_each_own_their_files_and_the_check_waits_for_all() {
    teammates_own_their_files_and_the_check_waits_for_all("codex", Agent::Codex);
}

#[test]
fn make_this_a_loop_in_a_pi_or_codex_chat_takes_its_open_crew_members_as_teammates() {
    for agent in ["pi", "codex"] {
        let w = World::new();
        let dir = repo(&w, "proj", "feature");
        let opts = crate::ipc::StartOpts { hosted: true, ..Default::default() };
        let chat = crate::ipc::start_session_with(w.hub(), agent, &dir, "", "crew-chat", &opts).unwrap()["session_id"].as_str().unwrap().to_string();
        ends(&w, &chat, "Splitting it.\nCREW: alpha | Write a.txt; you own a.txt.");
        member(&w, &chat, "alpha");
        let draft = w.hub().loop_draft(&chat).unwrap();
        assert_eq!(draft.more.agent, agent);
        let names: Vec<(&str, &str)> = draft.more.mates.iter().map(|m| (m.name.as_str(), m.what.as_str())).collect();
        assert_eq!(names, vec![("alpha", "Write a.txt; you own a.txt.")], "{agent}: its crew member is the loop's teammate");
        assert_eq!(draft.more.sources.get("mates").map(String::as_str), Some("the team now"), "{agent}: {:?}", draft.more.sources);
    }
}

#[test]
fn a_pi_or_codex_loop_s_teammate_writing_another_s_file_stops_the_loop() {
    for agent in ["pi", "codex"] {
        let w = World::new();
        let (dir, run) = loop_on(&w, agent, "true", mates());
        let lead = run.session_id.clone();
        ends(&w, &lead, "CREW: alpha | Write a.txt; you own a.txt.");
        let a = member(&w, &lead, "alpha");
        edits(&w, agent, &a, &format!("{dir}/b.txt"));
        write(&dir, "b.txt", "x");
        ends(&w, &a, "Wrote b.txt.");
        lead_hears(&w, &lead, "Alpha is done.");
        let r = now(&run.id);
        assert_eq!((r.status.as_str(), r.stop.as_str(), r.why.as_str()), ("stopped", "scope", "Teammate alpha changed the file b.txt that beta owns."), "{agent}");
    }
}

#[test]
fn a_pi_or_codex_loop_s_teammate_writing_outside_the_loop_s_folder_stops_the_loop() {
    for agent in ["pi", "codex"] {
        let w = World::new();
        let (dir, run) = loop_on(&w, agent, "true", mates());
        let lead = run.session_id.clone();
        ends(&w, &lead, "CREW: alpha | Write a.txt; you own a.txt.");
        let a = member(&w, &lead, "alpha");
        let away = w.home().join("elsewhere/notes.txt").to_string_lossy().to_string();
        edits(&w, agent, &a, &away);
        edits(&w, agent, &a, &format!("{dir}/a.txt"));
        write(&dir, "a.txt", "x");
        ends(&w, &a, "Done.");
        lead_hears(&w, &lead, "Alpha is done.");
        let r = now(&run.id);
        assert_eq!((r.status.as_str(), r.stop.as_str()), ("stopped", "outside"), "{agent}: {}", r.why);
        assert!(r.why.contains("notes.txt") && r.own.contains(&"a.txt".to_string()), "{agent}: {} {:?}", r.why, r.own);
    }
}

#[test]
fn a_pi_or_codex_loop_s_teammate_gone_quiet_is_woken_once_with_a_crew_to_line_and_quiet_again_stops_the_loop() {
    for agent in ["pi", "codex"] {
        let w = World::new();
        let (_, run) = loop_on(&w, agent, "test -f a.txt", vec![Mate { name: "alpha".into(), what: "the a side".into(), files: vec!["a.txt".into()] }]);
        let lead = run.session_id.clone();
        ends(&w, &lead, "CREW: alpha | Write a.txt; you own a.txt.");
        let a = member(&w, &lead, "alpha");
        assert_eq!(now(&run.id).step, "waiting for alpha");
        // Its session writes nothing for longer than Cue's stuck threshold.
        let log = w.hub().session_origin(&a).unwrap().transcript_path;
        assert!(!log.is_empty(), "{agent}: a member's session has a log Cue watches");
        crate::testing::Transcript::at(&log).prompt("Write a.txt.");
        let later = crate::clock::now_ms() + 30 * 60_000;
        let wakes = |w: &World| w.hosted.sent().iter().filter(|(s, t)| *s == lead && t.contains("Wake it once with a line CREW TO: alpha |")).count();
        w.hub().catch_stuck(later);
        w.settle();
        assert_eq!(wakes(&w), 1, "{agent}: {:?}", w.hosted.sent());
        assert_eq!(now(&run.id).quiet_mates, vec!["alpha".to_string()]);
        // The lead wakes it; it writes again, then goes quiet again: the loop stops for you, once.
        lead_hears(&w, &lead, "CREW TO: alpha | Where are you? Finish a.txt.");
        w.turn_starts(&a);
        w.settle();
        crate::testing::Transcript::at(&log).prompt("Where are you?");
        w.hub().catch_stuck(later + 30 * 60_000);
        w.settle();
        let r = now(&run.id);
        assert_eq!((r.status.as_str(), r.stop.as_str()), ("stopped", "mate"), "{agent}: {}", r.why);
        assert!(r.why.starts_with("alpha in the crew went quiet again with nothing running"), "{}", r.why);
        assert_eq!(wakes(&w), 1, "never woken twice");
    }
}
