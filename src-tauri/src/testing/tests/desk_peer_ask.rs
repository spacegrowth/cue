//! Sessions on related Desk items ask each other facts through Cue (#1824, docs/session-direct-messages-plan.md):
//! ASK ITEM goes to whoever holds the related item and REPLY ITEM comes back, each kept as a "peer" band; unrelated
//! items and asks for work or actions are refused; a fourth round, or a question unanswered five minutes, goes to the
//! lead as a TO LEAD; CHOICE puts a card on Needs you whose answer reaches both sessions; a thread's end is one line
//! in the Desk's Activity.

use super::desk::{desk, ends, holder, new_lead, second, sent_to};
use crate::desk::parse::{lines, Line};
use crate::testing::World;
use serde_json::{json, Value};

/// A Desk with a lead and two sessions, each holding an item: (project, lead, asker, answerer, asker's item,
/// answerer's item). `linked`: the second item was filed from the first.
pub(super) fn pair(w: &World, linked: bool) -> (String, String, String, String, String, String) {
    let (asker, project) = holder(w);
    let lead = new_lead(w, &project);
    let answerer = second(w, "web-two");
    assert_eq!(w.snapshot().session(&answerer)["project"].as_str(), Some(project.as_str()));
    let a = w.hub().desk_add(&project, "task", "Send state words", "", None).unwrap().id;
    let b = w.hub().desk_add(&project, "task", "Retry button", "", None).unwrap().id;
    if linked {
        w.hub().write(|st| st.desk.item_mut(&b).unwrap().builds = a.clone());
    }
    w.hub().desk_give(&a, &asker).unwrap();
    w.hub().desk_give(&b, &answerer).unwrap();
    w.settle();
    (project, lead, asker, answerer, a, b)
}

pub(super) fn peer_bands(w: &World, project: &str) -> Vec<Value> {
    desk(w, project)["bands"].as_array().cloned().unwrap_or_default().into_iter().filter(|b| b["kind"] == "peer").collect()
}

pub(super) fn last_to(w: &World, sid: &str) -> String {
    sent_to(w, sid).last().cloned().unwrap_or_default()
}

pub(super) fn activity(w: &World) -> Vec<String> {
    w.hub().read(|st| st.desk.decisions.iter().map(|d| d.text.clone()).collect())
}

#[test]
fn the_three_lines_are_read() {
    assert_eq!(
        lines("ASK ITEM: #12 | Which word?\nREPLY ITEM: #12 | \"retrying\" | done\nREPLY ITEM: #9 | it lands at five\nCHOICE: #12 | Show the count?\nASK ITEM: 12 | no hash"),
        vec![
            Line::PeerAsk { id: "12".into(), text: "Which word?".into() },
            Line::PeerReply { id: "12".into(), text: "\"retrying\"".into(), done: true },
            Line::PeerReply { id: "9".into(), text: "it lands at five".into(), done: false },
            Line::PeerChoice { id: "12".into(), text: "Show the count?".into() },
        ]
    );
    assert!(crate::desk::hub::turn::heard::desk_line_start("ASK ITEM: #3 | x"));
    use crate::desk::hub::turn::peer::{action_ask, hands_work};
    // Facts, however they're put.
    for q in ["Which files will you change?", "When will you push it?", "Does it run tests?", "Do you need to run the migration first?", "Is the fix in main?", "What's the label, please?", "Will it add a column?"] {
        assert!(action_ask(q).is_none(), "{q}");
    }
    // Asks to act or to work.
    for q in ["Would you push it now?", "Will you run the tests for me?", "Could you also change the label?", "Can you please delete the old flag?", "You need to run the migration.", "Thanks. Merge it when you can.", "Would you mind adding a test?", "Please commit what you have."] {
        assert!(action_ask(q).is_some(), "{q}");
    }
    // An answer or a CHOICE may start with a verb (it's a fact: where a thing goes); it may not hand work back.
    assert!(hands_work("Add it under the header; it's in send.rs.", false).is_none());
    assert!(hands_work("Delete the old flag, or keep it?", false).is_none());
    assert!(hands_work("It lands at five. You need to run the migration after.", false).is_some());
    assert!(hands_work("Could you fix the header on your side?", false).is_some());
}

