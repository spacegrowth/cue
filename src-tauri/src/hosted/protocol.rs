//! What a hosted agent's lines mean, one agent at a time (Claude Code's stream-json, Pi's RPC). The session
//! (session.rs) owns the process and moves lines; a `Protocol` turns its output into `HostedEvent`s and spells
//! what Cue writes to it. Pure: no process, no time, so each one is tested over lines its real agent wrote.

use super::{Answer, HostedEvent};

pub(super) trait Protocol: Send {
    /// What it's sent before anything of yours (a handshake, if it has one).
    fn opening(&mut self) -> Vec<String>;
    /// One line of its output: what it means for Cue, and any lines to write back at once (a request it
    /// can't answer, refused).
    fn read(&mut self, line: &str) -> (Vec<HostedEvent>, Vec<String>);
    /// Your message: taken at once when it's idle, at its next step when it's at work. Nothing yet when its
    /// conversation isn't open: it goes once it is.
    fn message(&mut self, text: &str) -> Vec<String>;
    /// A message with a model chosen by Cue, applied when the next turn starts.
    fn message_with_model(&mut self, text: &str, _model: &str) -> Vec<String> {
        self.message(text)
    }
    /// A message with pictures, for an agent that takes them in its messages; the rest get the text alone (its paths
    /// in it). On `model` when one was picked.
    fn message_with_images(&mut self, text: &str, _images: &[super::Image], model: Option<&str>) -> Vec<String> {
        match model {
            Some(m) => self.message_with_model(text, m),
            None => self.message(text),
        }
    }
    /// Your message under id `id`, for an agent that can take a queued one back by it (#2023: Claude Code's
    /// `cancel_async_message`). None: this agent can't, and gets it as `message`.
    fn message_marked(&mut self, _text: &str, _id: &str) -> Option<Vec<String>> {
        None
    }
    /// Your answer to its request `request_id` (an `Ask`'s). Err when nothing waits for one under that id.
    fn answer(&mut self, request_id: &str, a: &Answer) -> Result<Vec<String>, String>;
    /// Stop what it's doing.
    fn interrupt(&mut self) -> Vec<String>;
    /// Whether a turn is under way.
    fn in_turn(&self) -> bool;
    /// Its process is gone: nothing waits for an answer any more. The messages of yours it still held, never sent
    /// (said not taken: driver.rs `exited`).
    fn gone(&mut self) -> Vec<String>;
    /// A line Cue wrote to it, read back from the host's log (Cue started again and reads what it missed): what
    /// writing it changed here, as `message`, `answer`, `interrupt` and `opening` change it when they make it.
    /// Replaying the log (its lines through `read`, Cue's through this) leaves the protocol as it was.
    fn wrote(&mut self, line: &str);
    /// Whether request `request_id` (an `Ask`'s) still waits for an answer.
    fn waits_on(&self, request_id: &str) -> bool;
    /// A request of Cue's to the agent itself (`body`: Claude Code's control request, `{"subtype": "mcp_status"}`):
    /// its id, for matching the answer (driver.rs), and the lines carrying it. None: this agent takes none.
    fn control(&mut self, _body: serde_json::Value) -> Option<(String, Vec<String>)> {
        None
    }
    /// Why a request of Cue's (`body`, as `control` takes it) can't go just now, said plainly; None: it can.
    fn refuses(&self, _body: &serde_json::Value) -> Option<String> {
        None
    }
    /// A Compact Cue asked for has had its time to start and hasn't (Cue's clock, hub/codex_commands.rs; or Cue
    /// started again, and no clock of this Cue's waits on it): stop waiting for it. Each line that sends (the messages
    /// it held), with the message's words, so one the host refuses is said not taken. None for an agent that holds
    /// nothing for one.
    fn compact_overdue(&mut self) -> Vec<(String, String)> {
        vec![]
    }
    /// The answer a `control` request `id` is given, from what the agent `said` to it: as said, unless the protocol
    /// keeps the real answer itself (Pi's MCP state, said on its status line before its plain "done").
    fn control_answer(&mut self, _id: &str, said: Result<serde_json::Value, String>) -> Result<serde_json::Value, String> {
        said
    }
    /// The conversation's id, once the agent has said it, for one that picks its own (Codex); None: the one Cue
    /// started it with.
    fn session_id(&self) -> Option<String> {
        None
    }
    /// Whether its process is up (up.rs).
    fn up(&self) -> super::Up {
        super::Up::Unknown
    }
    /// Whether it's ready for your messages: its conversation is open (or it has none to open).
    fn ready(&self) -> bool {
        true
    }
    /// Where the agent keeps the conversation, once it has said so (Codex's rollout file).
    fn transcript(&self) -> Option<String> {
        None
    }
}

