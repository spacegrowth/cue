//! A background command whose end Cue never hears of (#1732): a session at its prompt "Running tests…" for good, never
//! idle, so never put to rest or closed. Claude Code tells a session its command ended (a notice in its log, an exit
//! line in its output file) only while its process runs; once that process is gone, so is the command, notice or not.
//! A session Cue hosts whose process has gone runs nothing, and a process started again on its conversation never
//! counts a command the one before it started. A notice Claude Code only queued, never handed over, ends it too.

use crate::hosted::HostedEvent;
use crate::ipc::{start_session_with, StartOpts};
use crate::testing::{Transcript, World};

/// A session Cue runs, its turn ended with its tests still running in the background: its id.
fn tests_left_running(w: &World) -> String {
    let opts = StartOpts { hosted: true, perm: "auto".into(), ..Default::default() };
    let r = start_session_with(w.hub(), "claude", &w.home().to_string_lossy(), "go", "trial", &opts).unwrap();
    let sid = r["session_id"].as_str().unwrap().to_string();
    w.hosted_says(&sid, HostedEvent::Taken { text: "go".into() });
    let log = w.hub().session_origin(&sid).unwrap().transcript_path;
    Transcript::at(&log).prompt("go").background_command("b1", "Run the desk tests", "cargo test --lib desk_").assistant("They're running.");
    w.advance(1000);
    ends(w, &sid, "They're running.");
    sid
}

fn ends(w: &World, sid: &str, reply: &str) {
    w.hosted_says(sid, HostedEvent::TurnEnded { text: reply.into(), failed: false, cost_usd: 0.1, unprompted: false });
    w.settle();
}

/// What its card says runs: its words ("" for none) and how many commands.
fn running(w: &World, sid: &str) -> (String, u64) {
    let snap = w.snapshot();
    let s = snap.session(sid);
    (s["running"].as_str().unwrap_or("").to_string(), s["scripts"].as_u64().unwrap_or(0))
}

/// Nothing of it still going: it can be put to rest, and closed once idle long enough.
fn idle(w: &World, sid: &str) -> bool {
    w.hub().read(|st| st.sessions.get(sid).is_some_and(|s| crate::hub::nothing_going(st, s)))
}

/// A message to it (asleep: started again on its conversation) and taken: its log.
fn another_turn(w: &World, sid: &str) -> String {
    w.advance(1000);
    w.send_to(sid, "go on");
    w.hosted_says(sid, HostedEvent::Taken { text: "go on".into() });
    let log = w.hub().session_origin(sid).unwrap().transcript_path;
    Transcript::at(&log).prompt("go on");
    log
}

#[test]
fn a_command_whose_process_went_without_a_word_no_longer_runs_and_one_started_since_does() {
    let w = World::new();
    let sid = tests_left_running(&w);
    assert_eq!(running(&w, &sid), ("Running tests…".to_string(), 1), "its tests run on as its turn ends");
    w.advance(5 * 60_000);
    w.tick(false);
    assert_eq!(running(&w, &sid).1, 1, "still running while its process runs: nothing said they ended");
    assert!(!idle(&w, &sid), "not idle meanwhile");
    // Its Claude went (killed, crashed) and nobody told Cue; the log never says the tests ended.
    w.hosted.exits(&sid);
    w.tick(false);
    assert_eq!(running(&w, &sid), (String::new(), 0), "its process gone, so are its tests");
    assert_eq!(w.snapshot().session(&sid)["background"].as_u64(), Some(0));
    assert_eq!(w.snapshot().state(&sid), "waiting");
    assert!(idle(&w, &sid), "idle: it counts toward the idle limit");
    // Started again on its conversation: the old command, never said to have ended, isn't counted again.
    let log = another_turn(&w, &sid);
    Transcript::at(&log).assistant("Looked again.");
    ends(&w, &sid, "Looked again.");
    assert_eq!(running(&w, &sid), (String::new(), 0), "a new process doesn't count the old one's command");
    // One the new process starts does.
    w.advance(1000);
    w.hosted_says(&sid, HostedEvent::Taken { text: "build it".into() });
    Transcript::at(&log).prompt("build it").background_command("b2", "Build Cue", "cargo build --release").assistant("Building.");
    w.advance(1000);
    ends(&w, &sid, "Building.");
    assert_eq!(running(&w, &sid), ("Building…".to_string(), 1), "its own command runs");
    w.tick(false);
    assert_eq!(running(&w, &sid).1, 1);
    assert!(!idle(&w, &sid));
}