#[test]
fn a_related_ask_is_delivered_and_its_reply_comes_back() {
    let w = World::new();
    let (project, _lead, asker, answerer, a, b) = pair(&w, true);
    // Its hand-off named the related item it may ask, and the rule.
    let hand = sent_to(&w, &answerer).into_iter().find(|t| t.starts_with(&format!("Desk item #{b}"))).expect("handed the item");
    assert!(hand.contains(&format!("through Cue: #{a} (Send state words, held by ")) && hand.contains("up to 3 rounds"), "{hand}");
    ends(&w, &asker, &format!("Looking at it.\nASK ITEM: #{b} | Which word will the send state carry while it retries?"));
    let got = last_to(&w, &answerer);
    assert!(got.starts_with(&format!("[From #{a} ")) && got.contains(&format!("· question for #{b} · round 1 of 3]\nWhich word will the send state carry while it retries?")), "{got}");
    assert!(got.contains(&format!("REPLY ITEM: #{a} | <words>")), "{got}");
    let bands = peer_bands(&w, &project);
    assert_eq!(bands.len(), 1, "{bands:?}");
    assert_eq!((bands[0]["state"].as_str(), bands[0]["item"].as_str(), bands[0]["to_item"].as_str(), bands[0]["round"].as_u64()), (Some("delivered"), Some(a.as_str()), Some(b.as_str()), Some(1)));
    assert_eq!(bands[0]["to_sid"], answerer.as_str());
    // Waiting on #b's answer, not asking you: the asker's item isn't on Needs you.
    let it = desk(&w, &project)["items"].as_array().unwrap().iter().find(|i| i["id"] == a.as_str()).cloned().unwrap();
    assert_eq!(it["state"], "working", "{it}");
    ends(&w, &answerer, &format!("REPLY ITEM: #{a} | \"retrying\", with a try count."));
    let back = last_to(&w, &asker);
    assert!(back.starts_with(&format!("[Reply from #{b} web-two · to your question on #{a} · round 1 of 3]\n\"retrying\", with a try count.")), "{back}");
    let bands = peer_bands(&w, &project);
    assert_eq!((bands[0]["state"].as_str(), bands[0]["answer"].as_str()), (Some("answered"), Some("\"retrying\", with a try count.")));
    assert!(bands[0]["answered"].as_u64().unwrap_or(0) > 0);
}

#[test]
fn a_session_on_one_remote_machine_asks_one_on_another_and_the_answer_comes_back() {
    let w = World::new();
    let (project, _lead, asker, answerer, a, b) = pair(&w, true);
    // #1835: neither session is on this Mac, and they're on two different machines.
    w.hub().write(|st| {
        st.sessions.get_mut(&asker).unwrap().origin.machine = "box-a".into();
        st.sessions.get_mut(&answerer).unwrap().origin.machine = "box-b".into();
    });
    ends(&w, &asker, &format!("ASK ITEM: #{b} | Which file holds the retry state?"));
    let got = last_to(&w, &answerer);
    assert!(got.contains(&format!("· question for #{b} · round 1 of 3]\nWhich file holds the retry state?")), "{got}");
    assert!(!last_to(&w, &asker).contains("not sent"), "{}", last_to(&w, &asker));
    ends(&w, &answerer, &format!("REPLY ITEM: #{a} | send/retry.rs, the RetryState struct."));
    assert!(last_to(&w, &asker).contains("send/retry.rs, the RetryState struct."), "{}", last_to(&w, &asker));
    let bands = peer_bands(&w, &project);
    assert_eq!((bands.len(), bands[0]["state"].as_str(), bands[0]["to_sid"].as_str()), (1, Some("answered"), Some(answerer.as_str())), "{bands:?}");
}

