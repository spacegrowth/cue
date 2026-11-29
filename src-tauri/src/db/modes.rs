//! Cue's data folder is yours alone: the folder and the folders in it are 0700, and what Cue keeps there that says
//! what you and your agents did (cue.db and its -wal/-shm, approvals.log and the other logs, uploaded images, the
//! usage files) is 0600. New ones are made so (`private_dir`, `private_file`, `write_private`); ones an older Cue
//! made readable by everyone on the Mac are tightened once each time the database opens (`tighten_modes`).

use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::Path;

/// A folder of Cue's: only you may list or enter it.
pub const DIR_MODE: u32 = 0o700;
/// A file of Cue's: only you may read or write it.
pub const FILE_MODE: u32 = 0o600;

/// `dir`, and any folder above it that isn't there yet, made 0700. One already there keeps its mode.
pub fn private_dir(dir: &Path) -> std::io::Result<()> {
    std::fs::DirBuilder::new().recursive(true).mode(DIR_MODE).create(dir)
}

/// Options for opening a file that, when they make it, make it 0600 (a file already there keeps its mode).
pub fn private_file() -> std::fs::OpenOptions {
    let mut o = std::fs::OpenOptions::new();
    o.mode(FILE_MODE);
    o
}

/// `bytes` written to `path`, as `fs::write` does, but a file it makes is 0600.
pub fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    private_file().write(true).create(true).truncate(true).open(path)?.write_all(bytes)
}

/// Cue's data folder made 0700, and Cue's own files in it 0600 (uploads/ all through): what an older Cue left
/// open to everyone on the Mac, closed. Anything else there, and links, are left alone.
/// So is ~/Library/Logs/Cue, where locks.log and the stall samples go when CUE_HOME isn't set (as
/// `locking::report::path` has it): the folder 0700, every file in it 0600, links left alone.
pub fn tighten_modes() {
    tighten_in(&crate::server::cue_dir());
    if std::env::var_os("CUE_HOME").is_none() && !cfg!(test) {
        let home = std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default());
        tighten_logs(&home.join("Library/Logs/Cue"));
    }
}

/// A folder only Cue writes to (its logs): it and what is directly in it tightened; links not followed.
fn tighten_logs(dir: &Path) {
    let Ok(meta) = std::fs::symlink_metadata(dir) else { return };
    if meta.is_dir() {
        tighten_tree(dir, &meta, 1);
    }
}

fn tighten_in(dir: &Path) {
    let Ok(meta) = std::fs::metadata(dir) else { return };
    if !meta.is_dir() {
        return;
    }
    tighten(dir, &meta);
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let Ok(meta) = std::fs::symlink_metadata(e.path()) else { continue };
        let name = e.file_name().to_string_lossy().into_owned();
        if meta.is_dir() && name == "uploads" {
            tighten_tree(&e.path(), &meta, 8);
        } else if meta.is_file() && kept_private(&name) {
            tighten(&e.path(), &meta);
        }
    }
}

/// A file in Cue's folder that is Cue's own record: the database (and its sides, and copies set aside), the logs
/// (and their older halves, approvals.log.1), and the usage Cue keeps between starts.
fn kept_private(name: &str) -> bool {
    name.starts_with("cue.db") || name.ends_with(".log") || name.contains(".log.") || matches!(name, "rates.json" | "windows.json" | "windows.json.tmp")
}

/// `dir` and everything under it, `depth` folders down at most; links not followed.
fn tighten_tree(dir: &Path, meta: &std::fs::Metadata, depth: u32) {
    tighten(dir, meta);
    if depth == 0 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let Ok(meta) = std::fs::symlink_metadata(e.path()) else { continue };
        if meta.is_dir() {
            tighten_tree(&e.path(), &meta, depth - 1);
        } else if meta.is_file() {
            tighten(&e.path(), &meta);
        }
    }
}

