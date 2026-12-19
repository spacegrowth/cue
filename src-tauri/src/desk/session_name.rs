//! What a Desk session is called (#1722): a few plain words from its item's title ("Pi MCP servers", "Hook watcher
//! race"), not "cue-1413". The item's number is kept on the session (`Session::item_no`): the window shows it small
//! beside the name, a clash of two like titles adds it to the name, and the old "<desk>-<n>" still reaches it.

/// Words that say nothing about the work on their own: left out of a name.
const FILLER: &[&str] = &[
    "a", "an", "the", "and", "or", "but", "of", "to", "in", "on", "at", "by", "for", "from", "with", "into", "onto", "as",
    "is", "are", "was", "were", "be", "been", "being", "it", "its", "it's", "this", "that", "these", "those", "there",
    "their", "they", "them", "we", "our", "you", "your", "i", "my", "me", "so", "than", "then", "when", "while", "if",
    "not", "no", "now", "can", "could", "should", "would", "will", "shall", "may", "might", "must", "do", "does", "did",
    "has", "have", "had", "get", "gets", "got", "also", "just", "only", "still", "every", "each", "all", "any", "some",
    "instead", "again", "too", "very", "more", "less", "up", "out", "off", "over", "after", "before", "about",
];

/// The most words a name has, and the most characters.
const MOST_WORDS: usize = 4;
const MOST_CHARS: usize = 32;

/// A title's words as a session's name: its first few plain words, filler and code terms (paths, `snake_case`,
/// `a::b`, `f()`, numbers, "cue-1413") left out, the first word capitalised. "" when none is left.
pub(crate) fn words_of(title: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    for raw in title.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '|' | '—' | '–')) {
        let w = raw.trim_matches(|c: char| !c.is_alphanumeric());
        if w.is_empty() || code_term(raw, w) || FILLER.contains(&w.to_lowercase().as_str()) {
            continue;
        }
        let len: usize = words.iter().map(|x| x.chars().count() + 1).sum::<usize>() + w.chars().count();
        if len > MOST_CHARS {
            break;
        }
        words.push(w.to_string());
        if words.len() == MOST_WORDS {
            break;
        }
    }
    if words.is_empty() {
        return String::new();
    }
    let mut first = words[0].chars();
    if let Some(c) = first.next() {
        words[0] = c.to_uppercase().chain(first).collect();
    }
    words.join(" ")
}

/// `w` (as written: `raw`) reads as code or a number rather than a word: a path, a file, `snake_case`, `a::b`, `f()`,
/// `--flag`, `cue-1413`, a hex id, anything with a digit.
fn code_term(raw: &str, w: &str) -> bool {
    raw.contains('`') || raw.contains("::") || raw.contains('/') || raw.contains('\\') || raw.contains('_') || raw.contains("()")
        || raw.starts_with('-') || raw.starts_with('#') || raw.starts_with('@') || raw.contains('=')
        || w.contains('.') || w.chars().any(|c| c.is_ascii_digit())
}

/// The name a new session for item `id` (titled `title`) of Desk `desk` (its name) goes by, none of `taken` (case
/// ignored): the title's words; those words and the number when another session goes by them (two like titles) or
/// the title gives only one ("Header 12"); "<desk>-<id>" when it gives none; then "-2", "-3"… as before.
pub(crate) fn name_for(desk: &str, id: &str, title: &str, taken: &[String]) -> String {
    let free = |n: &str| !taken.iter().any(|t| t.eq_ignore_ascii_case(n));
    let words = words_of(title);
    let base = if words.is_empty() {
        format!("{desk}-{id}")
    } else if words.contains(' ') && free(&words) {
        return words;
    } else {
        format!("{words} {id}")
    };
    (1..).map(|n| if n == 1 { base.clone() } else { format!("{base}-{n}") }).find(|n| free(n)).unwrap_or(base)
}

/// `name` is one `name_for` gives item `id` (titled `title`) of Desk `desk`, whatever was taken then (#1776): a session
/// Cue named before it kept the name it gave (`Session::cue_name`) still counts as going by Cue's name.
pub(crate) fn cue_gave(desk: &str, id: &str, title: &str, name: &str) -> bool {
    let words = words_of(title);
    let mut bases = vec![format!("{desk}-{id}")];
    if !words.is_empty() {
        bases.extend([format!("{words} {id}"), words]);
    }
    // Its "-2", "-3"… when that name was taken.
    let bare = name.rsplit_once('-').filter(|(_, n)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())).map_or(name, |(b, _)| b);
    bases.iter().any(|b| b.eq_ignore_ascii_case(name) || b.eq_ignore_ascii_case(bare))
}

