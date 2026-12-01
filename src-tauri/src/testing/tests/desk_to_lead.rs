//! A session reaches its Desk's lead with no lookups (#474): every hand-off names the lead and the TO LEAD: line, and
//! Cue delivers that line to whoever leads the item's Desk when it's written, after a lead's hand-off and across Desks.

use super::desk::{desk, ends, holder, new_lead, second, sent_to};
use crate::desk::parse::{lines, Line};
use crate::testing::World;

/// The Desk's lead as the window names it.
fn lead_name(w: &World, project: &str) -> String {
    desk(w, project)["lead"]["name"].as_str().unwrap().to_string()
}

/// What `sid` was sent that came from Cue's TO LEAD delivery.
fn from_sessions(w: &World, sid: &str) -> Vec<String> {
    sent_to(w, sid).into_iter().filter_map(|t| t.split_once("</desk>\n\n").map(|(_, m)| m.to_string()).or(Some(t))).filter(|t| t.starts_with("From ")).collect()
}

#[test]
fn to_lead_lines_are_read_with_or_without_an_item() {
    assert_eq!(
        lines("TO LEAD: #474 | Should it wrap?\n- **TO LEAD:** #12 which first?\nTO LEAD: I'm free\nTO LEAD: <your words>\nTO LEAD: #5 |  \n`TO LEAD: example`"),
        vec![
            Line::ToLead { id: Some("474".into()), text: "Should it wrap?".into() },
            Line::ToLead { id: Some("12".into()), text: "which first?".into() },
            Line::ToLead { id: None, text: "I'm free".into() },
        ]
    );
}

#[test]
fn a_hand_off_names_the_lead_and_how_to_reach_it() {
    let w = World::new();
    let (sid, project) = holder(&w);
    new_lead(&w, &project);
    let it = w.hub().desk_add(&project, "bug", "Header wraps", "", None).unwrap();
    w.hub().desk_give(&it.id, &sid).unwrap();
    w.settle();
    let lead = lead_name(&w, &project);
    let hand = sent_to(&w, &sid).into_iter().find(|t| t.starts_with(&format!("Desk item #{}", it.id))).expect("handed the item");
    assert!(hand.contains(&format!("Your Desk lead is {lead}. To message it, write a line of its own: TO LEAD: <your words>")), "{hand}");
    assert!(hand.contains("no lookups needed"), "{hand}");
}

#[test]
fn to_lead_reaches_the_lead_as_from_the_session_and_item_and_is_not_a_stop() {
    let w = World::new();
    let (sid, project) = holder(&w);
    let lead = new_lead(&w, &project);
    let it = w.hub().desk_add(&project, "bug", "Header wraps", "", None).unwrap();
    w.hub().desk_give(&it.id, &sid).unwrap();
    w.settle();
    let name = w.snapshot().session(&sid)["name"].as_str().unwrap_or("").to_string();
    let name = if name.is_empty() { "cue-teams".to_string() } else { name };
    ends(&w, &sid, "Looked at it.\nTO LEAD: Should it wrap on narrow windows?");
    w.settle();
    let got = from_sessions(&w, &lead);
    assert_eq!(got, vec![format!("From {name} on #{} (Header wraps):\nShould it wrap on narrow windows?\nAnswer it with NOTE: #{} | <your words>.", it.id, it.id)], "{:?}", sent_to(&w, &lead));
    // Waiting on the lead's answer, not stopped: the lead isn't told it stopped, the session isn't asked "Done?".
    assert!(!sent_to(&w, &lead).iter().any(|t| t.contains("stopped")), "{:?}", sent_to(&w, &lead));
    let item = desk(&w, &project)["items"].as_array().unwrap().iter().find(|i| i["id"] == it.id.as_str()).cloned().unwrap();
    assert_eq!(item["state"], "working");
    // An item it isn't on comes back to it, unsent.
    ends(&w, &sid, "TO LEAD: #zz99 | what about this?");
    w.settle();
    assert_eq!(from_sessions(&w, &lead).len(), 1);
    assert!(sent_to(&w, &sid).iter().any(|t| t.starts_with("TO LEAD: not sent: #zz99")), "{:?}", sent_to(&w, &sid));
}

