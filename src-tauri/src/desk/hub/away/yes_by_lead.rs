//! Your yes said to the Desk's lead counts as your Allow (#1293). An item's Ask me before step (a push, a release, a
//! delete) waits on a card, or under Waiting on you while you're away (away_holds.rs). When you tell the lead "ok,
//! release it" and the lead passes it on to that item (an ANSWER or NOTE naming it), the step goes ahead: you aren't
//! asked a second time. Only on your own words: the lead's turn must answer a message of yours that says yes to that
//! kind of step. The lead's own judgment, or a session asking for it, never lets one through, and a line whose own
//! words refuse or put the step off ("it waits for you", #1982) lets that step through whatever your message said;
//! a wait it puts on another step in the same line ("the Docker step still waits") doesn't take your yes back (#2009).
//! A yes passed on before the step was tried is kept on the item for two hours, for its holder's steps of that kind (#2009).
//! A yes to a release stands for that release's push and publish still to come, while its session holds the release
//! item (#1296, #1297, hub/said_yes.rs).
//! Any other permission prompt its holder waits on (#1582) is answered Allow only by an ANSWER quoting your yes from
//! the message it answers: a plain yes isn't enough there, as nothing ties it to that prompt.

use super::yes_words::whole_clauses;
use crate::desk::hub::prelude::*;

/// What a held step does, by the words you'd use for it.
pub(crate) const NAMED: &[(&str, &[&str])] = &[("release", &["release", "publish", "ship", "tag"]), ("push", &["push"]), ("main", &["push"]), ("data", &["delete", "remove", "rm", "erase"])];

/// Words that take a yes back.
pub(crate) const NO: &[&str] = &["no", "not", "don't", "dont", "never", "wait", "hold", "stop", "cancel", "nope", "later"];

/// What your words allow: only a clear yes, read in yes_words.rs (#2080).
pub(crate) use super::yes_words::allows;

/// The kinds of step `text` names ("delete", "push", "release"), yes or no: none for a plain "ok".
pub(crate) fn named(text: &str) -> Vec<&'static str> {
    let lower = text.to_lowercase().replace('’', "'");
    let words: Vec<&str> = lower.split(|c: char| !(c.is_alphanumeric() || c == '\'')).filter(|w| !w.is_empty()).collect();
    let mut named: Vec<&'static str> = NAMED.iter().filter(|(_, ws)| ws.iter().any(|n| words.iter().any(|w| w == n || w.strip_suffix('s') == Some(n)))).map(|(k, _)| *k).collect();
    // A release pushes what it ships before it publishes: a yes to it is a yes to that push too (#1296).
    if named.contains(&"release") {
        named.extend(crate::hub::said_yes::RELEASE_STEPS.iter().filter(|k| !named.contains(k)).collect::<Vec<_>>());
        named.sort_by_key(|k| NAMED.iter().position(|(n, _)| n == k));
    }
    named
}

/// The kinds of step your message `said` allows, as the lead passed it on in `passed` (#1552). A quote of yours in
/// `passed` must be in `said`, or nothing goes. Your whole message read first; when it doesn't say yes as a whole ("yes
/// push it, it's not risky" has a "not"), a quote of it that says yes on its own, with no "don't" just before it, does:
/// whole clauses of it, never a word cut out of a sentence ("go" of "I'd rather go with…", #2080).
fn your_kinds(said: &str, passed: &str) -> Option<Vec<&'static str>> {
    use crate::desk::unpark_said::quote::{real_quotes, unnegated};
    let quotes = real_quotes(&claims(passed, said), said).ok()?;
    allows(said).or_else(|| quotes.iter().filter(|q| unnegated(q, said, NO) && whole_clauses(q, said)).find_map(|q| allows(q)))
}

/// Whether the lead's `passed` quotes a yes of yours, as written in your message `said` (#1582): a quote that's in it,
/// whole clauses of it, says yes on its own, and has no "don't" just before it. The message alone, with no quote, isn't enough.
fn quotes_your_yes(said: &str, passed: &str) -> bool {
    use crate::desk::unpark_said::quote::{real_quotes, unnegated};
    real_quotes(&claims(passed, said), said).is_ok_and(|qs| !qs.is_empty() && qs.iter().all(|q| unnegated(q, said, NO) && whole_clauses(q, said) && allows(q).is_some()))
}

