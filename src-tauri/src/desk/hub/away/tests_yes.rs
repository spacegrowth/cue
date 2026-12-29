//! Your yes to a test run the Desk's Tests setting stopped (#1568), as your yes to a push, release or delete is
//! (yes_by_lead.rs, #1552). Cue refuses a holder's test run its Desk rules out (hub/guard.rs `tests_guard`,
//! desk/test_runs.rs) and keeps the run it refused on the item. When you tell the lead "allow the soak" and the lead
//! passes it on to that item (a NOTE or ANSWER naming it), that one run goes ahead once, the next time its holder
//! starts it; the Tests setting itself stays as it is. Only on your own words: the lead's turn must answer a message
//! of yours that says yes to it.

use crate::desk::hub::core::desk::Effects;
use crate::desk::hub::prelude::*;
use crate::desk::hub::turn::route::{decide, By};

/// Words that speak of a test run, beyond the words of the run itself.
const TEST_WORDS: &[&str] = &["test", "tests", "testing", "suite", "suites", "soak", "run", "runs"];

/// Words that ask for a test run, as your yes to it (#2080): "yes run the tests", "let it run the soak".
const RUN: &[&str] = &["run", "rerun", "let", "start"];

/// Words of a command too common to name it by ("cd src-tauri && cargo test" isn't named by "cd").
const PLAIN: &[&str] = &["cd", "sh", "bash", "zsh", "npx", "npm", "the", "and", "src", "tauri"];

/// Whether your words `said`, passed on by the lead in `passed`, say yes to stopped run `command`: a plain yes ("ok",
/// "allow it"), or a yes that names a test run or a word of the command ("allow the soak"). A yes that names only other
/// steps ("yes, push it") doesn't. Your quotes in `passed` must be in `said`, as for any other step.
pub(crate) fn says_yes_to(said: &str, passed: &str, command: &str) -> bool {
    use super::yes_words::whole_clauses;
    use crate::desk::unpark_said::quote::{real_quotes, unnegated};
    let allows = |s: &str| super::yes_words::allows_with(s, RUN);
    let Ok(quotes) = real_quotes(passed, said) else { return false };
    let yes = if allows(said).is_some() { Some(said.to_string()) } else { quotes.into_iter().find(|q| unnegated(q, said, super::yes_by_lead::NO) && whole_clauses(q, said) && allows(q).is_some()) };
    let Some(yes) = yes else { return false };
    let words = crate::desk::unpark_said::words(&yes);
    let named = |w: &String| TEST_WORDS.contains(&w.as_str()) || crate::desk::unpark_said::words(command).iter().any(|c| c == w && c.len() >= 3 && !PLAIN.contains(&c.as_str()));
    let plain = allows(&yes).is_some_and(|k| k.len() == super::yes_by_lead::NAMED.len());
    plain || words.iter().any(named)
}

/// Holder's test run `command` on item `id` stopped by its Desk's Tests setting: let through once when your yes was
/// passed on for it (None: it runs), else kept as the item's stopped run and `why` returned, saying how to ask.
pub(crate) fn stopped_or_allowed(st: &mut Store, id: &str, command: &str, why: String) -> Option<String> {
    if st.desk.run.tests_yes.get(id).is_some_and(|c| c.trim() == command.trim()) {
        st.desk.run.tests_yes.remove(id);
        st.desk.run.tests_stopped.remove(id);
        return None;
    }
    st.desk.run.tests_stopped.insert(id.to_string(), command.to_string());
    Some(format!("{why} If this run is needed, tell the Desk's lead why (TO LEAD:); the user's yes, passed on to #{id}, lets it run once."))
}

/// The lead passed your message on to item `id` (`passed`, its words): the test run its holder was stopped from runs
/// once when your words say yes to it, a step on the item quoting you. Whether it did.
#[allow(clippy::too_many_arguments)]
pub(crate) fn on_your_word(st: &mut Store, project: &str, by: &By, id: &str, passed: &str, now: u64, fx: &mut Effects) -> bool {
    let Some(command) = st.desk.run.tests_stopped.get(id).cloned() else { return false };
    let Some(said) = crate::desk::hub::stall::unstick::yours_answered(st, by.sid) else { return false };
    if !says_yes_to(&said, passed, &command) {
        return false;
    }
    st.desk.run.tests_stopped.remove(id);
    st.desk.run.tests_yes.insert(id.to_string(), command.clone());
    let q = crate::desk::hub::stall::unstick::quoted;
    let what = format!("#{id} may run {} once on your word, the Tests setting unchanged: {}", q(&command), q(&said));
    decide(st, project, Some(id.to_string()), by.name, by.sid, &what, "", now, fx);
    if let Some(d) = st.desk.decisions.last_mut() {
        d.undo = "none".into();
        d.act = "allow".into();
    }
    fx.items.push(id.to_string());
    true
}

#[cfg(test)]
mod tests {
    use super::says_yes_to;

    const SOAK: &str = "tests/run.sh soak";

    #[test]
    fn your_yes_to_a_stopped_run() {
        assert!(says_yes_to("allow the soak", "they allow the soak", SOAK));
        assert!(says_yes_to("ok", "go ahead", SOAK), "a plain yes");
        assert!(says_yes_to("yes run the tests", "", SOAK));
        assert!(says_yes_to("yes, let it run tests/run.sh soak", "", SOAK));
        assert!(!says_yes_to("yes push it", "", SOAK), "a yes to another step only");
        assert!(!says_yes_to("don't run the soak", "", SOAK));
        assert!(!says_yes_to("how is the soak doing?", "", SOAK), "no yes in it");
        assert!(!says_yes_to("allow the soak", "they said “run everything”", SOAK), "a quote not in the message");
    }
}
