//! Tell me when a set of items you name, or the whole Desk, is done (#2084, desk/hub/lead/desk_done.rs): set by your
//! words to its lead, off again the same way; told once, as the last one finishes, or that it needs you.

use super::desk::{desk, ends, holder, new_lead, sent_to};
use crate::db::InboxMsg;
use crate::desk::DeskItem;
use crate::hosted::HostedEvent;
use crate::testing::World;
use serde_json::Value;

/// A Desk with a lead (its lead, its project), and items as (id, state), none held.
fn desk_of(w: &World, items: &[(&str, &str)]) -> (String, String) {
    let (_h, project) = holder(w);
    let l = new_lead(w, &project);
    for (id, state) in items {
        put(w, &project, id, state);
    }
    (l, project)
}

/// Item `id` on `project`'s Desk in `state` (landing: a step of its finish that moves by itself).
fn put(w: &World, project: &str, id: &str, state: &str) {
    let finish = (state == "finishing").then(|| crate::desk::Finish { step: "building".into(), at: crate::clock::now_ms(), ..Default::default() });
    let made = crate::clock::now_ms() / 1000;
    w.hub().write(|st| {
        st.desk.items.retain(|i| i.id != id);
        st.desk.items.push(DeskItem { id: id.into(), project: project.into(), kind: "bug".into(), title: format!("Item {id}"), state: state.into(), finish, created: made, updated: made, ..Default::default() });
    });
}

fn set(w: &World, id: &str, f: impl FnOnce(&mut DeskItem)) {
    w.hub().write(|st| f(st.desk.item_mut(id).unwrap()));
}

/// Cue's ticks for `secs` seconds, ten apart.
fn ticks(w: &World, secs: u64) {
    for _ in 0..secs / 10 {
        w.advance(10_000);
        w.hub().desk_done_tick();
    }
    w.settle();
}

fn msgs(w: &World) -> Vec<InboxMsg> {
    w.hub().inbox_list().into_iter().filter(|m| m.id.contains(":when:whole-") || m.id.contains(":when:set-")).collect()
}

/// The titles and words told, and how many times the sound played.
fn told(w: &World) -> (Vec<(String, String)>, usize) {
    (msgs(w).into_iter().map(|m| (m.title, m.body)).collect(), w.notes.asked_for().len())
}

/// What's watched on `project`: each set's items, "the Desk" for the whole of it.
fn watched(w: &World, project: &str) -> Vec<String> {
    let of = |v: &Value| if v["whole"] == true { "the Desk".to_string() } else { v["items"].as_array().unwrap().iter().map(|i| i.as_str().unwrap()).collect::<Vec<_>>().join(" ") };
    desk(w, project)["tell_done"].as_array().unwrap().iter().map(of).collect()
}

/// Whether the whole Desk is.
fn on(w: &World, project: &str) -> bool {
    watched(w, project).contains(&"the Desk".to_string())
}

fn tell(w: &World, project: &str) {
    w.hub().desk_watch(project, None, "", "").unwrap();
    w.settle();
}

/// Tell me when `ids` are done.
fn tell_of(w: &World, project: &str, ids: &[&str]) {
    w.hub().desk_watch(project, Some(ids.iter().map(|i| i.to_string()).collect()), "", "").unwrap();
    w.settle();
}

/// The sound each told one played.
fn sounds(w: &World) -> Vec<String> {
    w.notes.asked_for().into_iter().map(|(_, s)| s).collect()
}

/// Item `id`'s landing waits for you to try it (a question of its own kind, on no card).
fn waits_for_you(w: &World, id: &str) {
    set(w, id, |i| i.finish.as_mut().unwrap().step = "try".into());
}

fn finish(w: &World, id: &str) {
    set(w, id, |i| i.state = "to_check".into());
}