/// `passed` with only the quotes that claim words of yours (#2009): those in your message `said`, and any that say yes
/// (checked against it, so a yes you didn't write lets nothing through). A folder, a command's path or a step's name
/// the lead put in quotes ("~/Library/Caches", "Docker cleanup") claims nothing of yours, so it's read as its own words.
fn claims(passed: &str, said: &str) -> String {
    use crate::desk::unpark_said::quote::real_quotes;
    let t = passed.replace(['“', '”'], "\"");
    let yours = |q: &str| allows(q).is_some() || real_quotes(&format!("\"{q}\""), said).is_ok_and(|v| !v.is_empty());
    t.split('"').enumerate().map(|(i, q)| if i % 2 == 0 { q.to_string() } else if yours(q) { format!("\"{q}\"") } else { format!(" {q} ") }).collect()
}

/// Words of the lead's own that refuse a step or put it off: NO, and the ways it says a step waits for you.
const LEAD_NO: &[&str] = &["waits", "waiting", "held", "holds", "holding", "deny", "denied", "refuse", "refused", "can't", "cannot", "shouldn't", "won't"];

/// The kinds of step the lead's own words in `passed`, outside quotes, refuse or put off (#1982), read sentence by
/// sentence (#2009): one naming a kind puts off that kind ("That's a delete, so it waits", "don't delete yet"); one
/// naming none ("Wait at your prompt", "the Docker step still waits") puts off every kind but those another of its
/// sentences gives the go ("Go ahead and delete the five folders"). One NOTE can carry your yes and a wait on another step.
fn lead_puts_off(passed: &str) -> Vec<&'static str> {
    let t = passed.to_lowercase().replace(['“', '”'], "\"").replace('’', "'");
    let own = t.split('"').step_by(2).collect::<Vec<_>>().join(" ");
    let refuses = |s: &str| s.split(|c: char| !(c.is_alphanumeric() || c == '\'')).any(|w| NO.contains(&w) || LEAD_NO.contains(&w));
    let (mut off, mut go, mut all) = (vec![], vec![], false);
    for s in own.split(['.', ';', '!', '?', ':', '\n']).filter(|s| !s.trim().is_empty()) {
        match (refuses(s), named(s)) {
            (true, k) if k.is_empty() => all = true,
            (true, k) => off.extend(k),
            (false, k) => go.extend(k),
        }
    }
    if all {
        off.extend(NAMED.iter().map(|(k, _)| *k).filter(|k| !go.contains(k)));
    }
    off.sort_unstable();
    off.dedup();
    off
}

