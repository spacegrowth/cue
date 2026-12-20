//! Sessions on related Desk items ask each other facts through Cue (#1824, docs/session-direct-messages-plan.md,
//! option A): `ASK ITEM: #<id> | <question>` goes to whoever holds that item, `REPLY ITEM: #<id> | <words>` back to the
//! asker (`| done` ends the thread), `CHOICE: #<id> | <question>` to you, naming both items. Cue checks each before it
//! carries it (related items only, facts only, three rounds), keeps every round as a band (kind "peer", desk/tell.rs)
//! that both items' chats draw, sends it the way a NOTE goes (live, kept while its holder works, over Cue's connection
//! to another machine), and puts one line in the Desk's Activity when a thread ends. A question left unanswered, or
//! a thread past three rounds, goes to the lead as a TO LEAD from the asker (desk/hub/turn/peer_hub.rs has the timers).

use serde::{Deserialize, Serialize};

use crate::desk::hub::core::desk::{kinded, shown_name, Effects};
use crate::desk::hub::prelude::*;
use crate::desk::hub::turn::heard::sent_once;
use crate::desk::hub::turn::route::decide_call;
use crate::desk::parse::{self, Line};
use crate::desk::tell::Band;
use crate::desk::DeskItem;
use crate::sessions::Kind;

/// Rounds a thread may have (a question and its answer each); the next question sends it to the lead.
pub(crate) const ROUNDS: u64 = 3;

/// A thread's states while it's open; "choice", "to_lead" and "done" end it.
pub(super) const OPEN: &[&str] = &["sending", "machine_away", "delivered", "answered"];

/// An answered thread with no new question this long is over (#1824): closed as settled, the lead's one Activity line
/// written (peer_hub.rs on the tick, or `ask` when the next question comes first), and a later question starts afresh.
pub(crate) const QUIET_MS: u64 = 30 * 60_000;

/// A CHOICE: asked of you (#1824): a card in the asker's name on its item, the question naming both items; your
/// answer goes to both sessions (peer_hub.rs).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub(crate) struct Choice {
    pub(crate) thread: String,
    pub(crate) project: String,
    pub(crate) asker_sid: String,
    pub(crate) item: String,
    pub(crate) to_item: String,
    pub(crate) question: String,
}

fn open(it: &DeskItem) -> bool {
    !matches!(it.state.as_str(), "done" | "dropped")
}

/// Item `id` is done, dropped or parked (held, or paused): a thread it's in ends (peer_hub.rs), once nothing in it
/// waits on an answer (`item_closed` ends one at once).
pub(super) fn item_stopped(st: &Store, id: &str) -> bool {
    st.desk.item(id).is_none_or(|it| !open(it) || it.state == "held" || it.paused.is_some())
}

/// Item `id` is done or dropped (or gone): a thread it's in ends at once, a question in it unanswered or not.
pub(super) fn item_closed(st: &Store, id: &str) -> bool {
    st.desk.item(id).is_none_or(|it| !open(it))
}

/// Items `a` and `b` are related (#1824): on the same Desk with one waiting `after:` the other or filed `from:` it (a
/// build of its pick) or split from it; or two halves of one item (split from the same one), on any Desk.
pub(crate) fn related(a: &DeskItem, b: &DeskItem) -> bool {
    let names = |x: &DeskItem, y: &DeskItem| x.after.as_deref() == Some(y.id.as_str()) || x.builds == y.id || x.built_as == y.id || x.split_from == y.id;
    let halves = !a.split_from.is_empty() && a.split_from == b.split_from;
    a.id != b.id && ((a.project == b.project && (names(a, b) || names(b, a))) || halves)
}

/// The open items session `sid` holds.
fn held(st: &Store, sid: &str) -> Vec<DeskItem> {
    st.desk.items.iter().filter(|i| open(i) && i.holder.as_ref().is_some_and(|h| h.is(sid))).cloned().collect()
}