/// You write `text` to `project`'s lead `l`, which answers `reply`: what it was sent.
fn you(w: &World, project: &str, l: &str, text: &str, reply: &str) -> String {
    w.advance(1000);
    crate::ipc::desk_send_with(w.hub(), project, text).unwrap();
    w.settle();
    let sent = sent_to(w, l).into_iter().next_back().unwrap_or_default();
    w.hosted_says(l, HostedEvent::Taken { text: sent.clone() });
    w.settle();
    w.advance(1000);
    ends(w, l, reply);
    sent
}

fn lines(w: &World, project: &str) -> Vec<Value> {
    desk(w, project)["decisions"].as_array().cloned().unwrap_or_default().into_iter().filter(|d| d["act"] == "notify").collect()
}

#[test]
fn it_goes_once_when_nothing_is_left_to_run_with_the_sound_a_notification_and_one_inbox_line() {
    let w = World::new();
    let (_, p) = desk_of(&w, &[("901", "finishing"), ("902", "new"), ("903", "to_check"), ("904", "held")]);
    tell(&w, &p);
    assert!(on(&w, &p));
    ticks(&w, 120);
    assert_eq!(told(&w), (vec![], 0), "one landing, one waiting to start");
    // One lands; one filed since is waited for too.
    set(&w, "901", |i| i.state = "to_check".into());
    put(&w, &p, "905", "new");
    ticks(&w, 120);
    assert_eq!(told(&w).1, 0);
    set(&w, "902", |i| i.state = "done".into());
    // Its install runs on: not over yet.
    put(&w, &p, "905", "finishing");
    ticks(&w, 120);
    assert_eq!(told(&w).1, 0, "waits for the install");
    set(&w, "905", |i| i.state = "to_check".into());
    ticks(&w, 10);
    assert_eq!(told(&w).1, 0, "a moment first");
    ticks(&w, 30);
    let (said, sounds) = told(&w);
    assert_eq!(sounds, 1);
    assert_eq!(said.len(), 1);
    assert!(said[0].0.ends_with(": the Desk is done"), "{said:?}");
    assert_eq!(said[0].1, "Ready for your check: #901 Item 901, #905 Item 905. Done: #902 Item 902.", "neither the one to check before nor the parked one");
    assert!(!on(&w, &p), "it's off once it went");
    put(&w, &p, "906", "finishing");
    set(&w, "906", |i| i.state = "to_check".into());
    ticks(&w, 120);
    assert_eq!(told(&w).1, 1, "once");
}

#[test]
fn a_parked_or_paused_item_isnt_waited_for() {
    let w = World::new();
    let (_, p) = desk_of(&w, &[("901", "finishing"), ("902", "queued")]);
    tell(&w, &p);
    set(&w, "901", |i| i.state = "to_check".into());
    set(&w, "902", |i| i.paused = Some((1, "later".into())));
    ticks(&w, 60);
    assert_eq!(told(&w).0[0].1, "Ready for your check: #901 Item 901. Paused: #902 Item 902.");
}

#[test]
fn when_all_thats_left_waits_on_you_it_says_stopped_once_and_stays_set() {
    let w = World::new();
    let (_, p) = desk_of(&w, &[("901", "finishing"), ("902", "finishing"), ("903", "queued")]);
    // 903 starts once 902 is over, which waits for you to try it.
    set(&w, "903", |i| i.after = Some("902".into()));
    tell(&w, &p);
    set(&w, "902", |i| i.finish.as_mut().unwrap().step = "try".into());
    ticks(&w, 120);
    assert_eq!(told(&w).1, 0, "901 still lands");
    set(&w, "901", |i| i.state = "to_check".into());
    ticks(&w, 40);
    assert_eq!(told(&w).1, 0, "you may be answering it");
    ticks(&w, 60);
    let (said, sounds) = told(&w);
    assert_eq!((said.len(), sounds), (1, 1));
    assert!(said[0].0.ends_with(" stopped: needs you"), "{said:?}");
    assert_eq!(said[0].1, "#902, #903 wait on you, and nothing else can run. 1 finished so far.");
    ticks(&w, 600);
    assert_eq!(told(&w).1, 1, "once");
    assert!(on(&w, &p), "stays set");
    // You try it: it lands, the next one too, and then it's done, in place of the stop's line.
    set(&w, "902", |i| i.finish.as_mut().unwrap().step = "building".into());
    ticks(&w, 30);
    set(&w, "902", |i| i.state = "done".into());
    set(&w, "903", |i| (i.after, i.state) = (None, "to_check".into()));
    ticks(&w, 60);
    let (said, sounds) = told(&w);
    assert_eq!((said.len(), sounds), (1, 2));
    assert!(said[0].0.ends_with(": the Desk is done") && said[0].1 == "Ready for your check: #901 Item 901, #903 Item 903. Done: #902 Item 902.", "{said:?}");
}

