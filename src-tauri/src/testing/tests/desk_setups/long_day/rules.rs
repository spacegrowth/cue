//! What must hold at every moment of a long day, whatever happened: one function a rule, each given what Cue shows
//! (`Seen`) and what really happened (`Truth`), and saying each thing that's wrong. Adding one: docs/dev/long-day.md.

use super::truth::{Said, Truth};
use serde_json::Value;

/// Something a rule found wrong. `rule` and `words` are all it's told by.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Fault {
    pub(super) rule: &'static str,
    /// The item, session or message it's about.
    pub(super) about: String,
    pub(super) words: String,
}

/// One item: as the window shows it, and where Cue's record has it, in memory and in its database.
pub(super) struct SeenItem {
    pub(super) id: String,
    pub(super) wish: Option<usize>,
    pub(super) shown: Value,
    pub(super) kept: String,
    pub(super) saved: String,
    /// It's in the Desk's Waits list.
    pub(super) waits: bool,
    /// What its session wrote, and what became of it, when it isn't where it works, on its branch or on the line.
    pub(super) lost: Option<String>,
}

/// What Cue shows at one moment.
#[derive(Default)]
pub(super) struct Seen {
    pub(super) items: Vec<SeenItem>,
    pub(super) sessions: Vec<Value>,
    pub(super) cards: Vec<Value>,
    pub(super) lead: String,
    /// The sessions whose process is really there, whether or not Cue can tell.
    pub(super) running: Vec<String>,
}

impl Seen {
    /// Cue itself asks you something in the lead's chat (an old copy to remove, say): not `of_lead`, the lead's own.
    pub(super) fn cue_asks(&self, of_lead: Option<&String>) -> bool {
        let asked = |c: &Value| c["tool_input"]["questions"][0]["question"].as_str().map(str::to_string);
        self.cards.iter().filter(|c| c["session_id"] == self.lead.as_str()).filter_map(asked).any(|q| Some(&q) != of_lead)
    }

    fn session(&self, sid: &str) -> Option<&Value> {
        self.sessions.iter().find(|s| s["session_id"] == sid)
    }
}

type Rule = fn(&Seen, &mut Truth) -> Vec<(String, String)>;

pub(super) const RULES: &[(&str, Rule)] = &[
    ("said again with nothing new", said_again),
    ("one message, the same item twice", filed_twice),
    ("one number, two items", number_again),
    ("shown differs from the record", shown_differs),
    ("needs you with nothing to answer", nothing_to_answer),
    ("your message twice, or lost", yours_once),
    ("working with nothing running, or stopped while at work", nothing_running),
    ("a stopped helper counted", helpers_counted),
    ("finished, and neither lands nor says why", finished_lands),
    ("an answered question is back", answered_back),
    ("a question to you is nowhere", question_gone),
    ("an item with nobody and no reason", nobody),
    ("told what isn't so", told_wrong),
    ("the lead's chat filled with notices", lead_chat_full),
    ("work gone", work_gone),
    ("your start undone", start_undone),
    ("said not to have woken, and it runs", no_wake_running),
];

/// Every fault there is now.
pub(super) fn broken(seen: &Seen, t: &mut Truth) -> Vec<Fault> {
    // Since when each session is shown as stopped.
    for s in &seen.sessions {
        let (sid, key) = (text(s, "session_id"), format!("stopped {}", text(s, "session_id")));
        t.minutes(&key, text(s, "state") == "stopped");
        if t.by_restart(&key) {
            t.cut.insert(sid.into());
        }
    }
    let out = RULES.iter().flat_map(|(rule, f)| f(seen, t).into_iter().map(|(about, words)| Fault { rule, about, words })).collect();
    t.judged = t.said.len();
    out
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("").trim()
}

// ---------- what sessions are told

/// What the lead wrote for Cue to do, as something that happens (`Truth::touched`).
pub(super) const LINES: &str = "the lead's lines";

