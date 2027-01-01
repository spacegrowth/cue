//! What a Desk's lead may put in your Inbox (#2007): only what's stuck until you do something only you can do, and
//! news you asked to be told. Before, any `INBOX:` line went in, and most were news: a disk with room again, an app
//! installed, a release out. So each line now says which it is, and one that's neither goes back to the lead with why
//! (docs/inbox-review.md has the week this was drawn from).
//!
//! - Stuck: it asks you something (a line or sentence ends in "?"), or names what only you can do (`| needs: …`).
//! - Told: you asked to be told. The turn answers your words asking for it, the item has your Tell me when it lands,
//!   or the line quotes them (`| asked: “…”`), and Cue finds them in what you wrote this Desk's leads. One message a
//!   quote, unless you asked for every time.

use crate::db::InboxMsg;
use crate::desk::hub::prelude::*;
use crate::desk::notify_ask::hears;
use crate::desk::unpark_said::{quote::real_quotes, words};
use crate::hub::inbox::{when_items, Said};

/// How far back your words asking to be told are looked for.
pub(crate) const ASKED_FOR_MS: u64 = 30 * 24 * 3600 * 1000;
/// Words that ask for it each time, not once.
const EACH_TIME: &[&str] = &["every", "each", "whenever", "always", "anytime"];

/// What a lead's line is read against, gathered before it is.
#[derive(Default)]
pub(crate) struct Heard {
    /// Your message the turn answers, when it answers one.
    pub answering: Option<String>,
    /// What you wrote this Desk's leads lately.
    pub yours: Vec<String>,
    /// Your words earlier messages were sent for.
    pub used: Vec<String>,
}

/// What an `INBOX:` line is: stuck until you act, or news you asked for.
#[derive(Debug, PartialEq)]
pub(crate) enum Is {
    Stuck,
    Told,
}

/// What the lead's line `s` is; Err: why it isn't sent. `set`: it waits on an item your own Tell me when it lands is on.
pub(crate) fn judge(s: &Said, h: &Heard, set: bool) -> Result<Is, String> {
    let when = !when_items(&s.title).is_empty() || crate::desk::notify_desk::when_desk(&s.title);
    // A `when` line tells you once the item is done, so it's news however it's worded.
    if !when && (!s.needs.is_empty() || asks_you(&format!("{}\n{}", s.title, s.body))) {
        return bare_pick(s).map_or(Ok(Is::Stuck), Err);
    }
    if set || h.answering.as_deref().is_some_and(hears) {
        return Ok(Is::Told);
    }
    if s.asked.is_empty() {
        return Err(news(s, when));
    }
    let quoted = format!("\"{}\"", s.asked);
    let q = words(&s.asked);
    if !hears(&s.asked) || !h.yours.iter().any(|m| hears(m) && real_quotes(&quoted, m).is_ok()) {
        return Err(format!("Refused: INBOX: {}: “{}” isn't the user asking to be told, as far as Cue can find in what they wrote you. Quote their own words that ask for it, or leave it out: it's news.", s.title, s.asked));
    }
    if !q.iter().any(|w| EACH_TIME.contains(&w.as_str())) && h.used.iter().any(|u| words(u) == q) {
        return Err(format!("Refused: INBOX: {}: you told them already, for “{}”. Once is enough.", s.title, s.asked));
    }
    Ok(Is::Told)
}

/// Why a line asking you to pick can't go (#2149): it names a run of options ("B or C?") without what each means, and
/// with no link nor item number (#id, which the Inbox turns into the item's words and link). None when it can.
fn bare_pick(s: &Said) -> Option<String> {
    let run = crate::desk::hub::turn::pick_explain::bare_run(&format!("{}\n{}\n{}", s.title, s.body, s.needs));
    (!run.is_empty()).then(|| {
        let keys = run.join(", ");
        format!("Refused: INBOX: {}: it asks the user to pick between {keys} without saying what's being decided or what each means, and with no item number or link, so they can't tell what they're choosing. Send it again saying in one plain sentence what's being decided, then each option on its own (\"{}: <what it means>\"), and name the item (#<id>) or give the link to its designs or page.", s.title, run[0])
    })
}

/// Why news isn't sent, and what to write instead.
fn news(s: &Said, when: bool) -> String {
    let asked = "If they did ask to be told, end the line with | asked: “<their words>”.";
    if when {
        return format!("Refused: INBOX: {}: the user didn't ask to be told, so it isn't set: the item shows it by itself once it's done. {asked}", s.title);
    }
    format!("Refused: INBOX: {}: it's news, so it isn't sent: the user's Inbox holds only what's stuck until they do something only they can do. If work is stuck on them, send it again with | needs: <what they do>, or as a question ending in \"?\". If it says an earlier message of yours is settled, write INBOX DONE: <that message's title>. {asked}", s.title)
}

