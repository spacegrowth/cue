//! The Desk lead decides the Desk's settings itself (#1747): a LANDS: line is saved at once, no Yes / No card, shown
//! once as a Settings row in its chat with Undo putting back the old value. The private-words check and Looks right /
//! Send back stay yours; Ask me before asking less goes only on your own words (#2097, desk_asks_less.rs).

use super::desk::{desk, sent_to};
use super::desk_asked::to_check;
use super::desk_commit::{ends, item};
use crate::testing::World;
use serde_json::{json, Value};

/// The id of the change the lead saved at once, from Cue's "Done: …" to it.
fn done_id(w: &World, lead: &str, words: &str) -> String {
    let said = sent_to(w, lead).into_iter().rev().find(|t| t.starts_with(&format!("Done: {words}"))).unwrap_or_else(|| panic!("not done: {words}: {:?}", sent_to(w, lead)));
    said.split("(change ").nth(1).and_then(|r| r.split(')').next()).unwrap().to_string()
}

/// Desk `project`'s Settings row with key `key`, as the window draws the chat's Settings rows from.
fn row(w: &World, project: &str, key: &str) -> Value {
    desk(w, project)["card"]["rows"].as_array().unwrap().iter().find(|r| r["key"] == key).cloned().unwrap_or(Value::Null)
}

fn lands_cards(w: &World, lead: &str) -> Vec<Value> {
    w.snapshot().cards_of(lead).into_iter().filter(|c| !c["tool_input"]["desk_lands"].is_null()).cloned().collect()
}

#[test]
fn a_leads_change_is_saved_at_once_as_a_settings_row_and_undo_puts_back_the_old_value() {
    let w = World::new();
    crate::logs::repos::known_now(&w.home().to_string_lossy());
    let (_h, project) = super::desk::holder(&w);
    let l = super::desk::new_lead(&w, &project);
    let limit = |w: &World| crate::desk::lands::limits::QUEUE_WAIT.in_config(&crate::config::load(), &project);
    assert_eq!(limit(&w), 20);

    // A limit, which the settings card has no row of its own for: saved at once, a Settings row of its own.
    ends(&w, &l, "Raising it.\nLANDS: limit queue wait -> 40 | why: items wait longer for busy sessions here");
    assert!(lands_cards(&w, &l).is_empty(), "nothing asked: {:?}", lands_cards(&w, &l));
    assert_eq!(limit(&w), 40);
    let id = done_id(&w, &l, "a queued item waits → 40 minutes");
    let r = row(&w, &project, "x:limit queue wait min");
    assert_eq!((r["k"].as_str(), r["v"].as_str(), r["how"].as_str(), r["said"].as_str()), (Some("A queued item waits"), Some("40 minutes"), Some("said"), Some(id.as_str())), "{r}");
    assert!(desk(&w, &project)["lands_undo"].as_array().unwrap().contains(&json!(id)), "its Undo offered");
    // Undo: the old value back, the lead told.
    w.hub().desk_lands_undo(&project, &id).unwrap();
    w.settle();
    assert_eq!(limit(&w), 20, "back as it was");
    assert!(sent_to(&w, &l).iter().any(|t| t.starts_with("The user undid: a queued item waits → 40 minutes")));
    assert!(row(&w, &project, "x:limit queue wait min")["said"].is_null(), "no Undo once undone");

    // Set again, its row says what it was.
    ends(&w, &l, "LANDS: limit A queued item waits -> 30 | why: in between");
    ends(&w, &l, "LANDS: limit queue wait -> 45 | why: longer still");
    let r = row(&w, &project, "x:limit queue wait min");
    assert_eq!((r["was"].as_str(), r["v"].as_str()), (Some("30 minutes"), Some("45 minutes")), "{r}");

    // Out of range: refused, nothing saved.
    ends(&w, &l, "LANDS: limit queue wait -> 999 | why: x");
    assert_eq!(limit(&w), 45);
    assert!(sent_to(&w, &l).iter().any(|t| t.starts_with("Not asked: LANDS: limit queue wait -> 999") && t.contains("1 to 240")), "{:?}", sent_to(&w, &l));
}

