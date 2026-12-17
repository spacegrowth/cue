//! One session as its agent's hooks report it: `world.session("a").claude().prompt("…")`. Every event goes
//! out as the hook sends it (the wire's JSON, through the World), so what's tested is what the socket gets.

use super::{Transcript, World};
use crate::hub::Reply;
use crate::model::Origin;
use crate::server::inbound::Outcome;
use serde_json::{json, Value};
use std::sync::Mutex;
use tokio::sync::oneshot;

pub struct Agent<'w> {
    world: &'w World,
    origin: Origin,
}

impl<'w> Agent<'w> {
    /// A Claude Code session in folder /work/<sid>, its transcript in the World's folder.
    pub(super) fn new(world: &'w World, sid: &str) -> Self {
        let transcript = world.home().join("claude").join(format!("{sid}.jsonl")).to_string_lossy().into_owned();
        let origin = Origin { harness: "claude".into(), session_id: sid.into(), cwd: format!("/work/{sid}"), transcript_path: transcript, ..Default::default() };
        Self { world, origin }
    }

    pub fn claude(mut self) -> Self {
        self.origin.harness = "claude".into();
        self
    }

    /// A Codex session: its rollout is its transcript.
    pub fn codex(mut self) -> Self {
        self.origin.harness = "codex".into();
        self
    }

    /// A Pi session: it takes messages directly once it subscribes. Its extension names its conversation file
    /// (Pi's own format: `transcript()` writes Pi's lines), in the World's folder.
    pub fn pi(mut self) -> Self {
        self.origin.harness = "pi".into();
        self.origin.transcript_path = super::pi_log(&self.origin.session_id).to_string_lossy().into_owned();
        self
    }

    /// Its hooks name no conversation file (Cue finds one by its id, if it can).
    pub fn without_transcript(mut self) -> Self {
        self.origin.transcript_path = String::new();
        self
    }

    /// Hosted by Cue (its extension says so: a hosted Pi's asks).
    pub fn hosted(mut self) -> Self {
        self.origin.hosted = true;
        self
    }

    /// In folder /work/<name>: the project its rows and cards go under.
    pub fn in_project(mut self, name: &str) -> Self {
        self.origin.cwd = format!("/work/{name}");
        self
    }

    /// In folder `path` on this Mac (one the test made: its repository and project are read from it).
    pub fn in_folder(mut self, path: &std::path::Path) -> Self {
        self.origin.cwd = path.to_string_lossy().into_owned();
        self
    }

    /// Running in tmux pane `pane` (where Cue types into it).
    pub fn in_tmux(mut self, pane: &str) -> Self {
        self.origin.tmux_pane = pane.into();
        self.origin.term_program = "tmux".into();
        self
    }

    /// On terminal `tty` ("/dev/ttys010"): its tmux pane's, as Cue recorded it.
    pub fn on_tty(mut self, tty: &str) -> Self {
        self.origin.tty = tty.into();
        self
    }

    /// On machine `name` (+ New → Machine): Cue reaches it over SSH.
    pub fn on_machine(mut self, name: &str) -> Self {
        self.origin.machine = name.into();
        self
    }

    /// Its agent running as process `pid` (what Park and Close stop).
    pub fn running_as(mut self, pid: i32) -> Self {
        self.origin.agent_pid = Some(pid);
        self
    }

    /// Its transcript, to write what the agent logs.
    pub fn transcript(&self) -> Transcript {
        Transcript::at(&self.origin.transcript_path)
    }

    /// The hook's message: this session's origin, flattened, with `fields`.
    fn message(&self, fields: Value) -> Value {
        let mut msg = serde_json::to_value(&self.origin).unwrap();
        for (k, v) in fields.as_object().unwrap() {
            msg[k] = v.clone();
        }
        msg
    }

    /// What the agent says next comes as long after as it takes to think (World::agents_think).
    fn answer_after_thinking(&self) {
        self.world.agent_thinks();
    }

    fn event(&self, event: &str, fields: Value) -> &Self {
        let mut f = fields;
        f["type"] = json!("event");
        f["event"] = json!(event);
        self.world.drive(self.message(f));
        self
    }