/// What the lines of `text` say about whom: each line that names an item or a helper, its counts of time taken out; the
/// whole text, about `sid`, when none does.
pub(super) fn notices(t: &Truth, sid: &str, said: &str) -> Vec<(String, Vec<String>)> {
    let helpers: Vec<&str> = t.agents.values().flat_map(|a| a.helpers.iter().map(|h| h.desc.as_str())).collect();
    // An item there is, not one of a line's own examples.
    let items: Vec<String> = t.wishes.values().flat_map(|w| w.items.iter().map(|i| format!("#{i}"))).collect();
    let about = |l: &str| -> Vec<String> {
        let ids = l.split('#').skip(1).map(|r| r.chars().take_while(char::is_ascii_digit).collect::<String>()).map(|n| format!("#{n}")).filter(|n| items.contains(n));
        // Cue's answer to an ITEM or ROUTE line the lead wrote: each such line of its gets one.
        let answers = ["ITEM: ", "Refused: "].iter().any(|w| l.starts_with(w)).then(|| LINES.to_string());
        // Whether the other machine takes work.
        let there = l.starts_with("box ").then(|| "box".to_string());
        ids.chain(answers).chain(there).chain(helpers.iter().filter(|h| l.contains(**h)).map(|h| h.to_string())).collect()
    };
    // A list's lines ("- …") say how things stand, and aren't news.
    let lines: Vec<_> = said.lines().filter(|l| !l.starts_with("- ")).map(|l| (same_words(l), about(l))).filter(|(_, a)| !a.is_empty()).collect();
    // An item's brief, or its being back at work, ends with how to work on it: the same each time.
    let lines = if said.starts_with("Desk item #") { lines.into_iter().take(1).collect() } else { lines };
    if lines.is_empty() { vec![(same_words(said), vec![sid.to_string()])] } else { lines }
}

/// `l` with its numbers out (minutes, a list's place), but an item's own.
fn same_words(l: &str) -> String {
    let mut out = String::new();
    let mut before = ' ';
    for c in l.chars() {
        let keep = !c.is_ascii_digit() || before == '#';
        if keep {
            out.push(c);
        }
        // All of an item's number stays, not only its first digit.
        before = if c.is_ascii_digit() && before == '#' { '#' } else { c };
    }
    out.trim().to_string()
}

fn is_yours(t: &Truth, s: &Said) -> bool {
    t.yours.iter().any(|y| s.text.contains(&y.words))
}

/// The same words to the same session, read before, and nothing has happened since to what they're about.
fn said_again(_: &Seen, t: &mut Truth) -> Vec<(String, String)> {
    let new: Vec<_> = t.said.iter().skip(t.notices.len()).map(|s| notices(t, &s.sid, &s.text)).collect();
    t.notices.extend(new);
    let mut out = vec![];
    for (i, s) in t.said.iter().enumerate().skip(t.judged).filter(|(_, s)| !is_yours(t, s)) {
        for (words, about) in &t.notices[i] {
            let same = |j: &usize| t.said[*j].sid == s.sid && t.said[*j].read && !t.said[*j].dropped && t.notices[*j].iter().any(|(w, _)| w == words);
            let Some(b) = (0..i).rev().find(same).filter(|j| about.iter().all(|a| t.untouched_since(a, *j))).map(|j| &t.said[j]) else { continue };
            out.push((about.join(" "), format!("told at step {} and again at step {}, {} minutes later{}: {}", b.step, s.step, (s.at - b.at) / 60_000, what_between(t, b, s), short(words))));
        }
    }
    out
}

pub(super) const HELD: &str = ", held for the connection as Cue was restarted";

/// What Cue went through that may have it say again in `s` what it said in `b`.
fn what_between(t: &Truth, b: &Said, s: &Said) -> &'static str {
    if t.held.iter().any(|(sid, text)| *sid == s.sid && *text == s.text) {
        HELD
    } else if s.text.starts_with("(Cue) Your background agent") && t.helpers_began.iter().any(|(sid, at)| *sid == s.sid && (b.at..=s.at).contains(at)) {
        ", another helper of its begun in between"
    } else if t.restarted.iter().any(|r| (b.at..=s.at).contains(r)) {
        ", Cue restarted in between"
    } else {
        ""
    }
}

