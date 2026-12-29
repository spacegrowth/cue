//! Each line of a lead or a holder is carried out once, across Cue's restarts (#2073, hub/turn_once.rs). A turn's end
//! read again does nothing, and a turn that goes on after a restart (a background task woke it, with no new prompt)
//! carries out only what it wrote since. A line said again in a new turn is a new line.

use super::desk::{desk, holder, item, new_lead, sent_to};
use crate::hosted::HostedEvent;
use crate::testing::{Transcript, World};

/// Session `sid`'s log.
fn log(w: &World, sid: &str) -> Transcript {
    Transcript::at(w.hub().session_origin(sid).unwrap().transcript_path)
}

/// Session `sid` takes `prompt` and writes `text`, its turn still going.
fn writes(w: &World, sid: &str, prompt: &str, text: &str) {
    w.advance(1000);
    log(w, sid).prompt(prompt);
    w.hosted_says(sid, HostedEvent::Taken { text: prompt.into() });
    goes_on(w, sid, text);
}

/// It writes `text` in the turn it's in.
fn goes_on(w: &World, sid: &str, text: &str) {
    w.advance(1000);
    log(w, sid).assistant(text);
    w.hosted_says(sid, HostedEvent::Said { text: text.into(), agent: None });
}

/// Its turn ends on `text`. `unprompted`: a background task of its own had started this part of it.
fn ends(w: &World, sid: &str, text: &str, unprompted: bool) {
    w.hosted_says(sid, HostedEvent::TurnEnded { text: text.into(), failed: false, cost_usd: 0.0, unprompted });
    w.settle();
}

/// How many of the messages sent to `sid` have `words` in them.
fn told(w: &World, sid: &str, words: &str) -> usize {
    sent_to(w, sid).iter().filter(|t| t.contains(words)).count()
}

/// An item at work with a holder, and the Desk's lead: (project, lead, holder, item). All of it kept by cue-host.
fn at_work(w: &World) -> (String, String, String, String) {
    let (h, project) = holder(w);
    let l = new_lead(w, &project);
    writes(w, &l, "file the header bug", "ITEM: bug | Header jumps\nROUTE: #new -> cue-teams | why: it knows");
    ends(w, &l, "ITEM: bug | Header jumps\nROUTE: #new -> cue-teams | why: it knows", false);
    let id = item(&desk(w, &project), "Header jumps")["id"].as_str().unwrap().to_string();
    writes(w, &h, &format!("Desk item #{id}: Header jumps"), "On it.");
    for sid in [&h, &l] {
        w.hosted.under_host(sid);
    }
    (project, l, h, id)
}

#[test]
fn a_turn_that_goes_on_after_a_restart_carries_out_only_its_new_lines() {
    let mut w = World::new();
    let (_, l, h, id) = at_work(&w);
    ends(&w, &h, "On it.", false);
    let first = format!("NOTE: #{id} | keep the footer as it is\nROUTE: #{id} -> cue-teams | why: the margins are left\nDECIDED: footer stays — it works");
    writes(&w, &l, "tell it about the footer", &first);
    ends(&w, &l, &first, false);
    let calls = |w: &World| w.hub().read(|st| st.desk.decisions.iter().filter(|d| d.text.contains("footer stays")).count());
    assert_eq!((told(&w, &h, "keep the footer as it is"), calls(&w)), (1, 1), "{:?}", sent_to(&w, &h));
    w.relaunch();
    let before = sent_to(&w, &l).len();
    // A command it left running ends and wakes it, with no prompt: its log's turn is the one before, gone on.
    let more = format!("NOTE: #{id} | and the header too");
    goes_on(&w, &l, &more);
    ends(&w, &l, &more, true);
    assert_eq!(told(&w, &h, "keep the footer as it is"), 1, "the note from before the restart, once: {:?}", sent_to(&w, &h));
    assert_eq!(told(&w, &h, "and the header too"), 1, "its new line is carried out: {:?}", sent_to(&w, &h));
    assert_eq!(told(&w, &h, "the margins are left"), 1, "routed once: {:?}", sent_to(&w, &h));
    assert_eq!(calls(&w), 1, "its call is noted once");
    assert!(!sent_to(&w, &l)[before..].iter().any(|t| t.contains("Refused") || t.contains("nothing new filed")), "no answer to an old line: {:?}", &sent_to(&w, &l)[before..]);
}

