//! An item's answer each round (#2098): the words of the turn that says DONE are its answer, kept on it as the newest
//! of what it said, whatever happened to the item during that turn (sent back by you or the lead while it worked, a
//! DONE said while it was already finishing or to check), here or on another machine, with code or without, for
//! Claude Code, Codex and Pi. Earlier answers stay in its history; options from an older answer go.

use super::desk::sent_to;
use super::desk_commit::{ends, item};
use super::team::says;
use crate::hosted::HostedEvent;
use crate::testing::World;
use serde_json::Value;

/// The texts of item "Header jumps"'s replies, oldest first.
fn said(w: &World, project: &str) -> Vec<String> {
    item(w, project, "Header jumps")["said"].as_array().map(|s| s.iter().map(|x| x["text"].as_str().unwrap_or("").to_string()).collect()).unwrap_or_default()
}

/// Holder `h` takes `prompt` as its next turn: it's mid-turn from here till it ends.
fn takes(w: &World, h: &str, prompt: &str) {
    w.advance(1000);
    w.hosted_says(h, HostedEvent::Taken { text: prompt.into() });
    w.settle();
}

/// How an item set up for a round is held.
#[derive(Clone, Copy, Debug)]
struct Way {
    /// "claude", "codex" or "pi".
    agent: &'static str,
    /// Its holder is on another machine.
    there: bool,
    /// Its work changes files in the repository (else it's mocks: nothing in the repository changes).
    code: bool,
}

/// An item routed by the Desk's lead to a session of `way`, which said DONE once ("First answer."): it's to check.
/// (project, id, holder, lead).
fn to_check(w: &World, way: Way) -> (String, String, String, String) {
    let dir = super::team::main_repo(w);
    let opts = crate::ipc::StartOpts { hosted: true, perm: "auto".into(), ..Default::default() };
    let r = crate::ipc::start_session_with(w.hub(), way.agent, &w.home().to_string_lossy(), "hello", "cue-teams", &opts).unwrap();
    let h = r["session_id"].as_str().unwrap().to_string();
    w.hosted_says(&h, HostedEvent::Taken { text: "hello".into() });
    ends(w, &h, "Hi.");
    let project = w.snapshot().session(&h)["project"].as_str().unwrap().to_string();
    w.hub().desk_set_member(&project, &h, true).unwrap();
    let l = crate::ipc::desk_set_lead_with(w.hub(), &project, None, true).unwrap()["sid"].as_str().unwrap().to_string();
    w.hosted_says(&l, HostedEvent::Taken { text: "hello".into() });
    ends(w, &l, "I run the Desk now.");
    if way.there {
        w.hub().write(|st| {
            if let Some(s) = st.sessions.get_mut(&h) {
                s.origin.machine = "box".into();
            }
        });
    }
    w.advance(1000);
    let done_when = if way.code { "it stays put" } else { "nothing in the repo changes; mocks on a canvas" };
    ends(w, &l, &format!("ITEM: bug | Header jumps | done when: {done_when}\nROUTE: #new -> cue-teams | why: it made the header"));
    w.advance(1000);
    let id = item(w, &project, "Header jumps")["id"].as_str().unwrap().to_string();
    let brief = sent_to(w, &h).into_iter().rev().find(|t| t.contains(&format!("Desk item #{id}"))).expect("routed to it");
    takes(w, &h, &brief);
    if way.code {
        let f = dir.join("a.txt").to_string_lossy().to_string();
        says(w, &h, super::team::writes("toolu_A", "agentA", "fixer", &[f]));
    }
    ends(w, &h, &format!("First answer.\nDONE: #{id}\nCHECK: #{id} | Where: the header | Do: scroll | Expect: it stays"));
    let it = item(w, &project, "Header jumps");
    assert!(matches!(it["state"].as_str(), Some("to_check" | "finishing")), "{way:?}: {it}");
    assert_eq!(said(w, &project), vec!["First answer."], "{way:?}");
    (project, id, h, l)
}

/// The lead routes item `id` back to its holder with what's left.
fn lead_sends_back(w: &World, l: &str, id: &str, why: &str) {
    w.advance(1000);
    ends(w, l, &format!("ROUTE: #{id} -> cue-teams | why: {why}"));
}

/// #2095, as it happened: to check, its holder takes the lead's note and redoes it; while it works the lead routes the
/// item back to it (the reroute waits for its turn to end); its turn ends with new words and DONE. Those words are its
/// answer, not the first round's, and the first round's stay in its history.
#[test]
fn a_done_said_after_a_send_back_mid_turn_keeps_its_answer() {
    let w = World::new();
    let way = Way { agent: "claude", there: true, code: false };
    let (project, id, h, l) = to_check(&w, way);
    takes(&w, &h, &format!("Note from the Desk lead on Desk item #{id}: the scope changed; redo it for the new scope."));
    lead_sends_back(&w, &l, &id, "the scope changed: redo it for the new scope");
    assert_eq!(item(&w, &project, "Header jumps")["state"], "working");
    w.advance(1000);
    ends(&w, &h, &format!("Second answer: redone for the new scope.\nDONE: #{id}"));
    assert_eq!(said(&w, &project), vec!["First answer.", "Second answer: redone for the new scope."]);
}