pub(super) fn short(s: &str) -> String {
    let s: String = s.chars().take(240).collect();
    s.replace('\n', " / ")
}

/// A session told the Desk is paused is told so while it is; an item called quiet has been, since you sent it back; and a
/// commit a session is told it named is the one it named last.
fn told_wrong(_: &Seen, t: &mut Truth) -> Vec<(String, String)> {
    let quiet = |s: &Said| {
        let (id, rest) = s.text.lines().find_map(|l| l.split_once(" looks stuck: ").filter(|(w, _)| w.starts_with('#')))?;
        let id = id.split_whitespace().next()?;
        let said: u64 = rest.split_once("no new output for ")?.1.split_whitespace().next()?.parse().ok()?;
        let really = s.at.saturating_sub(*t.sent_back.get(id)?) / 60_000;
        (said > really + 2).then(|| (id.to_string(), format!("told at step {} that {id} has been quiet for {said} minutes, and you sent it back {really} minutes before", s.step)))
    };
    let mut out: Vec<(String, String)> = t.said.iter().skip(t.judged).filter(|s| !s.dropped).filter_map(quiet).collect();
    let new = t.said.iter().skip(t.judged).filter(|s| !t.stopped && !s.dropped && s.text.starts_with("The Desk is paused"));
    out.extend(new.map(|s| (s.sid.clone(), format!("told at step {}, with the Desk going: {}", s.step, short(&s.text)))));
    let named = |s: &Said| {
        let commit = s.text.split_once("your DONE names commit ")?.1.split(',').next()?;
        let (_, last) = t.agents.get(&s.sid)?.last_end.as_ref()?;
        (!last.contains(commit)).then(|| (s.sid.clone(), format!("told at step {} that its DONE names {commit}, which its last one doesn't", s.step)))
    };
    out.extend(t.said.iter().skip(t.judged).filter(|s| !s.dropped).filter_map(named));
    out
}

/// A session that runs is never said not to have woken for the last message sent to it (#2203): its item's lead would be
/// told to hand the item to someone else.
fn no_wake_running(seen: &Seen, _: &mut Truth) -> Vec<(String, String)> {
    let last = |s: &Value| s["thread"].as_array().and_then(|t| t.iter().rev().find(|e| e["role"] == "you")).cloned().unwrap_or_default();
    let wrong = seen.sessions.iter().filter(|s| seen.running.iter().any(|r| r == text(s, "session_id"))).map(|s| (s, last(s))).filter(|(_, e)| e["no_wake"] == true);
    wrong.map(|(s, e)| (text(s, "session_id").to_string(), format!("{} runs, and its chat says it didn't wake for \"{}\"", text(s, "name"), short(text(&e, "text"))))).collect()
}

/// What Cue sent the lead this last hour, against how much happened.
fn lead_chat_full(seen: &Seen, t: &mut Truth) -> Vec<(String, String)> {
    let since = crate::clock::now_ms().saturating_sub(3_600_000);
    let sent: Vec<&Said> = t.said.iter().filter(|s| s.sid == seen.lead && s.at >= since && !is_yours(t, s)).collect();
    let happened = t.acted.iter().filter(|a| **a >= since).count();
    let most = 4 + 2 * happened;
    if sent.len() <= most {
        return vec![];
    }
    vec![(seen.lead.clone(), format!("{} notices in an hour in which {happened} things happened; the last: {}", sent.len(), short(&sent.last().unwrap().text)))]
}