#[test]
fn a_paused_desk_is_stopped_not_done() {
    let w = World::new();
    let (_, p) = desk_of(&w, &[("901", "queued")]);
    tell(&w, &p);
    w.hub().desk_pause_set(&p, true, ("You", ""), "").unwrap();
    ticks(&w, 120);
    assert!(told(&w).0[0].0.ends_with(" stopped: needs you"), "{:?}", told(&w));
}

#[test]
fn a_restart_between_keeps_it_and_tells_it_once() {
    let w = World::new();
    let (_, p) = desk_of(&w, &[("901", "finishing")]);
    tell(&w, &p);
    // What only a running Cue keeps is gone; the saved part stands.
    w.hub().write(|st| st.desk.run.done_since.clear());
    assert!(on(&w, &p));
    assert_eq!(crate::config::load().pointer("/desk/tell_done/0/items"), Some(&serde_json::json!(["901"])));
    set(&w, "901", |i| i.state = "to_check".into());
    ticks(&w, 60);
    assert_eq!(told(&w).1, 1);
}

#[test]
fn your_words_set_it_say_so_with_undo_and_turn_it_off() {
    let w = World::new();
    let (l, p) = desk_of(&w, &[("901", "finishing"), ("902", "finishing"), ("903", "new")]);
    you(&w, &p, &l, "tell me when the Desk is done", "Will do.");
    assert!(on(&w, &p));
    let ls = lines(&w, &p);
    assert_eq!(ls.len(), 1, "{ls:?}");
    assert_eq!(ls[0]["text"], "You'll hear a sound when the Desk is done: 3 still to finish");
    assert_eq!(ls[0]["undo"], "can");
    you(&w, &p, &l, "play a sound when everything's done", "Yes.");
    assert_eq!(lines(&w, &p).len(), 1, "set already: one line");
    // Its block says so.
    assert!(w.hub().desk_summary(&p, &l, false).0.contains("Tell me, on: when the whole Desk is done."));
    w.hub().desk_undo(ls[0]["id"].as_str().unwrap()).unwrap();
    assert!(!on(&w, &p));
    assert_eq!(lines(&w, &p)[0]["undo"], "undone");
    you(&w, &p, &l, "let me know once everything is finished", "Sure.");
    assert!(on(&w, &p));
    you(&w, &p, &l, "don't tell me when the desk is done", "OK.");
    assert!(!on(&w, &p));
    assert!(lines(&w, &p).iter().any(|d| d["text"] == "You won't hear a sound when the Desk is done"));
}

#[test]
fn the_leads_line_in_answer_to_your_words_sets_it_and_isnt_sent() {
    let w = World::new();
    let (l, p) = desk_of(&w, &[("901", "finishing")]);
    ends(&w, &l, "INBOX: when the Desk is done | All in");
    assert!(!on(&w, &p), "you never asked");
    you(&w, &p, &l, "ping me once the lot of you have wrapped up", "OK.\nINBOX: when the Desk is done");
    assert!(on(&w, &p));
    assert!(w.hub().inbox_list().iter().all(|m| m.kind != "msg"), "{:?}", w.hub().inbox_list());
}

