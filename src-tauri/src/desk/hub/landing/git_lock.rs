//! A git lock file left behind (#2055). git takes `index.lock` beside a folder's index while it changes it, and
//! removes it when done, or when it's stopped by a signal it can catch. A git killed outright (SIGKILL, a crash, the
//! Mac losing power) leaves it there, and from then on every git that would change the folder refuses: every landing
//! waited on it, saying only the end of git's own long message.
//!
//! So a landing that waits looks at its folder's lock: one that's empty, older than `MIN_AGE` and open in no process
//! (lsof) was left by a git that's gone. The item says so in a few words with Clear it, your one press, which looks
//! again and removes it; every landing waiting on it then carries on by itself on the tick. A lock that's new, has
//! anything in it or is open in a process is a git at work, and one that can't be checked (no lsof, lsof failing) is
//! never offered: both keep git's own words, and Cue never removes either.

use crate::desk::hub::landing::git::git;
use crate::desk::hub::prelude::*;
use crate::desk::DeskItem;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// What a landing waiting on a leftover lock says: the window shows Clear it with it.
pub(crate) const LEFT_WAIT: &str = "a git lock file was left behind";
/// Younger than this, a lock may be a git that's just begun: never taken as left behind.
const MIN_AGE: Duration = Duration::from_secs(120);
/// The longest lsof may take.
const LSOF_CAP: Duration = Duration::from_secs(5);

/// A lock left by a git that's gone: where it is, when it was made (ms), and which file it is (device, inode), so
/// Clear it removes that one and never a newer lock made in its place.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Left {
    pub(crate) path: PathBuf,
    pub(crate) at_ms: u64,
    id: (u64, u64),
}

/// The folder's index lock, as looked at now.
#[derive(Debug, PartialEq)]
pub(crate) enum Seen {
    /// None there.
    Free,
    /// Left by a git that's gone: safe to remove.
    Left(Left),
    /// New, with something in it, or open in a process: a git at work.
    InUse,
    /// There, and whether a git still uses it couldn't be told: why.
    Unchecked(String),
}

impl Hub {
    /// What item `id`'s landing waits on, said: `why` as it is, or, when its folder's lock was left by a git that's
    /// gone, LEFT_WAIT with that lock's path and when it was made (ms). Looked at each time the landing waits.
    pub(crate) fn lock_said(&self, id: &str, why: &str) -> (String, String, u64) {
        let repo = self.read(|st| st.desk.item(id).map(repo_of)).unwrap_or_default();
        match (!repo.is_empty()).then(|| seen(&repo)) {
            Some(Seen::Left(l)) => (LEFT_WAIT.to_string(), l.path.to_string_lossy().into_owned(), l.at_ms),
            _ => (why.to_string(), String::new(), 0),
        }
    }

    /// Your Clear it on item `id`: its folder's lock removed once looked at again (never one in use or that can't be
    /// checked: refused, saying why), and every item that waited on it told no more; their landings carry on on the
    /// tick. Nothing there any more (cleared from another item) is no error. The item as it is then.
    pub(crate) fn desk_clear_lock(&self, id: &str) -> Result<DeskItem, String> {
        let (repo, lock) = self.read(|st| st.desk.item(id).map(|i| (repo_of(i), i.finish.as_ref().map(|f| f.lock.clone()).unwrap_or_default()))).ok_or("no such item")?;
        let path = match lock.is_empty() {
            false => PathBuf::from(&lock),
            true => index_lock(&repo).ok_or("its folder has no git lock file to clear")?,
        };
        clear(&path)?;
        let shown = path.to_string_lossy().into_owned();
        let waiting: Vec<String> = self.read(|st| st.desk.items.iter().filter(|i| i.finish.as_ref().is_some_and(|f| f.lock == shown)).map(|i| i.id.clone()).collect());
        for w in &waiting {
            self.finish_set(w, |i| {
                if let Some(f) = i.finish.as_mut() {
                    (f.wait, f.lock, f.lock_at) = (String::new(), String::new(), 0);
                }
            });
        }
        self.item_shown(id).ok_or_else(|| "no such item".into())
    }
}

/// The folder item `it` lands in: its copy's repository, or where its finish says its work went.
fn repo_of(it: &DeskItem) -> String {
    it.tree.as_ref().map(|t| t.repo.clone()).or_else(|| it.finish.as_ref().map(|f| f.repo.clone())).unwrap_or_default()
}

/// The index lock of the folder `dir`: in its `.git` folder, or the one its `.git` file names (a linked copy's);
/// git asked only when neither is plain.
fn index_lock(dir: &str) -> Option<PathBuf> {
    let dot = Path::new(dir).join(".git");
    if dot.is_dir() {
        return Some(dot.join("index.lock"));
    }
    if let Some(named) = std::fs::read_to_string(&dot).ok().and_then(|s| s.trim().strip_prefix("gitdir:").map(|g| g.trim().to_string())) {
        return Some(Path::new(dir).join(named).join("index.lock"));
    }
    let git_dir = git("", dir, &[], &["rev-parse", "--absolute-git-dir"])?;
    let git_dir = git_dir.trim();
    (!git_dir.is_empty()).then(|| Path::new(git_dir).join("index.lock"))
}