/// Each message of yours is in its session once; else Cue said no, or its chat or its item shows it's on its way or why
/// not. One that quotes yours (an item's brief) isn't yours, nor is
/// what the lead is told of what you wrote to another.
fn yours_once(seen: &Seen, t: &mut Truth) -> Vec<(String, String)> {
    let mut out = vec![];
    for y in t.yours.iter_mut().filter(|y| !y.said_unsent) {
        y.said_unsent = in_its_chat(seen, &y.words).any(|e| e["unsent"] == true);
    }
    for y in t.yours.clone() {
        let there: Vec<&Said> = t.said.iter().filter(|s| !s.dropped && s.lead == y.to_lead && says_it(&s.text, &y.words)).collect();
        let got = there.len();
        if got > 1 {
            let waited = if t.back_queued.contains(&y.words) { ", first while its item waited for a copy" } else { "" };
            out.push((y.words.clone(), format!("\"{}\" was sent {got} times{waited}", y.words)));
        }
        // The Desk stopped, what you send its sessions waits until it goes again, and the Desk says so.
        let silent = got == 0 && !y.refused && !t.stopped && !on_its_way(seen, &y.words);
        if t.minutes(&format!("lost {}", y.words), silent) >= 10 {
            let when = if was_held(t, &y.words) {
                HELD
            } else if y.said_unsent {
                ", said not to have gone before"
            } else if t.handed_stopped.contains(&y.to) {
                ", handed off while the Desk was stopped"
            } else {
                ""
            };
            out.push((y.words.clone(), format!("\"{}\" never reached {}{when}, and nothing says why", y.words, y.to)));
        }
        // "On its way" for good is no better: everything can be heard, and it still hasn't gone.
        let held = got == 0 && !y.refused && !t.line_down && !t.box_away && !t.stopped && sending(seen, &y.words);
        let key = format!("sending {}", y.words);
        if t.minutes(&key, held) >= 60 {
            out.push((y.words.clone(), format!("\"{}\" is said to be on its way to {} for an hour{}, with nothing in its way", y.words, y.to, if was_held(t, &y.words) { HELD } else { "" })));
        }
    }
    out
}

/// Whether `said` is your message `words` itself, or carries it on: not a quote of it, in an item's brief ("> …") or in
/// what the lead's told you did ("\"…\"").
fn says_it(said: &str, words: &str) -> bool {
    let quoted = format!("\"{words}");
    said.lines().any(|l| !l.starts_with("> ") && l.contains(words) && !l.contains(&quoted))
}

fn was_held(t: &Truth, words: &str) -> bool {
    t.held.iter().any(|(_, text)| text.contains(words))
}

fn in_its_chat<'a>(seen: &'a Seen, words: &'a str) -> impl Iterator<Item = &'a Value> {
    seen.sessions.iter().flat_map(|s| s["thread"].as_array().into_iter().flatten()).filter(move |e| text(e, "text").contains(words))
}

/// Whether its chat shows your message `words` as still going, not as one that didn't go.
fn sending(seen: &Seen, words: &str) -> bool {
    in_its_chat(seen, words).any(|e| e["pending"] == true && e["unsent"] != true)
}

/// Said of something wrong that began as Cue was restarted.
fn since_restart(t: &Truth, key: &str) -> &'static str {
    if t.by_restart(key) { " since Cue was restarted" } else { "" }
}

fn on_its_way(seen: &Seen, words: &str) -> bool {
    let waits = |e: &Value| text(e, "text").contains(words) && ["pending", "unsent", "no_wake"].iter().any(|k| e[*k] == true);
    let in_chat = seen.sessions.iter().any(|s| s["held"].to_string().contains(words) || s["queued"].to_string().contains(words) || s["thread"].as_array().is_some_and(|t| t.iter().any(waits)));
    in_chat || seen.items.iter().any(|i| ["notes_waiting", "back_waiting", "reopen_note", "back_message"].iter().any(|k| i.shown[*k].to_string().contains(words)))
}

// ---------- items

/// No more items than your messages asked for.
fn filed_twice(_: &Seen, t: &mut Truth) -> Vec<(String, String)> {
    let more = t.wishes.iter().filter(|(_, w)| w.items.len() > w.asked);
    more.map(|(n, w)| (format!("wish {n}"), format!("asked for {} time(s), filed as {}", w.asked, w.items.iter().map(|i| format!("#{i}")).collect::<Vec<_>>().join(", ")))).collect()
}

