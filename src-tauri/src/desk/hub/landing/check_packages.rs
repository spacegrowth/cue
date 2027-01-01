//! Installed packages in a check's copy (#2113). A check runs in a clean copy of the project (warm_check.rs), and git
//! ignores installed packages (a web project's `node_modules`, a Python `.venv`), so the copy had none and a web
//! project's tests failed every time. Before the steps run, each project in the repository (its top, and any folder
//! with its own package.json, pyproject.toml or requirements.txt) gets its own copy of the packages installed in the
//! project folder: a clone (copy-on-write where the disk can), so nothing a check does changes or deletes the
//! originals. Only when they fit the work checked: work that changes its package or lock file gets none of the old
//! ones, and a check that fails without them says which, why, and what to add. A folder the check copy already links
//! (Cue's own check links its packages, tree_files.rs `link_shared`) is left as it is; projects with neither (Rust,
//! Go, Swift) are untouched.

use crate::desk::hub::landing::git::git;
use crate::desk::lands::StepFailed;
use std::path::{Path, PathBuf};

/// The most projects in one repository whose packages a check brings.
const MOST: usize = 64;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Node,
    Python,
}

impl Kind {
    fn folder(self) -> &'static str {
        match self {
            Kind::Node => "node_modules",
            Kind::Python => ".venv",
        }
    }

    /// The files that say which packages a project of this kind holds, in folder `dir` (lock files are looked for in
    /// the folders above too: a workspace's lock is at its top).
    fn files(self) -> &'static [&'static str] {
        match self {
            Kind::Node => &["package.json"],
            Kind::Python => &["pyproject.toml", "requirements.txt", "uv.lock", "poetry.lock", "Pipfile.lock"],
        }
    }
}

/// A web project's lock files, in the order they say which tool installs.
const NODE_LOCKS: [&str; 6] = ["pnpm-lock.yaml", "yarn.lock", "bun.lock", "bun.lockb", "package-lock.json", "npm-shrinkwrap.json"];

/// The command that installs a web project's packages as its lock file has them, given which files `has` its folder.
pub(crate) fn node_install(has: &dyn Fn(&str) -> bool) -> &'static str {
    if has("pnpm-lock.yaml") {
        "pnpm install --frozen-lockfile"
    } else if has("yarn.lock") {
        "yarn install --frozen-lockfile"
    } else if has("bun.lock") || has("bun.lockb") {
        "bun install --frozen-lockfile"
    } else if has("package-lock.json") || has("npm-shrinkwrap.json") {
        "npm ci"
    } else {
        "npm install"
    }
}

fn python_install(has: &dyn Fn(&str) -> bool) -> &'static str {
    if has("uv.lock") {
        "uv sync"
    } else if has("poetry.lock") {
        "poetry install"
    } else if has("requirements.txt") {
        "python3 -m venv .venv && .venv/bin/pip install -r requirements.txt"
    } else {
        "python3 -m venv .venv && .venv/bin/pip install -e ."
    }
}

/// What a check is missing, said when it fails and the check didn't install them itself.
struct Missing {
    at: PathBuf,
    says: String,
}

/// What `bring` did for one check: what's missing, and what each package folder should hold (kept as its stamp once
/// the check passes, so the next check reuses what its own install step put there).
pub(crate) struct Brought {
    missing: Vec<Missing>,
    wants: Vec<(PathBuf, PathBuf, String)>,
}

/// `dir/name`, or `name` at the top.
fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() { name.to_string() } else { format!("{dir}/{name}") }
}

/// Each project in `commit` of `repo` that may have packages: its folder ("" the top) and kind.
fn projects(repo: &str, commit: &str) -> Vec<(String, Kind)> {
    let listed = git("", repo, &[], &["ls-tree", "-r", "--name-only", commit]).unwrap_or_default();
    let mut out: Vec<(String, Kind)> = vec![];
    for path in listed.lines().filter(|p| !p.starts_with('"')) {
        let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
        if dir.split('/').any(|c| c == "node_modules" || c == ".venv") {
            continue;
        }
        let kind = match name {
            "package.json" => Kind::Node,
            "pyproject.toml" | "requirements.txt" => Kind::Python,
            _ => continue,
        };
        if !out.iter().any(|(d, k)| d == dir && *k == kind) {
            out.push((dir.to_string(), kind));
        }
    }
    out.truncate(MOST);
    out
}