/// The locked screen a line asks you to unlock, "screen:<machine>" ("here" for this Mac), read from its title and what
/// it needs: "Unlock this Mac when you're back", "The MacBook's screen is locked". `machines`: the names of the others.
/// "" for any other line, one about another device's lock too.
pub(crate) fn screen_of(title: &str, needs: &str, machines: &[String]) -> String {
    let named: Vec<(Vec<String>, String)> = machines.iter().map(|m| (words(m), m.clone())).chain([(vec!["this".into(), "mac".into()], "here".into()), (vec!["macbook".into()], "here".into())]).filter(|(w, _)| !w.is_empty()).collect();
    for text in [title, needs] {
        let w = words(text);
        for (name, m) in &named {
            for at in (0..w.len()).filter(|&i| w[i..].starts_with(name)) {
                // "unlock the MacBook", "log in and unlock this Mac"; "this Mac's screen is locked".
                let before = w[at.saturating_sub(2)..at].iter().any(|x| x == "unlock");
                let end = at + name.len();
                let after = w[end..(end + 5).min(w.len())].iter().any(|x| x == "locked");
                if before || after {
                    return format!("screen:{m}");
                }
            }
        }
    }
    String::new()
}

/// The titles of Desk `desk`'s messages still in your Inbox that work waits on, for its lead's block: it's the one who
/// knows when each is settled. "" for none.
pub(crate) fn open_line(st: &Store, desk: &str) -> String {
    let mine: Vec<String> = st.desk.run.inbox_open.iter().filter(|(d, _)| d == desk).map(|(_, t)| format!("\"{t}\"")).collect();
    if mine.is_empty() {
        return String::new();
    }
    format!("In the user's Inbox from you, still waiting on them: {}. Write INBOX DONE: <title> for each one that's settled or no longer holds anything up.", mine.join("; "))
}

/// Of the Inbox's messages `all`, those a Desk's lead sent that work still waits on: (its Desk, its title).
pub(crate) fn waiting(all: &[InboxMsg]) -> Vec<(String, String)> {
    all.iter().filter(|m| crate::db::inbox_waits_on_you(m)).filter_map(|m| Some((m.id.strip_prefix("desk:")?.split(':').next()?.to_string(), m.title.clone()))).collect()
}

