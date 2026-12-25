//! copies_there.rs's script run here on scratch folders: a clone as on another machine, with finished items' copies.

use super::*;
use std::path::{Path, PathBuf};

fn git(dir: &Path, args: &[&str]) -> String {
    let o = std::process::Command::new("git").arg("-C").arg(dir).args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]).args(args).output().unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

fn commit(dir: &Path, file: &str, text: &str, message: &str) -> String {
    std::fs::write(dir.join(file), text).unwrap();
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-qm", message]);
    git(dir, &["rev-parse", "HEAD"])
}

/// A clone in a scratch folder, its build folder (`target`) and its copies ignored, the main line Cue sent it.
fn clone(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("cue-copies-there-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("project")).unwrap();
    let main = d.canonicalize().unwrap().join("project");
    git(&main, &["init", "-q", "-b", "trunk"]);
    commit(&main, ".gitignore", "target/\n/.claude/\n", "one");
    sent(&main);
    main
}

/// The main line there is what `main` has now, as Cue sends it.
fn sent(main: &Path) {
    git(main, &["update-ref", "refs/cue/landed/main", "HEAD"]);
}

/// A copy named `name` on `branch`, built in (what made every such copy stay).
fn copy(main: &Path, name: &str, branch: &str) -> PathBuf {
    let c = main.join(".claude/worktrees").join(name);
    git(main, &["worktree", "add", "-q", "-b", branch, &c.to_string_lossy()]);
    std::fs::create_dir_all(c.join("target/debug")).unwrap();
    std::fs::write(c.join("target/debug/app"), vec![0u8; 64 * 1024]).unwrap();
    c
}

/// Everything in `c` last changed two days ago (git's record of its commits too).
fn long_ago(c: &Path) {
    let own = git(c, &["rev-parse", "--absolute-git-dir"]);
    let ok = std::process::Command::new("find").arg(c).arg(own).args(["-exec", "touch", "-t", "202001010000", "{}", "+"]).status().unwrap().success();
    assert!(ok);
}

fn there(main: &Path, closed: &[(&str, &str)]) -> ClonesThere {
    ClonesThere { folders: [main.to_string_lossy().to_string()].into(), closed: closed.iter().map(|(i, s)| (i.to_string(), s.to_string())).collect(), ..Default::default() }
}

fn look(c: &ClonesThere, go: bool, builds: &[&str]) -> Looked {
    let builds: Vec<String> = builds.iter().map(|b| b.to_string()).collect();
    let o = std::process::Command::new("/bin/sh").args(["-c", &script(c, go, !go, &builds)]).output().unwrap();
    read(&String::from_utf8_lossy(&o.stdout))
}

fn why<'a>(l: &'a Looked, c: &Path) -> &'a str {
    l.kept.iter().find(|(p, _)| Path::new(p) == c).map_or("", |(_, w)| w)
}

fn done(main: &Path) {
    let _ = std::fs::remove_dir_all(main.parent().unwrap());
}

#[test]
fn a_finished_items_copy_goes_though_it_was_built_in_and_its_branch_stays() {
    let main = clone("landed");
    // Landed as one commit of its own on the main line, which has moved on since in the same file.
    let squashed = copy(&main, "desk-1", "desk/1");
    commit(&squashed, "a.txt", "a\n", "half");
    commit(&squashed, "a.txt", "a\nb\n", "whole");
    commit(&main, "a.txt", "a\nb\n", "Header stays (#1)");
    commit(&main, "a.txt", "a\nc\n", "Later (#9)");
    sent(&main);
    // Landed as the commit Cue recorded, though the main line has it in other words now.
    let recorded = copy(&main, "desk-2", "desk/2");
    let sha = commit(&recorded, "b.txt", "mine\n", "two");
    // Nothing of its own at all.
    let bare = copy(&main, "desk-3", "desk/3");
    let c = there(&main, &[("1", ""), ("2", &sha), ("3", "")]);
    let l = look(&c, false, &[]);
    assert_eq!(l.old.len(), 3, "{l:?}");
    assert!(l.old.iter().all(|(kb, _)| *kb >= 64), "with their sizes: {l:?}");
    assert!(squashed.exists() && recorded.exists() && bare.exists(), "looking removes nothing");
    let l = look(&c, true, &[]);
    assert_eq!(l.gone.len(), 3, "{l:?}");
    assert!(!squashed.exists() && !recorded.exists() && !bare.exists());
    assert!(!git(&main, &["branch", "--list", "desk/1"]).is_empty(), "its branch stays");
    assert!(main.join("a.txt").exists(), "the project's own folder is never touched");
    done(&main);
}