/// An item's number is its own for good: its session, and what you wrote, go on naming it.
fn number_again(_: &Seen, t: &mut Truth) -> Vec<(String, String)> {
    let again = |(id, first, next): &(String, usize, usize)| {
        let after = if t.restarted.is_empty() { "" } else { ", Cue restarted in between" };
        (id.clone(), format!("#{id} was \"{}\", and is \"{}\" now{after}", t.wishes[first].title(), t.wishes[next].title()))
    };
    t.reused.iter().map(again).collect()
}

/// Where the window may show an item elsewhere than Cue's record has it, and what must be so for it to. The record keeps
/// where the item is in its work; these are worked out each time it's shown, from what's so right then (desk/model.rs,
/// `state`; desk/hub/core/view.rs). One row a case, no wider than it.
type Meant = (&'static str, &'static [&'static str], fn(&SeenItem, &Seen, &Truth) -> bool);
const MEANT: &[Meant] = &[
    // Its session ended its turn on a question for you.
    ("needs_you", &["working"], |i, _, t| text(&i.shown, "latest").contains('?') && ended_on_a_question(i, t)),
    // A permission of its session's, or its lead's question about it, is open: a card with buttons. Only while it is.
    ("needs_you", &["new", "queued", "working", "finishing"], |i, seen, t| !i.shown["ask"].is_null() && has_a_card(i, seen, t)),
    // A step of its landing stopped, and says what it asks. Only until it has moved on.
    ("needs_you", &["finishing"], |i, _, _| a_step_asks(i)),
    // Its session ended or sits at its prompt with nothing said.
    ("needs_resume", &["working"], |i, _, _| !i.shown["holder"].is_null()),
    // You or its lead paused it, or the whole Desk.
    ("paused", &["working", "finishing", "queued"], |i, _, _| !i.shown["paused"].is_null()),
];

fn ended_on_a_question(i: &SeenItem, t: &Truth) -> bool {
    let asked = i.wish.and_then(|n| t.wishes.get(&n)).is_some_and(|w| w.question.is_some() || w.asked_last.as_ref().is_some_and(|(_, words)| never_got_there(t, words)));
    asked && !t.agents.get(text(&i.shown["holder"], "sid")).is_some_and(|a| a.mid_turn)
}

/// An answer that didn't go answered nothing: its question is open still. One the stopped Desk holds is taken.
fn never_got_there(t: &Truth, words: &str) -> bool {
    !t.stopped && !t.said.iter().any(|s| !s.dropped && !s.lead && says_it(&s.text, words))
}

/// What really is open, not what the item still shows: its session's permission, or a question Cue has up about it.
fn has_a_card(i: &SeenItem, seen: &Seen, t: &Truth) -> bool {
    i.wish.and_then(|n| t.wishes.get(&n)).is_some_and(|w| w.permit.is_some()) || seen.cards.iter().any(|c| c["tool_input"]["desk_item"] == i.id.as_str())
}

fn a_step_asks(i: &SeenItem) -> bool {
    i.kept == "finishing" && !text(&i.shown["finish"], "question").is_empty()
}

fn shown_differs(seen: &Seen, t: &mut Truth) -> Vec<(String, String)> {
    let mut out = vec![];
    let lead = no_lead(seen, t);
    for i in &seen.items {
        let shown = text(&i.shown, "state");
        let meant = || MEANT.iter().any(|(s, from, why)| *s == shown && from.contains(&i.kept.as_str()) && why(i, seen, t));
        if shown != i.kept && !meant() {
            out.push((i.id.clone(), format!("#{} is shown as {shown}, and Cue's record says {}, its last words \"{}\"{lead}{}", i.id, i.kept, short(text(&i.shown, "latest")), answered_while_stopped(i, t))));
        }
        if t.minutes(&format!("saved {}", i.id), i.saved != i.kept) >= 2 {
            out.push((i.id.clone(), format!("#{} is {} while Cue runs, and {} as saved", i.id, i.kept, i.saved)));
        }
    }
    out
}

/// Said of an item that asks you still what you answered: the Desk is stopped, and your answer waits for it to go again.
fn answered_while_stopped(i: &SeenItem, t: &Truth) -> &'static str {
    let w = i.wish.and_then(|n| t.wishes.get(&n));
    let last = w.filter(|w| w.question.is_none()).and_then(|w| w.asked_last.as_ref());
    if t.stopped && last.is_some_and(|(q, _)| text(&i.shown, "latest").contains(q.as_str())) { ", answered while the Desk is stopped" } else { "" }
}

/// Said of what's wrong while the Desk's lead is shown as stopped, and so taken for none (`note_stopped` ran).
fn no_lead(seen: &Seen, t: &Truth) -> String {
    let stopped = seen.session(&seen.lead).is_some_and(|s| text(s, "state") == "stopped");
    let asked = if stopped && t.cue_asked { ", a question of Cue's own open in its chat then" } else { "" };
    if stopped { format!("; its lead is shown as stopped{}{asked}", stopped_by_restart(t, &seen.lead)) } else { String::new() }
}

fn stopped_by_restart(t: &Truth, sid: &str) -> &'static str {
    since_restart(t, &format!("stopped {sid}"))
}

