//! Loops' git helpers for a loop's folder (hub/loops/runner.rs): put it back as it was, its diff as a fingerprint and
//! as text, a new branch, which files are tests, and HEAD read without git. Inside `changes` for its Base and git.

use super::{git, untracked, Base};

/// The folder put back as it was at `base` (a loop discarded): tracked files as they were then (one added since is
/// removed), and the files that are new and untracked since then deleted. What it held first, its new files too, is
/// kept as a commit object (`keep_all`, touching nothing) whose id is returned, so `git checkout <id> -- .` brings it
/// all back; "" when there was nothing to keep. This Mac's folders only.
pub fn restore(base: &Base) -> Result<String, String> {
    if !base.machine.is_empty() {
        return Err("Discard puts back a folder on this Mac only".into());
    }
    let root = base.root.as_str();
    let kept = keep_all(root)?;
    git(root, &["restore", &format!("--source={}", base.commit), "--staged", "--worktree", "--", "."]).ok_or("git couldn't put the files back")?;
    for path in untracked(root).into_iter().filter(|p| !base.had(p)) {
        let _ = std::fs::remove_file(std::path::Path::new(root).join(&path));
    }
    Ok(kept)
}

/// Only `files` (paths from the repo's top) put back as they were at `base` (a loop discarded in a folder other
/// sessions work in too): each one there then as it was (staged and in the folder), each one new since removed (from
/// git's index too, when it was added); every other file in the folder, changed or not, as it is. What the folder held
/// first is kept as `restore` keeps it, its id returned ("" nothing to keep). This Mac's folders only.
pub fn restore_files(base: &Base, files: &[String]) -> Result<String, String> {
    if !base.machine.is_empty() {
        return Err("Discard puts back a folder on this Mac only".into());
    }
    let root = base.root.as_str();
    if files.is_empty() {
        return Ok(String::new());
    }
    let kept = keep_all(root)?;
    let paths = |args: &[&str], list: &[&String]| -> Option<String> {
        let mut all: Vec<&str> = args.to_vec();
        all.push("--");
        all.extend(list.iter().map(|f| f.as_str()));
        git(root, &all)
    };
    // The ones its start had: `ls-tree` names each that's in its start's tree.
    let listed = paths(&["ls-tree", "-r", "--name-only", &base.commit], &files.iter().collect::<Vec<_>>()).ok_or("git couldn't read the folder's start")?;
    let then: std::collections::HashSet<&str> = listed.lines().collect();
    let (was, new): (Vec<&String>, Vec<&String>) = files.iter().partition(|f| then.contains(f.as_str()));
    if !was.is_empty() {
        paths(&["restore", &format!("--source={}", base.commit), "--staged", "--worktree"], &was).ok_or("git couldn't put the files back")?;
    }
    for f in new.into_iter().filter(|f| !base.had(f)) {
        let _ = git(root, &["rm", "-q", "--cached", "--ignore-unmatch", "--", f]);
        let _ = std::fs::remove_file(std::path::Path::new(root).join(f.as_str()));
    }
    Ok(kept)
}

