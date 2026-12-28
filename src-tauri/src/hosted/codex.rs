//! Codex's app server (`codex app-server`): JSON-RPC 2.0 over JSON lines, the channel Codex's own apps use. Cue
//! sets it up (`initialize`), opens the conversation (`thread/start`, or `thread/resume` by its id), then sends
//! each message as `turn/start`, or `turn/steer` while a turn runs (read at its next step), and stops with
//! `turn/interrupt`. Codex picks a new conversation's id: the session is known by it once `thread/start` answers.
//!
//! Its requests are cards: a command to run and a file change to make (permissions), more access, a question,
//! an MCP server's form. A request of a kind Cue doesn't know is refused at once, so Codex never waits on Cue.
//! Read leniently: notifications and fields this code doesn't know are left alone.

use super::protocol::Protocol;
use super::{Answer, Ask, AskKind, HostedEvent, InputAction, Spec, Start};
use serde_json::{json, Value};
use std::collections::HashMap;

/// A request Codex is waiting on: how its answer is spelled.
enum Waiting {
    /// `decisions`: what Codex offers (its `availableDecisions`); `always`: the card's "Always…" choices, each
    /// carrying the decision it sends.
    Command { decisions: Vec<Value>, always: Vec<Value> },
    FileChange { always: Vec<Value> },
    Permissions { asked: Value },
    /// Question ids, by the question's words (an answer comes back keyed by its words).
    Questions(HashMap<String, String>),
    Form,
}

pub(super) struct Codex {
    /// What opens the conversation once Codex is set up.
    pub(super) open: Value,
    /// The project's skills folder (`.claude/skills`), given to Codex as one more place for skills before the
    /// conversation opens (`skills/extraRoots/set`): Codex reads only its own skill folders. None: there's none.
    skills: Option<String>,
    /// Cue's guard command as Connect wrote it (Ask me before): trusted for this conversation (codex_hooks.rs).
    pub(super) guard: String,
    /// A Compact Cue asked for (`thread/compact/start`) whose turn hasn't begun; then that turn's id. Codex
    /// compacts in a turn of its own, which is no turn of yours: its start and end say only that it compacted. Your
    /// messages wait for it to end (`compacting_now`).
    compact_asked: bool,
    compaction: Option<String>,
    /// A summary under way (its `contextCompaction` item started and hasn't completed).
    compacting: bool,
    /// A Compact Cue stopped waiting for (`compact_overdue`) may still start: the next turn no message of Cue's began
    /// is that compaction, not a turn of yours. Until a turn of yours ends.
    compact_late: bool,
    /// Your messages sent as `turn/start` whose turns haven't begun yet.
    starts_pending: usize,
    /// Compact's own turn wrote its summary (its `contextCompaction` item completed): its end, however it ends, adds
    /// nothing to that.
    summarized: bool,
    thread: Option<String>,
    transcript: Option<String>,
    turn: Option<String>,
    /// A message of yours started or joined this turn.
    prompted: bool,
    last_said: String,
    /// The file changes Codex is about to make, by item id: its file-change request names only the item.
    changes: HashMap<String, Value>,
    waiting: HashMap<String, Waiting>,
    /// Your messages (with their pictures) sent before the conversation was open, sent once it is.
    held: Vec<(String, Vec<Value>)>,
    /// Requests of Cue's waiting for an answer: what each was.
    asked: HashMap<u64, Asked>,
    next_request: u64,
    stopped: bool,
    /// Explicit picker selection, also restored when replaying the host log.
    model: Option<String>,
}

enum Asked {
    Setup,
    /// Your Codex config's list of instructions files (`config/read`), before the conversation opens.
    Config,
    /// Codex's hooks (`hooks/list`): Cue's guard among them is trusted as the conversation opens (codex_hooks.rs).
    Hooks,
    Open,
    Message(String),
    /// Your message as more for the turn running (`turn/steer`): its words, and all of it as Codex takes it (its
    /// pictures too), for sending again as a turn of its own.
    Steer(String, Value),
    /// Compact (`thread/compact/start`).
    Compact,
    Other,
}

/// Cue's requests of Codex itself (`control`): its models, Compact, naming the conversation, and its MCP servers
/// (ipc/mcp_codex.rs). The ones about the conversation are given its id here.
const CONTROLS: [&str; 6] = ["model/list", "thread/compact/start", "thread/name/set", "mcpServerStatus/list", "mcpServer/oauth/login", "config/mcpServer/reload"];

impl Codex {
    pub(super) fn new(spec: &Spec) -> Codex {
        Codex {
            open: open_request(spec),
            skills: skills_root(spec),
            guard: super::codex_hooks::guard_command(&spec.machine),
            compact_asked: false,
            compaction: None,
            compacting: false,
            summarized: false,
            compact_late: false,
            starts_pending: 0,
            thread: None,
            transcript: None,
            turn: None,
            prompted: false,
            last_said: String::new(),
            changes: HashMap::new(),
            waiting: HashMap::new(),
            held: vec![],
            asked: HashMap::new(),
            next_request: 0,
            stopped: false,
            model: spec.model.as_ref().filter(|m| !m.is_empty()).cloned(),
        }
    }

    fn request(&mut self, method: &str, params: Value, what: Asked) -> String {
        self.next_request += 1;
        self.asked.insert(self.next_request, what);
        json!({ "jsonrpc": "2.0", "id": self.next_request, "method": method, "params": params }).to_string()
    }

    /// Your message (and its pictures) as Codex takes it now: a new turn, or more for the one running.
    fn send(&mut self, thread: &str, text: &str, images: &[Value]) -> String {
        let mut input = input_of(text, images);
        // How they write (Settings → Chat, reply_style.rs) after its words and pictures, from this message on.
        if let Some(note) = crate::reply_style::codex_note(text) {
            input.as_array_mut().expect("an array").push(json!({ "type": "text", "text": note, "text_elements": [{ "byteRange": { "start": 0, "end": note.len() }, "placeholder": "" }] }));
        }
        match self.turn.clone() {
            Some(turn) => self.request("turn/steer", json!({ "threadId": thread, "expectedTurnId": turn, "input": input }), Asked::Steer(text.into(), input)),
            None => self.start(thread, text, input),
        }
    }