/// The item number in a Desk session's old name (`<desk>-<n>`, and its "-2"… when that was taken): Some(n) for one
/// Cue gave it, None for any other name.
pub(crate) fn old_number<'a>(desk: &str, name: &'a str) -> Option<&'a str> {
    let rest = name.get(desk.len()..).filter(|_| name.get(..desk.len()).is_some_and(|d| d.eq_ignore_ascii_case(desk)))?;
    let rest = rest.strip_prefix('-')?;
    let n = rest.split_once('-').map_or(rest, |(n, _)| n);
    (!n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) && rest.chars().all(|c| c.is_ascii_digit() || c == '-')).then_some(n)
}

/// `to`, as a lead names a session, is the session going by `name` started for item `item_no` on Desk `desk`: its
/// name; its old "<desk>-<n>"; or its name with the number after it ("Pi MCP servers #1413", "… (#1413)").
pub(crate) fn names(desk: &str, name: &str, item_no: &str, to: &str) -> bool {
    let to = to.trim().trim_start_matches('@').trim();
    if to.eq_ignore_ascii_case(name) {
        return true;
    }
    if item_no.is_empty() {
        return false;
    }
    if to.eq_ignore_ascii_case(&format!("{desk}-{item_no}")) {
        return true;
    }
    let bare = to.trim_end_matches(')').trim_end();
    let Some((head, n)) = bare.rsplit_once('#') else { return false };
    let head = head.trim_end().trim_end_matches('(').trim_end().trim_end_matches(['·', '-', ',']).trim_end();
    // A name that has its number already (two like titles): "Pi MCP servers 1500 (#1500)" or "Pi MCP servers (#1500)".
    let bare_name = name.strip_suffix(&format!(" {item_no}")).unwrap_or(name);
    n == item_no && (head.eq_ignore_ascii_case(name) || head.eq_ignore_ascii_case(bare_name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_gives_a_few_plain_words() {
        assert_eq!(words_of("Pi sessions don't see their MCP servers"), "Pi sessions don't see");
        assert_eq!(words_of("Hook watcher race when two start at once"), "Hook watcher race two");
        assert_eq!(words_of("Desk sessions are named for their work, not cue-1413"), "Desk sessions named work");
        assert_eq!(words_of("fix `desk::resolve` in src/desk/hub.rs for the Board"), "Fix Board");
        assert_eq!(words_of("the"), "");
        assert_eq!(name_for("cue", "12", "Header", &[]), "Header 12");
        assert_eq!(words_of("cue-1413"), "");
    }

    #[test]
    fn two_like_titles_keep_apart_by_their_number() {
        let taken = vec!["Pi MCP servers".to_string()];
        assert_eq!(name_for("cue", "1500", "Pi MCP servers", &taken), "Pi MCP servers 1500");
        assert_eq!(name_for("cue", "1500", "Pi MCP servers", &[]), "Pi MCP servers");
        assert_eq!(name_for("cue", "7", "#12", &[]), "cue-7");
    }

    #[test]
    fn the_old_name_and_the_new_both_name_it() {
        assert!(names("cue", "Pi MCP servers", "1413", "cue-1413"));
        assert!(names("cue", "Pi MCP servers", "1413", "pi mcp servers"));
        assert!(names("cue", "Pi MCP servers", "1413", "Pi MCP servers (#1413)"));
        assert!(names("cue", "Pi MCP servers", "1413", "Pi MCP servers #1413"));
        assert!(!names("cue", "Pi MCP servers", "1413", "cue-1414"));
        assert!(!names("cue", "Pi MCP servers", "", "cue-1413"));
        assert_eq!(old_number("cue", "cue-1413"), Some("1413"));
        assert_eq!(old_number("cue", "cue-1413-2"), Some("1413"));
        assert_eq!(old_number("cue", "cue-lead"), None);
        assert_eq!(old_number("cue", "cue-mini"), None);
    }

    #[test]
    fn a_name_cue_gave_is_told_from_one_you_gave() {
        assert!(cue_gave("cue", "1413", "Pi sessions miss their MCP servers", "Pi sessions miss MCP"));
        assert!(cue_gave("cue", "1413", "Pi sessions miss their MCP servers", "Pi sessions miss MCP 1413"));
        assert!(cue_gave("cue", "1413", "Pi sessions miss their MCP servers", "Pi sessions miss MCP 1413-2"));
        assert!(cue_gave("cue", "7", "#12", "cue-7"));
        assert!(!cue_gave("cue", "1413", "Pi sessions miss their MCP servers", "MCP fixes"));
        assert!(!cue_gave("cue", "1413", "Pi sessions miss their MCP servers", " 1413"));
    }
}
