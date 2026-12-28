//! Your own words in a message Cue put words of its own around (#2040): from an item's page it goes as "About #12
//! (its title): …", with lines for the session after it. Whatever puts them there says which part is yours as it sends
//! it (`you_wrapped`), the message keeps that (`Exchange::wrapped`), and Edit, Cancel and Stop give back just that part.
//! Never guessed from the text: a paragraph of yours that starts "About #12 (…): " is yours.

use super::Sessions;
use crate::model::{now_ms, Exchange, Wrapped};

/// How long what's yours in a message is known before the message shows up in a chat or among the kept.
const KEEP_MS: u64 = 30 * 60_000;
/// At most this many known at once (the oldest go first).
const MOST: usize = 64;

/// Messages of yours Cue wrapped lately, and when.
#[derive(Default)]
pub struct Wraps(Vec<(Wrapped, u64)>);

impl Wraps {
    fn add(&mut self, sent: &str, words: &str, now: u64) {
        let (sent, words) = (sent.trim(), words.trim());
        // Nothing around them, or not in it as you wrote them: no part of it to say is yours.
        if words.is_empty() || sent == words || !sent.contains(words) {
            return;
        }
        self.0.retain(|(w, at)| now.saturating_sub(*at) < KEEP_MS && w.sent != sent);
        self.0.push((Wrapped { sent: sent.to_string(), words: words.to_string() }, now));
        let excess = self.0.len().saturating_sub(MOST);
        self.0.drain(..excess);
    }

    /// Message `e` keeps which parts of it are yours alone.
    pub(super) fn mark(&self, e: &mut Exchange) {
        for (w, _) in &self.0 {
            if e.text.contains(&w.sent) && !e.wrapped.contains(w) {
                e.wrapped.push(w.clone());
            }
        }
    }
}

impl Exchange {
    /// Your own words in it: each part Cue wrapped, as you wrote it; the rest as it is.
    pub fn own_words(&self) -> String {
        let (mut out, mut rest) = (String::new(), self.text.as_str());
        // The next wrapped part, the longest of those starting there.
        while let Some((at, w)) = self.wrapped.iter().filter_map(|w| rest.find(&w.sent).map(|at| (at, w))).min_by_key(|(at, w)| (*at, std::cmp::Reverse(w.sent.len()))) {
            out.push_str(&rest[..at]);
            out.push_str(&w.words);
            rest = &rest[at + w.sent.len()..];
        }
        out + rest
    }
}

impl Sessions {
    /// Your words `words` are about to go to a session in message `sent`, Cue's own around them.
    pub fn you_wrapped(&mut self, sent: &str, words: &str) {
        self.2.add(sent, words, now_ms());
    }

    /// The kept message of session `session_id` keeps which parts of it are yours alone.
    pub(super) fn mark_held_own(&mut self, session_id: &str) {
        if let Some(h) = self.0.get_mut(session_id).and_then(|s| s.held.as_mut()) {
            self.2.mark(h);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn your_own_words_come_out_of_each_wrapped_part_and_nothing_else_is_touched() {
        let mut w = Wraps::default();
        let head = "About #12 (Header): ";
        w.add(&format!("{head}first\n\nAbout #13 (Odd (one): here): and this\nCue's line"), "first\n\nAbout #13 (Odd (one): here): and this", 1);
        w.add(&format!("{head}two"), "two", 1);
        w.add("plain", "plain", 1);
        w.add("your words changed on the way", "never in it", 1);
        assert_eq!(w.0.len(), 2, "only where there's something around them");
        let mut e = Exchange { text: format!("{head}first\n\nAbout #13 (Odd (one): here): and this\nCue's line\n\n{head}two\n\n{head}mine, typed as it is"), ..Default::default() };
        w.mark(&mut e);
        w.mark(&mut e);
        assert_eq!(e.wrapped.len(), 2, "each once");
        assert_eq!(e.own_words(), format!("first\n\nAbout #13 (Odd (one): here): and this\n\ntwo\n\n{head}mine, typed as it is"));
        assert_eq!(Exchange { text: format!("{head}typed"), ..Default::default() }.own_words(), format!("{head}typed"), "nothing said about it: all yours");
    }
}