    /// Cue started it (+ New), with no message yet: waiting for you.
    pub fn started(&self) -> &Self {
        self.world.hub().started(self.origin.clone(), "", &[]);
        self.world.settle();
        self
    }

    /// Its prompt hook, for a prompt only you could have sent (no prompt id: nothing to look up).
    pub fn prompt(&self, text: &str) -> &Self {
        self.event("active", json!({"message": text}))
    }

    /// Its prompt hook with Claude's prompt id, the prompt logged in its transcript first as sent by
    /// `origin` (`{"kind": "human"}`, a peer, Claude Code's own plumbing): Cue asks the transcript who sent it.
    pub fn prompt_logged(&self, text: &str, prompt_id: &str, origin: Value) -> &Self {
        self.transcript().prompt_from(text, prompt_id, origin);
        self.event("active", json!({"message": text, "prompt_id": prompt_id}))
    }

    /// Its Stop hook: the turn ended with `reply`.
    pub fn stop(&self, reply: &str) -> &Self {
        self.answer_after_thinking();
        self.event("stopped", json!({"message": reply}))
    }

    /// Its Stop hook with everything it wrote this turn (`turn`: `[{"text": …, "hooked": …}]`, as the hook reads it
    /// from its transcript); `reply` is its last message.
    pub fn stop_turn(&self, reply: &str, turn: Value) -> &Self {
        self.answer_after_thinking();
        self.event("stopped", json!({"message": reply, "turn": turn}))
    }

    /// Its Stop hook, the session driven by another agent (`by`, CUE_DRIVEN_BY).
    pub fn stop_driven(&self, reply: &str, by: &str) -> &Self {
        self.answer_after_thinking();
        self.event("stopped", json!({"message": reply, "driven_by": by}))
    }

    pub fn compacting(&self) -> &Self {
        self.event("compacting", json!({"message": "manual"}))
    }

    /// What it's doing now (Pi's extension says it as each tool starts).
    pub fn doing(&self, what: &str) -> &Self {
        self.event("doing", json!({"message": what}))
    }

    /// Pi's extension: the session was named `name` (/name typed in Pi, or Cue's rename heard back).
    pub fn named(&self, name: &str) -> &Self {
        self.event("named", json!({"message": name}))
    }

    /// Its SessionEnd hook.
    pub fn ended(&self) -> &Self {
        self.event("ended", json!({}))
    }

    /// Its StopFailure hook: the turn ended on an API error.
    pub fn failed(&self, error_type: &str, details: &str) -> &Self {
        self.answer_after_thinking();
        self.event("failed", json!({"error_type": error_type, "message": details}))
    }

    /// A permission prompt showing in its terminal that never reached Cue.
    pub fn terminal_ask(&self, message: &str) -> &Self {
        self.answer_after_thinking();
        self.event("terminal_ask", json!({"message": message}))
    }

    /// Its status line: the session's cost so far.
    pub fn cost(&self, usd: f64) -> &Self {
        self.world.drive(json!({"type": "usage", "session_id": self.origin.session_id, "cost": usd}));
        self
    }

    /// Its permission hook for `tool` with `input`: the ask, open until it's answered.
    pub fn ask_permission(&self, tool: &str, input: Value) -> Ask {
        self.open_ask(json!({"type": "ask", "kind": "permission", "tool_name": tool, "tool_input": input}))
    }

    /// Its permission hook for a Bash `command` (the commonest ask).
    pub fn ask_bash(&self, command: &str) -> Ask {
        self.ask_permission("Bash", json!({"command": command}))
    }

    /// Its AskUserQuestion: `question` with its choices.
    pub fn ask_question(&self, question: &str, options: &[&str]) -> Ask {
        let options: Vec<Value> = options.iter().map(|o| json!({"label": o})).collect();
        let input = json!({"questions": [{"question": question, "options": options}]});
        self.open_ask(json!({"type": "ask", "kind": "question", "tool_name": "AskUserQuestion", "tool_input": input}))
    }

    /// Its AskUserQuestion with `input` as given (several questions, pick-any).
    pub fn ask_questions(&self, input: Value) -> Ask {
        self.open_ask(json!({"type": "ask", "kind": "question", "tool_name": "AskUserQuestion", "tool_input": input}))
    }

