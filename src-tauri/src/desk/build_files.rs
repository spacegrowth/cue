//! A Desk's build files (#1426): what Cue clears so builds don't fill the disk (desk/hub/landing/disk.rs). Two lists,
//! kept in Cue's settings as `project.build` (Desk -> { clear, trim }), never in the project:
//!
//! - `clear`: build output in a finished item's copy, cleared as it lands (`target`, `node_modules`, …).
//! - `trim`: shared caches, trimmed only when nothing is building (`target` in the project's own folder, …).
//!
//! An entry is a path in the copy (`clear`) or the project's folder (`trim`), or a full path (`/…`, `~/…`); `{repo}`
//! is the project's folder and `{copy}` the finished item's copy's folder name; a last `/*` takes each folder in it
//! on its own. Not set, both are suggested from the project's files (`suggest`): only folders git ignores there.
//! You change them in the Desk's settings, Disk space.

use serde_json::{json, Value};
use std::path::Path;

/// A Desk's two lists.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct BuildFiles {
    pub clear: Vec<String>,
    pub trim: Vec<String>,
}

/// The most entries in a list, and the longest entry.
const MOST: usize = 30;
const LONGEST: usize = 300;

/// What each kind of project builds, by the file that says it's one: (that file, its folders to clear in a copy, its
/// shared caches to trim). Each is suggested only where git ignores it.
const KINDS: &[(&str, &[&str], &[&str])] = &[
    ("Cargo.toml", &["target"], &["target"]),
    ("package.json", &["node_modules", "dist", ".next", ".turbo", ".parcel-cache", ".svelte-kit", ".nuxt"], &[".next", ".turbo", ".parcel-cache"]),
    ("pom.xml", &["target"], &["target"]),
    ("build.gradle", &["build", ".gradle"], &["build", ".gradle"]),
    ("build.gradle.kts", &["build", ".gradle"], &["build", ".gradle"]),
    ("Package.swift", &[".build"], &[".build"]),
    ("CMakeLists.txt", &["build"], &["build"]),
    ("pyproject.toml", &[".venv", ".tox", "build", "dist"], &[".tox"]),
    ("go.mod", &[], &[]),
];

/// An entry as given: trimmed, no last slash (but `/*`); none that climbs out (`..`), none empty or too long.
pub fn clean_entry(e: &str) -> Result<String, String> {
    let e = e.trim();
    let e = if e.len() > 1 && !e.ends_with("/*") { e.trim_end_matches('/') } else { e };
    if e.is_empty() {
        return Err("an entry can't be empty".into());
    }
    if e.len() > LONGEST || e.chars().any(|c| c.is_control()) {
        return Err(format!("{e} can't be used"));
    }
    if e.split('/').any(|p| p == "..") {
        return Err(format!("{e} climbs out of its folder (..)"));
    }
    let bare = e.trim_end_matches("/*");
    if matches!(bare, "" | "/" | "~" | "." | "{repo}" | "*") || bare.ends_with("/.git") || bare == ".git" {
        return Err(format!("{e} is a whole folder, not build files in it"));
    }
    Ok(e.to_string())
}

fn list_in(v: &Value) -> Result<Vec<String>, String> {
    let a = v.as_array().ok_or("a list of build folders is a list of paths")?;
    if a.len() > MOST {
        return Err(format!("at most {MOST} build folders"));
    }
    let mut out: Vec<String> = Vec::new();
    for e in a {
        let e = clean_entry(e.as_str().ok_or("a build folder is a path")?)?;
        if !out.contains(&e) {
            out.push(e);
        }
    }
    Ok(out)
}

/// The whole `project.build` setting as it may be saved.
pub fn checked(value: &Value) -> Result<Value, String> {
    let map = value.as_object().ok_or("build files are Desk: { clear, trim }")?;
    let mut out = serde_json::Map::new();
    for (desk, v) in map {
        let o = v.as_object().ok_or("build files are Desk: { clear, trim }")?;
        let clear = list_in(o.get("clear").unwrap_or(&json!([])))?;
        let trim = list_in(o.get("trim").unwrap_or(&json!([])))?;
        out.insert(desk.clone(), json!({ "clear": clear, "trim": trim }));
    }
    Ok(Value::Object(out))
}

/// Desk `desk`'s lists in config `c`, when you set them.
pub fn of_in(c: &Value, desk: &str) -> Option<BuildFiles> {
    let v = c.pointer("/project/build")?.get(desk)?;
    Some(BuildFiles { clear: list_in(v.get("clear")?).ok()?, trim: list_in(v.get("trim")?).ok()? })
}

/// Desk `desk`'s lists as saved, if you set them.
pub fn of(desk: &str) -> Option<BuildFiles> {
    of_in(&crate::config::load(), desk)
}

/// Desk `desk`'s lists set to `b`, or back to the suggested ones (None).
pub fn set(desk: &str, b: Option<&BuildFiles>) -> Result<(), String> {
    crate::config::update("project.build", |c| {
        let mut map = c.pointer("/project/build").cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
        let m = map.as_object_mut()?;
        match b {
            Some(b) => _ = m.insert(desk.to_string(), json!({ "clear": b.clear, "trim": b.trim })),
            None => _ = m.remove(desk),
        }
        Some(map)
    })
    .map(|_| ())
}

