//! Cue's code inventory (docs/dev/inventory.md and lock-graph.dot, made by src-tauri/xtask) kept current as Cue's own
//! work lands (#1281). It went stale on main again and again: an item that changed only the window's scripts (whose
//! long functions it lists) never ran the Rust test that checks it, and a session that did regenerate it in the
//! shared folder took in other sessions' uncommitted code. Now what lands is regenerated in a clean copy of exactly
//! what lands (HEAD plus the item, or main plus the item's copy) and put in the same commit; nothing else changes.
//! Every landing in Cue's repository does it, whatever the item changed: a commit made by hand that left it stale
//! (3250bd6, regenerated in the shared folder) is put right by the next landing. A hand commit gets it right with
//! scripts/inventory.sh. Any other repository lands as before. When the inventory can't be made (no cargo, xtask
//! fails), it lands as before too and the Rust test still says so.

use crate::desk::hub::landing::git::git;
use crate::desk::hub::landing::main_line::{main_checkout, same_dir};
use crate::desk::hub::landing::tree_files::{scratch, SHARED_TARGET};
use crate::desk::hub::landing::trees::TREES;
use crate::desk::hub::theirs::theirs::Part;
use std::path::{Path, PathBuf};

/// The files xtask writes, from the repository's top (xtask's INVENTORY and LOCK_GRAPH).
pub(crate) const FILES: [&str; 2] = ["docs/dev/inventory.md", "docs/dev/lock-graph.dot"];

/// The inventory as `tree` (a commit or tree) of `repo` makes it: each of `FILES` whose regenerated text differs
/// from that tree's own, with the regenerated text. Empty when it's current, `repo` isn't Cue's, or it couldn't be
/// made (said on stderr).
pub(crate) fn fresh(repo: &str, tree: &str) -> Vec<(String, Vec<u8>)> {
    if !crate::desk::hub::lead::checks::builds_this_cue(repo) {
        return Vec::new();
    }
    let target = Path::new(repo).join(TREES).join(SHARED_TARGET);
    fresh_with(repo, tree, &|dir| run_xtask(dir, &target))
}

/// `fresh`, the inventory made in the clean copy by `run`.
fn fresh_with(repo: &str, tree: &str, run: &dyn Fn(&Path) -> Result<(), String>) -> Vec<(String, Vec<u8>)> {
    if git("", repo, &[], &["cat-file", "-e", &format!("{tree}:src-tauri/xtask/Cargo.toml")]).is_none() {
        return Vec::new();
    }
    let dir = scratch("inventory");
    let made = copy_of(repo, tree, &dir).and_then(|()| run(&dir));
    let out = match made {
        Ok(()) => FILES
            .iter()
            .filter_map(|f| {
                let now = std::fs::read(dir.join(f)).ok()?;
                let was = blob(repo, tree, f);
                (was.as_deref() != Some(now.as_slice())).then(|| (f.to_string(), now))
            })
            .collect(),
        Err(e) => {
            eprintln!("cue: desk: the code inventory couldn't be regenerated, it lands as it is: {e}");
            Vec::new()
        }
    };
    let _ = std::fs::remove_dir_all(&dir);
    out
}

/// `tree` of `repo` written out in `dir`, nothing else of the repository touched (a scratch index of its own).
fn copy_of(repo: &str, tree: &str, dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let index = scratch("inventory-index");
    let index_s = index.to_string_lossy().to_string();
    let env = [("GIT_INDEX_FILE", index_s.as_str())];
    let prefix = format!("{}/", dir.to_string_lossy().trim_end_matches('/'));
    let done = git("", repo, &env, &["read-tree", tree]).and_then(|_| git("", repo, &env, &["checkout-index", "-a", "-f", &format!("--prefix={prefix}")]));
    let _ = std::fs::remove_file(&index);
    done.map(|_| ()).ok_or_else(|| "git couldn't make a clean copy".into())
}