#[test]
fn a_crew_line_from_before_a_restart_starts_nobody_again() {
    let mut w = World::new();
    let (_, l, _, _) = at_work(&w);
    let line = "CREW: look | List the stale branches.";
    writes(&w, &l, "check the branches", line);
    ends(&w, &l, line, false);
    let asked = |w: &World| w.hosted.launched().len();
    let started = asked(&w);
    let look = w.hub().read(|st| st.sessions.team(&l)).into_iter().find(|t| t.name == "look").expect("it started").session;
    ends(&w, &look, "None stale.", false);
    let given = told(&w, &look, "List the stale branches");
    assert_eq!(given, 1, "its part, as it started: {:?}", sent_to(&w, &look));
    w.relaunch();
    goes_on(&w, &l, "Noted.");
    ends(&w, &l, "Noted.", true);
    assert_eq!(asked(&w), started, "nobody started again");
    assert_eq!(told(&w, &look, "List the stale branches"), given, "nor given its part again: {:?}", sent_to(&w, &look));
}

#[test]
fn the_same_line_in_a_new_turn_after_a_restart_is_a_new_line() {
    let mut w = World::new();
    let (_, l, h, id) = at_work(&w);
    ends(&w, &h, "On it.", false);
    let note = format!("NOTE: #{id} | how far are you?");
    writes(&w, &l, "ask it", &note);
    ends(&w, &l, &note, false);
    writes(&w, &h, "how far are you?", "Halfway.");
    ends(&w, &h, "Halfway.", false);
    w.relaunch();
    writes(&w, &l, "ask it again", &note);
    ends(&w, &l, &note, false);
    assert_eq!(told(&w, &h, "how far are you?"), 2, "asked again, on your new message: {:?}", sent_to(&w, &h));
}

/// Session `sid`'s turn ends on `text`, read from its host's record `record`.
fn ends_as(w: &World, sid: &str, text: &str, record: &str) {
    w.hosted_says(sid, HostedEvent::Ending { record: record.into() });
    ends(w, sid, text, false);
}

/// What 29 Dec's restart did: the lead's last turns read again, one after another, its log on the newest.
fn read_again(w: &World, l: &str, h: &str, id: &str, relaunch: impl FnOnce()) {
    let turns = [
        format!("NOTE: #{id} | your yes to the push stands"),
        format!("ITEM: bug | Footer jumps\nROUTE: #new -> cue-teams | why: it knows the footer\nLOOKS RIGHT: #{id}"),
        "CREW: look | List the stale branches.\nINBOX: The release is out | It went at noon.\nDECIDED: footer first — it's quicker".to_string(),
    ];
    for (n, text) in turns.iter().enumerate() {
        writes(w, l, &format!("message {n}"), text);
        ends_as(w, l, text, &format!("host|{n}|sum"));
    }
    let state = |w: &World| {
        let (items, calls) = w.hub().read(|st| (st.desk.items.iter().map(|i| (i.id.clone(), i.state.clone())).collect::<Vec<_>>(), st.desk.decisions.len()));
        (items, calls, sent_to(w, l).len(), sent_to(w, h).len(), w.hosted.launched().len(), crate::db::inbox_list(crate::clock::now_ms()).len(), w.snapshot().thread(l).len())
    };
    assert_eq!(told(w, h, "your yes to the push stands"), 1, "{:?}", sent_to(w, h));
    relaunch();
    let before = state(w);
    for _ in 0..2 {
        for (n, text) in turns.iter().enumerate() {
            ends_as(w, l, text, &format!("host|{n}|sum"));
        }
    }
    assert_eq!(state(w), before, "nothing of it a second time");
    assert_eq!(w.snapshot().session(l)["state"], "waiting", "at its prompt");
}