    /// Codex is compacting, or about to: Compact asked for and taken (its turn not begun yet), or its turn running. No
    /// message of yours goes meanwhile: one sent before the compaction's turn begins would be taken for it.
    fn compacting_now(&self) -> bool {
        self.compact_asked || self.compaction.is_some()
    }

    /// Your messages held (sent before the conversation was open, or while Codex compacted), sent now they can be.
    fn send_held(&mut self) -> Vec<String> {
        self.send_held_said().into_iter().map(|(line, _)| line).collect()
    }

    /// `send_held`, each line with the words of the message it carries.
    fn send_held_said(&mut self) -> Vec<(String, String)> {
        let Some(thread) = self.thread.clone().filter(|_| !self.compacting_now() && !self.held.is_empty()) else { return vec![] };
        let held = std::mem::take(&mut self.held);
        held.iter().map(|(t, images)| (self.send(&thread, t, images), t.clone())).collect()
    }

    /// The Compact asked for isn't waited on any more: its answer, if one still comes, is nobody's (a late refusal is
    /// no failed compaction), and a compaction that starts after all is still known as one (`compact_late`).
    fn give_up_compact(&mut self) {
        self.compact_asked = false;
        self.compact_late = true;
        self.asked.retain(|_, a| !matches!(a, Asked::Compact));
    }

    /// Your message as a `turn/start`: a new turn, or (one already running) more for that one, as Codex takes it.
    fn start(&mut self, thread: &str, text: &str, input: Value) -> String {
        self.starts_pending += 1;
        let mut params = json!({ "threadId": thread, "input": input });
        if let Some(model) = &self.model {
            params["model"] = json!(model);
        }
        self.request("turn/start", params, Asked::Message(text.into()))
    }
}

/// What opens the conversation: a new one, one picked up by its id, or a copy of one (Fork). With + New's
/// permissions and model (Cue's own lines are on its command line: hub/team/out.rs `with_skill`). The project's CLAUDE.md, read as Codex reads
/// AGENTS.md when the project has no AGENTS.md (Codex's `project_doc_fallback_filenames`), is added once Codex's
/// config is read (`answered`): Cue's projects keep their instructions in CLAUDE.md, which Codex otherwise never reads.
pub(super) fn open_request(spec: &Spec) -> Value {
    let mut params = serde_json::Map::new();
    params.insert("cwd".into(), json!(spec.cwd));
    let (approval, sandbox) = permissions(spec.mode());
    if let Some(a) = approval {
        params.insert("approvalPolicy".into(), json!(a));
    }
    if let Some(s) = sandbox {
        params.insert("sandbox".into(), json!(s));
    }
    if let Some(m) = spec.model.as_deref().filter(|m| !m.is_empty()) {
        params.insert("model".into(), json!(m));
    }
    let (method, thread) = match &spec.start {
        Start::New(_) => ("thread/start", None),
        Start::Resume(id) => ("thread/resume", Some(id)),
        Start::Fork { from, .. } => ("thread/fork", Some(from)),
    };
    if let Some(id) = thread {
        params.insert("threadId".into(), json!(id));
        // The MCP servers you switched in Cue's list for this conversation only (codex_mcp.rs). Resumed only: a fork is a
        // conversation of its own, with no switches of its own yet, so it opens as a new one does.
        if let Some(servers) = super::codex_mcp::config(id).filter(|_| method == "thread/resume") {
            params.insert("config".into(), json!({ "mcp_servers": servers }));
        }
    }
    json!({ "method": method, "params": params })
}

/// The files Codex reads for a project's instructions when it has no AGENTS.md: those your Codex config lists, then
/// CLAUDE.md unless it's among them.
fn doc_fallbacks(theirs: Option<&Value>) -> Value {
    let mut names: Vec<Value> = theirs.and_then(Value::as_array).cloned().unwrap_or_default();
    if !names.iter().any(|n| n == "CLAUDE.md") {
        names.push(json!("CLAUDE.md"));
    }
    Value::Array(names)
}

/// The project's skills folder, as Codex is given it: its full path, on this Mac only when it's there; on a machine
/// whenever the folder's path is whole or starts at your home there (`~`, made whole once Codex says where that is:
/// `at_home`). Codex passes over a skills folder that isn't there.
fn skills_root(spec: &Spec) -> Option<String> {
    let dir = spec.cwd.join(".claude").join("skills");
    let path = dir.to_string_lossy().into_owned();
    if spec.machine.is_empty() {
        return (dir.is_absolute() && dir.is_dir()).then_some(path);
    }
    (dir.is_absolute() || path == "~" || path.starts_with("~/")).then_some(path)
}

/// `path` with a leading `~` made your home where Codex runs, which its setup answer gives as its own folder in it
/// (`codexHome`: `<home>/.codex`). None: it starts at a home Codex didn't say (its folder moved by `CODEX_HOME`).
fn at_home(path: &str, codex_home: Option<&str>) -> Option<String> {
    let Some(rest) = path.strip_prefix('~').filter(|r| r.is_empty() || r.starts_with('/')) else { return Some(path.to_string()) };
    let home = codex_home?.trim_end_matches('/').strip_suffix("/.codex").filter(|h| h.starts_with('/'))?;
    Some(format!("{home}{rest}"))
}

/// A message as Codex's input: its text, a Desk message's context block shown as nothing; then its pictures.
fn input_of(text: &str, images: &[Value]) -> Value {
    let mut input = text_input(text);
    input.as_array_mut().expect("an array").extend(images.iter().cloned());
    input
}

/// A picture as Codex's input: its bytes, inline (`data:` URL), so it reaches a session on a machine too.
fn image_input(i: &super::Image) -> Value {
    json!({ "type": "image", "url": format!("data:{};base64,{}", i.mime, i.data) })
}

