//! The lead's UNPARK quoting your words (#1552): `UNPARK: #12 | why: “put them back in queue, finish all 6”`. Let
//! through when the quote is in the message the lead answers, asks for parked work back (resume, restart, requeue,
//! finish, put back…) and covers this item: by its number, by its name, by a plain "all" / "the parked ones", or by
//! "steps N–M" when its title is one of those steps. Anything else is refused, saying which words Cue read.

use super::{asks, numbers, words};

/// Words that cover every parked item they're said about: "finish all 6", "bring both back", "restart everything".
const ALL: &[&str] = &["all", "both", "everything", "every"];

/// Words too common to name an item by.
const PLAIN: &[&str] = &["the", "and", "for", "with", "from", "that", "this", "your", "when", "what", "into", "back", "item", "items", "step", "steps"];

/// Whether `why` (the UNPARK line's why) quotes `message` (your message the lead answers) asking for item `id`
/// (titled `title`) back. Ok: the quote that did. Err: why not, in words for the lead, quoting what Cue read.
pub(crate) fn quoted_ask(why: &str, message: &str, id: &str, title: &str) -> Result<String, String> {
    let quotes = quotes(why);
    if quotes.is_empty() {
        return Err(format!("no words of theirs quoted in your line; their message reads {}", said(message)));
    }
    let heard = format!(" {} ", words(message).join(" "));
    let mut why_not = vec![];
    for q in quotes {
        let w = words(&q);
        if w.is_empty() || !heard.contains(&format!(" {} ", w.join(" "))) {
            why_not.push(format!("{} isn't in their message, which reads {}", said(&q), said(message)));
        } else if !asks(&w) {
            why_not.push(format!("{} doesn't ask for parked work back", said(&q)));
        } else if !covers(&w, id, title) {
            why_not.push(format!("{} doesn't name #{id} ({title}), all, or the parked ones", said(&q)));
        } else {
            return Ok(q);
        }
    }
    Err(why_not.join("; "))
}

/// The quotes of `text` (the lead's line), each checked against `message`, your message the lead answers: every "only
/// you" line (UNPARK, LOOKS RIGHT, CLOSE on your word, your yes to a push, release or delete passed on) quotes you
/// only with words you wrote there. Ok: the quotes, all yours (none: none quoted). Err: the first that isn't, and
/// what Cue read.
pub(crate) fn real_quotes(text: &str, message: &str) -> Result<Vec<String>, String> {
    let heard = format!(" {} ", words(message).join(" "));
    let qs = quotes(text);
    match qs.iter().find(|q| words(q).is_empty() || !heard.contains(&format!(" {} ", words(q).join(" ")))) {
        Some(q) => Err(format!("{} isn't in their message, which reads {}", said(q), said(message))),
        None => Ok(qs),
    }
}

/// Whether quote `q` stands as written in `message`: no "don't", "not", "wait"… just before it, so "release it" out of
/// "don't release it" isn't a yes.
pub(crate) fn unnegated(q: &str, message: &str, no: &[&str]) -> bool {
    let (m, w) = (words(message), words(q));
    if w.is_empty() || w.iter().any(|x| no.contains(&x.as_str())) {
        return false;
    }
    let starts: Vec<usize> = (0..m.len()).filter(|&i| m[i..].starts_with(&w)).collect();
    !starts.is_empty() && starts.iter().all(|&i| i == 0 || !(no.contains(&m[i - 1].as_str()) || m[i - 1] == "t"))
}

/// Whether the quoted `w` covers item `id`: its number, "all", "the parked ones", "steps N–M" over its step, its name.
fn covers(w: &[String], id: &str, title: &str) -> bool {
    let has = |x: &str| w.iter().any(|y| y == x);
    numbers(w).iter().any(|n| n == id)
        || w.iter().any(|x| ALL.contains(&x.as_str()))
        || (has("parked") && (has("ones") || has("items") || has("steps") || has("them")))
        || in_steps(w, title)
        || by_name(w, title)
}

/// "steps 2 to 6", "steps 2–6" (read as "steps 2 6") over a title that says "Step 4".
fn in_steps(w: &[String], title: &str) -> bool {
    let t = words(title);
    let Some(k) = t.windows(2).find(|p| p[0] == "step").and_then(|p| p[1].parse::<u32>().ok()) else { return false };
    w.windows(4).any(|p| p[0] == "steps" && p[2] == "to" && range(&p[1], &p[3], k))
        || w.windows(3).any(|p| p[0] == "steps" && range(&p[1], &p[2], k))
}