#[test]
fn turns_read_again_after_a_restart_do_nothing_a_second_time() {
    let mut w = World::new();
    let (_, l, h, id) = at_work(&w);
    ends(&w, &h, "On it.", false);
    let turns = ["one", "two"];
    for t in turns {
        let text = format!("NOTE: #{id} | {t}");
        writes(&w, &l, t, &text);
        ends_as(&w, &l, &text, t);
    }
    w.relaunch();
    let (to_h, to_l) = (sent_to(&w, &h).len(), sent_to(&w, &l).len());
    for t in turns {
        ends_as(&w, &l, &format!("NOTE: #{id} | {t}"), t);
    }
    assert_eq!((sent_to(&w, &h).len(), sent_to(&w, &l).len()), (to_h, to_l), "{:?}", sent_to(&w, &h));
}

#[test]
fn every_kind_of_line_read_again_does_nothing_a_second_time() {
    let w = World::new();
    let (_, l, h, id) = at_work(&w);
    ends(&w, &h, "On it.", false);
    read_again(&w, &l, &h, &id, || ());
}

/// Cue stopped partway through a turn's end: its lines had gone, its record wasn't noted. Read again, only the chat's
/// reply is looked at; a holder's lines the same.
#[test]
fn a_turn_end_cut_off_by_a_restart_and_read_again_sends_nothing_twice() {
    let mut w = World::new();
    let (_, l, h, id) = at_work(&w);
    let to_lead = format!("TO LEAD: #{id} | the margins are done\nDECIDED: wide margins — they read better");
    goes_on(&w, &h, &to_lead);
    ends(&w, &h, &to_lead, false);
    let note = format!("NOTE: #{id} | go ahead with the footer");
    writes(&w, &l, "tell it", &note);
    ends(&w, &l, &note, false);
    let calls = |w: &World| w.hub().read(|st| st.desk.decisions.iter().filter(|d| d.text.contains("wide margins")).count());
    let first = (told(&w, &h, "go ahead with the footer"), told(&w, &l, "the margins are done"), calls(&w));
    assert_eq!(first, (1, 1, 1));
    w.relaunch();
    ends_as(&w, &h, &to_lead, "host|7|sum");
    ends_as(&w, &l, &note, "host|9|sum");
    assert_eq!((told(&w, &h, "go ahead with the footer"), told(&w, &l, "the margins are done"), calls(&w)), first);
}

/// A turn that ended while Cue was off is carried out as it comes back, once.
#[test]
fn a_line_written_just_before_a_restart_is_carried_out_after_it_once() {
    let mut w = World::new();
    let (_, l, h, id) = at_work(&w);
    ends(&w, &h, "On it.", false);
    let note = format!("NOTE: #{id} | written as Cue quit");
    writes(&w, &l, "tell it", &note);
    w.relaunch();
    ends_as(&w, &l, &note, "host|12|sum");
    ends_as(&w, &l, &note, "host|12|sum");
    assert_eq!(told(&w, &h, "written as Cue quit"), 1, "{:?}", sent_to(&w, &h));
}

/// Its log starts afresh with a summary after a compaction, and Cue restarts: the lines from before aren't said again.
#[test]
fn a_restart_just_after_a_compaction_carries_out_no_old_line() {
    let mut w = World::new();
    let (_, l, h, id) = at_work(&w);
    ends(&w, &h, "On it.", false);
    let note = format!("NOTE: #{id} | from before the summary");
    writes(&w, &l, "tell it", &note);
    ends_as(&w, &l, &note, "host|3|sum");
    log(&w, &l).entry(serde_json::json!({ "type": "system", "subtype": "compact_boundary" }));
    log(&w, &l).entry(serde_json::json!({ "type": "user", "isCompactSummary": true, "message": { "content": "This session is being continued from a previous conversation that ran out of context." } }));
    w.relaunch();
    ends_as(&w, &l, &note, "host|3|sum");
    goes_on(&w, &l, "Where was I?");
    ends_as(&w, &l, "Where was I?", "host|5|sum");
    assert_eq!(told(&w, &h, "from before the summary"), 1, "{:?}", sent_to(&w, &h));
}

