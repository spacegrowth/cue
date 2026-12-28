//! Pi's RPC mode (`pi --mode rpc`): JSON lines both ways. Cue writes `prompt` (with `streamingBehavior:
//! "steer"`, so a message mid-turn is read at Pi's next step, as Claude reads one) and `abort`; Pi writes its
//! session events and the dialogs its extensions open. Read leniently: events and fields this code doesn't know
//! are left alone.
//!
//! Pi has no permission prompts of its own. Cue's Pi extension (pi/cue.ts) is its gate: hosted, it asks through
//! one of Pi's own dialogs (titled `cue:ask`, the ask as JSON, answered with the decision as JSON), so the ask
//! arrives here with everything else Pi writes: a permission or question card, as for a terminal Pi. Any other
//! extension's dialog (a choice, yes or no, a line to type) becomes a card too: a question, or a form with one
//! field.

use super::protocol::Protocol;
use super::{Answer, Ask, AskKind, HostedEvent, InputAction};
use serde_json::{json, Value};
use std::collections::HashMap;

/// The dialogs Pi waits on an answer for; its other extension calls (a status line, a notice) ask nothing.
const DIALOGS: [&str; 4] = ["select", "confirm", "input", "editor"];
/// The title of the dialog Cue's extension asks with (its placeholder: the ask).
const CUE_ASK: &str = "cue:ask";
/// The id of Cue's opening `get_state`: its answer names the conversation file.
const STATE: &str = "cue-state";

#[derive(Default)]
pub(super) struct Pi {
    in_turn: bool,
    /// A message of yours started or joined this turn.
    prompted: bool,
    /// What it last said, and why its last reply failed (if it did): a turn's end says them.
    last_said: String,
    failure: Option<String>,
    /// You stopped this turn: Pi ends the reply it cut off as an error ("This operation was aborted"), which is
    /// your stop, not a failure.
    stopped: bool,
    /// What its replies cost so far, in dollars, since it started.
    cost: f64,
    /// Dialogs waiting for your answer, by request id.
    dialogs: HashMap<String, Dialog>,
    /// Your messages Pi hasn't said it accepted yet, by request id.
    sent: HashMap<String, String>,
    next_request: u64,
    /// Pi answered the opening `get_state` (#1678), and the conversation file it named (Pi writes it with its
    /// first reply, so it may not be there yet).
    stated: bool,
    session_file: Option<String>,
    /// Its MCP servers as Cue's extension last said them (#1712: its status line `cue:mcp`), and Cue's asks of them
    /// waiting for Pi's "done", by request id (each answered with the servers as said by then).
    mcp: Option<Value>,
    mcp_asks: std::collections::HashSet<String>,
    /// What you allowed for this session on a card's "Always…" (`always_key`): asked again, allowed at once.
    always: std::collections::HashSet<String>,
    /// Each numbered line this protocol wrote, by its id (`cue-<n>`): a machine's host logs it and Cue reads it back
    /// (remote.rs), maybe more than once, and it was counted as it went. Not by number alone: a log read after Cue
    /// restarts can hold a Pi's earlier run and its run since (numbered from cue-1 again), and every line of both
    /// counts; its numbers then go on past the highest. Kept as a hash of the line, for the last `COUNTED_KEPT` ids
    /// (oldest first in `counted_order`): a read-back comes within moments, never hundreds of lines later.
    counted: HashMap<String, u64>,
    counted_order: std::collections::VecDeque<String>,
}

/// How many of its own lines' ids the protocol remembers for their read-back (`counted`).
const COUNTED_KEPT: usize = 512;

/// A line's hash, as `counted` keeps it.
fn line_hash(line: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    line.hash(&mut h);
    h.finish()
}

/// The status line Cue's Pi extension says its MCP servers' state on (pi/cue.ts `MCP_STATUS`).
const MCP_STATUS: &str = "cue:mcp";
/// The extension's command Cue asks about MCP servers with (pi/cue.ts): Pi runs it at once, even mid-turn, and
/// answers once it's done, after the status line it said.
const MCP_COMMAND: &str = "/cue-mcp";

impl Pi {
    fn request_id(&mut self) -> String {
        self.next_request += 1;
        format!("cue-{}", self.next_request)
    }

