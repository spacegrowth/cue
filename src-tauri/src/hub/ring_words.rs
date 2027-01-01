//! Your words in a session's chat read for a sound (#2182): "play a sound when you're done", "ring when the tests pass",
//! "beep me every time it's pushed", and "never mind the sound". Only a sentence that is itself the ask counts: one that
//! only mentions a sound ("the sound is too loud", "make the app play a sound when the export ends", "play a sound when
//! the user clicks save") is work to do, not a request to Cue. The words of an item's title, a quoted line and a code
//! block are no ask either. What it sets: hub/ring.rs.

use crate::desk::notify_ask::{sentences, without_about, word_at};

/// What your words ask for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Asked {
    /// Once its work is over (the turn-done Tell me, ⌘D's); every time it is, when `every`.
    Done { every: bool },
    /// At the moment you named (`moment`, as you said it): the session says so with its `RING:` line.
    At { moment: String, every: bool },
    /// Not after all.
    Off,
}

/// What may come before the ask: "ok", "and", "can you", "please also".
const LEAD_IN: &[&str] = &[
    "ok", "okay", "and", "also", "then", "so", "hey", "oh", "please", "pls", "just", "can you", "could you", "would you", "will you",
    "i want you to", "i'd like you to", "remember to", "make sure to", "and then", "actually",
];
/// The ask itself, at the sentence's start once the lead-in is off.
const ASKS: &[&str] = &[
    "play a sound", "play me a sound", "play the sound", "play some sound", "play a chime", "play a ding", "make a sound", "make some noise",
    "give me a sound", "sound a chime", "ring me", "ring", "beep me", "beep", "chime", "ding me", "ding",
];
/// What says when, after the ask: each followed by the moment.
const WHEN: &[&str] = &["whenever", "every time", "each time", "as soon as", "when", "once", "after", "if"];
/// Turns it off, at the sentence's start once the lead-in is off.
const OFF: &[&str] = &[
    "never mind the sound", "nevermind the sound", "never mind the ring", "cancel the sound", "cancel the ring", "no sound", "no need for a sound",
    "no need to ring", "don't ring", "dont ring", "do not ring", "don't play a sound", "dont play a sound", "don't play the sound", "do not play a sound",
    "stop the sound", "forget the sound", "turn off the sound", "skip the sound", "undo the sound", "no ring", "don't beep", "no beep",
];
/// A moment whose doer is someone else: a feature to build ("when the user clicks", "when I open it").
const SOMEONE: &[&str] = &["i ", "i'm", "i've", "the user", "a user", "users", "someone", "somebody", "they click", "you click", "people"];
/// Said of the work being over: that's "when you're done", Cue's to follow.
const WHO: &[&str] = &["you're", "you are", "you've", "you have", "you", "it's", "it is", "it has", "it", "this is", "this", "that's", "that is", "everything's", "everything is", "all of it is", "the work is", "the task is", "all", "we're", "we are", "totally", "all"];
const OVER: &[&str] = &["done", "finished", "finish", "through", "complete", "completed", "over", "all done", "done with it", "done with this", "done with that", "finished with it", "finished with this"];

/// What `text`, words of yours to a session, asks of its sound; None when it asks nothing of the kind.
pub(crate) fn asked(text: &str) -> Option<Asked> {
    let lower = text.to_lowercase().replace(['\u{2019}', '\u{2018}'], "'");
    let mine = own_lines(without_about(&lower));
    sentences(&mine).into_iter().find_map(read)
}

/// `text` without quoted lines ("> …") and code blocks: words you pasted, not your own.
fn own_lines(text: &str) -> String {
    let mut fenced = false;
    let mut out = vec![];
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if !fenced && !line.trim_start().starts_with('>') {
            out.push(line);
        }
    }
    out.join("\n")
}

/// `s` with what may come before an ask taken off, however many.
fn bare(s: &str) -> &str {
    let mut s = s.trim_start_matches(|c: char| !c.is_alphanumeric());
    while let Some(rest) = LEAD_IN.iter().find_map(|w| starts_word(s, w)) {
        s = rest.trim_start_matches(|c: char| !c.is_alphanumeric());
    }
    s
}

/// What follows word(s) `w` at `s`'s start, when `s` starts with it whole.
fn starts_word<'a>(s: &'a str, w: &str) -> Option<&'a str> {
    let rest = s.strip_prefix(w)?;
    rest.chars().next().is_none_or(|c| !c.is_alphanumeric() && c != '\'').then_some(rest)
}

/// One sentence, read.
fn read(s: &str) -> Option<Asked> {
    let s = bare(s);
    // "no sound plays when I click it" is a bug report: only a few words may follow.
    let off = |rest: &str| rest.split_whitespace().count() <= 3 && word_at(rest, "when").is_none() && !rest.contains("play");
    if OFF.iter().any(|w| starts_word(s, w).is_some_and(off)) {
        return Some(Asked::Off);
    }
    // "ring when the tests pass", or the other way round: "when you're done, play a sound".
    let moment = ASKS.iter().find_map(|a| starts_word(s, a)).and_then(when_after).or_else(|| when_first(s))?;
    let (when, moment) = moment;
    // An item named is the Desk's to watch (#2084, #2089): not this session's.
    if moment.contains('#') || moment.is_empty() || SOMEONE.iter().any(|w| moment.starts_with(w)) {
        return None;
    }
    let every = matches!(when, "whenever" | "every time" | "each time") || ["every time", "each time", "always", "whenever"].iter().any(|w| word_at(s, w).is_some());
    let moment = moment.trim_end_matches(|c: char| !c.is_alphanumeric()).trim_end_matches(" please").trim_end_matches(" too");
    Some(if is_over(moment) { Asked::Done { every } } else { Asked::At { moment: moment.to_string(), every } })
}