/// Folder `dir`'s index lock, looked at.
pub(crate) fn seen(dir: &str) -> Seen {
    match index_lock(dir) {
        Some(path) => seen_at(&path),
        None => Seen::Free,
    }
}

/// The lock at `path`, looked at: its size and age first (cheap), then whether a process has it open.
pub(crate) fn seen_at(path: &Path) -> Seen {
    let Ok(meta) = std::fs::symlink_metadata(path) else { return Seen::Free };
    if !meta.is_file() || meta.len() > 0 {
        return Seen::InUse;
    }
    let Ok(made) = meta.modified() else { return Seen::Unchecked("its age can't be read".into()) };
    // A time ahead of now (a clock set back) is no age at all.
    if SystemTime::now().duration_since(made).unwrap_or_default() < MIN_AGE {
        return Seen::InUse;
    }
    match open_in_a_process(path) {
        Ok(true) => Seen::InUse,
        Ok(false) => {
            let at_ms = made.duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
            Seen::Left(Left { path: path.to_path_buf(), at_ms, id: (meta.dev(), meta.ino()) })
        }
        Err(why) => Seen::Unchecked(why),
    }
}

/// Whether any process has `path` open, as lsof says: it lists the processes that do and exits 0, or lists none and
/// exits 1 saying nothing. Anything else (no lsof, its own error, too slow) is an answer it couldn't give.
fn open_in_a_process(path: &Path) -> Result<bool, String> {
    let mut cmd = std::process::Command::new("/usr/sbin/lsof");
    cmd.args(["-F", "p", "--"]).arg(path);
    let out = crate::terminal::focus::capped(&mut cmd, LSOF_CAP).map_err(|e| format!("lsof couldn't run: {e}"))?;
    let (said, moaned) = (String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    match out.status.code() {
        Some(0) if said.lines().any(|l| l.starts_with('p')) => Ok(true),
        Some(1) if said.trim().is_empty() && moaned.trim().is_empty() => Ok(false),
        _ => Err(format!("lsof couldn't tell: {}", moaned.trim())),
    }
}

/// `left` removed, after looking again: still the same file, still empty and old, and still open in no process.
/// Ok(false) when it's gone already (cleared from another item); refused, in a sentence, when it's in use now.
pub(crate) fn clear(left: &Path) -> Result<bool, String> {
    match seen_at(left) {
        Seen::Free => Ok(false),
        Seen::InUse => Err("git is using that lock file now, so Cue left it alone".into()),
        Seen::Unchecked(why) => Err(format!("Cue couldn't check whether a git still uses that lock file ({why}), so it left it alone")),
        Seen::Left(now) => {
            let same = std::fs::symlink_metadata(left).is_ok_and(|m| (m.dev(), m.ino()) == now.id && m.len() == 0);
            if !same {
                return Err("that lock file changed as Cue looked, so it left it alone".into());
            }
            std::fs::remove_file(left).map_err(|e| format!("Cue couldn't remove the lock file: {e}"))?;
            Ok(true)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn aged(path: &Path, age: Duration) {
        std::fs::File::options().write(true).open(path).unwrap().set_modified(SystemTime::now() - age).unwrap();
    }

    #[test]
    fn only_an_old_empty_lock_no_process_has_open_is_left_and_only_that_one_is_removed() {
        let dir = std::env::temp_dir().join(format!("cue-git-lock-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let lock = dir.join("index.lock");
        assert_eq!(seen_at(&lock), Seen::Free);
        std::fs::write(&lock, "").unwrap();
        assert_eq!(seen_at(&lock), Seen::InUse, "new");
        aged(&lock, Duration::from_secs(600));
        assert!(matches!(seen_at(&lock), Seen::Left(_)), "{:?}", seen_at(&lock));
        let held = std::fs::File::open(&lock).unwrap();
        assert_eq!(seen_at(&lock), Seen::InUse, "open in this process");
        assert!(clear(&lock).is_err() && lock.exists());
        drop(held);
        std::fs::write(&lock, "DIRC").unwrap();
        aged(&lock, Duration::from_secs(600));
        assert_eq!(seen_at(&lock), Seen::InUse, "written to");
        std::fs::write(&lock, "").unwrap();
        aged(&lock, Duration::from_secs(600));
        assert_eq!(clear(&lock), Ok(true));
        assert!(!lock.exists());
        assert_eq!(clear(&lock), Ok(false), "gone already");
        let _ = std::fs::remove_dir(&dir);
    }
}