fn range(a: &str, b: &str, k: u32) -> bool {
    matches!((a.parse::<u32>(), b.parse::<u32>()), (Ok(a), Ok(b)) if a <= k && k <= b)
}

/// The quote names the item by its title: its telling words (four letters or more), two of them or all it has.
fn by_name(w: &[String], title: &str) -> bool {
    let telling: Vec<String> = words(title).into_iter().filter(|x| x.len() >= 4 && !PLAIN.contains(&x.as_str())).collect();
    let found = telling.iter().filter(|t| w.contains(t)).count();
    !telling.is_empty() && found >= telling.len().min(2)
}

/// The spans of `text` between “curly” or "straight" double quotes.
fn quotes(text: &str) -> Vec<String> {
    let t = text.replace(['“', '”'], "\"");
    t.split('"').skip(1).step_by(2).map(str::trim).filter(|q| !q.is_empty()).map(str::to_string).collect()
}

/// Words as the lead is told them: in quotes, on one line, cut short past 200 characters.
fn said(w: &str) -> String {
    crate::desk::hub::stall::unstick::quoted(w)
}

#[cfg(test)]
mod tests {
    use super::quoted_ask;

    const SAID: &str = "ok those 6 steps are parked? put them back in queue, finish all 6";

    #[test]
    fn your_words_quoted_bring_the_parked_steps_back() {
        let why = "they said “put them back in queue, finish all 6”";
        for (id, title) in [("41", "Step 1: Plan the move"), ("46", "Step 6: Remove the old list")] {
            assert_eq!(quoted_ask(why, SAID, id, title).as_deref(), Ok("put them back in queue, finish all 6"));
        }
        assert!(quoted_ask("\"finish all 6\"", SAID, "41", "Anything").is_ok());
    }

    #[test]
    fn by_number_name_or_steps() {
        let said = "Please resume #810, restart the dark sidebar, and requeue steps 2 to 4";
        assert!(quoted_ask("“resume #810”", said, "810", "x").is_ok());
        assert!(quoted_ask("“restart the dark sidebar”", said, "811", "Dark sidebar for the Desk").is_ok());
        assert!(quoted_ask("“requeue steps 2 to 4”", said, "812", "Step 3: Move the list").is_ok());
        assert!(quoted_ask("“requeue steps 2 to 4”", said, "813", "Step 5: Clean up").is_err());
        assert!(quoted_ask("“resume #810”", said, "811", "Something else").is_err());
    }

    #[test]
    fn a_quote_not_in_the_message_is_refused_with_what_was_read() {
        let e = quoted_ask("“finish all of them”", "how is the Desk doing?", "41", "Step 1").unwrap_err();
        assert!(e.contains("isn't in their message") && e.contains("how is the Desk doing?"), "{e}");
    }

    #[test]
    fn quotes_are_checked_against_the_message() {
        use super::{real_quotes, unnegated};
        let said = "Yes, push it. It's not risky";
        assert_eq!(real_quotes("they said “yes, push it”", said), Ok(vec!["yes, push it".to_string()]));
        assert_eq!(real_quotes("no quote here", said), Ok(vec![]));
        assert!(real_quotes("“yes push it” and “release it”", said).unwrap_err().contains("“release it” isn't in their message"));
        let no = &["not", "don't", "wait"];
        assert!(unnegated("push it", said, no));
        assert!(!unnegated("risky", "it's not risky", no));
        assert!(!unnegated("push it", "don't push it", no));
    }

    #[test]
    fn a_message_about_something_else_is_refused() {
        let said = "the sidebar looks too dark, all of it";
        let e = quoted_ask("“the sidebar looks too dark, all of it”", said, "41", "Step 1").unwrap_err();
        assert!(e.contains("doesn't ask for parked work back"), "{e}");
        let e = quoted_ask("why: they want it", said, "41", "Step 1").unwrap_err();
        assert!(e.contains("no words of theirs quoted") && e.contains("the sidebar looks too dark"), "{e}");
    }
}
