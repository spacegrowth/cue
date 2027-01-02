//! One piece of work from one message is filed once (#2127): an ITEM line the lead writes while answering a message of
//! yours that already gave an item for the same work lands on that item, whatever state it's in (at work, landing, to
//! check, done, dropped), and the lead is told its number and state. The title need not match word for word: two
//! titles sharing most of their words are the same work, two sharing some are asked about, never dropped silently.
//! A later message of yours (asking again, or saying it came back) is another message, so it files a new one. It
//! holds after a compaction, a hand-off or a restart: with no message of yours in the turn, the last message the
//! Desk filed from, lately, stands in. A whole Desk block reminds the lead what it filed from that message.

use crate::desk::DeskItem;
use crate::hub::Store;

/// Titles sharing at least this much of their words (Dice) are the same work.
const SAME: f64 = 0.75;
/// Titles sharing at least this much, but less than SAME, may be: the lead is asked.
const MAYBE: f64 = 0.25;
/// How long after an item was filed the Desk's last message stands in for a turn answering none of yours (ms).
const LATELY_MS: u64 = 24 * 3600 * 1000;
/// Dropped items kept for this check, newest last.
const DROPPED_KEPT: usize = 50;

/// What an ITEM line is, beside the items its message already gave.
#[derive(Debug, PartialEq)]
pub(crate) enum Same {
    /// Not the same work as any of them (or its message gave none): filed.
    No,
    /// The same work as item `id`: nothing new filed.
    Clear(String),
    /// Maybe the same work as item `id`: held back, the lead asked.
    Unclear(String),
}

/// The message of yours lead `lsid`'s turn answers: its words, and when it reached the lead (from its chat, when it's
/// there). None when the turn answers Cue's words.
pub(crate) fn answered(st: &Store, lsid: &str) -> Option<(String, Option<u64>)> {
    let words = crate::desk::hub::stall::unstick::yours_answered(st, lsid)?;
    Some((words.clone(), entry_at(st, lsid, &words)))
}

/// When your message `words` reached lead `lsid`, from its chat (the newest with them).
pub(crate) fn entry_at(st: &Store, lsid: &str, words: &str) -> Option<u64> {
    let thread = &st.sessions.get(lsid)?.thread;
    let yours = |text: &str| crate::desk::hub::stall::unstick::your_desk_words(st, lsid, text);
    thread.iter().rev().find(|e| e.role == "you" && !e.cue && yours(&e.text).as_deref() == Some(words)).map(|e| e.at_ms)
}

/// The message lead `lsid`'s turn comes from: yours it answers, else (its turn answers Cue's words, as after a
/// compaction, a hand-off or a restart) the last message `project`'s items were filed from lately.
fn the_message(st: &Store, lsid: &str, project: &str, now: u64) -> Option<(String, Option<u64>)> {
    answered(st, lsid).or_else(|| last_filed(st, project, now))
}

/// The newest message of yours `project`'s items (dropped ones too) were filed from, within LATELY_MS of `now`.
fn last_filed(st: &Store, project: &str, now: u64) -> Option<(String, Option<u64>)> {
    let recent = |m: &&crate::desk::model::Asked| now.saturating_sub(m.at) < LATELY_MS && !m.text.trim().is_empty();
    all(st, project).filter_map(|i| i.filed_from.as_ref()).filter(recent).max_by_key(|m| m.at).map(|m| (m.text.clone(), Some(m.at)))
}

/// `project`'s items, then those dropped lately.
fn all<'a>(st: &'a Store, project: &'a str) -> impl Iterator<Item = &'a DeskItem> {
    st.desk.items.iter().chain(st.desk.run.dropped.iter()).filter(move |i| i.project == project)
}

/// Whether item `it` was filed from message (`words`, `at`): the same words, and the same message when both times
/// are known (the same words sent again later are a message of their own).
pub(crate) fn filed_from(it: &DeskItem, words: &str, at: Option<u64>) -> bool {
    it.filed_from.as_ref().is_some_and(|m| m.text.trim() == words.trim() && at.is_none_or(|a| a == m.at))
}

/// Lead `lsid`'s ITEM line for `title` (you'll see `see`, its `why`), beside the items of `project` the message its
/// turn comes from already gave: the closest of them, when it's the same work or may be. A `why` naming that item
/// ("not #<id>") says it's different work: filed.
pub(crate) fn same_work(st: &Store, lsid: &str, project: &str, (title, see, why): (&str, &str, &str), now: u64) -> Same {
    let Some((words, at)) = the_message(st, lsid, project, now) else { return Same::No };
    let line =words_of(title);
    let with_see = words_of(&format!("{title} {see}"));
    let score = |i: &DeskItem| {
        if i.title.trim().eq_ignore_ascii_case(title.trim()) {
            return 1.0;
        }
        let it = words_of(&i.title);
        // Every word of one title in the other (two words at least): the same work, said with more or fewer words.
        let (short, long) = if line.len() <= it.len() { (&line, &it) } else { (&it, &line) };
        if short.len() >= 2 && short.iter().all(|w| long.contains(w)) {
            return 1.0;
        }
        dice(&line, &it).max(dice(&with_see, &words_of(&format!("{} {}", i.title, i.see))))
    };
    let best = all(st, project).filter(|i| filed_from(i, &words, at)).map(|i| (score(i), i)).max_by(|a, b| a.0.total_cmp(&b.0));
    let Some((s, it)) = best.filter(|(s, _)| *s >= MAYBE) else { return Same::No };
    if s >= SAME {
        return Same::Clear(it.id.clone());
    }
    if why.to_lowercase().contains(&format!("not #{}", it.id.to_lowercase())) {
        return Same::No;
    }
    Same::Unclear(it.id.clone())
}

