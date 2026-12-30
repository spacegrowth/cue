//! "Tell me when it lands" never missed (#1761): Cue reads your words to the Desk lead for a request to be told and
//! sets the item's Inbox notice itself (desk/hub/lead/notify.rs), said back in the lead's chat as one line with Undo;
//! each item's page and ⋯ turn it on or off. It goes once: landed, ready to check, or closed, a restart between too.

use super::desk::{desk, ends, holder, item, new_lead, sent_to};
use crate::db::InboxMsg;
use crate::hosted::HostedEvent;
use crate::testing::World;
use serde_json::Value;

/// The Inbox's messages ("msg"), the newest first.
fn msgs(w: &World) -> Vec<InboxMsg> {
    w.hub().inbox_list().into_iter().filter(|m| m.kind == "msg").collect()
}

/// Lead `l` files `title` and routes it to holder `h`, which takes it: its id.
fn filed(w: &World, project: &str, l: &str, h: &str, title: &str) -> String {
    w.advance(1000);
    ends(w, l, &format!("ITEM: {title}\nROUTE: #new -> cue-teams | why: it knows"));
    let id = item(&desk(w, project), title)["id"].as_str().unwrap().to_string();
    w.advance(1000);
    w.hosted_says(h, HostedEvent::Taken { text: format!("Desk item #{id}: {title}") });
    w.settle();
    id
}

/// A Desk with a lead and a holder, and item "Header stays put" at work: (lead, holder, project, its id).
fn desk_with_item(w: &World) -> (String, String, String, String) {
    let (h, project) = holder(w);
    let l = new_lead(w, &project);
    let id = filed(w, &project, &l, &h, "Header stays put");
    (l, h, project, id)
}

/// You write `text` to `project`'s lead `l` from the Desk; it takes it and answers `reply`.
fn you(w: &World, project: &str, l: &str, text: &str, reply: &str) {
    w.advance(1000);
    crate::ipc::desk_send_with(w.hub(), project, text).unwrap();
    w.settle();
    let sent = sent_to(w, l).into_iter().next_back().unwrap_or_default();
    w.hosted_says(l, HostedEvent::Taken { text: sent });
    w.settle();
    w.advance(1000);
    ends(w, l, reply);
}

/// The notices waiting on item `id`.
fn waits(w: &World, project: &str, id: &str) -> Vec<Value> {
    let d = desk(w, project);
    let it = d["items"].as_array().unwrap().iter().find(|i| i["id"] == id).cloned().unwrap_or(Value::Null);
    it["inbox_when"].as_array().cloned().unwrap_or_default()
}

/// Whether a notice of yours (Cue's, `by_you`) waits on item `id`: the bell its row shows.
fn bell(w: &World, project: &str, id: &str) -> bool {
    waits(w, project, id).iter().any(|x| x["by_you"] == true)
}

/// The lines in the lead's chat that say Cue set a notice from your words (decisions, act "notify"), oldest first.
fn lines(w: &World, project: &str) -> Vec<Value> {
    desk(w, project)["decisions"].as_array().cloned().unwrap_or_default().into_iter().filter(|d| d["act"] == "notify").collect()
}

/// Holder `h` says DONE on `id`: it's ready to check.
fn done(w: &World, project: &str, h: &str, id: &str) {
    w.advance(1000);
    ends(w, h, &format!("Fixed.\nDONE: #{id}"));
    let d = desk(w, project);
    let it = d["items"].as_array().unwrap().iter().find(|i| i["id"] == id).unwrap();
    assert_eq!(it["state"], "to_check", "{it}");
}

/// Item `id` brought to `state` without its session (a quick stand-in for its landing), and the notices checked.
fn land(w: &World, id: &str, state: &str) {
    w.hub().write(|st| st.desk.item_mut(id).unwrap().state = state.into());
    w.hub().desk_inbox_check(&[id.to_string()], &[]);
    w.settle();
}

