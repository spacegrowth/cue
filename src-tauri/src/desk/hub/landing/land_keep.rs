//! Moving the main checkout's branch to a landed item's commit while other sessions have edits there they haven't
//! committed (#350). `git merge --ff-only` refuses when one of them touched a file the item changed; this lands it
//! anyway and keeps every such edit. Files the item didn't change aren't touched at all. A file both changed gets the
//! item's change merged into the edit (as `git merge-file` merges: the edit stays, unsaved, on top of the new main
//! line). Only a real clash (the same lines changed both ways, a file the item deletes, one staged or binary) waits,
//! and nothing is written then. A file that is a link, or sits in a folder that links outside the project, is never
//! read, written or removed through: it waits too, and the reason says which.

use crate::safe_git;

/// One file both the item and an unsaved edit changed: what's on disk now (`ours`) and what it becomes (`merged`).
struct Kept {
    path: String,
    ours: Vec<u8>,
    merged: Vec<u8>,
}

/// Move the branch checked out in `repo` from `main` to `squash` (a fast-forward), keeping the checkout's edits.
/// Err: why it can't yet (git's own words, or which file clashes); nothing was changed then.
/// While an item works on its own branch in `repo` (desk/hub/landing/in_place.rs), the main line isn't checked out
/// there: only its ref moves, compare-and-swap, and no file is touched.
pub(crate) fn fast_forward_keeping_edits(repo: &str, main: &str, squash: &str) -> Result<(), String> {
    move_keeping(repo, main, squash, &["merge", "--ff-only", "-q", squash])
}

/// `fast_forward_keeping_edits`, to `to` that isn't ahead of `main` (#1581): main's commits beyond it are on the
/// remote already (catch_up.rs), so the branch goes back to what the remote has, with `git reset --keep`, never
/// `--hard`: the checkout's edits stay as a fast-forward keeps them.
pub(crate) fn move_keeping_edits(repo: &str, main: &str, to: &str) -> Result<(), String> {
    move_keeping(repo, main, to, &["reset", "--keep", "-q", to])
}

/// The branch checked out in `repo` moved from `main` to `squash` by git's `step`, the checkout's edits kept.
fn move_keeping(repo: &str, main: &str, squash: &str, step: &[&str]) -> Result<(), String> {
    if let Some((_, line)) = crate::desk::hub::landing::in_place::on_item_branch(repo) {
        return crate::desk::hub::landing::in_place::move_main(repo, &line, main, squash);
    }
    let filters = safe_git::no_repo_filters("", repo);
    let mut extra = filters.clone();
    extra.push("--literal-pathspecs".into());
    let changed = text(repo, &extra, &["diff", "--name-only", "--no-renames", "-z", main, squash])?;
    let changed: Vec<&str> = changed.split('\0').filter(|p| !p.is_empty()).collect();
    let (kept, in_the_way) = edits_in_the_way(repo, &filters, &extra, main, squash, &changed)?;
    if kept.is_empty() && in_the_way.is_empty() {
        return safe_git::run_said("", repo, &filters, &[], step).map(|_| ());
    }
    // Each file as the main line has it (its edits held here), so git moves it with the rest; then the edits back,
    // merged. A file written meanwhile isn't held: it waits for the next try.
    let path_of = |p: &str| std::path::Path::new(repo).join(p);
    // A link made since they were looked at is still never followed: each write looks again first, and the file is
    // opened so that one swapped in after that look is refused, not written through.
    let write = |p: &str, b: &[u8]| no_link(repo, p).and_then(|_| write_own(&path_of(p), b).map_err(|e| format!("Cue can't write {p}: {e}")));
    for p in kept.iter().map(|k| k.path.as_str()).chain(in_the_way.iter().map(String::as_str)) {
        no_link(repo, p)?;
    }
    for k in &kept {
        if read_own(&path_of(&k.path)).ok().as_deref() != Some(k.ours.as_slice()) {
            return Err(format!("{} changed as Cue was landing it", k.path));
        }
    }
    let put_back = |upto: usize| {
        for k in &kept[..upto] {
            let _ = write(&k.path, &k.ours);
        }
    };
    for (n, k) in kept.iter().enumerate() {
        let Some(base) = blob(repo, &filters, main, &k.path) else {
            put_back(n);
            return Err(format!("Cue can't read {} on the main line", k.path));
        };
        if let Err(e) = write(&k.path, &base) {
            put_back(n);
            return Err(e);
        }
    }
    for p in &in_the_way {
        let _ = std::fs::remove_file(path_of(p));
    }
    if let Err(why) = safe_git::run_said("", repo, &filters, &[], step) {
        put_back(kept.len());
        if let Some(t) = in_the_way.iter().find(|p| !path_of(p).exists()) {
            let _ = blob(repo, &filters, squash, t).map(|b| write(t, &b));
        }
        return Err(why);
    }
    for k in &kept {
        // Someone wrote it in the moment it was held: theirs stays, as they wrote it.
        if read_own(&path_of(&k.path)).ok().as_deref() == blob(repo, &filters, squash, &k.path).as_deref() {
            let _ = write(&k.path, &k.merged);
        }
    }
    Ok(())
}

