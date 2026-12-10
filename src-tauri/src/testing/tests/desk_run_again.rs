//! An item stuck after landing (#1580, work/seven-desk-bugs.md 1): its Desk's own steps after landing wait in a batch
//! ("Together, in a batch"), and Cue restarted at the wrong moment. A retry lost with it, or a run marked going with
//! none going, is picked up on the next tick; the lead's RUN AGAIN: #id (or INSTALL: #id) runs one item's steps now,
//! CLOSE clears one whose run was lost, and ROUTE's refusal names its steps after landing, not an install.

use super::desk_commit::{item, routed_with, tick};
use super::desk_finish::sent_to;
use super::desk_lands::{set, Checker};
use super::desk_steps_queue::done_here;
use crate::testing::World;
use serde_json::json;
use std::path::Path;
use std::sync::Arc;

/// A Desk whose step after landing ("Deploy", writing to `ran`) waits in a batch, its item landed and waiting:
/// (project, item, the Desk's lead, where the step writes).
fn landed_waiting(w: &World, step: &str) -> (String, String, String, String) {
    w.hub().desk_set_installer(Arc::new(Checker::default()));
    let ran = w.home().join("deployed").to_string_lossy().to_string();
    let step = step.replace("{ran}", &ran);
    let (_, project, id, h) = routed_with(w, |w, h, _| set(w, h, json!({ "after": "command", "after_steps": [step], "after_when": "queue" })), |_, _, _| {});
    done_here(w, &project, &id, &h);
    let it = item(w, &project, "Header jumps");
    assert_eq!((it["finish"]["step"].as_str(), it["finish"]["steps_wait"].as_bool()), (Some("queued"), Some(true)), "waiting in its batch: {it}");
    let lead = super::desk::desk(w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    (project, id, lead, ran)
}

/// Cue restarted just after marking item `id`'s steps running: marked so, with no run going.
fn marked_running(w: &World, id: &str) {
    w.hub().finish_fin(id, |f| (f.step, f.now) = ("installing".into(), true));
}

fn ran_once(ran: &str) {
    assert_eq!(std::fs::read_to_string(ran).unwrap_or_default(), "in\n", "its steps ran once");
}

fn settled(w: &World) {
    w.settle();
    w.advance(1000);
}

#[test]
fn a_retry_lost_in_a_restart_doesnt_hold_its_batch_the_next_tick_runs_it() {
    let w = World::new();
    let (project, id, _, ran) = landed_waiting(&w, "[Deploy] echo in >> {ran}");
    // Its folder was busy: told to try again in a minute, a retry kept only in memory, gone with a restart.
    w.hub().finish_fin(&id, |f| f.wait = "runs once the project's folder is back on its main line".into());
    w.advance(6 * 60_000);
    tick(&w);
    settled(&w);
    ran_once(&ran);
    assert_eq!(item(&w, &project, "Header jumps")["state"].as_str(), Some("to_check"));
}

#[test]
fn a_run_marked_going_with_none_going_is_picked_up_on_one_tick() {
    let w = World::new();
    let (project, id, _, ran) = landed_waiting(&w, "[Deploy] echo in >> {ran}");
    marked_running(&w, &id);
    w.advance(6 * 60_000);
    tick(&w);
    settled(&w);
    ran_once(&ran);
    assert_eq!(item(&w, &project, "Header jumps")["state"].as_str(), Some("to_check"));
}

#[test]
fn the_leads_run_again_runs_one_items_steps_now_waiting_or_lost() {
    for (line, lost) in [("RUN AGAIN: #{id}", false), ("INSTALL: #{id} | why: its deploy never ran", false), ("RUN AGAIN: #{id}", true)] {
        let w = World::new();
        let (project, id, lead, ran) = landed_waiting(&w, "[Deploy] echo in >> {ran}");
        if lost {
            marked_running(&w, &id);
            w.advance(2 * 60_000);
        }
        super::desk::ends(&w, &lead, &line.replace("{id}", &id));
        settled(&w);
        settled(&w);
        ran_once(&ran);
        assert_eq!(item(&w, &project, "Header jumps")["state"].as_str(), Some("to_check"), "{line}");
        let told = sent_to(&w, &lead);
        assert!(told.iter().any(|t| t.contains(&format!("RUN AGAIN: Running #{id}'s steps after landing now"))), "{line}: {told:?}");
    }
}

#[test]
fn run_again_on_one_stopped_on_its_failed_step_runs_it_again_from_there() {
    let w = World::new();
    let ok = w.home().join("ok").to_string_lossy().to_string();
    let (project, id, lead, ran) = landed_waiting(&w, &format!("[Deploy] test -f {ok} && echo in >> {{ran}}"));
    w.hub().desk_install_now(&id).unwrap();
    settled(&w);
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["finish"]["step"].as_str(), Some("after_failed"), "{it}");
    std::fs::write(&ok, "").unwrap();
    super::desk::ends(&w, &lead, &format!("RUN AGAIN: #{id}"));
    settled(&w);
    settled(&w);
    ran_once(&ran);
    assert_eq!(item(&w, &project, "Header jumps")["state"].as_str(), Some("to_check"));
    assert!(sent_to(&w, &lead).iter().any(|t| t.contains(&format!("RUN AGAIN: Running #{id} again from where it stopped"))), "{:?}", sent_to(&w, &lead));
}

#[test]
fn run_again_on_steps_still_running_starts_nothing_and_says_so() {
    let w = World::new();
    let (project, id, lead, ran) = landed_waiting(&w, "[Deploy] echo in >> {ran}");
    marked_running(&w, &id);
    let live = crate::desk::hub::landing::now_line::Steps::begin(w.hub(), &project, &id, "after", "[Deploy] echo in");
    w.advance(5 * 60_000);
    super::desk::ends(&w, &lead, &format!("RUN AGAIN: #{id}"));
    settled(&w);
    drop(live);
    assert!(!Path::new(&ran).exists(), "nothing started beside the run going");
    assert!(sent_to(&w, &lead).iter().any(|t| t.contains(&format!("RUN AGAIN: #{id}'s steps after landing are running now"))), "{:?}", sent_to(&w, &lead));
}

#[test]
fn close_clears_one_whose_run_was_lost_and_route_names_its_steps_after_landing() {
    let w = World::new();
    let (project, id, lead, _) = landed_waiting(&w, "[Deploy] echo in");
    super::desk::ends(&w, &lead, &format!("ROUTE: #{id} -> new | why: its deploy never ran"));
    settled(&w);
    let told = sent_to(&w, &lead);
    assert!(told.iter().any(|t| t.contains(&format!("Refused: #{id} is on main and waiting for its steps after landing (RUN AGAIN: #{id} runs them now)"))), "{told:?}");
    marked_running(&w, &id);
    w.advance(2 * 60_000);
    super::desk::ends(&w, &lead, &format!("CLOSE: #{id} | why: its deploy ran by hand"));
    settled(&w);
    settled(&w);
    assert!(!sent_to(&w, &lead).iter().any(|t| t.contains("being committed or installed right now")), "{:?}", sent_to(&w, &lead));
    assert_eq!(item(&w, &project, "Header jumps")["state"].as_str(), Some("done"));
}
