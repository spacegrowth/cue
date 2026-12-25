//! Your yes said to the Desk's lead counts as your Allow (#1293). An item's Ask me before step (a push, a release, a
//! delete) waits on a card, or under Waiting on you while you're away (away_holds.rs). When you tell the lead "ok,
//! release it" and the lead passes it on to that item (an ANSWER or NOTE naming it), the step goes ahead: you aren't
//! asked a second time. Only on your own words: the lead's turn must answer a message of yours that says yes to that
//! kind of step. The lead's own judgment, or a session asking for it, never lets one through, and a line whose own
//! words refuse or put the step off ("it waits for you", #1982) lets nothing through whatever your message said.
//! A yes to a release stands for that release's push and publish still to come, while its session holds the release
//! item (#1296, #1297, hub/said_yes.rs).
//! Any other permission prompt its holder waits on (#1582) is answered Allow only by an ANSWER quoting your yes from
//! the message it answers: a plain yes isn't enough there, as nothing ties it to that prompt.

use crate::desk::hub::prelude::*;

/// What a held step does, by the words you'd use for it.
pub(crate) const NAMED: &[(&str, &[&str])] = &[("release", &["release", "publish", "ship", "tag"]), ("push", &["push"]), ("main", &["push"]), ("data", &["delete", "remove", "rm", "erase"])];

/// Words that say yes to whatever was asked.
const YES: &[&str] = &["yes", "yeah", "yep", "yup", "ok", "okay", "sure", "allow", "allowed", "approve", "approved", "proceed", "lgtm", "fine", "go"];

/// Words that take a yes back.
pub(crate) const NO: &[&str] = &["no", "not", "don't", "dont", "never", "wait", "hold", "stop", "cancel", "nope", "later"];

/// The kinds of step your words `said` allow: those you named ("release", "push", "delete"), else every kind on a plain
/// yes. None: they don't say yes (a no, a "not yet", or neither).
pub(crate) fn allows(said: &str) -> Option<Vec<&'static str>> {
    let lower = said.to_lowercase().replace('’', "'");
    let words: Vec<&str> = lower.split(|c: char| !(c.is_alphanumeric() || c == '\'')).filter(|w| !w.is_empty()).collect();
    if words.iter().any(|w| NO.contains(w)) {
        return None;
    }
    let mut named: Vec<&'static str> = NAMED.iter().filter(|(_, ws)| ws.iter().any(|n| words.iter().any(|w| w == n || w.strip_suffix('s') == Some(n)))).map(|(k, _)| *k).collect();
    // A release pushes what it ships before it publishes: a yes to it is a yes to that push too (#1296).
    if named.contains(&"release") {
        named.extend(crate::hub::said_yes::RELEASE_STEPS.iter().filter(|k| !named.contains(k)).collect::<Vec<_>>());
        named.sort_by_key(|k| NAMED.iter().position(|(n, _)| n == k));
    }
    if !named.is_empty() {
        return Some(named);
    }
    let yes = words.iter().any(|w| YES.contains(w)) || lower.contains("do it") || lower.contains("go ahead");
    yes.then(|| NAMED.iter().map(|(k, _)| *k).collect())
}

/// The kinds of step your message `said` allows, as the lead passed it on in `passed` (#1552). A quote of yours in
/// `passed` must be in `said`, or nothing goes. Your whole message read first; when it doesn't say yes as a whole ("yes
/// push it, it's not risky" has a "not"), a quote of it that says yes on its own, with no "don't" just before it, does.
fn your_kinds(said: &str, passed: &str) -> Option<Vec<&'static str>> {
    use crate::desk::unpark_said::quote::{real_quotes, unnegated};
    let quotes = real_quotes(passed, said).ok()?;
    allows(said).or_else(|| quotes.iter().filter(|q| unnegated(q, said, NO)).find_map(|q| allows(q)))
}

/// Whether the lead's `passed` quotes a yes of yours, as written in your message `said` (#1582): a quote that's in it,
/// says yes on its own, and has no "don't" just before it. The message alone, with no quote, isn't enough.
fn quotes_your_yes(said: &str, passed: &str) -> bool {
    use crate::desk::unpark_said::quote::{real_quotes, unnegated};
    real_quotes(passed, said).is_ok_and(|qs| !qs.is_empty() && qs.iter().all(|q| unnegated(q, said, NO) && allows(q).is_some()))
}

/// Words of the lead's own that refuse a step or put it off: NO, and the ways it says a step waits for you.
const LEAD_NO: &[&str] = &["waits", "waiting", "held", "holds", "holding", "deny", "denied", "refuse", "refused", "can't", "cannot", "shouldn't", "won't"];

/// Whether the lead's own words in `passed`, outside the quotes of yours, refuse the step or put it off (#1982): "That's
/// a delete, so it waits for the owner", "don't delete yet". Then nothing goes on that line, whatever your message said.
fn lead_refuses(passed: &str) -> bool {
    let t = passed.to_lowercase().replace(['“', '”'], "\"").replace('’', "'");
    let own: Vec<&str> = t.split('"').step_by(2).collect();
    own.iter().flat_map(|s| s.split(|c: char| !(c.is_alphanumeric() || c == '\''))).any(|w| NO.contains(&w) || LEAD_NO.contains(&w))
}

/// What your yes lets through on item `id`: (your words, its holder's open cards, its holder's steps held while away).
pub(crate) struct Allowed {
    pub(crate) said: String,
    pub(crate) cards: Vec<String>,
    pub(crate) held: Vec<String>,
    /// The holder's sessions your yes to its release stands for (#1296): its push and publish, asked yet or not.
    pub(crate) release: Vec<String>,
    /// It's a yes to this item's release: kept on the item too, for whoever holds it then (#1305).
    pub(crate) releasing: bool,
}

