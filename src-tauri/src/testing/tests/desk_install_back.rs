//! An item waiting to install, its install not started, sent back to work (#1420): your Send back, your question, or
//! the lead's route back to its holder puts it back to working, and its install waits for its next DONE. One whose
//! install is under way finishes that first, then goes back to working.

use super::desk_commit::{ends, item, tick};
use super::desk_finish::{done_in_cue, step};
use super::team::{says, writes};
use crate::hosted::HostedEvent;
use crate::testing::World;

fn holder(w: &World, project: &str) -> String {
    item(w, project, "Header jumps")["holder"]["sid"].as_str().unwrap().to_string()
}

fn state(w: &World, project: &str) -> String {
    item(w, project, "Header jumps")["state"].as_str().unwrap_or("").to_string()
}

/// Its holder takes what it was sent, changes a file and says DONE: waiting to install again.
fn done_again(w: &World, dir: &std::path::Path, h: &str, id: &str, project: &str) {
    w.hosted_says(h, HostedEvent::Taken { text: "on it".into() });
    says(w, h, writes("toolu_B", "agentB", "fixer", &[dir.join("a.txt").to_string_lossy().to_string()]));
    ends(w, h, &format!("Fixed it.\nDONE: #{id}"));
    let it = item(w, project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["finish"]["step"].as_str()), (Some("finishing"), Some("queued")), "{it}");
}

#[test]
fn sent_back_while_waiting_to_install_it_is_working_and_its_install_waits_for_its_next_done() {
    let w = World::new();
    let (fake, dir, project, id) = done_in_cue(&w);
    assert_eq!(step(&w, &project), "queued");
    let h = holder(&w, &project);
    w.hub().desk_item_act(&id, "send_back", "The header still jumps on a small window").unwrap();
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "working", "{it}");
    w.hosted_says(&h, HostedEvent::Taken { text: "on it".into() });
    w.advance(31 * 60_000);
    tick(&w);
    assert!(fake.started().is_empty(), "its install waits for its next DONE: {:?}", fake.started());
    assert_eq!(state(&w, &project), "working");
    done_again(&w, &dir, &h, &id, &project);
}

#[test]
fn a_question_while_waiting_to_install_puts_it_to_work_and_holds_its_install_till_answered() {
    let w = World::new();
    let (fake, dir, project, id) = done_in_cue(&w);
    let h = holder(&w, &project);
    w.hub().desk_item_act(&id, "note", "Why does the header need a fixed height?").unwrap();
    w.settle();
    assert_eq!(state(&w, &project), "working", "at work answering");
    w.hosted_says(&h, HostedEvent::Taken { text: "a question".into() });
    w.advance(31 * 60_000);
    tick(&w);
    assert!(fake.started().is_empty(), "nothing installs while it's at work: {:?}", fake.started());
    done_again(&w, &dir, &h, &id, &project);
}

#[test]
fn a_question_answered_with_no_change_puts_it_back_waiting_to_install() {
    let w = World::new();
    let (_, _dir, project, id) = done_in_cue(&w);
    let h = holder(&w, &project);
    w.hub().desk_item_act(&id, "note", "Why does the header need a fixed height?").unwrap();
    w.settle();
    assert_eq!(state(&w, &project), "working");
    w.hosted_says(&h, HostedEvent::Taken { text: "a question".into() });
    ends(&w, &h, "Because the logo sits in it; nothing to change.");
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["finish"]["step"].as_str()), (Some("finishing"), Some("queued")), "{it}");
}

#[test]
fn the_leads_route_back_while_waiting_to_install_puts_it_to_work_not_a_note() {
    let w = World::new();
    let (fake, dir, project, id) = done_in_cue(&w);
    let h = holder(&w, &project);
    let l = super::desk::desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    w.advance(1000);
    ends(&w, &l, &format!("ROUTE: #{id} -> cue-teams | why: the header still jumps on a small window"));
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "working", "{it}");
    assert!(it["finish"].is_null(), "off its install: {it}");
    let told = w.hosted.sent().into_iter().filter(|(s, _)| *s == l).map(|(_, t)| t).collect::<Vec<_>>().join("\n");
    assert!(!told.contains("Noted:"), "not turned into a note: {told}");
    w.advance(31 * 60_000);
    tick(&w);
    assert!(fake.started().is_empty(), "{:?}", fake.started());
    done_again(&w, &dir, &h, &id, &project);
}

#[test]
fn sent_back_while_installing_it_finishes_the_install_then_goes_back_to_work() {
    let mut w = World::new();
    let (fake, dir, project, id) = done_in_cue(&w);
    let head = super::team::git(&dir, &["rev-parse", "HEAD"]).trim().to_string();
    let h = holder(&w, &project);
    w.hub().desk_install_now(&id).unwrap();
    assert_eq!(fake.started().len(), 1);
    assert_eq!(step(&w, &project), "building");
    w.hub().desk_item_act(&id, "send_back", "The header still jumps on a small window").unwrap();
    w.settle();
    assert_eq!(state(&w, &project), "finishing", "its install goes on");
    fake.goes("installing", "");
    tick(&w);
    fake.goes("installed", "");
    tick(&w);
    assert_eq!(state(&w, &project), "finishing", "installed, Cue not restarted on it yet");
    assert!(!w.hosted.sent().iter().any(|(s, t)| *s == h && t.contains("The header still jumps on a small window")), "nothing sent yet");
    // Cue restarts on the install: it has the commit, the install is over, and your Send back goes.
    w.relaunch();
    fake.runs(&head);
    w.hub().desk_set_installer(fake.clone());
    tick(&w);
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "working", "back to work once installed: {it}");
    assert!(w.hosted.sent().iter().any(|(s, t)| *s == h && t.contains("The header still jumps on a small window")), "its holder gets your words");
}
