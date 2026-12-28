//! A repository's own list of private words (#2035): names, machines and private projects that must never be in it,
//! one a line (# starts a comment), in ~/.cue/private-words/<owner>/<name>.txt for its GitHub repository. Outside the
//! repository, so the words themselves are never committed. Read fresh by every landing and push (push_check.rs); a
//! release is checked for the same list (scripts/check-private-words.sh), and stops when there's none.

use std::path::PathBuf;

/// Where the lists are. Under test only the folder a test sets is read, never this Mac's own.
#[cfg(not(test))]
fn lists() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cue/private-words"))
}

#[cfg(test)]
thread_local! {
    static TEST_LISTS: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
fn lists() -> Option<PathBuf> {
    TEST_LISTS.with(|l| l.borrow().clone())
}

/// A test's folder of lists, on its own thread.
#[cfg(test)]
pub(crate) fn set_for_test(dir: PathBuf) {
    TEST_LISTS.with(|l| *l.borrow_mut() = Some(dir));
}

/// The words listed for GitHub repository `repo` ("owner/name"); none when it has no list, or isn't on GitHub ("").
pub(crate) fn listed(repo: &str) -> Vec<String> {
    let Some(dir) = lists().filter(|_| !repo.is_empty()) else { return vec![] };
    std::fs::read_to_string(dir.join(format!("{repo}.txt"))).map(|t| words_in(&t)).unwrap_or_default()
}

/// The words in a list's text: each line trimmed, blank lines and comments left out.
fn words_in(text: &str) -> Vec<String> {
    text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(str::to_string).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_and_blank_lines_arent_words() {
        assert_eq!(words_in("# people\n Robin Sample \r\n\n#zorblax\nquuxcorp\n"), ["Robin Sample", "quuxcorp"]);
    }

    #[test]
    fn a_repository_with_no_list_or_not_on_github_has_no_words() {
        set_for_test(std::env::temp_dir().join("cue-no-such-word-lists"));
        assert_eq!(listed("pat-example/widget"), Vec::<String>::new());
        assert_eq!(listed(""), Vec::<String>::new());
    }
}
