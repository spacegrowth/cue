//! Questions between sessions over time and in both directions (#1824, desk/hub/turn/peer_hub.rs): an answered thread
//! closes once quiet or when its item stops; a question's five minutes count from when it reaches its answerer, a late
//! answer still counts; an away machine holds it (its time not counted) and after thirty minutes hands it to the lead;
//! a REPLY goes to the right thread and never writes over an answer; a CHOICE card outlives a restart, and two on one
//! item both stay.

use super::desk::{ends, sent_to};
use super::desk_peer_ask::{activity, last_to, pair, peer_bands};
use crate::testing::World;
use serde_json::{json, Value};

fn tick(w: &World) {
    w.hub().desk_tick_now();
    w.settle();
}

/// The latest band of the question from item `a` to item `b`.
fn band(w: &World, project: &str, a: &str, b: &str) -> Value {
    peer_bands(w, project).into_iter().rfind(|x| x["item"] == a && x["to_item"] == b).unwrap_or_else(|| panic!("no band {a}>{b}: {:?}", peer_bands(w, project)))
}

fn asked_of(w: &World, sid: &str) -> usize {
    sent_to(w, sid).iter().filter(|t| t.starts_with("[From #")).count()
}

/// Session `sid`'s machine "box" stops answering now (`true`), or it's here again.
fn box_away(w: &World, sid: &str, away: bool) {
    let now = crate::clock::now_ms();
    w.hub().write(|st| {
        st.sessions.get_mut(sid).unwrap().origin.machine = if away { "box".into() } else { String::new() };
        if away {
            crate::hub::machine_quiet_from(st, "box", now);
        } else {
            crate::hub::machine_back(st, "box");
        }
    });
}

#[test]
fn an_answered_thread_closes_once_quiet_and_the_next_question_starts_afresh() {
    let w = World::new();
    let (project, _lead, asker, answerer, a, b) = pair(&w, true);
    ends(&w, &asker, &format!("ASK ITEM: #{b} | Which file holds it?"));
    ends(&w, &answerer, &format!("REPLY ITEM: #{a} | send.rs."));
    let first = band(&w, &project, &a, &b)["thread"].as_str().unwrap().to_string();
    w.advance(29 * 60_000);
    tick(&w);
    assert_eq!(band(&w, &project, &a, &b)["state"], "answered", "not quiet long enough yet");
    w.advance(2 * 60_000);
    tick(&w);
    assert_eq!(band(&w, &project, &a, &b)["state"], "done");
    assert!(activity(&w).contains(&format!("#{a} asked #{b} · 1 round · settled: send.rs.")), "{:?}", activity(&w));
    // A question days later is round 1 of a new thread, not round 2 of the old one.
    ends(&w, &asker, &format!("ASK ITEM: #{b} | And the test?"));
    let next = band(&w, &project, &a, &b);
    assert_eq!(next["round"], 1);
    assert_ne!(next["thread"].as_str().unwrap(), first);
    assert!(last_to(&w, &answerer).contains("round 1 of 3]"), "{}", last_to(&w, &answerer));
}

#[test]
fn a_thread_closes_when_an_item_in_it_is_parked() {
    let w = World::new();
    let (project, _lead, asker, answerer, a, b) = pair(&w, true);
    ends(&w, &asker, &format!("ASK ITEM: #{b} | Which file holds it?"));
    ends(&w, &answerer, &format!("REPLY ITEM: #{a} | send.rs."));
    w.hub().write(|st| st.desk.item_mut(&b).unwrap().paused = Some((1, "later".into())));
    tick(&w);
    assert_eq!(band(&w, &project, &a, &b)["state"], "done");
    assert!(activity(&w).iter().any(|t| t.starts_with(&format!("#{a} asked #{b} · 1 round · settled"))), "{:?}", activity(&w));
}

/// #1835's live test: the lead paused the answerer's item to wait for the question; the question came, and the
/// tick before its answer closed the thread, so the answer was refused.
#[test]
fn a_question_to_a_paused_item_stays_open_and_its_answer_reaches_the_asker() {
    let w = World::new();
    let (project, _lead, asker, answerer, a, b) = pair(&w, true);
    w.hub().write(|st| st.desk.item_mut(&b).unwrap().paused = Some((1, "waiting for the question".into())));
    ends(&w, &asker, &format!("ASK ITEM: #{b} | Which machine are you on?"));
    assert!(last_to(&w, &answerer).contains("Which machine are you on?"), "{}", last_to(&w, &answerer));
    tick(&w);
    assert_eq!(band(&w, &project, &a, &b)["state"], "delivered", "still waiting for its answer");
    ends(&w, &answerer, &format!("REPLY ITEM: #{a} | The one called box-b."));
    assert!(last_to(&w, &asker).contains("The one called box-b."), "{}", last_to(&w, &asker));
    assert!(!last_to(&w, &answerer).contains("not sent"), "{}", last_to(&w, &answerer));
    assert_eq!(band(&w, &project, &a, &b)["state"], "answered");
    // Answered, the paused item ends it on the next tick, as before.
    tick(&w);
    assert_eq!(band(&w, &project, &a, &b)["state"], "done");
}