/// Shown as needing you: there's a question or a permission of its session's, or a step that says what it asks.
fn nothing_to_answer(seen: &Seen, t: &mut Truth) -> Vec<(String, String)> {
    let mut out = vec![];
    for i in &seen.items {
        let asks = ended_on_a_question(i, t) || has_a_card(i, seen, t) || a_step_asks(i);
        let nothing = text(&i.shown, "state") == "needs_you" && !asks;
        if t.minutes(&format!("nothing to answer {}", i.id), nothing) >= 2 {
            out.push((i.id.clone(), format!("#{} says it needs you, with \"{}\"; its session asks nothing{}{}", i.id, short(text(&i.shown, "latest")), no_lead(seen, t), answered_while_stopped(i, t))));
        }
    }
    out
}

/// An item or a session shown at work: its session is mid-turn, or has a helper at work, or something to read.
fn nothing_running(seen: &Seen, t: &mut Truth) -> Vec<(String, String)> {
    let mut out = vec![];
    for s in &seen.sessions {
        let sid = text(s, "session_id");
        let agent = t.agents.get(sid).cloned().unwrap_or_default();
        let unread = t.said.iter().any(|m| m.sid == sid && !m.read);
        // "deciding" waits on you, and "agent" on its helpers (`helpers_counted`).
        let idle = text(s, "state") == "working" && !agent.mid_turn && !unread;
        if t.minutes(&format!("idle {sid}"), idle) >= 3 {
            out.push((sid.into(), format!("session {} is shown as {}, and nothing of it runs{}", text(s, "name"), text(s, "state"), match (t.cut.contains(sid), sid == seen.lead && t.cue_asked) {
                (true, true) => ", stopped by a restart before, a question of Cue's own open in its chat then",
                (true, false) => ", stopped by a restart before",
                _ => "",
            })));
        }
    }
    out.extend(at_work_said_stopped(seen, t));
    for i in seen.items.iter().filter(|i| text(&i.shown, "state") == "working") {
        let sid = text(&i.shown["holder"], "sid");
        let busy = seen.session(sid).is_some_and(|s| matches!(text(s, "state"), "working" | "deciding" | "agent")) || t.said.iter().any(|m| m.sid == sid && !m.read);
        let says = i.shown["stopped"] == true || !text(&i.shown, "waiting").is_empty();
        if t.minutes(&format!("idle item {}", i.id), !busy && !says) >= 3 {
            // Its first message may be what never came.
            let when = if t.held.iter().any(|(s, _)| s == sid) { HELD } else { stopped_by_restart(t, sid) };
            let away = if t.box_away && !i.shown["remote"].is_null() { ", box away" } else { "" };
            out.push((i.id.clone(), format!("#{} says it's being worked on, and its session isn't at work{when}{away}", i.id)));
        }
    }
    out
}

