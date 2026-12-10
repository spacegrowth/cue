//! The lead's notes and answers to a session waiting on a permission prompt (#1582): held in Cue and delivered once the
//! prompt is answered, never typed into the prompt; the same note can be sent again when one didn't go; and the lead
//! passes your Allow on to the prompt only with your yes quoted from the message it answers.

use super::desk::{desk, ends, holder, item, new_lead, sent_to};
use super::desk_unstick::you_write;
use crate::hosted::{Ask, AskKind, HostedEvent};
use crate::testing::World;
use serde_json::{json, Value};

/// Item `title` routed by lead `l` to holder `h` (cue-teams), which took it and is at work on it: its id.
fn at_work(w: &World, h: &str, l: &str, project: &str, title: &str) -> String {
    ends(w, l, &format!("ITEM: {title}\nROUTE: #new -> cue-teams | why: it knows"));
    let id = item(&desk(w, project), title)["id"].as_str().unwrap().to_string();
    w.advance(1000);
    w.hosted_says(h, HostedEvent::Taken { text: format!("Desk item #{id}: {title}") });
    w.settle();
    id
}

/// Holder `h` asks `kind` about `tool` with `input` and waits on it: its card.
fn asks(w: &World, h: &str, kind: AskKind, tool: &str, input: Value) -> String {
    w.hosted_says(h, HostedEvent::Ask(Ask {
        request_id: "p1".into(), kind, tool_name: tool.into(), input,
        suggestions: json!([]), agent_id: String::new(), tool_use_id: "t1".into(), server: String::new(), message: String::new(), form: Value::Null,
    }));
    w.settle();
    w.snapshot().cards_of(h).iter().find(|c| c["kind"] != "done").and_then(|c| c["id"].as_str()).expect("its card is open").to_string()
}

/// Holder `h` waits on leave to run `command`: its card.
fn permission(w: &World, h: &str, command: &str) -> String {
    asks(w, h, AskKind::Permission, "Bash", json!({"command": command}))
}

/// Lead `l` writes `text` as a new turn's end, a moment later.
fn lead_says(w: &World, l: &str, text: &str) {
    w.advance(1000);
    w.hosted_says(l, HostedEvent::TurnStarted);
    ends(w, l, text);
    w.settle();
}

/// How the lead's latest step on item `id` went, as its page shows it (steps come newest first).
fn went(w: &World, project: &str, id: &str) -> String {
    let d = desk(w, project);
    let last = d["decisions"].as_array().unwrap().iter().find(|d| d["item_id"] == id && d["delivery"].is_object()).cloned().unwrap_or_default();
    last["delivery"]["went"].as_str().unwrap_or_default().to_string()
}

/// The lead's note to a holder at a permission prompt is held, not typed into the prompt nor failed, and goes the
/// moment its turn ends after the prompt is answered.
#[test]
fn a_note_to_a_holder_at_a_permission_prompt_is_held_and_goes_once_answered() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    let id = at_work(&w, &h, &l, &project, "Header");
    let card = permission(&w, &h, "npm run build");
    let before = sent_to(&w, &h).len();
    lead_says(&w, &l, &format!("NOTE: #{id} | use the top bar"));
    assert_eq!(sent_to(&w, &h).len(), before, "nothing reaches it while the prompt is up");
    assert_eq!(went(&w, &project, &id), "kept", "held in Cue, not failed");
    // Sent again in the same wait: it's on its way already.
    lead_says(&w, &l, &format!("NOTE: #{id} | use the top bar"));
    w.answer(&card, json!({"behavior": "allow"}));
    w.settle();
    ends(&w, &h, "Built.");
    let after: Vec<String> = sent_to(&w, &h)[before..].to_vec();
    assert_eq!(after.iter().filter(|t| t.contains("use the top bar")).count(), 1, "goes once its turn ends: {after:?}");
}