#[test]
fn a_question_to_a_busy_holder_counts_from_when_it_reaches_it_and_a_late_answer_still_counts() {
    let w = World::new();
    let (project, lead, asker, answerer, a, b) = pair(&w, true);
    w.turn_starts(&answerer);
    ends(&w, &asker, &format!("ASK ITEM: #{b} | Which file holds the retry state?"));
    tick(&w);
    assert_eq!(band(&w, &project, &a, &b)["state"], "sending", "on its way while its holder works");
    w.advance(6 * 60_000);
    tick(&w);
    assert_eq!(band(&w, &project, &a, &b)["state"], "sending", "a long turn doesn't send it to the lead");
    // Its turn ends, and the next one takes the question.
    ends(&w, &answerer, "Done with that part.");
    w.turn_starts(&answerer);
    let reached = crate::clock::now_ms();
    tick(&w);
    let got = band(&w, &project, &a, &b);
    assert_eq!(got["state"], "delivered");
    assert!(got["delivered"].as_u64().unwrap_or(0) >= reached, "its five minutes start now: {got}");
    w.advance(4 * 60_000);
    tick(&w);
    assert_eq!(band(&w, &project, &a, &b)["state"], "delivered");
    w.advance(61_000);
    tick(&w);
    assert_eq!(band(&w, &project, &a, &b)["state"], "to_lead");
    assert!(sent_to(&w, &lead).iter().any(|t| t.contains(&format!("#{b} didn't answer in 5 minutes"))), "{:?}", sent_to(&w, &lead));
    // Its answer after that is kept on the band and passed on, not refused.
    ends(&w, &answerer, &format!("REPLY ITEM: #{a} | In retry.rs."));
    let back = last_to(&w, &asker);
    assert!(back.starts_with(&format!("[Reply from #{b} web-two · to your question on #{a} · round 1 of 3]\nIn retry.rs.")) && back.contains("gone to the lead already"), "{back}");
    let late = band(&w, &project, &a, &b);
    assert_eq!((late["state"].as_str(), late["answer"].as_str()), (Some("to_lead"), Some("In retry.rs.")));
    assert!(!last_to(&w, &answerer).starts_with("REPLY ITEM: not sent"), "{}", last_to(&w, &answerer));
}

#[test]
fn a_question_to_an_away_machine_waits_goes_when_back_and_its_away_time_doesnt_count() {
    let w = World::new();
    let (project, _lead, asker, answerer, a, b) = pair(&w, true);
    box_away(&w, &answerer, true);
    ends(&w, &asker, &format!("ASK ITEM: #{b} | Which word?"));
    assert!(last_to(&w, &asker).contains("machine isn't answering"), "{}", last_to(&w, &asker));
    assert_eq!(band(&w, &project, &a, &b)["state"], "machine_away");
    w.advance(10 * 60_000);
    tick(&w);
    assert_eq!(band(&w, &project, &a, &b)["state"], "machine_away");
    assert_eq!(asked_of(&w, &answerer), 0, "nothing sent while it's away");
    // Back: it goes.
    box_away(&w, &answerer, false);
    tick(&w);
    assert_eq!(band(&w, &project, &a, &b)["state"], "delivered");
    assert_eq!(asked_of(&w, &answerer), 1);
    // Gone again after it was handed over: it waits, and those minutes don't count.
    box_away(&w, &answerer, true);
    tick(&w);
    assert_eq!(band(&w, &project, &a, &b)["state"], "machine_away");
    w.advance(6 * 60_000);
    tick(&w);
    assert_eq!(band(&w, &project, &a, &b)["state"], "machine_away", "not to the lead while away");
    box_away(&w, &answerer, false);
    tick(&w);
    assert_eq!(band(&w, &project, &a, &b)["state"], "delivered");
    assert_eq!(asked_of(&w, &answerer), 1, "not sent twice");
    w.advance(4 * 60_000);
    tick(&w);
    assert_eq!(band(&w, &project, &a, &b)["state"], "delivered", "its five minutes count from its return");
    w.advance(61_000);
    tick(&w);
    assert_eq!(band(&w, &project, &a, &b)["state"], "to_lead");
}

