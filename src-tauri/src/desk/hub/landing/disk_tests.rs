//! The script of desk/hub/landing/disk.rs run here on scratch folders: a Rust project's and a Node project's.

use super::*;
use std::path::{Path, PathBuf};

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("cue-disk-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d.canonicalize().unwrap()
}

fn sh(script: &str) -> Said {
    let o = std::process::Command::new("/bin/sh").args(["-c", script]).output().unwrap();
    read_said(&String::from_utf8_lossy(&o.stdout))
}

fn s(x: &[&str]) -> Vec<String> {
    x.iter().map(|e| e.to_string()).collect()
}

/// A build folder as cargo leaves one: a profile with its lock, deps (a leftover object among them), a program.
fn build_folder(t: &Path) {
    let p = t.join("debug");
    std::fs::create_dir_all(p.join("deps")).unwrap();
    std::fs::create_dir_all(p.join("incremental/cue-1")).unwrap();
    std::fs::write(p.join(".cargo-lock"), "").unwrap();
    std::fs::write(p.join("deps/cue_lib-1.rlib"), vec![0u8; 64 * 1024]).unwrap();
    std::fs::write(p.join("deps/cue_lib-1.0a.rcgu.o"), vec![0u8; 64 * 1024]).unwrap();
    std::fs::write(p.join("incremental/cue-1/x.bin"), vec![0u8; 64 * 1024]).unwrap();
    std::fs::write(p.join("cue"), "program").unwrap();
}

