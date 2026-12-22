//! A turn that ends waiting on you in plain words (#1846): "Let me know which you want.", "Your call.", "I'll hold
//! here until you confirm." It asks you as a question does, so its item waits on you with those words, and the Desk
//! lead isn't told it stopped. Only its last line counts, as with a question (#511).
//!
//! A line that waits on something else isn't waiting on you, whatever "you" it has in it (#1913): "Waiting for the
//! build and install to finish on your iPhone", "The build is still going, so I'll check back once you can try it".
//! Only what it waits for counts: you ("Waiting for your pick"), or words that ask you ("let me know which").

/// Words that ask you for the next step, wherever they sit in the line.
const ASKS: [&str; 28] = [
    "let me know", "tell me ", "say the word", "your call", "up to you", "your go-ahead", "your go ahead", "your ok",
    "your okay", "your answer", "your pick", "your choice", "your decision", "your instructions", "your approval",
    "your say-so", "your reply", "your input", "your word", "your review", "your confirmation", "awaiting your",
    "please confirm", "please choose", "please pick", "please decide", "please advise", "needs your",
];
/// Words that hand the next step to you only in a line that waits on nothing else: in one that waits on a build they
/// say when, not what it waits on ("…so I'll check back once you can try it").
const WHEN: [&str; 6] = ["waiting on you", "waiting for you", "until you ", "once you ", "when you're ready", "ready when you are"];

/// What a line waits on starts after one of these.
const WAITS: [&str; 10] = [
    "waiting for ", "waiting on ", "waits for ", "waits on ", "wait for ", "wait on ", "blocked on ", "blocked by ", "holding for ", " and for ",
];
/// Its own work: what a turn waits on that nobody but itself started.
const WORK: [&str; 11] = ["build", "test", "compil", "install", "check", "run", "suite", "helper", "agent", "teammate", "upload"];
/// Work said to be running on without a wait word: "The build is still going".
const RUNS: [&str; 14] = [
    "started", "is running", "are running", "still running", "in progress", "under way", "underway", "kicked off", "compiling", "still building",
    "still going", "to finish", "finishes", "is going",
];
/// Words skipped before what a wait is for.
const ARTICLES: [&str; 10] = ["the", "a", "an", "my", "this", "that", "its", "these", "those", "our"];
/// What it waits for that comes from you, "from you" after it ("a reply from you").
const FROM_YOU: [&str; 6] = ["reply", "answer", "pick", "go-ahead", "ok", "word"];

/// `line` lower case, its Markdown and Cue's own "Waiting on you" list out, you by `name` (your first name: "Sam's
/// go-ahead") read as "you", with a space after it.
fn plain(line: &str, name: Option<&str>) -> String {
    // Mid-line only: a line that starts "Waiting on you…" is waiting on you.
    let line = line.trim_start_matches(['-', '*', '>', ' ']);
    let at = line.chars().next().map_or(0, char::len_utf8);
    let mut t = format!("{}{}", &line[..at], line[at..].replace("Waiting on you", "")).to_lowercase().replace('\u{2019}', "'").replace("**", "").replace('`', "");
    if let Some(n) = name.map(str::to_lowercase).filter(|n| !n.is_empty()) {
        t = t.replace(&format!("{n}'s"), "your").replace(&n, "you");
    }
    format!("{} ", t.trim())
}

/// What each wait in `t` (plain) is for: its words up to where that clause ends.
fn waited_for(t: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for w in WAITS {
        for (at, _) in t.match_indices(w) {
            let rest = &t[at + w.len()..];
            let end = [" to ", ",", ";", ". ", " before ", " so ", " then ", " and for ", " or "].iter().filter_map(|e| rest.find(e)).min().unwrap_or(rest.len());
            out.push(&rest[..end]);
        }
    }
    out
}