    /// A numbered line of Cue's, as written: counted now, so read back from a machine's log it isn't again (`wrote`).
    fn counts(&mut self, line: Value) -> String {
        let text = line.to_string();
        if let Some(id) = str_of(&line, "id") {
            if self.counted.insert(id.clone(), line_hash(&text)).is_none() {
                self.counted_order.push_back(id);
            }
            while self.counted_order.len() > COUNTED_KEPT {
                if let Some(old) = self.counted_order.pop_front() {
                    self.counted.remove(&old);
                }
            }
        }
        text
    }

    fn turn_ended(&mut self) -> Vec<HostedEvent> {
        let unprompted = !std::mem::replace(&mut self.prompted, false);
        self.in_turn = false;
        let failure = self.failure.take().filter(|_| !std::mem::replace(&mut self.stopped, false));
        let said = std::mem::take(&mut self.last_said);
        // Out of usage (#2050): said as the usage limit it is, as Claude's API error says one.
        let limit = failure.as_ref().filter(|f| super::agent_retry::pi_out_of_usage(f)).map(|f| HostedEvent::ApiError { error: "rate_limit".into(), text: f.clone() });
        limit.into_iter().chain([HostedEvent::TurnEnded { failed: failure.is_some(), text: failure.unwrap_or(said), cost_usd: self.cost, unprompted }]).collect()
    }

    /// A message it finished: yours (taken), or its reply (what it said and the tools it called).
    fn message_end(&mut self, m: &Value) -> Vec<HostedEvent> {
        let content = m.get("content").unwrap_or(&Value::Null);
        match m.get("role").and_then(Value::as_str) {
            Some("user") => {
                self.prompted = true;
                vec![HostedEvent::Taken { text: text_of(content) }]
            }
            Some("assistant") => {
                self.cost += m.pointer("/usage/cost/total").and_then(Value::as_f64).unwrap_or(0.0);
                if m.get("stopReason").and_then(Value::as_str) == Some("error") {
                    self.failure = Some(str_of(m, "errorMessage").unwrap_or_else(|| "Pi's reply failed".into()));
                }
                let said = text_of(content);
                if !said.trim().is_empty() {
                    self.last_said = said;
                }
                blocks(content).filter_map(reply_part).collect()
            }
            _ => vec![],
        }
    }

    /// Pi's answer to a message of yours: accepted (it's read as Pi's events say), or turned down, with why.
    fn response(&mut self, v: &Value) -> Vec<HostedEvent> {
        if str_of(v, "command").as_deref() == Some("get_state") {
            self.stated = true;
            self.session_file = v.pointer("/data/sessionFile").and_then(Value::as_str).filter(|f| !f.is_empty()).map(str::to_string).or(self.session_file.take());
            return vec![];
        }
        let Some(text) = str_of(v, "id").and_then(|id| self.sent.remove(&id)) else { return vec![] };
        if v.get("success").and_then(Value::as_bool) != Some(false) {
            return vec![];
        }
        let why = str_of(v, "error").unwrap_or_else(|| "Pi turned it down".into());
        vec![HostedEvent::NotTaken { text, why: why.lines().next().unwrap_or_default().to_string() }]
    }

    /// An extension's dialog: a card, kept until it's answered; and what's written back at once (a permission you
    /// allowed for this session, answered yes, with no card).
    fn dialog(&mut self, v: &Value) -> (Vec<HostedEvent>, Vec<String>) {
        let method = str_of(v, "method").unwrap_or_default();
        if method == "setStatus" && str_of(v, "statusKey").as_deref() == Some(MCP_STATUS) {
            self.mcp = str_of(v, "statusText").and_then(|t| serde_json::from_str(&t).ok());
            return (vec![], vec![]);
        }
        if !DIALOGS.contains(&method.as_str()) {
            return (vec![], vec![]);
        }
        let id = str_of(v, "id").unwrap_or_default();
        let title = str_of(v, "title").unwrap_or_else(|| "Pi asks you".into());
        if let Some(mut ask) = (method == "input" && title == CUE_ASK).then(|| cue_ask(&id, v)).flatten() {
            let key = always_key(&ask);
            if key.as_ref().is_some_and(|k| self.always.contains(k)) {
                let yes = Answer::Decision(crate::model::Decision { behavior: "allow".into(), ..Default::default() });
                return (vec![], vec![cue_answer(&id, &yes).to_string()]);
            }
            if let Some(k) = &key {
                ask.suggestions = json!([{ "type": "pi", "title": "Allow for this session", "where": always_where(k) }]);
            }
            self.dialogs.insert(id, Dialog::Cue { always: key });
            return (vec![HostedEvent::Ask(ask)], vec![]);
        }
        let options: Vec<String> = match method.as_str() {
            "select" => v.get("options").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect(),
            "confirm" => vec!["Yes".into(), "No".into()],
            _ => vec![],
        };
        self.dialogs.insert(id.clone(), Dialog::Other { method, options: options.clone() });
        (vec![HostedEvent::Ask(dialog_ask(id, title, &options))], vec![])
    }
}

