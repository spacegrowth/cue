//! Hands-free's turns in the voice log (#2057): each turn's start, its end, and that it was sent or why not, beside
//! cue-voice's own lines (voice.log in Cue's data folder), for when a message doesn't go. The window says what happened
//! by name (ui/chat/handsfree_turns.js hfLog) and only the names here are written, so no spoken word can get in.

/// What the window may say, and how the log says it.
const EVENTS: [(&str, &str); 17] = [
    ("on", "on"),
    ("off", "off"),
    ("listening", "listening"),
    ("words", "heard you"),
    ("pause-finished", "you stopped, finished"),
    ("pause-thinking", "you stopped, not finished"),
    ("pause-unjudged", "you stopped, not judged (the end-of-turn model isn't ready)"),
    ("pause-other", "someone else stopped talking"),
    ("sent-pause", "sent, as you stopped"),
    ("sent-phrase", "sent, on the send phrase"),
    ("not-sent-no-words", "not sent: no words of yours yet"),
    ("not-sent-hold", "not sent: held (hold on)"),
    ("not-sent-empty", "not sent: only the send phrase"),
    ("not-sent-no-box", "not sent: its box was closed"),
    ("mic-failed", "not sent: the mic stopped"),
    ("mic-restart", "the mic quit by itself, listening again"),
    ("reading", "reading a reply"),
];

/// The log's line for `event` in turn `turn`; None for a name that isn't one of EVENTS.
fn line(event: &str, turn: u64) -> Option<String> {
    let (_, says) = EVENTS.iter().find(|(name, _)| *name == event)?;
    Some(format!("hands-free: turn {turn} {says}"))
}

/// Writes it. A name not in EVENTS is an error, and nothing is written.
pub fn write(event: &str, turn: u64) -> Result<(), String> {
    let line = line(event, turn).ok_or("not a hands-free event")?;
    append(&crate::server::cue_dir().join("voice.log"), &line).map_err(|e| e.to_string())
}

fn append(log: &std::path::Path, line: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(log)?;
    f.write_all(format!("{} {line}\n", crate::clock::utc(crate::clock::now_ms())).as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_is_logged_by_name_and_nothing_you_said_can_be() {
        assert_eq!(line("sent-pause", 2).as_deref(), Some("hands-free: turn 2 sent, as you stopped"));
        assert_eq!(line("run the tests again", 2), None);
        assert!(write("sent-pause run the tests again", 2).is_err());
    }

    /// Every name the window logs is one of these (else its line is silently lost), and every one here is used.
    #[test]
    fn the_window_and_the_log_know_the_same_names() {
        let ui = [include_str!("../../../ui/chat/handsfree.js"), include_str!("../../../ui/chat/handsfree_turns.js")].concat();
        let quoted: std::collections::HashSet<&str> = ui.lines().filter(|l| l.contains("hfLog(") || l.contains("hfSendText(")).flat_map(|l| l.split('"').skip(1).step_by(2)).collect();
        for (name, _) in EVENTS {
            assert!(quoted.contains(name), "{name} is never logged");
        }
        let logged = ui.split("hfLog(").skip(1).filter_map(|s| s.strip_prefix('"')?.split('"').next());
        for name in logged {
            assert!(line(name, 1).is_some(), "the window logs {name}, which the log doesn't know");
        }
    }
}
