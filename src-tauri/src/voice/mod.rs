//! Voice: talking to a session from anywhere on the Mac (talk.rs). Dictation into the message box and reading
//! a reply out loud are in terminal/ (dictation.rs, speak.rs).

pub(crate) mod print;
pub(crate) mod talk;
pub(crate) mod turn_log;

/// Hands-free's send phrase (Settings → Voice, #1890) when none is set.
pub const SEND_PHRASE_DEFAULT: &str = "send it";

/// Hands-free's send phrase as saved: the last words heard that send what came before. Its words with one space
/// between them, at most 40 characters; empty, the default.
pub fn send_phrase(said: &str) -> String {
    let words: String = said.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(40).collect();
    match words.trim() {
        "" => SEND_PHRASE_DEFAULT.to_string(),
        w => w.to_string(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_send_phrase_is_its_words_and_empty_is_send_it() {
        assert_eq!(super::send_phrase("  over   and out "), "over and out");
        assert_eq!(super::send_phrase(" \n "), "send it");
        assert_eq!(super::send_phrase(&"word ".repeat(20)).chars().count(), 39);
    }
}
