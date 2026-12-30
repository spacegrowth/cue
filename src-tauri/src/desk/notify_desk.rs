//! Your words to the Desk lead about the whole Desk (#2084), read by Cue itself: to be told once all of it is done
//! ("tell me when the Desk is done", "play a sound when everything's finished"), not to be after all ("don't tell me
//! when the Desk is done"), and when that will be ("when are you gonna be done?"). One item's ("tell me when #12
//! lands", "fix it and tell me when it's done") stay notify_ask.rs's.

use super::notify_ask::{ids_in, sentences, when_first, word_at, without_about, ASKED, ASKS, NOT, SOUNDS as PLAY};

/// Asks for a sound, beside `ASKS` and notify_ask.rs's.
const SOUNDS: &[&str] = &["a sound", "some sound", "ring", "beep", "chime"];
/// Names the whole Desk's work. "These", "those" and "them" are the items just talked of (notify_ask.rs).
const WHOLE: &[&str] = &[
    "the desk", "this desk", "desk is", "desk's", "whole desk", "everything", "every item", "all items", "all the items", "all of it", "all the work", "all done", "all finished", "all landed", "nothing is left", "nothing's left", "nothing left", "you're all", "you are all",
];
/// The lead's own work: the whole Desk's only when the message asks for nothing else ("fix it and tell me when you're
/// done" is that item's).
const YOU: &[&str] = &["you're done", "you are done", "you're finished", "you are finished", "you finish", "you get done", "you're through", "you will be done"];
/// What it waits for.
const OVER: &[&str] = &["done", "finish", "land", "complete", "through", "nothing", "empty", "idle", "stops", "ready", "in main", "on main"];
/// Turns it off, said with what it is.
const OFF: &[&str] = &["turn off", "turn that off", "switch off", "cancel", "stop telling", "stop the sound"];

/// What your words ask of the Desk's own Tell me.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Ask {
    On,
    Off,
}

fn plain(text: &str) -> String {
    text.to_lowercase().replace(['\u{2019}', '\u{2018}'], "'")
}

fn has(s: &str, words: &[&str]) -> bool {
    words.iter().any(|w| word_at(s, w).is_some())
}

/// What `text` asks of the Desk's Tell me; None for nothing of the kind. A message from an item's page is that item's.
pub(crate) fn asked(text: &str) -> Option<Ask> {
    let lower = plain(text);
    if without_about(&lower).len() != lower.len() {
        return None;
    }
    let all = sentences(&lower);
    all.iter().find_map(|s| read(s, all.len() == 1))
}

/// Sentence `s`, `alone` when it's the whole message.
fn read(s: &str, alone: bool) -> Option<Ask> {
    let s = s.trim_start_matches(|c: char| !c.is_alphanumeric());
    // "the desk item is done" and "#12" are one item's.
    if !ids_in(s).is_empty() || has(s, &["desk item", "desk page", "desk's page"]) || ASKED.iter().any(|a| s.starts_with(a)) {
        return None;
    }
    if has(s, OFF) && has(s, WHOLE) && has(s, &["when", "sound", "tell me"]) {
        return Some(Ask::Off);
    }
    // "When the Desk is done, let me know".
    let of_these = has(s, &["these", "those", "them", "they", "they're", "both"]);
    if of_these {
        return None;
    }
    let asks: Vec<&str> = ASKS.iter().chain(PLAY).copied().collect();
    if let Some((what, not)) = when_first(s, &asks).filter(|(what, _)| (has(what, WHOLE) || (alone && has(what, YOU))) && has(what, OVER)) {
        let _ = what;
        return Some(if not { Ask::Off } else { Ask::On });
    }
    let ask = ASKS.iter().chain(PLAY).chain(SOUNDS).filter_map(|a| word_at(s, a).map(|n| (n, a.len()))).min()?;
    let (before, after) = (&s[..ask.0], &s[ask.0 + ask.1..]);
    // What comes after its "when".
    let when = ["when", "once", "as soon as", "after"].iter().filter_map(|w| word_at(after, w).map(|n| n + w.len())).min()?;
    let what = &after[when..];
    // Nothing but the ask: a few words before it ("hey, can you", "ok so"), no work of its own.
    let bare = alone && before.split_whitespace().count() <= 4 && !has(before, &["and", "then", "do", "fix", "add"]);
    if !(has(what, WHOLE) || (bare && has(what, YOU))) || !has(what, OVER) {
        return None;
    }
    let clause = before.rsplit([',', ':']).next().unwrap_or("");
    Some(if NOT.iter().any(|n| clause.contains(n)) { Ask::Off } else { Ask::On })
}