/// Whether the lead's own words in `passed` put off any step at all.
fn lead_refuses(passed: &str) -> bool {
    !lead_puts_off(passed).is_empty()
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
    let off = lead_puts_off(passed);
    let said = crate::desk::hub::stall::unstick::yours_answered(st, lsid)?;
    let item = st.desk.item(id)?;
    // Nobody holds it yet (#1305): nothing waits, but a yes to its release is kept on it for whoever takes it.
    let (title, holder) = (item.title.clone(), item.holder.clone().unwrap_or_default());
    let sids: Vec<&str> = [holder.sid.as_str(), holder.lead_sid.as_str()].into_iter().filter(|s| !s.is_empty()).collect();
    let prompts = if answer && off.is_empty() && quotes_your_yes(&said, passed) { crate::hub::said_yes::permission_cards_of(st, &sids) } else { Vec::new() };
    let Some(kinds) = your_kinds(&said, passed).map(|mut k| { k.retain(|x| !off.contains(x)); k }).filter(|k| !k.is_empty()) else {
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

/// How long a yes kept for a step not tried yet waits for it (#2009).
const AHEAD_LASTS_MS: u64 = 2 * 60 * 60_000;

/// Lead `by` passed your yes on to item `id` in `passed` while nothing of its kind waited (#2009): no step held, no card
/// open, as its session hadn't tried it yet. Kept on the item for two hours, so its holder's steps of those kinds go
/// ahead then instead of being held (a delete of five folders may take five commands). Only the kinds your words or the
/// lead's line name, and not one the lead puts off: a plain "ok" passed on as "they said ok" keeps nothing, as nothing
/// says which step it's for. Whether one was kept.
#[allow(clippy::too_many_arguments)]
pub(crate) fn keep_ahead(st: &mut Store, project: &str, name: &str, lsid: &str, id: &str, passed: &str, now: u64, fx: &mut crate::desk::hub::core::desk::Effects) -> bool {
    let off = lead_puts_off(passed);
    let Some(said) = crate::desk::hub::stall::unstick::yours_answered(st, lsid) else { return false };
    let Some(yes) = your_kinds(&said, passed) else { return false };
    let mut kinds: Vec<&str> = named(&said);
    if kinds.is_empty() {
        kinds = named(passed);
    }
    kinds.retain(|k| yes.contains(k) && !off.contains(k));
    let Some(it) = st.desk.item_mut(id).filter(|i| i.state != "done" && !kinds.is_empty()) else { return false };
    it.yes_ahead = Some(crate::desk::model::YesAhead { kinds: kinds.iter().map(|k| k.to_string()).collect(), at: now, said: said.clone() });
    let what = format!("#{id} may {} on your word for the next two hours: {}", crate::desk::hub::away::away_holds::plain(&it.yes_ahead.as_ref().map(|y| y.kinds.clone()).unwrap_or_default()), crate::desk::hub::stall::unstick::quoted(&said));
    crate::desk::hub::turn::route::decide(st, project, Some(id.to_string()), name, lsid, &what, "", now, fx);
    if let Some(d) = st.desk.decisions.last_mut() {
        d.undo = "none".into();
        d.act = "allow".into();
    }
    fx.items.push(id.to_string());
    true
}

/// Session `sid`'s step of `kinds`, about to be held or asked: covered by a yes kept on the item it holds (#2009), when
/// each kind is one your yes named and it's within its two hours (then it's dropped). (item, your words) back.
pub(crate) fn take_ahead(st: &mut Store, sid: &str, kinds: &[String], now: u64) -> Option<(String, String)> {
    let it = st.desk.items.iter_mut().find(|i| i.state != "done" && i.yes_ahead.is_some() && i.holder.as_ref().is_some_and(|h| h.is(sid)))?;
    let y = it.yes_ahead.as_ref()?;
    if now.saturating_sub(y.at) > AHEAD_LASTS_MS {
        it.yes_ahead = None;
        return None;
    }
    if kinds.is_empty() || !kinds.iter().all(|k| y.kinds.contains(k)) {
        return None;
    }
    Some((it.id.clone(), y.said.clone()))
}

impl Hub {
    /// Session `sid`'s Ask me before step, let through on a yes of yours kept for it (#2009), with Away on or off; noted
    /// on its item. Whether it was.
    pub(crate) fn desk_yes_ahead(&self, sid: &str, tool_name: &str, tool_input: &Value, kinds: &[String]) -> bool {
        let mut fx = crate::desk::hub::core::desk::Effects::default();
        let took = self.write(|st| {
            let now = now_ms();
            let (id, said) = take_ahead(st, sid, kinds, now)?;
            crate::hub::said_yes::note(st, sid, tool_name, tool_input);
            let project = st.desk.item(&id)?.project.clone();
            let command = crate::desk::hub::stall::unstick::quoted(&tool_input.get("command").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| tool_input.to_string()));
            let what = format!("#{id}'s step to {} went ahead on your word {}: {command}", crate::desk::hub::away::away_holds::plain(kinds), crate::desk::hub::stall::unstick::quoted(&said));
            crate::desk::hub::turn::route::decide(st, &project, Some(id.clone()), "You", "", &what, "your yes, kept for it", now, &mut fx);
            if let Some(d) = st.desk.decisions.last_mut() {
                d.undo = "none".into();
                d.act = "allow".into();
            }
            fx.items.push(id);
            Some(())
        });
        if took.is_none() {
            return false;
        }
        self.desk_done(fx);
        self.changed();
        true
    }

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

    /// #2080: a sentence with "go" or "fine" in it, or one that only speaks of a step, says yes to nothing.
    #[test]
    fn an_ordinary_sentence_is_no_yes() {
        assert_eq!(allows("i'd rather go with the shorter one now"), None, "the case on 27 Dec, in words of the same shape");
        assert_eq!(allows("ok, i'd rather go with the shorter one now"), None, "an ok before it doesn't make it a yes");
        assert_eq!(allows("the tests look fine, what about the push"), None);
        assert_eq!(allows("the release notes read oddly"), None, "speaking of a release isn't asking for one");
        assert_eq!(allows("did the push to main go through"), None);
        assert_eq!(allows("ok the release failed again"), None);
        assert_eq!(allows("yes go ahead, the tests passed"), None, "unclear: asked again");
        for yes in ["yes", "ok", "go ahead", "go", "fine", "sure, go for it", "do it", "lgtm", "yes please"] {
            assert_eq!(allows(yes).map(|k| k.len()), Some(4), "{yes}: a plain yes");
        }
        assert_eq!(allows("Yes, delete it, it's only a scratch file"), Some(vec!["data"]));
        assert_eq!(allows("ok, release it"), Some(vec!["release", "push", "main"]));
        assert_eq!(allows("go ahead and push"), Some(vec!["push", "main"]));
        assert_eq!(allows("ok lets do a release finally!"), Some(vec!["release", "push", "main"]));
        assert_eq!(allows("Yes — push it (Recommended)"), Some(vec!["push", "main"]), "a card's choice");
        assert_eq!(allows("allow the soak").map(|k| k.len()), Some(4), "allow says yes on its own");
        assert_eq!(allows("yes allow the build").map(|k| k.len()), Some(4), "after a yes too");
        assert_eq!(allows("ok, approve it").map(|k| k.len()), Some(4));
        assert_eq!(allows("yeah go ahead and allow that").map(|k| k.len()), Some(4));
        assert_eq!(allows("yes allow the push"), Some(vec!["push", "main"]), "naming its step");
        assert_eq!(allows("don't allow the build"), None);
        assert_eq!(allows("i'd rather allow it later"), None);
        let said = "i'd rather go with the shorter one now";
        assert_eq!(super::your_kinds(said, "They'd rather go with the shorter one: release and push it."), None, "passed on by the lead");
        assert_eq!(super::your_kinds(said, "They said “go”: release and push it."), None, "a word cut out of a sentence");
    }

    #[test]
    fn a_kept_yes_names_its_step() {
        use super::named;
        assert_eq!(named("ok"), Vec::<&str>::new(), "a plain ok names nothing");
        assert_eq!(named("The user said “ok” to the delete"), vec!["data"]);
        assert_eq!(named("yes, release it"), vec!["release", "push", "main"]);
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
    fn a_wait_on_another_step_leaves_your_yes_standing() {
        use super::lead_puts_off;
        let note = "The user said “Delete”. Go ahead and delete the five folders. The Docker step still waits for them.";
        assert!(!lead_puts_off(note).contains(&"data"), "{:?}", lead_puts_off(note));
        assert!(lead_puts_off(note).contains(&"push"), "a step it gave no go stays put off");
        assert_eq!(lead_puts_off("Go ahead with the push; the delete waits."), vec!["data"]);
        assert!(lead_puts_off("That's a delete, so it waits for the user. Wait at your prompt for my note.").contains(&"data"));
    }

    #[test]
    fn folders_the_lead_quotes_claim_nothing_of_yours() {
        use super::your_kinds;
        let note = "The user said “Delete”: go ahead with “~/Library/Developer/Xcode/DerivedData” and “Caches”.";
        assert_eq!(your_kinds("Delete", note), Some(vec!["data"]));
        assert_eq!(your_kinds("Delete", "they said “yes, delete everything”"), None, "a yes you didn't write still lets nothing through");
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