fn text_input(text: &str) -> Value {
    let mut input = json!([{ "type": "text", "text": text }]);
    // Codex can display a placeholder for a byte range while retaining its contents in the prompt.
    if text.starts_with("<desk project=\"") || text.starts_with("<desk id=\"") {
        const END: &str = "\n</desk>\n\n";
        if let Some((context, _)) = text.split_once(END) {
            input[0]["text_elements"] = json!([{
                "byteRange": { "start": 0, "end": context.len() + END.len() },
                "placeholder": "",
            }]);
        }
    }
    input
}

impl Codex {
    /// Codex set up: `initialized`, the folder made whole, the project's skills, then its config read before opening.
    fn set_up(&mut self, v: &Value) -> (Vec<HostedEvent>, Vec<String>) {
        let mut lines = vec![json!({ "jsonrpc": "2.0", "method": "initialized" }).to_string()];
        // A folder on a machine given from your home there (`~/…`): Codex takes only whole paths.
        let codex_home = v.pointer("/result/codexHome").and_then(Value::as_str);
        let cwd = self.open["params"]["cwd"].as_str().unwrap_or_default().to_string();
        match at_home(&cwd, codex_home) {
            Some(whole) => self.open["params"]["cwd"] = json!(whole),
            // Opened there, Codex would read `~` as a folder of that name: the conversation doesn't open.
            None => {
                let why = format!("Codex couldn't open the conversation: its folder ({cwd}) starts at your home on that machine, and Codex didn't say where that is (its own folder is {}, not <home>/.codex). Start it with the folder's whole path.", codex_home.unwrap_or("not said"));
                return (vec![HostedEvent::TurnEnded { text: why, failed: true, cost_usd: 0.0, unprompted: true }], lines);
            }
        }
        // The project's skills first, so the conversation opens with them.
        if let Some(root) = self.skills.clone() {
            match at_home(&root, codex_home) {
                Some(root) => lines.push(self.request("skills/extraRoots/set", json!({ "extraRoots": [root] }), Asked::Other)),
                None => eprintln!("cue: Codex wasn't given the project's skills ({root}): it didn't say where your home is on that machine (its codexHome is {codex_home:?})"),
            }
        }
        // Your Codex config's own instructions files first, so CLAUDE.md joins them rather than replacing them.
        // Id 0 (never one of the numbered requests), so those after it keep their numbers.
        self.asked.insert(0, Asked::Config);
        lines.push(json!({ "jsonrpc": "2.0", "id": 0, "method": "config/read", "params": { "includeLayers": false, "cwd": self.open["params"]["cwd"] } }).to_string());
        (vec![], lines)
    }

    /// Codex's answer to a request of Cue's.
    fn answered(&mut self, v: &Value) -> (Vec<HostedEvent>, Vec<String>) {
        let Some(what) = v.get("id").and_then(Value::as_u64).and_then(|id| self.asked.remove(&id)) else { return (vec![], vec![]) };
        let error = v.pointer("/error/message").and_then(Value::as_str).map(str::to_string);
        match (what, error) {
            (Asked::Setup, None) => self.set_up(v),
            (Asked::Open, None) => {
                let thread = v.pointer("/result/thread/id").and_then(Value::as_str).unwrap_or_default().to_string();
                self.transcript = v.pointer("/result/thread/path").and_then(Value::as_str).map(str::to_string);
                self.thread = Some(thread);
                (vec![], self.send_held())
            }
            (Asked::Message(text), Some(why)) => {
                self.starts_pending = self.starts_pending.saturating_sub(1);
                (vec![HostedEvent::NotTaken { text, why }], vec![])
            }
            // Its turn ended as the message went ("no active turn to steer"), or another began: never taken, so it
            // goes again as a turn of its own (#1125), once; a turn/start that's refused is a message not taken.
            (Asked::Steer(text, input), Some(why)) => match self.thread.clone() {
                Some(thread) => (vec![], vec![self.start(&thread, &text, input)]),
                None => (vec![HostedEvent::NotTaken { text, why }], vec![]),
            },
            // Codex turned Compact down: no compaction comes, and the Desk hands the conversation off instead.
            (Asked::Compact, Some(_)) => {
                self.compact_asked = false;
                (vec![HostedEvent::CompactFailed], vec![])
            }
            // The conversation opens reading CLAUDE.md as Codex reads AGENTS.md when a project has none (Cue's projects
            // keep their instructions there). A Codex that can't say (no `config/read`): its config as it is.
            (Asked::Config, error) => {
                if error.is_none() {
                    let theirs = v.pointer("/result/config").and_then(|c| c.get("project_doc_fallback_filenames").or_else(|| c.get("projectDocFallbackFilenames")));
                    if !self.open["params"]["config"].is_object() {
                        self.open["params"]["config"] = json!({});
                    }
                    self.open["params"]["config"]["project_doc_fallback_filenames"] = json!(doc_fallbacks(theirs));
                }
                // Then its hooks, so Ask me before's guard is trusted as it opens (codex_hooks.rs). Id 0 again: the
                // config's is answered, and the numbered requests keep their numbers.
                self.asked.insert(0, Asked::Hooks);
                (vec![], vec![json!({ "jsonrpc": "2.0", "id": 0, "method": "hooks/list", "params": { "cwds": [self.open["params"]["cwd"]] } }).to_string()])
            }
            // A Codex that can't list its hooks (an older one) opens as it is.
            (Asked::Hooks, error) => {
                let state = if error.is_none() { super::codex_hooks::guard_trust(v.get("result").unwrap_or(&Value::Null), &self.guard) } else { Default::default() };
                let mut open = self.open.clone();
                if !state.is_empty() {
                    if !open["params"]["config"].is_object() {
                        open["params"]["config"] = json!({});
                    }
                    open["params"]["config"]["hooks"] = json!({ "state": state });
                }
                let method = open["method"].as_str().unwrap_or_default().to_string();
                (vec![], vec![self.request(&method, open["params"].clone(), Asked::Open)])
            }
            (Asked::Setup | Asked::Open, Some(why)) => (vec![HostedEvent::TurnEnded { text: format!("Codex couldn't open the conversation: {why}"), failed: true, cost_usd: 0.0, unprompted: true }], vec![]),
            _ => (vec![], vec![]),
        }
    }

