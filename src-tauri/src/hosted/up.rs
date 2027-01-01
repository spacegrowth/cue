//! Whether an agent is up yet (#2162, docs/reviews/session-not-reading.md). Claude Code runs every SessionStart hook
//! (yours, the project's, a plugin's) before it reads its input: until they're all done it answers nothing, Cue's setup
//! request (`initialize`, its first line) neither, and then answers everything at once (measured on 2.1.358). So a
//! process that has answered nothing since it started is still starting, however long that takes, and its silence says
//! nothing about whether it reads its input. Read off its own lines, so a Cue that starts again reads it back from the
//! host's log like the rest (driver.rs `catch_up`).

use super::wire::Inbound;
use serde_json::Value;
use std::collections::HashSet;

/// How far an agent's process is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Up {
    /// It doesn't say (Codex, Pi, a process of no host).
    #[default]
    Unknown,
    /// It has answered nothing yet; `hook`: a start hook of it is running.
    Starting { hook: bool },
    /// It has answered, or begun a turn.
    Up,
}

/// A Claude Code process, as its lines so far say it.
#[derive(Default)]
pub(super) struct Started {
    up: bool,
    /// Its start hooks under way, by their ids.
    hooks: HashSet<String>,
}

impl Started {
    /// One of its lines: whether it says, for the first time, that it's up.
    pub(super) fn read(&mut self, line: &Inbound) -> bool {
        match line {
            Inbound::System(v) => {
                let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default();
                if text("hook_event") == "SessionStart" {
                    match text("subtype") {
                        "hook_started" => drop(self.hooks.insert(text("hook_id").to_string())),
                        "hook_response" => drop(self.hooks.remove(text("hook_id"))),
                        _ => {}
                    }
                }
                false
            }
            Inbound::Text(_) | Inbound::Other(_) => false,
            _ => !std::mem::replace(&mut self.up, true),
        }
    }

    pub(super) fn now(&self) -> Up {
        if self.up {
            return Up::Up;
        }
        Up::Starting { hook: !self.hooks.is_empty() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hosted::wire::parse;

    fn hook(subtype: &str, id: &str) -> Inbound {
        parse(&format!(r#"{{"type":"system","subtype":"{subtype}","hook_id":"{id}","hook_name":"SessionStart:startup","hook_event":"SessionStart"}}"#))
    }

    /// The lines Claude Code 2.1.358 prints around two start hooks, one slow.
    #[test]
    fn it_is_starting_until_its_first_answer_and_says_while_a_start_hook_runs() {
        let mut s = Started::default();
        assert_eq!(s.now(), Up::Starting { hook: false });
        assert!(!s.read(&hook("hook_started", "a")) && !s.read(&hook("hook_started", "b")) && !s.read(&hook("hook_response", "a")));
        assert_eq!(s.now(), Up::Starting { hook: true });
        assert!(!s.read(&hook("hook_response", "b")));
        assert_eq!(s.now(), Up::Starting { hook: false }, "done with them, and no answer yet");
        assert!(s.read(&parse(r#"{"type":"control_response","response":{"subtype":"success","request_id":"cue-1","response":{}}}"#)));
        assert_eq!(s.now(), Up::Up);
        // Once. A hook of a later moment (/clear runs them again) isn't a start.
        assert!(!s.read(&hook("hook_started", "c")));
        assert_eq!(s.now(), Up::Up);
    }

    /// The host's log is cut at its cap: one picked up past its first answer is up by its next line.
    #[test]
    fn a_turn_says_it_is_up_too() {
        let mut s = Started::default();
        assert!(s.read(&parse(r#"{"type":"system","subtype":"init","session_id":"s"}"#)));
        assert_eq!(s.now(), Up::Up);
    }
}