/// Everything in `d` (and `d`) last changed an hour ago: no build is writing there.
fn age(d: &Path) {
    let then = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            age(&e.path());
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

/// A checkout at `d`/`name` with `files` committed and `ignore` ignored.
fn checkout(d: &Path, name: &str, ignore: &str, files: &[(&str, &str)]) -> PathBuf {
    let c = d.join(name);
    std::fs::create_dir_all(&c).unwrap();
    git(&c, &["init", "-q"]);
    std::fs::write(c.join(".gitignore"), ignore).unwrap();
    for (f, text) in files {
        let p = c.join(f);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    git(&c, &["add", "-A"]);
    git(&c, &["commit", "-qm", "one"]);
    c
}

/// A Rust copy: its build folder in `src-tauri/target`, which the project ignores.
fn rust_copy(d: &Path) -> PathBuf {
    let c = checkout(d, "desk-12", "src-tauri/target\n", &[("src-tauri/Cargo.toml", "[package]\n")]);
    build_folder(&c.join("src-tauri/target"));
    c
}

fn clear(c: &Path, repo: &Path, list: &[&str], gone: bool) -> Said {
    sh(&clear_script(&c.to_string_lossy(), &repo.to_string_lossy(), (&s(list), &[]), gone, false))
}

#[test]
fn a_landed_copys_build_folder_is_cleared_and_cargos_lock_stays() {
    let d = scratch("copy");
    let c = rust_copy(&d);
    let s = clear(&c, &d, &["src-tauri/target"], false);
    assert!(s.free_kb.is_some_and(|k| k > 0), "{s:?}");
    assert!(s.kept.is_empty() && s.freed() > 0, "{s:?}");
    let p = c.join("src-tauri/target/debug");
    assert!(!p.join("deps").exists() && !p.join("incremental").exists() && !p.join("cue").exists(), "cleared");
    assert!(p.join(".cargo-lock").exists(), "cargo's lock stays");
    assert!(c.join("src-tauri/Cargo.toml").exists(), "the copy's own files stay");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_copy_with_work_not_committed_keeps_its_build_folders() {
    let d = scratch("dirty");
    let c = rust_copy(&d);
    std::fs::write(c.join("new.txt"), "n\n").unwrap();
    let s = clear(&c, &d, &["src-tauri/target"], false);
    assert!(s.kept.iter().any(|(_, w)| w.contains("not committed")), "{s:?}");
    assert!(c.join("src-tauri/target/debug/deps/cue_lib-1.rlib").exists());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_copy_on_another_machine_finds_its_project_folder_and_the_project_folder_itself_is_never_cleared() {
    let d = scratch("there");
    let main = checkout(&d, "project", "src-tauri/target\nslots\n", &[("src-tauri/Cargo.toml", "[package]\n")]);
    build_folder(&main.join("src-tauri/target"));
    git(&main, &["worktree", "add", "-q", "--detach", &d.join("desk-34").to_string_lossy()]);
    let c = d.join("desk-34");
    build_folder(&c.join("src-tauri/target"));
    let list = s(&["src-tauri/target", "{repo}/slots/{copy}"]);
    build_folder(&main.join("slots/desk-34"));
    let s = sh(&clear_script(&c.to_string_lossy(), "", (&list, &[]), false, false));
    assert!(s.freed() > 0, "{s:?}");
    assert!(!c.join("src-tauri/target/debug/deps").exists(), "the copy's own cleared");
    assert!(!main.join("slots/desk-34/debug/deps").exists(), "its slot in the project folder found and cleared");
    let s = sh(&clear_script(&main.to_string_lossy(), "", (&list, &[]), false, false));
    assert!(s.free_kb.is_none() && s.freed() == 0, "{s:?}");
    assert!(main.join("src-tauri/target/debug/deps/cue_lib-1.rlib").exists(), "the project folder itself: untouched");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_build_under_way_keeps_the_folder_as_it_is() {
    let d = scratch("held");
    let c = rust_copy(&d);
    let held = std::fs::File::open(c.join("src-tauri/target/debug/.cargo-lock")).unwrap();
    held.lock().unwrap();
    let s = clear(&c, &d, &["src-tauri/target"], false);
    assert!(s.kept.iter().any(|(_, w)| w.contains("build is going")), "{s:?}");
    assert!(c.join("src-tauri/target/debug/deps/cue_lib-1.rlib").exists());
    held.unlock().unwrap();
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_link_is_never_followed_and_a_slot_named_for_the_copy_is_cleared_by_its_own_entry() {
    let d = scratch("linked");
    let c = rust_copy(&d);
    std::fs::remove_dir_all(c.join("src-tauri/target")).unwrap();
    let own = d.join("slots").join("desk-12");
    let other = d.join("slots").join("desk-13");
    build_folder(&own);
    build_folder(&other);
    std::os::unix::fs::symlink(&own, c.join("src-tauri/target")).unwrap();
    // The link in the copy: left, and what it points at with it.
    let s = clear(&c, &d, &["src-tauri/target"], false);
    assert!(s.kept.iter().any(|(_, w)| w.contains("link")), "{s:?}");
    assert!(own.join("debug/deps/cue_lib-1.rlib").exists());
    // `{repo}/slots/{copy}`: this copy's slot only.
    let s = clear(&c, &d, &["{repo}/slots/{copy}"], false);
    assert!(s.freed() > 0 && !own.join("debug/deps").exists(), "{s:?}");
    assert!(other.join("debug/deps/cue_lib-1.rlib").exists(), "another copy's slot stays");
    // Removed as it landed, and a copy of the same name there again: that's another item's, nothing is touched.
    build_folder(&own);
    let s = clear(&c, &d, &["{repo}/slots/{copy}"], true);
    assert!(s.cleared.is_empty() && own.join("debug/deps/cue_lib-1.rlib").exists(), "{s:?}");
    std::fs::remove_dir_all(&c).unwrap();
    let s = clear(&c, &d, &["{repo}/slots/{copy}"], true);
    assert!(s.freed() > 0 && !own.join("debug/deps").exists(), "{s:?}");
    let _ = std::fs::remove_dir_all(&d);
}

/// A Node project's copy: node_modules and dist ignored, its sources kept.
fn node_copy(d: &Path) -> PathBuf {
    let c = checkout(d, "desk-7", "node_modules/\ndist/\n", &[("package.json", "{}"), ("src/index.js", "1\n")]);
    for f in ["node_modules/left-pad/index.js", "node_modules/.bin/x", "dist/app.js"] {
        let p = c.join(f);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, vec![b'x'; 32 * 1024]).unwrap();
    }
    c
}

#[test]
fn a_node_projects_copy_has_its_listed_folders_cleared_once_nothing_has_written_there_lately() {
    let d = scratch("node");
    let c = node_copy(&d);
    let list = ["node_modules", "dist", "src", ".next"];
    // Just written: something may still be building there; left, and worth trying again.
    let s = clear(&c, &d, &list, false);
    assert!(s.again() && s.cleared.is_empty(), "{s:?}");
    assert!(c.join("node_modules/left-pad/index.js").exists() && c.join("dist/app.js").exists());
    // An hour on: cleared, the folders themselves kept. Sources git keeps are never touched, whatever the list says.
    age(&c.join("node_modules"));
    age(&c.join("dist"));
    let s = clear(&c, &d, &list, false);
    assert_eq!(s.cleared.len(), 2, "{s:?}");
    assert!(s.freed() > 0, "{s:?}");
    assert!(c.join("node_modules").is_dir() && std::fs::read_dir(c.join("node_modules")).unwrap().next().is_none(), "emptied");
    assert!(!c.join("dist/app.js").exists());
    assert!(s.kept.iter().any(|(p, w)| p.ends_with("/src") && w.contains("git keeps")), "{s:?}");
    assert!(c.join("src/index.js").exists() && c.join("package.json").exists());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn shared_caches_are_only_looked_at_without_a_yes_and_trimmed_by_size_with_one() {
    let d = scratch("trim");
    let m = checkout(&d, "proj", "target\nslots\n", &[("Cargo.toml", "[package]\n")]);
    build_folder(&m.join("target"));
    build_folder(&m.join("slots/a"));
    build_folder(&m.join("slots/b"));
    let mains = vec![(q(&m.to_string_lossy()), s(&["target", "{repo}/slots/*"]))];
    // Looked at only: each slot on its own.
    let s1 = sh(&trim_script(&mains, &[],false, 1, 0));
    assert_eq!(s1.sizes.len(), 3, "{s1:?}");
    assert!(s1.cleared.is_empty() && m.join("target/debug/deps/cue_lib-1.rlib").exists(), "{s1:?}");
    // Under the cap with room on the disk: only leftovers no build reads again.
    let s2 = sh(&trim_script(&mains, &[],true, u64::MAX / 4, 0));
    assert!(m.join("target/debug/deps/cue_lib-1.rlib").exists());
    assert!(!m.join("target/debug/deps/cue_lib-1.0a.rcgu.o").exists(), "{s2:?}");
    // A slot building now is left; the rest over the cap cleared.
    let held = std::fs::File::open(m.join("slots/b/debug/.cargo-lock")).unwrap();
    held.lock().unwrap();
    let s3 = sh(&trim_script(&mains, &[],true, 1, 0));
    assert!(s3.freed() > 0, "{s3:?}");
    assert!(!m.join("target/debug/deps").exists() && !m.join("slots/a/debug/deps").exists());
    assert!(m.join("slots/b/debug/deps/cue_lib-1.rlib").exists(), "the slot building stays: {s3:?}");
    held.unlock().unwrap();
    // Little free on the disk: cleared whatever its size.
    build_folder(&m.join("target"));
    let s4 = sh(&trim_script(&mains, &[],true, u64::MAX / 4, u64::MAX / 4));
    assert!(s4.freed() > 0 && !m.join("target/debug/deps").exists(), "{s4:?}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_node_projects_cache_is_trimmed_whole_over_the_cap_and_a_tracked_folder_never() {
    let d = scratch("node-trim");
    let m = node_copy(&d);
    std::fs::create_dir_all(m.join(".next/cache")).unwrap();
    std::fs::write(m.join(".next/cache/x"), vec![0u8; 32 * 1024]).unwrap();
    std::fs::write(m.join(".gitignore"), "node_modules/\ndist/\n.next/\n").unwrap();
    git(&m, &["commit", "-qam", "ignore .next"]);
    age(&m.join(".next"));
    let mains = vec![(q(&m.to_string_lossy()), s(&[".next", "src"]))];
    let s1 = sh(&trim_script(&mains, &[],true, 1, 0));
    assert!(s1.freed() > 0 && !m.join(".next/cache").exists(), "{s1:?}");
    assert!(m.join("src/index.js").exists(), "{s1:?}");
    assert!(!s1.sizes.iter().any(|(_, p)| p.ends_with("/src")), "never sized as something to clear: {s1:?}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn entries_are_shell_words_and_the_scripts_words_are_read() {
    assert_eq!(word("dist", "cue_copy"), ("\"$cue_copy\"'/dist'".to_string(), false));
    assert_eq!(word("{repo}/slots/{copy}", "cue_copy"), ("\"$cue_repo\"'/slots/'\"$cue_name\"".to_string(), false));
    assert_eq!(word("~/Library/Caches/x/*", "cue_repo"), ("\"$HOME\"'/Library/Caches/x'".to_string(), true));
    assert_eq!(word("/a b/c", "cue_repo"), ("'/a b/c'".to_string(), false));
    let s = read_said("CUEDISK:free:123\nnoise\nCUEDISK:cleared:40:/a/b:c\nCUEDISK:kept:a build is going there:/x\nCUEDISK:size:7:/y\n");
    assert_eq!(s.free_kb, Some(123));
    assert_eq!(s.cleared, vec![(40, "/a/b:c".to_string())]);
    assert_eq!(s.kept, vec![("/x".to_string(), "a build is going there".to_string())]);
    assert_eq!(s.sizes, vec![(7, "/y".to_string())]);
    assert_eq!(s.freed(), 40);
}

/// A project whose teammates' copies (#1503) are under `.claude/worktrees`, ignored as Cue's own project does, with
/// teammate copies `names` in it, each a checkout of it with a build folder; one has work not committed.
fn with_teammates(d: &Path, names: &[&str]) -> PathBuf {
    let c = checkout(d, "desk-7", "src-tauri/target\n.claude/worktrees\n", &[("src-tauri/Cargo.toml", "[package]\n")]);
    for n in names {
        let a = c.join(format!("{TEAMMATES}{n}"));
        git(&c, &["worktree", "add", "-q", "--detach", &a.to_string_lossy()]);
        build_folder(&a.join("src-tauri/target"));
        std::fs::write(a.join("teammate.txt"), "its work, not committed\n").unwrap();
    }
    c
}

#[test]
fn a_finished_items_teammates_copies_have_their_build_output_cleared_and_their_work_stays() {
    let d = scratch("teammates");
    let c = with_teammates(&d, &["a1"]);
    let a = c.join(format!("{TEAMMATES}a1"));
    let s = sh(&clear_script(&c.to_string_lossy(), &d.to_string_lossy(), (&s(&["{repo}/slots/{copy}"]), &s(&["src-tauri/target"])), false, false));
    assert!(s.freed() > 0, "{s:?}");
    assert!(!a.join("src-tauri/target/debug/deps").exists(), "the teammate's build output is cleared: {s:?}");
    assert!(a.join("src-tauri/target/debug/.cargo-lock").exists(), "cargo's lock stays");
    assert!(a.join("teammate.txt").exists() && a.join("src-tauri/Cargo.toml").exists(), "its work and files stay");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_teammates_copy_idle_for_a_day_is_trimmed_and_one_at_work_today_never() {
    let d = scratch("teammates-trim");
    let c = with_teammates(&d, &["idle", "busy"]);
    let (idle, busy) = (c.join(format!("{TEAMMATES}idle")), c.join(format!("{TEAMMATES}busy")));
    let then = std::time::SystemTime::now() - std::time::Duration::from_secs(2 * 24 * 3600);
    let old = |d: &Path| {
        for e in walk(d) {
            if let Ok(f) = std::fs::File::open(&e) {
                let _ = f.set_modified(then);
            }
        }
    };
    old(&idle);
    let agents = vec![(q(&c.to_string_lossy()), s(&["src-tauri/target"]))];
    // Without your yes: sized only.
    let s1 = sh(&trim_script(&[], &agents, false, 1, 0));
    assert!(s1.sizes.iter().any(|(_, p)| p.contains("agent-idle")) && s1.cleared.is_empty(), "{s1:?}");
    assert!(!s1.sizes.iter().any(|(_, p)| p.contains("agent-busy")), "one at work today isn't counted: {s1:?}");
    let s2 = sh(&trim_script(&[], &agents, true, 1, 0));
    assert!(s2.freed() > 0 && !idle.join("src-tauri/target/debug/deps").exists(), "{s2:?}");
    assert!(busy.join("src-tauri/target/debug/deps/cue_lib-1.rlib").exists(), "a teammate at work today keeps its build: {s2:?}");
    assert!(idle.join("teammate.txt").exists(), "its work stays");
    let _ = std::fs::remove_dir_all(&d);
}

/// Every file and folder under `d`, `d` too.
fn walk(d: &Path) -> Vec<PathBuf> {
    let mut out = vec![d.to_path_buf()];
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        if e.file_type().is_ok_and(|t| t.is_dir()) { out.extend(walk(&e.path())) } else { out.push(e.path()) }
    }
    out
}

#[test]
fn a_teammates_copy_gets_the_desks_own_folders_and_the_projects_suggested_ones() {
    let d = scratch("teammate-entries");
    let c = checkout(&d, "proj", "target\nnode_modules/\n", &[("Cargo.toml", "[package]\n"), ("package.json", "{}\n")]);
    let b = BuildFiles { clear: s(&["{repo}/.claude/worktrees/desk-targets/{copy}", "/abs/x", "~/y", "dist"]), trim: vec![] };
    assert_eq!(teammate_entries(&b, &c.to_string_lossy()), s(&["dist", "target", "node_modules"]));
    assert_eq!(teammate_entries(&b, ""), s(&["dist"]), "no folder here: the Desk's own only");
    let _ = std::fs::remove_dir_all(&d);
}