#[test]
fn a_command_whose_end_was_only_queued_never_handed_to_the_session_has_ended() {
    // As two of cue-1413's tests did: Claude Code queued each one's notice as it failed, and never gave it to the session
    // as a message. Its process still runs; the queued notice is the only word of the end in its log.
    let w = World::new();
    let sid = tests_left_running(&w);
    let log = w.hub().session_origin(&sid).unwrap().transcript_path;
    w.advance(60_000);
    let notice = "<task-notification>\n<task-id>b1</task-id>\n<status>failed</status>\n<summary>Background command \"cargo test --lib desk_\" failed with exit code 1</summary>\n</task-notification>";
    Transcript::at(&log).entry(serde_json::json!({"type": "queue-operation", "operation": "enqueue", "content": notice}));
    w.tick(false);
    assert_eq!(running(&w, &sid), (String::new(), 0), "the queued notice ends it");
    assert!(idle(&w, &sid), "idle: it counts toward the idle limit");
    // Handed over later after all: read twice, still one end, nothing back.
    Transcript::at(&log).prompt(notice);
    w.tick(false);
    assert_eq!(running(&w, &sid).1, 0);
}

#[test]
fn an_old_record_with_counts_and_no_log_to_read_them_from_runs_nothing() {
    // As "MCP servers work Pi" was: listed under Working as "a script failed", its saved record still counting a command
    // and an agent, with no log of its for Cue to read them from, so nothing ever looked at them again. Its process runs.
    let w = World::new();
    let opts = StartOpts { hosted: true, perm: "auto".into(), ..Default::default() };
    let r = start_session_with(w.hub(), "pi", &w.home().to_string_lossy(), "go", "trial", &opts).unwrap();
    let sid = r["session_id"].as_str().unwrap().to_string();
    w.hosted_says(&sid, HostedEvent::Taken { text: "go".into() });
    ends(&w, &sid, "Done.");
    w.advance(1000);
    w.hub().write(|st| {
        let s = st.sessions.get_mut(&sid).unwrap();
        s.origin.transcript_path.clear();
        (s.background, s.scripts, s.running) = (2, 1, "Running tests…".into());
        st.sessions.set_task_failed(&sid, crate::clock::now_ms(), "Run the tests", "1 failed");
    });
    assert!(crate::hosted::Hosted::running(&*w.hosted, &sid), "its process runs on");
    assert_eq!(running(&w, &sid).1, 1);
    w.tick(false);
    assert_eq!(running(&w, &sid), (String::new(), 0), "no log: nothing runs");
    assert_eq!(w.snapshot().session(&sid)["background"].as_u64(), Some(0), "no agent either");
    assert!(idle(&w, &sid), "idle: a failed script alone is your turn, and it counts toward the idle limit");
}

#[test]
fn a_record_saved_before_commands_were_counted_saying_running_tests_is_looked_at_again() {
    // As cue-365, cue-377, cue-1413 and cue-1468 were: saved with "Running tests…" before Cue kept a count beside the
    // words, so read back with a count of 0, and only a count made Cue look again. Their processes long gone.
    let mut w = World::new();
    let sid = tests_left_running(&w);
    w.hub().write(|st| {
        let s = st.sessions.get_mut(&sid).unwrap();
        (s.scripts, s.background) = (0, 0);
    });
    assert_eq!(running(&w, &sid), ("Running tests…".to_string(), 0), "the words, no count");
    w.relaunch();
    assert_eq!(running(&w, &sid).0, "Running tests…", "read back so");
    w.tick(false);
    assert_eq!(running(&w, &sid), (String::new(), 0), "looked at again: nothing runs");
    assert!(idle(&w, &sid), "idle: it counts toward the idle limit");
}

#[test]
fn a_command_silent_a_day_while_its_session_sat_at_its_prompt_no_longer_runs() {
    // Whatever Cue can see of its process (a terminal's, a machine out of reach, or one that runs on as here): a day
    // with no word from the command or its session is an end missed, since Claude Code wakes it when one ends.
    let w = World::new();
    let sid = tests_left_running(&w);
    w.advance(23 * 3600 * 1000);
    w.tick(false);
    assert_eq!(running(&w, &sid).1, 1, "under a day: still counted");
    w.advance(3600 * 1000 + 1000);
    w.tick(false);
    assert!(crate::hosted::Hosted::running(&*w.hosted, &sid), "its process runs on");
    assert_eq!(running(&w, &sid), (String::new(), 0), "a day silent: over");
    assert!(idle(&w, &sid), "idle: it counts toward the idle limit");
}

#[test]
fn a_command_left_running_when_cue_restarts_is_over_once_its_process_is() {
    let mut w = World::new();
    let sid = tests_left_running(&w);
    assert_eq!(running(&w, &sid).1, 1);
    // Cue quits (an install, a reboot): the Claude it ran ends with it, and the tests with that.
    w.relaunch();
    assert_eq!(running(&w, &sid).1, 1, "saved as it quit");
    w.tick(false);
    assert_eq!(running(&w, &sid), (String::new(), 0), "after the restart, nothing of it runs");
    assert!(idle(&w, &sid), "idle: it counts toward the idle limit");
    // Woken after the restart: still not counted.
    let log = another_turn(&w, &sid);
    Transcript::at(&log).assistant("Here.");
    ends(&w, &sid, "Here.");
    assert_eq!(running(&w, &sid), (String::new(), 0));
    w.tick(false);
    assert!(idle(&w, &sid));
}
