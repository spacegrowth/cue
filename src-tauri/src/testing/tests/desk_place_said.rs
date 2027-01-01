//! #2106: the last five Desk settings changed by telling the lead, as #2097 changes the rest: the project folder,
//! which machine work lands on, which machine the lead runs on, how long an install waits and who commits crew work.
//! Each is saved at once, one line with Undo, the settings screen showing it; a folder that is missing or isn't a
//! repository, or a machine Cue doesn't know or can't reach, is refused with a plain reason and the old setting stays.
//! A move of the lead waits for its turn to end, and the Desk keeps its chat and the messages waiting for it.

use super::desk::{desk, ends, holder, new_lead, sent_to};
use super::desk_remote::routed_there;
use super::desk_remote_lead::desk_led_from_box;
use super::desk_unstick::you_write;
use crate::hosted::HostedEvent;
use crate::testing::World;
use serde_json::json;

/// The change id in Cue's "Done: …" about `words`, told to any of `leads`.
fn done_id(w: &World, leads: &[&str], words: &str) -> String {
    let all: Vec<String> = leads.iter().flat_map(|l| sent_to(w, l)).collect();
    let said = all.iter().rev().find(|t| t.contains("Done: ") && t.contains(words)).unwrap_or_else(|| panic!("not done: {words}: {all:?}"));
    said.split("(change ").nth(1).and_then(|r| r.split(')').next()).unwrap().to_string()
}

fn refused(w: &World, lead: &str, line: &str) -> String {
    sent_to(w, lead).into_iter().rev().find(|t| t.starts_with(&format!("Not asked: {line}"))).unwrap_or_else(|| panic!("not refused: {line}: {:?}", sent_to(w, lead)))
}

/// Machine `m` not answering, as Cue's check of it found.
fn unreachable(w: &World, m: &str) {
    let off = crate::desk::hub::landing::health::Off { kind: crate::desk::hub::landing::health::ANSWER, why: "it didn't answer".into(), since: 1, asked: 1 };
    w.hub().write(|st| st.desk.run.machine_off.insert(m.to_string(), off));
}

#[test]
fn install_after_and_who_commits_change_from_chat_with_undo() {
    let w = World::new();
    let (_h, project) = holder(&w);
    let l = new_lead(&w, &project);
    let set = |w: &World| desk(w, &project)["lands"]["set"].clone();
    // Install after: minutes, as the settings screen's − n + has them.
    ends(&w, &l, "LANDS: install after -> 15 | why: batch the morning's work");
    assert_eq!(set(&w)["install_wait"], json!(15), "{:?}", sent_to(&w, &l));
    let id = done_id(&w, &[&l], "install after → 15 minutes");
    ends(&w, &l, "LANDS: install after -> 500 | why: wait longer");
    assert!(refused(&w, &l, "LANDS: install after -> 500").contains("0 to 120"));
    ends(&w, &l, "LANDS: install after -> soon | why: they said so");
    assert!(refused(&w, &l, "LANDS: install after -> soon").contains("minutes"));
    assert_eq!(set(&w)["install_wait"], json!(15), "the old setting stays");
    ends(&w, &l, "LANDS: install after -> 0 minutes | why: no wait");
    assert_eq!(set(&w)["install_wait"], json!(0));
    // Undo puts back what was there; an older change to it, changed since, can't be undone any more.
    w.hub().desk_lands_undo(&project, &done_id(&w, &[&l], "install after → no wait")).unwrap();
    assert_eq!(set(&w)["install_wait"], json!(15));
    assert!(w.hub().desk_lands_undo(&project, &id).is_err());

    // Who commits crew work: each of the settings screen's three choices, by its words or its key.
    ends(&w, &l, "LANDS: who commits -> I do | why: they review it all themselves");
    assert_eq!(set(&w)["crew_review"], "never", "{:?}", sent_to(&w, &l));
    let id = done_id(&w, &[&l], "who commits crew work → I do");
    ends(&w, &l, "LANDS: who commits crew work -> Cue, right away | why: faster");
    assert_eq!(set(&w)["crew_review"], "commit");
    ends(&w, &l, "LANDS: who commits -> review | why: back to a review first");
    assert_eq!(set(&w)["crew_review"], "code");
    ends(&w, &l, "LANDS: who commits -> nobody | why: they said so");
    assert!(refused(&w, &l, "LANDS: who commits -> nobody").contains("Cue, after a clean review"));
    assert_eq!(set(&w)["crew_review"], "code", "the old setting stays");
    w.hub().desk_lands_undo(&project, &done_id(&w, &[&l], "who commits crew work → Cue, after a clean review")).unwrap();
    assert_eq!(set(&w)["crew_review"], "commit", "Undo puts back what was there");
    assert!(w.hub().desk_lands_undo(&project, &id).is_err(), "changed since");

    // The lead's block says each once it isn't as usual.
    let block = w.hub().desk_lands_line(&project);
    assert!(block.contains("Where it runs (LANDS: to change): install after: 15 min · who commits: Cue, right away\n"), "{block}");
}

