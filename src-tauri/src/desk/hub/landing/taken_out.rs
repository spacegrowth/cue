//! Whether a later commit on a main line took a finished item's work back out (#213), or only built on it (#2111).
//!
//! The rule, for each line the item added that a later commit removes and the main line no longer has:
//! - taken out when the commit puts nothing in its place (a revert of a line it only added, a file deleted, lines dropped),
//!   or when what it puts there brings back text the item's work replaced (a revert, the old text restored in whole or in
//!   part, a file put back as it was, a merge that keeps the old side);
//! - built on when new text takes its place (a later item improving, renaming or rewording it), or the line is added
//!   again elsewhere (a file moved or split, #475).
//! The item counts as taken out once at least half its added lines are.

use crate::desk::hub::landing::git::git;
use crate::desk::DeskItem;

/// Lines worth matching in a diff: with a letter or digit, four characters or more once trimmed (not a lone brace).
fn counts(line: &str) -> bool {
    let t = line.trim();
    t.chars().count() >= 4 && t.chars().any(char::is_alphanumeric)
}

/// One stretch a commit changed in one file (its path after the change): the lines it removed there and those it put in
/// their place, trimmed, only those that count.
#[derive(Default)]
struct Hunk {
    file: String,
    removed: Vec<String>,
    added: Vec<String>,
}

/// Commit `sha`'s changed stretches; a merge's are what it brought onto the line (against its first parent).
fn hunks_of(top: &str, sha: &str) -> Vec<Hunk> {
    let diff = git("", top, &[], &["show", "-m", "--first-parent", "-U0", "--format=", "--no-color", "--no-ext-diff", "--no-textconv", "--no-renames", sha]).unwrap_or_default();
    let mut file = String::new();
    let mut out: Vec<Hunk> = Vec::new();
    for l in diff.lines() {
        if let Some(rest) = l.strip_prefix("diff --git ") {
            file = rest.rsplit_once(" b/").map(|(_, b)| b.to_string()).unwrap_or_default();
        } else if l.starts_with("@@") {
            out.push(Hunk { file: file.clone(), ..Hunk::default() });
        } else if l.starts_with("+++ ") || l.starts_with("--- ") {
            continue;
        } else if let Some(h) = out.last_mut() {
            let (list, body) = match (l.strip_prefix('-'), l.strip_prefix('+')) {
                (Some(b), _) => (&mut h.removed, b),
                (_, Some(b)) => (&mut h.added, b),
                _ => continue,
            };
            if counts(body) {
                list.push(body.trim().to_string());
            }
        }
    }
    out
}

/// Each (file, line) of `hunks`, their added lines or their removed ones.
fn flat(hunks: &[Hunk], added: bool) -> Vec<(String, String)> {
    hunks.iter().flat_map(|h| (if added { &h.added } else { &h.removed }).iter().map(|l| (h.file.clone(), l.clone()))).collect()
}

/// Whether commit `theirs` took `line` (which the item added to `file`) back out, as the module's rule says: `old` is the
/// text the item's work replaced, `put_back` every line `theirs` adds.
fn takes_out(theirs: &[Hunk], put_back: &[(String, String)], old: &[(String, String)], file: &str, line: &str) -> bool {
    let Some(h) = theirs.iter().find(|h| h.file == file && h.removed.iter().any(|l| l == line)) else { return false };
    if put_back.iter().any(|(_, l)| l == line) {
        return false;
    }
    h.added.is_empty() || h.added.iter().any(|l| old.iter().any(|(f, o)| f == file && o == l))
}

/// The first of `new` (commits on `top`'s main line, oldest first; `head` the newest) that takes item `it`'s work
/// back out: made after it, not its own, taking out at least half its added lines (the module's rule), which `head` no
/// longer has. "<short> (<subject>)", when one does.
pub(crate) fn taken_out_by(top: &str, head: &str, it: &DeskItem, new: &[&str]) -> Option<String> {
    let shas: Vec<&str> = it.commit_in.iter().map(|(_, s)| s.as_str()).collect();
    let is_ancestor = |a: &str, b: &str| matches!(crate::safe_git::run("", top, &[], &["merge-base", "--is-ancestor", a, b]), Ok((_, 0)));
    // Its commits on this main line (a commit taken back by Undo, or in another repository, isn't).
    let on: Vec<&str> = shas.iter().copied().filter(|s| is_ancestor(s, head)).collect();
    let mine: Vec<Hunk> = on.iter().flat_map(|s| hunks_of(top, s)).collect();
    let (added, old) = (flat(&mine, true), flat(&mine, false));
    if added.is_empty() {
        return None;
    }
    let mut now_in: Vec<(String, Vec<String>)> = Vec::new();
    for c in new {
        if shas.iter().any(|s| c.starts_with(s)) || !on.iter().all(|s| is_ancestor(s, c)) {
            continue;
        }
        let theirs = hunks_of(top, c);
        let put_back = flat(&theirs, true);
        let mut gone = 0;
        for (file, line) in added.iter().filter(|(f, l)| takes_out(&theirs, &put_back, &old, f, l)) {
            if !now_in.iter().any(|(f, _)| f == file) {
                let text = git("", top, &[], &["show", &format!("{head}:{file}")]).unwrap_or_default();
                now_in.push((file.clone(), text.lines().map(|l| l.trim().to_string()).collect()));
            }
            if now_in.iter().find(|(f, _)| f == file).is_some_and(|(_, ls)| !ls.contains(line)) {
                gone += 1;
            }
        }
        if gone > 0 && gone * 2 >= added.len() {
            let short = git("", top, &[], &["log", "-1", "--format=%h (%s)", c]).map(|l| l.trim().to_string()).unwrap_or_else(|| c[..c.len().min(8)].to_string());
            return Some(short);
        }
    }
    None
}