/// xtask's inventory, run in clean copy `dir`, built in Cue's copies' shared build folder `target`.
fn run_xtask(dir: &Path, target: &Path) -> Result<(), String> {
    let q = |p: &Path| format!("'{}'", p.to_string_lossy().replace('\'', "'\\''"));
    let step = format!("[Code inventory] cd src-tauri && CARGO_TARGET_DIR={} cargo run -q -p xtask -- inventory --repo {}", q(target), q(dir));
    crate::desk::lands::run_steps_seen(&dir.to_string_lossy(), &[step], &|_| {}).map_err(|e| format!("{} {}: {}", e.step, e.why, e.said.trim()))
}

/// `path`'s content in `tree` of `repo`; None when it has none.
fn blob(repo: &str, tree: &str, path: &str) -> Option<Vec<u8>> {
    let out = std::process::Command::new("git").args(["-C", repo, "cat-file", "blob", &format!("{tree}:{path}")]).env("GIT_CONFIG_NOSYSTEM", "1").output().ok()?;
    out.status.success().then_some(out.stdout)
}

/// `tree` of `repo` with the inventory regenerated in it (`fresh`): the new tree, or None when it's current.
pub(crate) fn fresh_tree(repo: &str, tree: &str) -> Option<String> {
    with_files(repo, tree, &fresh(repo, tree))
}

/// `tree` of `repo` with `files` (path from the top, content) put in it: the new tree, None when there are none.
fn with_files(repo: &str, tree: &str, files: &[(String, Vec<u8>)]) -> Option<String> {
    if files.is_empty() {
        return None;
    }
    let index = scratch("inventory-tree");
    let index_s = index.to_string_lossy().to_string();
    let env = [("GIT_INDEX_FILE", index_s.as_str())];
    let made = (|| {
        git("", repo, &env, &["read-tree", tree])?;
        for (path, content) in files {
            let tmp = scratch("inventory-blob");
            std::fs::write(&tmp, content).ok()?;
            let sha = git("", repo, &[], &["hash-object", "-w", "--no-filters", &tmp.to_string_lossy()]);
            let _ = std::fs::remove_file(&tmp);
            git("", repo, &env, &["update-index", "--add", "--cacheinfo", &format!("100644,{},{path}", sha?.trim())])?;
        }
        git("", repo, &env, &["write-tree"]).map(|t| t.trim().to_string())
    })();
    let _ = std::fs::remove_file(&index);
    made
}

/// Commits about to be made on `machine` ("" here) in folders (`todo`, `parts`, as commit.rs `commit_each` makes
/// them), with the inventory as they make it: see `add_fresh`. Another machine's: as they are.
pub(crate) fn with_fresh(machine: &str, todo: &[(String, Vec<String>)], parts: &[Part]) -> (Vec<(String, Vec<String>)>, Vec<Part>, Vec<(PathBuf, Vec<u8>)>) {
    let (mut todo, mut parts) = (todo.to_vec(), parts.to_vec());
    let back = if machine.is_empty() { add_fresh(&mut todo, &mut parts) } else { Vec::new() };
    (todo, parts, back)
}

/// An item's commit in its holder's folder (`todo`, `parts`) with the inventory as it makes it: in the folder at the
/// top of Cue's repository, the regenerated files go in as parts of it. What's returned is written to the folder
/// once it's committed (`write_back`): each file that was the item's own, or that nobody had changed there, so the
/// folder matches what it now has.
fn add_fresh(todo: &mut [(String, Vec<String>)], parts: &mut Vec<Part>) -> Vec<(PathBuf, Vec<u8>)> {
    let mut back = Vec::new();
    for (folder, paths) in todo.iter_mut() {
        let Some((top, _)) = main_checkout(folder) else { continue };
        if !same_dir(&top, folder) || paths.is_empty() || !crate::desk::hub::lead::checks::builds_this_cue(folder) {
            continue;
        }
        let mine: Vec<&Part> = parts.iter().filter(|p| p.folder == *folder && paths.contains(&p.path)).collect();
        let Ok(trial) = crate::desk::hub::landing::commit::trial_commit(folder, paths, &mine) else { continue };
        back.extend(put_in(folder, paths, parts, fresh(folder, &trial)));
    }
    back
}