#[test]
fn each_way_of_asking_sets_the_notice_and_says_so_once_with_undo() {
    for ask in ["tell me when #{id} lands", "let me know when #{id} is done", "ping me when #{id} is merged", "Can you notify me once #{id} is ready to check?", "lmk when #{id} is in", "Please give me a heads up when #{id} lands."] {
        let w = World::new();
        let (l, _h, project, id) = desk_with_item(&w);
        let text = ask.replace("{id}", &id);
        you(&w, &project, &l, &text, "Sure.");
        assert!(bell(&w, &project, &id), "{text}: no notice set");
        let ls = lines(&w, &project);
        assert_eq!(ls.len(), 1, "{text}: {ls:?}");
        assert_eq!(ls[0]["text"], format!("You'll hear in your Inbox when #{id} lands"), "{text}");
        assert_eq!((ls[0]["undo"].as_str(), ls[0]["item_id"].as_str()), (Some("can"), Some(id.as_str())), "{text}");
        assert!(msgs(&w).is_empty(), "{text}: nothing sent yet");
        // Asked again: still one notice, one line.
        you(&w, &project, &l, &text, "Yes.");
        assert_eq!((waits(&w, &project, &id).len(), lines(&w, &project).len()), (1, 1), "{text}");
    }
}

#[test]
fn what_says_not_to_or_asks_what_happened_sets_nothing() {
    let w = World::new();
    let (l, _h, project, id) = desk_with_item(&w);
    for text in [format!("don't tell me when #{id} lands"), format!("did #{id} land?"), format!("when will #{id} land?"), format!("no need to let me know when #{id} is done"), format!("why didn't you tell me when #{id} landed?")] {
        you(&w, &project, &l, &text, "Noted.");
        assert!(waits(&w, &project, &id).is_empty(), "{text}: set");
    }
    assert!(lines(&w, &project).is_empty());
}

#[test]
fn it_goes_once_when_the_item_is_ready_to_check_and_the_bell_goes() {
    let w = World::new();
    let (l, h, project, id) = desk_with_item(&w);
    you(&w, &project, &l, &format!("tell me when #{id} lands"), "Will do.");
    done(&w, &project, &h, &id);
    let got = msgs(&w);
    assert_eq!(got.iter().map(|m| (m.title.clone(), m.body.clone())).collect::<Vec<_>>(), [(format!("Task #{id} is done"), "Header stays put. It's ready for your check.".to_string())]);
    assert!(got[0].earlier.is_empty(), "one message: {got:?}");
    assert!(!bell(&w, &project, &id), "the bell goes once it's sent");
    assert_eq!(lines(&w, &project)[0]["undo"], "none", "no Undo once it's sent");
    // Closed after: nothing more.
    land(&w, &id, "done");
    assert_eq!(msgs(&w).len(), 1, "sent once");
}

#[test]
fn an_unnamed_request_is_for_the_item_its_page_is_or_the_one_the_message_names() {
    let w = World::new();
    let (l, h, project, id) = desk_with_item(&w);
    // From the item's page: the window puts "About #id (title): " before your words.
    you(&w, &project, &l, &format!("About #{id} (Header stays put): let me know when it's done"), "Sure.");
    assert!(bell(&w, &project, &id));
    // Named elsewhere in the message: "Fix #b. Tell me when it lands."
    let b = filed(&w, &project, &l, &h, "Footer fix");
    you(&w, &project, &l, &format!("Look at #{b} next. Ping me when it's merged."), "Sure.");
    assert!(bell(&w, &project, &b));
}

#[test]
fn an_unnamed_request_waits_for_the_item_the_leads_reply_files_or_names() {
    let w = World::new();
    let (l, h, project, id) = desk_with_item(&w);
    // Filed in its reply to you.
    you(&w, &project, &l, "the footer jumps too, fix it and tell me when it lands", "Filing it.\nITEM: Footer stays put\nROUTE: #new -> cue-teams | why: it knows");
    let f = item(&desk(&w, &project), "Footer stays put")["id"].as_str().unwrap().to_string();
    assert!(bell(&w, &project, &f), "the item its reply filed");
    assert!(!bell(&w, &project, &id), "not another");
    assert_eq!(lines(&w, &project).last().unwrap()["text"], format!("You'll hear in your Inbox when #{f} lands"));
    // Named alone in its reply.
    you(&w, &project, &l, "let me know when that one's done", &format!("That's #{id}, it's at work."));
    assert!(bell(&w, &project, &id), "the one item its reply named: {:?}", sent_to(&w, &l).iter().rev().take(3).collect::<Vec<_>>());
    // Neither: the lead's told to set it itself, nothing guessed.
    let _ = h;
    let before = sent_to(&w, &l).len();
    you(&w, &project, &l, "ping me when it's merged", "Okay.");
    w.settle();
    let told = sent_to(&w, &l)[before..].join("\n");
    assert!(told.contains("Cue couldn't tell which item") && told.contains("INBOX: when #<id> lands"), "{told}");
    assert_eq!(lines(&w, &project).len(), 2, "nothing guessed");
}