/// Whether `text` asks when the work will be done: "when are you gonna be done?", "how much longer?", "what's the ETA?".
/// A request to be told then isn't one. Read wide: it only adds the range to the lead's block.
pub(crate) fn asks_when(text: &str) -> bool {
    let lower = plain(text);
    sentences(without_about(&lower)).into_iter().any(|s| {
        if has(s, &["how long", "how much longer", "how much time", "eta", "what time", "how soon"]) {
            return true;
        }
        let Some(at) = word_at(s, "when") else { return false };
        let rest = &s[at + 4..];
        let told = ASKS.iter().chain(PLAY).chain(SOUNDS).any(|a| word_at(&s[..at], a).is_some()) || when_first(s, ASKS).is_some();
        let asks = ["'s ", " is", " are", " will", " would", " do ", " does", " can", " could", " might", " should"].iter().any(|w| rest.starts_with(w));
        !told && asks && has(rest, OVER)
    })
}

/// Whether an `INBOX:` line's title, or its first part, waits on the whole Desk: "when the Desk is done".
pub(crate) fn when_desk(title: &str) -> bool {
    let t = plain(title);
    let t = t.trim();
    t.starts_with("when ") && ids_in(t).is_empty() && has(t, &["the desk", "this desk", "desk is", "everything"]) && has(t, OVER)
}

/// What an `INBOX:` line's title turns off: "stop when #12 and #14 land" those items, "stop when the Desk is done" the
/// whole Desk's (Some(None)). None for any other.
pub(crate) fn stop_when(title: &str) -> Option<Option<Vec<String>>> {
    let t = plain(title);
    let rest = t.trim().strip_prefix("stop ")?;
    let ids = ids_in(rest);
    if rest.starts_with("when ") && !ids.is_empty() { Some(Some(ids)) } else { when_desk(rest).then_some(None) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asking_to_be_told_when_the_whole_desk_is_done_is_heard_however_its_said() {
        for yes in [
            "tell me when the Desk is done", "Tell me when the Desk's done.", "let me know once everything is finished", "ping me when all of it has landed",
            "play a sound when the desk is done", "Can you play some sound when you're all done?", "hey, tell me when you're done", "Can you let me know when you're done?",
            "When the Desk is done, let me know", "once everything has landed play a sound",
            "I want some sound to be played when the desk is done", "Looks good. Tell me when all the items are done", "lmk when nothing is left to run and the desk is empty",
        ] {
            assert_eq!(asked(yes), Some(Ask::On), "{yes}");
        }
    }

    #[test]
    fn one_items_words_a_question_or_other_words_ask_nothing_of_the_desk() {
        for no in [
            "tell me when #12 lands", "Fix the footer and tell me when you're done", "add it to the Desk. tell me when it's done", "did you tell me when the desk was done?",
            "when will the desk be done?", "About #12 (Everything): tell me when everything is done", "tell me what the desk is doing", "tell me when the desk item is done",
            "tell me when all of these are done", "when these three tasks are done, let me know", "when the desk is done, tell me what changed",
            "the desk is done, looks good", "tell me when it lands", "when the desk is done, release it",
        ] {
            assert_eq!(asked(no), None, "{no}");
        }
    }

    #[test]
    fn saying_not_to_turns_it_off() {
        for off in ["don't tell me when the Desk is done", "no need to let me know when everything is done", "stop telling me when the desk is done", "turn off the tell me when the desk is done", "never mind, cancel the sound when the desk is done", "when the desk is done don't tell me"] {
            assert_eq!(asked(off), Some(Ask::Off), "{off}");
        }
    }

    #[test]
    fn asking_when_it_will_be_done_is_told_from_asking_to_be_told() {
        for yes in ["when will you be done?", "hey when are you gonna be done", "When's the desk done?", "how long until everything lands?", "how much longer", "what's the ETA?", "when do you think this will finish", "what time will it all be in"] {
            assert!(asks_when(yes), "{yes}");
        }
        for no in ["tell me when the desk is done", "play a sound when you are done", "beta is out", "when I click it the page jumps", "the footer looks off"] {
            assert!(!asks_when(no), "{no}");
        }
    }

    #[test]
    fn the_leads_own_line_for_the_desk_is_told_from_one_items() {
        assert!(when_desk("when the Desk is done") && when_desk("When everything is done"));
        assert_eq!(stop_when("stop when #12 and #14 land"), Some(Some(vec!["12".into(), "14".into()])));
        assert_eq!(stop_when("Stop when the Desk is done"), Some(None));
        assert!(stop_when("stop the build?").is_none() && stop_when("when #12 lands").is_none());
        assert!(!when_desk("when #12 lands") && !when_desk("The Desk is done") && !when_desk("when to release?"));
    }
}
