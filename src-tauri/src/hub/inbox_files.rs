//! The files a message to your Inbox comes with (its `ATTACH:` lines, hub/inbox.rs): each copied into Cue's own
//! folder for that message (db `inbox_files_dir`), so a picture or chart a loop made is still there after its run's
//! folder is cleaned up or gone. One Cue can't read (not there, a folder, too big, on another machine) is kept as
//! "missing", so the message still says it was meant to come with it.

use crate::db::InboxFile;
use std::path::{Path, PathBuf};

/// The largest file copied, in bytes.
const FILE_MAX: u64 = 25 * 1024 * 1024;

/// Each of `paths` (as its `ATTACH:` line named it: absolute, `~/…`, or relative to the session's folder `cwd`)
/// copied into `dir`, in order. `local`: the session runs on this Mac; one on another machine has its files there,
/// and none is looked up here (its paths would mean nothing on this Mac).
pub(super) fn copy_files(paths: &[String], cwd: &str, local: bool, dir: &Path) -> Vec<InboxFile> {
    paths.iter().enumerate().map(|(n, p)| copy_one(n, p, cwd, local, dir)).collect()
}

fn copy_one(n: usize, path: &str, cwd: &str, local: bool, dir: &Path) -> InboxFile {
    let name = Path::new(path).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_else(|| path.to_string());
    let missing = || InboxFile { name: name.clone(), path: String::new(), kind: "missing".into(), size: 0 };
    let Some(from) = local.then(|| resolve(path, cwd)).flatten() else { return missing() };
    let Ok(meta) = std::fs::metadata(&from) else { return missing() };
    if !meta.is_file() || meta.len() > FILE_MAX {
        return missing();
    }
    let to = dir.join(format!("{n}-{}", safe_name(&name)));
    if std::fs::create_dir_all(dir).is_err() || std::fs::copy(&from, &to).is_err() {
        return missing();
    }
    InboxFile { kind: kind_of(&name).into(), path: to.to_string_lossy().into(), size: meta.len(), name }
}

/// `path` as a full path: `~/` from your home folder, a relative one from `cwd` (None when `cwd` isn't a full path).
fn resolve(path: &str, cwd: &str) -> Option<PathBuf> {
    if let Some(rest) = path.strip_prefix("~/") {
        return std::env::var_os("HOME").map(|h| PathBuf::from(h).join(rest));
    }
    let p = Path::new(path);
    if p.is_absolute() {
        Some(p.to_path_buf())
    } else {
        cwd.starts_with('/').then(|| Path::new(cwd).join(p))
    }
}

/// A file name safe to keep: letters, digits, dot, dash and underscore; the rest dashes; 80 characters at most.
fn safe_name(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '-' }).collect();
    let s = s.trim_start_matches('.');
    let keep = s.len().saturating_sub(80);
    if s.is_empty() { "file".into() } else { s[keep..].to_string() }
}

/// How the Inbox shows a file named `name`: "image", "svg" (both inline), "html" (opens in the browser) or "file".
fn kind_of(name: &str) -> &'static str {
    let ext = Path::new(name).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" => "image",
        "svg" => "svg",
        "html" | "htm" => "html",
        _ => "file",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_made_safe_and_kinds_go_by_extension() {
        assert_eq!(safe_name("my chart (1).PNG"), "my-chart--1-.PNG");
        assert_eq!(safe_name("..hidden"), "hidden");
        assert_eq!(safe_name(&format!("{}.svg", "a".repeat(100))).len(), 80);
        assert_eq!(["a.PNG", "b.svg", "c.html", "d.csv", "e"].map(kind_of), ["image", "svg", "html", "file", "file"]);
        assert_eq!(resolve("out/x.png", "/w"), Some(PathBuf::from("/w/out/x.png")));
        assert_eq!(resolve("x.png", ""), None);
    }

    #[test]
    fn a_session_on_another_machine_has_its_files_looked_up_nowhere() {
        let dir = std::env::temp_dir().join(format!("cue-inbox-files-{}", std::process::id()));
        let got = copy_files(&["/etc/hosts".into()], "/", false, &dir);
        assert_eq!((got[0].kind.as_str(), got[0].path.as_str(), got[0].name.as_str()), ("missing", "", "hosts"));
        assert!(!dir.exists());
    }
}