/// The open items related to item `id` that someone else holds: (id, title, its holder's name).
fn askable(st: &Store, id: &str) -> Vec<(String, String, String)> {
    let Some(it) = st.desk.item(id) else { return vec![] };
    let mine = it.holder.as_ref().map(|h| h.to().to_string());
    let theirs = |o: &DeskItem| o.holder.as_ref().filter(|h| Some(h.to()) != mine.as_deref()).map(|h| h.name.clone());
    st.desk.items.iter().filter(|o| open(o) && related(it, o)).filter_map(|o| Some((o.id.clone(), o.title.clone(), theirs(o)?))).collect()
}

/// The sentence a session taking item `id` is told (desk/hub/core/desk.rs `rule_for`): who it may ask directly, and
/// the rule. None when no related item is held by anyone.
pub(crate) fn brief_words(st: &Store, id: &str) -> Option<String> {
    let list = askable(st, id);
    if list.is_empty() {
        return None;
    }
    let named = list.iter().map(|(i, t, n)| format!("#{i} ({t}, held by {n})")).collect::<Vec<_>>().join(", ");
    Some(format!("You may ask the sessions on related items for facts directly, through Cue: {named}. Write a line of its own: ASK ITEM: #<id> | <question>. Facts only (files, plans, state, when it lands), up to {ROUNDS} rounds a thread; work for them, or a choice, goes to the lead."))
}

/// Session `sid` (not a lead: a lead's lines are its own) said `text`: its ASK ITEM, REPLY ITEM and CHOICE lines
/// carried, each refusal sent back to it at once with why.
pub(crate) fn peer_said(st: &mut Store, sid: &str, text: &str, now: u64, fx: &mut Effects) {
    if st.desk.lead_of(sid).is_some() {
        return;
    }
    let mut back = Vec::new();
    for line in parse::lines(text) {
        let told = match line {
            Line::PeerAsk { id, text } => ask(st, sid, &id, &text, now, fx),
            Line::PeerReply { id, text, done } => reply(st, sid, &id, &text, done, now, fx),
            Line::PeerChoice { id, text } => choice(st, sid, &id, &text, now, fx),
            _ => continue,
        };
        back.extend(told.err());
    }
    if !back.is_empty() {
        fx.sends.push(kinded((sid.to_string(), back.join("\n")), Kind::Answer));
    }
}

/// Session `sid` asks whoever holds item `to` `words`. Err: what it's told (a refusal, or that the question waits).
fn ask(st: &mut Store, sid: &str, to: &str, words: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    let to = st.desk.canon(to);
    let no = |why: &str| Err(format!("ASK ITEM: not sent to #{to}: {why}"));
    let Some(target) = st.desk.item(&to).cloned() else { return no("it isn't an item on any Desk.") };
    let mine = held(st, sid);
    if mine.is_empty() {
        return no("you hold no open Desk item. Use TO LEAD: instead.");
    }
    if mine.iter().any(|i| i.id == to) {
        return no("it's your own item.");
    }
    if !open(&target) {
        return no("it's closed. Use TO LEAD: if you still need it.");
    }
    let Some(from) = mine.iter().filter(|i| related(i, &target)).max_by_key(|i| (i.state == "working", i.updated)).cloned() else {
        let may: Vec<String> = mine.iter().flat_map(|i| askable(st, &i.id)).map(|(i, _, _)| format!("#{i}")).collect();
        let may = if may.is_empty() { "no item is linked to yours".to_string() } else { format!("you may ask {}", may.join(", ")) };
        return no(&format!("it isn't related to your item (on the same Desk, one waiting on or filed from the other); {may}. Use TO LEAD: instead."));
    };
    let Some(h) = target.holder.clone() else { return no("nobody holds it yet. Use TO LEAD: instead.") };
    if let Some(why) = action_ask(words) {
        return no(why);
    }
    // Sent once (#1172): this turn read again doesn't ask again.
    if !sent_once(st, sid, &format!("peer ask|{to}|{}", words.trim())) {
        return Ok(());
    }
    let name = st.sessions.get(sid).map(shown_name).unwrap_or_default();
    // An answered thread gone quiet is over, if the tick hasn't closed it yet: this question starts a new one.
    if let Some(t) = latest(st, &from.id, &to).map(|i| &st.desk.bands[i]).filter(|b| quiet_over(b, now)).map(|b| b.thread.clone()) {
        end(st, &t, "done", "", now, fx);
    }
    let last = latest(st, &from.id, &to).map(|i| st.desk.bands[i].clone());
    let (thread, round) = last.map_or_else(|| (format!("{}>{to}@{now}", from.id), 1), |b| (b.thread, b.round + 1));
    if round > ROUNDS {
        to_lead(st, &thread, &format!("it went past {ROUNDS} rounds"), Some(words), now, fx);
        return Err(format!("ASK ITEM: #{to}: that was round {round}, past {ROUNDS}: the thread is closed and went to the lead as one TO LEAD, the whole exchange in it."));
    }
    let mut b = Band { from: from.project.clone(), to: target.project.clone(), item: Some(from.id.clone()), text: words.trim().into(), by: name, sid: sid.into(), at: now, kind: "peer".into(), to_item: to.clone(), to_name: h.name.clone(), to_sid: h.to().into(), thread, round, state: "sending".into(), ..Band::default() };
    let away = machine_away(st, h.to());
    if away {
        b.state = "machine_away".into();
    } else {
        deliver(&mut b, now, fx);
    }
    st.desk.bands.push(b.clone());
    fx.bands.push(b);
    if away {
        return Err(format!("#{to}'s machine isn't answering. Your question waits and goes when it's back."));
    }
    Ok(())
}