/// A repository at `home/name`.
fn repo(w: &World, name: &str) -> String {
    let d = w.home().join(name);
    std::fs::create_dir_all(&d).unwrap();
    super::team::git(&d, &["init", "-q", "-b", "main"]);
    std::fs::write(d.join("Cargo.toml"), "x\n").unwrap();
    d.canonicalize().unwrap().to_string_lossy().into_owned()
}

#[test]
fn the_project_folder_changes_from_chat_and_a_missing_folder_or_one_that_isnt_a_repository_is_refused() {
    let w = World::new();
    let (wrong, right) = (repo(&w, "web-app"), repo(&w, "mail-app"));
    let plain = w.home().join("notes");
    std::fs::create_dir_all(&plain).unwrap();
    let r = crate::ipc::desk_start_named(w.hub(), &wrong, true, Some("mail-app")).unwrap();
    let (id, l) = (r["id"].as_str().unwrap().to_string(), r["sid"].as_str().unwrap().to_string());
    let first = sent_to(&w, &l).pop().unwrap_or_default();
    w.hosted_says(&l, HostedEvent::Taken { text: first });
    ends(&w, &l, "I run the Desk now.");
    let it = w.hub().desk_add(&id, "task", "One", "", None).unwrap();

    ends(&w, &l, "LANDS: project folder -> /no/such/folder | why: they said so");
    assert!(refused(&w, &l, "LANDS: project folder -> /no/such/folder").contains("no such folder"));
    ends(&w, &l, &format!("LANDS: project folder -> {} | why: they said so", plain.display()));
    assert!(refused(&w, &l, "LANDS: project folder -> ").contains("isn't a repository"));
    assert_eq!(desk(&w, &id)["folder"], wrong, "the old folder stays");

    ends(&w, &l, &format!("LANDS: project folder -> {right}/ | why: it's the mail app's Desk"));
    let d = desk(&w, &id);
    assert_eq!((&d["folder"], &d["workspace_project"]), (&json!(right), &json!("mail-app")), "{:?}", sent_to(&w, &l));
    assert_eq!(d["lead"]["sid"], l.as_str(), "the lead stays");
    assert!(d["items"].as_array().unwrap().iter().any(|i| i["id"] == it.id.as_str()), "its items stay");
    w.hub().desk_lands_undo(&id, &done_id(&w, &[&l], "project folder →")).unwrap();
    assert_eq!(desk(&w, &id)["folder"], wrong);
}

#[test]
fn lands_on_changes_from_chat_and_an_unknown_or_unreachable_machine_is_refused() {
    let w = World::new();
    let ((_dir, _bare, there, project, id, h), _ssh) = routed_there(&w);
    let l = desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    let on = |w: &World| desk(w, &project)["machines"]["lands_on"].clone();
    ends(&w, &l, "LANDS: lands on -> nowhere | why: they said so");
    assert!(refused(&w, &l, "LANDS: lands on -> nowhere").contains("no machine called nowhere"));
    // A machine with no folder of this project yet: refused, saying how to add it.
    ends(&w, &l, "LANDS: lands on -> box | why: it builds faster");
    assert!(refused(&w, &l, "LANDS: lands on -> box").contains("add machine"));
    w.hub().desk_lands_set(&project, &json!({ "machine": "box", "machine_folder": there.to_string_lossy() })).unwrap();
    unreachable(&w, "box");
    ends(&w, &l, "LANDS: lands on -> box | why: it builds faster");
    assert!(refused(&w, &l, "LANDS: lands on -> box").contains("isn't answering"));
    assert_eq!(on(&w), "", "the old setting stays");
    w.hub().write(|st| st.desk.run.machine_off.remove("box"));

    let item = |w: &World| super::desk::item(&desk(w, &project), "Header jumps").clone();
    let before = item(&w);
    ends(&w, &l, "LANDS: lands on -> box | why: it builds faster");
    assert_eq!(on(&w), "box", "{:?}", sent_to(&w, &l));
    assert_eq!(w.hub().landing_place(&project).unwrap().machine, "box");
    assert!(w.hub().desk_lands_line(&project).contains("Where it runs (LANDS: to change): lands on: box\n"));
    // The item at work keeps its holder and its copy.
    let it = item(&w);
    assert_eq!((&it["id"], &it["holder"], &it["copy"], &it["state"]), (&json!(id), &before["holder"], &before["copy"], &before["state"]));
    assert_eq!(it["holder"]["sid"], h.as_str());
    ends(&w, &l, "LANDS: lands on -> this Mac | why: back");
    assert_eq!(on(&w), "");
    assert!(!w.hub().desk_lands_line(&project).contains("Where it runs"), "as usual: not said");
    w.hub().desk_lands_undo(&project, &done_id(&w, &[&l], "lands on → this Mac")).unwrap();
    assert_eq!(on(&w), "box");
}