/// Item `id` as SHOW: #<id> tells the lead.
fn shown(w: &World, project: &str, id: &str) -> String {
    w.hub().read(|st| crate::desk::hub::lead::run::item_in_full(st, project, id)).expect("on the Desk")
}

/// Every way an item is held, each sent back twice: once by you between turns, once by the lead while its holder works.
/// Each round's DONE words are its newest answer, the earlier ones kept before them, and nothing waits for an answer.
#[test]
fn each_round_keeps_its_answer_however_it_was_sent_back() {
    for agent in ["claude", "codex", "pi"] {
        for there in [false, true] {
            for code in [false, true] {
                // Code worked on another machine lands from its branch there: its own test, below.
                if there && code {
                    continue;
                }
                let way = Way { agent, there, code };
                let w = World::new();
                let (project, id, h, l) = to_check(&w, way);
                // Sent back by you, its holder free: it takes the send-back as its next turn.
                if item(&w, &project, "Header jumps")["state"] == "to_check" {
                    w.hub().desk_item_act(&id, "send_back", "It still jumps on a small window").unwrap();
                    w.settle();
                } else {
                    lead_sends_back(&w, &l, &id, "it still jumps on a small window");
                }
                let it = item(&w, &project, "Header jumps");
                assert_eq!(it["answer_due"], true, "{way:?}: sent back, its answer is due: {it}");
                let back = sent_to(&w, &h).into_iter().rev().find(|t| t.contains(&format!("#{id}"))).expect("sent back");
                takes(&w, &h, &back);
                w.advance(1000);
                ends(&w, &h, &format!("Second answer.\nDONE: #{id}"));
                assert_eq!(said(&w, &project), vec!["First answer.", "Second answer."], "{way:?}");
                assert_eq!(item(&w, &project, "Header jumps")["answer_due"], Value::Null, "{way:?}");
                // Sent back by the lead while its holder is mid-turn on a note.
                takes(&w, &h, &format!("Note from the Desk lead on Desk item #{id}: one more thing."));
                lead_sends_back(&w, &l, &id, "one more thing");
                w.advance(1000);
                ends(&w, &h, &format!("Third answer.\nDONE: #{id}"));
                assert_eq!(said(&w, &project), vec!["First answer.", "Second answer.", "Third answer."], "{way:?}");
                let it = item(&w, &project, "Header jumps");
                assert_eq!(it["answer_due"], Value::Null, "{way:?}: {it}");
                // SHOW gives the answer of work with no code to land (#1584): code is checked by trying it.
                if !code && it["state"] == "to_check" {
                    assert!(shown(&w, &project, &id).contains("its answer: \"Third answer.\""), "{way:?}: {}", shown(&w, &project, &id));
                }
            }
        }
    }
}

/// A DONE said while the item is already to check, or still finishing, is its newest answer too; the item stays where
/// it was.
#[test]
fn a_done_said_while_to_check_or_finishing_is_its_answer() {
    for state in ["to_check", "finishing"] {
        let w = World::new();
        let way = Way { agent: "claude", there: false, code: false };
        let (project, id, h, _) = to_check(&w, way);
        w.hub().write(|st| {
            if let Some(it) = st.desk.item_mut(&id) {
                it.state = state.into();
            }
        });
        takes(&w, &h, &format!("Note from the Desk lead on Desk item #{id}: look again at the narrow window."));
        w.advance(1000);
        ends(&w, &h, &format!("Looked again: it holds on a narrow window too.\nDONE: #{id}"));
        assert_eq!(said(&w, &project), vec!["First answer.", "Looked again: it holds on a narrow window too."], "{state}");
        assert_eq!(item(&w, &project, "Header jumps")["state"], state);
    }
}

