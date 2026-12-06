//! Every line the Desk lead writes is carried out, or answered with why not and what works instead (#1397,
//! desk/hub/turn/said.rs `lead_said`): one rule for every line, and "#new" meaning the reply's last ITEM in all of them.

use super::desk::{desk, ends, holder, item, new_lead, sent_to};
use crate::hosted::{Ask, AskKind, HostedEvent};
use crate::testing::World;
use serde_json::{json, Value};

/// Item `title` routed by lead `l` to holder `h` (cue-teams), which took it: its id.
fn at_work(w: &World, h: &str, l: &str, project: &str, title: &str) -> String {
    ends(w, l, &format!("ITEM: {title}\nROUTE: #new -> cue-teams | why: it knows"));
    let id = item(&desk(w, project), title)["id"].as_str().unwrap().to_string();
    w.advance(1000);
    w.hosted_says(h, HostedEvent::Taken { text: format!("Desk item #{id}: {title}") });
    w.settle();
    id
}

/// Holder `h` shows a question card (AskUserQuestion) and waits on your answer.
fn asks_card(w: &World, h: &str) {
    w.hosted_says(h, HostedEvent::Ask(Ask {
        request_id: "q1".into(), kind: AskKind::Question, tool_name: "AskUserQuestion".into(),
        input: json!({ "questions": [{ "question": "Which side should it stick to?", "options": [{ "label": "Top" }, { "label": "Bottom" }] }] }),
        suggestions: json!([]), agent_id: String::new(), tool_use_id: "t1".into(), server: String::new(), message: String::new(), form: Value::Null,
    }));
    w.settle();
}

/// Lead `l` writes `text` as its turn's end: what Cue told it back since (each message).
fn says(w: &World, l: &str, text: &str) -> String {
    let before = sent_to(w, l).len();
    w.advance(1000);
    ends(w, l, text);
    w.settle();
    sent_to(w, l)[before..].join("\n---\n")
}

/// The cause of the route that did nothing (#1397): its holder was waiting on your answer to a question it asked, so
/// the route back to it was taken (no answer: a route made isn't answered) and its message to the holder failed
/// ("it's asking you something first"), with only the item's step saying so. Now the lead is told at once, and the
/// item is left as it was.
#[test]
fn a_route_to_a_holder_waiting_on_a_question_is_answered_with_why() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    let id = at_work(&w, &h, &l, &project, "Header");
    asks_card(&w, &h);
    let to_holder = sent_to(&w, &h).len();
    let told = says(&w, &l, &format!("ROUTE: #{id} -> cue-teams | why: stick it to the top"));
    assert!(told.contains(&format!("Refused: #{id} is already with cue-teams")) && told.contains("Which side should it stick to?") && told.contains("ROUTE: #") && told.contains("-> new"), "{told}");
    assert_eq!(sent_to(&w, &h).len(), to_holder, "nothing sent to a session that can't take it");
    assert_eq!(item(&desk(&w, &project), "Header")["after_why"], "it knows", "the item as it was");
    // A NOTE to it can't reach it either: the lead hears that its message didn't go, and why.
    let told = says(&w, &l, &format!("NOTE: #{id} | stick it to the top"));
    assert!(told.contains("Not delivered") && told.contains("waiting on the user's answer"), "{told}");
}

/// A route that would reopen an item to check, refused (the same route its holder was given before): told in the same
/// turn, not only in the lead's next Desk block.
#[test]
fn a_refused_reopen_is_answered_at_once() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    let id = at_work(&w, &h, &l, &project, "Header");
    w.advance(1000);
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    assert_eq!(item(&desk(&w, &project), "Header")["state"], "to_check");
    let told = says(&w, &l, &format!("ROUTE: #{id} -> cue-teams | why: it knows"));
    assert!(told.contains(&format!("Refused: Cue didn't reopen #{id}")) && told.contains("give a new why"), "{told}");
    assert_eq!(item(&desk(&w, &project), "Header")["state"], "to_check", "as it was");
}

/// PAUSE on a Desk paused already, RESUME on one that isn't: nothing to do, and the lead is told so.
#[test]
fn a_pause_or_resume_with_nothing_to_do_is_answered() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    let told = says(&w, &l, "RESUME: why: carry on");
    assert!(told.contains("RESUME") && told.contains("isn't paused"), "{told}");
    says(&w, &l, "PAUSE: why: main is shut");
    let told = says(&w, &l, "PAUSE: why: still shut");
    assert!(told.contains("PAUSE") && told.contains("paused already"), "{told}");
}

