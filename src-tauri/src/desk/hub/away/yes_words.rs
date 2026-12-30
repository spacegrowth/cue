//! What counts as your yes to a push, a release or a delete (#2080), read the same whether you typed it, dictated it, or
//! picked it on a card; to the Desk's lead (yes_by_lead.rs) or to an item's session (yes_to_session.rs).
//!
//! A yes is clear or it's none: then the step stays held and is asked again. Your message is read clause by clause
//! (split at , . ! ? ; : and dashes). A clause says yes to a step when it asks for it: "delete it", "ok, release it",
//! "go ahead and push", "can we release now", with nothing in it that makes it a statement or a question about the
//! step ("the release notes read oddly", "did the push go through"). A plain yes ("yes", "ok", "go ahead", "fine by
//! me") stands for every kind only when the whole message is one: a "go" or "fine" in an ordinary sentence ("I'd
//! rather go with the shorter one") gives no leave, and neither does an "ok" in front of one.
//! A session's reply is a question about a step only where a sentence of it asks ("Shall I push?"): one that just
//! says what comes next ("then I'll push and release") asks nothing, so a yes to it allows nothing.

use super::yes_by_lead::{named, NAMED, NO};

/// Words that say yes to whatever was asked.
const YES: &[&str] = &["yes", "yeah", "yep", "yup", "ok", "okay", "sure", "allow", "allowed", "approve", "approved", "proceed", "lgtm", "fine", "go"];

/// Words that give the go on their own at the start of a clause, after a yes or a "please" if any, whatever follows:
/// "allow the soak", "yes allow the build".
const PERMIT: &[&str] = &["allow", "allowed", "approve", "approved", "proceed"];

/// Words that go with a yes without making it anything else: "yes please", "fine by me", "sure, go for it", "ok, carry on".
const WITH_YES: &[&str] = &[
    "please", "ahead", "do", "it", "for", "by", "me", "then", "now", "so", "alright", "right", "all", "just", "carry", "on", "thanks", "thank", "you", "sounds", "good",
    "great", "absolutely", "of", "course", "recommended", "that", "that's", "thats", "works",
];

/// Words before a step's verb when you ask for it: "ok, go ahead and push", "can we release now", "let's do a release".
const LEAD_IN: &[&str] = &["please", "then", "so", "now", "alright", "right", "and", "ahead", "just", "can", "we", "let's", "lets", "you", "may", "feel", "free", "to", "with", "the", "do", "a"];

/// Words that make a clause naming a step a statement, a question or a condition about it, not the go for it.
const ABOUT: &[&str] = &[
    "is", "was", "are", "were", "been", "failed", "fails", "failing", "broke", "broken", "went", "goes", "looks", "look", "notes", "log", "logs", "button", "step", "steps",
    "script", "did", "didn't", "does", "doesn't", "has", "had", "have", "will", "would", "should", "could", "might", "when", "if", "after", "before", "once", "until",
    "unless", "why", "what", "how", "where", "which", "who", "whether", "about",
];

/// What a sentence of a session's says when it asks you about a step, besides ending in "?".
const ASKS: &[&str] = &["may i", "shall i", "should i", "can i", "want me to", "ok to", "okay to", "say the word", "your go-ahead", "your go ahead", "your yes", "your ok", "waiting for your", "need your"];

/// `text`'s words, lower case.
fn words(text: &str) -> Vec<String> {
    text.to_lowercase().replace('’', "'").split(|c: char| !(c.is_alphanumeric() || c == '\'')).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// `text`'s clauses, each as its words. A "." or ":" ends one only before a space or at the end, not in a path or a version.
fn clauses(text: &str) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let ends = matches!(c, ',' | '!' | '?' | ';' | '\n' | '—' | '–' | '(' | ')') || (matches!(c, '.' | ':') && chars.peek().is_none_or(|n| n.is_whitespace()));
        if ends {
            out.push(words(&std::mem::take(&mut cur)));
        } else {
            cur.push(c);
        }
    }
    out.push(words(&cur));
    out.into_iter().filter(|c| !c.is_empty()).collect()
}

/// What clause `ws` says yes to: Some(empty) a plain yes, Some(kinds) the steps it asks for, None no yes. A clause asking
/// for one of `verbs` ("run the tests", for a stopped test run) is a plain yes.
fn clause_yes(ws: &[String], verbs: &[&str]) -> Option<Vec<&'static str>> {
    let has = |of: &[&str], w: &String| of.contains(&w.as_str());
    let text = ws.join(" ");
    let strong = ws.iter().any(|w| has(YES, w)) || text.contains("do it") || text.contains("go ahead");
    if strong && ws.iter().all(|w| has(YES, w) || has(WITH_YES, w)) {
        return Some(vec![]);
    }
    if ws.iter().any(|w| has(ABOUT, w)) {
        return None;
    }
    if ws.iter().find(|w| has(PERMIT, w) || !(has(YES, w) || has(LEAD_IN, w))).is_some_and(|w| has(PERMIT, w)) {
        return Some(named(&text));
    }
    let verb = ws.iter().find(|w| !has(YES, w) && !has(LEAD_IN, w))?;
    if has(verbs, verb) {
        return Some(vec![]);
    }
    NAMED.iter().any(|(_, vs)| vs.contains(&verb.as_str())).then(|| named(&text))
}

/// The kinds of step your words `said` allow: those you asked for ("delete it", "ok, release it"), else every kind
/// when the whole message is a plain yes. None: no clear yes (a no, a "not yet", or an ordinary sentence).
pub(crate) fn allows(said: &str) -> Option<Vec<&'static str>> {
    allows_with(said, &[])
}

/// As `allows`, where asking for one of `verbs` ("run the soak") is a plain yes too.
pub(crate) fn allows_with(said: &str, verbs: &[&str]) -> Option<Vec<&'static str>> {
    if words(said).iter().any(|w| NO.contains(&w.as_str())) {
        return None;
    }
    let cs = clauses(said);
    let (mut kinds, mut all_yes) = (Vec::new(), !cs.is_empty());
    for c in &cs {
        match clause_yes(c, verbs) {
            Some(k) => kinds.extend(k),
            None => all_yes = false,
        }
    }
    if !kinds.is_empty() {
        kinds.sort_by_key(|k| NAMED.iter().position(|(n, _)| n == k));
        kinds.dedup();
        return Some(kinds);
    }
    all_yes.then(|| NAMED.iter().map(|(k, _)| *k).collect())
}

/// Whether quote `q` is whole clauses of your message `said` ("yes push it" of "yes push it, it's not risky"), not a
/// word or two cut out of one ("go" of "I'd rather go with the shorter one").
pub(crate) fn whole_clauses(q: &str, said: &str) -> bool {
    let (qw, cs) = (words(q), clauses(said));
    !qw.is_empty()
        && (0..cs.len()).any(|s| {
            let mut run: Vec<String> = Vec::new();
            cs[s..].iter().any(|c| {
                run.extend(c.iter().cloned());
                run == qw
            })
        })
}

/// The sentences of session reply `text` that ask you something: ending in "?", or asking in words ("May I…").
pub(crate) fn asking(text: &str) -> String {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        cur.push(c);
        if matches!(c, '?' | '!' | '\n') || (c == '.' && chars.peek().is_none_or(|n| n.is_whitespace())) {
            out.push(std::mem::take(&mut cur));
        }
    }
    out.push(cur);
    out.into_iter().filter(|s| s.trim_end().ends_with('?') || ASKS.iter().any(|a| s.to_lowercase().replace('’', "'").contains(a))).collect::<Vec<_>>().join(" ")
}
