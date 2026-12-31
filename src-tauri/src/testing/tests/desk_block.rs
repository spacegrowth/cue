//! The Desk block a lead reads (#818, desk/hub/lead/run.rs, block.rs): items to route, at work, finishing or paused in
//! full and the rest one line; cold sessions too big for new work that hold nothing counted; the rules only in a lead's
//! first message and after a compaction; then only what changed, the whole block again every 20 messages or when asked.

use super::desk::{ends, holder, new_lead, second, sent_to};
use crate::clock::now_ms;
use crate::testing::World;
use serde_json::json;

const DONE_WHEN: &str = "the header keeps its place while the list scrolls under it on every Desk page, in light and dark, with a test that scrolls a 200-item list and checks the header's top edge each frame; cargo test for desk_view passes and nothing else in the window moves";
const SEE: &str = "The header stays at the top as you scroll a long list of items, and nothing under it jumps or flickers.";

/// The last message lead `d` was sent.
fn last(w: &World, d: &str) -> String {
    sent_to(w, d).pop().unwrap_or_default()
}

/// Message `m` carries only what changed.
fn changes_only(m: &str) -> bool {
    m.lines().next().is_some_and(|l| l.ends_with(" changes=\"only\">"))
}

/// Message `m` carries the whole block.
fn is_whole(m: &str) -> bool {
    m.starts_with("<desk ") && !changes_only(m)
}

/// The block of message `m`.
fn block(m: &str) -> &str {
    m.split_once("</desk>").map_or(m, |(b, _)| b)
}

/// You write `text` to `project`'s lead `d`; the message it was sent.
fn say(w: &World, project: &str, d: &str, text: &str) -> String {
    crate::ipc::desk_send_with(w.hub(), project, text).unwrap();
    w.settle();
    // With no block when nothing changed (#820): the words alone.
    let m = sent_to(w, d).into_iter().rev().find(|m| m == text || m.ends_with(&format!("</desk>\n\n{text}"))).unwrap_or_default();
    ends(w, d, "Noted.");
    m
}

/// Session `sid`'s cache ran out (`cold`) or holds for an hour, at `tokens`.
fn cache(w: &World, sid: &str, cold: bool, tokens: u64) {
    let until = if cold { now_ms() - 60_000 } else { now_ms() + 3_600_000 };
    w.hub().write(|st| st.insight.insert(sid.to_string(), json!({ "tokens": tokens, "until_ms": until })));
}

/// Item `id`'s state set to `state`, held by `sid` (or nobody).
fn set_item(w: &World, id: &str, state: &str, sid: Option<&str>) {
    w.hub().write(|st| {
        let holder = sid.map(|s| crate::desk::model::Holder { kind: "session".into(), sid: s.into(), name: st.sessions.get(s).map(crate::desk::hub::core::desk::shown_name).unwrap_or_default(), ..Default::default() });
        let it = st.desk.item_mut(id).unwrap();
        it.state = state.into();
        it.holder = holder;
    });
}