    fn notified(&mut self, method: &str, p: &Value) -> Vec<HostedEvent> {
        match method {
            "turn/started" => {
                let id = p.pointer("/turn/id").and_then(Value::as_str).map(str::to_string);
                // The turn Compact asked for: Codex compacting, not a turn of yours (`in_turn` stays false, and a
                // message meanwhile waits for its end rather than steering into it).
                if std::mem::replace(&mut self.compact_asked, false) {
                    self.compaction = id;
                    return vec![];
                }
                // A Compact stopped waited for that starts after all: no message of yours began this turn, so it's
                // that compaction (held messages wait for it again).
                if self.compact_late && self.starts_pending == 0 {
                    self.compact_late = false;
                    self.compaction = id;
                    return vec![];
                }
                // Every message sent so far begins with it: several sent at once (held ones let go) are one turn, as
                // Codex takes a turn/start while one runs as more for it.
                self.starts_pending = 0;
                self.turn = id;
                vec![HostedEvent::TurnStarted]
            }
            "item/started" => self.item_started(p.get("item").unwrap_or(&Value::Null)),
            "item/completed" => self.item_completed(p.get("item").unwrap_or(&Value::Null)),
            "turn/completed" => {
                let turn = p.get("turn").unwrap_or(&Value::Null);
                if self.compaction.is_some() && self.compaction.as_deref() == turn.get("id").and_then(Value::as_str) {
                    return self.compaction_ended(turn);
                }
                // A summary its full context started mid-turn ends with the turn, whatever it came to.
                let mut said = if std::mem::replace(&mut self.compacting, false) { vec![HostedEvent::Compacting { done: true }] } else { vec![] };
                // Out of usage (#2050): said as the usage limit it is, as Claude's API error says one.
                if let Some(e) = turn.get("error").filter(|e| turn.get("status").and_then(Value::as_str) == Some("failed") && super::agent_retry::codex_out_of_usage(e)) {
                    said.push(HostedEvent::ApiError { error: "rate_limit".into(), text: str_of(e, "message") });
                }
                said.push(self.turn_completed(turn));
                said
            }
            // A request that failed, tried again (#2050): which try, and what failed.
            "error" => super::agent_retry::codex_retry(p).map(|r| vec![HostedEvent::Retrying(r)]).unwrap_or_default(),
            // Its name for the conversation, given in Cue (`thread/name/set`) or by another of Codex's apps.
            "thread/name/updated" => p.get("threadName").and_then(Value::as_str).map(|name| vec![HostedEvent::Named { name: name.to_string() }]).unwrap_or_default(),
            _ => vec![],
        }
    }

    /// Compact's own turn is over: compacted (its summary's end said so already), stopped before its summary was
    /// written (CompactStopped: nothing compacted, and no hand-off either), or failed (no summary: the Desk hands the
    /// conversation off).
    fn compaction_ended(&mut self, turn: &Value) -> Vec<HostedEvent> {
        self.compaction = None;
        let stopped = std::mem::replace(&mut self.stopped, false);
        let open = std::mem::replace(&mut self.compacting, false);
        if std::mem::replace(&mut self.summarized, false) {
            return vec![];
        }
        let status = turn.get("status").and_then(Value::as_str);
        if stopped || status == Some("interrupted") {
            return vec![HostedEvent::CompactStopped];
        }
        if status == Some("failed") {
            return vec![HostedEvent::CompactFailed];
        }
        if open { vec![HostedEvent::Compacting { done: true }] } else { vec![] }
    }

    fn item_started(&mut self, item: &Value) -> Vec<HostedEvent> {
        let id = str_of(item, "id");
        match item.get("type").and_then(Value::as_str) {
            // Summarizing the conversation: Compact, or its context filled up mid-turn.
            Some("contextCompaction") => {
                self.compacting = true;
                vec![HostedEvent::Compacting { done: false }]
            }
            Some("reasoning") => vec![HostedEvent::Live(super::Live::Thinking)],
            Some("agentMessage") => vec![HostedEvent::Live(super::Live::Reply)],
            Some("commandExecution") => vec![HostedEvent::ToolCall { id, name: "Bash".into(), input: json!({ "command": shell_command(item) }), agent: None }],
            Some("fileChange") => {
                let changes = item.get("changes").cloned().unwrap_or(Value::Null);
                self.changes.insert(id.clone(), changes.clone());
                vec![HostedEvent::ToolCall { id, name: "apply_patch".into(), input: patch_input(&changes), agent: None }]
            }
            Some("mcpToolCall") => vec![HostedEvent::ToolCall { id, name: format!("{}.{}", str_of(item, "server"), str_of(item, "tool")), input: item.get("arguments").cloned().unwrap_or(Value::Null), agent: None }],
            _ => vec![],
        }
    }

