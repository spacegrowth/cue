//! Machines without Pi (#1700) or Codex (#1713). A Pi item whose session couldn't start on a machine because Pi isn't
//! installed there ("pi: command not found", or Cue's own check: "Pi isn't installed on box") marks that machine as
//! without Pi: only Pi items skip it, going to the next place their Desk allows or waiting for one, and the lead hears
//! why and how to install it. A Codex item the same, for Codex. Claude items still start there; the machine's own
//! health (health.rs: disk, answer, a failed start) isn't touched, as a missing agent says nothing about it.
//! A machine is taken as having the agent again once a session of it starts there, once the Machines window's check
//! finds it there (Pi or Codex: `seen`), or after `RETRY`, when the next such item may try it.

use crate::desk::hub::prelude::*;
use crate::desk::DeskItem;
use crate::hosted::Agent;
use std::collections::HashMap;

/// How long a machine found without an agent is skipped for that agent's items before one may try it again.
pub(crate) const RETRY: u64 = 10 * 60 * 1000;

/// The agent item `it`'s new session is when it isn't Claude Code: its route's `agent:`, or, with none, its lead's
/// (as it starts, desk/hub/lead/run.rs `new_start_session`). None: Claude Code.
pub(crate) fn agent_of(st: &Store, it: &DeskItem) -> Option<Agent> {
    let harness = match it.agent.as_str() {
        "" => st.desk.lead.get(&it.project).map(|l| st.sessions.origin(&l.sid).map(|o| o.harness).unwrap_or_else(|| l.harness.clone()))?,
        a => a.to_string(),
    };
    Agent::named(&harness).filter(|a| *a != Agent::Claude)
}

/// The machines `agent` was found missing on, and when.
fn missing(run: &crate::desk::state::DeskRun, agent: Agent) -> Option<&HashMap<String, u64>> {
    match agent {
        Agent::Pi => Some(&run.no_pi),
        Agent::Codex => Some(&run.no_codex),
        Agent::Claude => None,
    }
}

fn missing_mut(run: &mut crate::desk::state::DeskRun, agent: Agent) -> Option<&mut HashMap<String, u64>> {
    match agent {
        Agent::Pi => Some(&mut run.no_pi),
        Agent::Codex => Some(&mut run.no_codex),
        Agent::Claude => None,
    }
}

/// Whether a failed start's error `e` says `agent` isn't there: Cue's own check ("Codex isn't installed on box: …",
/// hosted/agent_check.rs), or a shell's: "zsh: command not found: pi", "bash: pi: command not found", "sh: 1: pi: not
/// found".
pub(crate) fn says_missing(e: &str, agent: Agent) -> bool {
    if e.starts_with(&format!("{} isn't installed on ", agent.name())) {
        return true;
    }
    let p = agent.program();
    let e = e.to_lowercase();
    let word_end = |rest: &str| rest.chars().next().is_none_or(|c| !(c.is_alphanumeric() || c == '-' || c == '_' || c == '.'));
    // "pi: …" as its own word: at the start, or after a space ("bash: pi: …"), never the end of "pipx: …".
    let starts_word = |k: &str| e.match_indices(k).any(|(i, _)| i == 0 || e[..i].ends_with([' ', '\n']));
    e.match_indices(&format!("command not found: {p}")).any(|(i, m)| word_end(&e[i + m.len()..])) || starts_word(&format!("{p}: command not found")) || starts_word(&format!("{p}: not found"))
}

/// Whether `machine` ("" for this Mac) is taken as without `agent` now.
pub(crate) fn lacks(st: &Store, agent: Agent, machine: &str, now: u64) -> bool {
    missing(&st.desk.run, agent).and_then(|m| m.get(machine)).is_some_and(|at| now.saturating_sub(*at) < RETRY)
}

/// What an item of `agent` is told of `machine`: the agent isn't there, and how to put it there.
pub(crate) fn words(machine: &str, agent: Agent) -> String {
    let (name, a) = (crate::desk::hub::landing::health::shown(machine), agent.name());
    let page = if machine.is_empty() { "This Mac".to_string() } else { name.clone() };
    format!("{a} isn't installed on {name}: install it from the Machines window ({page}, then Install {a})")
}

/// Why item `it` gets no new session on `machine` now, in words for its row and its lead: the machine takes no work
/// (health.rs), or it's a Pi or Codex item and that agent isn't there. None: it may start there.
pub(crate) fn off_for(st: &Store, it: &DeskItem, machine: &str) -> Option<String> {
    if let Some(o) = crate::desk::hub::landing::health::off(st, machine) {
        return Some(crate::desk::hub::landing::health::words(machine, o));
    }
    agent_of(st, it).filter(|a| lacks(st, *a, machine, now_ms())).map(|a| words(machine, a))
}

/// `agent` (Pi or Codex) was found on `machine` (`has`), or found missing: as the Machines window's check saw it.
pub(crate) fn seen(st: &mut Store, machine: &str, agent: Agent, has: bool, now: u64) {
    let Some(m) = missing_mut(&mut st.desk.run, agent) else { return };
    if has {
        m.remove(machine);
    } else if m.contains_key(machine) {
        m.insert(machine.to_string(), now);
    }
}

