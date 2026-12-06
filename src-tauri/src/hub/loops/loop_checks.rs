//! A report loop's checks page (#1402, docs/reviews/bug-loop-approach.md A1): a file in its project listing what must
//! work, one check a line with a short name. Its lead ends each FOUND line with `| check: <name>`; Cue checks the name
//! against the page, and one the page doesn't have becomes "new". The Desk lead then reads each problem under its
//! check's name.

use super::loop_report::Finding;

/// The word a problem no check on the page covers goes under.
pub(crate) const NEW: &str = "new";

/// The page as New loop's Copy template gives it (ui/loops/form.js LP_CHECKS_TEMPLATE says the same; a test holds them
/// equal).
pub(crate) const TEMPLATE: &str = "# Checks\n\nWhat must work, one check a line: its short name, then what must work in one plain sentence, whether it's tested\nagainst the real thing or a stand-in, and whether a command can test it or it needs a session.\n\n- send-long: a message over 8,000 characters to an idle session is read within a few seconds | real | session\n- tests-pass: the fast tests pass | stand-in | command\n";

/// The check names on page `text`: a list line (`- name: …`, the name may be in backticks or bold) or a table row
/// (`| name | … |`) whose first word is a short name (letters, digits, `-`, `_`, `.`), each once, in order.
pub(crate) fn names(text: &str) -> Vec<String> {
    checks(text).into_iter().map(|(n, _)| n).collect()
}

/// The checks on page `text` as `names` finds them, each with whether it needs a session to try (a part of its line,
/// between `|`s, that says `session`; the page's other checks a command tests).
fn checks(text: &str) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = vec![];
    let mut in_code = false;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code {
            continue;
        }
        let name = if let Some(rest) = l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")) {
            rest.split_once(':').map(|(n, _)| n)
        } else if let Some(rest) = l.strip_prefix('|') {
            rest.split_once('|').map(|(n, _)| n)
        } else {
            None
        };
        let Some(n) = name.map(|n| n.trim().trim_matches(['`', '*']).trim()) else { continue };
        if is_name(n) && !out.iter().any(|(o, _)| o == n) {
            let session = l.split('|').skip(1).any(|p| p.trim().trim_matches(['`', '*']).eq_ignore_ascii_case("session"));
            out.push((n.to_string(), session));
        }
    }
    out
}

/// The checks on the page `path` names (for a run in `cwd`) that need a session to try, or why it couldn't be read.
pub(crate) fn needing_a_session(cwd: &str, path: &str) -> Result<Vec<String>, String> {
    let (at, names) = read(cwd, path);
    names.map_err(|why| format!("{at}: {why}"))?;
    let text = std::fs::read_to_string(&at).map_err(|e| e.to_string())?;
    Ok(checks(&text).into_iter().filter(|(_, s)| *s).map(|(n, _)| n).collect())
}

/// A check's short name: no spaces, starts with a letter or digit, only letters, digits, `-`, `_`, `.`; not a table's
/// rule (`---`) or its head (`name`).
fn is_name(n: &str) -> bool {
    n.len() <= 60
        && n.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && n.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && !n.eq_ignore_ascii_case("name")
        && !n.eq_ignore_ascii_case("check")
}

/// The page `path` names, for a run in `cwd`: its path (`path` taken from `cwd` unless it's a full one, `~/` from
/// home), and its check names, or why it couldn't be read.
pub(crate) fn read(cwd: &str, path: &str) -> (String, Result<Vec<String>, String>) {
    let p = path.trim();
    let full = match p.strip_prefix("~/") {
        Some(rest) => std::env::var("HOME").map(|h| std::path::Path::new(&h).join(rest)).unwrap_or_else(|_| p.into()),
        None => std::path::Path::new(cwd).join(p),
    };
    let shown = full.display().to_string();
    match std::fs::read_to_string(&full) {
        Err(e) => (shown, Err(format!("couldn't read it ({e})"))),
        Ok(text) => match names(&text) {
            n if n.is_empty() => (shown, Err("it lists no checks (a line like `- send-long: …`)".into())),
            n => (shown, Ok(n)),
        },
    }
}

/// The check a FOUND line names (`check: <name>`, taken out of its details), as on the page (`known`, any case), or
/// "new" when it names none or one the page doesn't have.
pub(crate) fn check_of(f: &mut Finding, known: &[String]) -> String {
    let at = f.more.iter().position(|m| m.split_once(':').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case("check")));
    let said = at.map(|i| f.more.remove(i)).and_then(|m| m.split_once(':').map(|(_, v)| v.trim().trim_matches(['`', '*', '"']).trim().to_string())).unwrap_or_default();
    known.iter().find(|k| k.eq_ignore_ascii_case(&said)).cloned().unwrap_or_else(|| NEW.to_string())
}