    fn item_completed(&mut self, item: &Value) -> Vec<HostedEvent> {
        let id = str_of(item, "id");
        let failed = matches!(item.get("status").and_then(Value::as_str), Some("failed" | "declined"));
        match item.get("type").and_then(Value::as_str) {
            Some("contextCompaction") => {
                self.compacting = false;
                self.summarized = self.compaction.is_some();
                vec![HostedEvent::Compacting { done: true }]
            }
            Some("userMessage") => {
                self.prompted = true;
                let text = item.get("content").and_then(Value::as_array).into_iter().flatten().filter_map(|c| c.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join("\n");
                if item.get("clientId").and_then(Value::as_str).is_some_and(|id| !id.is_empty()) {
                    vec![HostedEvent::ExternalInput { text }]
                } else {
                    vec![HostedEvent::Taken { text }]
                }
            }
            Some("agentMessage") => {
                let text = str_of(item, "text");
                if text.trim().is_empty() {
                    return vec![];
                }
                self.last_said = text.clone();
                vec![HostedEvent::Said { text, agent: None }]
            }
            Some("commandExecution") => vec![HostedEvent::ToolResult { id, output: item.get("aggregatedOutput").cloned().unwrap_or(Value::Null), failed, agent: None }],
            Some("fileChange") => {
                self.changes.remove(&id);
                vec![HostedEvent::ToolResult { id, output: json!(str_of(item, "status")), failed, agent: None }]
            }
            Some("mcpToolCall") => vec![HostedEvent::ToolResult { id, output: item.get("result").cloned().unwrap_or(Value::Null), failed, agent: None }],
            _ => vec![],
        }
    }

    fn turn_completed(&mut self, turn: &Value) -> HostedEvent {
        self.turn = None;
        // A Compact given up on that hasn't started by the end of a turn of yours isn't coming.
        self.compact_late = false;
        let unprompted = !std::mem::replace(&mut self.prompted, false);
        let stopped = std::mem::replace(&mut self.stopped, false);
        let said = std::mem::take(&mut self.last_said);
        let failed = turn.get("status").and_then(Value::as_str) == Some("failed") && !stopped;
        let why = turn.pointer("/error/message").and_then(Value::as_str).map(str::to_string);
        HostedEvent::TurnEnded { text: if failed { why.unwrap_or_else(|| "Codex's turn failed".into()) } else { said }, failed, cost_usd: 0.0, unprompted }
    }

    /// A request of Codex's: a card, kept until it's answered; refused at once if it isn't one Cue knows.
    fn asked(&mut self, id: &Value, method: &str, p: &Value) -> (Vec<HostedEvent>, Vec<String>) {
        let key = id.to_string();
        let item = str_of(p, "itemId");
        let ask = |kind, tool_name: &str, input: Value| Ask { request_id: key.clone(), kind, tool_name: tool_name.into(), input, suggestions: json!([]), agent_id: String::new(), tool_use_id: item.clone(), server: String::new(), message: String::new(), form: Value::Null };
        let decisions = p.get("availableDecisions").and_then(Value::as_array).cloned().unwrap_or_default();
        let (waiting, a) = match method {
            "item/commandExecution/requestApproval" => {
                let amendment = p.get("proposedExecpolicyAmendment").cloned().filter(|a| !a.is_null());
                let mut input = json!({ "command": shell_command(p) });
                if let Some(r) = p.get("reason").and_then(Value::as_str) {
                    input["description"] = json!(r);
                }
                // What else Codex says of it (a site it would reach; a kind other than a command: writing to one
                // running, a managed checkpoint): Cue's gate never answers such an ask by itself. And where it would run.
                for key in ["networkApprovalContext", "kind", "cwd"] {
                    if let Some(v) = p.get(key).filter(|v| !v.is_null() && *v != "") {
                        input[key] = v.clone();
                    }
                }
                let always = command_always(&decisions, amendment);
                let mut a = ask(AskKind::Permission, "Bash", input);
                a.suggestions = json!(always);
                (Waiting::Command { decisions, always }, a)
            }
            "item/fileChange/requestApproval" => {
                let changes = self.changes.get(&item).cloned().unwrap_or(Value::Null);
                let always: Vec<Value> = offers(&decisions, &json!("acceptForSession")).then(|| always_choice(json!("acceptForSession"), "Allow for this session", "its file changes, until this session ends")).into_iter().collect();
                let mut a = ask(AskKind::Permission, "apply_patch", patch_input(&changes));
                a.suggestions = json!(always);
                (Waiting::FileChange { always }, a)
            }
            "item/permissions/requestApproval" => {
                let asked = p.get("permissions").cloned().unwrap_or(Value::Null);
                let mut a = ask(AskKind::Permission, "Permissions", json!({ "permissions": asked, "description": str_of(p, "reason") }));
                a.suggestions = json!([always_choice(json!("session"), "Allow for this session", "this access, until this session ends")]);
                (Waiting::Permissions { asked }, a)
            }
            "item/tool/requestUserInput" => {
                let qs = p.get("questions").and_then(Value::as_array).cloned().unwrap_or_default();
                let ids = qs.iter().map(|q| (str_of(q, "question"), str_of(q, "id"))).collect();
                let questions: Vec<Value> = qs.iter().map(|q| json!({ "question": str_of(q, "question"), "header": str_of(q, "header"), "options": q.get("options").cloned().unwrap_or(json!([])), "multiSelect": false })).collect();
                (Waiting::Questions(ids), ask(AskKind::Question, "AskUserQuestion", json!({ "questions": questions })))
            }
            "mcpServer/elicitation/request" if p.get("requestedSchema").is_some() => {
                let mut a = ask(AskKind::Input, "", Value::Null);
                a.server = str_of(p, "serverName");
                a.message = str_of(p, "message");
                a.form = p.get("requestedSchema").cloned().unwrap_or(Value::Null);
                (Waiting::Form, a)
            }
            _ => {
                let refusal = json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": format!("Cue can't answer a “{method}” request") } });
                return (vec![], vec![refusal.to_string()]);
            }
        };
        self.waiting.insert(key, waiting);
        (vec![HostedEvent::Ask(a)], vec![])
    }
}

impl Protocol for Codex {
    fn opening(&mut self) -> Vec<String> {
        vec![self.request("initialize", json!({ "clientInfo": { "name": "cue", "title": "Cue", "version": env!("CARGO_PKG_VERSION") } }), Asked::Setup)]
    }