#[test]
fn with_nothing_left_to_run_it_says_so_and_sets_nothing() {
    let w = World::new();
    let (l, p) = desk_of(&w, &[("901", "to_check")]);
    you(&w, &p, &l, "tell me when the Desk is done", "It is.");
    assert!(!on(&w, &p));
    assert!(lines(&w, &p)[0]["text"].as_str().unwrap().starts_with("Nothing is left to run"));
    ticks(&w, 120);
    assert_eq!(told(&w).1, 0);
}

#[test]
fn asked_when_it_will_be_done_the_lead_gets_the_range_with_your_words() {
    let w = World::new();
    let (l, p) = desk_of(&w, &[("901", "finishing"), ("902", "new")]);
    you(&w, &p, &l, "how is it going?", "Fine.");
    let sent = you(&w, &p, &l, "hey when are you gonna be done?", "Can't tell yet.");
    assert!(sent.contains("When the Desk will be done: can't tell (0 at work, 1 landing, 1 waiting to start)"), "{sent}");
    let sent = you(&w, &p, &l, "what colour is the footer?", "Grey.");
    assert!(!sent.contains("When the Desk will be done"), "{sent}");
    // Asked in words Cue doesn't know: the lead's SHOW: desk brings it.
    ends(&w, &l, "SHOW: desk");
    w.settle();
    let sent = sent_to(&w, &l).into_iter().next_back().unwrap();
    assert!(sent.contains("When the Desk will be done: "), "{sent}");
}

#[test]
fn it_waits_while_the_lead_is_still_filing_what_you_asked_for() {
    let w = World::new();
    let (l, p) = desk_of(&w, &[("901", "finishing")]);
    tell(&w, &p);
    set(&w, "901", |i| i.state = "to_check".into());
    crate::ipc::desk_send_with(w.hub(), &p, "also make the footer grey").unwrap();
    w.settle();
    let sent = sent_to(&w, &l).into_iter().next_back().unwrap();
    w.hosted_says(&l, HostedEvent::Taken { text: sent });
    ticks(&w, 120);
    assert_eq!(told(&w).1, 0, "it's at your words");
    ends(&w, &l, "Filed.\nITEM: task | Footer is grey | done when: it's grey");
    ticks(&w, 120);
    assert_eq!(told(&w).1, 0, "what it filed is waited for");
}

#[test]
fn an_item_at_work_on_another_machine_is_waited_for_too() {
    let w = World::new();
    let ((_, _, _, p, id, _), _ssh) = super::desk_remote::routed_there(&w);
    assert_eq!(super::desk_commit::item(&w, &p, "Header jumps")["machine"], "box");
    tell(&w, &p);
    ticks(&w, 200);
    assert_eq!(told(&w).1, 0, "at work on box");
    set(&w, &id, |i| i.state = "to_check".into());
    ticks(&w, 60);
    let (said, sounds) = told(&w);
    assert_eq!((said.len(), sounds), (1, 1));
    assert_eq!(said[0].1, "Ready for your check: #1 Header jumps.".replace("#1", &format!("#{id}")));
}

/// Three items at their landing: (lead, project).
fn three(w: &World) -> (String, String) {
    desk_of(w, &[("901", "finishing"), ("902", "finishing"), ("903", "finishing"), ("904", "finishing")])
}