#[test]
fn after_the_lead_hands_off_to_lead_goes_to_the_new_one_and_hand_offs_name_it() {
    let w = World::new();
    let (sid, project) = holder(&w);
    let old = new_lead(&w, &project);
    let it = w.hub().desk_add(&project, "bug", "Header wraps", "", None).unwrap();
    w.hub().desk_give(&it.id, &sid).unwrap();
    w.settle();
    let next = second(&w, "successor");
    w.hub().desk_carry(&old, &next, "successor");
    w.settle();
    assert_eq!(desk(&w, &project)["lead"]["sid"], next);
    ends(&w, &sid, &format!("TO LEAD: #{} which side first?", it.id));
    w.settle();
    assert!(from_sessions(&w, &old).is_empty(), "{:?}", from_sessions(&w, &old));
    let got = from_sessions(&w, &next);
    assert!(got.len() == 1 && got[0].contains("which side first?") && got[0].contains(&format!("on #{} (Header wraps)", it.id)), "{got:?}");
    // A hand-off from now names the new lead.
    let two = w.hub().desk_add(&project, "task", "Footer", "", None).unwrap();
    w.hub().desk_give(&two.id, &sid).unwrap();
    w.settle();
    let hand = sent_to(&w, &sid).into_iter().find(|t| t.starts_with(&format!("Desk item #{}", two.id))).expect("handed the item");
    assert!(hand.contains("Your Desk lead is successor."), "{hand}");
}

#[test]
fn to_lead_goes_to_the_lead_of_the_items_desk() {
    let w = World::new();
    let start = |name: &str| {
        let r = crate::ipc::desk_start_named(w.hub(), &w.home().to_string_lossy(), true, Some(name)).unwrap();
        (r["id"].as_str().unwrap().to_string(), r["sid"].as_str().unwrap().to_string())
    };
    let (a, lead_a) = start("Feature A");
    let (b, lead_b) = start("Feature B");
    let worker = super::team::lead(&w, "hello");
    ends(&w, &worker, "Hi.");
    let one = w.hub().desk_add(&a, "bug", "Only A", "", None).unwrap();
    let two = w.hub().desk_add(&b, "bug", "Only B", "", None).unwrap();
    w.hub().desk_give(&one.id, &worker).unwrap();
    w.hub().desk_give(&two.id, &worker).unwrap();
    w.settle();
    ends(&w, &worker, &format!("TO LEAD: #{} | about B\nTO LEAD: #{} | about A", two.id, one.id));
    w.settle();
    let (to_a, to_b) = (from_sessions(&w, &lead_a), from_sessions(&w, &lead_b));
    assert!(to_a.len() == 1 && to_a[0].contains("about A") && to_a[0].contains("Only A"), "{to_a:?}");
    assert!(to_b.len() == 1 && to_b[0].contains("about B") && to_b[0].contains("Only B"), "{to_b:?}");
}