/// Everything in the folder at `root` as it is now (edited files and new ones git doesn't ignore) as a commit on top
/// of HEAD, written through an index of its own: the folder, its index, its branches and its stash list untouched.
/// Its id; "" when nothing differs from HEAD. (`git stash create` keeps only edits to tracked files: a loop's new
/// files would be deleted and not kept.)
fn keep_all(root: &str) -> Result<String, String> {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let index = std::env::temp_dir().join(format!("cue-keep-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let index_s = index.to_string_lossy().to_string();
    let filters = crate::safe_git::no_repo_filters("", root);
    // Its own index, and a committer of its own: the object is Cue's (no branch points at it), whatever git's config.
    let env = [("GIT_INDEX_FILE", index_s.as_str()), ("GIT_AUTHOR_NAME", "Cue"), ("GIT_AUTHOR_EMAIL", "cue@localhost"), ("GIT_COMMITTER_NAME", "Cue"), ("GIT_COMMITTER_EMAIL", "cue@localhost")];
    let g = |args: &[&str]| crate::safe_git::run_env("", root, &filters, &env, args).ok().filter(|(_, code)| *code == 0).map(|(out, _)| out.trim().to_string());
    let kept = (|| {
        let head = g(&["rev-parse", "HEAD"])?;
        g(&["read-tree", "HEAD"])?;
        g(&["add", "-A", "--", "."])?;
        let tree = g(&["write-tree"])?;
        if g(&["rev-parse", "HEAD^{tree}"]).as_deref() == Some(tree.as_str()) {
            return Some(String::new());
        }
        g(&["commit-tree", &tree, "-p", &head, "-m", "What a Cue loop changed, kept before Discard put the folder back"])
    })();
    let _ = std::fs::remove_file(&index);
    kept.ok_or_else(|| "git couldn't keep what it changed, so nothing was put back".to_string())
}

/// The folder's branch ("" detached or outside a repo) and HEAD's commit, on this Mac.
pub fn branch_and_head(cwd: &str) -> (String, String) {
    let branch = git(cwd, &["rev-parse", "--abbrev-ref", "HEAD"]).map(|s| s.trim().to_string()).filter(|b| b != "HEAD").unwrap_or_default();
    let head = git(cwd, &["rev-parse", "HEAD"]).map(|s| s.trim().to_string()).unwrap_or_default();
    (branch, head)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::changes::{base, since, tests::repo};

    #[test]
    fn restore_puts_the_folder_back_as_it_was_at_the_base_and_keeps_what_it_held() {
        let dir = repo();
        // Uncommitted before: kept as it was.
        std::fs::write(format!("{dir}/a.txt"), "one\ntwo\nthree\n").unwrap();
        std::fs::write(format!("{dir}/old.txt"), "x\n").unwrap();
        let b = base(&dir).unwrap();
        // Since: a.txt edited, a tracked file added, an untracked one made.
        std::fs::write(format!("{dir}/a.txt"), "changed\n").unwrap();
        std::fs::write(format!("{dir}/added.txt"), "a\n").unwrap();
        git(&dir, &["add", "added.txt"]).unwrap();
        std::fs::write(format!("{dir}/new.txt"), "n\n").unwrap();
        let kept = restore(&b).unwrap();
        assert_eq!(std::fs::read_to_string(format!("{dir}/a.txt")).unwrap(), "one\ntwo\nthree\n");
        assert_eq!(std::fs::read_to_string(format!("{dir}/old.txt")).unwrap(), "x\n", "untracked before: left");
        assert!(!std::path::Path::new(&format!("{dir}/added.txt")).exists() && !std::path::Path::new(&format!("{dir}/new.txt")).exists());
        assert_eq!(since(&b), None);
        // What it held is a commit with the discarded edit and its new files (tracked or not); the stash list and the
        // index are untouched, and `git checkout <kept> -- .` brings it all back.
        assert_eq!(git(&dir, &["show", &format!("{kept}:a.txt")]).unwrap(), "changed\n");
        assert_eq!(git(&dir, &["show", &format!("{kept}:new.txt")]).unwrap(), "n\n");
        assert_eq!(git(&dir, &["show", &format!("{kept}:added.txt")]).unwrap(), "a\n");
        assert_eq!(git(&dir, &["stash", "list"]).unwrap(), "");
        git(&dir, &["checkout", &kept, "--", "."]).unwrap();
        assert_eq!(std::fs::read_to_string(format!("{dir}/new.txt")).unwrap(), "n\n");
        assert_eq!(std::fs::read_to_string(format!("{dir}/a.txt")).unwrap(), "changed\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn in_a_shared_folder_only_the_runs_own_files_are_put_back_and_another_sessions_stay() {
        let dir = repo();
        std::fs::write(format!("{dir}/b.txt"), "b\n").unwrap();
        git(&dir, &["add", "b.txt"]).unwrap();
        git(&dir, &["commit", "-qm", "b"]).unwrap();
        let b = base(&dir).unwrap();
        // The run: edits a.txt, adds a tracked file and an untracked one, deletes b.txt.
        std::fs::write(format!("{dir}/a.txt"), "the run's\n").unwrap();
        std::fs::write(format!("{dir}/added.txt"), "a\n").unwrap();
        git(&dir, &["add", "added.txt"]).unwrap();
        std::fs::write(format!("{dir}/new.txt"), "n\n").unwrap();
        std::fs::remove_file(format!("{dir}/b.txt")).unwrap();
        // Another session in the same folder meanwhile: a file of its own, edited, and a new one, staged.
        std::fs::write(format!("{dir}/theirs.txt"), "theirs\n").unwrap();
        git(&dir, &["add", "theirs.txt"]).unwrap();
        std::fs::write(format!("{dir}/notes.md"), "mine\n").unwrap();
        let own: Vec<String> = ["a.txt", "added.txt", "new.txt", "b.txt"].map(String::from).to_vec();
        let kept = restore_files(&b, &own).unwrap();
        assert_eq!(std::fs::read_to_string(format!("{dir}/a.txt")).unwrap(), "one\ntwo\n");
        assert_eq!(std::fs::read_to_string(format!("{dir}/b.txt")).unwrap(), "b\n", "a file it deleted is back");
        assert!(!std::path::Path::new(&format!("{dir}/added.txt")).exists() && !std::path::Path::new(&format!("{dir}/new.txt")).exists());
        // The other session's work is as it left it, its staged file still staged.
        assert_eq!(std::fs::read_to_string(format!("{dir}/theirs.txt")).unwrap(), "theirs\n");
        assert_eq!(std::fs::read_to_string(format!("{dir}/notes.md")).unwrap(), "mine\n");
        assert_eq!(git(&dir, &["diff", "--cached", "--name-only"]).unwrap().trim(), "theirs.txt");
        let left: Vec<String> = since(&b).unwrap().files.into_iter().map(|f| f.path).collect();
        assert_eq!(left, ["theirs.txt", "notes.md"], "only the other session's changes are left");
        // What it held is kept whole, the run's edit with it.
        assert_eq!(git(&dir, &["show", &format!("{kept}:a.txt")]).unwrap(), "the run's\n");
        assert_eq!(restore_files(&b, &[]).unwrap(), "", "nothing of its own: nothing touched or kept");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keeping_everything_touches_nothing_and_nothing_to_keep_is_none() {
        let dir = repo();
        assert_eq!(keep_all(&dir).unwrap(), "", "nothing differs from HEAD");
        std::fs::write(format!("{dir}/a.txt"), "edited\n").unwrap();
        std::fs::write(format!("{dir}/b.txt"), "staged\n").unwrap();
        git(&dir, &["add", "b.txt"]).unwrap();
        std::fs::write(format!("{dir}/new.txt"), "new\n").unwrap();
        let state = |d: &str| (git(d, &["status", "--porcelain"]).unwrap(), git(d, &["diff", "--cached"]).unwrap(), git(d, &["stash", "list"]).unwrap(), git(d, &["rev-parse", "HEAD"]).unwrap());
        let before = state(&dir);
        let kept = keep_all(&dir).unwrap();
        assert_eq!(state(&dir), before, "the folder, its index, its stash list and HEAD as they were");
        let names = git(&dir, &["ls-tree", "-r", "--name-only", &kept]).unwrap();
        assert_eq!(names.lines().collect::<Vec<_>>(), ["a.txt", "b.txt", "new.txt"]);
        assert_eq!(git(&dir, &["show", &format!("{kept}:a.txt")]).unwrap(), "edited\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

}

/// A fingerprint of the folder's changes since `base` (its diff, and the new files' contents): the same twice
/// means nothing changed in between. "" when git can't say. This Mac's folders only.
pub fn diff_hash(base: &Base) -> String {
    use std::hash::{Hash, Hasher};
    if !base.machine.is_empty() {
        return String::new();
    }
    let Some(diff) = git(&base.root, &[&["diff", &base.commit][..], &crate::safe_git::QUIET_DIFF[..]].concat()) else { return String::new() };
    let mut h = std::collections::hash_map::DefaultHasher::new();
    diff.hash(&mut h);
    for path in untracked(&base.root).into_iter().filter(|p| !base.had(p)) {
        path.hash(&mut h);
        std::fs::read(std::path::Path::new(&base.root).join(&path)).unwrap_or_default().hash(&mut h);
    }
    format!("{:016x}", h.finish())
}

/// The diff since `base` as text (tracked files, then each new file whole), cut at `limit` bytes.
pub fn diff_text(base: &Base, limit: usize) -> String {
    if !base.machine.is_empty() {
        return String::new();
    }
    let mut out = git(&base.root, &[&["diff", &base.commit][..], &crate::safe_git::QUIET_DIFF[..]].concat()).unwrap_or_default();
    for path in untracked(&base.root).into_iter().filter(|p| !base.had(p)) {
        if out.len() > limit {
            break;
        }
        let text = std::fs::read_to_string(std::path::Path::new(&base.root).join(&path)).unwrap_or_default();
        out.push_str(&format!("\n--- new file: {path}\n{text}"));
    }
    if out.len() > limit {
        let mut cut = limit;
        while !out.is_char_boundary(cut) {
            cut -= 1;
        }
        out.truncate(cut);
        out.push_str("\n[cut: the diff is longer]");
    }
    out
}

/// The diff since `base` for reading (a loop's Changed files, opened in the diff over the page): git's own diff of
/// the tracked files, then each file that is new and untracked since `base` as git's diff of a new file, so it reads
/// as one diff (ipc/loops.rs loop_run_diff). "" when git can't say. This Mac's folders only.
pub fn diff_for_view(base: &Base) -> String {
    if !base.machine.is_empty() {
        return String::new();
    }
    let mut out = git(&base.root, &[&["diff", &base.commit][..], &crate::safe_git::QUIET_DIFF[..]].concat()).unwrap_or_default();
    let extra = crate::safe_git::no_repo_filters("", &base.root);
    for path in untracked(&base.root).into_iter().filter(|p| !base.had(p)).take(200) {
        // `diff --no-index` exits 1 when the files differ, as a new file always does: its output is what's wanted.
        if let Ok((text, _)) = crate::safe_git::run("", &base.root, &extra, &[&["diff", "--no-index"][..], &crate::safe_git::QUIET_DIFF[..], &["--", "/dev/null", &path]].concat()) {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out.push_str(&text);
        }
    }
    out
}

/// A new branch `name` made at HEAD and switched to in `cwd`, keeping what's uncommitted (a loop that would
/// commit on main commits there instead). This Mac's folders only.
pub fn new_branch(cwd: &str, name: &str) -> Result<(), String> {
    let ok = !name.is_empty() && !name.starts_with('-') && name.chars().all(|c| c.is_ascii_alphanumeric() || "-_./".contains(c));
    if !ok {
        return Err(format!("“{name}” can't be a branch name"));
    }
    git(cwd, &["switch", "-c", name]).map(|_| ()).ok_or_else(|| format!("git couldn't make the branch {name} (is it there already?)"))
}

/// A test file, by its path: under a tests folder, or named as a test (`_test.`, `.test.`, `.spec.`, `test_`, `tests.rs`).
pub fn is_test_file(path: &str) -> bool {
    let p = path.to_lowercase();
    let name = p.rsplit('/').next().unwrap_or(&p);
    p.starts_with("tests/") || p.starts_with("test/") || p.contains("/tests/") || p.contains("/test/") || p.contains("/__tests__/")
        || name.contains("_test.") || name.contains(".test.") || name.contains(".spec.") || name.starts_with("test_") || name == "tests.rs"
}

/// HEAD's commit in `cwd`'s repository, read from its files (`.git/HEAD`, the ref it names, else packed-refs), with
/// no git process: cheap enough for a timer's thread. A worktree's `.git` file is followed. "" when it can't say.
pub fn head_fast(cwd: &str) -> String {
    let read = |p: &std::path::Path| std::fs::read_to_string(p).map(|s| s.trim().to_string()).unwrap_or_default();
    let mut dir = std::path::Path::new(cwd);
    let gitdir = loop {
        let dot = dir.join(".git");
        if dot.is_dir() {
            break dot;
        }
        if dot.is_file() {
            let to = read(&dot);
            let Some(p) = to.strip_prefix("gitdir:").map(str::trim) else { return String::new() };
            break dir.join(p);
        }
        match dir.parent() {
            Some(up) => dir = up,
            None => return String::new(),
        }
    };
    let common = match read(&gitdir.join("commondir")) {
        c if c.is_empty() => gitdir.clone(),
        c => gitdir.join(c),
    };
    let head = read(&gitdir.join("HEAD"));
    let Some(name) = head.strip_prefix("ref:").map(str::trim) else { return head };
    for at in [gitdir.join(name), common.join(name)] {
        let sha = read(&at);
        if !sha.is_empty() {
            return sha;
        }
    }
    read(&common.join("packed-refs")).lines().find_map(|l| l.strip_suffix(name).map(|s| s.trim().to_string()).filter(|s| s.len() >= 40)).unwrap_or_default()
}

#[cfg(test)]
mod head_tests {
    use super::head_fast;
    use std::process::Command;

    fn git(dir: &std::path::Path, args: &[&str]) -> String {
        let out = Command::new("git").args(args).current_dir(dir).output().unwrap();
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    #[test]
    fn head_is_read_from_the_repos_files_in_a_checkout_a_subfolder_a_worktree_and_packed() {
        let root = std::env::temp_dir().join(format!("cue-head-fast-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let repo = root.join("repo");
        std::fs::create_dir_all(repo.join("sub")).unwrap();
        for a in [&["init", "-q", "-b", "main"][..], &["config", "user.email", "t@t"], &["config", "user.name", "t"], &["commit", "-q", "--allow-empty", "-m", "one"]] {
            git(&repo, a);
        }
        let at = |d: &std::path::Path| head_fast(&d.to_string_lossy());
        assert_eq!(at(&repo), git(&repo, &["rev-parse", "HEAD"]));
        assert_eq!(at(&repo.join("sub")), git(&repo, &["rev-parse", "HEAD"]));
        git(&repo, &["commit", "-q", "--allow-empty", "-m", "two"]);
        assert_eq!(at(&repo), git(&repo, &["rev-parse", "HEAD"]), "a new commit is seen");
        git(&repo, &["pack-refs", "--all"]);
        assert_eq!(at(&repo), git(&repo, &["rev-parse", "HEAD"]), "a packed ref");
        let wt = root.join("wt");
        git(&repo, &["worktree", "add", "-q", "-b", "side", &wt.to_string_lossy()]);
        git(&wt, &["commit", "-q", "--allow-empty", "-m", "three"]);
        assert_eq!(at(&wt), git(&wt, &["rev-parse", "HEAD"]), "a worktree's own HEAD");
        git(&repo, &["checkout", "-q", "--detach"]);
        assert_eq!(at(&repo), git(&repo, &["rev-parse", "HEAD"]), "detached");
        assert_eq!(at(&root), "", "not a repo");
        let _ = std::fs::remove_dir_all(&root);
    }
}
