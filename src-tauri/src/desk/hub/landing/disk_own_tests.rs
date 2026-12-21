//! disk_own.rs's part of the script run here on scratch folders laid out as Cue's Desk lays them out, with its own
//! home folder (the full run's tree is found from it: the real one is never looked at).

use super::*;
use crate::desk::hub::landing::disk::{read_said, trim_script, Said};
use std::path::{Path, PathBuf};

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("cue-disk-own-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d.canonicalize().unwrap()
}

/// The trim script with Cue's own part, as `desk_disk_place` runs it, with `home` as the home folder.
fn run(home: &Path, mains: &[String], checks: &str, clear: bool, cap: u64) -> Said {
    let script = format!("{}{}", trim_script(&[], &[], false, cap, 0), pool_script(mains, checks, clear, cap, 0));
    let o = std::process::Command::new("/bin/sh").args(["-c", &script]).env("HOME", home).output().unwrap();
    read_said(&String::from_utf8_lossy(&o.stdout))
}

/// A build folder as cargo leaves one: a profile with its lock, deps (a leftover object among them), a program.
fn build_folder(t: &Path) {
    let p = t.join("debug");
    std::fs::create_dir_all(p.join("deps")).unwrap();
    std::fs::write(p.join(".cargo-lock"), "").unwrap();
    std::fs::write(p.join("deps/cue_lib-1.rlib"), vec![0u8; 64 * 1024]).unwrap();
    std::fs::write(p.join("deps/cue_lib-1.0a.rcgu.o"), vec![0u8; 64 * 1024]).unwrap();
    std::fs::write(p.join("cue"), vec![0u8; 64 * 1024]).unwrap();
}

/// Everything in `d` (and `d`) last changed `mins` minutes ago.
fn aged(d: &Path, mins: u64) {
    let then = std::time::SystemTime::now() - std::time::Duration::from_secs(mins * 60);
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            aged(&e.path(), mins);
        } else if let Ok(f) = std::fs::OpenOptions::new().write(true).open(e.path()) {
            let _ = f.set_modified(then);
        }
    }
    if let Ok(f) = std::fs::File::open(d) {
        let _ = f.set_modified(then);
    }
}

fn git(dir: &Path, args: &[&str]) {
    let ok = std::process::Command::new("git").arg("-C").arg(dir).args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]).args(args).output().unwrap().status.success();
    assert!(ok, "git {args:?}");
}

/// Cue's repository as the Desk leaves it: the shared check build folder, two copies' own, the full run's tree, and
/// another project's check-only build folder; used (in minutes ago) as listed, the shared one last.
struct Layout {
    home: PathBuf,
    repo: PathBuf,
    checks: PathBuf,
    shared: PathBuf,
    old_copy: PathBuf,
    copy: PathBuf,
    full_run: PathBuf,
    check_only: PathBuf,
}

fn layout(name: &str) -> Layout {
    let d = scratch(name);
    let home = d.join("home");
    let repo = d.join("cue");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q"]);
    std::fs::write(repo.join(".gitignore"), ".claude/\n").unwrap();
    std::fs::write(repo.join("README"), "x").unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-qm", "one"]);
    let trees = repo.join(".claude/worktrees");
    let checks = d.join("support/checks");
    let l = Layout {
        shared: trees.join("desk-target"),
        old_copy: trees.join("desk-targets/desk-6"),
        copy: trees.join("desk-targets/desk-3"),
        full_run: home.join("Library/Caches/cue-full-run/tree/src-tauri/target"),
        check_only: checks.join("warm-0123.target"),
        home,
        repo,
        checks,
    };
    for f in [&l.old_copy, &l.check_only, &l.full_run, &l.copy, &l.shared] {
        build_folder(f);
    }
    l.later();
    std::fs::write(l.home.join("Library/Caches/cue-full-run/lock"), "").unwrap();
    l
}

impl Layout {
    /// The next look, half an hour on (as the tick runs): each one last used as listed, the shared one last.
    fn later(&self) {
        for (f, mins) in [(&self.old_copy, 600), (&self.check_only, 500), (&self.full_run, 400), (&self.copy, 300), (&self.shared, 60)] {
            aged(f, mins);
        }
    }
}

fn kept(f: &Path) -> bool {
    f.join("debug/deps/cue_lib-1.rlib").exists()
}