/// Your words to a lead at work and a session's TO LEAD line kept for it meanwhile never go as one message (#831): yours
/// go alone when its turn ends, and the lead's answer is under them in its chat; the session's words go after, as a
/// message of their own, never your words. Both stay in Cue's log once newer messages push them out of the few the
/// chat keeps live.
#[test]
fn your_words_and_a_sessions_question_go_to_the_lead_apart() {
    let w = World::new();
    let (sid, project) = holder(&w);
    let lead = new_lead(&w, &project);
    let it = w.hub().desk_add(&project, "bug", "Header wraps", "", None).unwrap();
    w.hub().desk_give(&it.id, &sid).unwrap();
    w.settle();
    let words = |t: &str| t.rsplit("</desk>").next().unwrap_or(t).trim().to_string();
    // The lead at work on your first message.
    crate::desk::hub::lead::desk_send_now(w.hub(), &project, "Status?", &[], false).unwrap();
    w.settle();
    let first = sent_to(&w, &lead).last().cloned().unwrap();
    w.hosted_says(&lead, crate::hosted::HostedEvent::Taken { text: first });
    w.settle();
    // Meanwhile the holder asks the lead something, and you write again: both kept for it.
    ends(&w, &sid, "Looked at it.\nTO LEAD: Should it wrap on narrow windows?");
    w.settle();
    crate::desk::hub::lead::desk_send_now(w.hub(), &project, "are we moving ?", &[], false).unwrap();
    ends(&w, &lead, "Two items are at work.");
    let yours = sent_to(&w, &lead).last().cloned().unwrap();
    let asked = format!("From cue-teams on #{} (Header wraps):\nShould it wrap on narrow windows?\nAnswer it with NOTE: #{} | <your words>.", it.id, it.id);
    assert_eq!(words(&yours), "are we moving ?", "your words alone");
    // The session's words stay kept for the next turn, not yours.
    let held = w.snapshot().session(&lead)["held"]["text"].as_str().map(|t| words(t));
    assert_eq!(held.as_deref(), Some(asked.as_str()));
    w.hosted_says(&lead, crate::hosted::HostedEvent::Taken { text: yours });
    w.settle();
    ends(&w, &lead, "Yes, we're moving: two items landed.");
    let next = sent_to(&w, &lead).last().cloned().unwrap();
    assert_eq!(words(&next), asked, "the session's words, a message of their own");
    w.hosted_says(&lead, crate::hosted::HostedEvent::Taken { text: next });
    w.settle();
    ends(&w, &lead, &format!("Answered it.\nNOTE: #{} | Yes, wrap it.", it.id));
    let chat: Vec<(String, String)> = w.snapshot().session(&lead)["thread"].as_array().unwrap().iter().map(|e| (e["role"].as_str().unwrap().to_string(), words(e["text"].as_str().unwrap()))).collect();
    let at = chat.iter().position(|(r, t)| r == "you" && t == "are we moving ?").unwrap_or_else(|| panic!("your words alone in its chat: {chat:?}"));
    assert_eq!(chat.get(at + 1).map(|(r, t)| (r.as_str(), t.starts_with("Yes, we're moving"))), Some(("agent", true)), "the answer right under them: {chat:?}");
    assert_eq!(chat.get(at + 2).map(|(r, t)| (r.as_str(), t.as_str())), Some(("you", asked.as_str())), "{chat:?}");
    assert!(!chat.iter().any(|(r, t)| r == "you" && t.contains("are we moving") && t.contains("From cue-teams")), "{chat:?}");
    // Five newer messages: the chat keeps only the last few live; Cue's log still has both, once each.
    for k in 0..3 {
        crate::desk::hub::lead::desk_send_now(w.hub(), &project, &format!("next {k}"), &[], false).unwrap();
        w.settle();
        let t = sent_to(&w, &lead).last().cloned().unwrap();
        w.hosted_says(&lead, crate::hosted::HostedEvent::Taken { text: t });
        ends(&w, &lead, &format!("Answer {k}."));
    }
    let live = w.snapshot().session(&lead)["thread"].as_array().unwrap().len();
    let log: Vec<(String, String)> = crate::db::session_log(&lead).iter().map(|e| (e["role"].as_str().unwrap().to_string(), words(e["text"].as_str().unwrap()))).collect();
    assert!(!w.snapshot().session(&lead)["thread"].as_array().unwrap().iter().any(|e| words(e["text"].as_str().unwrap()).starts_with("are we moving")), "pushed out of the {live} kept live");
    let at = log.iter().position(|(r, t)| r == "you" && t == "are we moving ?").unwrap_or_else(|| panic!("your words are in Cue's log: {log:?}"));
    assert!(log[at + 1].0 == "agent" && log[at + 1].1.starts_with("Yes, we're moving"), "{log:?}");
    assert_eq!(log.iter().filter(|(_, t)| t.starts_with("Yes, we're moving")).count(), 1, "{log:?}");
}

