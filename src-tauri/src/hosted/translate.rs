//! Claude's lines (wire::Inbound) as what Cue cares about (HostedEvent). Pure: no process, no time, so
//! every case is a test over recorded lines (translate_tests.rs). It keeps the little a single line can't
//! say on its own: whether the session already said it started, whether a turn is under way, and whether
//! anything of yours started it.

use super::wire::Inbound;
use super::{Ask, AskKind, HostedEvent};
use serde_json::Value;

/// A `rate_limit_event`'s windows as the status line's `rate_limits` (utilization 0–1 → a percentage).
/// It carries `unifiedWindows` with both; an older one only the window it's about (`rateLimitType`).
/// None when it says no numbers.
fn rates(v: &Value) -> Option<HostedEvent> {
    if v.get("type").and_then(Value::as_str) != Some("rate_limit_event") {
        return None;
    }
    let info = v.get("rate_limit_info")?;
    let window = |w: &Value| -> Option<Value> {
        let pct = w.get("utilization")?.as_f64()? * 100.0;
        Some(serde_json::json!({ "used_percentage": pct, "resets_at": w.get("resetsAt").and_then(Value::as_u64) }))
    };
    let mut rl = serde_json::Map::new();
    for k in ["five_hour", "seven_day"] {
        let w = info.pointer(&format!("/unifiedWindows/{k}")).or_else(|| (info.get("rateLimitType").and_then(Value::as_str) == Some(k)).then_some(info));
        if let Some(w) = w.and_then(window) {
            rl.insert(k.to_string(), w);
        }
    }
    // Without `unifiedWindows` it names only its own window: the others may still apply.
    if !rl.is_empty() && info.get("unifiedWindows").is_none() {
        rl.insert("partial".to_string(), Value::Bool(true));
    }
    (!rl.is_empty()).then(|| HostedEvent::Rates(Value::Object(rl)))
}

/// A `prompt_suggestion` line: what you'd likely type next, said after a turn ends (only when there's an obvious one).
fn suggested(v: &Value) -> Option<HostedEvent> {
    if v.get("type").and_then(Value::as_str) != Some("prompt_suggestion") {
        return None;
    }
    let text = v.get("suggestion").and_then(Value::as_str)?.trim();
    (!text.is_empty()).then(|| HostedEvent::Suggested { text: text.to_string() })
}

/// Claude's tool for questions with choices, and the one a sandboxed command asks network access through.
const QUESTION_TOOL: &str = "AskUserQuestion";
const NETWORK_TOOL: &str = "SandboxNetworkAccess";

#[derive(Default)]
pub struct Translator {
    started: bool,
    in_turn: bool,
    /// A message of yours was taken since the last turn ended.
    prompted: bool,
    /// A compaction between turns is done and its closing lines are coming (#1384): a start line, the summary it
    /// carries on with and a result. Not a turn of a message: its start reads nothing of yours, and it is said done
    /// only with that result, so nothing is sent to it before its closing lines are out. Its result is no turn's end
    /// either (#1389): an empty one, read by Cue as the end of a reply turn, brought the reply from before the
    /// compaction back as a new one.
    closing: bool,
    /// The closing lines went on to do something more (a step of its own): a turn after all, said to have started,
    /// and its result ends it.
    closing_turn: bool,
    /// What it's writing, and its model's window.
    live: super::live_blocks::LiveBlocks,
}

impl Translator {
    /// Whether a turn is under way (from your message, or Claude's first step, to its result).
    pub fn in_turn(&self) -> bool {
        self.in_turn
    }

    pub fn step(&mut self, line: &Inbound) -> Vec<HostedEvent> {
        match line {
            Inbound::Init(v) => {
                // Claude says it's starting a turn (it repeats this line every turn) as soon as it reads a
                // message while idle: never mid-turn, where a message is folded into the turn going on.
                let mut es = self.started(v);
                es.extend(self.live.on_model(&text(v, "model")));
                if !std::mem::replace(&mut self.in_turn, true) && !self.closing {
                    es.push(HostedEvent::TurnStarted);
                }
                es
            }
            Inbound::System(v) => match task(v).or_else(|| compacting(v)).or_else(|| retrying(v)) {
                // Done between turns: said with the result that closes it.
                Some(HostedEvent::Compacting { done: true }) if !self.in_turn => {
                    self.closing = true;
                    vec![]
                }
                e => e.into_iter().collect(),
            },
            Inbound::Assistant(v) => {
                // Its own lines only: a background agent's go on after its turn has ended (#787).
                let mut es = vec![];
                if parent(v).is_none() {
                    self.in_turn = true;
                    es.extend(self.a_turn_after_all());
                }
                es.extend(api_error(v).into_iter().chain(assistant(v)));
                es
            }
            Inbound::User(v) => self.user(v),
            // The compaction's own result: done now, and no turn ended (#1389), unless its closing lines did more.
            Inbound::Result(v) if std::mem::take(&mut self.closing) => {
                if std::mem::take(&mut self.closing_turn) {
                    return self.live.window(v).into_iter().chain([self.turn_ended(v), HostedEvent::Compacting { done: true }]).collect();
                }
                self.in_turn = false;
                self.prompted = false;
                vec![HostedEvent::Compacting { done: true }]
            }
            // Its window first: the turn's end works out how full its context is.
            Inbound::Result(v) => self.live.window(v).into_iter().chain([self.turn_ended(v)]).collect(),
            Inbound::Request { id, request } => self.a_turn_after_all().into_iter().chain([ask(id, request)]).collect(),
            // What it writes as a compaction closes isn't a turn's.
            Inbound::Other(v) if v.get("type").and_then(Value::as_str) == Some("stream_event") => self.live.step(v).filter(|_| !self.closing).into_iter().collect(),
            Inbound::Other(v) => rates(v).or_else(|| suggested(v)).into_iter().collect(),
            Inbound::Response(_) | Inbound::Text(_) => vec![],
        }
    }