/// A Pi or Codex lead (#1747): told it decides the settings itself, and its LANDS: lines saved at once with Undo, as
/// a Claude Code lead's are; Ask me before still refuses it.
#[test]
fn a_pi_or_codex_leads_change_is_saved_at_once_with_undo_too() {
    use crate::hosted::{Agent, HostedEvent};
    for agent in [Agent::Pi, Agent::Codex] {
        let w = World::new();
        let r = crate::ipc::desk_start_with_agent(w.hub(), &w.home().to_string_lossy(), true, Some("Desk"), agent).unwrap();
        let (project, l) = (r["id"].as_str().unwrap().to_string(), r["sid"].as_str().unwrap().to_string());
        assert_eq!(w.hosted.launched().last().unwrap().agent, agent);
        let first = sent_to(&w, &l).into_iter().next_back().unwrap_or_default();
        assert!(first.contains("You decide the Desk's settings yourself") && first.contains("Claude Code, Pi or Codex"), "{agent:?}: its rules don't say it decides the settings itself");
        w.hosted_says(&l, HostedEvent::Taken { text: first });
        ends(&w, &l, "I run the Desk now.");
        let set = |w: &World| desk(w, &project)["lands"]["set"].clone();
        let push = set(&w)["push"].clone();
        assert_eq!(push, "ask", "{agent:?}: a new Desk asks before a push");
        ends(&w, &l, "LANDS: at once -> 2 | why: more room\nLANDS: push -> never | why: nothing goes to GitHub here");
        assert!(lands_cards(&w, &l).is_empty(), "{agent:?}: asked: {:?}", lands_cards(&w, &l));
        assert_eq!((set(&w)["at_once"].clone(), set(&w)["push"].clone()), (json!(2), json!("never")), "{agent:?}");
        // Each its own Undo: the push put back, the other change kept.
        w.hub().desk_lands_undo(&project, &done_id(&w, &l, "send it to GitHub → ")).unwrap();
        assert_eq!((set(&w)["at_once"].clone(), set(&w)["push"].clone()), (json!(2), push), "{agent:?}");
        let asks = desk(&w, &project)["ask_before"]["project"].as_str().unwrap().to_string();
        w.hub().ask_before_set(&asks, Some(&["main".into(), "data".into()])).unwrap();
        ends(&w, &l, "LANDS: ask me before -> nothing | why: faster");
        assert!(sent_to(&w, &l).iter().any(|t| t.starts_with("Not asked: LANDS: ask me before") && t.contains("never on your judgment")), "{agent:?}: {:?}", sent_to(&w, &l));
    }
}

#[test]
fn ask_me_before_and_the_private_words_check_stay_yours_and_refuse_the_lead() {
    let w = World::new();
    crate::logs::repos::known_now(&w.home().to_string_lossy());
    let (_h, project) = super::desk::holder(&w);
    let l = super::desk::new_lead(&w, &project);
    let push = |w: &World| desk(w, &project)["lands"]["set"]["push"].clone();
    let kinds = || crate::desk::one_way::kinds(&project);
    w.hub().ask_before_set(&project, Some(&["main".into(), "release".into(), "data".into()])).unwrap();
    let before = kinds();
    // Ask me before, by any of its names, asking less on the lead's own judgment (#2097): refused.
    for line in ["LANDS: ask me before -> nothing | why: faster", "LANDS: release -> never ask | why: faster", "LANDS: asks you first -> never | why: faster"] {
        ends(&w, &l, line);
        assert!(sent_to(&w, &l).iter().any(|t| t.starts_with(&format!("Not asked: {}", line.split(" | ").next().unwrap())) && (t.contains("never on your judgment") || t.contains("only when the user's own words ask for it"))), "{line}: {:?}", sent_to(&w, &l));
    }
    assert_eq!(kinds(), before, "Ask me before unchanged");
    // A push to main that stops asking: only on the user's own words.
    ends(&w, &l, "LANDS: push -> after | why: faster");
    assert_eq!(push(&w), "ask");
    assert!(sent_to(&w, &l).iter().any(|t| t.starts_with("Not asked: LANDS: push -> after") && t.contains("never on your judgment")));
    // The private-words check.
    ends(&w, &l, "LANDS: private words check -> off | why: it's slow");
    assert!(sent_to(&w, &l).iter().any(|t| t.starts_with("Not asked: LANDS: private words check -> off") && t.contains("private-words check is only the user's")), "{:?}", sent_to(&w, &l));
    assert!(lands_cards(&w, &l).is_empty());
    // Looks right named as a setting: refused the same way.
    ends(&w, &l, "LANDS: looks right -> by lead | why: faster");
    assert!(sent_to(&w, &l).iter().any(|t| t.starts_with("Not asked: LANDS: looks right -> by lead") && t.contains("only the user's")), "{:?}", sent_to(&w, &l));
}