/// Claude Code (stream-json): translate.rs reads it, wire.rs writes it. A request's tool input is kept until
/// it's answered (an allow carries it back); a request of a kind Cue doesn't know is refused at once.
#[derive(Default)]
pub(super) struct Claude {
    translator: super::translate::Translator,
    pending: std::collections::HashMap<String, serde_json::Value>,
    next_request: u64,
    started: super::up::Started,
    /// The session, for its own MCP switches (claude_mcp.rs).
    id: String,
}

impl Claude {
    pub(super) fn of(id: &str) -> Claude {
        Claude { id: id.to_string(), ..Claude::default() }
    }

    fn request_id(&mut self) -> String {
        self.next_request += 1;
        format!("cue-{}", self.next_request)
    }
}

impl Protocol for Claude {
    fn opening(&mut self) -> Vec<String> {
        let id = self.request_id();
        let mut lines = vec![super::wire::initialize(&id)];
        // The MCP servers you turned off for it, before anything else reaches it.
        for off in super::claude_mcp::opening(&self.id) {
            let id = self.request_id();
            lines.push(super::wire::request(&id, off));
        }
        lines
    }

    fn read(&mut self, line: &str) -> (Vec<HostedEvent>, Vec<String>) {
        let line = super::wire::parse(line);
        let up = self.started.read(&line);
        let mut events = self.translator.step(&line);
        if up {
            events.insert(0, HostedEvent::Up);
        }
        let mut replies = vec![];
        for e in &events {
            match e {
                HostedEvent::Ask(a) => {
                    self.pending.insert(a.request_id.clone(), a.input.clone());
                }
                HostedEvent::Refused { request_id, subtype } => replies.push(super::wire::refuse(request_id, &format!("Cue can't answer a “{subtype}” request"))),
                _ => {}
            }
        }
        (events, replies)
    }

    fn message(&mut self, text: &str) -> Vec<String> {
        vec![super::wire::user_message(text)]
    }

    fn message_marked(&mut self, text: &str, id: &str) -> Option<Vec<String>> {
        Some(vec![super::wire::user_message_id(text, id)])
    }

    fn answer(&mut self, request_id: &str, a: &Answer) -> Result<Vec<String>, String> {
        let input = self.pending.remove(request_id).ok_or("that request isn't waiting for an answer (answered already?)")?;
        Ok(vec![super::wire::answer(request_id, a, &input)])
    }

    fn interrupt(&mut self) -> Vec<String> {
        let id = self.request_id();
        vec![super::wire::interrupt(&id)]
    }

    fn in_turn(&self) -> bool {
        self.translator.in_turn()
    }

    fn up(&self) -> super::Up {
        self.started.now()
    }

    fn gone(&mut self) -> Vec<String> {
        self.pending.clear();
        vec![]
    }

    fn wrote(&mut self, line: &str) {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { return };
        match v.get("type").and_then(serde_json::Value::as_str) {
            Some("control_request") => self.next_request = self.next_request.max(numbered(v["request_id"].as_str())),
            Some("control_response") => {
                if let Some(id) = v.pointer("/response/request_id").and_then(serde_json::Value::as_str) {
                    self.pending.remove(id);
                }
            }
            _ => {}
        }
    }

    fn waits_on(&self, request_id: &str) -> bool {
        self.pending.contains_key(request_id)
    }

    fn control(&mut self, body: serde_json::Value) -> Option<(String, Vec<String>)> {
        let id = self.request_id();
        let line = super::wire::request(&id, body);
        Some((id, vec![line]))
    }
}

/// N, from a request id of Cue's ("cue-N"); 0 for any other.
pub(super) fn numbered(id: Option<&str>) -> u64 {
    id.and_then(|i| i.strip_prefix("cue-")).and_then(|n| n.parse().ok()).unwrap_or(0)
}