#[test]
fn a_set_you_name_goes_once_as_its_last_item_finishes_whatever_else_runs() {
    let w = World::new();
    let (l, p) = three(&w);
    you(&w, &p, &l, "when #901, #902 and #903 are done, let me know", "Will do: #901, #902 and #903.");
    assert_eq!(watched(&w, &p), ["901 902 903"]);
    let ls = lines(&w, &p);
    assert_eq!((ls.len(), ls[0]["text"].as_str(), ls[0]["undo"].as_str()), (1, Some("You'll hear a sound when #901, #902 and #903 are done"), Some("can")));
    assert!(w.hub().desk_summary(&p, &l, false).0.contains("Tell me, on: when #901, #902 and #903 are done."));
    finish(&w, "901");
    set(&w, "902", |i| i.state = "done".into());
    // One added since isn't the set's.
    put(&w, &p, "905", "finishing");
    ticks(&w, 120);
    assert_eq!(told(&w), (vec![], 0), "nothing for each item, and one still lands");
    finish(&w, "903");
    ticks(&w, 30);
    assert_eq!(told(&w).0, [("#901, #902 and #903 are done".to_string(), "Ready for your check: #901 Item 901, #903 Item 903. Done: #902 Item 902.".to_string())]);
    assert_eq!(sounds(&w), ["tada"]);
    assert!(watched(&w, &p).is_empty());
    assert_eq!(lines(&w, &p)[0]["undo"], "none");
    ticks(&w, 120);
    assert_eq!(told(&w).1, 1, "once");
}

#[test]
fn these_three_are_the_ones_the_lead_names_back() {
    let w = World::new();
    let (l, p) = three(&w);
    // Its line.
    you(&w, &p, &l, "when these three tasks are done, let me know", "OK, #901, #902 and #903.\nINBOX: when #901, #902 and #903 land");
    assert_eq!(watched(&w, &p), ["901 902 903"]);
    assert_eq!(lines(&w, &p)[0]["text"], "You'll hear a sound when #901, #902 and #903 are done");
    assert!(w.hub().inbox_list().iter().all(|m| m.kind != "msg"));
    // Only its words, naming as many as you said, or saying which it will tell you of.
    you(&w, &p, &l, "tell me when the two footer ones are done", "Yes: #902 and #904.");
    you(&w, &p, &l, "let me know when they land", "#904 is close. I'll tell you when #901 and #903 are in.");
    assert_eq!(watched(&w, &p), ["901 902 903", "902 904", "901 903"]);
    // A line for each: still one message for them all.
    you(&w, &p, &l, "ping me when those are finished", "Sure.\nINBOX: when #903 lands\nINBOX: when #904 lands");
    assert_eq!(watched(&w, &p).last().unwrap(), "903 904");
    assert!(["903", "904"].iter().all(|id| w.hub().read(|st| st.desk.item(id).unwrap().inbox_when.is_empty())));
    // It can't be told which: the lead is asked for its line, and nothing is guessed.
    let before = sent_to(&w, &l).len();
    you(&w, &p, &l, "tell me when these three are done", "Fine. #901 is close, #902 too.");
    w.settle();
    assert!(sent_to(&w, &l)[before..].join("\n").contains("INBOX: when #<id>, #<id> and #<id> land"));
    assert_eq!(watched(&w, &p).len(), 4);
}

#[test]
fn a_set_naming_something_not_on_the_desk_is_refused() {
    let w = World::new();
    let (l, p) = three(&w);
    let before = sent_to(&w, &l).len();
    you(&w, &p, &l, "tell me when the last two are done", "OK.\nINBOX: when #901 and #999 land");
    w.settle();
    assert!(watched(&w, &p).is_empty());
    assert!(sent_to(&w, &l)[before..].join("\n").contains("there's no #999 on this Desk"));
}

#[test]
fn one_dropped_or_parked_leaves_the_set_and_is_named() {
    let w = World::new();
    let (_, p) = three(&w);
    tell_of(&w, &p, &["901", "902", "903"]);
    set(&w, "902", |i| i.state = "held".into());
    finish(&w, "901");
    ticks(&w, 60);
    assert_eq!(told(&w).1, 0);
    // Gone from the Desk altogether.
    w.hub().write(|st| st.desk.items.retain(|i| i.id != "903"));
    ticks(&w, 30);
    assert_eq!(told(&w).0, [("#901 is done".to_string(), "Ready for your check: #901 Item 901. Parked: #902 Item 902. Dropped: #903.".to_string())]);
}

