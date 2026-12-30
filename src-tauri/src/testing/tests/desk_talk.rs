//! #2069: the Desk lead and your talk with a session. The cause: what you type to a session about its item goes
//! straight to it and the lead gets no copy (#276), so the lead's NOTE, ANSWER and ROUTE back were written without
//! knowing it. Now the lead's block shows your words to the session since its last turn; a line of the lead's to a
//! session you wrote to while it worked goes as ever and the lead is told straight after, with your words; nothing is
//! held, and the order messages reach a session in is the one it always was (your words first, the lead's after the
//! turn on them ends). The same for a session on another machine and with Away on (docs/desk-talk.md).

use super::desk::{desk, ends, sent_to, summary};
use super::desk_answers_crew::takes;
use super::desk_unstick::you_write;
use crate::testing::World;
use serde_json::json;

const MINE: &str = "Make it red, not blue.";

/// An item at work with its holder and the Desk's lead: (project, lead, item, holder).
fn at_work(w: &World) -> (String, String, String, String) {
    let (_, project, id, h) = super::desk_commit::routed_with(w, |_, _, _| {}, |_, _, _| {});
    let l = desk(w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    (project, l, id, h)
}

/// You write item `id`'s holder `h` from the item's page, and it answers you.
fn you_tell_holder(w: &World, id: &str, h: &str, text: &str) {
    w.hub().desk_item_act(id, "note", text).unwrap();
    w.settle();
    takes(w, h, text);
    ends(w, h, "Red it is.");
}

/// How many of what `sid` was sent hold `has`.
fn got(w: &World, sid: &str, has: &str) -> usize {
    sent_to(w, sid).iter().filter(|t| t.contains(has)).count()
}

/// Cue's messages to the lead, all of them, as one text.
fn told_lead(w: &World, l: &str) -> String {
    sent_to(w, l).join("\n---\n")
}

/// (a) Your words show on the item's line in the lead's block, and nothing is sent to the lead for them.
#[test]
fn the_leads_block_shows_your_words_to_its_session_without_waking_it() {
    let w = World::new();
    let (project, l, id, h) = at_work(&w);
    let before = sent_to(&w, &l).len();
    you_tell_holder(&w, &id, &h, MINE);
    assert_eq!(sent_to(&w, &l).len(), before, "the lead isn't woken for your words: {:?}", sent_to(&w, &l));
    let block = summary(&w, &project);
    assert!(block.contains(&format!("the user wrote to its session just now (their words win): \"{MINE}\"")), "{block}");
}

/// (b) A NOTE to a session you wrote to while the lead worked goes as written, once, and the lead is told straight
/// after with your words.
fn note_goes_and_lead_is_told(w: &World, l: &str, id: &str, h: &str) {
    you_tell_holder(w, id, h, MINE);
    ends(w, l, &format!("NOTE: #{id} | Use blue for the header."));
    w.advance(1000);
    assert_eq!(got(w, h, "Use blue for the header."), 1, "sent as ever: {:?}", sent_to(w, h));
    let told = told_lead(w, l);
    assert!(told.contains(&format!("Sent: your NOTE to cue-teams on #{id}. The user wrote to that session while you worked (just now): \"{MINE}\"")), "{told}");
}

#[test]
fn a_note_goes_and_the_lead_hears_your_words_right_after() {
    let w = World::new();
    let (_, l, id, h) = at_work(&w);
    note_goes_and_lead_is_told(&w, &l, &id, &h);
}

#[test]
fn the_same_with_away_on() {
    let w = World::new();
    let (project, l, id, h) = at_work(&w);
    w.hub().desk_away_set(&project, &json!({ "on": true, "until": null, "budget": null, "rules": {} })).unwrap();
    w.settle();
    note_goes_and_lead_is_told(&w, &l, &id, &h);
}

#[test]
fn the_same_for_a_session_on_another_machine() {
    let w = World::new();
    let ((_, _, _, project, id, h), _ssh) = super::desk_remote::routed_there(&w);
    let l = desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    note_goes_and_lead_is_told(&w, &l, &id, &h);
}

/// (b) A ROUTE back to its holder goes too, the lead told the same way.
#[test]
fn a_route_back_goes_and_the_lead_is_told() {
    let w = World::new();
    let (_, l, id, h) = at_work(&w);
    you_tell_holder(&w, &id, &h, MINE);
    ends(&w, &l, &format!("ROUTE: #{id} -> cue-teams | why: make it blue"));
    w.advance(1000);
    assert!(told_lead(&w, &l).contains(&format!("Sent: your ROUTE to cue-teams on #{id}")), "{}", told_lead(&w, &l));
}

/// The order stands for an ANSWER: your words in its own chat answer its question first, so the lead's ANSWER after
/// them finds nothing to answer and isn't sent; Cue tells the lead so.
#[test]
fn your_answer_in_its_chat_comes_before_the_leads() {
    use super::desk::{holder, item, new_lead};
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    ends(&w, &l, "ITEM: Header colour\nROUTE: #new -> cue-teams | why: it knows");
    let id = item(&desk(&w, &project), "Header colour")["id"].as_str().unwrap().to_string();
    takes(&w, &h, "Desk item");
    w.advance(1000);
    ends(&w, &h, "I've put two header colours on the canvas.\n\n- **A:** red.\n- **B:** green.\n\nWhich one: A or B? Once it's built I'll say DONE.");
    assert_eq!(desk(&w, &project)["items"][0]["state"], "needs_you", "it asks you");
    w.send_to(&h, MINE);
    takes(&w, &h, MINE);
    ends(&w, &l, &format!("ANSWER: #{id} | Go with green"));
    w.advance(1000);
    let told = told_lead(&w, &l);
    assert!(told.contains(&format!("No question from #{id} waits on you")) && !told.contains("Sent: your ANSWER"), "your words answered it first: {told}");
    assert_eq!(got(&w, &h, "Go with green"), 0, "nothing sent over your answer");
}

/// Words the lead had seen already (before its turn began) aren't told again.
#[test]
fn words_the_lead_saw_are_not_told_again() {
    let w = World::new();
    let (project, l, id, h) = at_work(&w);
    you_tell_holder(&w, &id, &h, MINE);
    you_write(&w, &project, &l, "How's the header going?");
    ends(&w, &l, &format!("Asking.\nNOTE: #{id} | Is the header done?"));
    w.advance(1000);
    assert_eq!(got(&w, &h, "Is the header done?"), 1);
    assert!(!told_lead(&w, &l).contains("while you worked"), "{}", told_lead(&w, &l));
}

/// The order stands: while the holder is on your message, the lead's NOTE doesn't go in mid-turn; it reaches it once
/// that turn ends, after your words.
#[test]
fn the_leads_note_reaches_it_after_the_turn_on_your_words() {
    let w = World::new().keeps_till_turn_end();
    let (_, l, id, h) = at_work(&w);
    w.hub().desk_item_act(&id, "note", MINE).unwrap();
    w.settle();
    takes(&w, &h, MINE);
    ends(&w, &l, &format!("NOTE: #{id} | Is the header done?"));
    w.advance(1000);
    assert_eq!(got(&w, &h, "Is the header done?"), 0, "not mid-turn: {:?}", sent_to(&w, &h));
    ends(&w, &h, "Red it is.");
    w.advance(1000);
    let sent = sent_to(&w, &h);
    let (mine, lead) = (sent.iter().position(|t| t.contains(MINE)), sent.iter().position(|t| t.contains("Is the header done?")));
    assert!(mine.is_some() && lead.is_some() && mine < lead, "your words first, then the lead's: {sent:?}");
}

/// A STOP goes at once, nothing said about your words.
#[test]
fn a_stop_goes_at_once() {
    let w = World::new();
    let (_, l, id, h) = at_work(&w);
    you_tell_holder(&w, &id, &h, MINE);
    ends(&w, &l, &format!("STOP: #{id} | why: wrong file"));
    w.advance(1000);
    assert!(!told_lead(&w, &l).contains("while you worked"), "{}", told_lead(&w, &l));
}

/// (d) Every brief says your words in its chat win over the lead's.
#[test]
fn the_brief_says_your_words_win() {
    let w = World::new();
    let (_, _, id, h) = at_work(&w);
    let brief = sent_to(&w, &h).into_iter().find(|t| t.starts_with(&format!("Desk item #{id}"))).unwrap_or_else(|| panic!("{:?}", w.hosted.sent()));
    assert!(brief.contains(crate::desk::OWNER_WINS), "{brief}");
}

/// Item `id`'s holder `h` at work on its brief, so what Cue sends it now is kept for its turn's end.
fn busy(w: &World, h: &str, id: &str) {
    takes(w, h, &format!("#{id}"));
}

/// The lead sends `note` to item `id`'s holder: nothing of the lead's own, nor Cue's, is taken for your words, neither
/// in what it's told after the line nor on the item's line in its block.
fn none_of_yours(w: &World, project: &str, l: &str, id: &str, note: &str) {
    ends(w, l, &format!("NOTE: #{id} | {note}"));
    w.advance(1000);
    assert!(!told_lead(w, l).contains("while you worked"), "not your words: {}", told_lead(w, l));
    assert!(!summary(w, project).contains("the user wrote to its session"), "{}", summary(w, project));
}

/// Holder `h`'s turn ends; what was kept goes, and its prompt hook reports what it got, as on 29 Dec.
fn turn_ends_and_it_reads(w: &World, h: &str, has: &str) {
    ends(w, h, "Done that.");
    w.advance(1000);
    let text = sent_to(w, h).into_iter().rev().find(|t| t.contains(has)).unwrap_or_else(|| panic!("nothing with {has:?}: {:?}", sent_to(w, h)));
    takes(w, h, has);
    w.session(h).prompt(&text);
    w.settle();
}

/// 29 Dec: the lead sent two NOTEs in a row to a holder at work, and Cue told it the user had written, quoting its own
/// first NOTE: kept for the turn's end, that NOTE was read as yours. Neither is, and each reaches it once.
#[test]
fn two_lead_notes_in_a_row_are_not_your_words() {
    let w = World::new().keeps_till_turn_end();
    let (project, l, id, h) = at_work(&w);
    busy(&w, &h, &id);
    ends(&w, &l, &format!("NOTE: #{id} | Use blue for the header."));
    w.advance(1000);
    none_of_yours(&w, &project, &l, &id, "And the footer too.");
    turn_ends_and_it_reads(&w, &h, "Use blue for the header.");
    none_of_yours(&w, &project, &l, &id, "And the title.");
    assert_eq!((got(&w, &h, "Use blue for the header."), got(&w, &h, "And the footer too.")), (1, 1), "each once: {:?}", sent_to(&w, &h));
}

/// A crew report Cue keeps for a holder that leads a crew is Cue's, not yours.
#[test]
fn a_crew_report_is_not_your_words() {
    let w = World::new().keeps_till_turn_end();
    let (project, l, id, h) = at_work(&w);
    busy(&w, &h, &id);
    w.hub().tell_now(&h, "Your teammate look reported: both files changed.", false, crate::sessions::Kind::Crew).unwrap();
    w.settle();
    none_of_yours(&w, &project, &l, &id, "And the footer too.");
    turn_ends_and_it_reads(&w, &h, "Your teammate look reported");
    none_of_yours(&w, &project, &l, &id, "And the title.");
}

/// A notice of Cue's kept for the holder is Cue's, not yours.
#[test]
fn a_cue_notice_is_not_your_words() {
    let w = World::new().keeps_till_turn_end();
    let (project, l, id, h) = at_work(&w);
    busy(&w, &h, &id);
    w.hub().tell_now(&h, "(Cue) Your context is getting full.", false, crate::sessions::Kind::Notice).unwrap();
    w.settle();
    none_of_yours(&w, &project, &l, &id, "And the footer too.");
    turn_ends_and_it_reads(&w, &h, "Your context is getting full");
    none_of_yours(&w, &project, &l, &id, "And the title.");
}

/// Your words kept with Cue's in one message still count, Cue's left out.
#[test]
fn your_words_kept_with_cues_are_yours_alone() {
    let w = World::new().keeps_till_turn_end();
    let (project, l, id, h) = at_work(&w);
    busy(&w, &h, &id);
    ends(&w, &l, &format!("NOTE: #{id} | Use blue for the header."));
    w.advance(1000);
    w.hub().desk_item_act(&id, "note", MINE).unwrap();
    w.settle();
    ends(&w, &l, &format!("NOTE: #{id} | And the footer too."));
    w.advance(1000);
    let told = told_lead(&w, &l);
    assert!(told.contains("while you worked") && told.contains(MINE) && !told.contains("\"Use blue"), "{told}");
}

/// (b) Told once: a second line to the same session, in the same turn or a later one, says nothing of words told.
#[test]
fn your_words_are_told_once() {
    let w = World::new();
    let (_, l, id, h) = at_work(&w);
    you_tell_holder(&w, &id, &h, MINE);
    ends(&w, &l, &format!("NOTE: #{id} | Use blue for the header.\nNOTE: #{id} | And the footer too."));
    w.advance(1000);
    ends(&w, &l, &format!("NOTE: #{id} | And the title."));
    w.advance(1000);
    assert_eq!(told_lead(&w, &l).matches("while you worked").count(), 1, "{}", told_lead(&w, &l));
    assert_eq!((got(&w, &h, "And the footer too."), got(&w, &h, "And the title.")), (1, 1), "each line sent once");
}

/// (a) The block says how long ago you wrote.
#[test]
fn the_block_says_how_long_ago_you_wrote() {
    let w = World::new();
    let (project, _, id, h) = at_work(&w);
    you_tell_holder(&w, &id, &h, MINE);
    w.advance(5 * 60_000);
    assert!(summary(&w, &project).contains(&format!("the user wrote to its session 5m ago (their words win): \"{MINE}\"")), "{}", summary(&w, &project));
}

/// (c) Yours never wait behind Cue's: a lead's NOTE kept for the turn's end, then your words; your words go first.
#[test]
fn your_words_never_wait_behind_the_leads() {
    let w = World::new().keeps_till_turn_end();
    let (_, l, id, h) = at_work(&w);
    busy(&w, &h, &id);
    ends(&w, &l, &format!("NOTE: #{id} | Use blue for the header."));
    w.advance(1000);
    w.hub().desk_item_act(&id, "note", MINE).unwrap();
    w.settle();
    ends(&w, &h, "Done that.");
    w.advance(1000);
    let sent = sent_to(&w, &h);
    let (mine, lead) = (sent.iter().position(|t| t.contains(MINE)), sent.iter().position(|t| t.contains("Use blue for the header.")));
    assert!(mine.is_some() && lead.is_some() && mine < lead, "your words first: {sent:?}");
    assert_eq!((got(&w, &h, MINE), got(&w, &h, "Use blue for the header.")), (1, 1), "nothing lost or sent twice: {sent:?}");
}

/// The same on another machine: the lead's two NOTEs in a row are never your words.
#[test]
fn two_lead_notes_on_another_machine_are_not_your_words() {
    let w = World::new().keeps_till_turn_end();
    let ((_, _, _, project, id, h), _ssh) = super::desk_remote::routed_there(&w);
    let l = desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    busy(&w, &h, &id);
    ends(&w, &l, &format!("NOTE: #{id} | Use blue for the header."));
    w.advance(1000);
    none_of_yours(&w, &project, &l, &id, "And the footer too.");
}

/// (d) The lead's skill says it: not to write to a session you're talking to unless it can't wait, and your words win.
#[test]
fn the_leads_skill_says_wait_and_your_words_win() {
    let core = include_str!("../../desk/lead_skills/core.md");
    assert!(core.contains("Don't write to a session the user is talking to unless it can't wait, and the user's words there win"), "{core}");
    assert!(crate::desk::OWNER_WINS.contains("writes to you only when it can't wait") && crate::desk::OWNER_WINS.contains("TO LEAD:"));
}

/// Everything Cue or a lead writes into an item's session (#2069, 29 Dec: a STOP's "⏹ the Desk lead stopped it" and a
/// reopening were each shown to the lead as the user's words): each sent, taken, and reported by the session's hook,
/// line breaks changed as a terminal changes them and long after Cue's memory of its words is gone.
fn cue_writes_everything(w: &World, l: &str, id: &str, h: &str) {
    use crate::sessions::Kind;
    let lines = [
        (Kind::Brief, format!("Desk item #{id} (Header jumps): the header stays put. Say DONE: #{id} when it's done.")),
        (Kind::Route, format!("Desk item #{id} (Header jumps) is open again: the full run of main failed after it landed (testing desk_view). Fix it, then say DONE: #{id}.")),
        (Kind::Route, format!("Desk item #{id} (Header jumps) is sent back to you: it doesn't look right yet.")),
        (Kind::FollowUp, format!("#{id} isn't done yet: write its CHECK line again, on a line of its own.")),
        (Kind::Notice, format!("#{id} landed on main, and the full run of main passed.")),
        (Kind::HandOff, "Write a short hand-off note for the session that takes over from you.".to_string()),
        (Kind::Nudge, "Carry on: the usage limit you stopped on has reset.".to_string()),
        (Kind::Nudge, "Cue restarted while you worked: carry on where you left off.".to_string()),
        (Kind::Peer, "Answer from #9 to your ASK ITEM: the colours are in theme.css.".to_string()),
        (Kind::Answer, "Queued: #4 is next for docs.".to_string()),
        (Kind::Crew, "Your teammate look reported: both files changed.".to_string()),
        (Kind::Notice, "(Cue) Your context is getting full.".to_string()),
    ];
    for (kind, text) in lines {
        w.hub().tell_now(h, &text, false, kind).unwrap();
        w.settle();
        takes(w, h, &text[..20]);
        w.advance(31 * 60_000);
        w.session(h).prompt(&text.replace(": ", ":\n"));
        w.settle();
        ends(w, h, "Done that.");
    }
    busy(w, h, id);
    ends(w, l, &format!("STOP: #{id} | why: wrong file"));
    w.advance(1000);
    w.settle();
    assert!(w.snapshot().session(h)["thread"].to_string().contains("the Desk lead stopped it"), "stopped");
}

/// What the lead is told of your words to holder `h` after everything Cue wrote it: nothing; then what you write
/// yourself, from Cue or in its own terminal, still counts.
fn only_yours_count(w: &World, project: &str, l: &str, id: &str, h: &str) {
    cue_writes_everything(w, l, id, h);
    none_of_yours(w, project, l, id, "And the footer too.");
    assert!(!sent_to(w, h).iter().any(|t| t.to_lowercase().contains("the user wrote") || t.contains("stopped it")), "the session isn't told any of it is yours: {:?}", sent_to(w, h));
    w.session(h).prompt("Typed in its terminal: keep the old colour.");
    w.settle();
    assert!(summary(w, project).contains("the user wrote to its session just now (their words win): \"Typed in its terminal: keep the old colour.\""), "{}", summary(w, project));
    you_tell_holder(w, id, h, MINE);
    assert!(summary(w, project).contains(&format!("(their words win): \"{MINE}\"")), "{}", summary(w, project));
}

#[test]
fn nothing_cue_writes_a_session_is_your_words() {
    let w = World::new();
    let (project, l, id, h) = at_work(&w);
    only_yours_count(&w, &project, &l, &id, &h);
}

#[test]
fn nothing_cue_writes_a_session_on_another_machine_is_your_words() {
    let w = World::new();
    let ((_, _, _, project, id, h), _ssh) = super::desk_remote::routed_there(&w);
    let l = desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    only_yours_count(&w, &project, &l, &id, &h);
}
