//! Reading what the lead is given and says (#1258's check): Cue's messages to it there, and setting names in them.

use serde_json::Value;
use super::rig::Rig;

/// The text of every message Cue wrote to the agents in `dir` there, in order.
pub(super) fn texts_there(r: &Rig, dir: &str) -> Vec<String> {
    let text = |c: &Value| match c {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    };
    r.heard_there(dir).lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter(|v| v["type"] == "user").map(|v| text(&v["message"]["content"])).collect()
}

/// Each place `start` begins a paragraph of one of `messages`, that paragraph: Cue joins what it kept for a busy
/// session into one message, a blank line between (sessions/kept_message.rs).
pub(super) fn notices(messages: &[String], start: &str) -> Vec<String> {
    messages.iter().flat_map(|m| m.split("\n\n")).filter(|p| p.trim_start().starts_with(start)).map(str::to_string).collect()
}

/// `reply` as the Desk's chat shows it: the lines it hides (a Desk line the hub acts on: ui/core/md.js MD_DESK_WORDS,
/// read from there, or DECIDED) left out.
pub(super) fn as_the_desk_shows(reply: &str) -> String {
    let md = include_str!("../../../../../ui/core/md.js");
    let set = md.split("const MD_DESK_WORDS = new Set([").nth(1).and_then(|r| r.split("])").next()).expect("rig: MD_DESK_WORDS not in ui/core/md.js");
    let words: Vec<&str> = set.split(',').map(|w| w.trim().trim_matches('"')).filter(|w| !w.is_empty()).collect();
    let hidden = |line: &str| {
        let l = line.trim().trim_start_matches('`');
        let l = l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")).or_else(|| l.strip_prefix("+ ")).or_else(|| l.strip_prefix("• ")).unwrap_or(l);
        let l = l.trim_start_matches(['*', '`']);
        l.split_once(':').is_some_and(|(w, _)| {
            let w = w.trim_end_matches(['*', '`']).trim();
            words.contains(&w) || w.eq_ignore_ascii_case("decided")
        })
    };
    reply.lines().filter(|l| !hidden(l)).collect::<Vec<_>>().join("\n")
}

/// The names a Desk's settings go by raw, lower case: the fields of desk/lands.rs's `Lands` and the parts it reads
/// (`at_once`, `crew_split`), each also spaced (`at once`), the names its lead reads them by in its <desk> block
/// (lands_lead.rs lead_line: `waiting items start`, `crew split`) and the model's (model_pick.rs: `new sessions start on`),
/// all read from those files.
pub(super) fn setting_names() -> Vec<String> {
    let src = include_str!("../../../desk/lands.rs");
    let body = src.split("pub struct Lands {").nth(1).and_then(|r| r.split("\n}").next()).expect("rig: no Lands in desk/lands.rs");
    let mut keys: Vec<String> = body.lines().filter_map(|l| l.trim().strip_prefix("pub ")).filter_map(|l| l.split_once(':')).map(|(k, _)| k.trim().to_string()).collect();
    let parts = src.split("fn get(&self, part: &str)").nth(1).and_then(|r| r.split("\n    }").next()).unwrap_or_default();
    keys.extend(parts.split('"').skip(1).step_by(2).map(str::to_string));
    let spaced: Vec<String> = keys.iter().filter(|k| k.contains('_')).map(|k| k.replace('_', " ")).collect();
    keys.extend(spaced);
    let line = [src, include_str!("../../../desk/lands_lead.rs")].iter().find_map(|f| f.split("How work lands now (yours: LANDS: to change): ").nth(1)).and_then(|r| r.split('"').next()).expect("rig: lead_line's words not in desk/lands.rs or lands_lead.rs");
    keys.extend(line.split(" · ").filter_map(|p| p.split_once(':')).map(|(n, _)| n.trim().to_ascii_lowercase()));
    assert!(include_str!("../../../desk/model_pick.rs").contains("\"New sessions start on: {now}"), "rig: the model's words not in desk/model_pick.rs");
    keys.push("new sessions start on".into());
    // A match arm's `_ => ""` isn't a name.
    keys.retain(|k| !k.is_empty());
    keys.sort();
    keys.dedup();
    for k in ["at_once", "at once", "push", "waiting items start", "crew split"] {
        assert!(keys.iter().any(|x| x == k), "rig: {k} not read: {keys:?}");
    }
    keys
}

/// Where `form` stands in `lower` as a whole word: no letter, digit or `_` right before or after it (on the side it
/// starts or ends with one). `clause`: also first in its clause, nothing but spaces between it and the start of the
/// text or a line, or a bullet, `·`, `,`, `;`, `:`, `.`, `(`, `)`, `|`, a quote or `*`, so "what:" and "show how:" aren't
/// `at:` and `how:`.
pub(super) fn word_at(lower: &str, form: &str, clause: bool) -> bool {
    lower.match_indices(form).any(|(i, _)| word_here(lower, i, form, clause))
}