/// Your yes to a push, passed on by the lead, is granted by the line that passed it on and never by that line read again:
/// its end read again (known by its record), one cut off by the restart, and its turn gone on after it.
#[test]
fn a_yes_to_a_push_is_never_granted_again_by_a_second_reading() {
    use super::desk_yes_by_lead::{at_work, goes, PUSH};
    let pushes = |w: &World, h: &str| {
        let s = w.session(h);
        goes(&s.in_folder(w.home()), PUSH)
    };
    for line in ["ANSWER", "NOTE"] {
        let mut w = World::new();
        let (h, project, l, id) = at_work(&w);
        w.hosted.under_host(&l);
        crate::ipc::desk_send_with(w.hub(), &project, "yes, release it").unwrap();
        let yes = sent_to(&w, &l).last().cloned().unwrap();
        let answer = format!("{line}: #{id} | the user says go ahead and release");
        writes(&w, &l, &yes, &answer);
        ends_as(&w, &l, &answer, "host|1|sum");
        assert!(pushes(&w, &h), "{line}: your yes lets the push go");
        w.advance(13 * 60 * 60_000);
        assert!(!pushes(&w, &h), "{line}: half a day on it asks again");
        let given = sent_to(&w, &h).len();
        w.relaunch();
        ends_as(&w, &l, &answer, "host|1|sum");
        ends_as(&w, &l, &answer, "host|2|sum");
        goes_on(&w, &l, "It's on its way.");
        ends(&w, &l, &format!("{answer}\n\nIt's on its way."), true);
        assert!(!pushes(&w, &h), "{line}: the old line grants nothing");
        assert_eq!(sent_to(&w, &h).len(), given, "{line}: nor goes to it again: {:?}", sent_to(&w, &h));
    }
}

/// The same for a lead on another machine: its log is read from its copy on this Mac.
#[test]
fn a_lead_on_another_machine_has_its_lines_carried_out_once_too() {
    let mut w = World::new();
    let ((_, _, project, l), _ssh) = super::desk_remote_lead::desk_led_from_box(&w);
    let filed = "ITEM: bug | Header jumps | done when: it stays put\nROUTE: #new -> new | why: next";
    writes(&w, &l, "file the header bug", filed);
    ends_as(&w, &l, filed, "box|1|sum");
    w.advance(1000);
    let d = desk(&w, &project);
    let it = item(&d, "Header jumps");
    let (id, h) = (it["id"].as_str().unwrap().to_string(), it["holder"]["sid"].as_str().unwrap().to_string());
    let note = format!("NOTE: #{id} | keep the footer as it is");
    writes(&w, &l, "tell it", &note);
    ends_as(&w, &l, &note, "box|2|sum");
    assert_eq!(told(&w, &h, "keep the footer as it is"), 1, "{:?}", sent_to(&w, &h));
    assert!(!w.hub().turn_key(&l).is_empty(), "its turn is known by its log's copy here");
    for sid in [&h, &l] {
        w.hosted.under_host(sid);
    }
    w.relaunch();
    let state = |w: &World| (sent_to(w, &l).len(), sent_to(w, &h).len(), w.hosted.launched().len(), w.hub().read(|st| st.desk.items.len()));
    let before = state(&w);
    ends_as(&w, &l, filed, "box|1|sum");
    ends_as(&w, &l, &note, "box|2|sum");
    // One cut off by the restart, not noted as carried out.
    ends_as(&w, &l, &note, "box|3|sum");
    assert_eq!(state(&w), before, "nothing a second time: {:?}", sent_to(&w, &h));
}