/// #1840: a session on another machine is told that machine's name as Cue shows it (what you renamed it to), never
/// the computer's own network name, so it answers "which machine are you on?" with the name on its item's row.
#[test]
fn a_remote_session_knows_its_machine_by_the_name_cue_shows() {
    let w = World::new();
    let (asker, project) = holder(&w);
    let _lead = new_lead(&w, &project);
    let answerer = second(&w, "web-two");
    crate::machines::add("dev@box-7.lan", "box-7.lan").unwrap();
    crate::machines::rename("box-7.lan", "studio").unwrap();
    w.hub().write(|st| st.sessions.get_mut(&answerer).unwrap().origin.machine = "box-7.lan".into());
    let a = w.hub().desk_add(&project, "task", "Send state words", "", None).unwrap().id;
    let b = w.hub().desk_add(&project, "task", "Retry button", "", None).unwrap().id;
    w.hub().write(|st| st.desk.item_mut(&b).unwrap().builds = a.clone());
    w.hub().desk_give(&a, &asker).unwrap();
    w.hub().desk_give(&b, &answerer).unwrap();
    w.settle();
    let brief = sent_to(&w, &answerer).into_iter().find(|t| t.contains(&format!("Desk item #{b}"))).unwrap_or_default();
    assert!(brief.contains(&crate::desk::hub::core::machine_named::machine_line("studio")), "{brief}");
    assert!(!brief.contains("box-7"), "never the computer's own name: {brief}");
    // This Mac's session is told it's on this Mac, now that there's another machine to tell it from.
    let here = sent_to(&w, &asker).into_iter().find(|t| t.contains(&format!("Desk item #{a}"))).unwrap_or_default();
    assert!(here.contains(&crate::desk::hub::core::machine_named::machine_line("this Mac")), "{here}");
    // Its item's row and the question between the two sessions name it the same way.
    let row = desk(&w, &project)["items"].as_array().cloned().unwrap_or_default().into_iter().find(|i| i["id"] == b.as_str()).unwrap();
    assert_eq!(row["machine"], "studio");
    ends(&w, &asker, &format!("ASK ITEM: #{b} | Which machine are you on?"));
    let got = last_to(&w, &answerer);
    assert!(got.contains("Which machine are you on?") && !got.contains("box-7"), "{got}");
    ends(&w, &answerer, &format!("REPLY ITEM: #{a} | I'm on studio."));
    assert!(last_to(&w, &asker).contains("I'm on studio."), "{}", last_to(&w, &asker));
}

#[test]
fn an_unrelated_item_and_asks_for_work_are_refused() {
    let w = World::new();
    let (project, _lead, asker, answerer, _a, b) = pair(&w, false);
    ends(&w, &asker, &format!("ASK ITEM: #{b} | Which word?"));
    assert!(last_to(&w, &asker).starts_with(&format!("ASK ITEM: not sent to #{b}: it isn't related to your item")), "{}", last_to(&w, &asker));
    assert!(!sent_to(&w, &answerer).iter().any(|t| t.starts_with("[From #")));
    // Linked now: an action or a piece of work is still refused.
    let a = _a;
    w.hub().write(|st| st.desk.item_mut(&b).unwrap().builds = a.clone());
    ends(&w, &asker, &format!("ASK ITEM: #{b} | Can you push your branch now?"));
    assert!(last_to(&w, &asker).contains("sessions swap facts only"), "{}", last_to(&w, &asker));
    ends(&w, &asker, &format!("ASK ITEM: #{b} | Could you also change the label to Retry?"));
    assert!(last_to(&w, &asker).contains("ask the lead to route it") || last_to(&w, &asker).contains("Ask the lead to route it"), "{}", last_to(&w, &asker));
    assert!(!sent_to(&w, &answerer).iter().any(|t| t.starts_with("[From #")));
    assert!(peer_bands(&w, &project).is_empty());
}

#[test]
fn a_fourth_round_closes_the_thread_and_goes_to_the_lead() {
    let w = World::new();
    let (project, lead, asker, answerer, a, b) = pair(&w, true);
    for n in 1..=3 {
        ends(&w, &asker, &format!("ASK ITEM: #{b} | Question {n}?"));
        assert!(last_to(&w, &answerer).contains(&format!("round {n} of 3]")), "{}", last_to(&w, &answerer));
        ends(&w, &answerer, &format!("REPLY ITEM: #{a} | Answer {n}."));
    }
    ends(&w, &asker, &format!("ASK ITEM: #{b} | Question 4?"));
    assert!(last_to(&w, &asker).contains("past 3: the thread is closed and went to the lead"), "{}", last_to(&w, &asker));
    let to_lead = sent_to(&w, &lead).into_iter().find(|t| t.contains(&format!("My questions to #{b}"))).unwrap_or_else(|| panic!("{:?}", sent_to(&w, &lead)));
    assert!(to_lead.contains("went past 3 rounds") && to_lead.contains("Round 1: Question 1? | answer: Answer 1.") && to_lead.contains("Asked next: Question 4?"), "{to_lead}");
    let bands = peer_bands(&w, &project);
    assert_eq!(bands.len(), 3, "{bands:?}");
    assert_eq!(bands.last().unwrap()["state"], "to_lead");
    assert!(activity(&w).iter().any(|t| t.starts_with(&format!("#{a} asked #{b} · 3 rounds · went to the lead"))), "{:?}", activity(&w));
}

