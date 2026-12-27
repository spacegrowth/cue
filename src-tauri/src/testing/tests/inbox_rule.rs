//! Your Inbox holds only what's stuck until you act, and news you asked for (#2007, desk/hub/lead/inbox_rule.rs): the
//! lead's news goes back to it with why, what you asked to be told comes once and leaves after you've read it, one
//! locked screen is one message that goes once it's unlocked, a high-risk call goes to the Decisions list, and
//! nothing that waits on you is lost.

use super::desk::{desk, ends, holder, item, new_lead, sent_to};
use super::desk_unstick::you_write;
use crate::db::InboxMsg;
use crate::hosted::HostedEvent;
use crate::testing::World;

fn msgs(w: &World) -> Vec<InboxMsg> {
    w.hub().inbox_list().into_iter().filter(|m| m.kind == "msg").collect()
}

/// The titles of the messages still in the Inbox.
fn open(w: &World) -> Vec<String> {
    msgs(w).into_iter().filter(|m| m.done_ms.is_none()).map(|m| m.title).collect()
}

/// Lead `l` ends its turn writing `text`: what Cue told it back since.
fn says(w: &World, l: &str, text: &str) -> String {
    let before = sent_to(w, l).len();
    w.advance(1000);
    ends(w, l, text);
    w.settle();
    sent_to(w, l)[before..].join("\n---\n")
}

/// A Desk with a lead, a holder, and an item at work with it: (lead, holder, project, its id).
fn at_work(w: &World) -> (String, String, String, String) {
    let (h, project) = holder(w);
    let l = new_lead(w, &project);
    ends(w, &l, "ITEM: Footer stays put\nROUTE: #new -> cue-teams | why: it knows");
    let id = item(&desk(w, &project), "Footer stays put")["id"].as_str().unwrap().to_string();
    w.advance(1000);
    w.hosted_says(&h, HostedEvent::Taken { text: format!("Desk item #{id}: Footer stays put") });
    w.settle();
    (l, h, project, id)
}

#[test]
fn the_leads_news_reaches_nobody_and_it_is_told_why_while_what_waits_on_you_goes() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    let told = says(&w, &l, "INBOX: The app is installed | It's open now.\nINBOX: Sign in on box | Its login ran out. | needs: sign in there\nINBOX: Serif or sans? | Both are ready.\nINBOX: This Mac's disk is nearly full | Fixed: there's room again.");
    let mut got = open(&w);
    got.sort();
    assert_eq!(got, ["Serif or sans?", "Sign in on box"], "news doesn't use up the turn's room either");
    assert_eq!(told.matches("Refused: INBOX: ").count(), 2, "{told}");
    assert!(told.contains("The app is installed: it's news") && told.contains("| needs: ") && told.contains("INBOX DONE:"), "{told}");
    // Its next turns are told nothing of it again.
    assert!(!says(&w, &l, "All quiet.").contains("Refused: INBOX"));
}

#[test]
fn a_when_line_you_did_not_ask_for_is_not_set() {
    let w = World::new();
    let (l, h, project, id) = at_work(&w);
    let told = says(&w, &l, &format!("INBOX: when #{id} lands | Footer is in"));
    assert!(told.contains(&format!("Refused: INBOX: when #{id} lands: the user didn't ask to be told")), "{told}");
    assert!(item(&desk(&w, &project), "Footer stays put").get("inbox_when").is_none());
    w.advance(1000);
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    assert!(msgs(&w).is_empty(), "{:?}", msgs(&w));
}

#[test]
fn what_you_asked_to_be_told_comes_once_though_the_lead_sends_it_and_the_item_lands() {
    let w = World::new();
    let (l, h, project, id) = at_work(&w);
    you_write(&w, &project, &l, "tell me when the footer is installed");
    says(&w, &l, &format!("Will do.\nINBOX: when #{id} lands | Footer is installed | Open any page."));
    assert!(open(&w).is_empty());
    // Installed before its item is done: the lead says so then, quoting you.
    w.hosted_says(&l, HostedEvent::Taken { text: "(Cue) installed".into() });
    says(&w, &l, "INBOX: The footer is on your Mac | Open any page. | asked: “tell me when the footer is installed”");
    assert_eq!(open(&w), ["The footer is on your Mac"]);
    w.advance(3600_000);
    ends(&w, &h, &format!("Landed.\nDONE: #{id}"));
    w.settle();
    assert_eq!(item(&desk(&w, &project), "Footer stays put")["state"], "to_check");
    assert_eq!(msgs(&w).len(), 1, "not told a second time: {:?}", msgs(&w));
    // Read: it stays while you read it, then goes by itself. Nor sent again after.
    let m = msgs(&w).remove(0);
    assert!(m.told && m.read_ms.is_none());
    w.hub().inbox_mark(&m.id, true, false);
    w.hub().inbox_sweep();
    assert_eq!(open(&w).len(), 1);
    w.advance(crate::db::TOLD_READ_MS + 2000);
    w.settle();
    w.hub().inbox_sweep();
    assert!(open(&w).is_empty(), "{:?}", msgs(&w));
    let told = says(&w, &l, "INBOX: The footer is on your Mac | Open any page. | asked: “tell me when the footer is installed”");
    assert!(told.contains("you told them already") && msgs(&w).len() == 1, "{told}");
}

