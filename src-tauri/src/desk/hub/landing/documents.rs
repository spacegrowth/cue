//! A landing that changed only documents (#1395): nothing a build, a test or a step after landing reads changed, so
//! no full run is made for it (full_run.rs) and its project's steps after landing don't run (finish.rs). A code change
//! in the same landing, or since the last run that passed, still gets both.

use crate::desk::hub::landing::main_line::{main_checkout, same_dir};
use crate::desk::hub::prelude::*;

/// Documents the app is built from all the same (`include_str!`): a change to one is a change to the app. The test
/// below keeps this list whole.
const BUILT_IN: &[&str] = &["docs/desk-routing-rules.md"];

/// Whether `path` (from the repository's top) is a document: Markdown or a picture under docs/ or work/, a Markdown
/// file at the top, a licence. Markdown anywhere else may be part of what's built (the lead's skills are), a settings
/// file under docs/ is read by the code check, and neither counts.
pub(crate) fn is_document(path: &str) -> bool {
    let path = path.trim();
    if BUILT_IN.contains(&path) {
        return false;
    }
    let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
    let ends = |all: &[&str]| all.iter().any(|e| name.ends_with(e));
    let kept = path.starts_with("docs/") || path.starts_with("work/");
    let words = ends(&[".md", ".markdown"]) && (kept || !path.contains('/'));
    let picture = ends(&[".png", ".jpg", ".jpeg", ".gif", ".webp", ".svg", ".pdf"]) && kept;
    words || picture || path == "LICENSE"
}

/// Whether commits `a` and `b` of `repo` differ only in documents. Git can't say: no.
pub(crate) fn only_documents_between(repo: &str, a: &str, b: &str) -> bool {
    crate::install::live_ui::changed_between(repo, a, b).is_some_and(|paths| paths.iter().all(|p| is_document(p)))
}

impl Hub {
    /// Whether what item `id` landed on `top` (the commits Cue made for it there, and what it merged) changed only
    /// documents. An item with no commit there: no.
    pub(crate) fn landed_only_documents(&self, id: &str, top: &str) -> bool {
        let Some(it) = self.read(|st| st.desk.item(id).cloned()) else { return false };
        let merges = it.finish.as_ref().map(|f| f.merges.clone()).unwrap_or_default();
        let here = |folder: &str| main_checkout(folder).is_some_and(|(m, _)| same_dir(&m, top));
        let own: Vec<String> = it.commit_in.iter().chain(&merges).filter(|(folder, _)| here(folder)).map(|(_, sha)| sha.clone()).collect();
        !own.is_empty() && own.iter().all(|sha| crate::install::live_ui::changed_in(top, sha).is_some_and(|paths| paths.iter().all(|p| is_document(p))))
    }
}

#[cfg(test)]
mod tests {
    use super::is_document;
    use std::path::{Path, PathBuf};

    #[test]
    fn documents_are_markdown_and_pictures_kept_apart_from_the_code() {
        for p in ["docs/reviews/test-speed-review.md", "docs/text-size-review/6-desk.png", "work/702-notes.md", "README.md", "LICENSE", "docs/Plan.MD"] {
            assert!(is_document(p), "{p}");
        }
        for p in ["src-tauri/src/desk/lead_skills/core.md", "docs/desk-routing-rules.md", "docs/dev/lint-allow.toml", "work/583-loop-folder.patch", "tests/ui/scenarios/README.md", "ui/desk/list.js", "a.txt", "package.json", ".claude/skills/cue-desk-item/SKILL.md"] {
            assert!(!is_document(p), "{p}");
        }
    }

    /// Every file under `dir` with one of the endings `ends`.
    fn files(dir: &Path, ends: &[&str], into: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                files(&p, ends, into);
            } else if ends.iter().any(|x| p.to_string_lossy().ends_with(x)) {
                into.push(p);
            }
        }
    }

    /// `path` with its `..` parts taken out.
    fn tidy(path: &Path) -> PathBuf {
        let mut out = PathBuf::new();
        for part in path.components() {
            match part {
                std::path::Component::ParentDir => {
                    out.pop();
                }
                std::path::Component::CurDir => {}
                other => out.push(other),
            }
        }
        out
    }

    /// A file the source builds in is never taken for a document: a landing that changes one gets its full run.
    #[test]
    fn no_file_built_into_the_app_or_its_checks_counts_as_a_document() {
        let top = tidy(&Path::new(env!("CARGO_MANIFEST_DIR")).join(".."));
        let mut sources = Vec::new();
        files(&top.join("src-tauri/src"), &[".rs"], &mut sources);
        files(&top.join("src-tauri/xtask/src"), &[".rs"], &mut sources);
        assert!(sources.len() > 100, "the source was found: {}", sources.len());
        let mut seen = 0;
        for file in sources {
            let text = std::fs::read_to_string(&file).unwrap_or_default();
            for call in ["include_str!(\"", "include_bytes!(\""] {
                for rest in text.split(call).skip(1) {
                    let Some(named) = rest.split('"').next() else { continue };
                    let full = tidy(&file.parent().unwrap().join(named));
                    let Ok(from_top) = full.strip_prefix(&top) else { continue };
                    seen += 1;
                    let from_top = from_top.to_string_lossy().replace('\\', "/");
                    assert!(!is_document(&from_top), "{from_top} is built in by {}: add it to BUILT_IN", file.display());
                }
            }
        }
        assert!(seen > 10, "built-in files were found: {seen}");
    }
}
