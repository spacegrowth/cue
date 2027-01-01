//! One piece of work from one message of yours is filed once (#2127). As reported: the lead filed an item from your
//! message, the item got done, the lead's context was compacted, and it filed the same work again from the same
//! message; the check let it through, since it only looked at items not done yet. Now an ITEM line from a message that
//! already gave an item for the same work lands on that item in any state, worded differently too, and the lead is
//! told its number and state; several things asked in one message are all filed; a later message asking again files a
//! new one; a line that may be the same work is asked about; it holds after a hand-off, a restart and lines read again.

use super::desk::{desk, ends, holder, item, new_lead, sent_to};
use crate::hosted::HostedEvent;
use crate::testing::World;

/// You write `words` to the Desk, and lead `l` takes it in.
fn you_write(w: &World, project: &str, l: &str, words: &str) {
    w.advance(1000);
    crate::ipc::desk_send_with(w.hub(), project, words).unwrap();
    let message = sent_to(w, l).pop().unwrap();
    w.hosted_says(l, HostedEvent::Taken { text: message });
    w.settle();
}

/// Lead `l` ends its turn with `text`: what Cue told it back since.
fn says(w: &World, l: &str, text: &str) -> String {
    let before = sent_to(w, l).len();
    w.advance(1000);
    ends(w, l, text);
    w.settle();
    sent_to(w, l)[before..].join("\n---\n")
}

fn count(w: &World, project: &str) -> usize {
    desk(w, project)["items"].as_array().unwrap().len()
}

fn id_of(w: &World, project: &str, title: &str) -> String {
    item(&desk(w, project), title)["id"].as_str().unwrap().to_string()
}

/// Item `id` put in `state`, as its road would leave it.
fn set_state(w: &World, id: &str, state: &str) {
    w.hub().write(|st| st.desk.item_mut(id).unwrap().state = state.into());
}

/// A lead with an item "Header jumps" filed from your message "The header jumps when I scroll".
fn filed(w: &World) -> (String, String, String) {
    let (_, project) = holder(w);
    let l = new_lead(w, &project);
    you_write(w, &project, &l, "The header jumps when I scroll");
    says(w, &l, "Filed it.\nITEM: bug | Header jumps | you'll see: the header stays put | done when: a test scrolls it");
    let id = id_of(w, &project, "Header jumps");
    (project, l, id)
}

/// As reported: done, then the lead compacted, then the same line from the same message: nothing new, and the lead is
/// told which item has it and where it stands. Worded differently, the same.
#[test]
fn the_same_work_filed_again_after_a_compaction_lands_on_the_done_item() {
    let w = World::new();
    let (project, l, id) = filed(&w);
    set_state(&w, &id, "done");
    w.hub().write(|st| st.sessions.set_compacted(&l, crate::clock::now_ms() + 1));
    let before = count(&w, &project);
    let told = says(&w, &l, "Filing what you asked.\nITEM: bug | Header jumps | you'll see: the header stays put");
    assert_eq!(count(&w, &project), before, "nothing new filed: {told}");
    assert!(told.contains(&format!("ITEM: Header jumps is #{id} already (done); nothing new filed.")), "{told}");
    let told = says(&w, &l, "ITEM: bug | The header jumps as you scroll | you'll see: it stays put");
    assert_eq!(count(&w, &project), before, "worded differently: nothing new filed: {told}");
    assert!(told.contains(&format!("is #{id} already (\"Header jumps\", done), filed from the same message")), "{told}");
}

/// Whatever state the item is in (at work, landing, with you to check, done, dropped), a line from its message finds it.
#[test]
fn a_line_from_the_same_message_finds_its_item_in_every_state() {
    for state in ["working", "finishing", "to_check", "done", "dropped"] {
        let w = World::new();
        let (project, l, id) = filed(&w);
        if state == "dropped" {
            w.hub().desk_item_act(&id, "drop", "").unwrap();
            w.settle();
        } else {
            set_state(&w, &id, state);
        }
        let before = count(&w, &project);
        let told = says(&w, &l, "ITEM: bug | Header jumping while scrolling");
        assert_eq!(count(&w, &project), before, "{state}: nothing new filed: {told}");
        assert!(told.contains(&format!("is #{id} already (")) && told.contains("nothing new filed"), "{state}: {told}");
        if state == "dropped" {
            assert!(told.contains("dropped)"), "{told}");
        }
    }
}

/// One message asking for several things files them all: in one reply, or over several.
#[test]
fn several_things_in_one_message_are_all_filed() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    you_write(&w, &project, &l, "The header jumps, the footer is the wrong colour, and add a dark mode");
    says(&w, &l, "ITEM: bug | Header jumps\nITEM: bug | Footer colour is wrong");
    set_state(&w, &id_of(&w, &project, "Header jumps"), "done");
    let told = says(&w, &l, "One more from your message.\nITEM: feature | Dark mode");
    assert_eq!(count(&w, &project), 3, "{told}: {}", desk(&w, &project));
}

