//! A message to the Desk's lead right after Cue restarts (#1109): it waits only for the lead to be picked up again,
//! not for every session cue-host kept, so it reaches the lead and is taken at once instead of saying Sending… for
//! as long as the whole pickup takes.

use super::desk::{ends, holder, new_lead, sent_to};
use super::hosted::running;
use crate::hosted::HostedEvent;
use crate::testing::World;
use std::time::{Duration, Instant};

#[test]
fn a_message_to_the_lead_right_after_a_restart_waits_only_for_the_lead_and_is_taken_at_once() {
    let mut w = World::new();
    let (holder, project) = holder(&w);
    let l = new_lead(&w, &project);
    // Other sessions cue-host keeps too, each a slow pickup (a round trip to the host, a read of its conversation).
    let others: Vec<String> = (0..4).map(|n| {
        let sid = running(&w, &format!("job {n}"));
        ends(&w, &sid, "Done.");
        sid
    }).collect();
    for sid in others.iter().chain([&holder, &l]) {
        w.hosted.under_host(sid);
    }
    w.hosted.slow_reattach(300);
    let t0 = Instant::now();
    let picking = w.relaunch_as_cue_starts();
    let before = sent_to(&w, &l).len();
    crate::ipc::desk_send_with(w.hub(), &project, "Asking about the footer.").unwrap();
    let took = t0.elapsed();
    // Six pickups of 300 ms: the whole pickup is 1.8 s. The lead is picked up first, so the message goes after one.
    assert!(took < Duration::from_millis(1200), "it waited for every session's pickup, not the lead's: {took:?}");
    assert_eq!(w.hosted.reattached().first(), Some(&l), "the Desk's lead is picked up first");
    let sent = sent_to(&w, &l);
    assert_eq!(sent.len(), before + 1, "handed to the lead: {sent:?}");
    assert!(sent.last().unwrap().ends_with("Asking about the footer."), "{sent:?}");
    let mine = w.snapshot().last_yours(&l);
    assert!(mine["text"].as_str().unwrap().ends_with("Asking about the footer.") && mine["pending"] == true, "in its chat, on its way: {mine}");
    // Its turn starts with it: taken, no longer Sending….
    w.hosted_says(&l, HostedEvent::TurnStarted);
    let mine = w.snapshot().last_yours(&l);
    assert!(mine["pending"].is_null() && mine["unsent"].is_null(), "taken as its turn starts: {mine}");
    picking.join().unwrap();
    assert!(w.hosted.sent_mid_pickup().is_empty(), "never sent to a session while it was being picked up: {:?}", w.hosted.sent_mid_pickup());
}

/// A session picked up after the lead still has a message to it wait for its own pickup: never sent to mid-pickup.
#[test]
fn a_message_to_a_session_picked_up_later_waits_for_its_own_pickup() {
    let mut w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    let sid = running(&w, "go");
    ends(&w, &sid, "Done.");
    w.hosted.under_host(&sid);
    w.hosted.under_host(&l);
    w.hosted.slow_reattach(400);
    let t0 = Instant::now();
    let picking = w.relaunch_as_cue_starts();
    w.ask(serde_json::json!({ "type": "send_to", "session_id": sid, "text": "next" }));
    assert!(t0.elapsed() >= Duration::from_millis(800), "it waited for its own pickup, after the lead's: {:?}", t0.elapsed());
    picking.join().unwrap();
    assert!(w.hosted.sent_mid_pickup().is_empty(), "{:?}", w.hosted.sent_mid_pickup());
    assert!(w.hosted.sent().contains(&(sid.clone(), "next".to_string())), "then it went: {:?}", w.hosted.sent());
}
