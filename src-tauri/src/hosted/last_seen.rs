//! What an agent's process was last seen doing (#2162): the last line it printed, by its type only, and when. Kept for
//! the log on this Mac (hub/not_reading.rs), which says it when a session goes quiet: once the process is closed,
//! nothing else tells. Never what a message or a reply says.

use std::sync::Mutex;

/// How much of its error output goes with it.
const ERRORS: usize = 300;

#[derive(Default)]
pub(super) struct LastSeen(Mutex<Option<(String, u64)>>);

impl LastSeen {
    pub(super) fn line(&self, line: &str) {
        *crate::locking::lock(&self.0, "hosted session: last seen") = Some((kind(line), crate::clock::now_ms()));
    }

    /// In words, with how far its process is and the end of its error output (`errors`).
    pub(super) fn said(&self, up: super::Up, errors: &str) -> String {
        let last = crate::locking::lock(&self.0, "hosted session: last seen").clone();
        let last = last.map_or("printed nothing since Cue has read it".to_string(), |(k, at)| format!("last printed {k}, {} s ago", crate::clock::now_ms().saturating_sub(at) / 1000));
        let errors: String = errors.trim().chars().rev().take(ERRORS).collect::<Vec<_>>().into_iter().rev().collect();
        let mut load = [0f64; 1];
        // SAFETY: getloadavg writes at most one value into `load`.
        let busy = if unsafe { libc::getloadavg(load.as_mut_ptr(), 1) } == 1 { format!("; this Mac's load {:.0}", load[0]) } else { String::new() };
        let errors = if errors.is_empty() { String::new() } else { format!("; on its error output: {errors}") };
        format!("{up:?}; {last}{busy}{errors}")
    }
}

/// A line's `type` and `subtype`, found without reading the rest of it (a reply streams many a second).
fn kind(line: &str) -> String {
    let field = |k: &str| line.split_once(&format!("\"{k}\":\"")).and_then(|(_, r)| r.split_once('"')).map(|(v, _)| v.chars().take(40).collect::<String>());
    match (field("type"), field("subtype")) {
        (Some(t), Some(s)) => format!("{t}/{s}"),
        (Some(t), None) => t,
        _ => "a line that isn't JSON".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hosted::Up;

    #[test]
    fn it_says_what_was_printed_last_by_its_type_and_never_its_words() {
        let l = LastSeen::default();
        assert!(l.said(Up::Starting { hook: false }, "").starts_with("Starting { hook: false }; printed nothing"));
        l.line(r#"{"type":"system","subtype":"hook_started","hook_id":"a"}"#);
        assert!(l.said(Up::Starting { hook: true }, "").contains("last printed system/hook_started, 0 s ago"));
        l.line(r#"{"type":"assistant","message":{"content":"my secret"}}"#);
        let said = l.said(Up::Up, "one\ncannot reach the sign-in");
        assert!(said.contains("last printed assistant") && !said.contains("secret") && said.ends_with("on its error output: one\ncannot reach the sign-in"), "{said}");
    }
}