/// A later message asking for the same thing again, or saying it came back, files a new one; the same words sent again
/// are a message of their own too.
#[test]
fn a_later_message_asking_again_files_a_new_one() {
    let w = World::new();
    let (project, l, id) = filed(&w);
    set_state(&w, &id, "done");
    you_write(&w, &project, &l, "The header jumps again, it came back");
    says(&w, &l, "ITEM: bug | Header jumps");
    assert_eq!(count(&w, &project), 2, "{}", desk(&w, &project));
    let again = desk(&w, &project)["items"].as_array().unwrap().iter().filter(|i| i["title"] == "Header jumps" && i["id"] != id.as_str()).count();
    assert_eq!(again, 1);
    // One World at a time: the next waits for this one's end.
    drop(w);
    let w = World::new();
    let (project, l, id) = filed(&w);
    set_state(&w, &id, "done");
    you_write(&w, &project, &l, "The header jumps when I scroll");
    says(&w, &l, "ITEM: bug | Header jumps");
    assert_eq!(count(&w, &project), 2, "the same words later: {}", desk(&w, &project));
}

/// A line that may be the same work as one its message gave is held back and asked about, never dropped silently;
/// said again with why it's different, it's filed.
#[test]
fn a_line_that_may_be_the_same_work_is_asked_about() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    you_write(&w, &project, &l, "Both bars jump on the desk page");
    says(&w, &l, "ITEM: bug | Desk header jumps");
    let id = id_of(&w, &project, "Desk header jumps");
    let told = says(&w, &l, "ITEM: bug | Desk footer jumps");
    assert_eq!(count(&w, &project), 1, "{told}");
    assert!(told.contains(&format!("ITEM: Desk footer jumps wasn't filed: the same message already gave #{id} (\"Desk header jumps\"")) && told.contains(&format!("| why: not #{id}")), "{told}");
    let told = says(&w, &l, &format!("ITEM: bug | Desk footer jumps | why: not #{id}, the footer is its own bar"));
    assert_eq!(count(&w, &project), 2, "{told}");
}

/// The same reply read again (it grew), and Cue restarting: the item it filed is answered for once, never filed again.
#[test]
fn lines_read_again_and_a_restart_file_nothing_new() {
    let w = World::new();
    let (project, l, id) = filed(&w);
    let told = says(&w, &l, "Filed it.\nITEM: bug | Header jumps | you'll see: the header stays put | done when: a test scrolls it\nMore later.");
    assert_eq!(count(&w, &project), 1, "{told}");
    assert!(!told.contains("already"), "its own line read again: {told}");
    set_state(&w, &id, "done");
    // A restart forgets which message the lead was answering: the last one the Desk filed from stands in.
    w.hub().write(|st| st.desk.run.yours.clear());
    let told = says(&w, &l, "ITEM: bug | Header jumps");
    assert_eq!(count(&w, &project), 1, "{told}");
    assert!(told.contains(&format!("#{id} already (done)")), "{told}");
}

/// A new lead after a hand-off is told in its first block what was filed from the message, and its line for the same
/// work lands on that item.
#[test]
fn a_new_lead_after_a_hand_off_is_told_what_was_filed_and_files_nothing_again() {
    let w = World::new();
    let (project, _, id) = filed(&w);
    set_state(&w, &id, "done");
    let next = new_lead(&w, &project);
    let first = sent_to(&w, &next).into_iter().find(|t| t.contains("<desk")).unwrap_or_default();
    assert!(first.contains(&format!("Filed already from the owner's message “The header jumps when I scroll”: #{id} \"Header jumps\" (done)")), "{first}");
    let told = says(&w, &next, "ITEM: bug | Header jumps");
    assert_eq!(count(&w, &project), 1, "{told}");
    assert!(told.contains(&format!("#{id} already (done)")), "{told}");
}

/// After a compaction, the lead's whole block names what it filed from the message it answers.
#[test]
fn a_compacted_lead_is_told_what_it_filed_from_the_message() {
    let w = World::new();
    let (project, l, id) = filed(&w);
    set_state(&w, &id, "done");
    w.hub().write(|st| st.sessions.set_compacted(&l, crate::clock::now_ms() + 1));
    w.advance(1000);
    crate::ipc::desk_send_with(w.hub(), &project, "how is it going?").unwrap();
    w.settle();
    let block = sent_to(&w, &l).pop().unwrap();
    assert!(block.contains(&format!("#{id} \"Header jumps\" (done)")) && block.contains("Don't file any of it again"), "{block}");
}

/// The lead's rules say how a line from a message that already gave the item is answered.
#[test]
fn the_rules_say_a_message_files_each_piece_of_work_once() {
    let rules = crate::desk::lead_skills::whole();
    assert!(rules.contains("the same message gave for the same work, in any state (done and dropped too), takes the line"), "{rules}");
    assert!(rules.contains("| why: not #<id>"), "{rules}");
}
