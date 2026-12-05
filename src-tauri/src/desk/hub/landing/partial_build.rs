//! An item's commit with files of it left out (#830's rule, finish.rs `to_commit`: another session is editing them, or
//! its changes in them can't be told apart) is built before it reaches main (#1254). #1251's first commit left out the
//! files the rest of it needed, main didn't build until its next commit, and every install in between failed. The
//! commit as it would be is made on no branch and built in a clean copy (tree_files.rs `check_steps_on`); one that
//! doesn't build goes back to its holder with the files left out and the build's error, nothing committed. A
//! repository Cue knows no build for (none of its check's steps is a build) lands as before.

use crate::desk::hub::landing::commit::trial_commit;
use crate::desk::hub::landing::main_line::{main_checkout, same_dir};
use crate::desk::hub::prelude::*;
use crate::desk::hub::theirs::theirs::Part;
use crate::desk::DeskItem;

/// Cue's own build of a clean copy of `repo`, as a step of a check (desk/lands.rs): its Rust, tests too, compiled
/// without the add-on. The programs git ignores and the build expects (cue-host's, the voice helpers) are the main
/// checkout's, as scripts/full-run.sh `make_buildable` does.
pub(crate) fn cue_build(repo: &str) -> String {
    let q = format!("'{}'", repo.trim_end_matches('/').replace('\'', "'\\''"));
    format!("[Build] mkdir -p src-tauri/binaries && {{ cp -p {q}/src-tauri/binaries/* src-tauri/binaries/ 2>/dev/null; cd src-tauri && cargo check --workspace --all-targets --quiet; }}")
}

/// Whether the main checkout `repo` has cue-host's program for `cue_build` to take: without it the build can't run
/// here, and nothing is built (an item never goes back for a build that couldn't start).
pub(crate) fn cue_buildable(repo: &str) -> bool {
    std::fs::read_dir(std::path::Path::new(repo).join("src-tauri/binaries")).into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().starts_with("cue-host-"))
}

/// What the item's row and its holder are told when its commit without the files left out doesn't build.
pub(crate) const PARTIAL_UNBUILT: &str = "Without its files left out for other sessions, its commit doesn't build";

impl Hub {
    /// Item `it`'s commit (`todo`, `parts`), files `left` out of it (absolute): built first in each repository a file
    /// was left out of. True when one didn't build and it went back to its holder: nothing is committed.
    pub(crate) fn partial_unbuilt(&self, it: &DeskItem, todo: &[(String, Vec<String>)], parts: &[Part], left: &[String]) -> bool {
        if left.is_empty() || todo.is_empty() {
            return false;
        }
        let mut tops: Vec<String> = Vec::new();
        for (folder, paths) in todo {
            let Some((top, _)) = main_checkout(folder) else { continue };
            // The files left out of this repository: named from the item's folder as given, or from git's own path
            // for its checkout (a link resolved: /var is /private/var).
            let ours: Vec<String> = left.iter().filter_map(|f| relative(f, folder).or_else(|| relative(f, &top))).collect();
            if tops.iter().any(|t| same_dir(t, &top)) || ours.is_empty() {
                continue;
            }
            tops.push(top.clone());
            let mine: Vec<&Part> = parts.iter().filter(|p| p.folder == *folder && paths.contains(&p.path)).collect();
            // git couldn't make it: the commit itself says why, as before.
            let Ok(sha) = trial_commit(folder, paths, &mine) else { continue };
            let Some(Err(log)) = self.build_of(it, &top, &sha) else { continue };
            let first = crate::desk::first_error_lines(&log, 1);
            let first = if first.is_empty() { String::new() } else { format!(": {first}") };
            let question = format!("{PARTIAL_UNBUILT}{first}. Left out: {}. Make its part build on its own, or wait for those sessions and say DONE again", ours.join(", "));
            self.finish_back(it, &question, "check_failed", &log, true);
            return true;
        }
        false
    }

    /// Whether `commit` of `top` builds: Cue's own build for its source (the installer's), else the build steps of
    /// the item's project's check. None: no build known.
    fn build_of(&self, it: &DeskItem, top: &str, commit: &str) -> Option<Result<(), String>> {
        if let Some(r) = self.installer().builds(top, commit) {
            return Some(r);
        }
        // Its check as its answer at DONE says (#1334).
        let crate::desk::lands::Check::Steps(steps) = self.item_check(&it.id, crate::desk::hub::landing::other_repo::lands_project(it), top, &it.way) else { return None };
        let builds: Vec<String> = steps.into_iter().filter(|s| crate::desk::look::kind_of(crate::desk::lands::step_run(s)) == Some("build")).collect();
        if builds.is_empty() {
            return None;
        }
        Some(crate::desk::hub::landing::tree_files::check_steps_on(top, commit, &builds, &|_| {}).map_err(|e| format!("\"{}\" {}\n{}", e.step, e.why, e.said).trim().to_string()))
    }
}

/// Absolute path `file` relative to `folder`, when it's inside it.
fn relative(file: &str, folder: &str) -> Option<String> {
    file.strip_prefix(folder.trim_end_matches('/')).filter(|r| r.starts_with('/')).map(|r| r.trim_start_matches('/').to_string())
}