/// What lead `lsid` is told of its ITEM line for `title` held back as maybe the same work as item `id`: once a turn.
pub(crate) fn unclear_answer(st: &mut Store, lsid: &str, id: &str, title: &str) -> Option<String> {
    if !crate::desk::hub::turn::once::sent_once(st, lsid, &format!("maybe same|{id}|{}", title.trim().to_lowercase())) {
        return None;
    }
    let (state, theirs) = state_title(st, id);
    Some(format!(
        "ITEM: {} wasn't filed: the same message already gave #{id} (\"{theirs}\", {state}), which may be the same work. If it is, nothing to do. If it's different work, say the line again with | why: not #{id}, <how it differs>.",
        title.trim()
    ))
}

/// Item `id`'s state as the lead is told it, and its title: from the Desk, or from the dropped ones.
pub(crate) fn state_title(st: &Store, id: &str) -> (String, String) {
    match st.desk.item(id) {
        Some(i) => (crate::desk::hub::stall::unstick::shown_state(st, id), i.title.trim().to_string()),
        None => ("dropped".into(), st.desk.run.dropped.iter().rev().find(|i| i.id == id).map(|i| i.title.trim().to_string()).unwrap_or_default()),
    }
}

/// Item `it`, dropped: kept a while (the newest DROPPED_KEPT), so a line from its message still finds it. Not saved.
pub(crate) fn keep_dropped(st: &mut Store, it: &DeskItem) {
    if it.filed_from.is_none() {
        return;
    }
    let kept = &mut st.desk.run.dropped;
    kept.retain(|k| k.id != it.id);
    kept.push(it.clone());
    if kept.len() > DROPPED_KEPT {
        kept.remove(0);
    }
}

/// `block_note` for a Desk block that carries the rules again (`first`: after a compaction, a hand-off or a restart);
/// "" for any other.
pub(crate) fn first_note(st: &Store, project: &str, lead: &str, first: bool, now: u64) -> String {
    if first { block_note(st, project, lead, now) } else { String::new() }
}

/// For lead `lead`'s whole Desk block (after a compaction, a hand-off or a restart): what it filed from the message its
/// turn comes from, in every state, so it doesn't file any of it again. "" when that message gave none.
pub(crate) fn block_note(st: &Store, project: &str, lead: &str, now: u64) -> String {
    let Some((words, at)) = the_message(st, lead, project, now) else { return String::new() };
    let ids: Vec<String> = all(st, project).filter(|i| filed_from(i, &words, at)).map(|i| i.id.clone()).collect();
    if ids.is_empty() {
        return String::new();
    }
    let each: Vec<String> = ids.iter().map(|id| {
        let (state, title) = state_title(st, id);
        format!("#{id} \"{title}\" ({state})")
    }).collect();
    let quoted = crate::desk::hub::stall::unstick::quoted(&words);
    format!("\nFiled already from the owner's message {quoted}: {}. Don't file any of it again; an ITEM line for the same work lands on it.", each.join(", "))
}

/// A title's words that carry its meaning: lower case, common words left out, plain endings cut.
fn words_of(text: &str) -> Vec<String> {
    const COMMON: &[&str] = &[
        "the", "and", "for", "with", "when", "that", "this", "from", "into", "its", "are", "was", "were", "not", "but", "all", "any",
        "one", "once", "even", "still", "never", "always", "again", "yet", "how", "what", "who", "can", "you", "your", "has", "have",
        "had", "will", "does", "did", "than", "then", "out", "off", "too", "each", "only", "now", "there", "they", "them", "their",
        "should", "would", "could", "isn", "doesn", "don", "won", "get", "gets", "see", "while", "after", "before", "about", "over",
        "also", "just", "some", "more", "like", "onto", "upon", "which", "where", "being", "been", "very",
    ];
    let mut out: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|w| w.chars().count() >= 3 && !COMMON.contains(&w.as_str()))
        .map(|w| stem(&w))
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Word `w` without a plain ending ("jumps", "jumped", "jumping": "jump").
fn stem(w: &str) -> String {
    for (end, keep) in [("ing", 4), ("ed", 4), ("s", 3)] {
        if let Some(root) = w.strip_suffix(end).filter(|r| r.chars().count() >= keep) {
            return root.to_string();
        }
    }
    w.to_string()
}

/// How much two sets of words share (Dice): 0 nothing, 1 all.
fn dice(a: &[String], b: &[String]) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let both = a.iter().filter(|w| b.contains(w)).count();
    2.0 * both as f64 / (a.len() + b.len()) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn score(a: &str, b: &str) -> f64 {
        dice(&words_of(a), &words_of(b))
    }

    #[test]
    fn titles_worded_differently_are_the_same_work_and_different_work_is_not() {
        assert!(score("Header jumps when scrolling", "The header jumps as you scroll") >= SAME);
        assert!(score("Stuck warnings keep coming after a helper stops", "The same request is never filed twice") < MAYBE);
        assert!(score("Header jumping while scrolling", "Header jumps") >= SAME * 0.8, "closer with the common words left out");
        let near = score("Desk header jumps", "Desk footer jumps");
        assert!((MAYBE..SAME).contains(&near), "{near}: asked, not taken for the same");
    }
}
