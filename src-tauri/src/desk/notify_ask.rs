//! Your words to the Desk lead read for a request to be told when work lands (#1761): "tell me when #12 lands", "let
//! me know when it's done", "ping me when merged". Cue sets the item's Inbox notice itself from them
//! (desk/hub/lead/notify.rs), so it never hangs on the lead writing `INBOX: when #<id> lands`. Not a request: one said
//! not to ("don't tell me…", "no need to let me know…"), or a question about what happened ("did you tell me when it
//! landed?").

/// What asks to be told, each followed by "when", "once", "as soon as" or "after".
const ASKS: &[&str] = &[
    "tell me", "let me know", "lmk", "ping me", "notify me", "message me", "msg me", "alert me", "inbox me", "text me",
    "update me", "shout when", "give me a shout", "give me a heads up", "give me a heads-up", "send me a note",
    "send me a message", "drop me a line", "let me hear", "flag me", "nudge me", "remind me",
];
/// What it waits for: the work landed, done, merged, ready or in.
const ENDS: &[&str] = &[
    "land", "done", "merge", "ready", "finish", "ship", "complete", "fixed", "built", "in main", "on main", "goes in",
    "is in", "it's in", "its in", "through", "live", "to check",
];
/// Said before the ask, these say not to.
const NOT: &[&str] = &["don't", "dont", "do not", "no need", "never", "stop ", "not ", "needn't", "without", "shouldn't", "won't need", "skip "];
/// A sentence opening with one of these asks what happened, not to be told.
const ASKED: &[&str] = &["did ", "didn't", "why ", "have you", "has ", "were you", "was ", "what ", "how come", "who "];