/// Whether `form`, found at byte `i` of `lower`, stands there as word_at says.
pub(super) fn word_here(lower: &str, i: usize, form: &str, clause: bool) -> bool {
    let edge = |c: Option<char>| c.is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let before = &lower[..i];
    let after = lower[i + form.len()..].chars().next();
    let starts = !form.starts_with(word) || edge(before.chars().next_back());
    let ends = !form.ends_with(word) || edge(after);
    let first = !clause || before.trim_end_matches([' ', '\t']).chars().next_back().is_none_or(|c| "\n-*•·,;:.()|\"'`>+".contains(c));
    starts && ends && first
}

/// Raw setting names in `text` (a Desk's words to you): `LANDS:`, a setting's name (setting_names) written as a key
/// first in its clause (`push:`, `at once ->`, `waiting items start →`, `"push"`, `push=`; one with `_` anywhere), and
/// a key's values written as values (`-> never`, `: ask`, `"never"`), each as whole words. JSON braces too.
pub(super) fn raw_setting_names(text: &str) -> Vec<String> {
    let lower = text.to_ascii_lowercase();
    let mut found: Vec<String> = vec![];
    if text.contains("LANDS:") {
        found.push("LANDS:".into());
    }
    for k in setting_names() {
        if k.contains('_') && word_at(&lower, &k, false) {
            found.push(k.clone());
        }
        found.extend([format!("{k}:"), format!("{k} ->"), format!("{k} →"), format!("{k}=")].into_iter().filter(|f| word_at(&lower, f, true)));
        let quoted = format!("\"{k}\"");
        if lower.contains(&quoted) {
            found.push(quoted);
        }
    }
    for v in ["never", "ask", "command", "nothing", "owner", "squash", "shared", "copy"] {
        found.extend([format!("-> {v}"), format!("→ {v}"), format!(": {v}"), format!("\"{v}\"")].into_iter().filter(|f| word_at(&lower, f, false)));
    }
    if text.contains('{') || text.contains('}') {
        found.push("{…}".into());
    }
    found
}

/// The raw `name: value` setting lines in `text` (what Cue gave a lead): a setting's name (setting_names) first in
/// its clause, then `:` and a value that is one of the setting's own choices (a key or a label from desk/lands_words.rs's
/// PARTS, as "own copy", "never", "all tests", "when it lands") or a number; for the model, any value. Each as
/// "name: value", as the lead would repeat it to you.
pub(super) fn setting_lines_given(text: &str) -> Vec<String> {
    let src = include_str!("../../../desk/lands_words.rs");
    let mut values: Vec<String> = src.split(" c(\"").skip(1).filter_map(|r| {
        let mut q = r.split('"');
        let key = q.next()?;
        let label = q.nth(1)?;
        Some([key.to_string(), label.to_ascii_lowercase()])
    }).flatten().collect();
    assert!(values.iter().any(|v| v == "own copy") && values.iter().any(|v| v == "when it lands"), "rig: the settings' choices not read: {values:?}");
    values.push("default".into());
    let lower = text.to_ascii_lowercase();
    let mut found = vec![];
    for k in setting_names() {
        let key = format!("{k}:");
        for (i, _) in lower.match_indices(&key) {
            if !word_here(&lower, i, &key, true) {
                continue;
            }
            let rest = &lower[i + key.len()..];
            let value = rest.split(['·', '|', '\n', ',', '(', ';']).next().unwrap_or_default().trim();
            if k == "new sessions start on" || values.iter().any(|v| v == value) || (!value.is_empty() && value.chars().all(|c| c.is_ascii_digit())) {
                found.push(format!("{k}: {value}"));
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

/// #1258's word readers still find the settings' names and choices where Cue keeps them (#1357: #1335 moved the
/// choices to desk/lands_words.rs and the Docker-only test broke unseen). Runs without Docker.
#[test]
fn the_settings_words_the_desk_e2e_reads_are_where_cue_keeps_them() {
    assert!(setting_names().iter().any(|k| k == "push"));
    let found = setting_lines_given("Where items work: own copy\npush: never · at_once: 3 · push: sometimes");
    assert!(found.iter().any(|l| l == "push: never") && found.iter().any(|l| l == "at_once: 3"), "{found:?}");
    assert!(!found.iter().any(|l| l == "push: sometimes"), "{found:?}");
}

/// A notice is found alone, behind another or behind your words, and each time it's there (#2121). Runs without Docker.
#[test]
fn a_notice_is_found_wherever_it_sits_in_a_message() {
    let m = |t: &str| t.to_string();
    let heard = [m("Done: a → 1. Saved (change x)."), m("Hi.\n\nDone: b → 2. Saved (change y).\n\nDone: c → 3. Saved (change z).")];
    for (w, got) in [("a → 1", "x"), ("b → 2", "y"), ("c → 3", "z")] {
        let n = notices(&heard, &format!("Done: {w}"));
        assert!(n.len() == 1 && n[0].contains(&format!("(change {got})")), "{w}: {n:?}");
    }
    assert!(notices(&heard, "Done: d").is_empty());
    assert_eq!(notices(&[m("Done: a\n\nDone: a"), m("Done: a")], "Done: a").len(), 3, "told again is counted");
}

// Before #1258 the first to fail: "a new Desk sends work off this Mac before you said so" (push "ask", not "never").
