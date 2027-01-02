//! Each rule shown something wrong, and the same moment put right: a rule that never fails would prove nothing.

use super::rules::{broken, Seen, SeenItem, RULES};
use super::truth::{Agent, Helper, Said, Truth, Wish, Yours};
use crate::clock::fake::Fake;
use serde_json::{json, Value};

const IDLE: &str = "working with nothing running, or stopped while at work";

/// A moment: one item at work, its session mid-turn; the clock stands still but where a test moves it.
struct Moment {
    clock: Fake,
    seen: Seen,
    t: Truth,
}

impl Drop for Moment {
    fn drop(&mut self) {
        Fake::uninstall();
    }
}

fn moment() -> Moment {
    let clock = Fake::frozen(1_800_000_000_000);
    clock.install();
    let mut t = Truth::default();
    t.wish(1, None);
    t.wishes.get_mut(&1).unwrap().items.insert("5".into());
    t.agents.insert("s1".into(), Agent { mid_turn: true, ..Default::default() });
    let mut m = Moment { clock, seen: Seen { lead: "lead".into(), ..Default::default() }, t };
    m.item("working", "working", json!({ "holder": { "sid": "s1" } }));
    m.session("working");
    m
}

impl Moment {
    fn item(&mut self, kept: &str, shown: &str, more: Value) {
        let mut it = json!({ "id": "5", "title": "Header jumps", "state": shown });
        it.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.seen.items = vec![SeenItem { id: "5".into(), wish: Some(1), shown: it, kept: kept.into(), saved: kept.into(), waits: false, lost: None }];
    }

    fn session(&mut self, state: &str) {
        self.seen.sessions = vec![json!({ "session_id": "s1", "name": "header", "state": state })];
    }

    fn says(&mut self, sid: &str, text: &str, step: usize) {
        let at = crate::clock::now_ms();
        self.t.said.push(Said { sid: sid.into(), lead: sid == "lead", text: text.into(), step, at, read: true, dropped: false });
    }

    fn wish(&mut self) -> &mut Wish {
        self.t.wishes.get_mut(&1).unwrap()
    }

    fn agent(&mut self) -> &mut Agent {
        self.t.agents.get_mut("s1").unwrap()
    }

    /// The rules broken now and after `minutes` more.
    fn after(&mut self, minutes: u64) -> Vec<&'static str> {
        let mut out: Vec<&str> = broken(&self.seen, &mut self.t).iter().map(|f| f.rule).collect();
        self.clock.advance(minutes * 60_000);
        out.extend(broken(&self.seen, &mut self.t).iter().map(|f| f.rule));
        out.dedup();
        out
    }
}

/// Every rule's name is its own, and a quiet moment breaks none.
#[test]
fn a_plain_moment_breaks_nothing() {
    assert!(moment().after(120).is_empty());
    let names: std::collections::BTreeSet<_> = RULES.iter().map(|(n, _)| n).collect();
    assert_eq!(names.len(), RULES.len());
}

#[test]
fn the_same_notice_again_is_wrong_until_something_happened_to_what_its_about() {
    let stuck = |n: usize| format!("(Cue) Your background agent \"Look into it\" has been quiet for {n} min: it looks stuck.");
    let mut m = moment();
    m.agent().helpers.push(Helper { id: "h1".into(), desc: "Look into it".into(), lives: true, stopped: false });
    m.says("s1", &stuck(15), 3);
    assert!(m.after(1).is_empty());
    m.says("s1", &stuck(16), 4);
    assert_eq!(m.after(1), ["said again with nothing new"]);
    m.t.touched.insert("Look into it".into(), 2);
    m.says("s1", &stuck(15), 6);
    assert!(m.after(1).is_empty(), "it wrote again, and went quiet again");
    // The same words about another item are another notice.
    m.wish().asked = 2;
    m.wish().items.insert("15".into());
    m.says("lead", "#5 (Header) stopped", 7);
    m.says("lead", "#15 (Footer) stopped", 7);
    assert!(!m.after(1).contains(&"said again with nothing new"));
}

#[test]
fn one_message_gives_an_item_once_and_two_give_two() {
    let mut m = moment();
    m.wish().items.insert("9".into());
    assert_eq!(m.after(0), ["one message, the same item twice"]);
    m.wish().asked = 2;
    assert!(m.after(0).is_empty());
}