#[test]
fn a_busy_desk_of_forty_items_and_seventy_sessions_fits_in_about_twelve_thousand_characters() {
    let w = World::new();
    let (first, project) = holder(&w);
    let mut sids = vec![first];
    for i in 1..70 {
        sids.push(second(&w, &format!("cue-s{i}")));
    }
    let d = new_lead(&w, &project);
    // 47 cold and too big for new work (200k and up, #1291), 23 warm.
    for (i, s) in sids.iter().enumerate() {
        cache(&w, s, i < 47, 220_000 + i as u64 * 1000);
    }
    // 40 items: 2 to route, 3 at work, 15 queued, 20 to check; the ones held go to the first sessions, 12 of them cold.
    let mut ids = vec![];
    for i in 0..40 {
        let it = w.hub().desk_add_with(&project, "feature", &format!("Item {i}: the header stays put when the list scrolls"), SEE, DONE_WHEN, None, &[]).unwrap();
        ids.push(it.id);
    }
    for (i, id) in ids.iter().enumerate() {
        match i {
            0..2 => {}
            2..5 => set_item(&w, id, "working", Some(&sids[35 + i])),
            5..20 => set_item(&w, id, "queued", None),
            _ => set_item(&w, id, "to_check", Some(&sids[if i < 32 { 35 + i - 20 } else { 47 + i - 32 }])),
        }
    }
    let m = say(&w, &project, &d, "What's next?");
    let b = block(&m);
    // 12,100 since How they write (#1741) put its line in every block; 12,200 since ABOUT (#2088) is one of the basic lines.
    assert!(b.len() < 12_200, "{} characters:\n{b}", b.len());
    // To route and at work: in full. Queued and to check: one line.
    for id in &ids[0..5] {
        let line = b.lines().find(|l| l.starts_with(&format!("- #{id} "))).unwrap_or_else(|| panic!("no #{id}: {b}"));
        assert!(line.contains(DONE_WHEN) && line.contains(SEE), "{line}");
    }
    for id in &ids[5..] {
        let line = b.lines().find(|l| l.starts_with(&format!("- #{id} "))).unwrap_or_else(|| panic!("no #{id}: {b}"));
        assert!(!line.contains(DONE_WHEN) && !line.contains(SEE), "{line}");
    }
    // Cold sessions holding an item stay listed; cold ones holding nothing are a count.
    assert!(b.contains("Also 35 cold sessions too big for new work, holding nothing"), "{b}");
    for s in &sids[35..55] {
        let id: String = s.chars().take(8).collect();
        assert!(b.contains(&format!("sid:{id}")), "{id} listed: {b}");
    }
    // The 15 warm ones holding nothing: the latest 5 listed, the rest a count (#1378).
    assert_eq!(sids[55..70].iter().filter(|s| b.contains(&format!("sid:{}", &s[..8]))).count(), 5, "{b}");
    assert!(b.contains("Also 10 older idle sessions: not listed (SHOW: desk lists them all)."), "{b}");
    for s in &sids[..35] {
        let id: String = s.chars().take(8).collect();
        assert!(!b.contains(&format!("sid:{id}")), "{id} counted, not listed");
    }
    // No crew or cache minutes on its rows (#818, #1019); the routing rules may speak of a cache (#995).
    assert!(b.lines().filter(|l| l.starts_with("- ")).all(|l| !l.contains("crew:") && !l.contains("cache ")), "{b}");
}

/// An item given to a session in the same second as that session's last reply (#1596): the reply came before it, so
/// the item isn't stopped on it. Its last change is kept to the second only; the busy Desk's size hung on which side of
/// a second its items fell.
#[test]
fn a_reply_from_the_second_an_item_was_handed_over_is_not_a_stop_on_it() {
    let w = World::new();
    let (h, project) = holder(&w);
    let d = new_lead(&w, &project);
    let a = w.hub().desk_add_with(&project, "bug", "Header jumps", SEE, DONE_WHEN, None, &[]).unwrap().id;
    set_item(&w, &a, "working", Some(&h));
    let replied = w.hub().read(|st| st.sessions.get(&h).and_then(|s| s.thread.iter().rev().find(|e| e.role == "agent").map(|e| e.at_ms))).expect("its reply");
    w.hub().write(|st| st.desk.item_mut(&a).unwrap().updated = replied / 1000);
    let m = say(&w, &project, &d, "how's it going?");
    let line = block(&m).lines().find(|l| l.starts_with(&format!("- #{a} "))).unwrap_or_else(|| panic!("no #{a}: {m}"));
    assert!(!line.contains("| stopped") && !line.contains("waits at its prompt"), "{line}");
    // A reply in a later second is one on it: stopped, with its words.
    w.hub().write(|st| st.desk.item_mut(&a).unwrap().updated = replied / 1000 - 1);
    let m = say(&w, &project, &d, "and now?");
    let line = block(&m).lines().find(|l| l.starts_with(&format!("- #{a} "))).unwrap_or_else(|| panic!("no #{a}: {m}"));
    assert!(line.contains("| stopped") && line.contains("waits at its prompt"), "{line}");
}

#[test]
fn a_cold_session_small_enough_to_wake_stays_listed() {
    let w = World::new();
    let (h, project) = holder(&w);
    let d = new_lead(&w, &project);
    let id: String = h.chars().take(8).collect();
    // Under 200k a cold session is small enough to wake for new work (#1291: it was 60k).
    cache(&w, &h, true, 150_000);
    assert!(block(&say(&w, &project, &d, "hi")).contains(&format!("sid:{id}")));
    cache(&w, &h, true, 205_000);
    let m = say(&w, &project, &d, "hi");
    assert!(!m.contains(&format!("sid:{id}")) && m.contains("Also 1 cold sessions"), "{m}");
}

