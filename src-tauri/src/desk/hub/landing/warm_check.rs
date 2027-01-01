//! Where a check builds (#1585): each project keeps one warm check folder, `<Cue folder>/checks/warm-<n>`, reused by
//! every check of it (at an item's DONE, before landing, the installer's): moved onto the commit to check, what git
//! doesn't track and doesn't ignore cleared, its build output kept. A fresh copy each time built every check from
//! nothing, past the step limit on a Desk with a big build. A Cargo project (not Cue's own, whose copies link the
//! shared `desk-target`, tree_files.rs `link_shared`) builds into `warm-<n>.target`, a folder only checks use, so an
//! item's own build never meets a check's. One check of a project at a time; the next waits for its folder.

use crate::desk::hub::landing::git::{because, git, git_said};
use crate::desk::lands::StepFailed;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, LazyLock, Mutex};

/// The warm folders a check is using now.
static BUSY: LazyLock<(Mutex<HashSet<PathBuf>>, Condvar)> = LazyLock::new(|| (Mutex::new(HashSet::new()), Condvar::new()));

/// Project `repo`'s warm check folder under `checks`: named from its path, so each project has its own and keeps it.
pub(crate) fn warm_dir(checks: &Path, repo: &str) -> PathBuf {
    let key = std::fs::canonicalize(repo).map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|_| repo.to_string());
    // FNV-1a: the same name for the same project from one Cue to the next.
    let n = key.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    checks.join(format!("warm-{n:016x}"))
}

/// The check-only build folder a Cargo project's checks use (CARGO_TARGET_DIR), beside its warm folder `dir`.
pub(crate) fn warm_target(dir: &Path) -> PathBuf {
    dir.with_extension("target")
}

/// Whether `dir` holds a Cargo project: a Cargo.toml at its top or in a folder just under it.
pub(crate) fn is_cargo(dir: &Path) -> bool {
    dir.join("Cargo.toml").is_file() || std::fs::read_dir(dir).into_iter().flatten().flatten().any(|e| !e.file_name().to_string_lossy().starts_with('.') && e.path().join("Cargo.toml").is_file())
}

/// Warm folder `dir` held for one check; let go (and the next check of its project woken) when dropped.
struct Held(PathBuf);

fn hold(dir: &Path) -> Held {
    let (busy, freed) = &*BUSY;
    let mut b = crate::locking::lock(busy, "warm check folders");
    while b.contains(dir) {
        b = crate::locking::Guard::wait(b, freed);
    }
    b.insert(dir.to_path_buf());
    Held(dir.to_path_buf())
}

impl Drop for Held {
    fn drop(&mut self) {
        let (busy, freed) = &*BUSY;
        let mut b = crate::locking::lock(busy, "warm check folders");
        b.remove(&self.0);
        drop(b);
        freed.notify_all();
    }
}

fn made_fail(said: String, cmd: &str) -> StepFailed {
    StepFailed { step: "Make a clean copy".into(), why: "failed".into(), said, cmd: cmd.into(), at: 0 }
}

/// Warm folder `dir` of `repo` at `commit`, as git has it there plus what it ignores (the build): moved onto it when
/// it's there and git still knows it as this project's, else made anew.
fn ready(repo: &str, dir: &Path, commit: &str) -> Result<(), StepFailed> {
    let path = dir.to_string_lossy().to_string();
    // A check cut off by a crash left a copy registered: forgotten first, so its place can be taken.
    let _ = git("", repo, &[], &["worktree", "prune"]);
    let ours = |p: &str| git("", p, &[], &["rev-parse", "--path-format=absolute", "--git-common-dir"]).map(|s| s.trim().to_string());
    if dir.is_dir() && ours(&path).is_some() && ours(&path) == ours(repo) {
        let moved = git_said("", &path, &[], &["checkout", "-q", "--detach", "-f", commit]).and_then(|_| git_said("", &path, &[], &["clean", "-ffdq"]));
        if moved.is_ok() {
            return Ok(());
        }
    }
    if dir.exists() {
        crate::desk::hub::landing::tree_files::take_away(repo, &path);
    }
    if let Some(parent) = dir.parent() {
        std::fs::create_dir_all(parent).map_err(|e| made_fail(e.to_string(), ""))?;
    }
    git_said("", repo, &[], &["worktree", "add", "-q", "--detach", &path, commit])
        .map(|_| ())
        .map_err(|e| made_fail(because("git couldn't make a copy of main plus the item to check".into(), &e), "git worktree add"))
}

