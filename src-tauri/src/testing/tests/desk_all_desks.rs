//! One limit per machine across all Desks (#1830): two Desks busy on one machine never have more of their items at
//! work there together than its own number (Machines), those over it wait "for room on box (all Desks)", and they start
//! in the order they began waiting, whichever Desk they're on.

use crate::desk::{DeskItem, Holder};
use crate::testing::World;

/// Box added, and five sessions on it.
fn box_with_sessions(w: &World) -> (crate::testing::FakeSsh, Vec<String>) {
    let ssh = crate::testing::FakeSsh::new();
    ssh.host("box", crate::testing::RUNS_IT);
    crate::machines::add("box", "").unwrap();
    let sids: Vec<String> = (1..=5).map(|n| format!("on-box-{n}")).collect();
    for s in &sids {
        w.session(s).on_machine("box").started();
    }
    (ssh, sids)
}

/// Item `id` of Desk `desk`, held by session `sid` on box: at work, or routed there and waiting for a slot since `at`.
fn item(id: &str, desk: &str, sid: &str, working: bool, at: u64) -> DeskItem {
    DeskItem {
        id: id.into(),
        project: desk.into(),
        title: format!("Item {id}"),
        done_when: "it works".into(),
        state: if working { "working".into() } else { "queued".into() },
        slot_wait: !working,
        queued_at: at,
        holder: Some(Holder { kind: "session".into(), sid: sid.into(), name: sid.into(), machine: "box".into(), ..Default::default() }),
        ..Default::default()
    }
}

fn state_of(w: &World, id: &str) -> String {
    w.hub().read(|st| st.desk.item(id).map(|i| i.state.clone()).unwrap_or_default())
}

fn done(w: &World, id: &str) {
    let id = id.to_string();
    w.hub().write(|st| st.desk.item_mut(&id).unwrap().state = "done".into());
    w.hub().desk_queue_tick();
    w.advance(1000);
}

#[test]
fn two_desks_over_a_machines_limit_wait_and_start_oldest_first_whichever_desk() {
    let w = World::new();
    let (_ssh, s) = box_with_sessions(&w);
    crate::config::set("machines.at_once", serde_json::json!({ "box": 2 })).unwrap();
    // Each Desk alone has room on box (3 at once there by default); together they're at box's 2.
    w.hub().write(|st| {
        st.desk.items.push(item("901", "alpha", &s[0], true, 0));
        st.desk.items.push(item("902", "beta", &s[1], true, 0));
        st.desk.items.push(item("903", "alpha", &s[2], false, 3000));
        st.desk.items.push(item("904", "beta", &s[3], false, 1000));
        st.desk.items.push(item("905", "alpha", &s[4], false, 2000));
    });
    w.hub().desk_queue_tick();
    w.advance(1000);
    assert_eq!(w.hub().read(|st| crate::desk::hub::turn::all_desks::at_work(st, "box", "")), 2);
    for id in ["903", "904", "905"] {
        assert_eq!(state_of(&w, id), "queued", "box is full across both Desks: #{id}");
        let shown = w.hub().item_shown(id).unwrap();
        assert_eq!(shown.all_desks_wait, "box", "its row says it waits for room on box (all Desks): {shown:?}");
    }
    let line = w.hub().read(|st| crate::desk::hub::turn::all_desks::lead_line(st, "alpha"));
    assert!(line.contains("box 2 (2 at work)"), "every Desk's lead is told the limit: {line}");
    // One of alpha's finishes: beta's #904, waiting longest, starts; neither of alpha's.
    done(&w, "901");
    assert_eq!((state_of(&w, "904"), state_of(&w, "905"), state_of(&w, "903")), ("working".into(), "queued".into(), "queued".into()));
    // One of beta's finishes: alpha's #905 (waiting since 2000) before its #903 (3000).
    done(&w, "902");
    assert_eq!((state_of(&w, "905"), state_of(&w, "903")), ("working".into(), "queued".into()));
    assert_eq!(w.hub().read(|st| crate::desk::hub::turn::all_desks::at_work(st, "box", "")), 2, "never more than box's 2");
    done(&w, "904");
    assert_eq!(state_of(&w, "903"), "working");
}

#[test]
fn a_machines_limit_not_set_is_the_highest_any_desk_has_there_and_is_kept_in_range() {
    let w = World::new();
    let (_ssh, s) = box_with_sessions(&w);
    w.hub().write(|st| st.desk.items.push(item("911", "alpha", &s[0], true, 0)));
    crate::desk::machine_pref::save_at_once("alpha", &std::collections::BTreeMap::from([("box".to_string(), 4)])).unwrap();
    assert_eq!(w.hub().read(|st| crate::desk::hub::turn::all_desks::limit(st, "box")), 4, "alpha's 4 on box");
    let caps = w.hub().read(crate::desk::hub::turn::all_desks::view);
    let boxed = caps.as_array().unwrap().iter().find(|c| c["machine"] == "box").cloned().unwrap();
    assert_eq!((boxed["n"].as_u64(), boxed["set"].as_bool(), boxed["at_work"].as_u64()), (Some(4), Some(false), Some(1)), "{boxed}");
    assert!(crate::config::set("machines.at_once", serde_json::json!({ "box": 21 })).is_err(), "past the most it takes");
    crate::config::set("machines.at_once", serde_json::json!({ "": 5, "box": 1 })).unwrap();
    assert_eq!(w.hub().read(|st| (crate::desk::hub::turn::all_desks::limit(st, "box"), crate::desk::hub::turn::all_desks::limit(st, ""))), (1, 5), "yours wins");
}
