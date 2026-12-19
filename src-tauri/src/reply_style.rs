//! Settings → Chat → How they write (#1741, #1737's option C): one choice for every session in Cue and every Desk lead,
//! on Claude Code, Codex or Pi. Short: a few plain lines, the result first. Short + full (`fold`, the default): those
//! lines, then a line holding only `MARK`, then the full reply, which the chat folds under the short lines ("▸ Full
//! reply"). Full: as they write today, so nothing is said.
//!
//! How the words reach each agent, from its next message on:
//! - Claude Code on this Mac: its prompt hook adds them as context only the agent reads (hook/mod.rs).
//! - A Desk lead, on any agent: in the Desk block of every message Cue sends it (desk/hub/lead/run.rs).
//! - Pi: Cue's extension adds them to the system prompt of each turn (pi/cue.ts, reading config.json).
//! - Codex in Cue: after each message's words, as a note of its own (hosted/codex.rs), which Cue takes off again
//!   wherever it reads that message back (`without_note`), so no chat shows it.
//!
//! A session Cue doesn't reach (Codex in a terminal, Claude Code on another machine, any session while Cue isn't
//! running) writes as it always has.

use serde_json::Value;

/// The line between a reply's short lines and its full version (Short + full). The window hides it and folds what
/// follows (ui/chat: a change here goes to the window's marker too).
pub const MARK: &str = "<!-- full reply -->";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Short,
    Fold,
    Full,
}

/// The choice in Settings now (`reply.style`); Short + full when it's never been set.
pub fn now() -> Style {
    style_in(&crate::config::load())
}

pub(crate) fn style_in(c: &Value) -> Style {
    match c.pointer("/reply/style").and_then(Value::as_str) {
        Some("short") => Style::Short,
        Some("full") => Style::Full,
        _ => Style::Fold,
    }
}

/// What every session's lines Cue reads stay as, whichever style.
const KEEP: &str = "Lines Cue reads (DONE:, CHECK:, DECIDED:, ITEM:, ASK:, ROUTE: and the like) still go in whole, each on a line of its own";

/// Short's words.
pub const SHORT: &str = concat!(
    "How you write (Cue's setting, Short): answer in a few plain lines, the result first. No headings, tables or long lists, and no detail nobody asked for: whoever wants more will ask. ",
    "Lines Cue reads (DONE:, CHECK:, DECIDED:, ITEM:, ASK:, ROUTE: and the like) still go in whole, each on a line of its own."
);

/// Short + full's words.
pub const FOLD: &str = concat!(
    "How you write (Cue's setting, Short + full): start every reply with a few plain lines, the result first. ",
    "When there's more to say, then write a line holding only <!-- full reply --> and after it the full reply, as you'd write it anyway: Cue hides that line and folds the full reply under the short lines. ",
    "A reply that's short already needs no such line. ",
    "Lines Cue reads (DONE:, CHECK:, DECIDED:, ITEM:, ASK:, ROUTE: and the like) still go in whole, each on a line of its own, after that line when there is one."
);

/// The words for `style`: None for Full (nothing to say).
pub fn words(style: Style) -> Option<&'static str> {
    match style {
        Style::Short => Some(SHORT),
        Style::Fold => Some(FOLD),
        Style::Full => None,
    }
}

/// A Desk lead's line in its Desk block for each choice, Full's too (told Short before, it hears that it's over). Short:
/// every message carries the block, and the lead's rules (lead_skills/core.md) say the rest.
pub const SHORT_LEAD: &str = "How you write: Short.";
pub const FOLD_LEAD: &str = "How you write: Short + full.";
pub const FULL_LEAD: &str = "How you write: Full.";

/// A Desk lead's line in its Desk block.
pub fn lead_line(style: Style) -> &'static str {
    match style {
        Style::Short => SHORT_LEAD,
        Style::Fold => FOLD_LEAD,
        Style::Full => FULL_LEAD,
    }
}

/// The words for the choice in Settings now.
pub fn words_now() -> Option<&'static str> {
    words(now())
}