/// Why question `words` isn't a question for facts (#1824): it asks the other session to run, push, delete, release or
/// install something, or to do work (a route, the lead's). None for a question.
pub(crate) fn action_ask(words: &str) -> Option<&'static str> {
    hands_work(words, true)
}

/// Why `words` (an ASK ITEM's question, a REPLY ITEM's answer or a CHOICE's question) hands the other side work rather
/// than facts (#1824): a sentence asking someone to run, push, delete… or change, add, fix… ("can/could/would/will you
/// …", "please …", "you need to …"), unless a question word comes first ("When will you push it?" asks a fact). With
/// `imperative` (a question only: an answer may well start "Add it under the header") a sentence opening with such a
/// verb counts too. None for facts.
pub(crate) fn hands_work(words: &str, imperative: bool) -> Option<&'static str> {
    const RUN: &[&str] = &["push", "release", "delete", "remove", "run", "install", "deploy", "merge", "commit", "revert", "reset", "rebase", "publish", "restart", "land"];
    const WORK: &[&str] = &["change", "add", "fix", "make", "update", "edit", "rename", "implement", "build", "do", "write", "move", "handle", "finish", "drop", "test"];
    const FIRST: &[&str] = &["change", "add", "fix", "update", "edit", "rename", "implement", "write", "move"];
    const ASKS: &[&str] = &["can you", "could you", "would you", "will you", "do you mind", "please", "go ahead and", "i need you to", "i'd like you to", "you need to", "you'll need to", "you will need to", "you have to", "you must", "you should", "make sure you"];
    const FILL: &[&str] = &["also", "please", "just", "quickly", "now", "then", "first", "go", "ahead", "and", "kindly", "mind", "still"];
    const OPENERS: &[&str] = &["which", "what", "when", "where", "why", "how", "who", "whether", "if", "does", "do", "did", "is", "are", "was", "has", "have", "had"];
    const RUN_WHY: &str = "sessions swap facts only; a session can't run, push, delete, release or install anything for another. Ask the lead to route it (TO LEAD:).";
    const WORK_WHY: &str = "that hands out work, and handing out work is the lead's. Ask the lead to route it (TO LEAD:).";
    // A verb as written, or with its ending ("pushing", "adds", "fixed").
    let is = |w: &str, verbs: &[&str]| verbs.iter().any(|v| w == *v || w.strip_prefix(v).is_some_and(|rest| ["s", "es", "ed", "d", "ing", "ning", "ping", "ting", "ging"].contains(&rest)));
    let opener = |w: &str| OPENERS.iter().any(|o| w == *o || w.strip_prefix(o).is_some_and(|r| r.starts_with('\'')));
    let lower = words.to_lowercase().replace('’', "'");
    for sentence in lower.split(['.', '?', '!', '\n', ';']) {
        let t: Vec<&str> = sentence.split(|c: char| c.is_whitespace() || matches!(c, ',' | ':' | '"' | '`' | '(' | ')' | '*')).filter(|w| !w.is_empty()).collect();
        let lead_in = t.iter().take_while(|w| FILL.contains(w) || ["ok", "okay", "so", "hey", "thanks"].contains(w)).count();
        if imperative && t.get(lead_in).is_some_and(|w| RUN.contains(w)) {
            return Some(RUN_WHY);
        }
        if imperative && t.get(lead_in).is_some_and(|w| FIRST.contains(w)) {
            return Some(WORK_WHY);
        }
        for a in ASKS {
            let a: Vec<&str> = a.split(' ').collect();
            for at in (0..t.len()).filter(|&i| t[i..].starts_with(&a)) {
                if t[..at].iter().any(|w| opener(w)) {
                    continue;
                }
                let Some(verb) = t[at + a.len()..].iter().find(|w| !FILL.contains(w)) else { continue };
                if is(verb, RUN) {
                    return Some(RUN_WHY);
                }
                if is(verb, WORK) {
                    return Some(WORK_WHY);
                }
            }
        }
    }
    None
}

