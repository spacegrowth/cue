//! Machines without Pi (#1700). A Pi item whose session couldn't start on a machine because Pi isn't installed there
//! ("pi: command not found") marks that machine as without Pi: only Pi items skip it, going to the next place their
//! Desk allows or waiting for one, and the lead hears why and how to install it. Claude items still start there; the
//! machine's own health (health.rs: disk, answer, a failed start) isn't touched, as a missing Pi says nothing about it.
//! A machine is taken as having Pi again once a Pi session starts there, once Machines finds it there, or after
//! `RETRY`, when the next Pi item may try it.

use crate::desk::hub::prelude::*;
use crate::desk::DeskItem;

/// How long a machine found without Pi is skipped for Pi items before one may try it again.
pub(crate) const RETRY: u64 = 10 * 60 * 1000;

/// Whether item `it`'s new session is Pi: its route's `agent: pi`, or, with none, a Pi lead's (as it starts,
/// desk/hub/lead/run.rs `new_start_session`).
pub(crate) fn is_pi(st: &Store, it: &DeskItem) -> bool {
    match it.agent.as_str() {
        "pi" => true,
        "" => st.desk.lead.get(&it.project).is_some_and(|l| st.sessions.origin(&l.sid).map(|o| o.harness).unwrap_or_else(|| l.harness.clone()) == "pi"),
        _ => false,
    }
}

/// Whether a failed start's error `e` says Pi isn't there: "zsh: command not found: pi", "bash: pi: command not
/// found", "sh: 1: pi: not found".
pub(crate) fn says_missing(e: &str) -> bool {
    let e = e.to_lowercase();
    let word_end = |rest: &str| rest.chars().next().is_none_or(|c| !(c.is_alphanumeric() || c == '-' || c == '_' || c == '.'));
    // "pi: …" as its own word: at the start, or after a space ("bash: pi: …"), never the end of "pipx: …".
    let starts_word = |k: &str| e.match_indices(k).any(|(i, _)| i == 0 || e[..i].ends_with([' ', '\n']));
    e.match_indices("command not found: pi").any(|(i, m)| word_end(&e[i + m.len()..])) || starts_word("pi: command not found") || starts_word("pi: not found")
}

/// Whether `machine` ("" for this Mac) is taken as without Pi now.
pub(crate) fn lacks_pi(st: &Store, machine: &str, now: u64) -> bool {
    st.desk.run.no_pi.get(machine).is_some_and(|at| now.saturating_sub(*at) < RETRY)
}

/// What a Pi item is told of `machine`: Pi isn't there, and how to put it there.
pub(crate) fn words(machine: &str) -> String {
    let name = crate::desk::hub::landing::health::shown(machine);
    if machine.is_empty() {
        return format!("Pi isn't installed on {name}: install it from the Machines window (This Mac, then Install Pi)");
    }
    format!("Pi isn't installed on {name}: install it from the Machines window ({name}, then Install Pi)")
}

/// Why item `it` gets no new session on `machine` now, in words for its row and its lead: the machine takes no work
/// (health.rs), or it's a Pi item and Pi isn't there. None: it may start there.
pub(crate) fn off_for(st: &Store, it: &DeskItem, machine: &str) -> Option<String> {
    if let Some(o) = crate::desk::hub::landing::health::off(st, machine) {
        return Some(crate::desk::hub::landing::health::words(machine, o));
    }
    (is_pi(st, it) && lacks_pi(st, machine, now_ms())).then(|| words(machine))
}

/// Pi was found on `machine` (`has`), or found missing: as the Machines window's check saw it.
pub(crate) fn seen(st: &mut Store, machine: &str, has: bool, now: u64) {
    if has {
        st.desk.run.no_pi.remove(machine);
    } else if st.desk.run.no_pi.contains_key(machine) {
        st.desk.run.no_pi.insert(machine.to_string(), now);
    }
}

/// Item `id`'s Pi session couldn't start on `machine` (`e`, why). When Pi isn't there: the machine is marked as without
/// Pi, the item waits to start on another place its Desk allows (or for Pi there), and its lead hears why. Whether it
/// was that; otherwise the failed start is the machine's own (health.rs `started`). An item you or the lead sent to
/// that machine by name isn't moved: its start fails, saying why.
pub(crate) fn failed_start(st: &mut Store, s: &crate::desk::hub::core::desk::NewStart, machine: &str, e: &str, now: u64, fx: &mut crate::desk::hub::core::desk::Effects) -> bool {
    let Some(it) = st.desk.item(&s.id) else { return false };
    if !says_missing(e) || !is_pi(st, it) {
        return false;
    }
    let (id, title, named) = (it.id.clone(), it.title.clone(), it.start_on.is_some() || it.on_machine.is_some());
    st.desk.run.no_pi.insert(machine.to_string(), now);
    if named || !crate::desk::hub::lead::new_start::start_ready(st, s) {
        let why = words(machine);
        if crate::desk::hub::lead::new_start::start_ready(st, s) {
            crate::desk::hub::lead::new_start::start_failed(st, s, &why, now, fx);
        }
        return true;
    }
    crate::desk::hub::lead::new_start::room_wait(st, s, now, fx);
    let words = format!("#{id} ({title}) didn't start on {}: {}. Only Pi items skip it: it starts on another machine this Desk allows, or waits for Pi there; Claude items still start there.", crate::desk::hub::landing::health::shown(machine), words(machine));
    // A row of the kind an item kept off a machine that can't do it gets (#1021): true while it's still to start.
    crate::desk::hub::lead::feed::raise(st, &s.project, &s.id, crate::desk::feed::ChangeKind::Machine, words, &format!("fit:no_pi:{machine}:{now}"), now);
    true
}

#[cfg(test)]
mod tests {
    use super::says_missing;

    #[test]
    fn a_missing_pi_is_told_from_other_missing_programs() {
        assert!(says_missing("zsh: command not found: pi"));
        assert!(says_missing("bash: pi: command not found"));
        assert!(says_missing("sh: 1: pi: not found"));
        assert!(says_missing("pi: command not found"));
        assert!(!says_missing("zsh: command not found: pip"));
        assert!(!says_missing("bash: pipx: command not found"));
        assert!(!says_missing("zsh: command not found: claude"));
        assert!(!says_missing("ssh: connection reset"));
    }
}
