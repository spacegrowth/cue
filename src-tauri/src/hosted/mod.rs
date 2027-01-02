//! Sessions Cue hosts: Claude Code started by Cue itself, with no terminal, talking to Cue directly
//! (docs/dev/cue-hosted-sessions.md). Claude runs in its headless mode, JSON lines in and out: Cue writes your
//! messages, answers and interrupts to its input, and reads everything it does from its output. Every
//! permission, question, sandbox network request and MCP server's request for input arrives here as a
//! request, so none of them can end up as a prompt in a terminal Cue has to type into.
//!
//! - `wire`: the lines themselves, in and out. All the protocol's spelling lives there.
//! - `translate`: those lines as the few things Cue cares about (`HostedEvent`).
//! - `launch`: how a session is started or resumed.
//! - `session`: one running Claude: its process, its input, the requests waiting for an answer.
//! - `running`: the sessions running now, by id, behind the `Hosted` port the hub uses (hub/ports.rs), as Cue's
//!   own children.
//! - `driver`: a session's lines made sense of, wherever it runs.
//! - `host_link`, `hosts`: the sessions run by cue-host (host/), which keeps them running across Cue restarts:
//!   what the hub uses, with `running` for when the host can't be reached.
//!
//! None of this knows about the hub, the store or the window: a session reports through the function it was
//! started with, and that's all whoever starts it needs.

mod agent_check;
mod agent_retry;
pub(crate) mod claude_mcp;
mod codex;
mod codex_hooks;
pub(crate) mod codex_mcp;
pub mod codex_models;
pub(crate) mod codex_once;
mod conn;
mod connectors;
mod driver;
mod host_key;
mod host_link;
pub(crate) use host_link::may_still_run;
mod hosts;
mod launch;
mod live_blocks;
mod machine_host;
mod older_builds;
mod on_machines;
mod remote;
mod pi;
pub mod pi_models;
mod protocol;
mod running;
mod session;
mod tails;
mod translate;
mod last_seen;
mod up;
mod wire;

#[cfg(test)]
mod claude_tests;
#[cfg(test)]
mod codex_tests;
#[cfg(test)]
mod codex_cue_tests;
#[cfg(test)]
mod compat_tests;
#[cfg(test)]
mod mcp_compat_tests;
#[cfg(test)]
mod control_tests;
#[cfg(test)]
mod hosts_tests;
#[cfg(test)]
mod no_answer_tests;
#[cfg(test)]
mod slow_link_tests;
#[cfg(test)]
mod older_drop_tests;
#[cfg(test)]
mod machine_tests;
#[cfg(test)]
mod pi_tests;
#[cfg(test)]
mod agent_retry_tests;
#[cfg(test)]
mod replay_tests;
#[cfg(test)]
mod session_tests;
#[cfg(test)]
mod translate_tests;
#[cfg(test)]
mod up_tests;

/// Tests: what Claude's recorded lines (a fixture's) say to Cue, line by line, as one process read them.
#[cfg(test)]
pub(crate) fn fixture_events(lines: &str) -> Vec<Vec<HostedEvent>> {
    let mut t = translate::Translator::default();
    lines.lines().map(|l| t.step(&wire::parse(l))).collect()
}

/// Tests: Pi's protocol as a hosted Pi's session runs it (pi.rs), for the World tests: what a line Pi wrote says to
/// Cue (and what's written back at once), and the line Cue's answer to one of its dialogs writes back.
#[cfg(test)]
#[derive(Default)]
pub(crate) struct PiLines(pi::Pi);

#[cfg(test)]
impl PiLines {
    pub(crate) fn read(&mut self, line: &str) -> (Vec<HostedEvent>, Vec<String>) {
        protocol::Protocol::read(&mut self.0, line)
    }
    pub(crate) fn answer(&mut self, request_id: &str, a: &Answer) -> Result<Vec<String>, String> {
        protocol::Protocol::answer(&mut self.0, request_id, a)
    }
}

/// Tests: Cue forgets which machines have cue-host (a test machine's home there was made again).
#[cfg(test)]
pub(crate) fn forget_machine_hosts() {
    machine_host::forget_placed();
}

/// How long a request `body` of Cue's waits for its agent's answer.
#[cfg(test)]
pub(crate) fn wait_for(body: &Value) -> std::time::Duration {
    running::control_wait(body)
}