#[test]
fn one_locked_screen_is_one_message_and_goes_once_it_has_been_unlocked_a_while() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    says(&w, &l, "INBOX: This Mac's screen is locked | The screen tests can't run. | needs: unlock this Mac");
    says(&w, &l, "INBOX: Unlock the MacBook when you're back | Three checks wait. | needs: unlock it and leave it unlocked");
    assert_eq!(open(&w), ["Unlock the MacBook when you're back"]);
    assert_eq!(msgs(&w)[0].earlier.len(), 1);
    let min = 60_000;
    w.hub().inbox_screen_is(Some(true));
    w.hub().inbox_screen_is(None);
    w.advance(30 * min);
    w.hub().inbox_screen_is(Some(false));
    assert_eq!(open(&w).len(), 1, "just unlocked: you may not have read it");
    w.advance(5 * min);
    w.hub().inbox_screen_is(Some(true));
    w.advance(6 * min);
    w.hub().inbox_screen_is(Some(false));
    assert_eq!(open(&w).len(), 1, "locked again meanwhile: the wait starts over");
    w.advance(10 * min);
    w.hub().inbox_screen_is(Some(false));
    assert!(open(&w).is_empty(), "{:?}", msgs(&w));
}

#[test]
fn what_only_you_could_do_for_an_item_goes_once_it_is_ready_to_check_and_a_question_stays() {
    let w = World::new();
    let (l, h, _, id) = at_work(&w);
    says(&w, &l, &format!("INBOX: #{id} needs you to sign in | It can't build. | needs: sign in on box\nINBOX: Serif or sans for the footer? | #{id} goes on with serif meanwhile."));
    assert_eq!(open(&w).len(), 2);
    w.advance(1000);
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    w.settle();
    assert_eq!(open(&w), ["Serif or sans for the footer?"]);
}

#[test]
fn a_question_stays_whatever_cue_or_others_tell_the_lead_and_the_lead_sees_what_is_open() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    says(&w, &l, "INBOX: Release 0.3 now? | Everything passed.\nINBOX: Sign in on box | needs: sign in there");
    says(&w, &h, "TO LEAD: the footer is done");
    w.hosted_says(&l, HostedEvent::Taken { text: sent_to(&w, &l).last().cloned().unwrap_or_default() });
    says(&w, &l, "Noted.\nINBOX: 0.3 is built | It took a minute.");
    w.advance(9 * 24 * 3600_000);
    w.hub().inbox_sweep();
    w.hub().inbox_clear();
    assert_eq!(open(&w).len(), 2, "days on, after Clear all too: {:?}", msgs(&w));
    // Your words to the lead answer its question; what only you can do stays till it's done, and the lead is told so.
    you_write(&w, &project, &l, "Yes, release it");
    assert_eq!(open(&w), ["Sign in on box"]);
    you_write(&w, &project, &l, "how is it going?");
    let sent = sent_to(&w, &l).last().cloned().unwrap();
    assert!(sent.contains("still waiting on them: \"Sign in on box\"") || sent_to(&w, &l).iter().any(|t| t.contains("\"Sign in on box\". Write INBOX DONE:")), "{sent}");
    says(&w, &l, "INBOX DONE: Sign in on box");
    assert!(open(&w).is_empty());
}

#[test]
fn what_one_lead_tells_another_and_a_high_risk_call_stay_on_the_decisions_list() {
    let w = World::new();
    let (_, project) = holder(&w);
    let l = new_lead(&w, &project);
    says(&w, &l, "DECIDED: Delete old files in the build folder — it's full\nDECIDED: Push the footer tonight — is that fine with you?");
    assert_eq!(open(&w), ["High risk: Push the footer tonight"], "only the one that asks");
    let d = desk(&w, &project);
    assert!(d["decisions"].as_array().unwrap().iter().any(|c| c["text"] == "Delete old files in the build folder"), "{d}");
}