#[test]
fn the_lead_moves_from_chat_once_its_turn_ends_keeping_its_chat_and_waiting_messages() {
    let w = World::new();
    let ((_dir, _there, project, lead), _ssh) = desk_led_from_box(&w);
    let lead_now = |w: &World| desk(w, &project)["lead"]["sid"].as_str().unwrap_or_default().to_string();
    let machine = |w: &World| desk(w, &project)["lead_machine"].clone();
    // Box asks once whether to trust the folder there: yes.
    let trust: Vec<String> = w.hub().read(|st| st.items.iter().filter(|i| i.status == "pending" && i.origin.session_id == lead).map(|i| i.id.clone()).collect());
    for id in trust {
        w.answer(&id, json!({ "behavior": "allow" }));
    }
    w.settle();
    ends(&w, &lead, "LANDS: lead runs on -> nowhere | why: they said so");
    assert!(refused(&w, &lead, "LANDS: lead runs on -> nowhere").contains("no machine called nowhere"));
    crate::machines::add("far", "").unwrap();
    unreachable(&w, "far");
    ends(&w, &lead, "LANDS: lead runs on -> far in ~/src/app | why: they said so");
    // Refused as it's looked at, or once Cue tries to reach it: either way the old setting stays.
    let said = sent_to(&w, &lead).into_iter().rev().find(|t| t.contains("Nothing changed") && t.contains("far")).unwrap_or_default();
    assert!(said.contains("answer"), "{said}");
    assert_eq!(machine(&w), "box", "the old setting stays");

    // You ask, and while the lead works a second message of yours waits for it.
    you_write(&w, &project, &lead, "Run the lead on this Mac from now");
    crate::ipc::desk_send_with(w.hub(), &project, "Then tell me what's open").unwrap();
    w.settle();
    ends(&w, &lead, "Moving now.\nLANDS: lead runs on -> this Mac | why: they asked");
    // Saved at once, shown on the settings screen; the message that waited went to the lead, which answers it first.
    assert_eq!(machine(&w), "", "{:?}", sent_to(&w, &lead));
    let waiting = sent_to(&w, &lead).into_iter().rev().find(|t| t.contains("Then tell me what's open")).expect("the message that waited went to it");
    w.hosted_says(&lead, HostedEvent::Taken { text: waiting });
    w.advance(3000);
    w.settle();
    assert_eq!(lead_now(&w), lead, "it waits for the lead's turn");
    ends(&w, &lead, "Two items are open: the header and the footer.");
    w.advance(3000);
    w.settle();
    let new = lead_now(&w);
    assert_ne!(new, lead, "moved once its turn ended");
    assert_eq!(w.hub().session_origin(&new).unwrap().machine, "", "on this Mac");
    // Its chat stays: Show earlier reaches the lead before; the new one is sent its last reply and Cue's line.
    assert_eq!(w.hub().desk_lead_before(&project, &new)["sid"], lead.as_str());
    let told = sent_to(&w, &new).join("\n");
    assert!(told.contains("Two items are open"), "{told}");
    let id = done_id(&w, &[&lead, &new], "lead runs on → this Mac");

    // Undo while the new lead is at work: the setting goes back at once, the lead only once its turn ends.
    let first = sent_to(&w, &new).pop().unwrap_or_default();
    w.hosted_says(&new, HostedEvent::Taken { text: first });
    w.settle();
    w.hub().desk_lands_undo(&project, &id).unwrap();
    w.advance(3000);
    w.settle();
    assert_eq!(machine(&w), "box");
    assert!(w.hub().desk_lands_line(&project).contains(" · lead runs on: box"));
    assert_eq!(lead_now(&w), new, "it waits for the lead's turn");
    ends(&w, &new, "I run the Desk now, on this Mac.");
    w.advance(3000);
    w.settle();
    // Cue's word of the Undo reached it as that turn ended: it answers that too before it moves.
    let undid = sent_to(&w, &new).into_iter().rev().find(|t| t.contains("The user undid")).expect("told of the Undo");
    w.hosted_says(&new, HostedEvent::Taken { text: undid });
    assert_eq!(lead_now(&w), new);
    ends(&w, &new, "Noted: back to box.");
    w.advance(3000);
    w.settle();
    let back = lead_now(&w);
    assert_ne!(back, new, "moved once its turn ended");
    assert_eq!(w.hub().session_origin(&back).unwrap().machine, "box");
    assert!(sent_to(&w, &back).join("\n").contains("Noted: back to box."));
}