#[test]
fn one_sent_back_before_it_goes_isnt_finished() {
    let w = World::new();
    let (_, p) = three(&w);
    tell_of(&w, &p, &["901", "902"]);
    finish(&w, "901");
    ticks(&w, 60);
    set(&w, "901", |i| i.state = "finishing".into());
    finish(&w, "902");
    ticks(&w, 120);
    assert_eq!(told(&w).1, 0);
    finish(&w, "901");
    ticks(&w, 30);
    assert_eq!(told(&w).0[0].0, "#901 and #902 are done");
}

#[test]
fn a_set_needs_you_as_soon_as_one_waits_on_you_once_a_question() {
    let w = World::new();
    let (_, p) = three(&w);
    tell_of(&w, &p, &["901", "902", "903"]);
    waits_for_you(&w, "902");
    ticks(&w, 30);
    let (said, n) = told(&w);
    assert_eq!((said.len(), n), (1, 1), "the others still run");
    assert_eq!(said[0], ("#902 needs you".to_string(), "#902 Item 902. Still waiting for #901, #902 and #903: 0 of 3 done.".to_string()));
    assert_ne!(sounds(&w), ["tada"], "not done: another sound");
    ticks(&w, 600);
    assert_eq!(told(&w).1, 1, "once");
    assert_eq!(watched(&w, &p), ["901 902 903"], "stays set");
    // Answered: its line goes from the Inbox.
    set(&w, "902", |i| i.finish.as_mut().unwrap().step = "building".into());
    ticks(&w, 20);
    assert!(w.hub().inbox_list().iter().filter(|m| m.id.contains(":when:set-")).all(|m| m.done_ms.is_some()));
    // Another question, on another item.
    waits_for_you(&w, "903");
    ticks(&w, 30);
    assert_eq!((told(&w).0[0].0.as_str(), told(&w).1), ("#903 needs you", 2));
    for id in ["901", "902", "903"] {
        finish(&w, id);
    }
    ticks(&w, 30);
    let (said, n) = told(&w);
    assert_eq!((said.len(), n), (1, 3), "one line in the Inbox");
    assert_eq!((said[0].0.as_str(), sounds(&w).last().unwrap().as_str()), ("#901, #902 and #903 are done", "tada"));
}

#[test]
fn a_question_two_sets_wait_on_is_told_once() {
    let w = World::new();
    let (_, p) = three(&w);
    tell_of(&w, &p, &["901", "902"]);
    tell_of(&w, &p, &["902", "903"]);
    tell(&w, &p);
    waits_for_you(&w, "902");
    ticks(&w, 120);
    assert_eq!(told(&w).1, 1);
    for id in ["901", "903", "904"] {
        finish(&w, id);
    }
    ticks(&w, 120);
    // The whole Desk stopped on that same question: said, with no second sound.
    assert!(told(&w).0.iter().any(|(t, _)| t.ends_with(" stopped: needs you")), "{:?}", told(&w));
    assert_eq!(sounds(&w)[1..], ["none"]);
    // Each still goes by itself.
    finish(&w, "902");
    ticks(&w, 30);
    assert_eq!(sounds(&w)[2..], ["tada", "tada", "tada"]);
    assert!(watched(&w, &p).is_empty());
}

#[test]
fn a_session_that_asks_never_gets_a_second_sound_for_its_question() {
    // The needs-you sound on; its card's own notification on; neither.
    for (needs, cards) in [(true, false), (false, true), (false, false)] {
        let w = World::new();
        let (h, p) = holder(&w);
        let l = new_lead(&w, &p);
        ends(&w, &l, "ITEM: Header stays put\nROUTE: #new -> cue-teams | why: it knows");
        let id = super::desk::item(&desk(&w, &p), "Header stays put")["id"].as_str().unwrap().to_string();
        w.hosted_says(&h, HostedEvent::Taken { text: format!("Desk item #{id}: Header stays put") });
        w.settle();
        put(&w, &p, "902", "finishing");
        crate::config::update_with("notify.needs_sound", |_| Ok((Some(serde_json::json!(needs)), ()))).unwrap();
        crate::config::update_with("notify.decisions", |_| Ok((Some(serde_json::json!(cards)), ()))).unwrap();
        crate::config::update_with("notify.sound", |_| Ok((Some(serde_json::json!("chime")), ()))).unwrap();
        tell_of(&w, &p, &[&id, "902"]);
        w.advance(1000);
        ends(&w, &h, "Blue or green for the header?");
        ticks(&w, 60);
        assert_eq!(told(&w).0[0].0, format!("#{id} needs you"));
        assert_eq!(sounds(&w), [if needs || cards { "none" } else { "chime" }], "needs-you {needs}, its card's {cards}");
    }
}