/// What Cue writes first to the agent `spec` starts, for the World tests to read.
#[cfg(test)]
pub(crate) fn opening_lines(spec: &Spec) -> Vec<String> {
    spec.agent.protocol(spec).opening()
}

pub use launch::{Agent, Program, Spec, Start};
/// A hosted launch's whole command line, for the World tests to read (testing/tests/parity_chat.rs).
#[cfg(test)]
pub(crate) use launch::for_host;
pub use hosts::Hosts;
pub use up::Up;
pub use running::{end_leftovers, Answers, Dropped, Hosted, Reattached, Report, Running, Started};
pub use live_blocks::window_named;
pub use tails::{link_down, tail_running, tail_start, tail_stop};
pub use session::Session;
pub use wire::cancel_queued;
pub use driver::unanswered;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Set in a hosted session's environment, so Cue's own hook (hook.rs), run by that session, stays out of the
/// way: Cue already hears everything from the session itself.
pub const HOSTED_ENV: &str = "CUE_HOSTED";

/// The session Cue started a hosted agent on, beside HOSTED_ENV: an agent started from a tool inside that session
/// inherits both, and the hook stays out of the way only for this very session (hook.rs `hosted_here`).
pub const HOSTED_SESSION_ENV: &str = "CUE_HOSTED_SESSION";

/// HOSTED_SESSION_ENV for a brand-new Codex (`codex-new:<the id Cue picked>`): Codex picks its own id, known only once
/// its `thread/start` answers, so the hook reads that id from a marker file (`codex_new_marker`) Cue writes (#1713).
pub const CODEX_NEW: &str = "codex-new:";

/// The marker for a brand-new Codex Cue started as `picked`: empty until Codex says its own id, then that id.
pub fn codex_new_marker(picked: &str) -> std::path::PathBuf {
    crate::server::cue_dir().join("hosted").join(format!("codex-new-{picked}"))
}

/// Written as Cue launches a brand-new Codex (`real` empty), then again with the id Codex picked, once known. The
/// waiting state is cleared then: from that point its hook is hosted only for that id. Written whole to a file beside
/// it and renamed into place, so a hook never reads it half-written (empty would mean any session is hosted).
pub fn mark_codex_new(picked: &str, real: &str) {
    let path = codex_new_marker(picked);
    let part = path.with_file_name(format!(".codex-new-{picked}.{}", std::process::id()));
    let wrote = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&part, real)).and_then(|_| std::fs::rename(&part, &path));
    if let Err(e) = wrote {
        let _ = std::fs::remove_file(&part);
        eprintln!("cue: a new Codex's marker wasn't written, so its hook may take it for a terminal session: {e}");
    }
}

/// A brand-new Codex's marker taken away: its start failed (`picked`, the id Cue picked).
pub fn unmark_codex_new(picked: &str) {
    let _ = std::fs::remove_file(codex_new_marker(picked));
}