#[test]
fn the_rules_go_in_the_first_message_and_again_after_a_compaction() {
    let w = World::new();
    let (_h, project) = holder(&w);
    let d = new_lead(&w, &project);
    let started = sent_to(&w, &d).pop().unwrap();
    assert!(started.contains(crate::desk::ROUTING_GUIDANCE), "{started}");
    // Its first message from you: the whole block with the rules (it was started with the block for no session yet).
    let one = say(&w, &project, &d, "one");
    assert!(one.contains(crate::desk::ROUTING_GUIDANCE) && !changes_only(&one), "{one}");
    let two = say(&w, &project, &d, "two");
    // Nothing changed since: no block at all (#820), so no rules either.
    assert!(!two.contains(crate::desk::ROUTING_GUIDANCE) && !is_whole(&two), "{two}");
    w.hub().write(|st| st.sessions.set_compacted(&d, now_ms() + 1));
    let three = say(&w, &project, &d, "three");
    assert!(three.contains(crate::desk::ROUTING_GUIDANCE) && !changes_only(&three), "{three}");
}

#[test]
fn the_name_line_says_never_the_owner_or_the_user() {
    let w = World::new();
    let (_h, project) = holder(&w);
    let d = new_lead(&w, &project);
    crate::owner::test_name::set(Some("Robin"));
    let m = say(&w, &project, &d, "hi");
    crate::owner::test_name::set(None);
    assert!(m.contains("call them Robin, or \"you\" when speaking to them; never \"the owner\" or \"the user\"."), "{m}");
    assert!(!m.contains("never \"Robin\""), "{m}");
}

#[test]
fn a_change_shows_in_the_very_next_message_and_nothing_else_does() {
    let w = World::new();
    let (h, project) = holder(&w);
    let d = new_lead(&w, &project);
    let a = w.hub().desk_add_with(&project, "bug", "Header jumps", SEE, DONE_WHEN, None, &[]).unwrap().id;
    let b = w.hub().desk_add_with(&project, "bug", "Footer cut off", SEE, DONE_WHEN, None, &[]).unwrap().id;
    set_item(&w, &b, "queued", None);
    say(&w, &project, &d, "first");
    let quiet = say(&w, &project, &d, "anything?");
    assert_eq!(quiet, "anything?", "nothing changed and it's about no item: no block at all");

    // A state change.
    set_item(&w, &b, "to_check", Some(&h));
    let m = say(&w, &project, &d, "and now?");
    assert!(block(&m).contains(&format!("- #{b} bug: Footer cut off | to check")), "{m}");
    assert!(!block(&m).contains(&format!("#{a} ")), "unchanged items aren't said again: {m}");

    // A new item.
    let c = w.hub().desk_add_with(&project, "task", "Dark mode", "", "", None, &[]).unwrap().id;
    let m = say(&w, &project, &d, "more?");
    assert!(block(&m).contains(&format!("Needs routing:\n")) && block(&m).contains(&format!("- #{c} task: Dark mode | new")), "{m}");

    // A session newly idle.
    let s = second(&w, "cue-late");
    let id: String = s.chars().take(8).collect();
    let m = say(&w, &project, &d, "who's free?");
    assert!(block(&m).contains(&format!("cue-late (sid:{id}, idle")), "{m}");

    // An item gone.
    w.hub().write(|st| st.desk.item_mut(&a).unwrap().state = "done".into());
    let m = say(&w, &project, &d, "done?");
    assert!(block(&m).contains(&format!("No longer listed: #{a} (done, dropped or moved)")), "{m}");
}