impl Protocol for Pi {
    /// Where Pi keeps the conversation: asked first, so a start knows it (log_paths.rs, the Desk, Delete).
    fn opening(&mut self) -> Vec<String> {
        vec![json!({ "id": STATE, "type": "get_state" }).to_string()]
    }

    /// Open once Pi has answered the opening, so a start reports the conversation file with it.
    fn ready(&self) -> bool {
        self.stated
    }

    fn transcript(&self) -> Option<String> {
        self.session_file.clone()
    }

    fn read(&mut self, line: &str) -> (Vec<HostedEvent>, Vec<String>) {
        let Ok(v) = serde_json::from_str::<Value>(line) else { return (vec![], vec![]) };
        if v.get("type").and_then(Value::as_str) == Some("extension_ui_request") {
            return self.dialog(&v);
        }
        let events = match v.get("type").and_then(Value::as_str).unwrap_or_default() {
            "agent_start" if !self.in_turn => {
                self.in_turn = true;
                vec![HostedEvent::TurnStarted]
            }
            "message_end" => self.message_end(v.get("message").unwrap_or(&Value::Null)),
            "tool_execution_end" => vec![HostedEvent::ToolResult {
                id: str_of(&v, "toolCallId").unwrap_or_default(),
                output: v.pointer("/result/content").cloned().unwrap_or(Value::Null),
                failed: v.get("isError").and_then(Value::as_bool).unwrap_or(false),
                agent: None,
            }],
            "agent_settled" if self.in_turn => self.turn_ended(),
            // Summarizing the conversation (Compact, or its context filled up): done with a summary, or stopped, or
            // failed (no summary: the Desk hands it off).
            "compaction_start" => vec![HostedEvent::Compacting { done: false }],
            "compaction_end" if v.get("result").is_some_and(|r| !r.is_null()) || v.get("aborted").and_then(Value::as_bool) == Some(true) => vec![HostedEvent::Compacting { done: true }],
            "compaction_end" => vec![HostedEvent::CompactFailed],
            "response" => self.response(&v),
            // Its provider's error, tried again (#2050): the error it got past isn't its turn's.
            "auto_retry_start" => {
                self.failure = None;
                vec![HostedEvent::Retrying(super::agent_retry::pi_retry(&v))]
            }
            "auto_retry_end" if v.get("success").and_then(Value::as_bool) == Some(true) => vec![HostedEvent::Live(super::Live::Thinking)],
            _ => vec![],
        };
        (events, vec![])
    }

    fn message(&mut self, text: &str) -> Vec<String> {
        self.message_with_images(text, &[], None)
    }

    /// Pictures go in the prompt as Pi's image blocks, so its model sees them. (Pi takes its model by `set_model`.)
    fn message_with_images(&mut self, text: &str, images: &[super::Image], _model: Option<&str>) -> Vec<String> {
        let id = self.request_id();
        self.sent.insert(id.clone(), text.to_string());
        let mut line = json!({ "id": id, "type": "prompt", "message": text, "streamingBehavior": "steer" });
        if !images.is_empty() {
            line["images"] = images.iter().map(|i| json!({ "type": "image", "data": i.data, "mimeType": i.mime })).collect();
        }
        vec![self.counts(line)]
    }

    /// One of Pi's own requests (`{"type": "compact"}`, `set_model`, `get_available_models`): its answer is the
    /// `response` with this id (driver.rs).
    /// `{"type": "cue_mcp", "ask": {…}}`: an ask of its MCP servers, as the extension's command (`MCP_COMMAND`).
    fn control(&mut self, mut body: Value) -> Option<(String, Vec<String>)> {
        let id = self.request_id();
        if body["type"] == "cue_mcp" {
            self.mcp_asks.insert(id.clone());
            let message = format!("{MCP_COMMAND} {}", body.get("ask").cloned().unwrap_or(json!({})));
            return Some((id.clone(), vec![self.counts(json!({ "id": id, "type": "prompt", "message": message }))]));
        }
        body["id"] = json!(id);
        Some((id, vec![self.counts(body)]))
    }