impl Hub {
    /// What lead `sid` of `desk`'s `INBOX:` lines are read against (`judge`), with `kept`, the Inbox's messages.
    pub(crate) fn inbox_heard(&self, desk: &str, sid: &str, kept: &[InboxMsg]) -> Heard {
        let (answering, mut yours) = self.read(|st| {
            let thread = st.sessions.get(sid).map(|s| s.thread.iter().filter(|e| e.role == "you" && !e.cue && !e.decision).map(|e| e.text.clone()).collect::<Vec<_>>()).unwrap_or_default();
            (crate::desk::hub::stall::unstick::yours_answered(st, sid), thread)
        });
        yours.extend(crate::db::desk_lead_yours(desk, now_ms().saturating_sub(ASKED_FOR_MS)));
        for t in yours.iter_mut() {
            // The Desk's summary goes before your words: it isn't yours.
            if let Some((_, own)) = t.split_once("</desk>") {
                *t = own.to_string();
            }
        }
        let from = format!("desk:{desk}:");
        let used = kept.iter().filter(|m| m.id.starts_with(&from) && !m.asked.is_empty()).map(|m| m.asked.clone()).collect();
        Heard { answering, yours, used }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::inbox::inbox_lines;

    fn read(line: &str, h: &Heard) -> Result<Is, String> {
        judge(&inbox_lines(line)[0], h, false)
    }

    /// Lines as leads wrote them, names changed: what holds work up goes, whatever it's about.
    #[test]
    fn what_waits_on_you_always_goes() {
        let h = Heard::default();
        for line in [
            "INBOX: #12 release waits on your yes to push | Allow it on #12?",
            "INBOX: Serif or sans for the footer? | It's on the Desk chat too.",
            "INBOX: #13 needs your OK to remove files | They're kept on a branch. Allow the removal?",
            "INBOX: Held deletes on this Mac | Builds have stopped. Allow them so building can carry on?",
            "INBOX: Which header for #12? | B or C? Both are ready.",
            "INBOX: Which header? | B: a strip across the top, C: a calm list. Which one?",
            "INBOX: Which header? | B or C? They're at https://example.com/headers",
            "INBOX: Sign in on box | Its login ran out, so #14 stopped. | needs: sign in on box",
            "INBOX: This Mac's screen is locked | The screen tests can't run. | needs: unlock this Mac",
            "INBOX: #15 needs test accounts | needs: make the two accounts",
            // Several things to do, not a choice (#2149).
            "INBOX: Unlock Mac A and B | needs: unlock Mac A and B",
            "INBOX: Sign in on A, B and C | needs: sign in on A, B and C",
            "INBOX: Builds wait on M1 or M2 | needs: wake M1 or M2",
        ] {
            assert_eq!(read(line, &h), Ok(Is::Stuck), "{line}");
        }
    }

    /// A pick of bare options (#2149): the user can't tell what they're deciding, so it goes back with what to write.
    #[test]
    fn a_pick_of_bare_options_goes_back() {
        let h = Heard::default();
        for line in ["INBOX: Which one? | B or C? Both are ready.", "INBOX: Pick one | A, B or C?", "INBOX: Mocks are up | Which mock, 1 to 4?"] {
            let no = read(line, &h).unwrap_err();
            assert!(no.starts_with("Refused: INBOX: ") && no.contains("what's being decided") && no.contains("#<id>") && no.contains("link"), "{line}: {no}");
        }
    }

    #[test]
    fn news_goes_back_with_why_and_what_to_write() {
        let h = Heard { yours: vec!["Can you tell me what I should click?".into(), "the footer looks off".into()], answering: Some("Can you tell me what I should click?".into()), ..Default::default() };
        for line in [
            "INBOX: The app is installed | It's in your Applications folder and open now.",
            "INBOX: This Mac's disk is nearly full | Fixed: there's room again. Nothing for you to do.",
            "INBOX: 0.3 is out | The push is done. Nothing waits on you.",
            "INBOX: Footer fix is in | needs: nothing",
        ] {
            let no = read(line, &h).unwrap_err();
            assert!(no.starts_with("Refused: INBOX: ") && no.contains("it's news") && no.contains("| needs: ") && no.contains("INBOX DONE:") && no.contains("| asked: "), "{line}: {no}");
        }
        let no = read("INBOX: when #12 lands | Footer fix is in | Serif or sans now?", &h).unwrap_err();
        assert!(no.contains("didn't ask to be told"), "{no}");
    }

    #[test]
    fn what_you_asked_to_be_told_goes_once() {
        let you = |t: &str| Heard { yours: vec!["ok".into(), t.into()], ..Default::default() };
        let line = "INBOX: The app is installed | Open it from Applications. | asked: “tell me when the app is installed”";
        assert_eq!(read(line, &you("Nice. Tell me when the app is installed, please")), Ok(Is::Told));
        assert_eq!(read("INBOX: when #12 lands | asked: \"let me know once it's in\"", &you("let me know once it's in")), Ok(Is::Told));
        // The turn answers the words that ask: no quote needed. Nor for an item your own notice waits on.
        assert_eq!(read("INBOX: when #12 lands", &Heard { answering: Some("tell me when I can try it".into()), ..Default::default() }), Ok(Is::Told));
        assert_eq!(judge(&inbox_lines("INBOX: when #12 lands | Footer is in")[0], &Heard::default(), true), Ok(Is::Told));
        // Not your words, not asking, said not to: refused.
        assert!(read(line, &you("is the app installed?")).unwrap_err().contains("isn't the user asking"));
        assert!(read("INBOX: Footer is in | asked: “the footer looks off”", &you("the footer looks off")).is_err());
        assert!(read(line, &you("don't tell me when the app is installed")).is_err());
        // Once a request, unless you asked for each time.
        let used = |t: &str, q: &str| Heard { used: vec![q.into()], ..you(t) };
        assert!(read(line, &used("tell me when the app is installed", "Tell me when the app is installed")).unwrap_err().contains("Once is enough"));
        assert_eq!(read("INBOX: 0.3 is out | asked: “tell me every time a release is out”", &used("tell me every time a release is out", "tell me every time a release is out")), Ok(Is::Told));
    }

    #[test]
    fn one_locked_screen_however_its_said() {
        let of = |t: &str, n: &str| screen_of(t, n, &["studio-mac".into()]);
        assert_eq!(of("This Mac's screen is locked", ""), "screen:here");
        assert_eq!(of("Unlock the MacBook when you're back", ""), "screen:here");
        assert_eq!(of("#12 waits on you", "log in and unlock this Mac"), "screen:here");
        assert_eq!(of("studio-mac's screen is locked", ""), "screen:studio-mac");
        for other in ["Unlock your tablet for #12", "Unlock your tablet next to this Mac", "This Mac's disk is nearly full", "Sign in on studio-mac"] {
            assert_eq!(of(other, ""), "", "{other}");
        }
    }
}