/// Each problem run `run` found, as (its check, or "new"; its short line) (#1404): what an ITEM line filed from it is
/// matched against. All "new" with no checks page.
pub(crate) fn run_found(run: &crate::db::Run) -> Vec<(String, String)> {
    let known = if run.checks.is_empty() { vec![] } else { read(&run.cwd, &run.checks).1.unwrap_or_default() };
    run.rounds.iter().flat_map(|r| r.found.iter()).map(|f| {
        let mut parts = super::loop_report::finding(f);
        (check_of(&mut parts, &known), parts.title)
    }).collect()
}

/// What a report loop's lead is told of its page, in round 1 and each carry-on: where it is, its check names, and to
/// name one on each FOUND line. "" with no page.
pub(crate) fn lead_words(cwd: &str, path: &str) -> String {
    if path.trim().is_empty() {
        return String::new();
    }
    match read(cwd, path) {
        (at, Ok(names)) => format!(
            "\n\nThis loop's checks page is {at}: read it first; it says what must work. End each FOUND line with `| check: <the name of the check it breaks>`, one of: {}. A problem no check on the page covers gets `| check: new`.",
            names.join(", ")
        ),
        (at, Err(why)) => format!("\n\nThis loop's checks page is {at}, but Cue {why}. End each FOUND line with `| check: new`."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::loops::loop_report::finding;

    #[test]
    fn a_pages_check_names_are_its_list_lines_and_table_rows() {
        let page = "# Checks\n\nIntro: not a check.\n\n- send-long: a long message is read | real | session\n- `lead-chat`: no message twice\n* **route.cap**: two open at most\n- not a name: has spaces\n\n| name | what |\n|---|---|\n| landing | lands as one commit |\n\n```\n- in-code: skipped\n```\n- send-long: again\n";
        assert_eq!(names(page), ["send-long", "lead-chat", "route.cap", "landing"]);
        assert_eq!(names(TEMPLATE), ["send-long", "tests-pass"]);
    }

    #[test]
    fn a_check_needs_a_session_when_its_line_says_so() {
        let page = "- send-long: a long message is read | real | session\n- tests-pass: the fast tests pass | stand-in | command\n- quick: a session answers fast | real | `Session`\n| landing | lands as one commit | real | session |\n| search | finds | stand-in | command |\n";
        let marked: Vec<(String, bool)> = checks(page);
        assert_eq!(marked.iter().filter(|(_, s)| *s).map(|(n, _)| n.as_str()).collect::<Vec<_>>(), ["send-long", "quick", "landing"]);
        assert_eq!(checks(TEMPLATE), [("send-long".to_string(), true), ("tests-pass".to_string(), false)]);
    }

    #[test]
    fn new_loops_copy_template_is_this_one() {
        let js = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../ui/loops/form.js")).unwrap();
        assert!(js.contains(&format!("const LP_CHECKS_TEMPLATE = {};", serde_json::to_string(TEMPLATE).unwrap())));
    }

    #[test]
    fn a_found_lines_check_is_one_on_the_page_or_new() {
        let known = vec!["send-long".to_string(), "lead-chat".to_string()];
        let mut f = finding("high | Long messages are never read | where: send log | check: Send-Long | fix: x");
        assert_eq!(check_of(&mut f, &known), "send-long");
        assert_eq!(f.more, ["where: send log", "guess: x"]);
        assert_eq!(check_of(&mut finding("low | A | check: login"), &known), NEW);
        assert_eq!(check_of(&mut finding("low | A | where: b"), &known), NEW);
    }

    #[test]
    fn the_page_is_read_from_the_loops_folder() {
        let dir = std::env::temp_dir().join(format!("cue-checks-page-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("docs")).unwrap();
        std::fs::write(dir.join("docs/checks.md"), TEMPLATE).unwrap();
        let cwd = dir.to_string_lossy().to_string();
        assert_eq!(read(&cwd, "docs/checks.md").1, Ok(vec!["send-long".to_string(), "tests-pass".to_string()]));
        assert!(lead_words(&cwd, "docs/checks.md").contains("one of: send-long, tests-pass."));
        assert!(read(&cwd, "none.md").1.is_err());
        assert!(lead_words(&cwd, "none.md").contains("`| check: new`"));
        assert_eq!(lead_words(&cwd, ""), "");
        std::fs::remove_dir_all(&dir).ok();
    }
}