    fn read(&mut self, line: &str) -> (Vec<HostedEvent>, Vec<String>) {
        let Ok(v) = serde_json::from_str::<Value>(line) else { return (vec![], vec![]) };
        match (v.get("id"), v.get("method").and_then(Value::as_str)) {
            (Some(id), Some(method)) => self.asked(&id.clone(), method, v.get("params").unwrap_or(&Value::Null)),
            (None, Some(method)) => {
                let events = self.notified(method, v.get("params").unwrap_or(&Value::Null));
                (events, self.send_held())
            }
            (Some(_), None) => {
                // Compact turned down: what waited for it goes now.
                let (events, mut lines) = self.answered(&v);
                lines.extend(self.send_held());
                (events, lines)
            }
            (None, None) => (vec![], vec![]),
        }
    }

    fn message(&mut self, text: &str) -> Vec<String> {
        self.message_with_images(text, &[], None)
    }

    /// Pictures go in its input as pictures, so its model sees them (their paths stay in the words too).
    fn message_with_images(&mut self, text: &str, images: &[super::Image], model: Option<&str>) -> Vec<String> {
        if let Some(m) = model {
            self.model = Some(m.to_string());
        }
        let images: Vec<Value> = images.iter().map(image_input).collect();
        match self.thread.clone() {
            // Codex compacting, or about to: no turn to steer into, and one started now would be taken for the
            // compaction's, so it goes as a turn of its own once that's done (send_held).
            Some(thread) if !self.compacting_now() => vec![self.send(&thread, text, &images)],
            _ => {
                self.held.push((text.to_string(), images));
                vec![]
            }
        }
    }

    fn answer(&mut self, request_id: &str, a: &Answer) -> Result<Vec<String>, String> {
        let waiting = self.waiting.remove(request_id).ok_or("that request isn't waiting for an answer (answered already?)")?;
        let id: Value = serde_json::from_str(request_id).unwrap_or(json!(request_id));
        let result = answer_for(waiting, a);
        let mut lines = vec![json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string()];
        // "Do this instead": Codex takes no words with a decline, so they follow as more for its turn.
        if let (Answer::Decision(d), Some(thread)) = (a, self.thread.clone()) {
            if let Some(instead) = d.message.as_deref().filter(|m| d.behavior == "deny" && !m.trim().is_empty()) {
                lines.push(self.send(&thread, instead, &[]));
            }
        }
        Ok(lines)
    }

    fn interrupt(&mut self) -> Vec<String> {
        // Stop stops a compaction too (its end says it was stopped, not failed: compaction_ended).
        let (Some(thread), Some(turn)) = (self.thread.clone(), self.turn.clone().or_else(|| self.compaction.clone())) else { return vec![] };
        self.stopped = true;
        vec![self.request("turn/interrupt", json!({ "threadId": thread, "turnId": turn }), Asked::Other)]
    }

    fn in_turn(&self) -> bool {
        self.turn.is_some()
    }

    /// Its process is gone: nothing waits, nothing compacts, and your messages it still held never went.
    fn gone(&mut self) -> Vec<String> {
        self.waiting.clear();
        self.asked.clear();
        self.compact_asked = false;
        self.compact_late = false;
        self.compaction = None;
        self.compacting = false;
        self.summarized = false;
        self.starts_pending = 0;
        std::mem::take(&mut self.held).into_iter().map(|(text, _)| text).collect()
    }

    fn wrote(&mut self, line: &str) {
        let Ok(v) = serde_json::from_str::<Value>(line) else { return };
        match (v.get("id"), v.get("method").and_then(Value::as_str)) {
            // A request of Cue's: what it was, so Codex's answer to it is read as it was then.
            (Some(id), Some(method)) => {
                let Some(n) = id.as_u64() else { return };
                // One this protocol made or has seen already: a machine's host logs Cue's own writes and they are read
                // back (remote.rs), so it isn't counted again (its answer may even have come and gone).
                if n > 0 && n <= self.next_request {
                    return;
                }
                self.next_request = self.next_request.max(n);
                let what = match method {
                    "initialize" => Asked::Setup,
                    "config/read" => Asked::Config,
                    "hooks/list" => Asked::Hooks,
                    "thread/start" | "thread/resume" | "thread/fork" => Asked::Open,
                    "thread/compact/start" => {
                        self.compact_asked = true;
                        Asked::Compact
                    }
                    "turn/start" => {
                        self.starts_pending += 1;
                        if let Some(model) = v.pointer("/params/model").and_then(Value::as_str) {
                            self.model = Some(model.to_string());
                        }
                        Asked::Message(v.pointer("/params/input/0/text").and_then(Value::as_str).unwrap_or_default().to_string())
                    }
                    "turn/steer" => Asked::Steer(v.pointer("/params/input/0/text").and_then(Value::as_str).unwrap_or_default().to_string(), v.pointer("/params/input").cloned().unwrap_or(Value::Null)),
                    "turn/interrupt" => {
                        self.stopped = true;
                        Asked::Other
                    }
                    _ => Asked::Other,
                };
                self.asked.insert(n, what);
            }
            // Cue's answer to a request of Codex's.
            (Some(id), None) => {
                self.waiting.remove(&id.to_string());
            }
            _ => {}
        }
    }

    fn waits_on(&self, request_id: &str) -> bool {
        self.waiting.contains_key(request_id)
    }

    fn message_with_model(&mut self, text: &str, model: &str) -> Vec<String> {
        self.model = Some(model.to_string());
        self.message(text)
    }

    fn refuses(&self, body: &Value) -> Option<String> {
        if body["method"] != "thread/compact/start" {
            return None;
        }
        if self.compacting_now() {
            return Some("it's compacting already: do this once it's done".into());
        }
        // A message sent, its turn not begun yet: Codex's next turn/started is the message's, not a compaction's.
        (self.starts_pending > 0).then(|| "your last message hasn't started yet, so try again in a moment".into())
    }