/// What a wait is for (`what`, plain) is you: "you", "your pick", "you to choose", "a reply from you".
fn is_you(what: &str) -> bool {
    let words: Vec<&str> = what.split_whitespace().skip_while(|w| ARTICLES.contains(w)).collect();
    let first = words.first().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '-')).unwrap_or("");
    matches!(first, "you" | "your" | "you're" | "you've") || (FROM_YOU.contains(&first) && what.contains("from you"))
}

/// Line `line` waits on the turn's own work and on nothing else (#1913): a build, its tests, an install, its helpers
/// ("Waiting for the build and install to finish", "The build is still going"). Such a turn hasn't stopped and asks
/// nobody: it should carry on with that work.
pub(crate) fn waits_on_work(line: &str) -> bool {
    let t = plain(line, None);
    let fors = waited_for(&t);
    let work = |w: &str| WORK.iter().any(|k| w.contains(k));
    if !fors.is_empty() {
        return fors.iter().all(|w| work(w) && !is_you(w));
    }
    work(&t) && RUNS.iter().any(|r| t.contains(r))
}

/// Line `line` (a turn's last, its Desk lines left out) waits on you in plain words: you by "you", or by `name`
/// (your first name: "I'll wait for Sam's go-ahead"). Cue's own "Waiting on you" list named in it isn't you, nor is
/// a wait on anything else (#1913): only what it waits for counts, or words that ask you.
pub(crate) fn waits_on_you(line: &str, name: Option<&str>) -> bool {
    let t = plain(line, name);
    let fors = waited_for(&t);
    if fors.iter().any(|w| is_you(w)) {
        return true;
    }
    if ASKS.iter().any(|w| t.contains(w)) || t.contains("i need you") {
        return true;
    }
    // Waiting on its build (or anything else) with a "once you…" after it: that says when, it asks nothing.
    fors.is_empty() && !waits_on_work(line) && WHEN.iter().any(|w| t.contains(w))
}

#[cfg(test)]
mod tests {
    use super::{waits_on_work, waits_on_you};

    #[test]
    fn plain_words_that_hand_the_next_step_to_you_wait_on_you() {
        for l in [
            "Let me know which one you want.",
            "Your call.",
            "I'll hold here until you confirm.",
            "Tell me if any of those should be covered too.",
            "Deleting the test file needs your OK.",
            "Ready when you are.",
            "**Awaiting your go-ahead** to push.",
            "Waiting for your pick of A or B.",
            "Waiting on you to choose a name.",
            "I'm waiting for a reply from you on the colours.",
        ] {
            assert!(waits_on_you(l, None), "{l}");
        }
        assert!(waits_on_you("I'll wait for Sam's go-ahead before I push.", Some("Sam")));
        assert!(waits_on_you("Waiting on Sam to pick A or B.", Some("Sam")));
        for l in ["Next I'll check the Waiting on you list.", "The build passed and the header is in.", "I'll wait for the test run.", "Moved it."] {
            assert!(!waits_on_you(l, Some("Sam")), "{l}");
        }
    }

    /// #1913: a holder waiting on its own build isn't asking you, even when "you" is in the line.
    #[test]
    fn a_wait_on_its_own_build_is_not_a_wait_on_you() {
        for l in [
            "Waiting for the build and install to finish.",
            "The build is still going.",
            "Waiting for the build and install to finish on your iPhone.",
            "The build is still going, so I'll check back once you can try it.",
            "Waiting for the build to finish before Sam can try it.",
            "Waiting for the window test run to finish.",
        ] {
            assert!(!waits_on_you(l, Some("Sam")), "{l}");
            assert!(waits_on_work(l), "{l}");
        }
        // What it waits on isn't its own work: not to carry on with, whatever else it is.
        for l in ["Waiting for Cue to land it.", "Waiting for your pick of A or B.", "Waiting for the card run to finish and for the release to be published.", "Moved it."] {
            assert!(!waits_on_work(l), "{l}");
        }
    }
}
