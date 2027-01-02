//! Each line of a session's turn carried out once (#1172, #2073). Cue reads a turn whole each time it stops (hook/mod.rs
//! `final_turn`: all it wrote since its last prompt), and a session woken by a teammate finishing or a background task
//! gets no prompt: its turn grows, its old lines read again. What each session's last turns said, and which of their
//! lines were carried out, is kept in the database (db/said_once.rs), so a restart between two reads changes nothing.

use crate::desk::hub::prelude::*;
use crate::desk::parse::{self, Line};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

/// What stands between two replies of one turn, read as one text: two blank lines. A line's words never go on into the
/// next reply, so a turn that goes on leaves the lines already carried out as they were (#2073).
pub(crate) const REPLY_ENDS: &str = "\n\n\n";

/// How many of a session's last turns Cue remembers what they sent (`turn_read`).
const TURNS_KEPT: usize = 32;

/// One turn of a session's, as read so far.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SaidTurn {
    /// Its words as last read.
    text: String,
    /// The prompt that began it, as its log names it (hub/turn_once.rs `turn_key`); "" when its log doesn't say.
    key: String,
    /// The messages it sent (`sent_once`).
    sent: BTreeSet<String>,
    /// Its lines carried out (`fresh`).
    lines: BTreeSet<String>,
}

/// Session `sid`'s turn begun by prompt `key` ended saying `text`: kept as the turn its messages are sent from. The turn
/// that prompt began is this one. Else, words that go on from one read (or that it holds) are that turn, the last read
/// or an older one (#1415: a lead's turn of days ago, looked up again after it had ended other turns, sent its NOTE
/// again), unless another prompt began it: the same words answering a new message are said anew. (Fewer words than were
/// read are still that turn: one that ended on an API error, sent again, says its lines without the error, #1598.)
/// Anything else is a new turn, with nothing sent. The turn read is the one `sent_once` and `fresh` note on.
pub(crate) fn turn_read(st: &mut Store, sid: &str, text: &str, key: &str) {
    let text = text.trim();
    let turns = st.desk.run.turn_sent.entry(sid.to_string()).or_default();
    let anew = |t: &SaidTurn| !key.is_empty() && !t.key.is_empty() && t.key != key && t.text.len() <= text.len();
    let goes_on = |t: &SaidTurn| (!t.text.is_empty() || t.key.is_empty()) && (text.starts_with(t.text.as_str()) || t.text.starts_with(text));
    let same = turns.iter().rposition(|t| !key.is_empty() && t.key == key).or_else(|| turns.iter().rposition(|t| goes_on(t) && !anew(t)));
    let mut turn = same.map(|i| turns.remove(i)).unwrap_or_default();
    if turn.key != key {
        turn.lines.clear();
        turn.key = key.to_string();
    }
    turn.text = text.to_string();
    turns.push(turn);
    let over = turns.len().saturating_sub(TURNS_KEPT);
    turns.drain(..over);
}

/// The turn prompt `key` began, for what's read of it before its Desk lines are (its crew and Inbox lines).
pub(crate) fn turn_at(st: &mut Store, sid: &str, key: &str) {
    if key.is_empty() {
        return;
    }
    let turns = st.desk.run.turn_sent.entry(sid.to_string()).or_default();
    let turn = turns.iter().rposition(|t| t.key == key).map(|i| turns.remove(i));
    turns.push(turn.unwrap_or_else(|| SaidTurn { key: key.to_string(), ..Default::default() }));
}

/// Message `id` (what it is, who or what it's to, and its words) goes from session `sid`'s turn for the first time
/// (#1172): true, and it's noted as sent; false when this turn sent it already.
pub(crate) fn sent_once(st: &mut Store, sid: &str, id: &str) -> bool {
    let turns = st.desk.run.turn_sent.entry(sid.to_string()).or_default();
    if turns.is_empty() {
        turns.push(Default::default());
    }
    turns.last_mut().is_some_and(|t| t.sent.insert(id.to_string()))
}