#[test]
fn what_waits_on_you_as_you_ask_is_said_in_its_line_and_not_told_again() {
    let w = World::new();
    let (l, p) = three(&w);
    waits_for_you(&w, "902");
    finish(&w, "901");
    you(&w, &p, &l, "tell me when #901, #902 and #903 land", "OK.");
    assert_eq!(lines(&w, &p)[0]["text"], "You'll hear a sound when #901, #902 and #903 are done; #901 already is; #902 waits on you now");
    ticks(&w, 120);
    assert_eq!(told(&w).1, 0);
}

#[test]
fn a_set_goes_off_by_undo_by_your_words_and_by_the_leads_line() {
    let w = World::new();
    let (l, p) = three(&w);
    you(&w, &p, &l, "tell me when #901 and #902 are done", "OK.");
    you(&w, &p, &l, "tell me when #903 and #904 are done", "OK.");
    you(&w, &p, &l, "tell me when the Desk is done", "OK.");
    assert_eq!(watched(&w, &p), ["901 902", "903 904", "the Desk"]);
    let first = lines(&w, &p).into_iter().find(|d| d["text"].as_str().unwrap().contains("#901")).unwrap();
    w.hub().desk_undo(first["id"].as_str().unwrap()).unwrap();
    assert_eq!(watched(&w, &p), ["903 904", "the Desk"]);
    you(&w, &p, &l, "don't tell me when #903 and #904 are done", "OK.");
    assert_eq!(watched(&w, &p), ["the Desk"]);
    you(&w, &p, &l, "ah, never mind that one", "OK.\nINBOX: stop when the Desk is done");
    assert!(watched(&w, &p).is_empty());
    for id in ["901", "902", "903", "904"] {
        finish(&w, id);
    }
    ticks(&w, 120);
    assert_eq!(told(&w).1, 0);
}

#[test]
fn a_named_feature_waits_for_its_pieces() {
    let w = World::new();
    let (_, p) = three(&w);
    put(&w, &p, "910", "queued");
    for id in ["901", "902"] {
        set(&w, id, |i| i.part_of = "910".into());
    }
    tell_of(&w, &p, &["910", "903"]);
    finish(&w, "903");
    finish(&w, "901");
    ticks(&w, 120);
    assert_eq!(told(&w).1, 0);
    finish(&w, "902");
    ticks(&w, 30);
    assert_eq!(told(&w).0[0].0, "#910 and #903 are done");
}

#[test]
fn asked_when_a_few_will_be_done_the_range_is_theirs() {
    let w = World::new();
    let (l, p) = three(&w);
    put(&w, &p, "905", "new");
    tell_of(&w, &p, &["903", "904"]);
    let sent = you(&w, &p, &l, "when will #901 and #905 be done?", "Can't tell.");
    assert!(sent.contains("When #901, #905 will be done: can't tell (0 at work, 1 landing, 1 waiting to start)"), "{sent}");
    assert!(sent.contains("When #903, #904 will be done: ") && !sent.contains("When the Desk will be done"), "{sent}");
    ends(&w, &l, "SHOW: #901 #902");
    w.settle();
    assert!(sent_to(&w, &l).into_iter().next_back().unwrap().contains("When #901, #902 will be done: "));
}
