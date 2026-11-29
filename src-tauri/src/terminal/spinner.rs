//! Claude Code's own spinner word ("Pondering…", or the phrases you set in `spinnerVerbs") for a working session in a
//! tmux pane on this Mac: read off the pane every couple of seconds, on a thread of its own so the hub's tick never
//! waits on tmux, for the working line under its chat (ui/chat/render.js whereNow).

use crate::locking::lock;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

/// How often the panes are read.
const EVERY_MS: u64 = 2_000;
/// How long one pane's capture may take before it's given up (its word is then cleared).
const CAP: Duration = Duration::from_millis(1_500);
/// How far up from the bottom of the screen the spinner line is looked for.
const LOOK_LINES: usize = 40;
/// The longest phrase taken as a spinner word: anything longer is some other line.
const MAX_CHARS: usize = 80;

/// The reads: when the last one started, whether one is still going, and what the last finished one saw (taken once).
struct Reads {
    at_ms: u64,
    going: bool,
    seen: Option<HashMap<String, Option<String>>>,
}

static READS: Mutex<Reads> = Mutex::new(Reads { at_ms: 0, going: false, seen: None });

/// The spinner word on Claude Code's screen, as it shows it ("Pondering…", "Shipping the thing…"): the phrase on its
/// working line, `✻ Pondering… (12s · ↑ 1.2k tokens · esc to interrupt)`, between the spinner's glyph and " (". The
/// lowest such line near the bottom of the screen; None when no turn runs there. A line of yours or of a reply that
/// only mentions "esc to interrupt" isn't one: the line has to start with a lone glyph, the phrase end in "…", and
/// the hint sit in the parentheses after it.
pub fn word(screen: &str) -> Option<String> {
    let lines: Vec<&str> = screen.lines().filter(|l| !l.trim().is_empty()).collect();
    lines.iter().rev().take(LOOK_LINES).find_map(|l| word_on(l))
}

fn word_on(line: &str) -> Option<String> {
    let line = line.trim();
    let mut chars = line.chars();
    let glyph = chars.next()?;
    // The spinner's glyph (· ✢ ✳ ✶ ✻ ✽ …): a symbol, never a letter, digit or one of the marks Claude Code puts before
    // your message (❯ >), its replies and tool lines (⏺ ⎿) or its box (│).
    if glyph.is_alphanumeric() || matches!(glyph, '❯' | '>' | '⏺' | '⎿' | '│' | '•' | '-' | '"' | '\'' | '(' | '[') {
        return None;
    }
    let rest = chars.as_str().strip_prefix(' ')?.trim_start();
    let (phrase, after) = rest.split_once(" (")?;
    let phrase = phrase.trim();
    if !after.contains("esc to interrupt") || !after.trim_end().ends_with(')') {
        return None;
    }
    if phrase.is_empty() || !(phrase.ends_with('…') || phrase.ends_with("...")) || phrase.chars().count() > MAX_CHARS {
        return None;
    }
    Some(phrase.to_string())
}

/// Each pane's word now (sid → word, None: none showing, or the pane couldn't be read).
fn read_all(panes: Vec<(String, String)>) -> HashMap<String, Option<String>> {
    panes.into_iter().map(|(sid, pane)| (sid, capture(&pane).as_deref().and_then(word))).collect()
}

fn capture(pane: &str) -> Option<String> {
    let mut cmd = std::process::Command::new(super::focus::tmux_bin());
    let out = super::focus::capped(cmd.args(["capture-pane", "-p", "-J", "-t", pane]), CAP).ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// What the last finished read of the panes saw (sid → word), once; and a new read of `panes` (sid, tmux pane on this
/// Mac) started when the last one is done and `EVERY_MS` old. Nothing to read and nothing seen: None.
pub(crate) fn look(panes: Vec<(String, String)>, now: u64) -> Option<HashMap<String, Option<String>>> {
    let mut r = lock(&READS, "spinner reads");
    let seen = r.seen.take();
    // Tests drive tmux through a stand-in on their own thread; a read on another thread would reach a real tmux.
    let start = !cfg!(test) && !panes.is_empty() && !r.going && now.saturating_sub(r.at_ms) >= EVERY_MS;
    if start {
        r.going = true;
        r.at_ms = now;
    }
    drop(r);
    if start {
        let spawned = std::thread::Builder::new().name("cue-spinner".into()).spawn(move || {
            let seen = read_all(panes);
            let mut r = lock(&READS, "spinner reads");
            r.going = false;
            r.seen = Some(seen);
        });
        if spawned.is_err() {
            let mut r = lock(&READS, "spinner reads");
            r.going = false;
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    use super::word;

    fn screen(working: &str) -> String {
        format!("⏺ Reading the file now.\n\n{working}\n\n╭──────────────╮\n│ > ask me     │\n╰──────────────╯\n  ? for shortcuts\n")
    }

    #[test]
    fn spinner_word_with_each_glyph() {
        for g in ['·', '✢', '✳', '✶', '✻', '✽', '*'] {
            let s = screen(&format!("{g} Pondering… (12s · ↑ 1.2k tokens · esc to interrupt)"));
            assert_eq!(word(&s).as_deref(), Some("Pondering…"), "glyph {g}");
        }
    }

    #[test]
    fn spinner_word_custom_phrase() {
        let s = screen("✻ Shipping it before lunch… (3m 2s · ↓ 8.4k tokens · esc to interrupt)");
        assert_eq!(word(&s).as_deref(), Some("Shipping it before lunch…"));
        let s = screen("✶ Clauding… (esc to interrupt)");
        assert_eq!(word(&s).as_deref(), Some("Clauding…"));
    }

    #[test]
    fn spinner_word_none_without_a_turn() {
        assert_eq!(word(&screen("")), None);
        assert_eq!(word(""), None);
        assert_eq!(word(&screen("✻ Worked for 2m 3s")), None);
    }

    #[test]
    fn spinner_word_not_from_text_that_mentions_the_hint() {
        let s = screen("> what does \"esc to interrupt\" do? (asking… (esc to interrupt))");
        assert_eq!(word(&s), None);
        let s = screen("⏺ Pressing… (esc to interrupt) stops the turn.");
        assert_eq!(word(&s), None);
        let s = screen("  you can press esc to interrupt (it stops the turn)");
        assert_eq!(word(&s), None);
        let s = screen("- Notes… (esc to interrupt)");
        assert_eq!(word(&s), None, "a list line is no spinner");
        let s = screen("✻ Thinking (esc to interrupt)");
        assert_eq!(word(&s), None, "a spinner phrase ends in …");
    }

    #[test]
    fn spinner_word_lowest_line_wins() {
        let s = format!("{}\n✳ Pondering… (1s · esc to interrupt)\n", screen("✻ Old… (9s · esc to interrupt)"));
        assert_eq!(word(&s).as_deref(), Some("Pondering…"));
    }
}