/// The markers that name `real` (a Codex session that ended, or whose process went) taken away.
pub fn forget_codex_new(real: &str) {
    for (path, named) in codex_new_markers() {
        if named == real {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// As Cue starts: the markers an earlier Cue left (last written before `before`, this Cue's start) taken away, but
/// those of the Codexes still running under cue-host (`running`, their own ids), whose hooks still read them. One
/// written since (a Codex this Cue started meanwhile: the pickup runs on its own thread) is never touched.
pub fn clear_codex_new_markers(running: &[String], before: std::time::SystemTime) {
    for (path, named) in codex_new_markers() {
        let earlier = std::fs::metadata(&path).and_then(|m| m.modified()).is_ok_and(|t| t < before);
        if earlier && (named.is_empty() || !running.contains(&named)) {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Every marker there is, with the id it holds (empty: not told yet).
fn codex_new_markers() -> Vec<(std::path::PathBuf, String)> {
    let Ok(dir) = std::fs::read_dir(crate::server::cue_dir().join("hosted")) else { return vec![] };
    dir.flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("codex-new-"))
        .map(|e| (e.path(), std::fs::read_to_string(e.path()).unwrap_or_default().trim().to_string()))
        .collect()
}

/// Which session a hook's HOSTED_SESSION_ENV says Cue started (hook.rs `hosted_here`).
#[derive(Clone, Debug, PartialEq)]
pub enum Named {
    /// Any: none named (an older Cue), or a brand-new Codex whose marker waits for its id (no agent inside it yet).
    Any,
    /// This session.
    Id(String),
    /// A brand-new Codex with no marker on this Mac (its marker gone, or a hook on another machine reading for itself):
    /// only its process can tell (its parent is Cue or cue-host). A machine's hook events are read on this Mac,
    /// where its marker is (machines/hooks/events.rs).
    ByProcess,
}

/// What the hook's HOSTED_SESSION_ENV `named` stands for: itself, or for a brand-new Codex the id its marker holds
/// (`marker`: its text, None when there's none).
pub fn named_session(named: Option<String>, marker: impl Fn(&str) -> Option<String>) -> Named {
    let Some(named) = named.filter(|n| !n.is_empty()) else { return Named::Any };
    match named.strip_prefix(CODEX_NEW) {
        Some(picked) => match marker(picked).map(|m| m.trim().to_string()) {
            None => Named::ByProcess,
            Some(m) if m.is_empty() => Named::Any,
            Some(m) => Named::Id(m),
        },
        None => Named::Id(named),
    }
}

/// Cue's Pi extension (pi/cue.ts) a hosted Pi on this Mac loads (launch.rs): the app bundle's copy, else, in a
/// development build, this checkout's (as `cue connect pi` finds it, lib.rs).
pub fn pi_extension() -> std::path::PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    let bundled = exe.parent().map(|d| d.join("../Resources/pi/cue.ts")).filter(|p| p.exists());
    #[cfg(debug_assertions)]
    let ext = bundled.unwrap_or_else(|| std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../pi/cue.ts")));
    #[cfg(not(debug_assertions))]
    let ext = bundled.unwrap_or_else(|| exe.with_file_name("pi/cue.ts"));
    ext
}

/// What a hosted session tells Cue.
#[derive(Clone, Debug, PartialEq)]
pub enum HostedEvent {
    /// Claude is up, with what it runs with. Once per session, however many turns repeat it.
    Started { session_id: String, model: String, slash_commands: Vec<String>, terminal_only: Vec<String> },
    /// Its process is up (#2162): it has answered Cue for the first time, its start hooks done. Once per process.
    Up,
    /// A turn began: Claude read a message while idle (a message of yours, or a background task's that
    /// finished). It says so at once; it repeats your message back (`Taken`) only with its first words.
    TurnStarted,
    /// A message of yours Claude has now taken: at once when it's idle, at its next step when it's busy.
    Taken { text: String },
    /// A message of yours is now wholly in its agent's input (cue-host says so once the last byte is in, #1345): it
    /// reads it when it next reads its input. Not yet read: that's `Taken`.
    Delivered { text: String },
    /// A message of yours held while the connection to its host was down is with that host now (#1346): in the
    /// session's inbox there, on its way into the session.
    Received { text: String },
    /// cue-host says a line to its agent's input isn't all in after half a second: the agent isn't reading its input
    /// (#1361). The line isn't named: it's the oldest message of yours on its way. `Delivered` says when it went in.
    NotReading,
    /// Input submitted by another Codex client, identified by a client ID Cue did not supply.
    ExternalInput { text: String },
    /// A message of yours it turned down, and why (Pi with no key for its model, say): it won't read it.
    NotTaken { text: String, why: String },
    /// What it's writing just now, as it begins it: its words and tool calls come only once they're whole.
    Live(Live),
    /// Its context window in tokens, as Claude itself said it (0: it's on another model now, and hasn't said yet).
    Window { tokens: u64 },
    /// Its words. `agent`: the tool call that started the agent saying them; None for the session itself.
    Said { text: String, agent: Option<String> },
    /// A tool it called (`id` pairs it with its result).
    ToolCall { id: String, name: String, input: Value, agent: Option<String> },
    /// A tool call's result.
    ToolResult { id: String, output: Value, failed: bool, agent: Option<String> },
    /// A background agent or task started, moved on or finished: Claude's own event, kept whole.
    Task { what: String, detail: Value },
    /// It's summarizing the conversation (`/compact`, or its context filled up); `done`: finished.
    Compacting { done: bool },
    /// Its compacting ended without a summary (a `compact_result` other than "success"): the Desk hands it off.
    CompactFailed,
    /// Its compacting was stopped before it wrote its summary (Stop, during Codex's Compact): nothing was compacted,
    /// and nothing failed either (no hand-off).
    CompactStopped,
    /// It ran one of its own commands (`/compact`) between turns, saying nothing: no turn and no reply (#1389). A
    /// command you sent as a message is settled by it.
    CommandRan { text: String },
    /// The plan's usage, as the status line reports it (`five_hour` / `seven_day`, each with
    /// `used_percentage` and `resets_at` in seconds): a hosted session has no status line to say it.
    Rates(Value),
    /// Its own name for the conversation is now `name` (Codex's `thread/name/updated`: given in Cue, or in another of
    /// its apps), which Cue shows as it follows a /name typed into Pi.
    Named { name: String },
    /// What you'd likely type next (Claude's prompt suggestion), after a turn with an obvious next step.
    Suggested { text: String },
    /// It needs an answer from you before it goes on (`Session::answer`).
    Ask(Ask),
    /// Its reply is an API error Claude made up for it (`error`: "rate_limit", "billing_error", …), saying `text`
    /// ("You've hit your limit · resets 3pm (…)"). Its turn ends right after, on that error.
    ApiError { error: String, text: String },
    /// Its request to the API failed and Claude tries again (its `api_retry` line, #2043): which try, and what failed.
    /// Its reply, when one gets through, or its turn's end says it's over.
    Retrying(crate::logs::usage::Retry),
    /// The turn's end that comes next is its host's record `record`: the same name each time it's read (#2073).
    Ending { record: String },
    /// A turn is over. `unprompted`: nothing of yours started it (a background task that finished did).
    TurnEnded { text: String, failed: bool, cost_usd: f64, unprompted: bool },
    /// A request of a kind this code doesn't know, refused at once so the session isn't left waiting on it.
    Refused { request_id: String, subtype: String },
    /// Claude is gone. `during_turn`: it was in the middle of one. `last_words`: the end of what it said on
    /// its error output, for saying why.
    Exited { code: Option<i32>, during_turn: bool, last_words: String },
}

/// What a session is writing just now, from its live stream.
#[derive(Clone, Debug, PartialEq)]
pub enum Live {
    Thinking,
    /// Words of its reply.
    Reply,
    /// A tool call: which tool, and the file it names once it has ("" until then).
    Tool { name: String, file: String },
    /// More of the same.
    More,
    /// Its reply is whole; its turn's end comes next.
    Done,
}

/// A picture sent with a message, for an agent that takes pictures in its messages (Pi, Codex): its type and its bytes in
/// base64. Read on this Mac from the upload, so it goes the same way to a session on a machine.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub mime: String,
    pub data: String,
}

impl Image {
    /// The uploads that are pictures, read: one that can't be read is left out (its path is still in the message).
    pub fn of(saved: &[crate::uploads::Saved]) -> Vec<Image> {
        use base64::Engine;
        saved.iter().filter(|s| s.mime.starts_with("image/")).filter_map(|s| {
            let bytes = std::fs::read(&s.path).ok()?;
            Some(Image { mime: s.mime.clone(), data: base64::engine::general_purpose::STANDARD.encode(bytes) })
        }).collect()
    }
}

/// One request waiting for your answer.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    /// What the answer goes back with.
    pub request_id: String,
    pub kind: AskKind,
    /// The tool it wants to use; for `Input`, empty.
    pub tool_name: String,
    /// The tool call's input: a question's questions, a network request's `host`.
    pub input: Value,
    /// Claude's own "always allow" choices, as the hook gets them.
    pub suggestions: Value,
    /// The agent inside the session that asks; empty for the session itself.
    pub agent_id: String,
    pub tool_use_id: String,
    /// For `Input`: the MCP server asking, what it says, and the form it wants filled in (a JSON schema).
    pub server: String,
    pub message: String,
    pub form: Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AskKind {
    /// A tool it wants to use.
    Permission,
    /// AskUserQuestion: questions with choices.
    Question,
    /// A sandboxed command reaching a host on the network.
    Network,
    /// An MCP server asking you to fill in a form.
    Input,
    /// Ask me before (hub/guard.rs): a tool call checked before it runs (Pi's extension), its branch in `message`.
    /// Answered "pass" at once when its project's Desk doesn't ask first about it.
    Guard,
}

/// Your answer to an `Ask`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Answer {
    /// To a permission, a question or a network request: Cue's decision, as the hook answers it.
    Decision(crate::model::Decision),
    /// To an MCP server's form: what you filled in, or that you declined or dismissed it.
    Input { action: InputAction, content: Value },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InputAction {
    Accept,
    Decline,
    Cancel,
}