    fn control(&mut self, body: Value) -> Option<(String, Vec<String>)> {
        let method = body["method"].as_str()?;
        let mut params = body.get("params").cloned().unwrap_or_else(|| json!({}));
        if !CONTROLS.contains(&method) {
            return None;
        }
        if method.starts_with("thread/") || method.starts_with("mcpServer") {
            params["threadId"] = json!(self.thread.clone()?);
        }
        // One Compact at a time: another asked while one is on its way or running would be a second summary. Nor
        // while a message's turn is still to start: its turn/started would be taken for the compaction's (`refuses`).
        if method == "thread/compact/start" && (self.compacting_now() || self.starts_pending > 0) {
            return None;
        }
        let what = if method == "thread/compact/start" {
            self.compact_asked = true;
            Asked::Compact
        } else {
            Asked::Other
        };
        let line = self.request(method, params, what);
        Some((self.next_request.to_string(), vec![line]))
    }

    /// Compact taken (or still on its way) but its turn never began: your messages held for it go now, in order. One
    /// whose turn has begun is under way, and ends by itself.
    fn compact_overdue(&mut self) -> Vec<(String, String)> {
        if !self.compact_asked || self.compaction.is_some() {
            return vec![];
        }
        self.give_up_compact();
        self.send_held_said()
    }

    fn session_id(&self) -> Option<String> {
        self.thread.clone()
    }

    fn ready(&self) -> bool {
        self.thread.is_some()
    }

    fn transcript(&self) -> Option<String> {
        self.transcript.clone()
    }
}

/// + New's permission choice as Codex's approval policy and sandbox; none: as Codex's own config has them (a
/// resume). Ask asks before any command Codex doesn't know to be safe and before any edit, whatever your config's
/// default, as Ask does for Claude Code; what you allow can then write in its folder (Codex's default sandbox is
/// read-only, where an allowed `touch` was refused: #1713's real run).
fn permissions(perm: &str) -> (Option<&'static str>, Option<&'static str>) {
    match perm {
        "ask" => (Some("untrusted"), Some("workspace-write")),
        "edits" => (None, Some("workspace-write")),
        "skip" => (Some("never"), Some("danger-full-access")),
        _ => (None, None),
    }
}

/// Your answer as the request takes it.
fn answer_for(waiting: Waiting, a: &Answer) -> Value {
    let decision = match a {
        Answer::Decision(d) => d.behavior.as_str(),
        Answer::Input { action: InputAction::Accept, .. } => "allow",
        Answer::Input { .. } => "deny",
    };
    let allow = decision != "deny";
    match waiting {
        Waiting::Command { decisions, always } => {
            let d = match picked_always(decision, a, &always) {
                Some(d) => d,
                None if allow => json!("accept"),
                None if offers(&decisions, &json!("decline")) => json!("decline"),
                None => json!("cancel"),
            };
            json!({ "decision": d })
        }
        Waiting::FileChange { always } => json!({ "decision": picked_always(decision, a, &always).unwrap_or_else(|| json!(if allow { "accept" } else { "decline" })) }),
        Waiting::Permissions { asked } => json!({ "permissions": if allow { asked } else { json!({}) }, "scope": if decision == "allow_always" { "session" } else { "turn" } }),
        Waiting::Questions(ids) => {
            let picked = match a {
                Answer::Decision(d) => d.answers.clone().unwrap_or(Value::Null),
                _ => Value::Null,
            };
            let answers: serde_json::Map<String, Value> = ids.iter().filter_map(|(q, id)| picked.get(q).and_then(Value::as_str).map(|ans| (id.clone(), json!({ "answers": [ans] })))).collect();
            json!({ "answers": answers })
        }
        Waiting::Form => match a {
            Answer::Input { action, content } => json!({ "action": match action { InputAction::Accept => "accept", InputAction::Decline => "decline", InputAction::Cancel => "cancel" }, "content": content }),
            _ => json!({ "action": if allow { "accept" } else { "decline" } }),
        },
    }
}

/// Codex offers `d`: it's in its `availableDecisions`, or it listed none (an older Codex), which takes them all.
fn offers(decisions: &[Value], d: &Value) -> bool {
    decisions.is_empty() || decisions.contains(d)
}

/// One of a card's "Always…" choices: its words, and the decision it sends Codex.
fn always_choice(decision: Value, title: &str, scope: &str) -> Value {
    json!({ "type": "codex", "decision": decision, "title": title, "where": scope })
}

/// A command's "Always…" choices: this command for the session, a rule for every command starting the same way
/// (Codex keeps it in its rules, for every Codex session), a site it may reach; each only when Codex offers it.
fn command_always(decisions: &[Value], amendment: Option<Value>) -> Vec<Value> {
    let mut out = vec![];
    if offers(decisions, &json!("acceptForSession")) {
        out.push(always_choice(json!("acceptForSession"), "Allow for this session", "this command, until this session ends"));
    }
    let listed = decisions.iter().find(|d| d.get("acceptWithExecpolicyAmendment").is_some()).cloned();
    let rule = listed.or_else(|| amendment.filter(|_| decisions.is_empty()).map(|a| json!({ "acceptWithExecpolicyAmendment": { "execpolicy_amendment": a } })));
    if let Some(rule) = rule {
        let words: Vec<&str> = rule.pointer("/acceptWithExecpolicyAmendment/execpolicy_amendment").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
        let start = rule_start(&words);
        let title = if start.is_empty() { "Always allow this kind".to_string() } else { format!("Always allow “{start} …”") };
        out.push(always_choice(rule, &title, "commands starting this way, in every Codex session"));
    }
    // A site to reach: a rule allowing it (one denying it isn't an "Always allow").
    for d in decisions.iter().filter(|d| d.pointer("/applyNetworkPolicyAmendment/network_policy_amendment/action").and_then(Value::as_str) == Some("allow")) {
        let host = d.pointer("/applyNetworkPolicyAmendment/network_policy_amendment/host").and_then(Value::as_str).unwrap_or("this site");
        out.push(always_choice(d.clone(), &format!("Always allow {host}"), "this site, in every Codex session"));
    }
    out
}

/// How a rule's command starts, short enough for one line of the menu: without the shell Codex wraps it in
/// (`/bin/zsh -lc …`), its first line, its first 40 characters. A rule Codex proposes can be a whole script.
fn rule_start(words: &[&str]) -> String {
    let words = match words {
        [shell, "-lc" | "-c", rest @ ..] if is_shell(shell) && !rest.is_empty() => rest,
        _ => words,
    };
    let joined = words.join(" ");
    let line = joined.lines().next().unwrap_or("").trim();
    match line.char_indices().nth(40) {
        Some((cut, _)) => line[..cut].trim_end().to_string(),
        None => line.to_string(),
    }
}

/// The decision an "Always…" answer sends: the choice picked, when it's one this card offered; with none picked,
/// its most lasting one. None when the answer isn't an "Always…" or the card has none.
fn picked_always(decision: &str, a: &Answer, always: &[Value]) -> Option<Value> {
    if decision != "allow_always" {
        return None;
    }
    let picked = match a {
        Answer::Decision(d) => d.permission.as_ref().and_then(|p| always.iter().find(|c| c["decision"] == p["decision"])),
        _ => None,
    };
    picked.or(always.last()).map(|c| c["decision"].clone())
}

/// A command as you'd type it: Codex runs each through `zsh -lc '…'`; the script inside is what it runs, all of it
/// (never Codex's `commandActions`, which name only its parts: Cue answers from these words). Anything else whole.
fn shell_command(v: &Value) -> String {
    let (line, words) = match v.get("command") {
        // Its words as a list: joined as you'd type them, each quoted where it needs to be (`rm 'a b'`).
        Some(Value::Array(a)) => {
            let words: Vec<String> = a.iter().filter_map(Value::as_str).map(str::to_string).collect();
            (words.iter().map(|w| shell_quote(w)).collect::<Vec<_>>().join(" "), Some(words))
        }
        _ => {
            let line = str_of(v, "command");
            let words = shell_words(&line);
            (line, words)
        }
    };
    match words.as_deref() {
        Some([shell, flag, script]) if is_shell(shell) && (flag == "-lc" || flag == "-c") => script.clone(),
        _ => line,
    }
}

/// A shell Codex runs a script through: by its exact name, wherever it is (`/bin/zsh`), so `ssh` or `push` never is.
fn is_shell(program: &str) -> bool {
    matches!(program.rsplit('/').next(), Some("sh" | "bash" | "zsh" | "dash" | "ksh" | "fish"))
}

/// A word as a shell takes it back: as it is when it's plain, else in single quotes (a `'` in it as `'\''`).
fn shell_quote(word: &str) -> String {
    let plain = !word.is_empty() && word.chars().all(|c| c.is_ascii_alphanumeric() || "_-./:=@%+,".contains(c));
    if plain { word.to_string() } else { format!("'{}'", word.replace('\'', "'\\''")) }
}

/// A command line's words as a POSIX shell reads them, quotes and backslashes taken away. None: it doesn't read
/// (a quote left open, a backslash at the end), or it's more than words: anything outside quotes that a shell acts
/// on (`;` `&` `|` `<` `>` `(` `)` a backquote, `$`, a glob, `~`, `#`, a newline), or a `$` or backquote inside
/// double quotes. Then the card shows the line whole: `zsh -lc 'a';rm` never shows as `a;rm`.
fn shell_words(line: &str) -> Option<Vec<String>> {
    let mut words = vec![];
    let mut word: Option<String> = None;
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            ';' | '&' | '|' | '<' | '>' | '(' | ')' | '`' | '$' | '*' | '?' | '[' | '{' | '}' | '~' | '#' | '\n' => return None,
            c if c.is_whitespace() => words.extend(word.take()),
            '\'' => {
                let w = word.get_or_insert_with(String::new);
                loop {
                    match chars.next()? {
                        '\'' => break,
                        c => w.push(c),
                    }
                }
            }
            '"' => {
                let w = word.get_or_insert_with(String::new);
                loop {
                    match chars.next()? {
                        '"' => break,
                        '\\' => match chars.next()? {
                            '\n' => {}
                            n @ ('"' | '\\' | '$' | '`') => w.push(n),
                            n => {
                                w.push('\\');
                                w.push(n);
                            }
                        },
                        '$' | '`' => return None,
                        c => w.push(c),
                    }
                }
            }
            '\\' => match chars.next()? {
                '\n' => {}
                n => word.get_or_insert_with(String::new).push(n),
            },
            c => word.get_or_insert_with(String::new).push(c),
        }
    }
    words.extend(word);
    Some(words)
}