#[test]
fn what_is_shown_is_what_is_kept_but_where_thats_meant() {
    let holder = json!({ "sid": "s1" });
    let mut m = moment();
    m.item("working", "to_check", json!({ "holder": holder }));
    assert_eq!(m.after(0), ["shown differs from the record"]);
    // Shown as needing you while the record says working: meant once its session ended its turn on a question…
    m.wish().question = Some("On small screens too?".into());
    m.item("working", "needs_you", json!({ "holder": holder, "latest": "On small screens too?" }));
    assert_eq!(m.after(0), ["shown differs from the record"], "its session is still at work");
    m.agent().mid_turn = false;
    m.session("waiting");
    assert!(m.after(30).is_empty());
    // …and wrong with none.
    m.wish().question = None;
    assert_eq!(m.after(5), ["shown differs from the record", "needs you with nothing to answer"]);
    m.item("working", "needs_you", json!({ "holder": holder, "latest": "" }));
    assert!(m.after(0).contains(&"shown differs from the record"));
    m.item("working", "working", json!({ "holder": holder }));
    m.session("working");
    m.agent().mid_turn = true;
    m.seen.items[0].saved = "queued".into();
    assert_eq!(m.after(3), ["shown differs from the record"], "its database has it elsewhere");
}

/// Meant while the permission, the lead's question or the stopped step asks you something, and no longer.
#[test]
fn needing_you_ends_with_what_it_needs_you_for() {
    let holder = json!({ "sid": "s1" });
    let over = ["shown differs from the record", "needs you with nothing to answer"];
    let mut m = moment();
    m.item("working", "needs_you", json!({ "holder": holder, "ask": { "id": "p1" } }));
    m.wish().permit = Some(("r1".into(), "s1".into()));
    assert!(m.after(30).is_empty(), "a permission is open");
    m.wish().permit = None;
    assert_eq!(m.after(3), over, "answered, or gone with its session");
    m.t.since.clear();
    m.seen.cards = vec![json!({ "tool_input": { "desk_item": "5" } })];
    assert!(m.after(30).is_empty(), "the lead asks about it");
    m.seen.cards = vec![json!({ "tool_input": { "desk_item": "6" } })];
    assert_eq!(m.after(3), over, "the card that's left is about another item");
    m.t.since.clear();
    let step = json!({ "holder": holder, "finish": { "step": "check", "question": "Its check failed. Run it again?" } });
    m.item("finishing", "needs_you", step.clone());
    assert!(m.after(30).is_empty(), "the step asks");
    m.item("finishing", "needs_you", json!({ "holder": holder, "finish": { "step": "landing", "question": "" } }));
    assert_eq!(m.after(3), over, "the step moved on");
    m.t.since.clear();
    m.item("working", "needs_you", step);
    assert_eq!(m.after(3), over, "it's back at work, and the step's question is old");
}

#[test]
fn a_message_of_yours_gets_there_once_or_says_why_not() {
    let words = "Look again (yours 1)";
    let mut m = moment();
    m.t.yours.push(Yours { words: words.into(), to: "s1".into(), to_lead: false, refused: false, said_unsent: false });
    assert_eq!(m.after(11), ["your message twice, or lost"]);
    m.seen.sessions[0]["thread"] = json!([{ "role": "you", "text": words, "unsent": true }]);
    assert!(m.after(600).is_empty(), "its chat says it didn't go");
    m.seen.sessions[0]["thread"] = json!([{ "role": "you", "text": words, "pending": true }]);
    assert_eq!(m.after(61), ["your message twice, or lost"], "on its way for good");
    m.says("s1", &format!("About #5 (Header jumps): {words}"), 1);
    m.says("s2", &format!("Desk item #5\n> {words}"), 1);
    assert!(m.after(61).is_empty(), "there, and quoted in a brief");
    m.says("s1", words, 2);
    assert_eq!(m.after(0), ["your message twice, or lost"]);
}

#[test]
fn nothing_says_working_with_nothing_running() {
    let mut m = moment();
    m.agent().mid_turn = false;
    assert_eq!(m.after(4), [IDLE]);
    m.session("waiting");
    assert_eq!(m.after(4), [IDLE], "the item still says so");
    m.item("working", "working", json!({ "holder": { "sid": "s1" }, "stopped": true }));
    assert!(m.after(4).is_empty());
    m.session("stopped");
    m.agent().mid_turn = true;
    assert_eq!(m.after(4), [IDLE]);
}