/// `files` put in `folder`'s commit (`paths`, `parts`) as parts of it, in place of any the item had: what to write to
/// the folder after.
fn put_in(folder: &str, paths: &mut Vec<String>, parts: &mut Vec<Part>, files: Vec<(String, Vec<u8>)>) -> Vec<(PathBuf, Vec<u8>)> {
    let mut back = Vec::new();
    for (path, content) in files {
        let file = Path::new(folder).join(&path);
        let own = paths.contains(&path);
        if own || std::fs::read(&file).ok() == blob(folder, "HEAD", &path) {
            back.push((file, content.clone()));
        }
        if !own {
            paths.push(path.clone());
        }
        parts.retain(|p| !(p.folder == folder && p.path == path));
        parts.push(Part { folder: folder.to_string(), path, content });
    }
    back
}

/// The regenerated files written to the folder they were committed from (`add_fresh`).
pub(crate) fn write_back(files: &[(PathBuf, Vec<u8>)]) {
    for (file, content) in files {
        if let Err(e) = std::fs::write(file, content) {
            eprintln!("cue: desk: couldn't write {}: {e}", file.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(dir: &Path, args: &[&str]) -> String {
        let out = std::process::Command::new("git").args(args).current_dir(dir).env("GIT_CONFIG_NOSYSTEM", "1").output().unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// A repository shaped like Cue's as far as the inventory goes: xtask's manifest, one source file, the inventory.
    fn repo(name: &str) -> PathBuf {
        let dir = scratch(name);
        for (f, text) in [("src-tauri/xtask/Cargo.toml", "[package]\n"), ("src-tauri/src/a.rs", "fn a() {}\n"), (FILES[0], "inventory of a\n"), (FILES[1], "graph\n")] {
            std::fs::create_dir_all(dir.join(f).parent().unwrap()).unwrap();
            std::fs::write(dir.join(f), text).unwrap();
        }
        g(&dir, &["init", "-q", "-b", "main"]);
        g(&dir, &["add", "-A"]);
        g(&dir, &["-c", "user.name=T", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false", "commit", "-q", "-m", "start"]);
        dir
    }

    /// Stands in for xtask: the inventory lists the source files the copy has; the graph stays as it was.
    fn lists_sources(dir: &Path) -> Result<(), String> {
        let mut names: Vec<String> = std::fs::read_dir(dir.join("src-tauri/src")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        names.sort();
        let text: String = names.iter().map(|n| format!("inventory of {}\n", n.trim_end_matches(".rs"))).collect();
        std::fs::write(dir.join(FILES[0]), text).map_err(|e| e.to_string())
    }

    #[test]
    fn what_lands_is_regenerated_from_exactly_what_lands_not_the_folder() {
        let dir = repo("inv-clean");
        let r = dir.to_string_lossy().to_string();
        // The folder has another session's uncommitted source: never in the inventory of what lands.
        std::fs::write(dir.join("src-tauri/src/theirs.rs"), "fn t() {}\n").unwrap();
        assert!(fresh_with(&r, "HEAD", &lists_sources).is_empty(), "current: nothing to put in");
        // The item's commit adds b.rs.
        std::fs::write(dir.join("src-tauri/src/b.rs"), "fn b() {}\n").unwrap();
        let trial = crate::desk::hub::landing::commit::trial_commit(&r, &["src-tauri/src/b.rs".into()], &[]).unwrap();
        let got = fresh_with(&r, &trial, &lists_sources);
        assert_eq!(got, vec![(FILES[0].to_string(), b"inventory of a\ninventory of b\n".to_vec())]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_xtask_that_fails_or_another_repository_lands_as_before() {
        let dir = repo("inv-fail");
        let r = dir.to_string_lossy().to_string();
        std::fs::write(dir.join("src-tauri/src/b.rs"), "").unwrap();
        g(&dir, &["add", "-A"]);
        g(&dir, &["-c", "user.name=T", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false", "commit", "-q", "-m", "b"]);
        assert!(fresh_with(&r, "HEAD", &|_| Err("no cargo".into())).is_empty());
        g(&dir, &["rm", "-q", "src-tauri/xtask/Cargo.toml"]);
        g(&dir, &["-c", "user.name=T", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false", "commit", "-q", "-m", "no xtask"]);
        assert!(fresh_with(&r, "HEAD", &|_| panic!("not Cue's: xtask never runs")).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_regenerated_files_go_into_the_items_commit_and_its_folder() {
        let dir = repo("inv-parts");
        let r = dir.to_string_lossy().to_string();
        let mut paths = vec!["src-tauri/src/b.rs".to_string()];
        let mut parts: Vec<Part> = Vec::new();
        let files = vec![(FILES[0].to_string(), b"inventory of a\ninventory of b\n".to_vec())];
        let back = put_in(&r, &mut paths, &mut parts, files.clone());
        assert_eq!(paths, vec!["src-tauri/src/b.rs".to_string(), FILES[0].to_string()]);
        assert_eq!(parts.len(), 1);
        assert_eq!(back, vec![(dir.join(FILES[0]), files[0].1.clone())], "untouched in the folder: written back after");
        // Another session changed it in the folder and it isn't the item's: theirs stays there.
        std::fs::write(dir.join(FILES[0]), "theirs\n").unwrap();
        let (mut paths, mut parts) = (vec!["src-tauri/src/b.rs".to_string()], Vec::new());
        assert!(put_in(&r, &mut paths, &mut parts, files.clone()).is_empty());
        // The item's own regenerated copy (from the shared folder): the clean one replaces it, and is written back.
        let (mut paths, mut parts) = (vec![FILES[0].to_string()], vec![Part { folder: r.clone(), path: FILES[0].into(), content: b"theirs\n".to_vec() }]);
        assert_eq!(put_in(&r, &mut paths, &mut parts, files.clone()).len(), 1);
        assert_eq!((paths.len(), parts.len(), parts[0].content.clone()), (1, 1, files[0].1.clone()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_copys_tree_gets_the_regenerated_files() {
        let dir = repo("inv-tree");
        let r = dir.to_string_lossy().to_string();
        let base = g(&dir, &["rev-parse", "HEAD^{tree}"]);
        let files = vec![(FILES[0].to_string(), b"new\n".to_vec())];
        let tree = with_files(&r, &base, &files).unwrap();
        assert_eq!(blob(&r, &tree, FILES[0]).unwrap(), b"new\n");
        assert_eq!(blob(&r, &tree, FILES[1]).unwrap(), b"graph\n");
        assert!(with_files(&r, &base, &[]).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_list_a_hand_commit_left_stale_is_put_right_by_the_next_landing_whatever_it_changes() {
        let dir = repo("inv-stale");
        let r = dir.to_string_lossy().to_string();
        // A commit by hand adds b.rs and leaves the list as it was (3250bd6's kind).
        std::fs::write(dir.join("src-tauri/src/b.rs"), "fn b() {}\n").unwrap();
        g(&dir, &["add", "-A"]);
        g(&dir, &["-c", "user.name=T", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false", "commit", "-q", "-m", "by hand"]);
        // The next item changes only a plan: its commit still gets the list main makes.
        std::fs::write(dir.join("plan.md"), "a plan\n").unwrap();
        let trial = crate::desk::hub::landing::commit::trial_commit(&r, &["plan.md".into()], &[]).unwrap();
        assert_eq!(fresh_with(&r, &trial, &lists_sources), vec![(FILES[0].to_string(), b"inventory of a\ninventory of b\n".to_vec())]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
