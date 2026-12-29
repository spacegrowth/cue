//! Your talk with a session (#2069): what you write to a session about its item goes straight to it, and its lead gets
//! no copy (#276), so the lead's messages to it were written without knowing it. Here: your latest words to a session,
//! read from its own chat (wherever it runs, Away on or off), for the item's line in the lead's Desk block
//! (`block_words`) and for what the lead is told right after a line of its went to a session you wrote to since its
//! turn began (turn/said/talk_said.rs). Nothing is held back: every message goes as it always did, in the order Cue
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

/// Whether `e` is words of yours (not Cue's, not a card's answer, not one the agent never took).
fn is_yours(e: &crate::model::Exchange) -> bool {
    e.role == "you" && !e.cue && !e.decision && !e.unsent && !e.own_words().trim().is_empty()
}

/// Your latest words to session `sid` written after `after` (ms): when, and the words, yours alone (Cue's "About #12
/// (…): " left out). A message still kept for its turn's end counts.
pub(crate) fn yours(st: &Store, sid: &str, after: u64) -> Option<(u64, String)> {
    let s = st.sessions.get(sid)?;
    let held = s.held.iter().filter(|e| is_yours(e));
    held.chain(s.thread.iter().rev().filter(|e| is_yours(e))).map(|e| (written(e), e.own_words().trim().to_string())).filter(|(at, _)| *at > after).max_by_key(|(at, _)| *at)
}

/// Words `w` on one line, cut short for the lead.
pub(crate) fn short(w: &str) -> String {
    let one = w.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() <= WORDS_CHARS {
        return one;
    }
    format!("{}…", one.chars().take(WORDS_CHARS).collect::<String>().trim_end())
}

/// When lead `lsid` of Desk `project` last took something in (ms): its last Desk block, or the message its latest turn
/// began on (Cue's answers to its lines carry no block), the later. Your words after it are news to the lead.
pub(crate) fn lead_turn_at(st: &Store, project: &str, lsid: &str) -> u64 {
    let block = st.desk.run.blocks.get(project).map_or(0, |s| s.at);
    let took = st.sessions.get(lsid).and_then(|s| s.thread.iter().rev().find(|e| e.role != "agent" && !e.pending && !e.unsent)).map_or(0, |e| e.at_ms);
    block.max(took)
}

/// Item `it`'s line in its lead's Desk block (#2069 a): your latest words to its holder since the lead's last turn,
/// short; "" when there are none. Never wakes the lead: it's read with its next message.
pub(crate) fn block_words(st: &Store, it: &DeskItem) -> String {
    let Some(h) = it.holder.as_ref() else { return String::new() };
    let lead = st.desk.lead_sid(&it.project).map_or(0, |l| lead_turn_at(st, &it.project, l));
    let after = lead.max(since_held(it, h.to()));
    match yours(st, h.to(), after) {
        Some((_, w)) => format!(" | the user wrote to its session since your last turn (their words win): \"{}\"", short(&w)),
        None => String::new(),
    }
}