/// A session's words kept for a lead at work go to it once (#868): its next turn ends with them sent and nothing kept,
/// and the turns after (the Desk's summary made fresh each time) never bring them back.
#[test]
fn a_sessions_words_kept_for_a_busy_lead_go_once() {
    let w = World::new();
    let (sid, project) = holder(&w);
    let lead = new_lead(&w, &project);
    let it = w.hub().desk_add(&project, "bug", "Header wraps", "", None).unwrap();
    w.hub().desk_give(&it.id, &sid).unwrap();
    w.settle();
    // The lead at work on your message.
    crate::desk::hub::lead::desk_send_now(w.hub(), &project, "Status?", &[], false).unwrap();
    w.settle();
    let first = sent_to(&w, &lead).last().cloned().unwrap();
    w.hosted_says(&lead, crate::hosted::HostedEvent::Taken { text: first });
    w.settle();
    // Meanwhile the holder asks the lead something: kept for it.
    ends(&w, &sid, "Looked at it.\nTO LEAD: Should it wrap on narrow windows?");
    w.settle();
    let asked = |w: &World| sent_to(w, &lead).iter().filter(|t| t.contains("Should it wrap on narrow windows?")).count();
    assert_eq!(asked(&w), 0, "kept while the lead works");
    // The Desk changes meanwhile, so the summary that goes with them is made fresh, not the one kept.
    w.hub().desk_add(&project, "task", "Footer", "", None).unwrap();
    w.settle();
    // Its turn ends: the session's words go, once, and nothing stays kept.
    ends(&w, &lead, "Two items are at work.");
    w.settle();
    assert_eq!(asked(&w), 1, "{:?}", sent_to(&w, &lead));
    assert!(w.snapshot().session(&lead)["held"].is_null(), "nothing left kept: {}", w.snapshot().session(&lead)["held"]);
    // The same words again from it (a turn told twice), not answered yet: not brought to the lead again.
    ends(&w, &sid, "Looked at it.\nTO LEAD: Should it wrap on narrow windows?");
    w.settle();
    // The turns after: never again.
    for k in 0..3 {
        let last = sent_to(&w, &lead).last().cloned().unwrap();
        w.hosted_says(&lead, crate::hosted::HostedEvent::Taken { text: last });
        w.settle();
        ends(&w, &lead, &format!("Answered {k}."));
        w.settle();
    }
    assert_eq!(asked(&w), 1, "{:?}", sent_to(&w, &lead));
    // Answered with a NOTE, it may ask the same again: that goes.
    ends(&w, &lead, &format!("NOTE: #{} | Yes, wrap it.", it.id));
    w.settle();
    ends(&w, &sid, "TO LEAD: Should it wrap on narrow windows?");
    w.settle();
    assert_eq!(asked(&w), 2, "{:?}", sent_to(&w, &lead));
}

/// Esc on what's kept for a lead gives back only your words (#831): a session's words kept with them stay kept, and
/// with none of yours, nothing comes back.
#[test]
fn taking_back_a_kept_message_leaves_a_sessions_words_kept() {
    let w = World::new();
    let (sid, project) = holder(&w);
    let lead = new_lead(&w, &project);
    let it = w.hub().desk_add(&project, "bug", "Header wraps", "", None).unwrap();
    w.hub().desk_give(&it.id, &sid).unwrap();
    w.settle();
    let words = |t: &str| t.rsplit("</desk>").next().unwrap_or(t).trim().to_string();
    crate::desk::hub::lead::desk_send_now(w.hub(), &project, "Status?", &[], false).unwrap();
    w.settle();
    let first = sent_to(&w, &lead).last().cloned().unwrap();
    w.hosted_says(&lead, crate::hosted::HostedEvent::Taken { text: first });
    w.settle();
    ends(&w, &sid, "TO LEAD: Should it wrap?");
    w.settle();
    assert!(w.hub().unhold(&lead).is_none(), "only the session's words kept: nothing of yours to take back");
    crate::desk::hub::lead::desk_send_now(w.hub(), &project, "are we moving ?", &[], false).unwrap();
    let back = w.hub().unhold(&lead).expect("your words back");
    assert_eq!(words(&back.text), "are we moving ?");
    let held = w.snapshot().session(&lead)["held"]["text"].as_str().map(|t| words(t)).unwrap_or_default();
    assert!(held.starts_with("From cue-teams on #") && held.contains("Should it wrap?"), "{held}");
}

#[test]
fn relays_come_apart_from_your_words() {
    let r = crate::desk::relay_words("cue-1", Some(("5", "A (b)")), "why?");
    let none = crate::desk::relay_words("cue-2", None, "free");
    let text = format!("<desk x>\nsum\n</desk>\n\n{r}\n\nhello\n\nthere\n\n{none}");
    let (mine, relays) = crate::desk::relays_apart(&text).unwrap();
    assert_eq!(mine, "<desk x>\nsum\n</desk>\n\nhello\n\nthere");
    assert_eq!(relays, format!("{r}\n\n{none}"));
    assert!(crate::desk::relays_apart(&r).is_none() && crate::desk::relays_apart("hello").is_none());
    assert!(crate::desk::only_relays(&r) && !crate::desk::only_relays("hello") && !crate::desk::only_relays(""));
}