/// Options from an older answer don't stay on offer: a send-back clears them and SHOW says the new answer isn't in
/// yet; a DONE that offers none leaves none, one that offers its own has those.
#[test]
fn options_and_show_follow_the_latest_answer() {
    let w = World::new();
    let way = Way { agent: "claude", there: false, code: false };
    let (project, id, h, l) = to_check(&w, way);
    let opts = |w: &World| item(w, &project, "Header jumps")["next"].as_array().map(|n| n.iter().map(|x| x["option"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>()).unwrap_or_default();
    // Its options this round.
    takes(&w, &h, &format!("Note from the Desk lead on Desk item #{id}: give options."));
    ends(&w, &h, &format!("A: pinned. B: sticky.\nIF PICKED: #{id} | A | task | Pin it | you'll see: it stays | done when: pinned | by: me\nIF PICKED: #{id} | B | task | Stick it | you'll see: it sticks | done when: sticky | by: me\nDONE: #{id}"));
    assert_eq!(opts(&w), vec!["A", "B"]);
    lead_sends_back(&w, &l, &id, "drop the limits");
    assert!(opts(&w).is_empty(), "sent back: the old options go");
    assert!(!shown(&w, &project, &id).contains("its answer:"), "no older answer as its answer: {}", shown(&w, &project, &id));
    let back = sent_to(&w, &h).into_iter().rev().find(|t| t.contains(&format!("#{id}"))).expect("sent back");
    takes(&w, &h, &back);
    ends(&w, &h, &format!("C: one sentence to start.\nIF PICKED: #{id} | C | task | Start by chat | you'll see: one sentence | done when: chat starts it | by: me\nDONE: #{id}"));
    assert_eq!(opts(&w), vec!["C"], "its own options");
    assert!(shown(&w, &project, &id).contains("its answer: \"C: one sentence to start.\""), "{}", shown(&w, &project, &id));
    // A later DONE that offers none: none on offer.
    takes(&w, &h, &format!("Note from the Desk lead on Desk item #{id}: just do C."));
    ends(&w, &h, &format!("Did C.\nDONE: #{id}"));
    assert!(opts(&w).is_empty(), "{:?}", opts(&w));
}

/// Code worked on another machine, landed from its branch there: sent back by you, then by the lead mid-turn, each
/// round's DONE words are its newest answer, and each round's work lands.
#[test]
fn each_round_on_another_machine_with_code_keeps_its_answer() {
    use super::desk_remote::{done_there, routed_there, works_there};
    let w = World::new();
    let ((dir, _bare, there, project, id, h), _ssh) = routed_there(&w);
    let l = super::desk::desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    let done = |answer: &str| done_there(&there, &id).replacen("Fixed.", answer, 1);
    works_there(&there, &id, "a.txt", "a\n", "first go");
    ends(&w, &h, &done("First answer."));
    assert_eq!(item(&w, &project, "Header jumps")["state"], "to_check");
    w.hub().desk_item_act(&id, "send_back", "It still jumps on a small window").unwrap();
    w.settle();
    let back = sent_to(&w, &h).into_iter().rev().find(|t| t.contains(&format!("#{id}"))).expect("sent back");
    takes(&w, &h, &back);
    works_there(&there, &id, "b.txt", "b\n", "second go");
    ends(&w, &h, &done("Second answer."));
    assert_eq!(said(&w, &project), vec!["First answer.", "Second answer."]);
    takes(&w, &h, &format!("Note from the Desk lead on Desk item #{id}: one more thing."));
    lead_sends_back(&w, &l, &id, "one more thing");
    works_there(&there, &id, "c.txt", "c\n", "third go");
    w.advance(1000);
    ends(&w, &h, &done("Third answer."));
    assert_eq!(said(&w, &project), vec!["First answer.", "Second answer.", "Third answer."]);
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["answer_due"].as_bool()), (Some("to_check"), None), "{it}");
    assert!(super::team::git(&dir, &["log", "--name-only", "--format="]).contains("c.txt"), "the third round's work landed");
}

/// An item left as #2095 was, before this was fixed: to check after a later DONE whose words weren't kept. Opened
/// again, Cue takes those words from its holder's thread; with them gone from it, it says the answer isn't in instead
/// of showing the older one.
#[test]
fn an_item_whose_last_done_kept_no_answer_gets_it_back_from_its_session() {
    for kept in [true, false] {
        let mut w = World::new();
        let way = Way { agent: "claude", there: false, code: false };
        let (project, id, h, _) = to_check(&w, way);
        takes(&w, &h, &format!("Note from the Desk lead on Desk item #{id}: redo it."));
        w.advance(1000);
        ends(&w, &h, &format!("Second answer.\nDONE: #{id}"));
        // As it was before: the second DONE a round of its own (your words in its session reopened it), its words not
        // kept.
        assert_eq!(item(&w, &project, "Header jumps")["checks"].as_array().map(Vec::len), Some(2));
        w.hub().write(|st| {
            if !kept {
                if let Some(s) = st.sessions.get_mut(&h) {
                    s.thread.retain(|e| !e.text.contains("Second answer."));
                }
            }
            let it = st.desk.item_mut(&id).unwrap();
            it.said.pop();
            crate::db::desk_put_item(it);
        });
        w.relaunch();
        let it = item(&w, &project, "Header jumps");
        if kept {
            assert_eq!(said(&w, &project), vec!["First answer.", "Second answer."], "{it}");
            assert_eq!(it["answer_due"], Value::Null, "{it}");
        } else {
            assert_eq!(said(&w, &project), vec!["First answer."], "its history kept: {it}");
            assert_eq!(it["answer_due"], true, "{it}");
            assert!(shown(&w, &project, &id).contains("its new answer isn't in yet"));
        }
    }
}