    /// Its PreToolUse hook checking a Bash `command` for Ask me before (hook.rs `guard`), on `branch`: the card it
    /// waits on, or None when it passes.
    pub fn guard_bash(&self, command: &str, branch: &str) -> Option<Ask> {
        let fields = json!({"type": "guard", "tool_name": "Bash", "tool_input": {"command": command}, "branch": branch});
        match self.world.drive(self.message(fields)) {
            Outcome::Asked { id, answer } => Some(Ask { id, answer: Mutex::new(answer) }),
            Outcome::Say(v) if v["type"] == "pass" => None,
            _ => panic!("a guard passes or waits"),
        }
    }

    /// Its PreToolUse hook as it is since #483: `tool` (an edit, or Bash with a git command) sent with no kinds it
    /// read, meaning none. Cue's answer (at once, when it stops the call), or None when it passes.
    pub fn guard_tool(&self, tool: &str, input: Value) -> Option<Ask> {
        let fields = json!({"type": "guard", "tool_name": tool, "tool_input": input, "checked": true});
        match self.world.drive(self.message(fields)) {
            Outcome::Asked { id, answer } => Some(Ask { id, answer: Mutex::new(answer) }),
            Outcome::Say(v) if v["type"] == "pass" => None,
            _ => panic!("a guard passes or waits"),
        }
    }

    fn open_ask(&self, fields: Value) -> Ask {
        self.answer_after_thinking();
        match self.world.drive(self.message(fields)) {
            Outcome::Asked { id, answer } => Ask { id, answer: Mutex::new(answer) },
            _ => panic!("an ask's connection stays open for its answer"),
        }
    }

    /// Pi's extension subscribing from inside its own process (its `running_as` pid, else this test's):
    /// Cue's messages for it come on the returned channel.
    pub fn subscribe(&self) -> tokio::sync::mpsc::UnboundedReceiver<Value> {
        let pid = self.origin.agent_pid.unwrap_or(std::process::id() as i32);
        match self.subscribe_from(json!({"agent_pid": pid}), Some(pid)) {
            Outcome::Subscribed { messages, .. } => messages,
            Outcome::Say(v) => panic!("subscribe refused: {v}"),
            _ => panic!("subscribe refused"),
        }
    }

    /// A subscribe with `fields` over this session's origin, from process `peer` (`None`: unknown).
    pub fn subscribe_from(&self, fields: Value, peer: Option<i32>) -> Outcome {
        let mut msg = self.message(json!({"type": "subscribe", "commands": []}));
        for (k, v) in fields.as_object().unwrap() {
            msg[k] = v.clone();
        }
        self.world.drive_from(msg, peer)
    }
}

/// An open ask: its id (the card's), and what its connection is told.
pub struct Ask {
    pub id: String,
    answer: Mutex<oneshot::Receiver<Reply>>,
}

impl Ask {
    /// What the hook got, if anything yet: the decision as it goes down the wire, or "cancel" with why.
    pub fn told(&self) -> Option<Value> {
        let r = crate::locking::lock(&self.answer, "an ask's answer").try_recv().ok()?;
        Some(match r {
            Reply::Decision(d) => serde_json::to_value(&d).unwrap(),
            Reply::Cancel(why) => json!({"cancel": why}),
        })
    }

    /// Its connection was cut with no word (Cue quit or restarted under it): what makes the hook ask again.
    pub fn cut_off(&self) -> bool {
        let r = crate::locking::lock(&self.answer, "an ask's answer").try_recv();
        matches!(r, Err(oneshot::error::TryRecvError::Closed))
    }

    /// It got its answer in its own terminal (`behavior` by the `by`), and its hook said so on the connection.
    pub fn resolved_elsewhere(&self, world: &World, by: &str, behavior: &str) {
        let line = serde_json::from_value(json!({"type": "resolved", "by": by, "behavior": behavior})).unwrap();
        crate::server::inbound::ask_ended(world.hub(), &self.id, Some(line));
        world.settle();
    }

    /// The hook hung up without an answer (the agent stopped waiting).
    pub fn hang_up(&self, world: &World) {
        crate::server::inbound::ask_ended(world.hub(), &self.id, None);
        world.settle();
    }
}
