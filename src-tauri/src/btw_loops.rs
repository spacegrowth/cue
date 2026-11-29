//! A loop's reviewer, asked as `btw` asks: inside `btw` for its waiting and reading of the answer.

use super::{asked_for, reply_full, Answer};
use std::process::{Command, Stdio};

/// A loop's reviewer (hub/loops/loop_review.rs): a fresh Claude Code in the loop's folder, with `model` (None: Claude
/// Code's own), read-only tools (it may open files to check a finding, never change one), no hooks, nothing saved,
/// and its own system prompt. The answer and what it cost.
pub fn ask_reviewer(cwd: &std::path::Path, model: Option<&str>, prompt: &str) -> Result<Answer, String> {
    let safe = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.[]".contains(c));
    let model = model.filter(|m| safe(m)).map(|m| format!(" --model '{m}'")).unwrap_or_default();
    let line = format!(
        r#"exec claude -p --no-session-persistence --tools "Read,Grep,Glob" --settings '{{"disableAllHooks":true}}' --system-prompt "You review a change another agent made, with fresh eyes. You never edit files. Answer with only JSON." --output-format json{model}"#
    );
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
    let child = Command::new(shell).args(["-lic", &line]).current_dir(cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("couldn't start Claude Code: {e}"))?;
    reply_full(&asked_for(child, prompt, REVIEW_SECS)?)
}

/// The longest a loop's reviewer may take.
const REVIEW_SECS: u64 = 900;