/// An old turn that had ended on a usage limit, read again: the next turn isn't taken for a limited one.
#[test]
fn an_old_error_read_again_says_nothing_of_the_next_turn() {
    let mut w = World::new();
    let (_, l, h, id) = at_work(&w);
    ends(&w, &h, "On it.", false);
    let limited = |w: &World| {
        w.hosted_says(&l, HostedEvent::ApiError { error: "overloaded".into(), text: "API Error: Overloaded".into() });
        ends_as(w, &l, "API Error: Overloaded", "host|1|sum");
    };
    writes(&w, &l, "tell it", "Looking.");
    limited(&w);
    w.relaunch();
    limited(&w);
    let note = format!("NOTE: #{id} | the footer is yours");
    writes(&w, &l, "try again", &note);
    ends_as(&w, &l, &note, "host|2|sum");
    assert_eq!(told(&w, &h, "the footer is yours"), 1, "{:?}", sent_to(&w, &h));
    assert_eq!(w.snapshot().session(&l)["state"], "waiting", "it ended well");
}

/// A turn that goes on in plain words after a line of the lead's leaves that line as it was: not one with more words.
#[test]
fn words_written_after_a_line_never_make_it_a_new_one() {
    let mut w = World::new();
    let (_, l, h, id) = at_work(&w);
    ends(&w, &h, "On it.", false);
    for (n, note) in ["the footer is yours", "two things are left:"].iter().enumerate() {
        let line = format!("NOTE: #{id} | {note}");
        writes(&w, &l, &format!("tell it {n}"), &line);
        ends(&w, &l, &line, false);
        w.relaunch();
        goes_on(&w, &l, "It's on its way.");
        ends(&w, &l, "It's on its way.", true);
        assert_eq!(told(&w, &h, note), 1, "{note}: {:?}", sent_to(&w, &h));
    }
    assert_eq!(told(&w, &h, "It's on its way."), 0, "what it says after a line is no part of it");
}

/// Two notes on one item, the later one replacing the earlier: read again after a restart, neither goes again, so its holder is never left with the older one as the last word.
#[test]
fn an_older_note_never_comes_after_the_one_that_replaced_it() {
    let mut w = World::new();
    let (_, l, h, id) = at_work(&w);
    ends(&w, &h, "On it.", false);
    let (older, newer) = (format!("NOTE: #{id} | don't build the second part yet"), format!("NOTE: #{id} | the design is settled: build the second part"));
    writes(&w, &l, "wait for the outcome", &older);
    ends_as(&w, &l, &older, "host|1|sum");
    writes(&w, &h, "the note", "Waiting.");
    ends(&w, &h, "Waiting.", false);
    writes(&w, &l, "it's settled", &newer);
    ends_as(&w, &l, &newer, "host|2|sum");
    w.relaunch();
    let before = sent_to(&w, &h);
    assert!(before.last().unwrap().contains("the design is settled"), "{before:?}");
    ends_as(&w, &l, &older, "host|1|sum");
    ends_as(&w, &l, &newer, "host|2|sum");
    // The newest turn's end read again under a name Cue hasn't noted (cut off before it was).
    ends_as(&w, &l, &newer, "host|3|sum");
    assert_eq!(sent_to(&w, &h), before, "the newer note stays the last word");
}

/// A crew member at work, written to with CREW TO, isn't written to again when that turn is read again.
#[test]
fn a_message_to_crew_goes_once_across_a_restart() {
    let mut w = World::new();
    let (_, l, _, _) = at_work(&w);
    let start = "CREW: look | List the stale branches.";
    writes(&w, &l, "check the branches", start);
    ends_as(&w, &l, start, "host|1|sum");
    let look = w.hub().read(|st| st.sessions.team(&l)).into_iter().find(|t| t.name == "look").expect("it started").session;
    let to = "CREW TO: look | Now the tags.";
    writes(&w, &l, "and the tags", to);
    ends_as(&w, &l, to, "host|2|sum");
    assert_eq!(told(&w, &look, "Now the tags."), 1, "{:?}", sent_to(&w, &look));
    w.hosted.under_host(&look);
    w.relaunch();
    let started = w.hosted.launched().len();
    ends_as(&w, &l, start, "host|1|sum");
    ends_as(&w, &l, to, "host|2|sum");
    ends_as(&w, &l, to, "host|3|sum");
    assert_eq!((w.hosted.launched().len(), told(&w, &look, "Now the tags.")), (started, 1), "{:?}", sent_to(&w, &look));
}