/// Those of `lines` (each named by `id`, read as `what`) session `sid`'s turn hasn't had carried out, now noted as
/// carried out. The same line written twice in a turn is two. All of them when nothing says which turn it is.
pub(crate) fn fresh<T>(st: &mut Store, sid: &str, what: &str, lines: Vec<T>, id: impl Fn(&T) -> String) -> Vec<T> {
    let Some(turn) = st.desk.run.turn_sent.get_mut(sid).and_then(|t| t.last_mut()).filter(|t| !t.key.is_empty()) else { return lines };
    let mut times: HashMap<String, usize> = HashMap::new();
    lines
        .into_iter()
        .filter(|l| {
            let id = id(l);
            let n = times.entry(id.clone()).or_default();
            *n += 1;
            turn.lines.insert(format!("{what}|{n}|{id}"))
        })
        .collect()
}

/// A lead's lines in `text` still to carry out (`fresh`). An ITEM line read before stays while its item is open: it files
/// nothing again, and a later line's "#new" means it.
pub(crate) fn lead_lines(st: &mut Store, sid: &str, text: &str) -> Vec<Line> {
    let all: Vec<(usize, Line)> = parse::lines(text).into_iter().enumerate().collect();
    let new: Vec<usize> = fresh(st, sid, "lead", all.clone(), |(_, l)| format!("{l:?}")).into_iter().map(|(n, _)| n).collect();
    let open = |title: &str| st.desk.items.iter().any(|i| i.state != "done" && i.title.trim().eq_ignore_ascii_case(title.trim()));
    all.into_iter().filter(|(n, l)| new.contains(n) || matches!(l, Line::Item { title, .. } if open(title))).map(|(_, l)| l).collect()
}

/// The lines in `text` session `sid`'s turn hasn't had carried out by the reader `what` (`fresh`).
pub(crate) fn lines(st: &mut Store, sid: &str, what: &str, text: &str) -> Vec<Line> {
    fresh(st, sid, what, parse::lines(text), |l| format!("{l:?}"))
}

/// What names a DONE line carried out, among a turn's lines (`fresh`): the line as it was written, its commit too.
fn done_key(line: &str) -> Option<String> {
    let t = line.trim();
    parse::lines(t).iter().any(|l| matches!(l, Line::Done { .. })).then(|| t.to_string())
}

/// `text` (session `sid`'s turn, ending on the message `last`) without the DONE lines this turn had carried out before
/// (#2206). A turn read again holds them still: one that goes on with no new prompt, or one read from a log here that
/// fell behind, so its new message stands after an old turn's words. Those in `last` are always new.
pub(crate) fn new_dones(st: &Store, sid: &str, text: &str, last: &str) -> String {
    let Some(turn) = st.desk.run.turn_sent.get(sid).and_then(|t| t.last()) else { return text.to_string() };
    let last = last.trim();
    let Some(before) = text.trim_end().strip_suffix(last).filter(|_| !last.is_empty()) else { return text.to_string() };
    let mut times: HashMap<String, usize> = HashMap::new();
    let kept: Vec<&str> = before
        .split('\n')
        .filter(|l| {
            let Some(id) = done_key(l) else { return true };
            let n = times.entry(id.clone()).or_default();
            *n += 1;
            !turn.lines.contains(&format!("done|{n}|{id}"))
        })
        .collect();
    format!("{}{last}", kept.join("\n"))
}

/// The DONE lines in `text`, session `sid`'s whole turn, were carried out (`new_dones`). Noted for a turn its log doesn't
/// name too: one that goes on is known by its words (`turn_read`).
pub(crate) fn dones_heard(st: &mut Store, sid: &str, text: &str) {
    let Some(turn) = st.desk.run.turn_sent.get_mut(sid).and_then(|t| t.last_mut()) else { return };
    let mut times: HashMap<String, usize> = HashMap::new();
    for id in text.lines().filter_map(done_key) {
        let n = times.entry(id.clone()).or_default();
        *n += 1;
        turn.lines.insert(format!("done|{n}|{id}"));
    }
}

/// The DECIDED calls in `text` session `sid`'s turn hasn't had noted yet.
pub(crate) fn calls(st: &mut Store, sid: &str, text: &str) -> Vec<(String, String, bool)> {
    fresh(st, sid, "call", crate::sessions::crew_log::calls_marked(text), |(what, why, _)| format!("{what}|{why}"))
}

/// Those of `lines` Cue couldn't read that session `sid` hasn't been told of in this turn.
pub(crate) fn untold(st: &mut Store, sid: &str, what: &str, lines: Vec<String>) -> Vec<String> {
    fresh(st, sid, what, lines, String::clone)
}