#[test]
fn a_question_waiting_thirty_minutes_on_an_away_machine_goes_to_the_lead() {
    let w = World::new();
    let (project, lead, asker, answerer, a, b) = pair(&w, true);
    box_away(&w, &answerer, true);
    ends(&w, &asker, &format!("ASK ITEM: #{b} | Which word?"));
    w.advance(29 * 60_000);
    tick(&w);
    assert_eq!(band(&w, &project, &a, &b)["state"], "machine_away");
    w.advance(61_000);
    tick(&w);
    let gone = band(&w, &project, &a, &b);
    assert_eq!((gone["state"].as_str(), gone["why"].as_str()), (Some("to_lead"), Some(format!("#{b}'s machine stayed away 30 minutes").as_str())));
    assert!(sent_to(&w, &lead).iter().any(|t| t.contains(&format!("My questions to #{b}"))), "{:?}", sent_to(&w, &lead));
    let told = last_to(&w, &asker);
    assert!(told.starts_with(&format!("[Question to #{b} · went to the lead]\n")), "{told}");
    assert_eq!(asked_of(&w, &answerer), 0);
}

#[test]
fn questions_go_both_ways_and_each_reply_finds_its_own_thread() {
    let w = World::new();
    let (project, _lead, asker, answerer, a, b) = pair(&w, true);
    ends(&w, &asker, &format!("ASK ITEM: #{b} | Which word?"));
    ends(&w, &answerer, &format!("ASK ITEM: #{a} | When does yours land?"));
    assert!(last_to(&w, &asker).starts_with(&format!("[From #{b} ")), "{}", last_to(&w, &asker));
    // #b's REPLY answers #a's question to it; #a's answers #b's.
    ends(&w, &answerer, &format!("REPLY ITEM: #{a} | \"retrying\"."));
    ends(&w, &asker, &format!("REPLY ITEM: #{b} | At five."));
    let (ab, ba) = (band(&w, &project, &a, &b), band(&w, &project, &b, &a));
    assert_eq!((ab["state"].as_str(), ab["answer"].as_str()), (Some("answered"), Some("\"retrying\".")));
    assert_eq!((ba["state"].as_str(), ba["answer"].as_str()), (Some("answered"), Some("At five.")));
    assert!(last_to(&w, &answerer).starts_with(&format!("[Reply from #{a} ")) && last_to(&w, &answerer).contains("At five."), "{}", last_to(&w, &answerer));
    // A bare "| done" from #b ends its own thread, not the one it answered.
    ends(&w, &answerer, &format!("REPLY ITEM: #{a} | done"));
    assert_eq!(band(&w, &project, &b, &a)["state"], "done");
    assert_eq!(band(&w, &project, &a, &b)["state"], "answered");
    // Its words again with done close #a's thread, and never write over the answer it gave.
    ends(&w, &answerer, &format!("REPLY ITEM: #{a} | \"sending\" instead | done"));
    let ab = band(&w, &project, &a, &b);
    assert_eq!((ab["state"].as_str(), ab["answer"].as_str()), (Some("done"), Some("\"retrying\".")));
}

#[test]
fn one_session_holding_two_items_asked_by_the_same_item_answers_each() {
    let w = World::new();
    let (project, _lead, asker, answerer, a, b) = pair(&w, true);
    let c = w.hub().desk_add(&project, "task", "Retry count", "", None).unwrap().id;
    w.hub().write(|st| {
        let h = st.desk.item(&b).unwrap().holder.clone();
        let it = st.desk.item_mut(&c).unwrap();
        (it.builds, it.holder, it.state) = (a.clone(), h, "working".into());
    });
    ends(&w, &asker, &format!("ASK ITEM: #{b} | Which word?"));
    ends(&w, &asker, &format!("ASK ITEM: #{c} | Which count?"));
    ends(&w, &answerer, &format!("REPLY ITEM: #{a} | \"retrying\"."));
    assert_eq!(band(&w, &project, &a, &b)["answer"], "\"retrying\".", "the older question first");
    assert_eq!(band(&w, &project, &a, &c)["answer"].as_str().unwrap_or(""), "", "not answered yet");
    assert!(sent_to(&w, &answerer).iter().any(|t| t.contains(&format!("its question to #{c} is still open"))), "{:?}", sent_to(&w, &answerer));
    ends(&w, &answerer, &format!("REPLY ITEM: #{a} | 1 of 3."));
    assert_eq!(band(&w, &project, &a, &c)["answer"], "1 of 3.");
    assert_eq!(band(&w, &project, &a, &b)["answer"], "\"retrying\".", "never written over");
}