/// What project `dir` of `kind` holds, as `read` reads its files (relative to the repository's top): its own files'
/// words (a package.json's dependency lists only), and a web project's nearest lock file. With the names of the
/// files it read, and whether it lists any package at all.
fn stamp(read: &dyn Fn(&str) -> Option<String>, dir: &str, kind: Kind) -> (String, Vec<(String, String)>, bool) {
    let mut parts: Vec<(String, String)> = vec![];
    let mut any = kind == Kind::Python;
    for f in kind.files() {
        let Some(text) = read(&join(dir, f)) else { continue };
        let text = if *f == "package.json" {
            let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
            let lists = ["dependencies", "devDependencies", "optionalDependencies", "peerDependencies", "workspaces", "overrides", "resolutions"];
            any = lists.iter().take(3).any(|k| v[k].as_object().is_some_and(|o| !o.is_empty()));
            lists.iter().map(|k| v[k].to_string()).collect::<Vec<_>>().join("\n")
        } else {
            text
        };
        parts.push((join(dir, f), text));
    }
    if kind == Kind::Node {
        let mut up = Some(dir);
        while let Some(d) = up {
            if let Some(found) = NODE_LOCKS.iter().find_map(|l| read(&join(d, l)).map(|t| (join(d, l), t))) {
                parts.push(found);
                break;
            }
            up = if d.is_empty() { None } else { Some(d.rsplit_once('/').map_or("", |(p, _)| p)) };
        }
    }
    let all = parts.iter().map(|(n, t)| format!("{n}\n{t}")).collect::<Vec<_>>().join("\n\0");
    (format!("{:016x}", fnv(&all)), parts, any)
}

fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// `from` cloned to `at` (which isn't there): copy-on-write where the disk can, so the clone costs next to nothing and
/// a change to it never reaches `from`; links inside copied as links.
fn clone_dir(from: &Path, at: &Path) -> Result<(), String> {
    let tries: &[&[&str]] = if cfg!(target_os = "macos") { &[&["-cR"], &["-R"]] } else { &[&["-R", "--reflink=auto"], &["-R"]] };
    let mut said = String::new();
    for flags in tries {
        let o = std::process::Command::new("cp").args(*flags).arg(from).arg(at).output().map_err(|e| e.to_string())?;
        if o.status.success() {
            return Ok(());
        }
        said = String::from_utf8_lossy(&o.stderr).trim().to_string();
        let _ = std::fs::remove_dir_all(at);
    }
    Err(said)
}

/// A Python environment cloned from `from` to `at`, made its own: the commands pip installed name their Python by
/// its full path (`#!<from>/bin/python`), which would run the project folder's environment (and install into it).
fn own_venv(from: &Path, at: &Path) {
    let to = at.to_string_lossy().to_string();
    let mut names: Vec<String> = vec![from.to_string_lossy().to_string()];
    if let Ok(c) = std::fs::canonicalize(from) {
        names.insert(0, c.to_string_lossy().to_string());
    }
    for e in std::fs::read_dir(at.join("bin")).into_iter().flatten().flatten() {
        let p = e.path();
        let small = std::fs::symlink_metadata(&p).is_ok_and(|m| m.is_file() && m.len() < 1_000_000);
        let Some(text) = small.then(|| std::fs::read_to_string(&p).ok()).flatten() else { continue };
        let Some(was) = names.iter().find(|n| text.contains(n.as_str())) else { continue };
        let _ = std::fs::write(&p, text.replace(was.as_str(), &to));
    }
}