#[test]
fn a_choice_lands_on_needs_you_and_your_answer_reaches_both() {
    let w = World::new();
    let (project, _lead, asker, answerer, a, b) = pair(&w, true);
    ends(&w, &asker, &format!("ASK ITEM: #{b} | Should the try count show?"));
    ends(&w, &answerer, &format!("CHOICE: #{a} | Show the try count, or keep it hidden?"));
    assert!(last_to(&w, &asker).contains("says this is a choice for the user"), "{}", last_to(&w, &asker));
    let cards: Vec<Value> = w.snapshot().cards_of(&asker).into_iter().filter(|c| c["tool_input"]["desk_peer"].is_object()).cloned().collect();
    assert_eq!(cards.len(), 1, "a card on Needs you");
    let q = cards[0]["tool_input"]["questions"][0]["question"].as_str().unwrap().to_string();
    assert_eq!(q, format!("#{a} and #{b} ask you: Show the try count, or keep it hidden?"));
    assert_eq!(cards[0]["tool_input"]["desk_item"], a.as_str());
    assert_eq!(peer_bands(&w, &project)[0]["state"], "choice");
    assert!(w.hub().respond(cards[0]["id"].as_str().unwrap(), crate::model::Decision { behavior: "allow".into(), answers: Some(json!({ q: "Show it" })), ..Default::default() }));
    w.settle();
    for sid in [&asker, &answerer] {
        assert!(sent_to(&w, sid).iter().any(|t| t.contains("The user's answer: Show it. Go by it.")), "{:?}", sent_to(&w, sid));
    }
    assert_eq!(peer_bands(&w, &project)[0]["user_answer"], "Show it");
    assert!(activity(&w).iter().any(|t| t.starts_with(&format!("#{a} asked #{b} · 1 round · sent to you as a choice"))), "{:?}", activity(&w));
}

#[test]
fn a_reply_with_done_writes_the_lead_one_activity_line() {
    let w = World::new();
    let (project, lead, asker, answerer, a, b) = pair(&w, true);
    let before = sent_to(&w, &lead).len();
    ends(&w, &asker, &format!("ASK ITEM: #{b} | When does it land?"));
    ends(&w, &answerer, &format!("REPLY ITEM: #{a} | In about twenty minutes. | done"));
    assert!(last_to(&w, &asker).ends_with("In about twenty minutes.\n(Thread closed.)"), "{}", last_to(&w, &asker));
    assert_eq!(peer_bands(&w, &project)[0]["state"], "done");
    assert!(activity(&w).contains(&format!("#{a} asked #{b} · 1 round · settled: In about twenty minutes.")), "{:?}", activity(&w));
    assert!(!sent_to(&w, &lead)[before..].iter().any(|t| t.contains(&format!("#{a} asked #{b}"))), "not in the lead's chat");
}

#[test]
fn a_question_unanswered_five_minutes_goes_to_the_lead() {
    let w = World::new();
    let (project, lead, asker, _answerer, a, b) = pair(&w, true);
    ends(&w, &asker, &format!("ASK ITEM: #{b} | Which file holds the retry state?"));
    w.advance(4 * 60_000);
    w.hub().desk_tick_now();
    w.settle();
    assert_eq!(peer_bands(&w, &project)[0]["state"], "delivered", "not yet");
    w.advance(61_000);
    w.hub().desk_tick_now();
    w.settle();
    let to_lead = sent_to(&w, &lead).into_iter().find(|t| t.contains(&format!("My questions to #{b}"))).unwrap_or_else(|| panic!("{:?}", sent_to(&w, &lead)));
    assert!(to_lead.contains(&format!("#{b} didn't answer in 5 minutes")) && to_lead.contains(&format!("on #{a} (Send state words)")), "{to_lead}");
    let band = &peer_bands(&w, &project)[0];
    assert_eq!((band["state"].as_str(), band["why"].as_str()), (Some("to_lead"), Some(format!("#{b} didn't answer in 5 minutes").as_str())));
}
