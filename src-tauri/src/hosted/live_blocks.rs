//! What Claude is writing, from the pieces it sends as it writes (`stream_event` lines, launch.rs's
//! `--include-partial-messages`; cue-host keeps only some of them, host/src/partial.rs), and its context window, from
//! the model it says it runs on and each turn's result. Pure, as translate.rs is.

use super::{HostedEvent, Live};
use cue_host::partial::{file_in, writes_a_file};
use serde_json::Value;

/// The window of a model named for it ("claude-opus-5-5[1m]").
pub fn window_named(model: &str) -> Option<u64> {
    model.to_ascii_lowercase().contains("[1m]").then_some(1_000_000)
}

#[derive(Default)]
pub struct LiveBlocks {
    /// The tool call it's writing whose file isn't named yet: the tool, and its input so far.
    unnamed: Option<(String, String)>,
    /// The model it runs on.
    model: String,
}

impl LiveBlocks {
    /// One piece: what it says it's writing. None for a background agent's, and for pieces that say nothing.
    pub fn step(&mut self, v: &Value) -> Option<HostedEvent> {
        if v.get("parent_tool_use_id").is_some_and(|p| !p.is_null()) {
            return None;
        }
        let event = v.get("event")?;
        let live = match event.get("type").and_then(Value::as_str)? {
            "content_block_start" => self.starts(event.get("content_block")?)?,
            "content_block_delta" => self.goes_on(event),
            "message_delta" if event.pointer("/delta/stop_reason").and_then(Value::as_str) == Some("end_turn") => Live::Done,
            _ => return None,
        };
        Some(HostedEvent::Live(live))
    }

    fn starts(&mut self, block: &Value) -> Option<Live> {
        self.unnamed = None;
        match block.get("type").and_then(Value::as_str)? {
            "thinking" | "redacted_thinking" => Some(Live::Thinking),
            "text" => Some(Live::Reply),
            "tool_use" => {
                let name = block.get("name").and_then(Value::as_str).unwrap_or_default().to_string();
                self.unnamed = writes_a_file(&name).then(|| (name.clone(), String::new()));
                Some(Live::Tool { name, file: String::new() })
            }
            _ => None,
        }
    }

    /// More of its block: the file it writes, once its name is whole.
    fn goes_on(&mut self, event: &Value) -> Live {
        let Some((name, input)) = self.unnamed.as_mut() else { return Live::More };
        input.push_str(event.pointer("/delta/partial_json").and_then(Value::as_str).unwrap_or_default());
        let Some(file) = file_in(input) else { return Live::More };
        let name = std::mem::take(name);
        self.unnamed = None;
        Live::Tool { name, file }
    }

    /// It runs on `model` (said as each turn starts): its window when the name says it; on another model than before,
    /// the window it had is no longer its own.
    pub fn on_model(&mut self, model: &str) -> Option<HostedEvent> {
        if model.is_empty() || self.model == model {
            return None;
        }
        let switched = !std::mem::replace(&mut self.model, model.to_string()).is_empty();
        window_named(model).or(switched.then_some(0)).map(|tokens| HostedEvent::Window { tokens })
    }

    /// Its window, as a turn's result says it (`modelUsage`, by model: its helpers' models are there too).
    pub fn window(&self, result: &Value) -> Option<HostedEvent> {
        let used = result.get("modelUsage")?.as_object()?;
        let plain = |m: &str| m.replace("[1m]", "");
        let of = used.get(&self.model).or_else(|| used.iter().find(|(m, _)| plain(m) == plain(&self.model)).map(|(_, u)| u))?;
        let tokens = of.get("contextWindow").and_then(Value::as_u64).filter(|t| *t > 0)?;
        Some(HostedEvent::Window { tokens })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn piece(event: Value) -> Value {
        json!({ "type": "stream_event", "event": event, "parent_tool_use_id": null })
    }

    fn starts(block: Value) -> Value {
        piece(json!({ "type": "content_block_start", "index": 0, "content_block": block }))
    }

    fn tool(name: &str, file: &str) -> Option<HostedEvent> {
        Some(HostedEvent::Live(Live::Tool { name: name.into(), file: file.into() }))
    }

    #[test]
    fn each_block_says_what_it_is_as_it_begins_and_a_file_its_name_once_its_whole() {
        let mut b = LiveBlocks::default();
        assert_eq!(b.step(&starts(json!({ "type": "thinking", "thinking": "" }))), Some(HostedEvent::Live(Live::Thinking)));
        assert_eq!(b.step(&starts(json!({ "type": "text", "text": "" }))), Some(HostedEvent::Live(Live::Reply)));
        assert_eq!(b.step(&starts(json!({ "type": "tool_use", "name": "Write", "input": {} }))), tool("Write", ""));
        let more = |s: &str| piece(json!({ "type": "content_block_delta", "delta": { "type": "input_json_delta", "partial_json": s } }));
        assert_eq!(b.step(&more("{\"file_path\": \"/x/no")), Some(HostedEvent::Live(Live::More)));
        assert_eq!(b.step(&more("tes.md\"")), tool("Write", "/x/notes.md"));
        assert_eq!(b.step(&more(", \"content\": \"a \\\"file_path\\\": \\\"/y\\\"")), Some(HostedEvent::Live(Live::More)), "named once");
        assert_eq!(b.step(&piece(json!({ "type": "message_delta", "delta": { "stop_reason": "end_turn" } }))), Some(HostedEvent::Live(Live::Done)));
        // A background agent's writing isn't the session's.
        let mut theirs = starts(json!({ "type": "text" }));
        theirs["parent_tool_use_id"] = json!("toolu_1");
        assert_eq!(b.step(&theirs), None);
    }

    #[test]
    fn its_window_is_its_own_models_from_its_name_or_its_turns_result() {
        let mut b = LiveBlocks::default();
        assert_eq!(b.on_model("claude-opus-5-5"), None, "its name doesn't say: not known yet");
        let result = json!({ "modelUsage": { "claude-haiku-5-5": { "contextWindow": 200_000 }, "claude-opus-5-5[1m]": { "contextWindow": 1_000_000 } } });
        assert_eq!(b.window(&result), Some(HostedEvent::Window { tokens: 1_000_000 }), "not its helper's");
        assert_eq!(b.on_model("claude-opus-5-5"), None);
        assert_eq!(b.on_model("claude-sonnet-5-6"), Some(HostedEvent::Window { tokens: 0 }), "on another model: the old window goes");
        assert_eq!(b.window(&result), None, "nothing said for this one");
        assert_eq!(b.on_model("claude-sonnet-5-6[1m]"), Some(HostedEvent::Window { tokens: 1_000_000 }));
    }
}
