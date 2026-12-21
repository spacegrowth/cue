//! A turn that ends waiting on you in plain words (#1846): "Let me know which you want.", "Your call.", "I'll hold
//! here until you confirm." It asks you as a question does, so its item waits on you with those words, and the Desk
//! lead isn't told it stopped. Only its last line counts, as with a question (#511).

/// Words that hand the next step to you.
const YOURS: [&str; 34] = [
    "let me know", "tell me ", "say the word", "your call", "up to you", "your go-ahead", "your go ahead", "your ok",
    "your okay", "your answer", "your pick", "your choice", "your decision", "your instructions", "your approval",
    "your say-so", "your reply", "your input", "your word", "your review", "your confirmation", "awaiting your",
    "waiting on you", "waiting for you", "until you ", "once you ", "when you're ready", "ready when you are",
    "please confirm", "please choose", "please pick", "please decide", "please advise", "needs your",
];

/// Line `line` (a turn's last, its Desk lines left out) waits on you in plain words: you by "you", or by `name`
/// (your first name: "I'll wait for Sam's go-ahead"). Cue's own "Waiting on you" list named in it isn't you.
pub(crate) fn waits_on_you(line: &str, name: Option<&str>) -> bool {
    let mut t = line.replace("Waiting on you", "").to_lowercase().replace('\u{2019}', "'").replace("**", "").replace('`', "");
    if let Some(n) = name.map(str::to_lowercase).filter(|n| !n.is_empty()) {
        t = t.replace(&format!("{n}'s"), "your").replace(&n, "you");
    }
    let t = format!("{} ", t.trim());
    YOURS.iter().any(|w| t.contains(w)) || t.contains("i need you")
}

#[cfg(test)]
mod tests {
    use super::waits_on_you;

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
        ] {
            assert!(waits_on_you(l, None), "{l}");
        }
        assert!(waits_on_you("I'll wait for Sam's go-ahead before I push.", Some("Sam")));
        assert!(waits_on_you("Waiting on Sam to pick A or B.", Some("Sam")));
        for l in ["Next I'll check the Waiting on you list.", "The build passed and the header is in.", "I'll wait for the test run.", "Moved it."] {
            assert!(!waits_on_you(l, Some("Sam")), "{l}");
        }
    }
}