/// After the ask (`rest`): a few words at most, then when, then the moment.
fn when_after(rest: &str) -> Option<(&'static str, &str)> {
    let rest = rest.trim_start_matches([',', ' ']);
    // The first, and the longest there ("whenever", not its "when").
    let (at, w) = WHEN.iter().filter_map(|w| word_at(rest, w).map(|n| (n, *w))).min_by_key(|(n, w)| (*n, std::cmp::Reverse(w.len())))?;
    // "ring me right away once …" at most; "ring the bell in the app when …" is work to do.
    (rest[..at].split_whitespace().count() <= 3 && !rest[..at].contains(" the ")).then(|| (w, rest[at + w.len()..].trim()))
}

/// The other way round: it opens with when, the moment, then the ask and little after it.
fn when_first(s: &str) -> Option<(&'static str, &str)> {
    let w = WHEN.iter().find(|w| starts_word(s, w).is_some())?;
    let rest = &s[w.len()..];
    let (n, ask) = ASKS.iter().filter_map(|a| comma_then(rest, a).map(|n| (n, *a))).min()?;
    (rest[n + ask.len()..].split_whitespace().count() <= 3).then(|| (*w, rest[..n].trim().trim_end_matches(',').trim()))
}

/// Where ask `a` starts in `rest` after a comma or a lead-in word: "when it's pushed, ring", "once done just beep".
fn comma_then(rest: &str, a: &str) -> Option<usize> {
    let n = word_at(rest, a)?;
    let before = bare_end(&rest[..n]);
    (before.ends_with(',') || before.ends_with("then") || rest[..n].trim().split_whitespace().count() <= 4).then_some(n)
}

fn bare_end(s: &str) -> &str {
    let mut s = s.trim_end();
    while let Some(w) = LEAD_IN.iter().find(|w| s.ends_with(*w) && s[..s.len() - w.len()].ends_with([' ', ','])) {
        s = s[..s.len() - w.len()].trim_end();
    }
    s
}

/// Whether `moment` is the work being over: "you're done", "it's finished", "done".
fn is_over(moment: &str) -> bool {
    let mut m = moment.trim();
    for w in WHO {
        if let Some(rest) = starts_word(m, w) {
            m = rest.trim();
            break;
        }
    }
    let m = m.trim_start_matches("all ").trim_start_matches("totally ");
    OVER.iter().any(|o| m == *o || m.strip_prefix(o).is_some_and(|r| [" here", " now", " with everything", " with it all"].contains(&r)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(moment: &str) -> Option<Asked> {
        Some(Asked::At { moment: moment.into(), every: false })
    }

    #[test]
    fn asking_for_a_sound_once_the_work_is_over_is_heard_however_its_said() {
        for yes in [
            "play a sound when you're done", "Play a sound when you’re done.", "ring when you're finished", "can you beep me once it's done?",
            "fix the footer. play a sound when you're done", "ok, ring me when done", "When you're done, play a sound", "once you finish, ring",
            "please make a sound when it's complete", "and ding me when you are through",
        ] {
            assert_eq!(asked(yes), Some(Asked::Done { every: false }), "{yes}");
        }
        assert_eq!(asked("ring every time you're done"), Some(Asked::Done { every: true }));
        assert_eq!(asked("play a sound whenever you finish"), Some(Asked::Done { every: true }));
    }

    #[test]
    fn a_moment_you_name_is_kept_as_you_said_it() {
        assert_eq!(asked("ring when the tests pass"), at("the tests pass"));
        assert_eq!(asked("Play a sound when it's pushed."), at("it's pushed"));
        assert_eq!(asked("beep me when you need me"), at("you need me"));
        assert_eq!(asked("once the build is green, ring"), at("the build is green"));
        assert_eq!(asked("run the suite and ring me as soon as it fails"), None, "the ask isn't the sentence's own");
        assert_eq!(asked("run the suite. ring me as soon as it fails"), at("it fails"));
        assert_eq!(asked("ring each time a test fails"), Some(Asked::At { moment: "a test fails".into(), every: true }));
    }

    #[test]
    fn a_sentence_that_only_mentions_a_sound_or_asks_for_work_sets_nothing() {
        for no in [
            "the sound is too loud", "make the app play a sound when the export is finished", "play a sound when the user clicks save",
            "play a sound when I open the window", "add a ring when a card lands", "why didn't it ring when you were done?", "the ring tone is off",
            "ring the bell in the app when the timer ends", "it should play a sound when done", "ring when #12 is done", "did it play a sound?",
            "About #12 (Play a sound when you're done): looks good", "> play a sound when you're done\nwhat does this mean?", "```\nring when done\n```",
            "I heard the chime when it was done",
        ] {
            assert_eq!(asked(no), None, "{no}");
        }
    }

    #[test]
    fn taking_it_back_in_words() {
        for off in ["never mind the sound", "actually, no sound", "cancel the sound please", "don't ring", "ok don't play a sound after all", "forget the sound"] {
            assert_eq!(asked(off), Some(Asked::Off), "{off}");
        }
        for no in ["no sound plays when I click it", "the ring"] {
            assert_ne!(asked(no), Some(Asked::Off), "{no}");
        }
    }
}
