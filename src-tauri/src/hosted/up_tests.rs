//! A session's process that isn't up yet, as its host sees it (#2162): a real host (in this process) and the stand-in
//! Claude, which runs a slow start hook and answers nothing until it's done, as Claude Code 2.1.358 does.

use super::hosts_tests::{cue_coming_back, echo, host, init, report, spec, until_event, until_logged};
use super::running::Hosted;
use super::{HostedEvent, Start, Up};
use crate::testing::{until, FakeClaude};
use serde_json::json;
use std::time::Duration;

fn hook(subtype: &str) -> serde_json::Value {
    json!({ "type": "system", "subtype": subtype, "hook_id": "h1", "hook_name": "SessionStart:startup", "hook_event": "SessionStart" })
}

fn answer() -> serde_json::Value {
    json!({ "type": "control_response", "response": { "subtype": "success", "request_id": "cue-1", "response": {} } })
}

/// A message sent meanwhile waits in its input and is read once it's up: the host neither loses it nor sends it twice,
/// whether or not Cue itself is started again in between.
#[test]
fn a_slow_start_is_known_by_its_host_lines_and_what_was_sent_meanwhile_is_read_once_also_after_cue_restarts() {
    for cue_restarts in [false, true] {
        let p = host("slowup");
        let start = Start::fresh();
        let sid = start.session_id().to_string();
        let fake = FakeClaude::new().say(hook("hook_started")).pause_ms(1500).say(hook("hook_response")).say(answer()).wait_for("first words").say(init(&sid)).say(echo("first words")).wait_for("second words").say(echo("second words"));
        let hosts = cue_coming_back(&p);
        let (r, rx) = report();
        hosts.start(&spec(&fake, start), r).unwrap();
        until("its start hook runs", || hosts.up(&sid) == Up::Starting { hook: true });
        assert!(hosts.doing_was(&sid).contains("last printed system/hook_started"), "{}", hosts.doing_was(&sid));
        hosts.send(&sid, "first words").unwrap();
        hosts.send(&sid, "second words").unwrap();
        until_logged(&p, &sid, "second words");
        let asked = hosts.ask_reading(&sid).unwrap();
        assert!(asked.recv_timeout(Duration::from_millis(300)).is_err(), "asked while it starts, it says nothing");
        let (hosts, rx) = if cue_restarts {
            hosts.close_all();
            let hosts = cue_coming_back(&p);
            let (r, rx) = report();
            let back = hosts.reattach(&spec(&fake, Start::Resume(sid.clone())), r).unwrap().unwrap();
            assert!(back.started.is_some());
            assert_eq!(hosts.up(&sid), Up::Starting { hook: true }, "read back from its host's log");
            (back.go)();
            (hosts, rx)
        } else {
            (hosts, rx)
        };
        let seen = until_event(&rx, |e| matches!(e, HostedEvent::Taken { text } if text == "second words"));
        assert_eq!(seen.iter().filter(|e| matches!(e, HostedEvent::Up)).count(), 1, "{seen:?}");
        assert_eq!(hosts.up(&sid), Up::Up);
        for text in ["first words", "second words"] {
            assert_eq!(super::hosts_tests::heard_times(&fake, text), 1, "{text}");
        }
        hosts.close(&sid);
    }
}
