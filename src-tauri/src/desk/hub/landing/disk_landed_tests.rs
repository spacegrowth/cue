//! disk_landed.rs's script run here on scratch folders: a project with copies of landed items in it, as on another
//! machine.

use super::*;
use crate::desk::hub::landing::disk::{read_said, trim_script, Said};
use std::path::{Path, PathBuf};

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("cue-disk-landed-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d.canonicalize().unwrap()
}

fn git(dir: &Path, args: &[&str]) {
    let ok = std::process::Command::new("git").arg("-C").arg(dir).args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]).args(args).output().unwrap().status.success();
    assert!(ok, "git {args:?}");
}

/// A Swift build folder as one is left: what it built, last changed an hour ago (no build going).
fn build_folder(t: &Path) {
    std::fs::create_dir_all(t.join("debug")).unwrap();
    std::fs::write(t.join("debug/app"), vec![0u8; 64 * 1024]).unwrap();
    let then = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    for p in [t.join("debug/app"), t.join("debug"), t.to_path_buf()] {
        let _ = std::fs::File::open(&p).and_then(|f| f.set_modified(then));
    }
}

/// The project at `d`/project (`.build` ignored) and a copy of it on branch `branch` at `d`/`name`, built.
fn project(d: &Path) -> PathBuf {
    let main = d.join("project");
    std::fs::create_dir_all(&main).unwrap();
    git(&main, &["init", "-q", "-b", "trunk"]);
    std::fs::write(main.join(".gitignore"), ".build\n").unwrap();
    std::fs::write(main.join("Package.swift"), "// swift\n").unwrap();
    git(&main, &["add", "-A"]);
    git(&main, &["commit", "-qm", "one"]);
    build_folder(&main.join(".build"));
    main
}

fn copy(main: &Path, name: &str, branch: &str) -> PathBuf {
    let c = main.parent().unwrap().join(name);
    git(main, &["worktree", "add", "-q", "-b", branch, &c.to_string_lossy()]);
    build_folder(&c.join(".build"));
    c
}

fn lists(c: &Path, branch: &str) -> CopyLists {
    CopyLists { folder: c.to_string_lossy().to_string(), branch: branch.into(), clear: vec![".build".into()], agents: vec![] }
}

fn run(copies: &[CopyLists], clear: bool, cap_kb: u64, low_kb: u64) -> Said {
    let script = format!("{}{}", trim_script(&[], &[], false, cap_kb, low_kb), landed_script(copies, clear, cap_kb, low_kb));
    let o = std::process::Command::new("/bin/sh").args(["-c", &script]).output().unwrap();
    read_said(&String::from_utf8_lossy(&o.stdout))
}

fn built(c: &Path) -> bool {
    c.join(".build/debug/app").exists()
}

#[test]
fn under_the_free_mark_landed_copies_lose_their_build_folders_and_only_those() {
    let d = scratch("low");
    let main = project(&d);
    let done = copy(&main, "desk-1", "desk/1");
    let moved_on = copy(&main, "desk-2", "desk/2");
    let dirty = copy(&main, "desk-3", "desk/3");
    std::fs::write(dirty.join("new.txt"), "n\n").unwrap();
    let copies = [lists(&done, "desk/1"), lists(&moved_on, "desk/0"), lists(&dirty, "desk/3"), lists(&main, "trunk")];
    // Under the free mark (a mark no disk is under): cleared whatever their size.
    let s = run(&copies, true, u64::MAX / 4, u64::MAX / 4);
    assert!(s.freed() > 0, "{s:?}");
    assert!(!built(&done), "the landed copy's build folder is cleared");
    assert!(done.join(".build").is_dir() && done.join("Package.swift").exists(), "the folder and the copy's files stay");
    assert!(built(&moved_on), "a copy on other work now is left");
    assert!(s.kept.iter().any(|(p, w)| p.ends_with("desk-2") && w.contains("other work")), "{s:?}");
    assert!(built(&dirty), "a copy with work not committed is left");
    assert!(dirty.join("new.txt").exists());
    assert!(built(&main), "the project's own folder is never cleared");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn with_room_to_spare_or_without_your_yes_landed_copies_are_only_sized() {
    let d = scratch("room");
    let main = project(&d);
    let done = copy(&main, "desk-1", "desk/1");
    let copies = [lists(&done, "desk/1")];
    let s = run(&copies, true, u64::MAX / 4, 0);
    assert!(s.size() > 0 && s.freed() == 0, "under the limit with room on the disk: sized only: {s:?}");
    assert!(built(&done));
    let s = run(&copies, false, 0, u64::MAX / 4);
    assert!(s.size() > 0 && s.freed() == 0, "without your yes: sized only: {s:?}");
    assert!(built(&done));
    // Over the limit (any size is, at 0): cleared.
    let s = run(&copies, true, 0, 0);
    assert!(s.freed() > 0 && !built(&done), "{s:?}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_copy_gone_or_never_there_is_passed_by() {
    let d = scratch("gone");
    let s = run(&[lists(&d.join("nowhere"), "desk/9")], true, 0, 0);
    assert!(s.freed() == 0 && s.size() == 0 && s.kept.is_empty(), "{s:?}");
    let _ = std::fs::remove_dir_all(&d);
}