/// #1770: the lead's reply to Cue's "Done: … saved at once" (or "The user undid") is no question for you: no card says
/// it waits on you. A reply to your own message still says it's your turn.
#[test]
fn a_leads_note_of_a_change_saved_at_once_puts_up_no_card() {
    let w = World::new();
    crate::logs::repos::known_now(&w.home().to_string_lossy());
    let (_h, project) = super::desk::holder(&w);
    let l = super::desk::new_lead(&w, &project);
    let waiting = |w: &World| -> Vec<Value> { w.snapshot().cards_of(&l).into_iter().filter(|c| c["kind"] == "waiting").cloned().collect() };
    let clear = |w: &World| w.hub().write(|st| st.items.retain(|i| !(i.kind == "waiting" && i.origin.session_id == l)));
    // A turn on the last message sent it: started, and that message taken, as its hosted session says.
    let turn_on_last = |w: &World| {
        let last = w.hosted.sent().into_iter().rev().find(|(sid, _)| *sid == l).map(|(_, t)| t).expect("a message sent it");
        w.hosted_says(&l, crate::hosted::HostedEvent::TurnStarted);
        w.hosted_says(&l, crate::hosted::HostedEvent::Taken { text: last });
        w.settle();
    };
    clear(&w);
    // Its change, saved at once; Cue tells it so, and its turn on only that ends with no card.
    ends(&w, &l, "Raising it.\nLANDS: at once -> 2 | why: more work waits");
    clear(&w);
    let id = done_id(&w, &l, "items at once → 2");
    turn_on_last(&w);
    ends(&w, &l, "Noted.");
    assert!(waiting(&w).is_empty(), "its note of Cue's Done: is a card for you: {:?}", waiting(&w));
    assert_eq!(w.snapshot().session(&l)["state"], "waiting", "back at its prompt");
    // A message of yours: its reply is your turn, a card.
    crate::ipc::desk_send_with(w.hub(), &project, "Thanks, and what's next?").unwrap();
    w.settle();
    turn_on_last(&w);
    ends(&w, &l, "Next is the header.");
    let card = waiting(&w);
    assert!(card.len() == 1 && card[0]["message"] == "Next is the header.", "its reply to you isn't your turn: {card:?}");
    // You undo its change: its note of that puts up no card either (the one before went as its turn began).
    w.hub().desk_lands_undo(&project, &id).unwrap();
    w.settle();
    turn_on_last(&w);
    ends(&w, &l, "Noted, back to one.");
    assert!(waiting(&w).is_empty(), "its note of your Undo is a card for you: {:?}", waiting(&w));
    assert_eq!(w.snapshot().session(&l)["state"], "waiting", "back at its prompt");
    // Its reply to a Done: that asks you something is your turn all the same: a card.
    ends(&w, &l, "Raising it again.\nLANDS: at once -> 3 | why: more work waits");
    clear(&w);
    done_id(&w, &l, "items at once → 3");
    turn_on_last(&w);
    ends(&w, &l, "Saved. Should I turn on the deploy too?");
    let card = waiting(&w);
    assert!(card.len() == 1 && card[0]["message"] == "Saved. Should I turn on the deploy too?", "its question to you has no card: {card:?}");
}

#[test]
fn looks_right_and_send_back_stay_yours() {
    let w = World::new();
    let (_, project, id, _) = to_check(&w);
    let l = desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    // The lead's own Looks right, with no word of yours: refused, the item stays with you to check.
    ends(&w, &l, &format!("LOOKS RIGHT: #{id} | why: its check passed"));
    w.advance(1000);
    w.settle();
    assert_eq!(item(&w, &project, "Header jumps")["state"], "to_check");
    assert!(sent_to(&w, &l).iter().any(|t| t.contains(&format!("#{id} not closed: it's with the user to check, and only they close it"))), "{:?}", sent_to(&w, &l));
    // Nor a send back to a fresh session without your asking.
    ends(&w, &l, &format!("ROUTE: #{id} -> new | why: a fresh start"));
    w.settle();
    assert_eq!(item(&w, &project, "Header jumps")["state"], "to_check", "still yours to check");
}