/// The first line of the message that hands question `b` to its answerer: how it's known while it's on its way.
pub(super) fn header(b: &Band) -> String {
    format!("[From #{} {} · question for #{} · round {} of {ROUNDS}]", b.item.as_deref().unwrap_or(""), b.by, b.to_item, b.round)
}

/// Question `b` sent to whoever holds its item, and marked delivered (handed over: its five minutes count from when
/// it reaches that session, peer_hub.rs).
pub(super) fn deliver(b: &mut Band, now: u64, fx: &mut Effects) {
    let asker = b.item.clone().unwrap_or_default();
    let message = format!(
        "{}\n{}\n\n(Answer with: REPLY ITEM: #{asker} | <words>; facts only — a choice for the user goes as CHOICE: #{asker} | <question>)",
        header(b),
        b.text
    );
    fx.sends.push(kinded((b.to_sid.clone(), message), Kind::Note));
    (b.state, b.delivered) = ("delivered".into(), now);
}

/// Question `b`'s message is still on its way to its answerer: kept in Cue for its turn's end, or handed to it mid-turn
/// and not taken yet (it reads it when that turn ends).
pub(super) fn on_its_way(st: &Store, b: &Band) -> bool {
    let head = header(b);
    let sid = b.to_sid.as_str();
    let busy = st.sessions.state(sid).as_deref() == Some("working") || st.sessions.compacting_since(sid) > 0;
    st.sessions.held(sid).is_some_and(|h| h.text.contains(&head)) || (busy && st.sessions.all_pending(sid).iter().any(|t| t.contains(&head)))
}

/// Since when session `sid`'s machine hasn't answered (hub/sessions.rs marks it); None while it does, or it's here.
pub(super) fn away_since(st: &Store, sid: &str) -> Option<u64> {
    st.sessions.get(sid).map(|s| s.origin.machine.clone()).filter(|m| !m.is_empty()).and_then(|m| crate::hub::machine_quiet_since(st, &m))
}

/// Whether session `sid` runs on a machine Cue can't reach now.
pub(super) fn machine_away(st: &Store, sid: &str) -> bool {
    away_since(st, sid).is_some()
}

/// Where in the bands the latest round from item `item` to item `to` is, whatever its state.
fn latest_round(st: &Store, item: &str, to: &str) -> Option<usize> {
    st.desk.bands.iter().rposition(|b| b.kind == "peer" && b.item.as_deref() == Some(item) && b.to_item == to)
}