#[test]
fn a_stopped_helper_isnt_counted() {
    let mut m = moment();
    let helper = |id: &str, lives| Helper { id: id.into(), desc: "Look".into(), lives, stopped: !lives };
    m.agent().mid_turn = false;
    m.agent().helpers = vec![helper("h1", false), helper("h2", true)];
    m.session("agent");
    m.seen.sessions[0]["helpers"] = json!(1);
    assert!(m.after(30).is_empty());
    m.seen.sessions[0]["helpers"] = json!(2);
    assert_eq!(m.after(4), ["a stopped helper counted"]);
}

#[test]
fn a_finished_item_lands_or_says_what_it_waits_for() {
    let mut m = moment();
    m.wish().said_done = Some(1);
    m.item("finishing", "finishing", json!({ "holder": { "sid": "s1" }, "finish": { "step": "landing" } }));
    assert_eq!(m.after(31), ["finished, and neither lands nor says why"]);
    m.item("finishing", "finishing", json!({ "holder": { "sid": "s1" }, "finish": { "step": "landing", "wait": "another item lands first" } }));
    assert!(m.after(31).is_empty());
    // Back at work, its session at its prompt: only with what it waits for said.
    m.agent().mid_turn = false;
    m.session("waiting");
    m.item("working", "working", json!({ "holder": { "sid": "s1" } }));
    assert!(m.after(31).contains(&"finished, and neither lands nor says why"));
    m.item("working", "working", json!({ "holder": { "sid": "s1" }, "waiting": "the connection" }));
    assert!(m.after(31).is_empty());
}

#[test]
fn an_answered_question_stays_answered() {
    let mut m = moment();
    m.t.answered.push("Which page?".into());
    assert!(m.after(5).is_empty());
    m.seen.cards = vec![json!({ "tool_input": { "questions": [{ "question": "Which page?" }] } })];
    assert_eq!(m.after(2), ["an answered question is back"]);
}

#[test]
fn a_number_is_one_items_for_good() {
    let mut m = moment();
    m.t.wish(2, None);
    assert!(m.after(0).is_empty());
    m.t.reused.push(("5".into(), 1, 2));
    assert_eq!(m.after(0), ["one number, two items"]);
}

#[test]
fn what_the_lead_asked_is_there_to_answer() {
    let mut m = moment();
    m.t.lead_question = Some("Which page?".into());
    m.seen.cards = vec![json!({ "tool_input": { "questions": [{ "question": "Which page?" }] } })];
    assert!(m.after(5).is_empty());
    m.seen.cards.clear();
    assert_eq!(m.after(4), ["a question to you is nowhere"]);
}

/// A known fault is known by what brought it on too: the same one come another way is new.
#[test]
fn a_known_fault_hides_only_its_own() {
    // A row of its own, as known.rs has them: those come and go with what's open.
    let rule = "working with nothing running, or stopped while at work";
    let rows = [super::known::Known { item: "#1", rule, says: &["stopped since Cue was restarted", "a helper of its is at work"] }];
    let mut m = moment();
    m.t.agents.get_mut("s1").unwrap().mid_turn = false;
    m.agent().helpers.push(Helper { id: "h1".into(), desc: "Look".into(), lives: true, stopped: false });
    m.item("working", "working", json!({ "holder": { "sid": "s1" }, "stopped": true }));
    m.session("stopped");
    m.after(4);
    let f = broken(&m.seen, &mut m.t);
    assert_eq!((f.len(), super::known::among(&rows, &f[0])), (1, None), "{f:?}");
    m.t.since.clear();
    m.t.restarted.push(crate::clock::now_ms());
    m.after(4);
    let f = broken(&m.seen, &mut m.t);
    assert_eq!((f.len(), super::known::among(&rows, &f[0])), (1, Some("#1")), "{f:?}");
    let other = [super::known::Known { rule: "work gone", ..rows[0] }];
    assert_eq!(super::known::among(&other, &f[0]), None, "another rule's");
}