    /// An MCP ask is answered with its servers as the extension said them; one it never said (an extension without
    /// MCP: an older one) is an empty list.
    fn control_answer(&mut self, id: &str, said: Result<Value, String>) -> Result<Value, String> {
        if !self.mcp_asks.remove(id) {
            return said;
        }
        said.map(|_| self.mcp.clone().unwrap_or_else(|| json!({ "servers": [] })))
    }

    fn answer(&mut self, request_id: &str, a: &Answer) -> Result<Vec<String>, String> {
        let reply = match self.dialogs.remove(request_id).ok_or("that request isn't waiting for an answer (answered already?)")? {
            Dialog::Cue { always } => {
                if let (Some(k), Answer::Decision(d)) = (always, a) {
                    if d.behavior == "allow_always" {
                        self.always.insert(k);
                    }
                }
                cue_answer(request_id, a)
            }
            Dialog::Other { method, options } => dialog_answer(request_id, &method, &options, a),
        };
        Ok(vec![reply.to_string()])
    }

    fn interrupt(&mut self) -> Vec<String> {
        self.stopped = self.in_turn;
        let id = self.request_id();
        vec![self.counts(json!({ "id": id, "type": "abort" }))]
    }

    fn in_turn(&self) -> bool {
        self.in_turn
    }

    fn gone(&mut self) -> Vec<String> {
        self.dialogs.clear();
        self.sent.clear();
        vec![]
    }

    fn wrote(&mut self, line: &str) {
        let Ok(v) = serde_json::from_str::<Value>(line) else { return };
        let id = str_of(&v, "id").unwrap_or_default();
        let n = super::protocol::numbered(Some(&id));
        // One this protocol wrote (`counted`): a machine's host logs Cue's own writes and they're read back (remote.rs),
        // so it isn't counted again (an abort read back mid-turn would hide that turn's failure). Any other line of a
        // log counts, an earlier run's with the same number too.
        // Hashed as `counts` wrote it: parsed and written again, the same keys in the same order (preserve_order).
        if n > 0 && self.counted.get(&id) == Some(&line_hash(&v.to_string())) {
            return;
        }
        self.next_request = self.next_request.max(n);
        match v.get("type").and_then(Value::as_str).unwrap_or_default() {
            // An MCP ask of Cue's is no message of yours.
            "prompt" if !str_of(&v, "message").unwrap_or_default().starts_with(MCP_COMMAND) => {
                self.sent.insert(id, str_of(&v, "message").unwrap_or_default());
            }
            "abort" => self.stopped = self.in_turn,
            "extension_ui_response" => {
                self.dialogs.remove(&id);
            }
            _ => {}
        }
    }

    fn waits_on(&self, request_id: &str) -> bool {
        self.dialogs.contains_key(request_id)
    }
}

/// A dialog waiting for your answer.
enum Dialog {
    /// Cue's extension asking (its gate, or `ask_user`): answered with the decision. `always`: what an "Always…"
    /// answer allows for the rest of this session (a permission's `always_key`).
    Cue { always: Option<String> },
    /// Another extension's: answered as its `method` takes it, from the choices it offered.
    Other { method: String, options: Vec<String> },
}

/// What a permission's "Always…" allows for the session (Pi keeps no allow list of its own): a bash command, that
/// command exactly; another tool (an edit, a write, an MCP server's tool), every call of it. None for anything else.
fn always_key(ask: &Ask) -> Option<String> {
    if ask.kind != AskKind::Permission || ask.tool_name.is_empty() {
        return None;
    }
    Some(match ask.tool_name.as_str() {
        "bash" => format!("bash:{}", ask.input["command"].as_str()?),
        t => t.to_string(),
    })
}

/// Where an "Always…" choice reaches, as its card says it.
fn always_where(key: &str) -> String {
    match key.strip_prefix("bash:") {
        Some(_) => "this command, until this session ends".into(),
        None => format!("every {key} call, until this session ends"),
    }
}

