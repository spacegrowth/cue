//! Your yes said to the Desk's lead counts as your Allow (#1293). An item's Ask me before step (a push, a release, a
//! delete) waits on a card, or under Waiting on you while you're away (away_holds.rs). When you tell the lead "ok,
//! release it" and the lead passes it on to that item (an ANSWER or NOTE naming it), the step goes ahead: you aren't
//! asked a second time. Only on your own words: the lead's turn must answer a message of yours that says yes to that
//! kind of step. The lead's own judgment, or a session asking for it, never lets one through.

use crate::desk::hub::prelude::*;

/// What a held step does, by the words you'd use for it.
const NAMED: &[(&str, &[&str])] = &[("release", &["release", "publish", "ship", "tag"]), ("push", &["push"]), ("main", &["push"]), ("data", &["delete", "remove", "rm", "erase"])];

/// Words that say yes to whatever was asked.
const YES: &[&str] = &["yes", "yeah", "yep", "yup", "ok", "okay", "sure", "allow", "allowed", "approve", "approved", "proceed", "lgtm", "fine", "go"];

/// Words that take a yes back.
const NO: &[&str] = &["no", "not", "don't", "dont", "never", "wait", "hold", "stop", "cancel", "nope", "later"];

/// The kinds of step your words `said` allow: those you named ("release", "push", "delete"), else every kind on a plain
/// yes. None: they don't say yes (a no, a "not yet", or neither).
pub(crate) fn allows(said: &str) -> Option<Vec<&'static str>> {
    let lower = said.to_lowercase().replace('’', "'");
    let words: Vec<&str> = lower.split(|c: char| !(c.is_alphanumeric() || c == '\'')).filter(|w| !w.is_empty()).collect();
    if words.iter().any(|w| NO.contains(w)) {
        return None;
    }
    let named: Vec<&'static str> = NAMED.iter().filter(|(_, ws)| ws.iter().any(|n| words.iter().any(|w| w == n || w.strip_suffix('s') == Some(n)))).map(|(k, _)| *k).collect();
    if !named.is_empty() {
        return Some(named);
    }
    let yes = words.iter().any(|w| YES.contains(w)) || lower.contains("do it") || lower.contains("go ahead");
    yes.then(|| NAMED.iter().map(|(k, _)| *k).collect())
}

/// What your yes lets through on item `id`: (your words, its holder's open cards, its holder's steps held while away).
pub(crate) struct Allowed {
    pub(crate) said: String,
    pub(crate) cards: Vec<String>,
    pub(crate) held: Vec<String>,
}

/// Lead `lsid` named item `id` in an ANSWER or NOTE: the Ask me before steps of its holder your message this turn
/// answers says yes to. None: no message of yours, it doesn't say yes, or nothing of that kind waits.
pub(crate) fn allowed_by_you(st: &Store, lsid: &str, id: &str) -> Option<Allowed> {
    let said = crate::desk::hub::stall::unstick::yours_answered(st, lsid)?;
    let kinds = allows(&said)?;
    let holder = st.desk.item(id)?.holder.clone()?;
    let sids: Vec<&str> = [holder.sid.as_str(), holder.lead_sid.as_str()].into_iter().filter(|s| !s.is_empty()).collect();
    let fits = |of: &[&str]| of.iter().any(|k| kinds.contains(k));
    let cards: Vec<String> = crate::hub::said_yes::open_cards_of(st, &sids)
        .into_iter()
        .filter(|(_, input)| fits(&crate::desk::one_way::call_hits(input, &|_| None)))
        .map(|(card, _)| card)
        .collect();
    let held: Vec<String> = crate::desk::hub::away::away_holds::unanswered_of(&sids)
        .into_iter()
        .filter(|(_, of)| fits(&of.iter().map(String::as_str).collect::<Vec<_>>()))
        .map(|(h, _)| h)
        .collect();
    (!cards.is_empty() || !held.is_empty()).then_some(Allowed { said, cards, held })
}

impl Hub {
    /// Your yes, passed on by the lead: each card answered Allow, each step held while away allowed.
    pub(crate) fn desk_allow_on_your_word(&self, cards: Vec<String>, held: Vec<String>) {
        for card in cards {
            let d = Decision { behavior: "allow".into(), message: None, answers: None, permission: None };
            if !self.respond(&card, d) {
                eprintln!("cue: desk: an Ask me before card was gone before your yes reached it");
            }
        }
        for h in held {
            if let Err(e) = self.desk_held_answer(&h, true) {
                eprintln!("cue: desk: couldn't allow a held step on your word: {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::allows;

    #[test]
    fn your_words_say_which_steps_go() {
        assert_eq!(allows("ok can we release now"), Some(vec!["release"]));
        assert_eq!(allows("yes, delete it"), Some(vec!["data"]));
        assert_eq!(allows("push"), Some(vec!["push", "main"]));
        assert_eq!(allows("yes go ahead").map(|k| k.len()), Some(4), "a plain yes: every kind");
        assert_eq!(allows("don't release yet"), None);
        assert_eq!(allows("not now, wait for the tests"), None);
        assert_eq!(allows("what's left on #12?"), None, "no yes in it");
    }
}
