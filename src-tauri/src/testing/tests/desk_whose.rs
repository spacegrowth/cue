//! #2108: whose a message the Desk sends a session is. A reopening after a failed full run went out as yours: Cue read
//! "kept for the item's copy" (`Effects::backs`, which it's put on as a Send back is) as "your words", so the send log,
//! the chat and what the lead is told all said you wrote it. A message is yours only when it carries words you wrote,
//! whether it goes at once, waits for a copy or for the turn's end, here or on another machine (desk/hub/turn/whose.rs).

use super::desk::{desk, ends, item, sent_to, summary};
use super::desk_answers_crew::takes;
use crate::model::Exchange;
use crate::testing::World;

const WHAT: &str = "the full run of main failed after it landed";

/// Session `sid`'s messages holding `has`: in its chat, and the one kept for it.
fn copies(w: &World, sid: &str, has: &str) -> Vec<Exchange> {
    w.hub().read(|st| st.sessions.get(sid).map(|s| s.thread.iter().chain(s.held.iter()).filter(|e| e.role == "you" && e.text.contains(has)).cloned().collect())).unwrap_or_default()
}

/// Every copy of the message holding `has` sent to `sid` is Cue's: in its chat and in what's kept, and on its item's line.
fn is_cues(w: &World, project: &str, sid: &str, has: &str) {
    let all = copies(w, sid, has);
    assert!(!all.is_empty(), "nothing with {has:?}: {:?}", sent_to(w, sid));
    for e in all {
        assert!(!e.by_you, "sent as yours: {e:?}");
        assert!(e.cue || e.cue_parts.iter().any(|p| p.contains(has)), "not Cue's: {e:?}");
    }
    assert!(!summary(w, project).contains("the user wrote to its session"), "{}", summary(w, project));
}

/// The message holding `has` sent to `sid` is yours, `words` in it the part you wrote.
fn is_yours(w: &World, sid: &str, has: &str, words: &str) {
    let all = copies(w, sid, has);
    assert!(!all.is_empty() && all.iter().all(|e| e.by_you && !e.cue), "yours: {all:?}");
    assert!(all.iter().all(|e| e.wrapped.iter().any(|p| p.words == words)), "your words in it: {all:?}");
}

/// Item `id` reopened by Cue, its holder `h` sent it and reading it: Cue's all along, and the lead isn't told you wrote.
fn reopened(w: &World, project: &str, id: &str, h: &str) {
    w.hub().desk_open_again(id, WHAT, "Fix it", "\nThe end of the run:\nassertion failed");
    w.settle();
    is_cues(w, project, h, "is open again");
    takes(w, h, "is open again");
    let text = sent_to(w, h).into_iter().rev().find(|t| t.contains("is open again")).unwrap();
    w.session(h).prompt(&text.replace(": ", ":\n"));
    w.settle();
    is_cues(w, project, h, "open again");
    let lead = desk(w, project)["lead"]["sid"].as_str().unwrap().to_string();
    ends(w, &lead, &format!("NOTE: #{id} | Start with the failing test."));
    w.advance(1000);
    let told = sent_to(w, &lead).join("\n");
    assert!(!told.contains("The user wrote to that session"), "{told}");
}

#[test]
fn a_reopening_on_another_machine_is_cues() {
    let w = World::new();
    let ((_, _, _, project, id, h), _ssh) = super::desk_remote::routed_there(&w);
    takes(&w, &h, "Desk item");
    ends(&w, &h, "Looking.");
    reopened(&w, &project, &id, &h);
}

#[test]
fn a_reopening_that_goes_at_once_is_cues() {
    let w = World::new();
    let (_, project, id, h) = super::desk_commit::routed_with(&w, |_, _, _| {}, |_, _, _| {});
    takes(&w, &h, "Desk item");
    ends(&w, &h, "Looking.");
    reopened(&w, &project, &id, &h);
}

#[test]
fn a_reopening_kept_for_the_turns_end_is_cues() {
    let w = World::new().keeps_till_turn_end();
    let ((_, _, _, project, id, h), _ssh) = super::desk_remote::routed_there(&w);
    takes(&w, &h, "Desk item");
    w.hub().desk_open_again(&id, WHAT, "Fix it", "");
    w.settle();
    assert!(w.hub().read(|st| st.sessions.get(&h).unwrap().held.as_ref().is_some_and(|e| e.text.contains("is open again"))), "kept for its turn's end");
    is_cues(&w, &project, &h, "is open again");
    ends(&w, &h, "Done that.");
    w.advance(1000);
    is_cues(&w, &project, &h, "is open again");
}

/// Your Send back is yours, your words told apart from Cue's around them.
#[test]
fn your_send_back_to_a_session_on_another_machine_is_yours() {
    let w = World::new();
    let ((_, _, _, _, id, h), _ssh) = super::desk_remote::routed_there(&w);
    w.hub().write(|st| st.desk.item_mut(&id).unwrap().state = "to_check".into());
    w.hub().desk_item_act(&id, "send_back", "It still jumps").unwrap();
    w.settle();
    is_yours(&w, &h, "isn't done", "It still jumps");
}

#[test]
fn your_send_back_to_a_session_here_is_yours() {
    let w = World::new();
    let (_, _, id) = super::desk_commit::ready(&w);
    let h = w.hub().read(|st| st.desk.item(&id).unwrap().holder.clone()).unwrap().sid;
    w.hub().desk_item_act(&id, "send_back", "It still jumps").unwrap();
    w.settle();
    is_yours(&w, &h, "isn't done", "It still jumps");
}