/// How they write, for a prompt of Claude Code's (`prompt`): the setting's words, but not for a message to a Desk lead
/// (its Desk block carries them) or under Full.
pub(crate) fn prompt_style(prompt: &str) -> Option<&'static str> {
    if crate::desk::without_block(prompt).len() != prompt.len() {
        return None;
    }
    words_now()
}

/// What the prompt hook adds for the agent alone: a voice message's line, how they write, or both, one paragraph each.
pub(crate) fn added_context(voice: Option<&str>, style: Option<&str>) -> Option<String> {
    let parts: Vec<&str> = [voice, style].into_iter().flatten().collect();
    (!parts.is_empty()).then(|| parts.join("\n\n"))
}

/// The note that goes after a message to an agent that takes the words that way (Codex in Cue), under `style`.
pub fn note(style: Style) -> Option<String> {
    words(style).map(|w| format!("({w})"))
}

/// `text` as one message with the note after it (as Codex logs the two parts).
pub fn with_note(text: &str, style: Style) -> String {
    match note(style) {
        Some(n) => format!("{text}\n\n{n}"),
        None => text.to_string(),
    }
}

/// The note for message `text` to Codex in Cue, under the setting now: none for a Desk lead's (its Desk block says it)
/// or under Full.
pub fn codex_note(text: &str) -> Option<String> {
    if crate::desk::without_block(text).len() != text.len() {
        return None;
    }
    note(now())
}

/// `text` without the note after it, whichever style it was sent under (the setting may have changed since), however
/// the parts were joined.
pub fn without_note(text: &str) -> &str {
    let t = text.trim_end();
    for w in [SHORT, FOLD] {
        let n = format!("({w})");
        if let Some(rest) = t.strip_suffix(n.as_str()) {
            return rest.trim_end();
        }
    }
    text
}

/// Where the marker line is in `text`: (where its line starts, where the next line starts).
fn mark_at(text: &str) -> Option<(usize, usize)> {
    let (mut at, mut fence) = (0, false);
    for line in text.split_inclusive('\n') {
        let t = line.trim();
        // A line inside a ``` block is the code's, not the marker.
        if t.starts_with("```") {
            fence = !fence;
        } else if !fence && t.len() >= 7 && t.starts_with("<!--") && t.ends_with("-->") && t[4..t.len() - 3].split_whitespace().collect::<Vec<_>>() == ["full", "reply"] {
            return Some((at, at + line.len()));
        }
        at += line.len();
    }
    None
}

/// A reply taken apart at the marker: its short lines, and the full reply after them (None with no marker).
pub fn split(text: &str) -> (&str, Option<&str>) {
    match mark_at(text) {
        Some((start, end)) => (text[..start].trim(), Some(text[end..].trim())),
        None => (text.trim(), None),
    }
}

/// What's read aloud of a reply: its short lines when it has them, else all of it.
pub fn spoken(text: &str) -> &str {
    split(text).0
}