/// Several you ask about together go as one message, once the last is done (#2084, desk_done.rs); each by itself only when you
/// say so.
#[test]
fn several_items_you_ask_about_one_by_one_each_get_it_in_one_line() {
    let w = World::new();
    let (l, h, project, a) = desk_with_item(&w);
    let b = filed(&w, &project, &l, &h, "Footer fix");
    let c = filed(&w, &project, &l, &h, "Sidebar fix");
    you(&w, &project, &l, &format!("tell me when #{a}, #{b} and #{c} land"), "Sure.");
    assert!(![&a, &b, &c].iter().any(|i| bell(&w, &project, i)), "one message for all three");
    you(&w, &project, &l, &format!("tell me each time when #{a}, #{b} and #{c} land"), "Sure.");
    assert!([&a, &b, &c].iter().all(|i| bell(&w, &project, i)));
    let line = || lines(&w, &project).into_iter().find(|d| d["text"] == format!("You'll hear in your Inbox when #{a}, #{b} and #{c} land")).unwrap();
    assert_eq!(lines(&w, &project).len(), 2);
    assert_eq!(line()["undo"], "can");
    // Each goes as it lands; the line's Undo stays while one still waits.
    land(&w, &a, "to_check");
    assert_eq!(msgs(&w).len(), 1);
    assert_eq!(line()["undo"], "can");
    land(&w, &b, "to_check");
    land(&w, &c, "done");
    assert_eq!(msgs(&w).len(), 3);
    assert_eq!(line()["undo"], "none");
}

#[test]
fn asked_when_the_item_is_already_ready_to_check_it_goes_at_once() {
    let w = World::new();
    let (l, h, project, id) = desk_with_item(&w);
    done(&w, &project, &h, &id);
    you(&w, &project, &l, &format!("tell me when #{id} lands"), "It already has.");
    let got = msgs(&w);
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0].title, format!("Task #{id} is done"));
    assert_eq!(lines(&w, &project)[0]["text"], format!("#{id} is done already: sent to your Inbox now"));
    assert!(!bell(&w, &project, &id));
}

#[test]
fn the_toggle_turns_it_on_and_off() {
    let w = World::new();
    let (_l, h, project, id) = desk_with_item(&w);
    let it = w.hub().desk_item_act(&id, "notify_on", "").unwrap();
    assert!(it.inbox_when.iter().any(|x| x.by_you));
    assert!(bell(&w, &project, &id));
    // On again: still one.
    w.hub().desk_item_act(&id, "notify_on", "").unwrap();
    assert_eq!(waits(&w, &project, &id).len(), 1);
    assert!(lines(&w, &project).is_empty(), "the toggle says nothing in the chat: the bell shows it");
    w.hub().desk_item_act(&id, "notify_off", "").unwrap();
    assert!(waits(&w, &project, &id).is_empty());
    done(&w, &project, &h, &id);
    assert!(msgs(&w).is_empty(), "off: nothing sent");
}

#[test]
fn off_takes_the_leads_notice_and_your_lines_undo_too() {
    let w = World::new();
    let (l, h, project, id) = desk_with_item(&w);
    you(&w, &project, &l, &format!("tell me when #{id} lands"), &format!("Sure.\nINBOX: when #{id} lands | Header fix is in"));
    assert_eq!(waits(&w, &project, &id).len(), 2);
    w.hub().desk_item_act(&id, "notify_off", "").unwrap();
    assert!(waits(&w, &project, &id).is_empty());
    assert_eq!(lines(&w, &project)[0]["undo"], "none");
    done(&w, &project, &h, &id);
    assert!(msgs(&w).is_empty());
}