/// What Cue's extension asks, from its dialog's placeholder: a permission for a tool call, or a question.
fn cue_ask(id: &str, v: &Value) -> Option<Ask> {
    let ask: Value = serde_json::from_str(&str_of(v, "placeholder")?).ok()?;
    let kind = match str_of(&ask, "kind")?.as_str() {
        "permission" => AskKind::Permission,
        "question" => AskKind::Question,
        "guard" => AskKind::Guard,
        _ => return None,
    };
    let input = ask.get("tool_input").cloned().unwrap_or(Value::Null);
    // A guard's branch: the one checked out in the session's folder, for a plain `git push`.
    let message = if kind == AskKind::Guard { str_of(&ask, "branch").unwrap_or_default() } else { String::new() };
    Some(Ask { request_id: id.into(), kind, tool_name: str_of(&ask, "tool_name")?, input, suggestions: json!([]), agent_id: String::new(), tool_use_id: String::new(), server: String::new(), message, form: Value::Null })
}

/// Your answer to Cue's extension: the decision as JSON (it reads anything else as a denial).
fn cue_answer(id: &str, a: &Answer) -> Value {
    let decision = match a {
        Answer::Decision(d) => serde_json::to_value(d).unwrap_or(Value::Null),
        _ => json!({ "behavior": "deny" }),
    };
    json!({ "type": "extension_ui_response", "id": id, "value": decision.to_string() })
}

/// A block of its reply: what it said, or a tool it called.
fn reply_part(b: &Value) -> Option<HostedEvent> {
    match b.get("type").and_then(Value::as_str) {
        Some("text") => str_of(b, "text").filter(|t| !t.trim().is_empty()).map(|text| HostedEvent::Said { text, agent: None }),
        Some("toolCall") => Some(HostedEvent::ToolCall {
            id: str_of(b, "id").unwrap_or_default(),
            name: str_of(b, "name").unwrap_or_default(),
            input: b.get("arguments").cloned().unwrap_or(Value::Null),
            agent: None,
        }),
        _ => None,
    }
}

/// A dialog as a card: a choice (or yes or no) as a question with those options, anything else as a form with
/// one line to fill in.
fn dialog_ask(id: String, title: String, options: &[String]) -> Ask {
    let (kind, tool_name, input, form) = if options.is_empty() {
        (AskKind::Input, String::new(), Value::Null, json!({ "type": "object", "required": ["value"], "properties": { "value": { "type": "string", "title": "Your answer" } } }))
    } else {
        let question = json!({ "question": title, "options": options.iter().map(|o| json!({ "label": o })).collect::<Vec<_>>(), "multiSelect": false });
        (AskKind::Question, "AskUserQuestion".to_string(), json!({ "questions": [question] }), Value::Null)
    };
    Ask { request_id: id, kind, tool_name, input, suggestions: json!([]), agent_id: String::new(), tool_use_id: String::new(), server: "Pi".into(), message: title, form }
}

/// Your answer, as the dialog `method` takes it: the option you picked, yes or no, what you typed; a dialog you
/// declined or let go is cancelled (the extension decides what that means).
fn dialog_answer(id: &str, method: &str, options: &[String], a: &Answer) -> Value {
    let cancelled = json!({ "type": "extension_ui_response", "id": id, "cancelled": true });
    match a {
        Answer::Decision(d) if d.behavior != "deny" => {
            let picked = d.answers.as_ref().and_then(Value::as_object).and_then(|m| m.values().next()).and_then(Value::as_str).map(str::to_string);
            match (method, picked) {
                ("confirm", Some(p)) => json!({ "type": "extension_ui_response", "id": id, "confirmed": p == "Yes" }),
                (_, Some(p)) if options.contains(&p) => json!({ "type": "extension_ui_response", "id": id, "value": p }),
                _ => cancelled,
            }
        }
        Answer::Input { action: InputAction::Accept, content } => match content.get("value").and_then(Value::as_str) {
            Some(typed) => json!({ "type": "extension_ui_response", "id": id, "value": typed }),
            None => cancelled,
        },
        _ => cancelled,
    }
}

fn str_of(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_string)
}

fn blocks(content: &Value) -> impl Iterator<Item = &Value> {
    content.as_array().into_iter().flatten()
}

/// A message's words: its text, or its text blocks joined.
fn text_of(content: &Value) -> String {
    match content {
        Value::String(s) => s.clone(),
        _ => blocks(content).filter(|b| b.get("type").and_then(Value::as_str) == Some("text")).filter_map(|b| b.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join("\n"),
    }
}
