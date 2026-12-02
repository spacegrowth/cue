//! A Desk item's holder makes a folder or a branch in its own copy without a prompt (#1224). Cue knows the copy
//! (hub/guard.rs); this reads the command, as strictly as the scratch folder's check (scratch.rs) reads one.
//!
//! What counts, each part of the command read alone (parts joined by `&&`, `;` or a new line; a `;` after a `cd`
//! asks, as there):
//! - `mkdir` (only `-p`, `-v`) of folders in the copy or the session's scratch folder, none reached through a link;
//! - `git branch <name> [<start>]` run in the copy: a new branch, made beside the one the copy is on, which it stays
//!   on (switching to it, `git switch -c`, is still stopped by Cue: what lands is the copy's own branch);
//! - `cd` into the copy or the scratch folder.
//!
//! Nothing else: no option before git's verb, no redirect, no pipe, no setting before a command, nothing this doesn't
//! read word for word (`$`, `~`, `..`, a wildcard). Deletes and pushes never count, so they still ask.

use super::{clean, in_scratch_dir, no_links, only_flags, parts_of, resolve, tmp_roots, tokens, Tok};

/// Whether `command`, run in folder `cwd` by session `sid`, only makes folders in `copies` (each a folder, with none
/// of `not_in` in it counting) or the session's scratch folder, or a branch in one of `copies`.
pub(crate) fn only_makes_in_copy(command: &str, cwd: &str, sid: &str, copies: &[String], not_in: &[String]) -> bool {
    let roots = tmp_roots();
    let copies: Vec<String> = copies.iter().filter(|c| c.starts_with('/') && !super::has_parent_step(c)).map(|c| clean(c)).filter(|c| c != "/").collect();
    let not_in: Vec<String> = not_in.iter().map(|c| clean(c)).collect();
    if copies.is_empty() || !cwd.starts_with('/') || super::has_parent_step(cwd) {
        return false;
    }
    let under = |p: &str, d: &str| p == d || p.starts_with(&format!("{d}/"));
    let in_copy = |p: &str| !not_in.iter().any(|n| under(p, n)) && copies.iter().any(|c| under(p, c) && no_links(p, std::slice::from_ref(c)));
    let in_scratch = |p: &str| !sid.is_empty() && !sid.contains('/') && in_scratch_dir(p, sid, &roots) && no_links(p, &roots);
    let Some(tokens) = tokens(command) else { return false };
    let start = clean(cwd);
    let mut here = start.clone();
    let mut any = false;
    let parts = parts_of(tokens);
    for (i, (seg, op)) in parts.iter().enumerate() {
        let mut words = vec![];
        for t in seg {
            match t {
                Tok::Word(w) => words.push(w.as_str()),
                _ => return false,
            }
        }
        if words.is_empty() {
            if !op.is_empty() && op != "\n" && op != ";" {
                return false;
            }
        } else {
            let (&cmd, args) = words.split_first().unwrap();
            let Some(to) = one_command(cmd, args, &here, &in_copy, &in_scratch) else { return false };
            here = to;
            any = true;
        }
        match op.as_str() {
            "&&" | "" => {}
            ";" | "\n" => {
                if here != start && parts[i + 1..].iter().any(|(s, _)| !s.is_empty()) {
                    return false;
                }
            }
            _ => return false,
        }
    }
    any
}

/// One command of the line, run in `here`: the folder it leaves the line in, or `None` when it isn't one that counts.
fn one_command(cmd: &str, args: &[&str], here: &str, in_copy: &dyn Fn(&str) -> bool, in_scratch: &dyn Fn(&str) -> bool) -> Option<String> {
    match cmd {
        "cd" => {
            let [dir] = args else { return None };
            resolve(dir, Some(here)).filter(|d| in_copy(d) || in_scratch(d))
        }
        "mkdir" => {
            let dirs: Vec<&str> = args.iter().copied().filter(|a| !a.starts_with('-')).collect();
            let ok = only_flags(args, "pv") && !dirs.is_empty() && dirs.iter().all(|d| resolve(d, Some(here)).is_some_and(|p| in_copy(&p) || in_scratch(&p)));
            ok.then(|| here.to_string())
        }
        "git" => {
            let names_ok = matches!(args, ["branch", _] | ["branch", _, _]) && args[1..].iter().all(|a| !a.starts_with('-') && !a.is_empty());
            (names_ok && in_copy(here)).then(|| here.to_string())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::only_makes_in_copy;

    /// A copy made for the test, its path read through links (on a Mac the temp folder is under a link).
    fn copy() -> String {
        // A plain name: one with `(` in it isn't read word for word, so a command naming it would ask.
        let d = std::env::temp_dir().join(format!("cue-own-copy-{}", std::process::id()));
        std::fs::create_dir_all(d.join("src")).unwrap();
        std::fs::canonicalize(&d).unwrap().to_string_lossy().to_string()
    }

    #[test]
    fn folders_and_branches_in_the_copy_pass_and_nothing_else() {
        let c = copy();
        let ok = |cmd: &str, cwd: &str| only_makes_in_copy(cmd, cwd, "s1", std::slice::from_ref(&c), &[]);
        for cmd in ["mkdir -p src/new/deep", "mkdir docs", "git branch try-other", "git branch keep-this main", "mkdir -p a && git branch b"] {
            assert!(ok(cmd, &c), "passes: {cmd}");
        }
        assert!(ok(&format!("cd {c} && mkdir -p x && git branch y"), "/elsewhere"));
        assert!(ok(&format!("mkdir -p {c}/src/z"), "/elsewhere"), "an absolute folder in the copy, from anywhere");
        for cmd in [
            "mkdir /etc/x".to_string(),
            "mkdir ../x".to_string(),
            "mkdir ~/x".to_string(),
            "mkdir $HOME/x".to_string(),
            "mkdir -m 777 x".to_string(),
            "mkdir x && rm -rf src".to_string(),
            "mkdir x; git push origin main".to_string(),
            "git branch -D main".to_string(),
            "git branch -f main HEAD".to_string(),
            "git switch -c fix".to_string(),
            "git checkout -b fix".to_string(),
            "git -C /else branch x".to_string(),
            "git branch".to_string(),
            "mkdir x > out".to_string(),
            "mkdir x | cat".to_string(),
            "mkdir x &".to_string(),
            "mkdir x || true".to_string(),
            "PATH=/x mkdir y".to_string(),
            "mkdir x*".to_string(),
            "cd /tmp && mkdir x".to_string(),
            format!("cd {c}/src; mkdir x"),
        ] {
            assert!(!ok(&cmd, &c), "asks: {cmd}");
        }
        assert!(!ok("git branch x", "/elsewhere"), "a branch made outside the copy");
        assert!(!only_makes_in_copy("mkdir x", &c, "s1", &[], &[]), "no copy: nothing is its own");
        // A folder Cue keeps for other items' copies, in the copy, isn't its own.
        assert!(!only_makes_in_copy("mkdir -p .claude/worktrees/x", &c, "s1", std::slice::from_ref(&c), &[format!("{c}/.claude/worktrees")]));
        // Through a link out of the copy.
        std::os::unix::fs::symlink("/", format!("{c}/out")).ok();
        assert!(!ok("mkdir out/etc/x", &c), "through a link");
        let _ = std::fs::remove_dir_all(&c);
    }
}