#[test]
fn undo_takes_it_off_and_nothing_is_sent() {
    let w = World::new();
    let (l, h, project, id) = desk_with_item(&w);
    you(&w, &project, &l, &format!("tell me when #{id} lands"), "Sure.");
    let line = lines(&w, &project)[0]["id"].as_str().unwrap().to_string();
    assert_eq!(w.hub().desk_undo(&line).unwrap(), "You won't hear when it lands");
    assert!(!bell(&w, &project, &id));
    assert_eq!(lines(&w, &project)[0]["undo"], "undone");
    assert!(w.hub().desk_undo(&line).is_err(), "once");
    done(&w, &project, &h, &id);
    assert!(msgs(&w).is_empty());
}

#[test]
fn yours_and_the_leads_on_one_item_go_as_one_message() {
    let w = World::new();
    let (l, h, project, id) = desk_with_item(&w);
    you(&w, &project, &l, &format!("tell me when #{id} lands"), &format!("Sure.\nINBOX: when #{id} lands | Header fix is in | Scroll any chat: the header stays."));
    w.hub().desk_item_act(&id, "notify_on", "").unwrap();
    done(&w, &project, &h, &id);
    let got = msgs(&w);
    assert_eq!(got.iter().map(|m| (m.title.as_str(), m.body.as_str())).collect::<Vec<_>>(), [("Header fix is in", "Scroll any chat: the header stays.")]);
    assert!(got[0].earlier.is_empty(), "{got:?}");
}

#[test]
fn a_restart_between_the_request_and_the_landing_still_sends_it_once() {
    let mut w = World::new();
    let (l, h, project, id) = desk_with_item(&w);
    you(&w, &project, &l, &format!("tell me when #{id} lands"), "Sure.");
    w.relaunch();
    assert!(bell(&w, &project, &id), "kept through the restart");
    assert_eq!(lines(&w, &project)[0]["undo"], "can");
    done(&w, &project, &h, &id);
    assert_eq!(msgs(&w).len(), 1);
    w.relaunch();
    land(&w, &id, "done");
    assert_eq!(msgs(&w).len(), 1, "once, after another restart too");
}

#[test]
fn the_lead_is_told_in_its_desk_block_that_the_user_hears_when_it_lands() {
    let w = World::new();
    let (_l, _h, project, id) = desk_with_item(&w);
    w.hub().desk_item_act(&id, "notify_on", "").unwrap();
    let block = super::desk::summary(&w, &project);
    assert!(block.lines().any(|x| x.contains(&format!("#{id} ")) && x.contains("the user hears in their Inbox when it lands")), "{block}");
}

/// A Pi or Codex lead: your words are read the same, whatever runs the Desk.
#[test]
fn a_pi_or_codex_leads_desk_sets_it_from_your_words_too() {
    use crate::hosted::Agent;
    for agent in [Agent::Pi, Agent::Codex] {
        let w = World::new();
        let r = crate::ipc::desk_start_with_agent(w.hub(), &w.home().to_string_lossy(), true, Some("Desk"), agent).unwrap();
        let (project, l) = (r["id"].as_str().unwrap().to_string(), r["sid"].as_str().unwrap().to_string());
        let first = sent_to(&w, &l).into_iter().next_back().unwrap_or_default();
        w.hosted_says(&l, HostedEvent::Taken { text: first });
        ends(&w, &l, "I run the Desk now.");
        ends(&w, &l, "ITEM: Header stays put");
        let id = item(&desk(&w, &project), "Header stays put")["id"].as_str().unwrap().to_string();
        you(&w, &project, &l, &format!("let me know when #{id} is done"), "Sure.");
        assert!(bell(&w, &project, &id), "{agent:?}");
        // Unnamed: settled by the item its reply files.
        you(&w, &project, &l, "add dark mode and ping me when it's merged", "ITEM: Dark mode");
        let dm = item(&desk(&w, &project), "Dark mode")["id"].as_str().unwrap().to_string();
        assert!(bell(&w, &project, &dm), "{agent:?}");
        land(&w, &id, "to_check");
        assert_eq!(msgs(&w).len(), 1, "{agent:?}");
    }
}