/// Where in the bands the latest round from item `item` to item `to` is, while its thread is open.
pub(super) fn latest(st: &Store, item: &str, to: &str) -> Option<usize> {
    latest_round(st, item, to).filter(|&i| OPEN.contains(&st.desk.bands[i].state.as_str()))
}

/// Answered thread round `b` has had no new question for `QUIET_MS`: it's over.
pub(super) fn quiet_over(b: &Band, now: u64) -> bool {
    b.state == "answered" && now.saturating_sub(b.answered) >= QUIET_MS
}

/// Who gets what's sent to band `b`'s asker: whoever holds its item now, else the session that asked.
pub(super) fn asker_to(st: &Store, b: &Band) -> String {
    b.item.as_deref().and_then(|i| st.desk.item(i)).and_then(|i| i.holder.as_ref()).map(|h| h.to().to_string()).unwrap_or_else(|| b.sid.clone())
}

/// The questions from item `about` to the items `mine` (session `sid` holds them) it may answer: each one's latest
/// round, open, or gone to the lead with no answer yet (a late answer still counts). The one to answer first: not
/// answered yet, asked of `sid` itself, the oldest.
fn answerable(st: &Store, sid: &str, about: &str, mine: &[String]) -> Vec<usize> {
    let ok = |b: &Band| (OPEN.contains(&b.state.as_str()) && b.state != "machine_away") || (b.state == "to_lead" && b.answer.is_empty());
    let mut out: Vec<usize> = mine.iter().filter_map(|m| latest_round(st, about, m)).filter(|&i| ok(&st.desk.bands[i])).collect();
    out.sort_by_key(|&i| {
        let b = &st.desk.bands[i];
        (b.answered != 0, b.to_sid != sid, b.at)
    });
    out
}

/// Session `sid` said REPLY ITEM about item `about`: an answer to its open question to an item `sid` holds, sent back;
/// or, from the asker, the end of its own thread (`done`; with no words and a thread of its own to #about, that one,
/// though it's asked by #about too). Err: what it's told.
fn reply(st: &mut Store, sid: &str, about: &str, words: &str, done: bool, now: u64, fx: &mut Effects) -> Result<(), String> {
    let about = st.desk.canon(about);
    let words = words.trim();
    let mine: Vec<String> = held(st, sid).into_iter().map(|i| i.id).collect();
    let name = st.sessions.get(sid).map(shown_name).unwrap_or_default();
    let own = mine.iter().find_map(|m| latest(st, m, &about));
    let answers = answerable(st, sid, &about, &mine);
    if let Some(&i) = answers.first().filter(|_| !(done && words.is_empty() && own.is_some())) {
        let more = answers.iter().skip(1).find(|&&j| st.desk.bands[j].answered == 0).map(|&j| st.desk.bands[j].to_item.clone());
        return answer(st, sid, (&name, &about, words, done), i, more, now, fx);
    }
    let Some(b) = own.map(|i| st.desk.bands[i].clone()) else {
        return Err(format!("REPLY ITEM: not sent: no open question from #{about} to an item you hold."));
    };
    if !done {
        return Err(format!("REPLY ITEM: not sent: REPLY answers a question from #{about}. To ask #{about} more, write ASK ITEM: #{about} | <question>; to end the thread, REPLY ITEM: #{about} | <words> | done."));
    }
    if let Some(why) = hands_work(words, false) {
        return Err(format!("REPLY ITEM: not sent to #{about}: {why}"));
    }
    if !sent_once(st, sid, &format!("peer reply|{about}|{words}|{done}")) {
        return Ok(());
    }
    if !words.is_empty() {
        let message = format!("[Reply from #{} {name} · thread closed]\n{words}", b.item.clone().unwrap_or_default());
        let to = st.desk.item(&about).and_then(|i| i.holder.as_ref()).map(|h| h.to().to_string()).unwrap_or(b.to_sid.clone());
        fx.sends.push(kinded((to, message), Kind::Note));
    }
    end(st, &b.thread, "done", "", now, fx);
    Ok(())
}