/// The checkout's edits to files the item changed (`changed`): those kept (their merge with the item's change made
/// now), and new files the same as the item's (in the way, removed for the move). Err: one that clashes.
fn edits_in_the_way(repo: &str, filters: &[String], extra: &[String], main: &str, squash: &str, changed: &[&str]) -> Result<(Vec<Kept>, Vec<String>), String> {
    let mut kept: Vec<Kept> = vec![];
    let mut in_the_way: Vec<String> = vec![];
    if changed.is_empty() {
        return Ok((kept, in_the_way));
    }
    let mut args = vec!["status", "--porcelain=v1", "-z", "--untracked-files=all", "--no-renames", "--"];
    args.extend(changed.iter().copied());
    let status = text(repo, extra, &args)?;
    for entry in status.split('\0').filter(|e| e.len() > 3) {
        let (xy, path) = entry.split_at(3);
        let (x, y) = (xy.as_bytes()[0], xy.as_bytes()[1]);
        no_link(repo, path)?;
        let at = std::path::Path::new(repo).join(path);
        let theirs = blob(repo, filters, squash, path);
        if (x, y) == (b'?', b'?') {
            // A new file of yours where the item adds one: fine when it's the same file, else a clash.
            if theirs.as_deref().is_some_and(|t| read_own(&at).ok().as_deref() == Some(t)) {
                in_the_way.push(path.to_string());
                continue;
            }
            return Err(format!("{path} is new in the main checkout, not committed, and the item adds it too"));
        }
        if x != b' ' {
            return Err(format!("{path} has changes staged in the main checkout"));
        }
        if y != b'M' {
            return Err(format!("{path} is changed in the main checkout and not committed"));
        }
        let Some(theirs) = theirs else { return Err(format!("the item deletes {path}, which has unsaved edits in the main checkout")) };
        let ours = read_own(&at).map_err(|e| format!("Cue can't read {path}: {e}"))?;
        let merged = if ours == theirs { theirs } else { merge(repo, filters, main, path, &ours, &theirs)? };
        kept.push(Kept { path: path.to_string(), ours, merged });
    }
    Ok((kept, in_the_way))
}

/// Ok when `path` in `repo` can be read and written as itself: Err (why, in words) when it is a link, or one of its
/// folders links outside the project or into its `.git` folder (git's own files). Links are looked at, never followed (`symlink_metadata`); a part not there yet
/// ends the look, as nothing past it can be a link.
fn no_link(repo: &str, path: &str) -> Result<(), String> {
    let root = std::path::Path::new(repo);
    let real_root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let parts: Vec<_> = std::path::Path::new(path).components().collect();
    let mut at = root.to_path_buf();
    for (n, part) in parts.iter().enumerate() {
        at.push(part);
        let Ok(meta) = std::fs::symlink_metadata(&at) else { return Ok(()) };
        if !meta.file_type().is_symlink() {
            continue;
        }
        if n + 1 == parts.len() {
            return Err(format!("{path} is a link in the main checkout, and Cue doesn't read or write through one: it was left as it is"));
        }
        let folder: std::path::PathBuf = parts[..=n].iter().collect();
        let to = std::fs::canonicalize(&at).ok();
        if !to.as_ref().is_some_and(|to| to.starts_with(&real_root)) {
            return Err(format!("{} is a link to a folder outside the project, and Cue doesn't write through one: {path} was left as it is", folder.display()));
        }
        if to.is_some_and(|to| to.starts_with(real_root.join(".git"))) {
            return Err(format!("{} is a link into the project's .git folder, and Cue doesn't write git's own files: {path} was left as it is", folder.display()));
        }
    }
    Ok(())
}