/// `path` with every permission for anyone but you taken away (a folder 0755 becomes 0700, a file 0644 0600).
fn tighten(path: &Path, meta: &std::fs::Metadata) {
    let mode = meta.permissions().mode() & 0o7777;
    let tight = mode & 0o700;
    if tight != mode {
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(tight));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mode(p: &Path) -> u32 {
        std::fs::symlink_metadata(p).unwrap().permissions().mode() & 0o777
    }

    /// New folders and files are yours alone, whatever the umask leaves.
    #[test]
    fn what_cue_makes_is_yours_alone() {
        let dir = std::env::temp_dir().join(format!("cue-modes-new-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        private_dir(&dir.join("a/b")).unwrap();
        assert_eq!(mode(&dir), 0o700);
        assert_eq!(mode(&dir.join("a/b")), 0o700);
        write_private(&dir.join("f"), b"x").unwrap();
        assert_eq!(mode(&dir.join("f")), 0o600);
        private_file().append(true).create(true).open(dir.join("g")).unwrap();
        assert_eq!(mode(&dir.join("g")), 0o600);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// An older Cue's open folder and files are closed; what isn't Cue's record, and links, are left as they are.
    #[test]
    fn an_older_cues_open_files_are_closed() {
        let dir = std::env::temp_dir().join(format!("cue-modes-old-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("uploads/kept")).unwrap();
        let open = |p: &Path, m: u32| std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).unwrap();
        for f in ["cue.db", "cue.db-wal", "cue.db-shm", "approvals.log", "approvals.log.1", "rates.json", "config.json", "uploads/a.png", "uploads/kept/b.png"] {
            std::fs::write(dir.join(f), "x").unwrap();
            open(&dir.join(f), 0o644);
        }
        let outside = dir.join("config.json");
        std::os::unix::fs::symlink(&outside, dir.join("other.log")).unwrap();
        for d in ["", "uploads", "uploads/kept"] {
            open(&dir.join(d), 0o755);
        }
        tighten_in(&dir);
        for d in ["", "uploads", "uploads/kept"] {
            assert_eq!(mode(&dir.join(d)), 0o700, "{d}");
        }
        for f in ["cue.db", "cue.db-wal", "cue.db-shm", "approvals.log", "approvals.log.1", "rates.json", "uploads/a.png", "uploads/kept/b.png"] {
            assert_eq!(mode(&dir.join(f)), 0o600, "{f}");
        }
        assert_eq!(mode(&outside), 0o644, "not Cue's record, nor reached through a link");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The logs folder: it and its files closed, a link in it left alone, and a folder that's a link not followed.
    #[test]
    fn the_logs_folder_is_closed() {
        let dir = std::env::temp_dir().join(format!("cue-modes-logs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let logs = dir.join("Logs/Cue");
        std::fs::create_dir_all(&logs).unwrap();
        let open = |p: &Path, m: u32| std::fs::set_permissions(p, std::fs::Permissions::from_mode(m)).unwrap();
        let outside = dir.join("elsewhere.txt");
        std::fs::write(&outside, "x").unwrap();
        open(&outside, 0o644);
        for f in ["locks.log", "locks.log.1", "stall-5.sample.txt"] {
            std::fs::write(logs.join(f), "x").unwrap();
            open(&logs.join(f), 0o644);
        }
        std::os::unix::fs::symlink(&outside, logs.join("linked.txt")).unwrap();
        open(&logs, 0o755);
        tighten_logs(&logs);
        assert_eq!(mode(&logs), 0o700);
        for f in ["locks.log", "locks.log.1", "stall-5.sample.txt"] {
            assert_eq!(mode(&logs.join(f)), 0o600, "{f}");
        }
        assert_eq!(mode(&outside), 0o644, "a link's target is left alone");
        let other = dir.join("Other");
        std::fs::create_dir_all(&other).unwrap();
        open(&other, 0o755);
        std::os::unix::fs::symlink(&other, dir.join("Linked")).unwrap();
        tighten_logs(&dir.join("Linked"));
        assert_eq!(mode(&other), 0o755, "a folder reached through a link isn't followed");
        std::fs::remove_dir_all(&dir).ok();
    }
}