/// A done item reopened while its session is on another: your words go once it's free, and are yours then too.
#[test]
fn your_send_back_that_waited_for_its_session_is_yours() {
    let w = World::new();
    let (project, id, h, other) = super::desk_reopen::reopened_while_busy(&w);
    ends(&w, &h, &format!("Fixed.\nDONE: #{other}"));
    w.hub().desk_item_act(&other, "looks_right", "").unwrap();
    w.settle();
    is_yours(&w, &h, "now it's reopened", "It still jumps on a slow scroll");
    let step = desk(&w, &project)["decisions"].as_array().unwrap().iter().find(|d| d["item_id"] == id.as_str() && d["text"] == "It still jumps on a slow scroll").cloned().unwrap();
    assert_eq!(step["delivery"]["went"], "sent", "{step}");
}

/// Reopen pressed with no words: all of the message is Cue's.
#[test]
fn a_reopen_with_no_words_is_cues() {
    let w = World::new();
    let (project, id, h) = super::desk_reopen::done(&w);
    w.hub().desk_item_act(&id, "send_back", "").unwrap();
    w.settle();
    is_cues(&w, &project, &h, "nothing said yet");
}

/// Words Cue's window writes for a click of yours (a preview asked for again, a question dismissed): Cue's.
#[test]
fn a_notice_for_a_click_of_yours_is_cues() {
    let w = World::new();
    let (_, project, id, h) = super::desk_commit::routed_with(&w, |_, _, _| {}, |_, _, _| {});
    w.hub().desk_item_act(&id, "notice", "The preview stopped: start it again.").unwrap();
    w.settle();
    is_cues(&w, &project, &h, "The preview stopped");
    w.hub().desk_item_act(&id, "note", "Use 8px, not 6").unwrap();
    w.settle();
    is_yours(&w, &h, "Use 8px", "Use 8px, not 6");
}

/// Your words kept on an item nobody held go right after its brief: the brief is Cue's, your words yours, and a note
/// of the lead's kept with them is the lead's.
#[test]
fn a_brief_sent_with_your_kept_words_is_cues() {
    let w = World::new();
    let (_, project, _, h) = super::desk_commit::routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let lead = desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    let it = w.hub().desk_add(&project, "bug", "Footer", "it shows", None).unwrap();
    ends(&w, &lead, &format!("NOTE: #{} | Read the footer first.", it.id));
    w.hub().desk_item_act(&it.id, "note", "Use 8px, not 6").unwrap();
    w.settle();
    let fx = w.hub().write(|st| {
        let mut fx = crate::desk::hub::core::desk::Effects::default();
        let holder = crate::desk::hub::core::desk::holder_of(st, &h).unwrap();
        let i = st.desk.item_mut(&it.id).unwrap();
        (i.holder, i.state) = (Some(holder), "working".into());
        fx.sends.push((h.clone(), format!("Desk item #{} (Footer): it shows.", it.id), crate::sessions::Kind::Brief));
        fx.items.push(it.id.clone());
        fx
    });
    w.hub().desk_done(fx);
    w.settle();
    for has in ["(Footer): it shows", "Read the footer first."] {
        let e = copies(&w, &h, has);
        assert!(!e.is_empty() && e.iter().all(|e| !e.by_you && e.cue), "{has} is Cue's: {e:?}");
    }
    is_yours(&w, &h, "Use 8px", "Use 8px, not 6");
    assert_eq!(item(&desk(&w, &project), "Footer")["state"], "working");
}

/// Cue's hello to a lead resumed while one still waited for it goes after that one, as Cue's.
#[test]
fn cues_words_to_a_session_resumed_with_one_kept_are_cues() {
    let w = World::new();
    let (h, _) = super::desk::holder(&w);
    for (kind, text) in [(Some(crate::sessions::Kind::HandOff), "You run the Desk now: here it is."), (None, "pick it up")] {
        if let Some(k) = kind {
            w.hub().cue_says(text, k);
        }
        w.hub().send_as_said(&h, text).unwrap();
        w.settle();
        let all = copies(&w, &h, text);
        assert!(!all.is_empty() && all.iter().all(|e| e.cue == kind.is_some() && e.by_you == kind.is_none()), "{all:?}");
    }
}

/// Sent back with every copy in use: your words go at once, yours. What waits for the copy goes with it as Cue's, a
/// reopening of Cue's kept there the same.
#[test]
fn what_waits_for_a_copy_goes_as_cues_and_your_words_at_once_as_yours() {
    let w = World::new();
    let (dir, project, id) = super::desk_commit::ready(&w);
    let h = w.hub().read(|st| st.desk.item(&id).unwrap().holder.clone()).unwrap().sid;
    let top = String::from_utf8(std::process::Command::new(crate::safe_git::git_bin()).arg("-C").arg(&dir).args(["rev-parse", "--show-toplevel"]).output().unwrap().stdout).unwrap().trim().to_string();
    w.hub().desk_hold_copies(&top, &[1, 2, 3]);
    w.hub().desk_item_act(&id, "send_back", "It still jumps").unwrap();
    w.settle();
    assert_eq!(item(&desk(&w, &project), "Header jumps")["tree_wait"], true, "waits for a copy");
    is_yours(&w, &h, "isn't done", "It still jumps");
    w.hub().write(|st| st.desk.item_mut(&id).unwrap().back_waiting = format!("Desk item #{id} (Header jumps) is open again: {WHAT}."));
    w.hub().desk_let_go_copy(&top, 2);
    w.settle();
    let all = copies(&w, &h, "is open again");
    assert!(!all.is_empty() && all.iter().all(|e| e.cue && !e.by_you), "Cue's: {all:?}");
}