#[test]
fn a_desk_handing_off_says_so_until_the_new_leads_first_turn_ends() {
    // #841: from the old lead's note till the new lead is ready, the window is told the Desk is handing off.
    let w = World::new();
    let (_, project) = holder(&w);
    let old = new_lead(&w, &project);
    w.settle();
    assert!(desk(&w, &project)["lead"]["handoff"].is_null());
    let since = crate::clock::now_ms();
    w.hub().write(|st| st.desk.run.handing.insert(project.clone(), (old.clone(), String::new(), since)));
    w.hub().changed();
    w.settle();
    assert_eq!(desk(&w, &project)["lead"]["handoff"]["from"], old.as_str());
    assert_eq!(desk(&w, &project)["lead"]["handoff"]["to"], "");
    // The new lead starts: it's named, and the Desk is still handing off until it's ready.
    let next = second(&w, "successor");
    w.hub().desk_carry(&old, &next, "successor");
    w.settle();
    assert_eq!(desk(&w, &project)["lead"]["handoff"]["to"], next.as_str());
    // The old lead's turn ending changes nothing; the new one's first turn ending ends it.
    ends(&w, &old, "Note written.");
    w.settle();
    assert_eq!(desk(&w, &project)["lead"]["handoff"]["to"], next.as_str());
    ends(&w, &next, "successor now runs the Desk.");
    w.settle();
    assert!(desk(&w, &project)["lead"]["handoff"].is_null(), "{}", desk(&w, &project)["lead"]);
}

/// The bands of session `sid`'s TO LEAD lines (#1172), as the window gets them, oldest first.
fn lead_bands(w: &World, project: &str, sid: &str) -> Vec<serde_json::Value> {
    let mut b: Vec<serde_json::Value> = desk(w, project)["bands"].as_array().cloned().unwrap_or_default().into_iter().filter(|b| b["kind"] == "lead" && b["sid"] == sid).collect();
    b.sort_by_key(|b| b["at"].as_u64().unwrap_or(0));
    b
}

#[test]
fn a_message_line_takes_the_lines_under_it() {
    // #1172: the words under a TO LEAD, NOTE or TELL DESK line are its words too, till a blank line or a Desk line.
    assert_eq!(
        lines("TO LEAD: #12 | Two things:\n- the header wraps\n- the footer too\n\nNot for the lead.\nDONE: #12"),
        vec![Line::ToLead { id: Some("12".into()), text: "Two things:\n- the header wraps\n- the footer too".into() }, Line::Done { ids: vec!["12".into()] }]
    );
    // One that opens a list with ":" may have a blank line before it.
    assert_eq!(lines("TO LEAD: Here's what's left:\n\n1. tests\n2. docs\n\nThanks."), vec![Line::ToLead { id: None, text: "Here's what's left:\n1. tests\n2. docs".into() }]);
    // The next Desk line ends it.
    assert_eq!(
        lines("TO LEAD: first\nTO LEAD: second\nmore of the second"),
        vec![Line::ToLead { id: None, text: "first".into() }, Line::ToLead { id: None, text: "second\nmore of the second".into() }]
    );
    assert_eq!(lines("NOTE: #3 | Do this:\nthen that.\nCHECK: #3 | Nothing to see: x"), vec![Line::Note { id: "3".into(), text: "Do this:\nthen that.".into() }, Line::Check { id: "3".into(), kind: "nothing".into(), text: "x".into(), steps: vec![] }]);
    assert_eq!(lines("TELL DESK: Loops | #4 is half done\nits API is in."), vec![Line::Tell { to: Some("Loops".into()), item: Some("4".into()), text: "#4 is half done\nits API is in.".into() }]);
    // A one-line message stays one line; prose a blank line under it isn't its.
    assert_eq!(lines("TO LEAD: one line\n\nAnd prose."), vec![Line::ToLead { id: None, text: "one line".into() }]);
}