/// An item of `agent` started on `machine`: the agent is there.
pub(crate) fn started(st: &mut Store, agent: Option<Agent>, machine: &str) {
    if let Some(m) = agent.and_then(|a| missing_mut(&mut st.desk.run, a)) {
        m.remove(machine);
    }
}

/// Item `id`'s Pi or Codex session couldn't start on `machine` (`e`, why). When that agent isn't there: the machine is
/// marked as without it, the item waits to start on another place its Desk allows (or for the agent there), and its
/// lead hears why. Whether it was that; otherwise the failed start is the machine's own (health.rs `started`). An item
/// you or the lead sent to that machine by name isn't moved: its start fails, saying why.
pub(crate) fn failed_start(st: &mut Store, s: &crate::desk::hub::core::desk::NewStart, machine: &str, e: &str, now: u64, fx: &mut crate::desk::hub::core::desk::Effects) -> bool {
    let Some(it) = st.desk.item(&s.id) else { return false };
    let Some(agent) = agent_of(st, it).filter(|a| says_missing(e, *a)) else { return false };
    let (id, title, named) = (it.id.clone(), it.title.clone(), it.start_on.is_some() || it.on_machine.is_some());
    if let Some(m) = missing_mut(&mut st.desk.run, agent) {
        m.insert(machine.to_string(), now);
    }
    if named || !crate::desk::hub::lead::new_start::start_ready(st, s) {
        let why = words(machine, agent);
        if crate::desk::hub::lead::new_start::start_ready(st, s) {
            crate::desk::hub::lead::new_start::start_failed(st, s, &why, now, fx);
        }
        return true;
    }
    crate::desk::hub::lead::new_start::room_wait(st, s, now, fx);
    let a = agent.name();
    let words = format!("#{id} ({title}) didn't start on {}: {}. Only {a} items skip it: it starts on another machine this Desk allows, or waits for {a} there; Claude items still start there.", crate::desk::hub::landing::health::shown(machine), words(machine, agent));
    // A row of the kind an item kept off a machine that can't do it gets (#1021): true while it's still to start.
    let key = format!("fit:no_{}:{machine}:{now}", agent.program());
    crate::desk::hub::lead::feed::raise(st, &s.project, &s.id, crate::desk::feed::ChangeKind::Machine, words, &key, now);
    true
}

#[cfg(test)]
mod tests {
    use super::says_missing;
    use crate::hosted::Agent;

    #[test]
    fn a_missing_pi_is_told_from_other_missing_programs() {
        assert!(says_missing("zsh: command not found: pi", Agent::Pi));
        assert!(says_missing("bash: pi: command not found", Agent::Pi));
        assert!(says_missing("sh: 1: pi: not found", Agent::Pi));
        assert!(says_missing("pi: command not found", Agent::Pi));
        assert!(!says_missing("zsh: command not found: pip", Agent::Pi));
        assert!(!says_missing("bash: pipx: command not found", Agent::Pi));
        assert!(!says_missing("zsh: command not found: claude", Agent::Pi));
        assert!(!says_missing("ssh: connection reset", Agent::Pi));
    }

    #[test]
    fn a_missing_codex_is_told_by_cues_check_or_the_shell() {
        assert!(says_missing("Codex isn't installed on box: Cue looks for `codex` on the PATH your login shell sets there. Install it there, then start again", Agent::Codex));
        assert!(says_missing("zsh: command not found: codex", Agent::Codex));
        assert!(says_missing("Pi isn't installed on box: …", Agent::Pi));
        assert!(!says_missing("Pi isn't installed on box: …", Agent::Codex), "another agent's missing");
        assert!(!says_missing("Codex on box (codex-cli 0.1.0) is too old to run a session in Cue", Agent::Codex), "an old Codex is there");
        assert!(!says_missing("zsh: command not found: codexx", Agent::Codex));
    }

    #[test]
    fn machines_finding_codex_there_lets_codex_items_go_there_again() {
        use super::{lacks, seen};
        let mut st = crate::desk::hub::prelude::Store::default();
        st.desk.run.no_codex.insert("box".into(), 1_000);
        st.desk.run.no_pi.insert("box".into(), 1_000);
        // Found missing again: still skipped, from the time it was seen.
        seen(&mut st, "box", Agent::Codex, false, 2_000);
        assert_eq!(st.desk.run.no_codex.get("box"), Some(&2_000));
        // Found there: Codex items go there again; Pi's mark is Pi's own.
        seen(&mut st, "box", Agent::Codex, true, 3_000);
        assert!(!lacks(&st, Agent::Codex, "box", 3_000));
        assert!(lacks(&st, Agent::Pi, "box", 3_000), "finding Codex says nothing of Pi");
        // A machine never marked isn't marked by a check that finds it missing.
        seen(&mut st, "other", Agent::Codex, false, 3_000);
        assert!(!st.desk.run.no_codex.contains_key("other"));
    }
}