/// The item numbers named in each request in `text` ("#12", lower case, in order, once each), or None when it asks
/// nothing of the kind. An empty list: a request that names no item.
pub(crate) fn asked(text: &str) -> Option<Vec<String>> {
    let lower = text.to_lowercase().replace(['\u{2019}', '\u{2018}'], "'");
    let body = without_about(&lower);
    let mut found = None::<Vec<String>>;
    for s in sentences(body) {
        if is_request(s) {
            let ids = found.get_or_insert_with(Vec::new);
            for id in ids_in(s) {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
    }
    found
}

/// The item a message sent from its page is about: "About #12 (title): …" as the window sends it (desk/act.js).
pub(crate) fn about(text: &str) -> Option<String> {
    let rest = text.trim_start().strip_prefix("About #")?;
    let id: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
    (!id.is_empty() && rest[id.len()..].starts_with(" (")).then(|| id.to_ascii_lowercase())
}

/// Each "#id" in `text`, lower case, in order, once each.
pub(crate) fn ids_in(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for w in text.split('#').skip(1) {
        let id: String = w.chars().take_while(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
        if !id.is_empty() && !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// `text` without the "about #12 (title): " the window puts before words sent from an item's page: the title's
/// words are no request.
fn without_about(text: &str) -> &str {
    if about(text.replacen("about #", "About #", 1).as_str()).is_none() {
        return text;
    }
    // The title ends at the "): " that closes it.
    text.find("): ").map_or(text, |n| &text[n + 3..])
}

/// `text` cut into sentences: at . ! ? ; and line ends, a "?" kept on the one it ends.
fn sentences(text: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut start = 0;
    for (n, c) in text.char_indices() {
        // A "." inside a word ("v1.2", "e.g.") or a number isn't a sentence's end.
        let ends = match c {
            '!' | '?' | ';' | '\n' => true,
            '.' => text[n + 1..].chars().next().is_none_or(char::is_whitespace),
            _ => false,
        };
        if ends {
            out.push(text[start..n + c.len_utf8()].trim());
            start = n + c.len_utf8();
        }
    }
    out.push(text[start..].trim());
    out.retain(|s| !s.is_empty());
    out
}

/// Words that ask for a message itself, with or without a when.
const MESSAGE: &[&str] = &["message me", "msg me", "inbox me", "notify me", "ping me", "alert me", "send me a message", "send me a note", "send it to my inbox", "in my inbox when"];

/// Whether `text` asks to be told something, whatever it waits for (#2007): "tell me when I can try it", "let me know if
/// it fails", "message me the result". Not "tell me what to do", which only asks for an answer.
pub(crate) fn hears(text: &str) -> bool {
    let lower = text.to_lowercase().replace(['\u{2019}', '\u{2018}'], "'");
    sentences(without_about(&lower)).into_iter().any(|s| {
        let s = s.trim_start_matches(|c: char| !c.is_alphanumeric());
        !ASKED.iter().any(|a| s.starts_with(a)) && ASKS.iter().chain(MESSAGE).any(|ask| {
            s.match_indices(ask).any(|(at, _)| {
                let word_start = s[..at].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
                let clause = s[..at].rsplit([',', ':']).next().unwrap_or("");
                let after = &s[at + ask.len()..];
                let soon = after.split_whitespace().take(5).collect::<Vec<_>>().join(" ");
                let when = ["when", "once", "as soon as", "after", "if", "every", "each", "whenever"].iter().any(|w| word_at(&soon, w).is_some());
                word_start && !NOT.iter().any(|n| clause.contains(n)) && (when || ask.ends_with(" when") || MESSAGE.contains(ask))
            })
        })
    })
}

/// Whether sentence `s` (lower case) asks to be told once work is done.
fn is_request(s: &str) -> bool {
    let s = s.trim_start_matches(|c: char| !c.is_alphanumeric());
    if ASKED.iter().any(|a| s.starts_with(a)) {
        return false;
    }
    ASKS.iter().any(|ask| {
        s.match_indices(ask).any(|(at, _)| {
            let word_start = s[..at].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
            let after = &s[at + ask.len()..];
            // Only its own clause says not to: "I'm not sure, but tell me when it lands" asks.
            let clause = s[..at].rsplit([',', ':']).next().unwrap_or("");
            word_start && !NOT.iter().any(|n| clause.contains(n)) && waits_on_work(ask, after)
        })
    })
}

/// Whether what follows an ask (`after`) says when: "when", "once", "as soon as", "after" or "if", then work done.
fn waits_on_work(ask: &str, after: &str) -> bool {
    // "shout when": the "when" is in the ask itself.
    let rest = if ask.ends_with(" when") {
        Some(after)
    } else {
        ["when", "once", "as soon as", "after", "if"].iter().find_map(|w| {
            let t = after.trim_start();
            // A few words may come between: "let me know right away when", "tell me too once".
            let at = word_at(t, w).filter(|&n| n <= 20 && t[..n].chars().filter(|c| *c == ' ').count() <= 3)?;
            Some(&t[at + w.len()..])
        })
    };
    rest.is_some_and(|r| ENDS.iter().any(|e| word_at(r, e).is_some()))
}

/// Where word `w` first starts in `text` as a word of its own ("land" in "it landed", not "is in" in "this in"); a
/// word it begins ("landed", "merged") counts, one it sits inside doesn't. "once" must end there too.
fn word_at(text: &str, w: &str) -> Option<usize> {
    text.match_indices(w).map(|(n, _)| n).find(|&n| {
        let before = text[..n].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
        let after = text[n + w.len()..].chars().next();
        let whole = matches!(w, "when" | "once" | "after" | "if" | "as soon as");
        before && (!whole || after.is_none_or(|c| !c.is_alphanumeric()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(text: &str) -> Option<Vec<&'static str>> {
        asked(text).map(|v| v.into_iter().map(|s| &*Box::leak(s.into_boxed_str())).collect())
    }

    #[test]
    fn asking_to_be_told_whatever_it_waits_for() {
        for yes in ["tell me when I can try my mail", "Let me know if it fails", "Message me the result", "ok. tell me every time a release is out", "I'm not sure, but tell me once it's installed"] {
            assert!(hears(yes), "{yes}");
        }
        for no in ["can you tell me what to click?", "don't tell me when it lands", "did you tell me when it landed?", "tell me the plan", "the footer looks off"] {
            assert!(!hears(no), "{no}");
        }
    }

    #[test]
    fn each_way_of_asking_is_a_request() {
        for (text, want) in [
            ("tell me when #12 lands", vec!["12"]),
            ("Tell me when #12 lands.", vec!["12"]),
            ("let me know when it's done", vec![]),
            ("Let me know when it’s done", vec![]),
            ("ping me when merged", vec![]),
            ("notify me once #a1b lands", vec!["a1b"]),
            ("message me as soon as it's ready to check", vec![]),
            ("lmk when #7 is in", vec!["7"]),
            ("fix the header and tell me when it lands", vec![]),
            ("Can you tell me when #3 and #4 land?", vec!["3", "4"]),
            ("will you let me know when it ships?", vec![]),
            ("Please give me a heads up when #9 is merged", vec!["9"]),
            ("Fix #12. Tell me when it lands.", vec![]),
            ("shout when it's done", vec![]),
            ("inbox me when #5 is finished", vec!["5"]),
            ("let me know right away when it's on main", vec![]),
            ("I'm not sure about the colour, but tell me when #8 lands", vec!["8"]),
        ] {
            assert_eq!(ids(text), Some(want), "{text}");
        }
    }

    #[test]
    fn what_says_not_to_or_asks_what_happened_is_no_request() {
        for text in [
            "don't tell me when it lands",
            "no need to let me know when #12 is done",
            "you don't have to ping me when it's merged",
            "did #12 land?",
            "has it landed yet?",
            "when will #12 land?",
            "did you tell me when it landed?",
            "why didn't you tell me when #12 landed?",
            "what happens when it lands?",
            "let me know what you think",
            "tell me when you have a plan",
            "let me know if you need anything",
            "I told him when it landed",
            "stop telling me when things land",
            "never tell me when it's done",
            "let me know if this interests you",
            "tell me whenever you deliver",
        ] {
            assert_eq!(ids(text), None, "{text}");
        }
    }

    #[test]
    fn words_from_an_items_page_are_about_it_and_its_title_is_no_request() {
        assert_eq!(about("About #12 (Header jumps): tell me when it lands"), Some("12".into()));
        assert_eq!(about("tell me when #12 lands"), None);
        assert_eq!(ids("About #12 (Tell me when it lands toggle): looks good"), None);
        assert_eq!(ids("About #12 (Header jumps): ping me when it's merged"), Some(vec![]));
    }
}