/// A note that didn't go (its holder asks you a question) isn't taken as sent: written again once the question is
/// answered, it goes; and what its holder asked isn't cleared by a note that never arrived.
#[test]
fn a_note_that_did_not_go_can_be_sent_again() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    let id = at_work(&w, &h, &l, &project, "Header");
    let card = asks(&w, &h, AskKind::Question, "AskUserQuestion", json!({"questions": [{"question": "Top or bottom?", "options": [{"label": "Top"}, {"label": "Bottom"}]}]}));
    lead_says(&w, &l, &format!("NOTE: #{id} | stick it to the top"));
    assert!(went(&w, &project, &id).starts_with("failed"), "{}", went(&w, &project, &id));
    w.answer(&card, json!({"behavior": "allow", "answers": {"Top or bottom?": "Top"}}));
    w.hosted_says(&h, HostedEvent::Said { text: "Top it is.".into(), agent: None });
    w.settle();
    let before = sent_to(&w, &h).len();
    lead_says(&w, &l, &format!("It's answered now, so again:\nNOTE: #{id} | stick it to the top"));    assert_eq!(went(&w, &project, &id), "kept", "not refused as already sent: held for its turn's end (it's at work again)");
    ends(&w, &h, "Moved it.");
    let after: Vec<String> = sent_to(&w, &h)[before..].to_vec();
    assert!(after.iter().any(|t| t.contains("stick it to the top")), "{after:?}");
}

/// A note held for its holder's turn's end hasn't reached it: what the holder asked you stays open till it does.
#[test]
fn a_held_note_leaves_its_holders_question_open() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    let id = at_work(&w, &h, &l, &project, "Header");
    ends(&w, &h, "Built B. Should the grip show on hover only?");
    assert!(item(&desk(&w, &project), "Header")["asks"].is_array(), "its holder asks you: {}", item(&desk(&w, &project), "Header"));
    w.hosted_says(&h, HostedEvent::TurnStarted);
    permission(&w, &h, "npm run build");
    lead_says(&w, &l, &format!("NOTE: #{id} | top"));
    assert_eq!(went(&w, &project, &id), "kept");
    assert!(item(&desk(&w, &project), "Header")["asks"].is_array(), "not answered till the note arrives");
}

/// Your Allow, passed on by the lead: an ANSWER quoting your yes from the message it answers answers the prompt;
/// one without your words, or a quote you never wrote, leaves it open. The lead never allows one on its own.
#[test]
fn the_lead_passes_your_quoted_allow_to_a_permission_prompt() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    let id = at_work(&w, &h, &l, &project, "Header");
    let card = permission(&w, &h, "npm run build");
    let open = |w: &World| w.snapshot().cards_of(&h).iter().any(|c| c["id"] == card.as_str());

    lead_says(&w, &l, &format!("ANSWER: #{id} | it's safe, go ahead"));
    assert!(open(&w), "the lead's own judgment allows nothing");

    you_write(&w, &project, &l, "yes allow the build");
    lead_says(&w, &l, &format!("ANSWER: #{id} | the user said “allow it now”"));
    assert!(open(&w), "a quote that isn't in your message allows nothing");

    you_write(&w, &project, &l, "yes allow the build");
    lead_says(&w, &l, &format!("NOTE: #{id} | the user said “yes allow the build”"));
    assert!(open(&w), "a NOTE doesn't answer the prompt");

    you_write(&w, &project, &l, "yes allow the build");
    lead_says(&w, &l, &format!("ANSWER: #{id} | the user said “yes allow the build”"));
    assert!(!open(&w), "your quoted yes answered it");
}

/// Its quoted words must say yes: "don't allow it" quoted lets nothing through.
#[test]
fn a_quoted_no_leaves_the_prompt_open() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    let id = at_work(&w, &h, &l, &project, "Header");
    let card = permission(&w, &h, "npm run build");
    you_write(&w, &project, &l, "no, don't allow the build");
    lead_says(&w, &l, &format!("ANSWER: #{id} | the user said “don't allow the build”"));
    assert!(w.snapshot().cards_of(&h).iter().any(|c| c["id"] == card.as_str()));
}

/// Cue's notice of a holder stuck on a permission prompt suggests asking you Allow / Deny, and says a NOTE waits.
#[test]
fn the_stuck_notice_suggests_asking_allow_or_deny() {
    let words = crate::desk::hub::stall::stuck::prompt_words_for("12", "Header", "cue-teams", "npm run build", 6 * 60_000);
    assert!(words.contains("ASK: #12 | Allow cue-teams to run that? | choices: Allow / Deny"), "{words}");
    assert!(words.contains("ANSWER: #12"), "{words}");
    assert!(!words.contains("NOTE: #12 | …"), "a NOTE can't get through while the prompt is up: {words}");
}
