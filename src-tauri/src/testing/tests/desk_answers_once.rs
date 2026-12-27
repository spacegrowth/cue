//! No pile of Desk activity in your chat (#2027, with the answers that come back): one answer per question, so once
//! the lead has answered it in words, later news from the same holder or crew member is Activity's; a reply that is
//! only Desk lines doesn't close it; work filed while answering keeps its own news in Activity; a message of Cue's
//! holding a tagged answer and routine notices puts only the lead's answer in the chat; and a busy day ends with your
//! questions and their answers alone.

use super::desk::{desk, ends, sent_to};
use super::desk_answers_crew::{says, stamp_of, takes, takes_new, yours};
use super::desk_unstick::you_write;
use super::hosted::turn_ends;
use crate::testing::World;
use serde_json::{json, Value};

/// An item at work with its holder and the Desk's lead: (project, lead, item, holder).
fn at_work(w: &World) -> (String, String, String, String) {
    let (_, project, id, h) = super::desk_commit::routed_with(w, |_, _, _| {}, |_, _, _| {});
    let l = desk(w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    (project, l, id, h)
}

/// Lead `lead`'s crew member `name`, started and at work: its session.
fn member(w: &World, lead: &str, name: &str) -> String {
    let team = w.snapshot().session(lead)["team"].as_array().cloned().unwrap_or_default();
    let m = team.into_iter().rev().find(|t| t["name"] == name).unwrap_or_else(|| panic!("no member {name}"))["session"].as_str().unwrap().to_string();
    w.turn_starts(&m);
    w.settle();
    m
}

/// A routine notice of Cue's to lead `l` of `project` (a new item filed by someone else), taken, and the lead's
/// `reply` to it.
fn notice(w: &World, project: &str, l: &str, title: &str, reply: &str) {
    let from = sent_to(w, l).len();
    w.hub().desk_add(project, "feature", title, "it's there", None).unwrap();
    w.advance(1000);
    w.settle();
    takes_new(w, l, from, title);
    ends(w, l, reply);
}

/// What the lead's chat shows as rows (docs/chat-rule.md): your own messages, and the lead's replies the hub stamped as
/// answering you that say something once their Desk lines are out (one of only Desk lines is a quiet line, no row).
fn chat_rows(w: &World, l: &str) -> Vec<String> {
    let thread = w.snapshot().session(l)["thread"].as_array().cloned().unwrap_or_default();
    let words = |t: &str| t.lines().filter(|x| !crate::desk::hub::turn::heard::desk_line_start(x) && !x.trim_start().starts_with("CREW")).collect::<Vec<_>>().join("\n").trim().to_string();
    thread.iter().filter_map(|e: &Value| {
        let text = e["text"].as_str().unwrap_or_default();
        if e["role"] == "you" && e["cue"] != true && e["decision"] != true {
            Some(format!("you: {}", crate::desk::without_block(text).trim()))
        } else if e["role"] == "agent" && e["answers"] == "you" && !words(text).is_empty() {
            Some(format!("lead: {}", words(text)))
        } else {
            None
        }
    }).collect()
}

#[test]
fn once_the_lead_answered_in_words_later_news_from_another_check_is_activitys() {
    let w = World::new();
    let (project, l, id, h) = at_work(&w);
    you_write(&w, &project, &l, "Did you change both files?");
    assert_eq!(says(&w, &l, &format!("Checking two ways.\nNOTE: #{id} | did you change both files?\nCREW: look | Did #{id} change a.txt and b.txt?")), json!("you"));
    let m = member(&w, &l, "look");
    takes(&w, &h, "did you change both files?");
    ends(&w, &h, &format!("TO LEAD: #{id} | yes, a.txt and b.txt"));
    takes(&w, &l, "yes, a.txt and b.txt");
    assert_eq!(says(&w, &l, "Yes: both files."), json!("you"), "the answer");
    // The crew member's report on the same question, after it was answered: Activity's.
    turn_ends(&w, &m, "Both changed.");
    takes(&w, &l, "Your crew member look finished");
    assert_eq!(says(&w, &l, "The crew agrees."), json!("cue"), "answered already: Activity's");
}

#[test]
fn a_reply_of_only_desk_lines_leaves_the_question_open() {
    let w = World::new();
    let (project, l, id, h) = at_work(&w);
    you_write(&w, &project, &l, "Did you change both files?");
    assert_eq!(says(&w, &l, "CREW: look | Which files did the header item change?"), json!("you"));
    let m = member(&w, &l, "look");
    turn_ends(&w, &m, "I can't tell from here.");
    takes(&w, &l, "Your crew member look finished");
    // Only a Desk line again: still checking, the question stays open.
    assert_eq!(says(&w, &l, &format!("NOTE: #{id} | did you change both files?")), json!("you"));
    takes(&w, &h, "did you change both files?");
    ends(&w, &h, &format!("TO LEAD: #{id} | yes, a.txt and b.txt"));
    takes(&w, &l, "yes, a.txt and b.txt");
    assert_eq!(says(&w, &l, "Yes: both files."), json!("you"));
}

#[test]
fn an_item_filed_while_answering_keeps_its_finishing_and_stopping_in_activity() {
    let w = World::new();
    let (project, l, _, _) = at_work(&w);
    you_write(&w, &project, &l, "File a bug: the logo is blurry");
    assert_eq!(says(&w, &l, "Filed and started.\nITEM: bug | Blurry logo | done when: it's sharp\nROUTE: #new -> new | why: a fresh look"), json!("you"));
    w.advance(1000);
    w.settle();
    let it = desk(&w, &project)["items"].as_array().unwrap().iter().find(|i| i["title"] == "Blurry logo").cloned().unwrap();
    let (id, n) = (it["id"].as_str().unwrap().to_string(), it["holder"]["sid"].as_str().unwrap().to_string());
    takes(&w, &n, &format!("#{id}"));
    let from = sent_to(&w, &l).len();
    ends(&w, &n, &format!("Sharpened it.\nDONE: #{id}"));
    let told: Vec<String> = sent_to(&w, &l).into_iter().skip(from).collect();
    // Told of it now or in its next message: its answer to that is Activity's.
    if let Some(t) = told.into_iter().rev().find(|t| t.contains(&format!("#{id}"))) {
        w.advance(1000);
        w.hosted_says(&l, crate::hosted::HostedEvent::Taken { text: t });
        w.settle();
    } else {
        notice(&w, &project, &l, "Dark sidebar", "Noted.");
    }
    assert_eq!(says(&w, &l, "Good, the logo is ready to check."), json!("cue"), "its finishing is Activity's");
    assert_eq!(chat_rows(&w, &l).len(), 2, "your message and the lead's answer only: {:?}", chat_rows(&w, &l));
}

#[test]
fn a_message_holding_a_tagged_answer_and_notices_puts_only_the_leads_answer_in_your_chat() {
    let w = World::new();
    let (project, l, id, h) = at_work(&w);
    you_write(&w, &project, &l, "Did you change both files?");
    let q = yours(&w, &l, "Did you change both files?");
    assert_eq!(says(&w, &l, &format!("Let me ask.\nNOTE: #{id} | did you change both files?")), json!("you"));
    takes(&w, &h, "did you change both files?");
    // The lead at work as the answer and a notice come: both kept, and given to it as one message.
    w.turn_starts(&l);
    w.settle();
    ends(&w, &h, &format!("TO LEAD: #{id} | yes, a.txt and b.txt"));
    w.hub().desk_add(&project, "feature", "Dark sidebar", "it's there", None).unwrap();
    w.advance(1000);
    w.settle();
    ends(&w, &l, "Busy.");
    takes(&w, &l, "yes, a.txt and b.txt");
    ends(&w, &l, "Yes: both files.");
    assert_eq!(stamp_of(&w, &l, "Yes: both files."), (json!("you"), vec![q]), "your question's answer, nothing else carried");
    let rows = chat_rows(&w, &l);
    assert!(!rows.iter().any(|r| r.contains("Dark sidebar") || r.contains("yes, a.txt and b.txt")), "no notice, no raw TO LEAD: {rows:?}");
}

#[test]
fn a_busy_day_leaves_only_your_three_questions_and_their_answers_in_your_chat() {
    let w = World::new();
    // Its chat keeps the whole day (a lead's thread keeps its last few exchanges by default).
    crate::config::set("context.keep", json!(50)).unwrap();
    let (project, l, id, h) = at_work(&w);
    notice(&w, &project, &l, "Dark sidebar", "Noted.");
    notice(&w, &project, &l, "Bigger logo", "Noted, routing later.");
    // Crew the lead started by itself.
    ends(&w, &l, "CREW: tidy | List the stale branches.");
    let tidy = member(&w, &l, "tidy");
    // Your first question, to the holder; a notice; your second, to the crew: two open at once.
    you_write(&w, &project, &l, "Did you change both files?");
    ends(&w, &l, &format!("Let me ask.\nNOTE: #{id} | did you change both files?"));
    notice(&w, &project, &l, "Round avatars", "Noted.");
    you_write(&w, &project, &l, "Which tests are slow?");
    ends(&w, &l, "Checking.\nCREW: slow | Which tests are slow?");
    let slow = member(&w, &l, "slow");
    turn_ends(&w, &tidy, "None stale.");
    takes(&w, &l, "Your crew member tidy finished");
    ends(&w, &l, "No stale branches.");
    takes(&w, &h, "did you change both files?");
    ends(&w, &h, &format!("TO LEAD: #{id} | yes, a.txt and b.txt"));
    takes(&w, &l, "yes, a.txt and b.txt");
    ends(&w, &l, "Yes: both files changed.");
    notice(&w, &project, &l, "Wider footer", "Noted.");
    turn_ends(&w, &slow, "The landing tests.");
    takes(&w, &l, "Your crew member slow finished");
    ends(&w, &l, "The landing tests are the slow ones.");
    // The holder finishes and writes more about the same item: news, Activity's.
    ends(&w, &h, &format!("TO LEAD: #{id} | also, the tests pass"));
    takes(&w, &l, "also, the tests pass");
    ends(&w, &l, "Good.");
    ends(&w, &h, &format!("Finished.\nDONE: #{id}"));
    notice(&w, &project, &l, "Quiet mode", "Noted.");
    // Your third, answered at once.
    you_write(&w, &project, &l, "Is the Desk paused?");
    ends(&w, &l, "No, it's running.");
    let rows = chat_rows(&w, &l);
    assert_eq!(rows, vec![
        "you: Did you change both files?".to_string(),
        "lead: Let me ask.".into(),
        "you: Which tests are slow?".into(),
        "lead: Checking.".into(),
        "lead: Yes: both files changed.".into(),
        "lead: The landing tests are the slow ones.".into(),
        "you: Is the Desk paused?".into(),
        "lead: No, it's running.".into(),
    ], "{rows:#?}");
}

#[test]
fn a_holder_that_exits_before_taking_the_question_still_answers_it_later() {
    let w = World::new();
    let (project, l, id, h) = at_work(&w);
    w.turn_starts(&h);
    w.settle();
    you_write(&w, &project, &l, "Did you change both files?");
    assert_eq!(says(&w, &l, &format!("Let me ask.\nNOTE: #{id} | did you change both files?")), json!("you"));
    let from = sent_to(&w, &l).len();
    w.hosted_says(&h, crate::hosted::HostedEvent::Exited { code: Some(1), during_turn: true, last_words: String::new() });
    w.settle();
    assert!(!sent_to(&w, &l).iter().skip(from).any(|t| t.contains("ended before it answered")), "it never took the question: it isn't lost");
    takes(&w, &h, "did you change both files?");
    ends(&w, &h, &format!("TO LEAD: #{id} | yes, a.txt and b.txt"));
    takes(&w, &l, "yes, a.txt and b.txt");
    assert_eq!(says(&w, &l, "Yes: both files."), json!("you"));
}

#[test]
fn a_hold_from_the_other_desk_is_no_answer_to_your_tell_desk() {
    let w = World::new();
    let start = |name: &str| {
        let r = crate::ipc::desk_start_named(w.hub(), &w.home().to_string_lossy(), true, Some(name)).unwrap();
        (r["id"].as_str().unwrap().to_string(), r["sid"].as_str().unwrap().to_string())
    };
    let (a, lead_a) = start("Feature A");
    let (_, lead_b) = start("Feature B");
    you_write(&w, &a, &lead_a, "Ask Feature B when it lands");
    assert_eq!(says(&w, &lead_a, "Asking.\nTELL DESK: Feature B | When do you land?"), json!("you"));
    takes(&w, &lead_b, "When do you land?");
    ends(&w, &lead_b, "ITEM: task | Move the files\nHOLD: #new | area: hub/x.rs | till: it lands | why: the move");
    takes(&w, &lead_a, "holds hub/x.rs");
    assert_eq!(says(&w, &lead_a, "Noted their hold."), json!("cue"), "a heads-up, not the answer");
    ends(&w, &lead_b, "TELL DESK: Feature A | in an hour");
    takes(&w, &lead_a, "in an hour");
    assert_eq!(says(&w, &lead_a, "Feature B lands in an hour."), json!("you"));
}

#[test]
fn a_crew_members_report_of_work_from_before_your_question_is_no_answer_to_it() {
    let w = World::new();
    let (desk_id, lead) = super::desk_answers_crew::pi_desk(&w);
    ends(&w, &lead, "CREW: look | List the stale branches.");
    let m = member(&w, &lead, "look");
    you_write(&w, &desk_id, &lead, "Which file holds the footer?");
    assert_eq!(says(&w, &lead, "Asking my crew.\nCREW TO: look | Which file holds the footer?"), json!("you"));
    turn_ends(&w, &m, "No stale branches.");
    takes(&w, &lead, "No stale branches.");
    assert_eq!(says(&w, &lead, "No stale branches."), json!("cue"), "the work from before");
    w.turn_starts(&m);
    w.settle();
    turn_ends(&w, &m, "footer.rs");
    takes(&w, &lead, "Its reply:\n\nfooter.rs");
    assert_eq!(says(&w, &lead, "The footer is in footer.rs."), json!("you"));
}

#[test]
fn a_crew_member_the_lead_stopped_leaves_no_day_late_notice() {
    let w = World::new();
    let (desk_id, lead) = super::desk_answers_crew::pi_desk(&w);
    you_write(&w, &desk_id, &lead, "Which tests are slow?");
    assert_eq!(says(&w, &lead, "Checking.\nCREW: slow | Which tests are slow?"), json!("you"));
    member(&w, &lead, "slow");
    ends(&w, &lead, "CREW STOP: slow");
    let from = sent_to(&w, &lead).len();
    w.hub().asked_overdue(crate::clock::now_ms() + crate::desk::hub::turn::for_you::NO_ANSWER_MS + 60_000);
    assert!(!sent_to(&w, &lead).iter().skip(from).any(|t| t.contains("No answer came")), "{:?}", sent_to(&w, &lead));
}