#[test]
fn an_item_at_work_says_what_its_session_is_doing_now_in_its_own_words() {
    let w = World::new();
    let (h, project) = holder(&w);
    let d = new_lead(&w, &project);
    let a = w.hub().desk_add_with(&project, "bug", "Header jumps", SEE, DONE_WHEN, None, &[]).unwrap().id;
    set_item(&w, &a, "working", Some(&h));
    // Read from its log by Cue (hub/activity.rs): nothing is sent to the session for it.
    let to_holder = sent_to(&w, &h).len();
    w.hub().write(|st| {
        let s = st.sessions.get_mut(&h).unwrap();
        s.state = "working".into();
        s.gist = "Run the sending tests".into();
    });
    let m = say(&w, &project, &d, "how's it going?");
    let line = block(&m).lines().find(|l| l.starts_with(&format!("- #{a} bug: Header jumps | working | held by "))).unwrap_or_default();
    assert!(line.contains(" | doing now: \"Run the sending tests\""), "{m}");
    // Its session moves on: the line changes with it.
    w.hub().write(|st| st.sessions.get_mut(&h).unwrap().gist = "Now wiring the receipts into the chat bubble".into());
    let m = say(&w, &project, &d, "and now?");
    assert!(block(&m).contains("doing now: \"Now wiring the receipts into the chat bubble\""), "{m}");
    assert_eq!(sent_to(&w, &h).len(), to_holder, "nothing went to its session");
}

#[test]
fn the_item_a_message_is_about_comes_in_full() {
    let w = World::new();
    let (h, project) = holder(&w);
    let d = new_lead(&w, &project);
    let a = w.hub().desk_add_with(&project, "bug", "Header jumps", SEE, DONE_WHEN, None, &[]).unwrap().id;
    set_item(&w, &a, "to_check", Some(&h));
    let m = say(&w, &project, &d, "plain");
    assert!(!m.contains(DONE_WHEN), "{m}");
    let m = say(&w, &project, &d, &format!("Is #{a} right?"));
    assert!(block(&m).contains("In full, as this message is about them:") && block(&m).contains(DONE_WHEN), "{m}");
}

#[test]
fn the_whole_block_comes_every_twenty_messages_and_when_the_lead_asks() {
    let w = World::new();
    let (h, project) = holder(&w);
    let d = new_lead(&w, &project);
    let a = w.hub().desk_add_with(&project, "bug", "Header jumps", SEE, DONE_WHEN, None, &[]).unwrap().id;
    set_item(&w, &a, "to_check", Some(&h));
    say(&w, &project, &d, "first");
    let mut whole = 0;
    for i in 0..crate::desk::hub::lead::block::FULL_EVERY {
        if is_whole(&say(&w, &project, &d, &format!("m{i}"))) {
            whole += 1;
        }
    }
    assert_eq!(whole, 1, "one whole block in twenty");

    // SHOW: #<id> tells it the item in full; SHOW: desk sends the whole block at once.
    ends(&w, &d, &format!("SHOW: #{a}"));
    let told = last(&w, &d);
    assert!(told.contains(&format!("#{a} in full, as you asked:")) && told.contains(DONE_WHEN), "{told}");
    // In the lead's chat: Cue's answer to its line, never your bubble (#837).
    let shown = w.hub().read(|st| st.sessions.thread(&d)).into_iter().rev().find(|e| e.role == "you" && e.text.contains(&format!("#{a} in full, as you asked:"))).expect("its copy in the chat");
    assert!(shown.cue && shown.kind == "answer", "{shown:?}");
    ends(&w, &d, "SHOW: desk");
    let told = last(&w, &d);
    assert!(told.contains("Your whole Desk block, as you asked") && !changes_only(&told) && told.contains("Other open items:"), "{told}");
    // Cue's answer to its line, as SHOW: #<id>'s (#909): never another Desk's band, which the lead's chat keeps.
    let whole = w.hub().read(|st| st.sessions.thread(&d)).into_iter().rev().find(|e| e.role == "you" && e.text.contains("Your whole Desk block, as you asked")).expect("its copy in the chat");
    assert!(whole.cue && whole.kind == "answer", "{whole:?}");
    assert!(!is_whole(&say(&w, &project, &d, "after")));
}

#[test]
fn an_item_waiting_on_you_shows_its_open_question_in_show_and_the_block() {
    // #1136: the question its session asked, with its choices, so the lead can answer it or bring it to you.
    let w = World::new();
    let (h, project) = holder(&w);
    let d = new_lead(&w, &project);
    let a = w.hub().desk_add_with(&project, "bug", "Header jumps", SEE, DONE_WHEN, None, &[]).unwrap().id;
    set_item(&w, &a, "working", Some(&h));
    w.session(&h).prompt("work on it");
    let _ask = w.session(&h).ask_question("Keep the old header style?", &["Keep it", "Use the new one"]);
    w.settle();
    let line = "its session asks: \"Keep the old header style?\" (choices: Keep it / Use the new one)";
    ends(&w, &d, &format!("SHOW: #{a}"));
    let told = last(&w, &d);
    assert!(told.contains("needs you") && told.contains(line), "{told}");
    ends(&w, &d, "SHOW: desk");
    let told = last(&w, &d);
    let row = told.lines().find(|l| l.starts_with(&format!("- #{a} "))).unwrap_or_default();
    assert!(row.contains("needs you") && row.contains(line), "{told}");
}

