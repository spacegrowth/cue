//! Ask me before → Deleting files → "Ask, except what can be rebuilt" (#2097): a delete goes ahead without asking only
//! when every folder it deletes is build output Cue could clear itself (desk/build_files.rs, hub/landing/disk.rs):
//!
//! - named in full (no variable, wildcard, `~` or `..`), on this Mac, and there now as a folder, not a link, with no
//!   link on the way to it;
//! - inside the project's own folder or one of its copies (an item's, a teammate's): a checkout of the same repository;
//! - a build folder: one the Desk's lists name (set or suggested), or a folder of a name a build makes (`target`,
//!   `node_modules`, …), or inside one;
//! - ignored by git there, with nothing git tracks in it.
//!
//! Anything else asks as before: a path it can't be sure of, a file, Docker volumes, databases, a branch, `git clean`,
//! work not committed or not landed (git tracks it or doesn't ignore it). One-way.rs reads the command; this only
//! answers for one path.

use std::path::{Path, PathBuf};

/// Whether `path`, as a delete in a command run in folder `cwd` names it, is a build folder of the project at `top`
/// (its folder on this Mac) that can be rebuilt. `named`: the Desk's own build folder entries (clear and trim).
pub fn can_rebuild(path: &str, cwd: &str, top: &str, named: &[String]) -> bool {
    let p = path.trim_end_matches('/');
    if p.is_empty() || p.starts_with('-') || p.contains(['$', '`', '~', '*', '?', '[', '{']) || p.split('/').any(|c| c == "..") || top.is_empty() {
        return false;
    }
    let abs = if p.starts_with('/') { PathBuf::from(p) } else { Path::new(cwd).join(p.trim_start_matches("./")) };
    let Some(real) = real_dir(&abs) else { return false };
    let Some(checkout) = git_line(&real, &["rev-parse", "--show-toplevel"]).map(PathBuf::from) else { return false };
    // The same repository as the project's: its own folder, or a copy of it.
    let common = |d: &Path| git_line(d, &["rev-parse", "--path-format=absolute", "--git-common-dir"]).and_then(|g| std::fs::canonicalize(g).ok());
    if common(&real).is_none() || common(&real) != common(Path::new(top)) {
        return false;
    }
    let Ok(rel) = real.strip_prefix(std::fs::canonicalize(&checkout).unwrap_or(checkout.clone())) else { return false };
    let rel = rel.to_string_lossy().to_string();
    if rel.is_empty() || rel.split('/').any(|c| c == ".git") {
        return false;
    }
    build_folder(&rel, named) && crate::desk::build_files::ignored(&checkout, &rel) && nothing_tracked(&checkout, &rel)
}

/// `abs` as a real folder: there now, not a link, nor reached through one.
fn real_dir(abs: &Path) -> Option<PathBuf> {
    let meta = std::fs::symlink_metadata(abs).ok()?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return None;
    }
    let real = std::fs::canonicalize(abs).ok()?;
    let parent = std::fs::canonicalize(abs.parent()?).ok()?;
    (real == parent.join(abs.file_name()?)).then_some(real)
}

/// Whether `rel` (in its checkout) is a build folder, or inside one: one of the Desk's entries, or a folder of a name
/// a build makes.
fn build_folder(rel: &str, named: &[String]) -> bool {
    let parts: Vec<&str> = rel.split('/').collect();
    (1..=parts.len()).any(|n| {
        let at = parts[..n].join("/");
        named.iter().any(|e| e.trim_end_matches("/*") == at) || crate::desk::build_files::build_names().contains(&parts[n - 1])
    })
}

/// Whether git tracks nothing in `rel`.
fn nothing_tracked(checkout: &Path, rel: &str) -> bool {
    matches!(crate::safe_git::run("", &checkout.to_string_lossy(), &[], &["ls-files", "--", rel]), Ok((out, 0)) if out.trim().is_empty())
}

/// git's one line of output in `dir`, when it says one.
fn git_line(dir: &Path, args: &[&str]) -> Option<String> {
    let (out, code) = crate::safe_git::run("", &dir.to_string_lossy(), &[], args).ok()?;
    let line = out.trim().to_string();
    (code == 0 && !line.is_empty()).then_some(line)
}

#[cfg(test)]
#[path = "rebuildable_tests.rs"]
mod tests;
