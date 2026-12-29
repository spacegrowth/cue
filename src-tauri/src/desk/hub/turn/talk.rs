//! Your talk with a session (#2069): what you write to a session about its item goes straight to it, and its lead gets
//! no copy (#276), so the lead's messages to it were written without knowing it. Here: your latest words to a session,
//! read from its own chat (wherever it runs, Away on or off), for the item's line in the lead's Desk block
//! (`block_words`) and for what the lead is told, once, right after a line of its went to a session you wrote to after
//! its last block was made (turn/said/talk_said.rs). Only words you typed or said count, never Cue's (`words`). Nothing is held back: every message goes as it always did, in the order Cue
//! always sent them (docs/desk-talk.md).

use crate::desk::hub::prelude::*;
use crate::desk::DeskItem;

/// How far back your words count when the lead has had nothing since a restart: half an hour.
pub(crate) const LOOK_BACK_MS: u64 = 30 * 60_000;

/// How much of your words the lead is shown (chars).
const WORDS_CHARS: usize = 160;

/// When session `sid` began on item `it` (ms), so only your words to it since then are about its work on it; 0 when
/// it isn't the item's holder.
pub(crate) fn since_held(it: &DeskItem, sid: &str) -> u64 {
    let Some(h) = it.holder.as_ref().filter(|h| h.to() == sid) else { return 0 };
    it.held_from.as_ref().filter(|(by, _)| *by == h.sid || *by == sid).map_or(0, |(_, from)| *from)
}

/// When a message of yours was written: a kept or queued one by when you wrote it.
fn written(e: &crate::model::Exchange) -> u64 {
    if e.written_ms > 0 { e.written_ms } else { e.at_ms }
}

/// The words in `e` you typed or said yourself to session `sid`, alone; "" when there are none. Only what you wrote
/// counts, never a note, brief, answer, report or notice Cue delivered: a message marked Cue's, the parts of a kept
/// message that are Cue's (one kept for a busy session's turn end is never marked `cue` whole, which is how a lead's
/// first NOTE was once quoted back to it as yours), and anything the Desk itself sent that session lately, should its
/// mark ever be lost (a restart, a message held past Cue's memory of its words).
fn words(st: &Store, sid: &str, e: &crate::model::Exchange) -> String {
    if e.unsent {
        return String::new();
    }
    let mut w = st.sessions.words_of_yours(e);
    for sent in st.desk.run.sent.get(sid).into_iter().flatten().map(|t| t.trim()).filter(|t| !t.is_empty()) {
        w = w.replace(sent, "");
    }
    w.trim().to_string()
}

/// Your latest words to session `sid` written after `after` (ms): when, and the words, yours alone. A message still
/// kept for its turn's end counts.
pub(crate) fn yours(st: &Store, sid: &str, after: u64) -> Option<(u64, String)> {
    let s = st.sessions.get(sid)?;
    let all = s.held.iter().chain(s.thread.iter().rev()).filter(|e| written(e) > after);
    all.map(|e| (written(e), words(st, sid, e))).filter(|(_, w)| !w.is_empty()).max_by_key(|(at, _)| *at)
}

/// Words `w` on one line, cut short for the lead.
pub(crate) fn short(w: &str) -> String {
    let one = w.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() <= WORDS_CHARS {
        return one;
    }
    format!("{}…", one.chars().take(WORDS_CHARS).collect::<String>().trim_end())
}

/// How long ago `at` was at `now`, short: "just now", "4m ago", "2h ago".
pub(crate) fn ago(at: u64, now: u64) -> String {
    match now.saturating_sub(at) / 60_000 {
        0 => "just now".into(),
        m if m < 60 => format!("{m}m ago"),
        m => format!("{}h ago", m / 60),
    }
}

/// Up to when the lead of Desk `project` has your words to session `sid` (ms): its last Desk block was made then (it
/// showed them), or it was told them right after a line of its (told once). With no block noted yet (a new lead, a
/// restart): the message its latest turn began on (its first carries the whole Desk), at most half an hour back.
pub(crate) fn seen_till(st: &Store, project: &str, sid: &str, now: u64) -> u64 {
    let block = st.desk.run.blocks.get(project).map_or(0, |b| b.at);
    let took = || {
        let lead = st.desk.lead_sid(project).and_then(|l| st.sessions.get(l));
        lead.and_then(|s| s.thread.iter().rev().find(|e| e.role != "agent" && !e.pending && !e.unsent)).map_or(0, |e| e.at_ms)
    };
    let block = if block > 0 { block } else { now.saturating_sub(LOOK_BACK_MS).max(took()) };
    block.max(st.desk.run.talk_told.get(sid).copied().unwrap_or(0))
}

/// Item `it`'s line in its lead's Desk block (#2069 a): your latest words to its holder the lead hasn't had yet, short,
/// and how long ago you wrote them; "" when there are none. Read from what you wrote (`Hub::prompt_from_you` notes
/// it), never waking the lead: it's read with its next message.
pub(crate) fn block_words(st: &Store, it: &DeskItem) -> String {
    let Some(h) = it.holder.as_ref() else { return String::new() };
    let now = crate::clock::now_ms();
    let after = seen_till(st, &it.project, h.to(), now).max(since_held(it, h.to()));
    match yours(st, h.to(), after) {
        Some((at, w)) => format!(" | the user wrote to its session {} (their words win): \"{}\"", ago(at, now), short(&w)),
        None => String::new(),
    }
}