#[test]
fn a_finished_items_copy_with_unsaved_or_unlanded_work_stays() {
    let main = clone("work");
    let edited = copy(&main, "desk-1", "desk/1");
    std::fs::write(edited.join(".gitignore"), "target/\nmine\n").unwrap();
    let new_file = copy(&main, "desk-2", "desk/2");
    std::fs::write(new_file.join("notes.txt"), "n\n").unwrap();
    // git told not to list new files: they count all the same.
    git(&main, &["config", "status.showUntrackedFiles", "no"]);
    let unlanded = copy(&main, "desk-3", "desk/3");
    commit(&unlanded, "c.txt", "c\n", "three (#3)");
    // Landed once, then a commit past it.
    let past = copy(&main, "desk-4", "desk/4");
    let sha = commit(&past, "d.txt", "d\n", "four");
    commit(&past, "e.txt", "e\n", "more");
    // A teammate's copy inside it has work of its own.
    let outer = copy(&main, "desk-5", "desk/5");
    let inner = outer.join(".claude/worktrees/agent-x");
    git(&main, &["worktree", "add", "-q", "-b", "worktree-agent-x", &inner.to_string_lossy()]);
    std::fs::write(inner.join("half.txt"), "h\n").unwrap();
    let l = look(&there(&main, &[("1", ""), ("2", ""), ("3", ""), ("4", &sha), ("5", "")]), true, &[]);
    assert!(l.gone.is_empty(), "{l:?}");
    for c in [&edited, &new_file] {
        assert_eq!(why(&l, c), "it has work not committed", "{l:?}");
    }
    for c in [&unlanded, &past] {
        assert_eq!(why(&l, c), "it has work not on the main line", "{l:?}");
    }
    assert_eq!(why(&l, &outer), "another copy is inside it", "{l:?}");
    assert!(new_file.join("notes.txt").exists() && inner.join("half.txt").exists());
    done(&main);
}

#[test]
fn a_copy_in_use_open_not_made_for_an_item_or_unknown_and_new_stays() {
    let main = clone("use");
    let open = copy(&main, "desk-1", "desk/1");
    // Its folder made for an item closed since, now on an open one's branch; and the other way round.
    let reused = copy(&main, "desk-2", "desk/1b");
    let session = copy(&main, "desk-3", "desk/3");
    let yours = copy(&main, "side", "my-branch");
    let unknown = copy(&main, "desk-77", "desk/77");
    let mate = copy(&main, "agent-y", "worktree-agent-y");
    let locked = copy(&main, "desk-4", "desk/4");
    git(&main, &["worktree", "lock", &locked.to_string_lossy()]);
    let terminal = copy(&main, "desk-5", "desk/5");
    let mut shell = std::process::Command::new("sleep").arg("60").current_dir(&terminal).spawn().unwrap();
    let mut c = there(&main, &[("2", ""), ("3", ""), ("4", ""), ("5", "")]);
    c.open = vec!["1".into(), "1b".into()];
    c.used = [session.join("src").to_string_lossy().to_string()].into();
    let l = look(&c, true, &[]);
    let _ = shell.kill();
    let _ = shell.wait();
    assert!(l.gone.is_empty(), "{l:?}");
    for p in [&open, &reused, &session, &yours, &unknown, &mate, &locked, &terminal] {
        assert!(p.exists(), "{}", p.display());
    }
    // A day with nothing changed: the unknown item's and the teammate's go, the rest stay.
    for p in [&unknown, &mate, &yours, &open] {
        long_ago(p);
    }
    let l = look(&c, true, &[]);
    assert!(!unknown.exists() && !mate.exists(), "{l:?}");
    assert!(yours.exists() && open.exists() && session.exists());
    done(&main);
}

#[test]
fn a_copy_that_stays_for_its_work_loses_only_its_build_folder_once_its_quiet() {
    let main = clone("builds");
    let kept = copy(&main, "desk-1", "desk/1");
    commit(&kept, "c.txt", "c\n", "one of its own");
    let edited = copy(&main, "desk-2", "desk/2");
    std::fs::write(edited.join("notes.txt"), "n\n").unwrap();
    let c = there(&main, &[("1", ""), ("2", "")]);
    look(&c, true, &["target"]);
    assert!(kept.join("target/debug/app").exists(), "changed today: left");
    long_ago(&kept);
    long_ago(&edited);
    look(&c, true, &[]);
    assert!(kept.join("target/debug/app").exists(), "without your yes to clearing build files: left");
    look(&c, true, &["target"]);
    assert!(!kept.join("target/debug").exists() && kept.join("c.txt").exists());
    assert!(edited.join("target/debug/app").exists(), "never in an item's copy with work not committed");
    done(&main);
}

#[test]
fn the_question_says_how_many_how_big_and_what_stays() {
    let mut l = Looked { old: vec![(1024 * 1024, "/a".into()), (1024 * 1024, "/b".into())], ..Default::default() };
    let q = ask_words("box", &l);
    assert!(q.starts_with("Remove 2 finished items' working copies on box ("), "{q}");
    assert!(q.contains("one with work not committed or not landed always stays"), "{q}");
    l.more = true;
    assert!(ask_words("box", &l).starts_with("Remove 2 or more finished"));
    l = Looked { old: vec![(5, "/a".into())], ..Default::default() };
    assert!(ask_words("box", &l).starts_with("Remove 1 finished item's working copy on box"));
    assert_eq!(key_of(&key("desk-1", "box")), Some(("desk-1".into(), "box".into())));
    assert_eq!(key_of("box"), None);
}