    fn started(&mut self, v: &Value) -> Vec<HostedEvent> {
        if std::mem::replace(&mut self.started, true) {
            return vec![];
        }
        vec![HostedEvent::Started {
            session_id: text(v, "session_id"),
            model: text(v, "model"),
            slash_commands: names(v.get("slash_commands")),
            terminal_only: names(v.get("terminal_slash_commands")),
        }]
    }

    /// A compaction's closing lines that now do something more: a turn after all, said to have started now.
    fn a_turn_after_all(&mut self) -> Option<HostedEvent> {
        (self.closing && !std::mem::replace(&mut self.closing_turn, true)).then_some(HostedEvent::TurnStarted)
    }

    fn user(&mut self, v: &Value) -> Vec<HostedEvent> {
        let agent = parent(v);
        let content = v.pointer("/message/content").unwrap_or(&Value::Null);
        if v.get("isReplay").and_then(Value::as_bool) == Some(true) {
            // A compaction's closing lines repeat its own command back: nothing of yours taken (#1384), only the
            // command, run (a "/compact" you sent is settled by it, #1389).
            if self.closing && !self.closing_turn {
                return v.get("local_command_run").map(|run| {
                    let args = text(run, "args");
                    HostedEvent::CommandRan { text: format!("/{}{}{}", text(run, "command"), if args.is_empty() { "" } else { " " }, args) }
                }).into_iter().collect();
            }
            let mut es: Vec<HostedEvent> = vec![];
            self.in_turn = true;
            self.prompted = true;
            // A background task's finish notice comes back the same way, but nobody wrote it: no message taken
            // (a loop took one for yours and paused mid-round, #700).
            if v.pointer("/origin/kind").and_then(Value::as_str) == Some("task-notification") {
                return es;
            }
            es.push(HostedEvent::Taken { text: plain_text(content) });
            return es;
        }
        blocks(content)
            .filter(|b| b.get("type").and_then(Value::as_str) == Some("tool_result"))
            .map(|b| HostedEvent::ToolResult {
                id: text(b, "tool_use_id"),
                output: b.get("content").cloned().unwrap_or(Value::Null),
                failed: b.get("is_error").and_then(Value::as_bool).unwrap_or(false),
                agent: agent.clone(),
            })
            .collect()
    }

    fn turn_ended(&mut self, v: &Value) -> HostedEvent {
        let unprompted = !std::mem::replace(&mut self.prompted, false);
        self.in_turn = false;
        // A turn that failed before saying anything ("No conversation found…") has its reason in `errors`.
        let said = text(v, "result");
        let errors = || v.get("errors").and_then(Value::as_array).map(|e| e.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("; ")).unwrap_or_default();
        HostedEvent::TurnEnded {
            text: if said.is_empty() { errors() } else { said },
            failed: v.get("is_error").and_then(Value::as_bool).unwrap_or(false),
            cost_usd: v.get("total_cost_usd").and_then(Value::as_f64).unwrap_or(0.0),
            unprompted,
        }
    }
}

/// An assistant message: what it said and the tools it called, in order.
fn assistant(v: &Value) -> Vec<HostedEvent> {
    let agent = parent(v);
    blocks(v.pointer("/message/content").unwrap_or(&Value::Null))
        .filter_map(|b| match b.get("type").and_then(Value::as_str) {
            Some("text") => Some(HostedEvent::Said { text: text(b, "text"), agent: agent.clone() }),
            Some("tool_use") => Some(HostedEvent::ToolCall {
                id: text(b, "id"),
                name: text(b, "name"),
                input: b.get("input").cloned().unwrap_or(Value::Null),
                agent: agent.clone(),
            }),
            _ => None,
        })
        .collect()
}