/// Session `sid` (`name`) answers round `i` of a question from item `about` with `words` (`done`: and ends the
/// thread). An answer is never written over; one to a question gone to the lead is kept and passed on all the same.
/// `more`: another item of `sid`'s that #about asked and is still waiting, which it's told of.
fn answer(st: &mut Store, sid: &str, (name, about, words, done): (&str, &str, &str, bool), i: usize, more: Option<String>, now: u64, fx: &mut Effects) -> Result<(), String> {
    if st.desk.bands[i].answered != 0 && !done {
        return Err(format!("REPLY ITEM: not sent to #{about}: you answered its question this round already. It asks again with ASK ITEM if it needs more."));
    }
    if let Some(why) = hands_work(words, false) {
        return Err(format!("REPLY ITEM: not sent to #{about}: {why}"));
    }
    if !sent_once(st, sid, &format!("peer reply|{about}|{words}|{done}")) {
        return Ok(());
    }
    let b = &mut st.desk.bands[i];
    let late = b.state == "to_lead";
    if b.answer.is_empty() && (!words.is_empty() || b.answered == 0) {
        (b.answered, b.answer) = (now, words.to_string());
    }
    if !late {
        b.state = "answered".into();
    }
    (b.to_name, b.to_sid) = (name.to_string(), sid.to_string());
    let b = b.clone();
    fx.bands.push(b.clone());
    if !words.is_empty() {
        let after = if late { "\n(Your question had gone to the lead already: tell the lead if this settles it.)" } else if done { "\n(Thread closed.)" } else { "" };
        let message = format!("[Reply from #{} {name} · to your question on #{about} · round {} of {ROUNDS}]\n{words}{after}", b.to_item, b.round);
        fx.sends.push(kinded((asker_to(st, &b), message), Kind::Note));
    }
    if done && !late {
        end(st, &b.thread, "done", "", now, fx);
    }
    match more {
        Some(m) => Err(format!("REPLY ITEM: that answered #{about}'s question to #{}; its question to #{m} is still open: answer it with another REPLY ITEM: #{about} | <words>.", b.to_item)),
        None => Ok(()),
    }
}

/// Session `sid` said its open question from item `about` is a choice for you (CHOICE): the thread ends, the question
/// goes on your Needs you naming both items, and the asker is told. Err: what it's told.
fn choice(st: &mut Store, sid: &str, about: &str, q: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    let about = st.desk.canon(about);
    let mine: Vec<String> = held(st, sid).into_iter().map(|i| i.id).collect();
    let Some(i) = answerable(st, sid, &about, &mine).into_iter().find(|&i| st.desk.bands[i].state != "to_lead") else {
        return Err(format!("CHOICE: not sent: no open question from #{about} to an item you hold. A question of your own for the user goes in your reply."));
    };
    if let Some(why) = hands_work(q, false) {
        return Err(format!("CHOICE: not sent: {why}"));
    }
    if !sent_once(st, sid, &format!("peer choice|{about}|{}", q.trim())) {
        return Ok(());
    }
    let name = st.sessions.get(sid).map(shown_name).unwrap_or_default();
    let b = &mut st.desk.bands[i];
    (b.answered, b.answer, b.to_name, b.to_sid) = (now, q.trim().to_string(), name.clone(), sid.to_string());
    let b = b.clone();
    end(st, &b.thread, "choice", "", now, fx);
    let asker = asker_to(st, &b);
    let message = format!(
        "[Reply from #{} {name} · to your question on #{about} · round {} of {ROUNDS}]\n#{} says this is a choice for the user: {}\n(It's on the user's Needs you, naming #{about} and #{}; their answer comes to you both.)",
        b.to_item, b.round, b.to_item, q.trim(), b.to_item
    );
    fx.sends.push(kinded((asker.clone(), message), Kind::Note));
    let question = format!("#{about} and #{} ask you: {}", b.to_item, q.trim());
    fx.choices.push(Choice { thread: b.thread.clone(), project: b.from.clone(), asker_sid: asker, item: about, to_item: b.to_item.clone(), question });
    Ok(())
}