/// The installed packages of each project in `commit` of `repo` put in check copy `copy`, where they fit the work
/// checked; what's missing kept to say if the check fails. Stamps of what each package folder holds are kept beside
/// the copy (`<copy>.packages`), never in it.
pub(crate) fn bring(repo: &str, copy: &Path, commit: &str) -> Brought {
    let stamps = copy.with_extension("packages");
    let _ = std::fs::create_dir_all(&stamps);
    let mut b = Brought { missing: vec![], wants: vec![] };
    let at_commit = |p: &str| git("", repo, &[], &["show", &format!("{commit}:{p}")]);
    let on_disk = |p: &str| std::fs::read_to_string(Path::new(repo).join(p)).ok();
    for (dir, kind) in projects(repo, commit) {
        let rel = join(&dir, kind.folder());
        let (at, from) = (copy.join(&rel), Path::new(repo).join(&rel));
        if std::fs::symlink_metadata(&at).is_ok_and(|m| m.file_type().is_symlink()) {
            continue;
        }
        let (want, files, any) = stamp(&at_commit, &dir, kind);
        let stamp_file = stamps.join(format!("{:016x}", fnv(&rel)));
        // Its own files, and a web project's nearest lock file wherever it is.
        let has = |f: &str| files.iter().any(|(n, _)| n.rsplit('/').next() == Some(f));
        let install = if kind == Kind::Node { node_install(&has) } else { python_install(&has) };
        let cmd = if dir.is_empty() { install.to_string() } else { format!("cd {dir} && {install}") };
        let who = if dir.is_empty() { "this project".to_string() } else { dir.clone() };
        let disk = from.is_dir().then(|| stamp(&on_disk, &dir, kind));
        // The project folder's fit this work: a fresh clone each check, so what one check did to them never reaches
        // the next.
        if disk.as_ref().is_some_and(|(have, _, _)| *have == want) {
            if at.exists() {
                let _ = std::fs::remove_dir_all(&at);
            }
            let _ = std::fs::remove_file(&stamp_file);
            match clone_dir(&from, &at) {
                Ok(()) if kind == Kind::Python => own_venv(&from, &at),
                Ok(()) => {}
                Err(e) => eprintln!("cue: desk: couldn't copy {} into a check: {e}", from.display()),
            }
            continue;
        }
        // Else what an earlier check's own install step put there, kept while it's for the same package files.
        b.wants.push((at.clone(), stamp_file.clone(), want.clone()));
        if at.is_dir() && std::fs::read_to_string(&stamp_file).is_ok_and(|s| s == want) {
            continue;
        }
        // What's there isn't what this work needs (or nothing says what it is): it goes, as a check's own.
        if at.exists() {
            let _ = std::fs::remove_dir_all(&at);
        }
        let _ = std::fs::remove_file(&stamp_file);
        if let Some((_, disk_files, _)) = disk {
            let changed: Vec<String> = files.iter().filter(|(n, t)| !disk_files.iter().any(|(m, u)| m == n && u == t)).map(|(n, _)| n.rsplit('/').next().unwrap_or(n).to_string()).collect();
            let changed = if changed.is_empty() { "its package files".to_string() } else { changed.join(" and ") };
            b.missing.push(Missing { at, says: format!("Packages not found for {who}: this work changes {changed}, so the packages installed in the project folder aren't its own. Add \"{cmd}\" as the first step of the Desk's check.") });
        } else if kind == Kind::Node && any {
            b.missing.push(Missing { at, says: format!("Packages not found for {who}: they aren't installed in the project folder. Run \"{cmd}\" there, or add \"{cmd}\" as the first step of the Desk's check.") });
        }
    }
    b
}

impl Brought {
    /// The check's outcome `ran`: passed, what each package folder holds is kept for the next check; failed, with
    /// the packages it still lacks named first, in plain words.
    pub(crate) fn after(self, ran: Result<(), StepFailed>) -> Result<(), StepFailed> {
        match ran {
            Ok(()) => {
                for (at, stamp_file, want) in &self.wants {
                    if std::fs::symlink_metadata(at).is_ok_and(|m| m.is_dir()) {
                        let _ = std::fs::write(stamp_file, want);
                    }
                }
                Ok(())
            }
            Err(mut e) => {
                let says: Vec<&str> = self.missing.iter().filter(|m| !m.at.exists()).map(|m| m.says.as_str()).collect();
                if !says.is_empty() {
                    e.said = format!("{}\n{}", says.join("\n"), e.said);
                }
                Err(e)
            }
        }
    }
}

#[cfg(test)]
#[path = "check_packages_tests.rs"]
mod tests;