/// Each line refused, answered in the same turn with why and what works instead; LAND FIRST on an item still at work
/// marks it to land next; and #new is the reply's last ITEM in every line, refused the same way in all of them when
/// there's none.
#[test]
fn every_lead_line_is_done_or_answered() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    let a = at_work(&w, &h, &l, &project, "Header");
    let b = w.hub().desk_add(&project, "bug", "Footer", "", None).unwrap().id;
    w.settle();

    // Refused lines, each answered with its reason and what works instead.
    let cases: Vec<(String, Vec<String>)> = vec![
        (format!("MERGE: #{a} into #{b} | why: same ask"), vec![format!("#{a} not merged"), "has begun it already".into(), format!("route #{b} to cue-teams"), format!("ROUTE: #{b} -> cue-teams")]),
        (format!("MERGE: #{b} into #{b} | why: same"), vec![format!("#{b} not merged: it's the same item")]),
        ("TITLE: #999 | Short".into(), vec!["Refused: TITLE #999: this Desk has no item #999".into()]),
        ("CONTEXT: nobody-here -> keep | why: warm".into(), vec!["Refused: CONTEXT: nobody-here -> keep".into()]),
        ("CONTEXT: me -> clear | why: tidy".into(), vec!["Refused: CONTEXT: me -> clear".into(), "keep is the only thing".into()]),
        ("LAND FIRST: #999 | why: main is shut".into(), vec!["#999 not moved up".into()]),
        ("ROUTE: #999 -> cue-teams | why: x".into(), vec!["Refused: #999 isn't an open item".into()]),
        ("SHOW: #999".into(), vec!["Refused: SHOW #999".into()]),
        // A line Cue can't read at all: told so, never silently nothing.
        (format!("SPLIT: #{b}"), vec![format!("Couldn't read this line, so it did nothing: SPLIT: #{b}")]),
    ];
    for (line, want) in &cases {
        let told = says(&w, &l, line);
        for words in want {
            assert!(told.contains(words.as_str()), "{line}: wants {words:?} in what the lead was told: {told}");
        }
    }

    // LAND FIRST on an item still being worked on: marked to land next once it finishes, and it says so.
    let told = says(&w, &l, &format!("LAND FIRST: #{a} | why: it reopens main"));
    assert!(!told.contains("not moved up"), "{told}");
    let it = item(&desk(&w, &project), "Header").clone();
    assert!(it["land_next"].as_u64().unwrap_or(0) > 0, "marked: {it}");
    let block = w.hub().read(|st| crate::desk::hub::lead::run::item_in_full(st, &project, &a)).unwrap_or_default();
    assert!(block.contains("lands next when it finishes"), "the lead's Desk block says so: {block}");
    // Its DONE: it's first in the landing line as its finish begins, the mark gone. Read as the DONE is (with no
    // repository here, its finish is over at once), its turn on it over.
    ends(&w, &h, "Looking at it.");
    let now = crate::clock::now_ms();
    let (first, mark) = w.hub().write(|st| {
        let mut fx = crate::desk::hub::core::desk::Effects::default();
        crate::desk::hub::turn::heard::holder_said(st, &h, &format!("Fixed.\nDONE: #{a}"), false, now, &mut fx);
        st.desk.item(&a).map(|i| (i.finish.as_ref().map_or(0, |f| f.first), i.land_next)).unwrap_or_default()
    });
    assert!(first > 0 && mark == 0, "moved up as its finish began: first {first}, mark {mark}");

    // #new with no ITEM line before it: the same answer for every line that names an item.
    for line in ["ROUTE: #new -> cue-teams | why: x", "NOTE: #new | x", "TITLE: #new | x", "SEE: #new | x | done when: y", "SPLIT: #new | A | B",
        "CUT: #new -> #1 | why: x", "MERGE: #new into #1 | why: x", "PARK: #new | why: x", "LAND FIRST: #new | why: x", "DONE: #new", "SHOW: #new",
        "UNHOLD: #new", "MOVE: #new -> Other", "ANSWER: #new | x", "PASS: #new | x"] {
        let word = line.split(':').next().unwrap();
        let told = says(&w, &l, line);
        assert!(told.contains(&format!("Refused: {word} #new has no ITEM line before it in this reply")), "{line}: {told}");
    }

    // #new after an ITEM line: that item, in a NOTE as in a ROUTE. The note waits for whoever takes it.
    says(&w, &l, "ITEM: bug | Menu\nSEE: #new | the menu opens | done when: it opens\nNOTE: #new | use the blue from the header");
    let menu = item(&desk(&w, &project), "Menu").clone();
    assert_eq!(menu["see"], "the menu opens", "{menu}");
    let id = menu["id"].as_str().unwrap().to_string();
    let kept = w.hub().read(|st| st.desk.item(&id).map(|i| i.notes_waiting.len()).unwrap_or(0));
    assert_eq!(kept, 1, "kept for whoever takes it");
    let told = says(&w, &l, &format!("ROUTE: #{id} -> new | why: fresh"));
    assert!(!told.contains("Refused"), "{told}");
    let started = w.hub().read(|st| st.desk.item(&id).and_then(|i| i.holder.clone()).map(|h| h.sid)).expect("a new session holds it");
    assert!(sent_to(&w, &started).iter().any(|t| t.contains("use the blue from the header")), "the note reached it: {:?}", sent_to(&w, &started));
}