/// The other way round: a session mid-turn, or with a helper or a question out, isn't shown as stopped.
fn at_work_said_stopped(seen: &Seen, t: &mut Truth) -> Vec<(String, String)> {
    let mut out = vec![];
    for s in seen.sessions.iter().filter(|_| !t.line_down && !t.box_away).collect::<Vec<_>>() {
        let sid = text(s, "session_id");
        let a = t.agents.get(sid).cloned().unwrap_or_default();
        // The lead with a question out to you waits on you, as any session does.
        let asks = sid == seen.lead && t.lead_question.is_some();
        let wrong = text(s, "state") == "stopped" && (a.mid_turn || a.living() > 0 || asks);
        let key = format!("at work {sid}");
        if t.minutes(&key, wrong) >= 3 {
            let why = if a.mid_turn { "it's mid-turn" } else if a.living() > 0 { "a helper of its is at work" } else { "its question to you is open" };
            out.push((sid.into(), format!("session {} is shown as stopped{}, and {why}", text(s, "name"), stopped_by_restart(t, sid))));
        }
    }
    out
}

/// A session's helpers are those that live: not one it stopped, one that reported, or one that died with it.
fn helpers_counted(seen: &Seen, t: &mut Truth) -> Vec<(String, String)> {
    let mut out = vec![];
    // The count shows only while it says it waits on them: one at its prompt keeps its last, seen nowhere.
    for s in seen.sessions.iter().filter(|s| text(s, "state") == "agent") {
        let sid = text(s, "session_id");
        let agent = t.agents.get(sid).cloned().unwrap_or_default();
        let (said, live) = (s["helpers"].as_u64().unwrap_or(0) as usize, agent.living());
        let stopped = agent.helpers.iter().filter(|h| h.stopped).count();
        if t.minutes(&format!("helpers {sid}"), said > live || live == 0) >= 3 {
            let who = if said <= live + stopped { "stopped by its session" } else { "gone another way" };
            out.push((sid.into(), format!("session {} waits on {said} helpers and {live} live; the rest {who}", text(s, "name"))));
        }
    }
    out
}

/// An item whose session said DONE goes on by itself, or says what it waits for.
fn finished_lands(seen: &Seen, t: &mut Truth) -> Vec<(String, String)> {
    let mut out = vec![];
    for i in &seen.items {
        let said = i.wish.and_then(|n| t.wishes.get(&n)).is_some_and(|w| w.said_done.is_some());
        let f = &i.shown["finish"];
        let says = ["question", "wait"].iter().any(|k| !text(f, k).is_empty());
        let stuck = said && match text(&i.shown, "state") {
            "finishing" => !says,
            // Said DONE and still at work: its session must have been told why (a clash, a failed check) and be on it.
            // Or it says what it waits for.
            "working" => i.shown["stopped"] != true && text(&i.shown, "waiting").is_empty() && !text(&i.shown["holder"], "sid").is_empty() && t.agents.get(text(&i.shown["holder"], "sid")).is_some_and(|a| !a.mid_turn && a.living() == 0),
            _ => false,
        };
        if t.minutes(&format!("finished {}", i.id), stuck && !t.stopped) >= 30 {
            out.push((i.id.clone(), format!("#{} was said done and is still {} half an hour on, saying nothing: {f}", i.id, text(&i.shown, "state"))));
        }
    }
    out
}