/// An assistant line Claude wrote for an API error instead of a reply: its typed `error` beside the message (the
/// transcript's `isApiErrorMessage` line). Only the session's own, not an agent's inside it. A real reply can carry an
/// `error` too (cut off at its output limit): only one marked as an API error's, or a usage one, counts.
fn api_error(v: &Value) -> Option<HostedEvent> {
    let error = v.get("error").and_then(Value::as_str).filter(|e| !e.is_empty())?;
    let marked = v.get("is_api_error_message").and_then(Value::as_bool) == Some(true);
    if parent(v).is_some() || !(marked || matches!(error, "rate_limit" | "billing_error")) {
        return None;
    }
    let text = plain_text(v.pointer("/message/content").unwrap_or(&Value::Null));
    Some(HostedEvent::ApiError { error: error.to_string(), text })
}

/// A request that failed, tried again (`api_retry`: `attempt` of `max_retries`, the wait, the API's `error_status`, null
/// when it couldn't connect, and Claude's word for what failed: "overloaded", "rate_limit", "unknown"…).
fn retrying(v: &Value) -> Option<HostedEvent> {
    if text(v, "subtype") != "api_retry" {
        return None;
    }
    let n = |k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0);
    let (status, kind) = (n("error_status"), text(v, "error"));
    // No answer from the API at all is no connection; Claude names some failures without one (a rate limit it read).
    let network = status == 0 && !matches!(kind.as_str(), "overloaded" | "rate_limit" | "authentication_failed" | "billing_error");
    let now = crate::model::now_ms();
    Some(HostedEvent::Retrying(crate::logs::usage::Retry::new(kind, n("attempt"), n("max_retries"), now + n("retry_delay_ms"), network, status)))
}

/// A background agent's or task's own event (`task_started`, `task_progress`, …), kept whole.
fn task(v: &Value) -> Option<HostedEvent> {
    let what = text(v, "subtype");
    (what.starts_with("task_") || what == "background_tasks_changed").then(|| HostedEvent::Task { what, detail: v.clone() })
}

/// A `status` line about compacting: "compacting" as it starts; no status and a `compact_result` once it's done
/// ("success", else it failed).
fn compacting(v: &Value) -> Option<HostedEvent> {
    if text(v, "subtype") != "status" {
        return None;
    }
    match v.get("status").and_then(Value::as_str) {
        Some("compacting") => Some(HostedEvent::Compacting { done: false }),
        None => match v.get("compact_result").map(|r| r.as_str() == Some("success")) {
            Some(true) => Some(HostedEvent::Compacting { done: true }),
            Some(false) => Some(HostedEvent::CompactFailed),
            None => None,
        },
        _ => None,
    }
}

/// A request from Claude: an ask Cue shows you, or one it refuses for not knowing its kind.
fn ask(id: &str, r: &Value) -> HostedEvent {
    let subtype = text(r, "subtype");
    let tool_name = text(r, "tool_name");
    let kind = match (subtype.as_str(), tool_name.as_str()) {
        ("can_use_tool", QUESTION_TOOL) => AskKind::Question,
        ("can_use_tool", NETWORK_TOOL) => AskKind::Network,
        ("can_use_tool", _) => AskKind::Permission,
        ("elicitation", _) => AskKind::Input,
        _ => return HostedEvent::Refused { request_id: id.to_string(), subtype },
    };
    HostedEvent::Ask(Ask {
        request_id: id.to_string(),
        kind,
        tool_name,
        input: r.get("input").cloned().unwrap_or(Value::Null),
        suggestions: r.get("permission_suggestions").cloned().unwrap_or(Value::Array(vec![])),
        agent_id: text(r, "agent_id"),
        tool_use_id: text(r, "tool_use_id"),
        server: text(r, "mcp_server_name"),
        message: text(r, "message"),
        form: r.get("requested_schema").cloned().unwrap_or(Value::Null),
    })
}

/// The tool call that started the agent a line comes from; None for the session's own lines.
fn parent(v: &Value) -> Option<String> {
    v.get("parent_tool_use_id").and_then(Value::as_str).map(str::to_string)
}

fn blocks(content: &Value) -> impl Iterator<Item = &Value> {
    content.as_array().into_iter().flatten()
}

/// A message's words: its text, or its text blocks joined.
fn plain_text(content: &Value) -> String {
    match content {
        Value::String(s) => s.clone(),
        _ => blocks(content).filter_map(|b| b.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join("\n"),
    }
}

/// The names in a list of names or of objects with a `name`.
fn names(list: Option<&Value>) -> Vec<String> {
    list.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|c| c.as_str().or_else(|| c.get("name").and_then(Value::as_str)))
        .map(str::to_string)
        .collect()
}

fn text(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or_default().to_string()
}