/// `steps` run on `commit` of `repo` in its warm check folder under `checks`; `seen` told each step as it begins.
/// Each step gets a temporary folder of this check's own and the shared Swift helpers' folder. Err says which step
/// and what it said.
pub(crate) fn check_in(checks: &Path, repo: &str, commit: &str, steps: &[String], seen: &dyn Fn(&str)) -> Result<(), StepFailed> {
    let dir = warm_dir(checks, repo);
    let _held = hold(&dir);
    ready(repo, &dir, commit)?;
    let path = dir.to_string_lossy().to_string();
    let cue = crate::desk::hub::lead::checks::builds_this_cue(repo);
    if cue {
        crate::desk::hub::landing::tree_files::link_shared(repo, &path);
        // The window as the running app has it (its check, lands.rs APP_CHECK): with the add-on's part when it's there.
        crate::desk::hub::landing::tree_files::link_addon(repo, &path);
    }
    // The packages installed in the project folder, a copy of its own (#2113): Cue's own check links its own.
    let packages = (!cue).then(|| crate::desk::hub::landing::check_packages::bring(repo, &dir, commit));
    let target = warm_target(&dir).to_string_lossy().to_string();
    // A temporary folder of its own: a step's fixed "$TMPDIR/<name>" must never be another check's.
    let tmp = format!("{path}.tmp");
    let _ = std::fs::remove_dir_all(&tmp);
    let _ = std::fs::create_dir_all(&tmp);
    let swift = crate::desk::hub::landing::tree_files::shared_swift_home();
    let mut env = vec![("TMPDIR", tmp.as_str()), ("CUE_SWIFT_HOME", swift.as_str())];
    if !cue && is_cargo(&dir) {
        env.push(("CARGO_TARGET_DIR", target.as_str()));
    }
    let ran = crate::desk::lands::run_steps_env(&path, steps, seen, &env);
    let _ = std::fs::remove_dir_all(&tmp);
    match packages {
        Some(p) => p.after(ran),
        None => ran,
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    fn git(dir: &Path, args: &[&str]) -> String {
        let o = Command::new("git").args(args).current_dir(dir).env("GIT_CONFIG_GLOBAL", "/dev/null").output().unwrap();
        assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).trim().to_string()
    }

    /// A scratch Cargo project (no dependencies, built offline) in a repository, and the folder its checks go in.
    fn cargo_repo(tag: &str) -> (PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("cue-test-warm-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let repo = root.join("proj");
        std::fs::create_dir_all(repo.join("src")).unwrap();
        std::fs::write(repo.join("Cargo.toml"), "[package]\nname = \"proj\"\nversion = \"0.1.0\"\nedition = \"2021\"\n").unwrap();
        std::fs::write(repo.join("src/main.rs"), "fn main() {}\n").unwrap();
        std::fs::write(repo.join(".gitignore"), "/target\n/built\n").unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        git(&repo, &["add", "-A"]);
        git(&repo, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "one"]);
        (repo, root.join("checks"))
    }

    fn commit(repo: &Path, file: &str, text: &str) -> String {
        std::fs::write(repo.join(file), text).unwrap();
        git(repo, &["add", "-A"]);
        git(repo, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", file]);
        git(repo, &["rev-parse", "HEAD"])
    }

    fn check(checks: &Path, repo: &Path, at: &str, steps: &[&str]) -> Result<(), String> {
        let steps: Vec<String> = steps.iter().map(|s| s.to_string()).collect();
        super::check_in(checks, &repo.to_string_lossy(), at, &steps, &|_| {}).map_err(|e| format!("{} {}: {}", e.step, e.why, e.said))
    }

    /// The cold build (#1585): a second check of a Cargo project builds nothing its first one built. Each check in a
    /// fresh copy with no build folder of its own compiled the whole project again, every time.
    #[test]
    fn a_second_check_of_a_cargo_project_builds_on_the_first() {
        let (repo, checks) = cargo_repo("cargo");
        let first = git(&repo, &["rev-parse", "HEAD"]);
        check(&checks, &repo, &first, &["cargo build --offline -q"]).unwrap();
        let second = commit(&repo, "README.md", "a change that builds nothing\n");
        let no_compile = r#"out=$(cargo build --offline 2>&1); case "$out" in *Compiling*) echo "$out"; exit 3;; esac"#;
        check(&checks, &repo, &second, &[no_compile]).expect("built again from nothing");
        let dir = super::warm_dir(&checks, &repo.to_string_lossy());
        assert!(super::warm_target(&dir).join("debug").is_dir(), "it builds in its check-only build folder");
        assert!(!dir.join("target").exists(), "not in the copy's own");
        let _ = std::fs::remove_dir_all(checks.parent().unwrap());
    }

    /// The warm folder is reused, at the commit asked for each time: what git ignores (a build) stays, anything left
    /// that git neither tracks nor ignores goes, and a change made to a tracked file is put back.
    #[test]
    fn the_warm_folder_is_reused_clean_at_each_commit() {
        let (repo, checks) = cargo_repo("reuse");
        let first = git(&repo, &["rev-parse", "HEAD"]);
        check(&checks, &repo, &first, &["touch built stray", "echo changed >> src/main.rs"]).unwrap();
        let second = commit(&repo, "notes.txt", "two\n");
        let dir = super::warm_dir(&checks, &repo.to_string_lossy());
        check(&checks, &repo, &second, &["test -f built", "test ! -e stray", "test -f notes.txt", "git diff --quiet", r#"test "$(basename "$CARGO_TARGET_DIR")" = "$(basename "$PWD").target""#]).unwrap();
        assert_eq!(super::warm_dir(&checks, &repo.to_string_lossy()), dir, "one folder per project");
        assert_eq!(std::fs::read_dir(&checks).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("warm-") && e.path().join(".git").exists()).count(), 1);
        let _ = std::fs::remove_dir_all(checks.parent().unwrap());
    }

    /// A warm folder git no longer knows (its record pruned, or the folder broken) is made anew, and the check runs.
    #[test]
    fn a_broken_warm_folder_is_made_again() {
        let (repo, checks) = cargo_repo("broken");
        let first = git(&repo, &["rev-parse", "HEAD"]);
        let dir = super::warm_dir(&checks, &repo.to_string_lossy());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("junk"), "x").unwrap();
        check(&checks, &repo, &first, &["test -f Cargo.toml", "test ! -e junk"]).unwrap();
        let _ = std::fs::remove_dir_all(checks.parent().unwrap());
    }

    /// Only a Cargo project gets a build folder: a project with none builds as its steps say.
    #[test]
    fn a_project_without_cargo_gets_no_cargo_build_folder() {
        let root = std::env::temp_dir().join(format!("cue-test-warm-plain-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("a/sub")).unwrap();
        assert!(!super::is_cargo(&root.join("a")));
        std::fs::write(root.join("a/sub/Cargo.toml"), "").unwrap();
        assert!(super::is_cargo(&root.join("a")), "one folder down counts (Cue's own src-tauri)");
        let _ = std::fs::remove_dir_all(&root);
    }
}
