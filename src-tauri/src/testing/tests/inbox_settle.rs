//! Inbox messages that leave once settled (#1855): the lead's `INBOX DONE: <title>` archives its own message with no
//! new one; a message naming an item goes once the item is dropped or done; answering the lead's ASK card archives its
//! messages that asked you, as your words in its chat do. (Cue's own machine messages: desk_health.rs.)

use super::desk::{ends, holder, new_lead};
use crate::db::InboxMsg;
use crate::testing::World;
use serde_json::json;

/// The Desk lead's Inbox messages, as kept: the newest first, archived ones too.
fn msgs(w: &World) -> Vec<InboxMsg> {
    w.hub().inbox_list().into_iter().filter(|m| m.kind == "msg").collect()
}

/// The titles of the messages still in the Inbox.
fn open(w: &World) -> Vec<String> {
    msgs(w).into_iter().filter(|m| m.done_ms.is_none()).map(|m| m.title).collect()
}

/// Lead `l` ends a turn writing `text`, a second on.
fn says(w: &World, l: &str, text: &str) {
    w.advance(1000);
    ends(w, l, text);
    w.settle();
}

#[test]
fn the_leads_inbox_done_line_archives_its_own_message_and_sends_none() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    says(&w, &l, "INBOX: box's disk is nearly full | Nothing starts there till it has room. | needs: clear some space on box\nINBOX: Task #77 waits on you | needs: pick one of its options");
    assert_eq!(open(&w).len(), 2, "{:?}", msgs(&w));
    says(&w, &l, "It has room again.\nINBOX DONE: box's disk is nearly full\n- **INBOX DONE:** #77");
    assert!(open(&w).is_empty(), "both archived: {:?}", msgs(&w));
    let all = msgs(&w);
    assert_eq!(all.len(), 2, "no new note: {all:?}");
    assert!(all.iter().all(|m| m.read_ms.is_some() && !m.auto_archived), "{all:?}");
    // Another session can't settle the lead's.
    says(&w, &l, "INBOX: Release ready for your yes | needs: say yes and it ships");
    says(&w, &h, "INBOX DONE: Release ready for your yes");
    assert_eq!(open(&w), ["Release ready for your yes"]);
}

#[test]
fn a_message_naming_an_item_goes_once_the_item_is_dropped() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    let id = w.hub().desk_add(&project, "feature", "Wider footer", "it's there", None).unwrap().id;
    w.settle();
    says(&w, &l, &format!("INBOX: Feature #{id} needs your pick | needs: pick serif or sans\nINBOX: Release ready for your yes | needs: say yes and it ships"));
    assert_eq!(open(&w).len(), 2, "{:?}", msgs(&w));
    says(&w, &l, &format!("DROP: #{id} | why: not wanted any more"));
    assert_eq!(open(&w), ["Release ready for your yes"], "only the one about the dropped item goes: {:?}", msgs(&w));
}

#[test]
fn answering_the_leads_ask_card_archives_its_message_that_asked_you() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    says(&w, &l, "INBOX: Serif or sans for the footer? | It's on the Desk chat too.\nASK: Serif or sans for the footer? | choices: Serif / Sans");
    assert_eq!(open(&w), ["Serif or sans for the footer?"]);
    let card = w.snapshot().cards_of(&l).into_iter().find(|c| c["kind"] == "question").cloned().expect("asked");
    w.answer(card["id"].as_str().unwrap(), json!({ "behavior": "allow", "answers": { "Serif or sans for the footer?": "Sans" } }));
    w.settle();
    assert!(open(&w).is_empty(), "answered on its card: archived at once: {:?}", msgs(&w));
}
