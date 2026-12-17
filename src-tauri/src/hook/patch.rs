//! Codex's file edits: its `apply_patch` tool, which its PreToolUse hook sends as
//! `{"tool_name": "apply_patch", "tool_input": {"command": "*** Begin Patch\n*** Add File: …"}}` (seen from a real
//! Codex). Only where a patch writes matters to Cue's checks (an item's holder stays in its copy, #483), so the hook
//! sends just its file lines, never the text it writes.

/// The lines of `patch` that say which files it writes: `*** Add File: p`, `*** Update File: p`, `*** Delete File: p`
/// and `*** Move to: p`, one per line.
pub(crate) fn file_lines(patch: &str) -> String {
    patch.lines().filter(|l| path_of(l).is_some()).collect::<Vec<_>>().join("\n")
}

/// Every file `patch` writes (its file lines' paths), each once, as written there: whole, or relative to the session's
/// folder.
pub(crate) fn paths(patch: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for p in patch.lines().filter_map(path_of) {
        if !out.iter().any(|o| o == p) {
            out.push(p.to_string());
        }
    }
    out
}

/// Whether `patch` deletes a file (`*** Delete File: p`): Ask me before's "data", as a shell `rm` is. A move
/// (`*** Update File: a` then `*** Move to: b`) is no deletion, its text kept; it writes both paths, so both are checked
/// against the item's copy (`paths` names each), and it stays in the copy only when both are in it.
/// Read by the same parser as `paths`: a "Delete File:" line with no path names no file and deletes nothing.
pub(crate) fn deletes(patch: &str) -> bool {
    patch.lines().filter_map(file_line).any(|(head, _)| head == DELETE)
}

const DELETE: &str = "*** Delete File: ";

/// A patch's file line: its header and the path after it. None for any other line, or a header with no path.
fn file_line(line: &str) -> Option<(&'static str, &str)> {
    let l = line.trim_end();
    ["*** Add File: ", "*** Update File: ", DELETE, "*** Move to: "].into_iter().find_map(|h| Some((h, l.strip_prefix(h)?.trim()))).filter(|(_, p)| !p.is_empty())
}

fn path_of(line: &str) -> Option<&str> {
    file_line(line).map(|(_, p)| p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_patch_is_read_for_the_files_it_writes_and_nothing_else() {
        let patch = "*** Begin Patch\n*** Add File: /w/new.rs\n+fn main() {}\n*** Update File: src/a.rs\n*** Move to: src/b.rs\n@@\n-old\n+*** Add File: not/a/header\n*** Delete File: /w/gone.txt\n*** End Patch\n";
        assert_eq!(paths(patch), ["/w/new.rs", "src/a.rs", "src/b.rs", "/w/gone.txt"]);
        let lines = file_lines(patch);
        assert!(!lines.contains("fn main") && !lines.contains("old"), "the text it writes stays out: {lines}");
        assert_eq!(paths(&lines), paths(patch));
    }

    #[test]
    fn a_patch_deleting_a_file_is_a_deletion_and_a_move_is_not() {
        assert!(deletes("*** Begin Patch\n*** Delete File: /w/gone.txt\n*** End Patch"));
        assert!(deletes(&file_lines("*** Begin Patch\n*** Delete File: gone.txt  \n*** End Patch")), "read from its file lines too");
        assert!(!deletes("*** Begin Patch\n*** Update File: a.rs\n*** Move to: b.rs\n*** End Patch"));
        assert!(!deletes("*** Begin Patch\n*** Update File: a.rs\n@@\n+*** Delete File: in its text\n*** End Patch"), "a line it writes isn't one");
        assert!(!deletes(""));
        assert!(!deletes("*** Begin Patch\n*** Delete File:\n*** Delete File:   \n*** End Patch"), "no path: no file deleted");
        assert!(!deletes("*** Delete File:x"), "not a header (no space after the colon), as `paths` reads it");
    }

    #[test]
    fn a_moved_file_names_both_its_old_and_new_path() {
        assert_eq!(paths("*** Update File: /copy/a.rs\n*** Move to: /elsewhere/a.rs"), ["/copy/a.rs", "/elsewhere/a.rs"]);
        assert_eq!(paths("*** Update File: /elsewhere/a.rs\n*** Move to: /copy/a.rs"), ["/elsewhere/a.rs", "/copy/a.rs"]);
    }
}
