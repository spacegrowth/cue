//! A request of Cue's own (an MCP server turned on or off) to a session its host runs, as it goes to a session on
//! another machine (#1530): one answered slowly is waited for, one never answered says so within the wait, and one
//! asked while the machine can't be reached says so at once and is never sent later. A real host (in this process)
//! and the stand-in Claude (testing::FakeClaude).

use super::hosts_tests::{cue_coming_back, host, running_session, until_logged};
use super::running::{set_control_wait, Hosted};
use crate::testing::{until, FakeClaude};
use serde_json::json;
use std::time::{Duration, Instant};

fn toggle_off() -> serde_json::Value {
    json!({ "subtype": "mcp_toggle", "serverName": "linear", "enabled": false })
}

fn heard_toggle(fake: &FakeClaude) -> bool {
    fake.heard().iter().any(|v| v["request"]["subtype"] == "mcp_toggle")
}

#[test]
fn a_switch_its_claude_code_answers_slowly_is_waited_for_and_both_ends_are_in_the_hosts_log() {
    let p = host("mslow");
    let fake = FakeClaude::new().answer_control("mcp_toggle", 1500, json!({}));
    let hosts = cue_coming_back(&p);
    let (sid, _, _rx) = running_session(&hosts, &fake);
    let t = Instant::now();
    assert_eq!(hosts.control(&sid, toggle_off()), Ok(json!({})));
    assert!(t.elapsed() >= Duration::from_millis(1400), "it waited for the answer: {:?}", t.elapsed());
    // The machine's side: the request written to Claude Code's input, and its answer.
    until_logged(&p, &sid, "mcp_toggle");
    until_logged(&p, &sid, "control_response");
    hosts.close(&sid);
}

#[test]
fn a_switch_its_claude_code_never_answers_says_so_once_the_wait_is_over() {
    let p = host("mnever");
    let fake = FakeClaude::new();
    let hosts = cue_coming_back(&p);
    let (sid, _, _rx) = running_session(&hosts, &fake);
    set_control_wait(1000);
    let t = Instant::now();
    assert_eq!(hosts.control(&sid, toggle_off()), Err("no answer in 1 s".into()));
    assert!(t.elapsed() < Duration::from_secs(5), "not stuck: {:?}", t.elapsed());
    until("it got there: it just wasn't answered", || heard_toggle(&fake));
    hosts.close(&sid);
}

#[test]
fn a_switch_flipped_while_the_machine_cant_be_reached_says_so_at_once_and_is_never_sent_later() {
    let p = host("mdown");
    let fake = FakeClaude::new();
    let hosts = cue_coming_back(&p);
    let (sid, _, _rx) = running_session(&hosts, &fake);
    // The host can't be reached again: its socket is gone, and the connection drops.
    std::fs::remove_file(p.home.join("host.sock")).unwrap();
    hosts.drop_connection();
    until("the connection is down", || !hosts.connected());
    let t = Instant::now();
    assert_eq!(hosts.control(&sid, toggle_off()), Err(super::remote::UNREACHABLE.into()));
    assert!(t.elapsed() < Duration::from_secs(1), "said at once: {:?}", t.elapsed());
    assert!(!hosts.holding(&sid), "nothing held for later");
    std::thread::sleep(Duration::from_millis(1500));
    assert!(!heard_toggle(&fake), "never sent");
}
