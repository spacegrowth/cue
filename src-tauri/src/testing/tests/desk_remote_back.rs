//! An item worked on another machine that comes back from landing (#1429): its work was fetched here into a copy of
//! Cue's own (`remote-<id>`, desk/hub/landing/remote_item.rs), which is never its holder's folder. Sent to its holder
//! again, the brief names the folder and branch it really works in on that machine.

use super::desk_commit::{ends, item};
use super::desk_remote::{done_there, routed_there_with, works_there};
use crate::testing::World;
use std::path::PathBuf;

/// An item worked on "box" whose check failed here: its fetched work in Cue's copy `remote-<id>`. (clone there,
/// project, id, holder, lead), and the machine (kept for the test).
fn check_failed_there(w: &World) -> ((PathBuf, String, String, String, String), crate::testing::FakeSsh) {
    let ((_, _, there, project, id, h), ssh) = routed_there_with(w, |w, project, _| {
        w.hub().desk_lands_set(project, &serde_json::json!({ "check": "command", "check_steps": ["exit 1"] })).unwrap();
    });
    works_there(&there, &id, "a.txt", "a\n", "first go");
    ends(w, &h, &done_there(&there, &id));
    w.advance(1000);
    let it = item(w, &project, "Header jumps");
    assert_eq!(it["finish"]["step"].as_str(), Some("check_failed"), "{it}");
    assert!(it["tree"]["path"].as_str().unwrap_or_default().ends_with(&format!("/remote-{id}")), "its fetched work in Cue's copy here: {it}");
    let lead = w.hub().read(|st| st.desk.lead_sid(&project).map(str::to_string)).unwrap();
    ((there, project, id, h, lead), ssh)
}

/// Seen on #1401: routed to a new session (after a stall), its brief named Cue's copy here too.
#[test]
fn an_item_from_another_machine_routed_to_a_new_session_is_never_told_cues_copy_of_its_fetched_work() {
    let w = World::new();
    let ((_, _, id, h, lead), _ssh) = check_failed_there(&w);
    ends(&w, &lead, &format!("ROUTE: #{id} -> new | why: its session stalled"));
    w.advance(1000);
    let briefs: Vec<String> = w.hosted.sent().into_iter().filter(|(s, t)| *s != h && *s != lead && t.contains(&crate::desk::brief_marker(&id))).map(|(_, t)| t).collect();
    assert!(!briefs.is_empty(), "a new session briefed: {:?}", w.hosted.sent());
    assert!(briefs.iter().all(|b| !b.contains(&format!("remote-{id}"))), "never Cue's own copy here: {briefs:?}");
}

#[test]
fn an_item_from_another_machine_routed_back_after_its_check_failed_is_told_its_folder_there() {
    let w = World::new();
    let ((there, _, id, h, lead), _ssh) = check_failed_there(&w);
    // The lead sends it back to the same session on the machine to fix.
    ends(&w, &lead, &format!("ROUTE: #{id} -> cue-teams | why: its check failed; fix it"));
    w.advance(1000);
    let brief = w.hosted.sent().into_iter().filter(|(s, t)| *s == h && t.contains("Why you: its check failed")).map(|(_, t)| t).last();
    let brief = brief.unwrap_or_else(|| panic!("briefed again: {:?}", w.hosted.sent()));
    assert!(!brief.contains(&format!("remote-{id}")), "never Cue's own copy here: {brief}");
    assert!(brief.contains(&there.to_string_lossy().to_string()) && brief.contains(&format!("desk/{id}")), "its folder and branch there: {brief}");
    assert!(brief.contains(&format!("DONE: #{id} | branch: desk/{id} | commit: ")), "how to say DONE from there: {brief}");
}