/// A crew lead's turn is read whole each time it stops (a teammate finishing wakes it with no prompt): its TO LEAD lines
/// reached the lead once per stop, 5–6 times, even after the lead answered (#1172). Now each goes once, whole, and its
/// band says it was delivered, to which lead, and then that it was answered.
#[test]
fn to_lead_goes_once_whole_however_often_its_turn_is_read() {
    let w = World::new();
    let (sid, project) = holder(&w);
    let lead = new_lead(&w, &project);
    let it = w.hub().desk_add(&project, "bug", "Header wraps", "", None).unwrap();
    w.hub().desk_give(&it.id, &sid).unwrap();
    w.settle();
    let asked = |w: &World| from_sessions(w, &lead).into_iter().filter(|t| t.contains("Which side first?")).collect::<Vec<_>>();
    let first = "Started two teammates.\nTO LEAD: Which side first?\n- left: the header\n- right: the footer";
    ends(&w, &sid, first);
    let got = asked(&w);
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(got[0].contains("Which side first?\n- left: the header\n- right: the footer\nAnswer it with NOTE"), "whole: {}", got[0]);
    let b = lead_bands(&w, &project, &sid);
    assert_eq!(b.len(), 1, "{b:?}");
    assert_eq!(b[0]["text"], "Which side first?\n- left: the header\n- right: the footer");
    assert_eq!(b[0]["lead"].as_str(), Some(lead_name(&w, &project).as_str()), "{b:?}");
    assert_eq!(b[0]["lead_sid"], lead.as_str());
    assert!(b[0]["delivered"].as_u64().unwrap_or(0) > 0, "delivered: {b:?}");
    // The lead answers with a NOTE (it reaches the session mid-turn: no new prompt), then the teammates finish one by one:
    // each stop reads the whole turn again.
    ends(&w, &lead, &format!("NOTE: #{} | Left first.", it.id));
    let b = lead_bands(&w, &project, &sid);
    assert!(b[0]["answered"].as_u64().unwrap_or(0) > 0 && b[0]["answer"] == "Left first.", "answered: {b:?}");
    let mut turn = first.to_string();
    for k in 0..5 {
        turn.push_str(&format!("\n\nTeammate {k} finished."));
        ends(&w, &sid, &turn);
    }
    assert_eq!(asked(&w).len(), 1, "once: {:?}", from_sessions(&w, &lead));
    assert_eq!(lead_bands(&w, &project, &sid).len(), 1);
    // A new turn (a new prompt) may say it again: that's a new message.
    ends(&w, &sid, "TO LEAD: Which side first?\n- left: the header\n- right: the footer");
    assert_eq!(asked(&w).len(), 2, "{:?}", from_sessions(&w, &lead));
}

/// The lead hands off while a session's turn goes on (#1172): what it said before went to the old lead once and isn't
/// sent again; what it says after goes to the new lead, and each band names the lead it reached.
#[test]
fn to_lead_across_a_hand_off_goes_once_to_the_lead_of_the_time() {
    let w = World::new();
    let (sid, project) = holder(&w);
    let old = new_lead(&w, &project);
    let it = w.hub().desk_add(&project, "bug", "Header wraps", "", None).unwrap();
    w.hub().desk_give(&it.id, &sid).unwrap();
    w.settle();
    let old_name = lead_name(&w, &project);
    let first = "TO LEAD: Before the hand-off.\nIt has two lines.";
    ends(&w, &sid, first);
    let next = second(&w, "successor");
    w.hub().desk_carry(&old, &next, "successor");
    w.settle();
    ends(&w, &sid, &format!("{first}\n\nA teammate finished.\nTO LEAD: After the hand-off."));
    let count = |sid: &str, words: &str| from_sessions(&w, sid).iter().filter(|t| t.contains(words)).count();
    assert_eq!((count(&old, "Before the hand-off.\nIt has two lines."), count(&next, "Before the hand-off.")), (1, 0), "old {:?} new {:?}", from_sessions(&w, &old), from_sessions(&w, &next));
    assert_eq!((count(&old, "After the hand-off."), count(&next, "After the hand-off.")), (0, 1), "old {:?} new {:?}", from_sessions(&w, &old), from_sessions(&w, &next));
    let b = lead_bands(&w, &project, &sid);
    let leads: Vec<(&str, &str)> = b.iter().map(|b| (b["text"].as_str().unwrap_or(""), b["lead"].as_str().unwrap_or(""))).collect();
    assert_eq!(leads, vec![("Before the hand-off.\nIt has two lines.", old_name.as_str()), ("After the hand-off.", "successor")], "{b:?}");
}