/// A file change as a card's input: the first file it touches, every file it touches, the change to each, and each
/// file's kind of change (`changes`: its path, `add` | `delete` | `update`, and where a moved one lands).
fn patch_input(changes: &Value) -> Value {
    let list: Vec<&Value> = changes.as_array().into_iter().flatten().collect();
    let first = list.first().map(|c| str_of(c, "path")).unwrap_or_default();
    let patch = list.iter().map(|c| format!("--- {}\n{}", str_of(c, "path"), str_of(c, "diff"))).collect::<Vec<_>>().join("\n");
    // A move (`update` with a `move_path`) touches where the file lands too: the guard checks both.
    let mut files = vec![];
    let mut each = vec![];
    for c in &list {
        let path = str_of(c, "path");
        // Codex says it as `{"type": "update", …}`; a bare word taken as it is.
        let kind = c.get("kind").and_then(|k| k.get("type").or(Some(k))).and_then(Value::as_str).unwrap_or_default();
        let mut one = json!({ "path": path, "kind": kind });
        files.push(path);
        if let Some(to) = c.pointer("/kind/move_path").or_else(|| c.pointer("/kind/movePath")).and_then(Value::as_str).filter(|t| !t.is_empty()) {
            one["move_path"] = json!(to);
            files.push(to.to_string());
        }
        each.push(one);
    }
    json!({ "file_path": first, "files": files, "changes": each, "patch": patch })
}

fn str_of(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or_default().to_string()
}