#[test]
fn a_choice_card_comes_back_after_a_restart_and_two_on_one_item_both_stay() {
    let mut w = World::new();
    let (_project, _lead, asker, answerer, a, b) = pair(&w, true);
    let choices = |w: &World| -> Vec<Value> { w.snapshot().cards_of(&asker).into_iter().filter(|c| c["tool_input"]["desk_peer"].is_object()).cloned().collect() };
    ends(&w, &asker, &format!("ASK ITEM: #{b} | Should the count show?"));
    ends(&w, &answerer, &format!("CHOICE: #{a} | Show the count, or hide it?"));
    ends(&w, &asker, &format!("ASK ITEM: #{b} | Which colour?"));
    ends(&w, &answerer, &format!("CHOICE: #{a} | Grey or green?"));
    assert_eq!(choices(&w).len(), 2, "a second CHOICE on the same item doesn't replace the first");
    w.relaunch();
    assert_eq!(choices(&w).len(), 0, "an open card doesn't outlive a restart");
    tick(&w);
    let cards = choices(&w);
    let mut asked: Vec<String> = cards.iter().map(|c| c["tool_input"]["questions"][0]["question"].as_str().unwrap().to_string()).collect();
    asked.sort();
    assert_eq!(asked, vec![format!("#{a} and #{b} ask you: Grey or green?"), format!("#{a} and #{b} ask you: Show the count, or hide it?")]);
    tick(&w);
    assert_eq!(choices(&w).len(), 2, "raised once");
    let card = cards.iter().find(|c| c["tool_input"]["questions"][0]["question"].as_str().unwrap().ends_with("Grey or green?")).unwrap();
    let q = card["tool_input"]["questions"][0]["question"].as_str().unwrap().to_string();
    assert!(w.hub().respond(card["id"].as_str().unwrap(), crate::model::Decision { behavior: "allow".into(), answers: Some(json!({ q: "Grey" })), ..Default::default() }));
    w.settle();
    for sid in [&asker, &answerer] {
        assert!(sent_to(&w, sid).iter().any(|t| t.contains("The user's answer: Grey. Go by it.")), "{:?}", sent_to(&w, sid));
    }
    tick(&w);
    assert_eq!(choices(&w).len(), 1, "the other one still waits on you");
}

#[test]
fn a_choice_card_you_dismiss_isnt_raised_again_even_after_a_restart() {
    let mut w = World::new();
    let (_project, _lead, asker, answerer, a, b) = pair(&w, true);
    let choices = |w: &World| -> Vec<Value> { w.snapshot().cards_of(&asker).into_iter().filter(|c| c["tool_input"]["desk_peer"].is_object()).cloned().collect() };
    ends(&w, &asker, &format!("ASK ITEM: #{b} | Should the count show?"));
    ends(&w, &answerer, &format!("CHOICE: #{a} | Show the count, or hide it?"));
    let card = choices(&w).into_iter().next().expect("the choice is a card");
    w.hub().dismiss(card["id"].as_str().unwrap());
    w.settle();
    tick(&w);
    assert!(choices(&w).is_empty(), "dismissed stays dismissed");
    w.relaunch();
    tick(&w);
    assert!(choices(&w).is_empty(), "not raised again after a restart either");
}

#[test]
fn every_round_of_an_ended_thread_reads_as_closed() {
    let w = World::new();
    let (project, _lead, asker, answerer, a, b) = pair(&w, true);
    ends(&w, &asker, &format!("ASK ITEM: #{b} | Which file holds it?"));
    ends(&w, &answerer, &format!("REPLY ITEM: #{a} | send.rs."));
    ends(&w, &asker, &format!("ASK ITEM: #{b} | And its test?"));
    ends(&w, &answerer, &format!("REPLY ITEM: #{a} | send_tests.rs. | done"));
    let rounds: Vec<(Value, Value)> = peer_bands(&w, &project).into_iter().filter(|x| x["item"] == a).map(|x| (x["round"].clone(), x["state"].clone())).collect();
    assert_eq!(rounds, vec![(json!(1), json!("closed")), (json!(2), json!("done"))], "no earlier round stays open for the tick");
}