/// Whether git ignores folder `rel` in checkout `top` (a folder git would keep isn't build output): asked of a file in
/// it, as a pattern for folders only (`node_modules/`) doesn't match a path that isn't there yet.
pub(crate) fn ignored(top: &Path, rel: &str) -> bool {
    let inside = format!("{rel}/x");
    matches!(crate::safe_git::run("", &top.to_string_lossy(), &[], &["check-ignore", "-q", "--no-index", &inside]), Ok((_, 0)))
}

/// Every folder name a kind of project builds into (`KINDS`): what Ask me before's "except what can be rebuilt" lets go
/// (desk/rebuildable.rs), where git ignores it.
pub fn build_names() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = KINDS.iter().flat_map(|(_, clear, trim)| clear.iter().chain(trim.iter()).copied()).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// The lists suggested for the project in checkout `top` (its main folder on this Mac): for each folder within two
/// levels holding a file that says what it builds (`KINDS`), not one inside another of the same kind (a workspace's
/// member builds into its root's), that kind's folders, where git ignores them.
pub fn suggest(top: &str) -> BuildFiles {
    let top = Path::new(top);
    let mut dirs = vec![String::new()];
    for e in std::fs::read_dir(top).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name == "node_modules" || name == "target" || !e.path().is_dir() {
            continue;
        }
        dirs.push(name.clone());
        for f in std::fs::read_dir(e.path()).into_iter().flatten().flatten() {
            let sub = f.file_name().to_string_lossy().to_string();
            if !sub.starts_with('.') && sub != "node_modules" && f.path().is_dir() {
                dirs.push(format!("{name}/{sub}"));
            }
        }
    }
    let mut b = BuildFiles::default();
    let mut kinds_at: Vec<(String, &str)> = Vec::new();
    for d in &dirs {
        for (file, clear, trim) in KINDS {
            if !top.join(d).join(file).is_file() {
                continue;
            }
            // Inside a folder of the same kind already: it builds into that one's.
            if kinds_at.iter().any(|(at, f)| f == file && (at.is_empty() || d.starts_with(&format!("{at}/")))) {
                continue;
            }
            kinds_at.push((d.clone(), file));
            let at = |f: &str| if d.is_empty() { f.to_string() } else { format!("{d}/{f}") };
            for f in clear.iter().map(|f| at(f)).filter(|f| ignored(top, f)) {
                if !b.clear.contains(&f) {
                    b.clear.push(f);
                }
            }
            for f in trim.iter().map(|f| at(f)).filter(|f| ignored(top, f)) {
                if !b.trim.contains(&f) {
                    b.trim.push(f);
                }
            }
        }
    }
    b
}

/// Desk `desk`'s lists now: yours, else suggested from its folder on this Mac `top` ("" when it has none here: none).
/// Reads Cue's settings and the project: never with the hub's store held.
pub fn now(desk: &str, top: &str) -> (BuildFiles, bool) {
    match of(desk) {
        Some(b) => (b, true),
        None if top.is_empty() => (BuildFiles::default(), false),
        None => (suggest(top), false),
    }
}

/// What the Desk's settings show: both lists, whether you set them, and what Cue suggests.
pub fn view(desk: &str, top: &str) -> Value {
    let (b, set) = now(desk, top);
    let s = if top.is_empty() { BuildFiles::default() } else { suggest(top) };
    json!({ "clear": b.clear, "trim": b.trim, "set": set, "suggested": { "clear": s.clear, "trim": s.trim } })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("cue-build-files-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        assert!(std::process::Command::new("git").arg("-C").arg(&d).args(["init", "-q"]).status().unwrap().success());
        for (f, text) in files {
            let p = d.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        d
    }

    #[test]
    fn a_node_project_is_suggested_its_ignored_build_folders_only() {
        let d = repo("node", &[("package.json", "{}"), (".gitignore", "node_modules/\n.next/\n")]);
        let b = suggest(&d.to_string_lossy());
        assert_eq!(b.clear, ["node_modules", ".next"], "dist isn't ignored here: it's kept");
        assert_eq!(b.trim, [".next"], "node_modules isn't a cache to trim: builds need it");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_rust_project_in_a_subfolder_is_suggested_its_target_once() {
        let d = repo("rust", &[("app/Cargo.toml", "[workspace]\n"), ("app/xtask/Cargo.toml", "[package]\n"), (".gitignore", "app/target\n")]);
        let b = suggest(&d.to_string_lossy());
        assert_eq!(b.clear, ["app/target"]);
        assert_eq!(b.trim, ["app/target"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn entries_are_checked() {
        assert_eq!(clean_entry(" target/ ").unwrap(), "target");
        assert_eq!(clean_entry("{repo}/.claude/worktrees/desk-targets/*").unwrap(), "{repo}/.claude/worktrees/desk-targets/*");
        for bad in ["", "/", "~", "{repo}", "../x", "a/../../b", ".git", "x/.git", "*"] {
            assert!(clean_entry(bad).is_err(), "{bad}");
        }
        let v = checked(&json!({ "d": { "clear": ["target", "target/"], "trim": [] } })).unwrap();
        assert_eq!(v["d"]["clear"], json!(["target"]), "kept once");
        assert!(checked(&json!({ "d": { "clear": ["../x"] } })).is_err());
    }
}