/// A lead's NOTE and TELL DESK go once from a turn read again (#1172), whole.
#[test]
fn a_leads_note_and_tell_go_once_from_a_turn_read_again() {
    let w = World::new();
    let start = |name: &str| {
        let r = crate::ipc::desk_start_named(w.hub(), &w.home().to_string_lossy(), true, Some(name)).unwrap();
        (r["id"].as_str().unwrap().to_string(), r["sid"].as_str().unwrap().to_string())
    };
    let (a, lead_a) = start("Feature A");
    let (_b, lead_b) = start("Feature B");
    let worker = super::team::lead(&w, "hello");
    ends(&w, &worker, "Hi.");
    let one = w.hub().desk_add(&a, "bug", "Only A", "", None).unwrap();
    w.hub().desk_give(&one.id, &worker).unwrap();
    w.settle();
    let said = format!("NOTE: #{} | Do the left side:\nthe header first.\nTELL DESK: Feature B | #{} is half done\nits API is in.", one.id, one.id);
    ends(&w, &lead_a, &said);
    ends(&w, &lead_a, &format!("{said}\n\nA teammate finished."));
    let notes: Vec<String> = sent_to(&w, &worker).into_iter().filter(|t| t.contains("Do the left side:")).collect();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("Do the left side:\nthe header first."), "{}", notes[0]);
    let told: Vec<String> = sent_to(&w, &lead_b).into_iter().filter(|t| t.contains("is half done")).collect();
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("is half done\nits API is in."), "{}", told[0]);
}

/// Cue marks each message between the lead and a session with what started the lead's turn (#1186): a NOTE the lead
/// sent in a turn with your words in it is "you", and so is its holder's TO LEAD answering it; a session's TO LEAD of
/// its own is "session", and the NOTE the lead answers it with too. The lead's chat shows yours as bands and folds the rest.
#[test]
fn messages_between_lead_and_session_say_what_started_the_leads_turn() {
    let w = World::new();
    let (sid, project) = holder(&w);
    let lead = new_lead(&w, &project);
    let it = w.hub().desk_add(&project, "bug", "Header wraps", "", None).unwrap();
    w.hub().desk_give(&it.id, &sid).unwrap();
    w.settle();
    let take = |w: &World| {
        let t = sent_to(w, &lead).last().cloned().unwrap();
        w.hosted_says(&lead, crate::hosted::HostedEvent::Taken { text: t });
        w.settle();
    };
    let note = |w: &World, words: &str| desk(w, &project)["decisions"].as_array().unwrap().iter().find(|d| d["text"] == words).cloned().unwrap_or_else(|| panic!("no step for {words}"));
    // You ask; the lead notes the holder, and the holder answers it.
    crate::desk::hub::lead::desk_send_now(w.hub(), &project, "Ask the holder if it wraps", &[], false).unwrap();
    w.settle();
    take(&w);
    ends(&w, &lead, &format!("Asking it.\nNOTE: #{} | Does it wrap on narrow windows?", it.id));
    w.settle();
    assert_eq!(note(&w, "Does it wrap on narrow windows?")["started"], "you");
    ends(&w, &sid, "TO LEAD: It wraps below 600px.");
    w.settle();
    let b = lead_bands(&w, &project, &sid);
    assert_eq!((b.len(), b[0]["started"].as_str()), (1, Some("you")), "{b:?}");
    take(&w);
    ends(&w, &lead, &format!("Noted.\nNOTE: #{} | Thanks, carry on.", it.id));
    w.settle();
    assert_eq!(note(&w, "Thanks, carry on.")["started"], "session", "the lead's answer to a session's message");
    // The holder's next TO LEAD, nobody asked for: the session's.
    ends(&w, &sid, "TO LEAD: Tests pass now.");
    w.settle();
    let b = lead_bands(&w, &project, &sid);
    assert_eq!((b.len(), b[1]["started"].as_str()), (2, Some("session")), "{b:?}");
    take(&w);
    ends(&w, &lead, &format!("NOTE: #{} | Good, land it.", it.id));
    w.settle();
    assert_eq!(note(&w, "Good, land it.")["started"], "session");
}