/// A reply whole, as one text without the marker line: what's copied, sent on, or shown where nothing folds.
pub fn whole(text: &str) -> String {
    match split(text) {
        (short, Some(full)) if short.is_empty() => full.to_string(),
        (short, Some(full)) => format!("{short}\n\n{full}"),
        (all, None) => all.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_setting_reads_short_fold_or_full_and_is_short_plus_full_unset() {
        assert_eq!(style_in(&json!({})), Style::Fold);
        assert_eq!(style_in(&json!({ "reply": { "style": "short" } })), Style::Short);
        assert_eq!(style_in(&json!({ "reply": { "style": "fold" } })), Style::Fold);
        assert_eq!(style_in(&json!({ "reply": { "style": "full" } })), Style::Full);
        assert_eq!(style_in(&json!({ "reply": { "style": "odd" } })), Style::Fold);
    }

    #[test]
    fn short_and_short_plus_full_say_how_full_says_nothing() {
        assert!(words(Style::Short).unwrap().contains("a few plain lines, the result first"));
        let fold = words(Style::Fold).unwrap();
        assert!(fold.contains(MARK), "Short + full names the marker");
        assert!(fold.contains("a few plain lines, the result first"));
        assert!(words(Style::Full).is_none());
        for w in [SHORT, FOLD] {
            assert!(w.contains(KEEP), "the lines Cue reads stay: {w}");
        }
    }

    #[test]
    fn a_reply_splits_at_its_marker_into_short_lines_and_the_full_reply() {
        let r = "Done: the header stays put.\nOn main.\n<!-- full reply -->\nWhat changed:\n- the header\n- its test\n";
        assert_eq!(split(r), ("Done: the header stays put.\nOn main.", Some("What changed:\n- the header\n- its test")));
        assert_eq!(spoken(r), "Done: the header stays put.\nOn main.");
        assert_eq!(whole(r), "Done: the header stays put.\nOn main.\n\nWhat changed:\n- the header\n- its test");
        assert_eq!(split("  <!--   full reply -->  \nall of it"), ("", Some("all of it")), "spaces around it");
        assert_eq!(whole("<!-- full reply -->\nall of it"), "all of it");
    }

    #[test]
    fn a_reply_without_the_marker_is_as_it_was() {
        let r = "Just this.\n<!-- a comment -->\nAnd this.";
        assert_eq!(split(r), (r, None));
        assert_eq!(whole(r), r);
        assert_eq!(spoken(r), r);
        assert_eq!(split("say <!-- full reply --> inline"), ("say <!-- full reply --> inline", None), "only a line of its own");
        let code = "Write it so:
```
short
<!-- full reply -->
full
```";
        assert_eq!(split(code), (code, None), "one shown inside code is the code's");
        assert_eq!(split("<!-->
hi"), ("<!-->
hi", None), "a bare comment, no panic");
    }

    #[test]
    fn the_note_after_a_message_comes_off_again_whatever_style_it_went_under() {
        let sent = with_note("fix the header", Style::Fold);
        assert!(sent.starts_with("fix the header\n\n(How you write (Cue's setting, Short + full)"));
        assert_eq!(without_note(&sent), "fix the header");
        assert_eq!(without_note(&with_note("fix it", Style::Short)), "fix it");
        assert_eq!(without_note(&format!("fix it\n{}", note(Style::Fold).unwrap())), "fix it", "joined by one line");
        assert_eq!(without_note(&format!("fix it{}\n", note(Style::Short).unwrap())), "fix it", "joined by nothing");
        assert_eq!(with_note("fix it", Style::Full), "fix it");
        assert_eq!(note(Style::Full), None);
        assert_eq!(without_note("fix it"), "fix it");
    }

    /// A Desk lead's block always says how it writes: Full too, so a lead told Short before hears that it's over.
    #[test]
    fn a_desk_lead_is_told_every_choice_full_included() {
        assert_eq!([lead_line(Style::Short), lead_line(Style::Fold), lead_line(Style::Full)], ["How you write: Short.", "How you write: Short + full.", "How you write: Full."]);
        // What each means is in the lead's rules, which every whole block's rules carry.
        let core = crate::desk::LEAD_SKILL;
        assert!(core.contains("the How you write line of your Desk block (Short, Short + full or Full)") && core.contains(MARK) && core.contains("Under Full"));
    }

    /// Cue's Pi extension says the same words (pi/cue.ts REPLY_STYLE), so a Pi writes as a Claude Code does.
    #[test]
    fn the_pi_extension_has_the_same_words() {
        let ts = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../pi/cue.ts")).unwrap();
        assert!(ts.contains(&format!("short: \"{SHORT}\"")), "pi/cue.ts's Short words differ");
        assert!(ts.contains(&format!("fold: \"{FOLD}\"")), "pi/cue.ts's Short + full words differ");
    }

    /// Codex in Cue: a message to a Desk lead goes without the note (its Desk block says it).
    #[test]
    fn a_message_to_a_desk_lead_gets_no_note() {
        assert!(codex_note("<desk id=\"d\">\nlines\n</desk>\n\nhi").is_none(), "its Desk block says it");
    }
}