fn answered_back(seen: &Seen, t: &mut Truth) -> Vec<(String, String)> {
    let mut out = vec![];
    let open: Vec<String> = t.wishes.values().filter_map(|w| w.asked_last.clone()).filter(|(_, words)| never_got_there(t, words)).map(|(q, _)| q).collect();
    for q in t.answered.clone().into_iter().filter(|q| !open.contains(q)) {
        let card = seen.cards.iter().any(|c| c["tool_input"].to_string().contains(&q));
        let item = seen.items.iter().find(|i| text(&i.shown, "state") == "needs_you" && (text(&i.shown, "latest").contains(&q) || i.shown["ask"].to_string().contains(&q)));
        if t.minutes(&format!("back {q}"), card || item.is_some()) >= 1 {
            out.push((q.clone(), format!("you answered \"{q}\", and {} asks it still{}", item.map_or("a card".into(), |i| format!("#{}", i.id)), item.map_or("", |i| answered_while_stopped(i, t)))));
        }
    }
    out
}

/// What the lead asked you is there to answer until you do.
fn question_gone(seen: &Seen, t: &mut Truth) -> Vec<(String, String)> {
    let Some(q) = t.lead_question.clone() else { return vec![] };
    let key = format!("gone {q}");
    let there = seen.cards.iter().any(|c| c["tool_input"].to_string().contains(&q));
    if t.minutes(&key, !there) < 3 {
        return vec![];
    }
    vec![(q.clone(), format!("the lead asked you \"{q}\", and no card asks it{}", since_restart(t, &key)))]
}

/// An item nobody holds says what it waits for, or its lead has been told of it and hasn't had long.
fn nobody(seen: &Seen, t: &mut Truth) -> Vec<(String, String)> {
    let mut out = vec![];
    for i in seen.items.iter().filter(|i| i.shown["holder"].is_null()) {
        let it = &i.shown;
        let says = match text(it, "state") {
            "queued" => i.waits || it["tree_wait"] == true || !it["next_for"].is_null() || ["after", "machine_off", "machine_wait", "waiting"].iter().any(|k| !text(it, k).is_empty()),
            "new" | "working" => false,
            _ => true,
        };
        // Its lead has as long again once what's asked of you in its chat is settled.
        let cue_asks = seen.cue_asks(t.lead_question.as_ref());
        let (bare, asks) = (!says && !t.stopped && !t.line_down, t.lead_question.is_some() || cue_asks);
        let long = [(format!("nobody {}", i.id), !asks), (format!("nobody {} as the lead asks", i.id), asks)].map(|(key, so)| t.minutes(&key, bare && so));
        if long.iter().any(|m| *m >= 15) {
            let why = match (&t.lead_question, cue_asks) {
                (Some(_), _) => ": its lead waits for your answer".into(),
                (None, true) => ": Cue asks you something in its lead's chat".into(),
                _ => no_lead(seen, t),
            };
            out.push((i.id.clone(), format!("#{} is {} with nobody on it, and nothing says why{why}", i.id, text(it, "state"))));
        }
    }
    out
}

fn work_gone(seen: &Seen, _: &mut Truth) -> Vec<(String, String)> {
    seen.items.iter().filter_map(|i| i.lost.as_ref().map(|f| (i.id.clone(), format!("what #{}'s session wrote in {f}", i.id)))).collect()
}

/// An item you started yourself while it waited goes on: it doesn't wait for another again, and its session isn't told
/// to stop, until its lead routes it on purpose (`Truth::you_started`).
fn start_undone(seen: &Seen, t: &mut Truth) -> Vec<(String, String)> {
    let mut out = vec![];
    for (id, from) in &t.you_started {
        if let Some(i) = seen.items.iter().find(|i| i.id == *id && i.kept == "queued" && !text(&i.shown, "after").is_empty()) {
            out.push((id.clone(), format!("you started #{id} yourself, and it waits after #{} again", text(&i.shown, "after"))));
        }
        let moved = |s: &&Said| s.text.contains(&format!("Desk item #{id} (")) && s.text.contains("has moved to") && s.text.contains("stop work on it");
        out.extend(t.said.iter().skip(t.judged.max(*from)).filter(moved).map(|s| (id.clone(), format!("you started #{id} yourself, and its session was told at step {} to stop work on it", s.step))));
    }
    out
}
