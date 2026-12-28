//! The pieces Claude Code sends as it writes (`stream_event` lines, `--include-partial-messages`), thinned before
//! they are kept: a file it writes comes in thousands of them, some twenty times the file's own size, and each whole
//! block follows on a line of its own anyway. What stays is what says it's at work and on what: each block's start,
//! the pieces that name the file it writes, that its reply is over, and one piece every few seconds as a sign of
//! life. The one thing the host knows of Claude Code: every other line is kept as it is.

use serde_json::Value;
use std::time::{Duration, Instant};

/// A piece is kept this often while a block goes on.
const SIGN_OF_LIFE: Duration = Duration::from_secs(5);
/// How much of a tool's input is looked through for the file's name.
const NAME_WITHIN: usize = 4096;

/// The tools whose input names the file they write.
pub fn writes_a_file(tool: &str) -> bool {
    matches!(tool, "Write" | "Edit" | "MultiEdit" | "NotebookEdit")
}

/// The file named in the start of a tool's input (`{"file_path": "/x/notes.md", "cont…`): its path, once it's whole.
pub fn file_in(input: &str) -> Option<String> {
    let at = ["\"file_path\"", "\"notebook_path\""].iter().find_map(|k| input.find(k).map(|i| i + k.len()))?;
    let value = input[at..].trim_start().strip_prefix(':')?.trim_start();
    // The first whole JSON string there; None while it's still coming.
    serde_json::Deserializer::from_str(value).into_iter::<String>().next()?.ok()
}

/// One agent's lines, thinned.
#[derive(Default)]
pub struct Thin {
    /// The start of the input of a tool that writes a file, until the file is named.
    input: Option<String>,
    kept: Option<Instant>,
}

impl Thin {
    /// Whether `line`, said at `now`, is kept.
    pub fn keep(&mut self, line: &str, now: Instant) -> bool {
        // The type comes first on Claude Code's lines; no other line is parsed here.
        if !line.starts_with("{\"type\":\"stream_event\"") {
            return true;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else { return true };
        let event = &v["event"];
        let keep = match event["type"].as_str() {
            Some("content_block_start") => {
                self.input = event.pointer("/content_block/name").and_then(Value::as_str).filter(|n| writes_a_file(n)).map(|_| String::new());
                true
            }
            Some("content_block_delta") => self.names_the_file(event) || self.kept.is_none_or(|k| now.duration_since(k) >= SIGN_OF_LIFE),
            Some("message_delta") => event.pointer("/delta/stop_reason").and_then(Value::as_str) == Some("end_turn"),
            _ => false,
        };
        if keep {
            self.kept = Some(now);
        }
        keep
    }

    fn names_the_file(&mut self, event: &Value) -> bool {
        let (Some(input), Some(more)) = (self.input.as_mut(), event.pointer("/delta/partial_json").and_then(Value::as_str)) else { return false };
        input.push_str(more);
        if input.len() > NAME_WITHIN || file_in(input).is_some() {
            self.input = None;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn event(e: Value) -> String {
        // As Claude Code writes it: the type first.
        format!("{{\"type\":\"stream_event\",\"event\":{e},\"parent_tool_use_id\":null}}")
    }

    #[test]
    fn a_file_is_named_once_its_path_is_whole() {
        assert_eq!(file_in("{\"file_path\": \"/x/no"), None);
        assert_eq!(file_in("{\"file_path\": \"/x/notes.md\", \"cont").as_deref(), Some("/x/notes.md"));
        assert_eq!(file_in("{\"replace_all\":false,\"file_path\":\"/x/a \\\"b\\\".rs\"").as_deref(), Some("/x/a \"b\".rs"));
        assert_eq!(file_in("{\"command\":\"ls\"}"), None);
    }

    #[test]
    fn a_long_file_leaves_its_name_and_a_sign_of_life_not_every_piece() {
        let (mut thin, t0) = (Thin::default(), Instant::now());
        let piece = |s: &str| event(json!({ "type": "content_block_delta", "delta": { "type": "input_json_delta", "partial_json": s } }));
        assert!(thin.keep(&event(json!({ "type": "content_block_start", "content_block": { "type": "tool_use", "name": "Write" } })), t0));
        assert!(thin.keep(&piece("{\"file_path\": \"/x/no"), t0) && thin.keep(&piece("tes.md\""), t0), "the pieces naming the file");
        // A thousand pieces over ten seconds.
        let kept = (0..1000).filter(|n| thin.keep(&piece("words "), t0 + Duration::from_millis(n * 10))).count();
        assert_eq!(kept, 1, "one five seconds in");
        assert!(!thin.keep(&event(json!({ "type": "content_block_stop" })), t0));
    }

    #[test]
    fn every_other_line_is_kept_and_so_is_the_end_of_its_reply() {
        let (mut thin, now) = (Thin::default(), Instant::now());
        for l in ["{\"type\":\"assistant\"}", "plain words", "{\"type\":\"stream_event\" torn", "{\"method\":\"item/started\"}"] {
            assert!(thin.keep(l, now), "{l}");
        }
        assert!(thin.keep(&event(json!({ "type": "message_delta", "delta": { "stop_reason": "end_turn" } })), now));
        assert!(!thin.keep(&event(json!({ "type": "message_delta", "delta": { "stop_reason": "tool_use" } })), now));
    }
}