/// Lead `lsid` named item `id` in an ANSWER or NOTE (`passed`, its words): the Ask me before steps of its holder your
/// message this turn answers says yes to. A yes to a release (you named it, or a plain yes to an item, step or
/// passed-on question that's a release) also stands for the steps it hasn't asked yet: a session asks before a
/// release and ends its turn, so its push and publish come after. None: no message of yours, it doesn't say yes, or
/// nothing of that kind waits.
/// `answer`: it's an ANSWER. Then a plain permission prompt its holder waits on (#1582) is answered Allow too, but only
/// when the ANSWER quotes your yes from the message it answers: never on the lead's own words.
pub(crate) fn allowed_by_you(st: &Store, lsid: &str, id: &str, passed: &str, answer: bool) -> Option<Allowed> {
    use crate::hub::said_yes::names_release;
    if lead_refuses(passed) {
        return None;
    }
    let said = crate::desk::hub::stall::unstick::yours_answered(st, lsid)?;
    let item = st.desk.item(id)?;
    // Nobody holds it yet (#1305): nothing waits, but a yes to its release is kept on it for whoever takes it.
    let (title, holder) = (item.title.clone(), item.holder.clone().unwrap_or_default());
    let sids: Vec<&str> = [holder.sid.as_str(), holder.lead_sid.as_str()].into_iter().filter(|s| !s.is_empty()).collect();
    let prompts = if answer && quotes_your_yes(&said, passed) { crate::hub::said_yes::permission_cards_of(st, &sids) } else { Vec::new() };
    let Some(kinds) = your_kinds(&said, passed) else {
        return (!prompts.is_empty()).then_some(Allowed { said, cards: prompts, held: vec![], release: vec![], releasing: false });
    };
    let fits = |of: &[&str]| of.iter().any(|k| kinds.contains(k));
    let mut waits_release = false;
    let cards: Vec<String> = crate::hub::said_yes::open_cards_of(st, &sids)
        .into_iter()
        .filter(|(_, input)| {
            let of = crate::desk::one_way::call_hits(input, &|_| None);
            waits_release |= of.contains(&"release");
            fits(&of)
        })
        .map(|(card, _)| card)
        .collect();
    let cards: Vec<String> = cards.into_iter().chain(prompts).collect();
    let held: Vec<String> = crate::desk::hub::away::away_holds::unanswered_of(&sids)
        .into_iter()
        .filter(|(_, of)| {
            waits_release |= of.iter().any(|k| k == "release");
            fits(&of.iter().map(String::as_str).collect::<Vec<_>>())
        })
        .map(|(h, _)| h)
        .collect();
    let releasing = kinds.contains(&"release") && (names_release(&said) || names_release(passed) || names_release(&title) || waits_release);
    let release: Vec<String> = if releasing { sids.iter().map(|s| s.to_string()).collect() } else { vec![] };
    (!cards.is_empty() || !held.is_empty() || releasing).then_some(Allowed { said, cards, held, release, releasing })
}

/// The lead filed release item `title` (ITEM) in a turn that answers a message of yours asking for that release
/// ("ok lets do a release finally!", #1305): your words, which then stand for its push and publish whoever takes it.
/// Your own words must speak of a release, not just say yes: a plain "go ahead" answered with a new item whose title
/// happens to say release isn't one.
pub(crate) fn release_asked_for(st: &Store, lsid: &str, title: &str) -> Option<String> {
    use crate::hub::said_yes::names_release;
    let said = crate::desk::hub::stall::unstick::yours_answered(st, lsid)?;
    let kinds = allows(&said)?;
    (kinds.contains(&"release") && names_release(&said) && names_release(title)).then_some(said)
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
        assert_eq!(allows("ok can we release now"), Some(vec!["release", "push", "main"]), "a release's push comes with it");
        assert_eq!(allows("yes, delete it"), Some(vec!["data"]));
        assert_eq!(allows("push"), Some(vec!["push", "main"]));
        assert_eq!(allows("yes go ahead").map(|k| k.len()), Some(4), "a plain yes: every kind");
        assert_eq!(allows("don't release yet"), None);
        assert_eq!(allows("not now, wait for the tests"), None);
        assert_eq!(allows("what's left on #12?"), None, "no yes in it");
    }

    #[test]
    fn the_leads_own_no_lets_nothing_go() {
        use super::lead_refuses;
        assert!(lead_refuses("Answer to your question: That's a delete, so it waits for the owner. Wait at your prompt for my note."));
        assert!(lead_refuses("don't delete yet"));
        assert!(!lead_refuses("the user says go ahead and release"));
        assert!(!lead_refuses("they said “yes, delete it, don't wait”"), "your own words in quotes are yours, read as before");
    }

    #[test]
    fn your_quoted_words_say_yes_only_when_they_are_yours() {
        use super::your_kinds;
        let said = "yes push it, it's not risky";
        assert_eq!(allows(said), None, "the \"not\" takes the whole message's yes back");
        assert_eq!(your_kinds(said, "they said “yes push it”"), Some(vec!["push", "main"]));
        assert_eq!(your_kinds(said, "they said “push it now”"), None, "a quote not in the message lets nothing through");
        assert_eq!(your_kinds("ok release it", "they said “ok, ship it”"), None, "even when the message itself says yes");
        assert_eq!(your_kinds("ok release it", "go ahead"), Some(vec!["release", "push", "main"]), "no quote: the message as before");
        assert_eq!(your_kinds("don't release it", "“release it”"), None, "a yes cut out of a no isn't one");
        assert_eq!(your_kinds("please do not delete it, wait", "“delete it”"), None);
    }
}