/// `at` read, refused (not followed) when it is a link by the time it's opened.
fn read_own(at: &std::path::Path) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    let mut out = vec![];
    std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW).open(at)?.read_to_end(&mut out)?;
    Ok(out)
}

/// `bytes` written to `at` (made when not there), refused (not followed) when it is a link by the time it's opened.
fn write_own(at: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::OpenOptions::new().write(true).create(true).truncate(true).custom_flags(libc::O_NOFOLLOW).open(at)?.write_all(bytes)
}

/// git's output as text, or why it failed.
fn text(repo: &str, extra: &[String], args: &[&str]) -> Result<String, String> {
    match safe_git::run("", repo, extra, args) {
        Ok((out, 0)) => Ok(out),
        Ok(_) => Err(format!("git {} failed in the main checkout", args[0])),
        Err(e) => Err(e),
    }
}

/// File `path` as commit `rev` has it, byte for byte; None when it has none.
fn blob(repo: &str, filters: &[String], rev: &str, path: &str) -> Option<Vec<u8>> {
    match safe_git::run_bytes(repo, filters, &["cat-file", "blob", &format!("{rev}:{path}")]) {
        Ok((b, 0)) => Some(b),
        _ => None,
    }
}

/// The item's change to `path` (main line `main` → `theirs`) merged into your edit of it (`ours`); Err when the two
/// changed the same lines, or the file isn't text.
fn merge(repo: &str, filters: &[String], main: &str, path: &str, ours: &[u8], theirs: &[u8]) -> Result<Vec<u8>, String> {
    let clash = || format!("its work and unsaved edits in the main checkout change the same lines of {path}");
    let base = blob(repo, filters, main, path).ok_or_else(clash)?;
    let dir = super::tree_files::scratch("merge");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let (o, b, t) = (dir.join("ours"), dir.join("base"), dir.join("theirs"));
    let wrote = std::fs::write(&o, ours).and(std::fs::write(&b, &base)).and(std::fs::write(&t, theirs));
    let out = wrote.map_err(|e| e.to_string()).and_then(|_| {
        let s = |p: &std::path::Path| p.to_string_lossy().to_string();
        safe_git::run_bytes(repo, filters, &["merge-file", "-p", &s(&o), &s(&b), &s(&t)])
    });
    let _ = std::fs::remove_dir_all(&dir);
    match out {
        Ok((merged, 0)) => Ok(merged),
        _ => Err(clash()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A project folder of a test's own, with `a.txt` in it and `out/` beside it (outside the project).
    fn folders(what: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let top = super::super::tree_files::scratch(what);
        let (repo, out) = (top.join("repo"), top.join("out"));
        std::fs::create_dir_all(repo.join("src")).unwrap();
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(repo.join("a.txt"), "a").unwrap();
        std::fs::write(out.join("secret"), "s").unwrap();
        (repo, out)
    }

    #[test]
    fn a_plain_file_or_one_not_there_yet_is_fine() {
        let (repo, _) = folders("keep-plain");
        let r = repo.to_string_lossy();
        assert_eq!(no_link(&r, "a.txt"), Ok(()));
        assert_eq!(no_link(&r, "src/new.rs"), Ok(()));
        assert_eq!(no_link(&r, "gone/deeper/new.rs"), Ok(()));
        let _ = std::fs::remove_dir_all(repo.parent().unwrap());
    }

    #[test]
    fn a_file_that_is_a_link_is_never_read_or_written_through() {
        let (repo, out) = folders("keep-link");
        std::os::unix::fs::symlink(out.join("secret"), repo.join("b.txt")).unwrap();
        std::os::unix::fs::symlink(repo.join("a.txt"), repo.join("c.txt")).unwrap();
        let r = repo.to_string_lossy();
        let why = no_link(&r, "b.txt").unwrap_err();
        assert!(why.contains("b.txt is a link") && why.contains("left as it is"), "{why}");
        assert!(no_link(&r, "c.txt").is_err(), "a link stays a link, even one inside the project");
        assert_eq!(std::fs::read_to_string(out.join("secret")).unwrap(), "s");
        let _ = std::fs::remove_dir_all(repo.parent().unwrap());
    }

    #[test]
    fn a_folder_linking_outside_the_project_is_never_written_through() {
        let (repo, out) = folders("keep-folder");
        std::os::unix::fs::symlink(&out, repo.join("away")).unwrap();
        std::os::unix::fs::symlink(repo.join("src"), repo.join("near")).unwrap();
        let r = repo.to_string_lossy();
        let why = no_link(&r, "away/secret").unwrap_err();
        assert!(why.contains("away is a link to a folder outside the project") && why.contains("away/secret was left"), "{why}");
        assert!(no_link(&r, "away/new.rs").is_err(), "not even a file not there yet");
        assert_eq!(no_link(&r, "near/x.rs"), Ok(()), "a folder linking inside the project is the project's own");
        std::fs::create_dir_all(repo.join(".git/hooks")).unwrap();
        std::os::unix::fs::symlink(repo.join(".git/hooks"), repo.join("hooks")).unwrap();
        let why = no_link(&r, "hooks/pre-commit").unwrap_err();
        assert!(why.contains("hooks is a link into the project's .git folder"), "{why}");
        let _ = std::fs::remove_dir_all(repo.parent().unwrap());
    }

    #[test]
    fn a_link_swapped_in_after_the_look_is_refused_when_opened() {
        let (repo, out) = folders("keep-open");
        std::os::unix::fs::symlink(out.join("secret"), repo.join("b.txt")).unwrap();
        assert!(read_own(&repo.join("b.txt")).is_err());
        assert!(write_own(&repo.join("b.txt"), b"x").is_err());
        assert_eq!(std::fs::read_to_string(out.join("secret")).unwrap(), "s", "the link's target is untouched");
        write_own(&repo.join("a.txt"), b"b").unwrap();
        assert_eq!(read_own(&repo.join("a.txt")).unwrap(), b"b");
        let _ = std::fs::remove_dir_all(repo.parent().unwrap());
    }

    fn git(dir: &std::path::Path, args: &[&str]) -> String {
        let out = std::process::Command::new("git").args(args).current_dir(dir).env("GIT_CONFIG_NOSYSTEM", "1").output().unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn commit(dir: &std::path::Path, file: &str, text: &str, message: &str) -> String {
        std::fs::write(dir.join(file), text).unwrap();
        git(dir, &["add", file]);
        git(dir, &["-c", "commit.gpgsign=false", "commit", "-q", "-m", message]);
        git(dir, &["rev-parse", "HEAD"])
    }

    #[test]
    fn an_edited_file_that_is_a_link_makes_the_landing_wait_and_its_target_is_left_alone() {
        let (repo, out) = folders("keep-land");
        git(&repo, &["init", "-q", "-b", "main"]);
        git(&repo, &["config", "user.name", "Tester"]);
        git(&repo, &["config", "user.email", "tester@example.com"]);
        let main = commit(&repo, "a.txt", "one\ntwo\n", "start");
        git(&repo, &["checkout", "-q", "-b", "item"]);
        let squash = commit(&repo, "a.txt", "one\ntwo\nthree\n", "the item's change");
        git(&repo, &["checkout", "-q", "main"]);
        // The edit there: a.txt made a link to a file outside the project.
        std::fs::remove_file(repo.join("a.txt")).unwrap();
        std::os::unix::fs::symlink(out.join("secret"), repo.join("a.txt")).unwrap();
        let why = fast_forward_keeping_edits(&repo.to_string_lossy(), &main, &squash).unwrap_err();
        assert!(why.contains("a.txt is a link in the main checkout") && why.contains("left as it is"), "{why}");
        assert_eq!(git(&repo, &["rev-parse", "main"]), main, "the landing waits: the branch didn't move");
        assert_eq!(std::fs::read_to_string(out.join("secret")).unwrap(), "s", "the link's target is untouched");
        assert!(std::fs::symlink_metadata(repo.join("a.txt")).unwrap().file_type().is_symlink(), "the link stays as it was");
        let _ = std::fs::remove_dir_all(repo.parent().unwrap());
    }
}