#[test]
fn show_lines_are_read() {
    use crate::desk::parse::{lines, Line};
    assert_eq!(lines("SHOW: #12 #13"), vec![Line::Show { ids: vec!["12".into(), "13".into()], desk: false }]);
    assert_eq!(lines("SHOW: desk"), vec![Line::Show { ids: vec![], desk: true }]);
    // #1580: one item's landing run again, by either word; INSTALL: main is still the whole Desk's.
    for l in ["RUN AGAIN: #225", "INSTALL: #225", "RUN AGAIN: #225 | why: its deploy never ran", "**RUN AGAIN:** #225"] {
        assert_eq!(lines(l), vec![Line::RunAgain { id: "225".into() }], "{l}");
    }
    assert_eq!(lines("INSTALL: main"), vec![Line::Install]);
    assert!(lines("RUN AGAIN: #225 #226").is_empty());
    assert_eq!(crate::desk::parse::unread_lines("RUN AGAIN: the deploy"), vec!["RUN AGAIN: the deploy".to_string()], "a RUN AGAIN Cue can't read is told");
    assert!(lines("SHOW: me everything").is_empty());
}

/// The block's last lines are those that fit the Desk's moment (#1032): the basic ones always; SPLIT, TITLE and
/// MERGE while an item waits for a route; LOOKS RIGHT once one is to check; the rest as they apply.
#[test]
fn the_block_names_only_the_lines_that_fit_the_moment() {
    let w = World::new();
    let (h, project) = holder(&w);
    let d = new_lead(&w, &project);
    let a = w.hub().desk_add_with(&project, "bug", "Header jumps", SEE, DONE_WHEN, None, &[]).unwrap().id;
    let m = say(&w, &project, &d, "first");
    let fits = fits_of(block(&m));
    for form in ["- ROUTE: #<id>", "- NOTE: #<id>", "- ITEM: ", "- SEE: #<id>", "- DONE: #<id>", "- ASK: ", "- SPLIT: #<id>", "- TITLE: #<id>", "- MERGE: #<id>"] {
        assert!(fits.contains(form), "{form}: {fits}");
    }
    for form in ["LOOKS RIGHT: #<id>", "TAKE COPY: #<id>", "HOLD: #<id>", "UNPARK: #<id>", "LAND FIRST: #<id>", "ANSWER: #<id>"] {
        assert!(!fits.contains(form), "{form} doesn't fit yet: {fits}");
    }

    // It's to check: SPLIT and TITLE no longer fit, LOOKS RIGHT does; MERGE still does.
    set_item(&w, &a, "to_check", Some(&h));
    let m = say(&w, &project, &d, "and now?");
    assert!(changes_only(&m), "{m}");
    assert!(block(&m).contains("- LOOKS RIGHT: #<id>"), "{m}");
    assert!(block(&m).contains("the SPLIT line") && block(&m).contains("the TITLE line") && !block(&m).contains("the MERGE line"), "{m}");
    let whole = w.hub().desk_summary(&project, &d, false).0;
    let fits = fits_of(&whole);
    assert!(fits.contains("- LOOKS RIGHT: #<id>") && fits.contains("- MERGE: #<id>") && !fits.contains("- SPLIT: #<id>"), "{fits}");
    assert!(fits.contains("- ROUTE: #<id>") && fits.contains("- ASK: "), "the basic ones stay: {fits}");
}

/// The lines under "Lines that fit now" in block `b`, up to the first blank line (the rules may follow).
fn fits_of(b: &str) -> String {
    let (_, rest) = b.split_once(crate::desk::hub::lead::fits::HEADING).unwrap_or_else(|| panic!("no lines that fit: {b}"));
    rest.trim_start_matches('\n').lines().take_while(|l| l.starts_with("- ")).collect::<Vec<_>>().join("\n")
}