/// Thread `thread`'s rounds, oldest first.
fn rounds(st: &Store, thread: &str) -> Vec<Band> {
    let mut out: Vec<Band> = st.desk.bands.iter().filter(|b| b.kind == "peer" && b.thread == thread).cloned().collect();
    out.sort_by_key(|b| b.round);
    out
}

/// Thread `thread` goes to the lead (`why`; `more`: a question past the cap, folded in): ended so, and the whole
/// exchange sent to the lead of the asker's Desk as a TO LEAD from the asker (heard.rs `to_lead_said`'s way).
pub(super) fn to_lead(st: &mut Store, thread: &str, why: &str, more: Option<&str>, now: u64, fx: &mut Effects) {
    let all = rounds(st, thread);
    let Some(last) = all.last().cloned() else { return };
    let item = last.item.clone().unwrap_or_default();
    let mut words = format!("My questions to #{} ({}) went to you: {why}.", last.to_item, last.to_name);
    for b in &all {
        let answer = if b.answer.is_empty() { "no answer".to_string() } else { format!("answer: {}", b.answer) };
        words.push_str(&format!("\nRound {}: {} | {answer}", b.round, b.text));
    }
    if let Some(m) = more {
        words.push_str(&format!("\nAsked next: {}", m.trim()));
    }
    end(st, thread, "to_lead", why, now, fx);
    let title = st.desk.item(&item).map(|i| i.title.clone()).unwrap_or_default();
    let message = crate::desk::relay_words(&last.by, Some((&item, &title)), &words);
    let key = crate::desk::tell::lead_band(st, &last.from, &last.by, &last.sid, &last.from, Some(&item), &words, now, fx);
    fx.to_lead.push((last.from.clone(), last.sid.clone(), message, words, key));
}

/// Thread `thread` ends as `state` ("done", "choice", "to_lead"; `why` for the lead's): its last round marked, its
/// earlier rounds "closed" (so none of them reads as open to the tick again), and the lead's one line in its Desk's
/// Activity (not its chat): "#1831 asked #1832 · 2 rounds · settled: …".
pub(super) fn end(st: &mut Store, thread: &str, state: &str, why: &str, now: u64, fx: &mut Effects) {
    let Some(last) = st.desk.bands.iter().rposition(|b| b.kind == "peer" && b.thread == thread) else { return };
    for (i, b) in st.desk.bands.iter_mut().enumerate() {
        if i != last && b.kind == "peer" && b.thread == thread && OPEN.contains(&b.state.as_str()) {
            b.state = "closed".into();
            fx.bands.push(b.clone());
        }
    }
    let b = &mut st.desk.bands[last];
    b.state = state.into();
    if !why.is_empty() {
        b.why = why.into();
    }
    let b = b.clone();
    fx.bands.push(b.clone());
    let how = match state {
        "done" if b.answer.is_empty() && !why.is_empty() => format!("closed: {why}"),
        "done" => format!("settled: {}", first_words(if b.answer.is_empty() { &b.text } else { &b.answer })),
        "choice" => format!("sent to you as a choice: {}", first_words(&b.answer)),
        _ => format!("went to the lead: {why}"),
    };
    let rounds = if b.round == 1 { "1 round".to_string() } else { format!("{} rounds", b.round) };
    let line = format!("#{} asked #{} · {rounds} · {how}", b.item.clone().unwrap_or_default(), b.to_item);
    decide_call(st, &b.from, b.item.clone(), &b.by, &b.sid, (&line, "", true), true, now, fx);
}

/// The first few words of `text`, for a one-line note.
fn first_words(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() <= 12 { words.join(" ") } else { format!("{}…", words[..12].join(" ")) }
}