fn size_of(s: &Said, f: &Path) -> u64 {
    s.sizes.iter().find(|(_, p)| Path::new(p) == f).map(|(k, _)| *k).unwrap_or_else(|| panic!("{} not counted: {s:?}", f.display()))
}

#[test]
fn cues_own_build_folders_are_counted_together_and_cleared_oldest_first_down_to_the_limit() {
    let l = layout("pool");
    let mains = vec![crate::safe_git::sh_quote(&l.repo.to_string_lossy())];
    let checks = l.checks.to_string_lossy().to_string();
    // Looked at only (no yes yet): each one counted, nothing cleared.
    let s1 = run(&l.home, &mains, &checks, false, 1);
    let all = [&l.shared, &l.old_copy, &l.copy, &l.full_run, &l.check_only];
    let total: u64 = all.iter().map(|f| size_of(&s1, f)).sum();
    assert!(s1.cleared.is_empty() && all.iter().all(|f| kept(f)), "{s1:?}");
    // Over the limit by a bit more than the oldest: the two used longest ago go, the rest only lose leftovers.
    let cap = total - size_of(&s1, &l.old_copy) - size_of(&s1, &l.check_only) + 1;
    let s2 = run(&l.home, &mains, &checks, true, cap);
    assert!(!kept(&l.old_copy) && !kept(&l.check_only), "{s2:?}");
    assert!(l.old_copy.join("debug/.cargo-lock").exists(), "cargo's lock stays");
    assert!(kept(&l.full_run) && kept(&l.copy) && kept(&l.shared), "{s2:?}");
    assert!(!l.copy.join("debug/deps/cue_lib-1.0a.rcgu.o").exists(), "leftovers trimmed: {s2:?}");
    // A limit the one used last fits by itself: it stays warm, the full run's is left while a run holds its lock.
    let held = std::fs::File::open(l.home.join("Library/Caches/cue-full-run/lock")).unwrap();
    held.lock().unwrap();
    l.later();
    let s3 = run(&l.home, &mains, &checks, true, size_of(&s1, &l.shared) + 1);
    assert!(!kept(&l.copy), "{s3:?}");
    assert!(kept(&l.shared), "the one used last stays: {s3:?}");
    assert!(kept(&l.full_run) && s3.kept.iter().any(|(p, w)| Path::new(p) == l.full_run && w.contains("run")), "{s3:?}");
    held.unlock().unwrap();
    // A limit nothing fits: the one used last goes too, unless something changed in it just now.
    build_folder(&l.copy);
    l.later();
    build_folder(&l.shared);
    let s4 = run(&l.home, &mains, &checks, true, 1);
    assert!(kept(&l.shared) && s4.kept.iter().any(|(p, w)| Path::new(p) == l.shared && w.contains("ten minutes")), "{s4:?}");
    assert!(!kept(&l.copy) && !kept(&l.full_run), "{s4:?}");
    l.later();
    let s5 = run(&l.home, &mains, &checks, true, 1);
    assert!(!kept(&l.shared), "{s5:?}");
    assert!(l.repo.join("README").exists(), "the project's own files are never touched");
    let _ = std::fs::remove_dir_all(l.repo.parent().unwrap());
}

#[test]
fn a_build_under_way_keeps_its_folder_and_a_link_is_never_followed() {
    let l = layout("pool-held");
    let mains = vec![crate::safe_git::sh_quote(&l.repo.to_string_lossy())];
    let held = std::fs::File::open(l.copy.join("debug/.cargo-lock")).unwrap();
    held.lock().unwrap();
    let elsewhere = l.repo.parent().unwrap().join("elsewhere");
    build_folder(&elsewhere);
    aged(&elsewhere, 600);
    std::os::unix::fs::symlink(&elsewhere, l.repo.join(".claude/worktrees/desk-targets/desk-9")).unwrap();
    let s = run(&l.home, &mains, "", true, 1);
    assert!(kept(&l.copy), "the copy building stays: {s:?}");
    assert!(kept(&elsewhere), "a link's folder isn't Cue's to clear: {s:?}");
    assert!(kept(&l.check_only), "another machine's checks aren't looked for here: {s:?}");
    assert!(!kept(&l.old_copy), "{s:?}");
    held.unlock().unwrap();
    let _ = std::fs::remove_dir_all(l.repo.parent().unwrap());
}