#[test]
fn an_item_nobody_has_says_why() {
    let mut m = moment();
    m.item("queued", "queued", json!({ "holder": null }));
    assert_eq!(m.after(16), ["an item with nobody and no reason"]);
    m.item("queued", "queued", json!({ "holder": null, "after": "4" }));
    assert!(m.after(60).is_empty());
}

#[test]
fn a_session_is_told_of_a_pause_only_while_there_is_one() {
    let mut m = moment();
    m.says("s1", "The Desk is paused. Stop at the next safe point", 1);
    assert_eq!(m.after(0), ["told what isn't so"]);
    m.t.stopped = true;
    m.says("s1", "The Desk is paused. Stop at the next safe point, now", 2);
    assert!(m.after(0).is_empty());
}

#[test]
fn an_item_is_quiet_only_since_you_sent_it_back() {
    let mut m = moment();
    let stuck = |n: u64| format!("#5 (Header) looks stuck: Header has shown no new output for {n} minutes while marked working on it.");
    m.t.sent_back.insert("#5".into(), crate::clock::now_ms());
    m.says("lead", &stuck(41), 1);
    assert_eq!(m.after(0), ["told what isn't so"]);
    let mut m = moment();
    m.t.sent_back.insert("#5".into(), crate::clock::now_ms() - 20 * 60_000);
    m.says("lead", &stuck(20), 1);
    assert!(m.after(0).is_empty());
}

#[test]
fn a_session_is_told_only_of_the_commit_it_named_last() {
    let told = "Desk item #5 (Header) waits for its branch: your DONE names commit abc1234, but desk/5 on box is at def5678.";
    let mut m = moment();
    m.t.agents.entry("s1".into()).or_default().last_end = Some(("r".into(), "DONE: #5 | branch: desk/5 | commit: def5678".into()));
    m.says("s1", told, 1);
    assert_eq!(m.after(0), ["told what isn't so"]);
    let mut m = moment();
    m.t.agents.entry("s1".into()).or_default().last_end = Some(("r".into(), "DONE: #5 | branch: desk/5 | commit: abc1234".into()));
    m.says("s1", told, 1);
    assert!(m.after(0).is_empty());
}

#[test]
fn a_session_that_runs_is_never_said_not_to_have_woken() {
    let mut m = moment();
    m.seen.sessions[0]["thread"] = json!([{ "role": "you", "text": "How far are you?", "unsent": true, "no_wake": true }]);
    assert!(m.after(0).is_empty(), "its process is gone: it really didn't");
    m.seen.running.push("s1".into());
    assert_eq!(m.after(0), ["said not to have woken, and it runs"]);
    m.seen.sessions[0]["thread"] = json!([{ "role": "you", "text": "How far are you?", "pending": true, "step": "connection" }]);
    assert!(m.after(0).is_empty());
}

#[test]
fn the_leads_chat_has_no_more_notices_than_things_happened() {
    let mut m = moment();
    for (n, part) in ["a", "b", "c", "d", "e"].into_iter().enumerate() {
        m.says("lead", &format!("Part {part} of it"), n);
    }
    assert_eq!(m.after(0), ["the lead's chat filled with notices"]);
    m.t.acted.push(crate::clock::now_ms());
    assert!(m.after(0).is_empty());
}

#[test]
fn work_is_never_gone() {
    let mut m = moment();
    m.seen.items[0].lost = Some("header.txt is nowhere".into());
    assert_eq!(m.after(0), ["work gone"]);
}

#[test]
fn what_you_started_goes_on_until_its_lead_moves_it_on_purpose() {
    let mut m = moment();
    m.item("queued", "queued", json!({ "holder": null, "after": "4" }));
    assert!(m.after(5).is_empty(), "nobody started it");
    m.t.you_started.insert("5".into(), 0);
    assert_eq!(m.after(0), ["your start undone"]);
    m.item("working", "working", json!({ "holder": { "sid": "s1" } }));
    assert!(m.after(5).is_empty());
    m.says("s1", "Desk item #5 (Header jumps) has moved to a new session: stop work on it.", 2);
    assert_eq!(m.after(0), ["your start undone"]);
    m.t.you_started.clear();
    m.says("s1", "Desk item #5 (Header jumps) has moved to menu: stop work on it.", 3);
    assert!(m.after(0).is_empty(), "moved on purpose");
}
