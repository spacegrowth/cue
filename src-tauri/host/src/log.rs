//! A session's log: every record (its output, its error output, what was written to it, its exit), numbered, on
//! disk in the session's folder, so whatever happened while no Cue was attached can be read back in order.
//!
//! Bounded by size: past `limit` the log becomes `log.1.jsonl` (dropping the one before) and a new one starts, so
//! between `limit` and twice it is kept. A record torn by a crash mid-write is skipped when read.

use crate::proto::Record;
use std::fs::{File, OpenOptions};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

/// How much one session's log keeps, at least: 50 MB.
pub const LIMIT: u64 = 50 * 1024 * 1024;

/// Its file is opened for each record and closed again, never held: a host keeps every session it ever ran (ended
/// ones too, for a month), and one open file each ran it out of files (#287: "Too many open files" at a session's start).
pub struct Log {
    dir: PathBuf,
    size: u64,
    limit: u64,
    /// The first record kept (in the rolled-over file if there is one), the first in the current file, the last.
    first: Option<u64>,
    first_current: Option<u64>,
    last: Option<u64>,
    /// Records the disk didn't take yet (it was full), each with its line, oldest first: written before the next one,
    /// so a turn's last record isn't lost to a full disk and the session comes back as it was after a restart.
    pending: VecDeque<(Record, String)>,
    pending_bytes: usize,
    /// The file ends partway through a line (a write failed in the middle of it): the next write starts a new line,
    /// so the torn piece is skipped when read and doesn't swallow the record after it.
    torn: bool,
    /// Bytes the disk still takes before it's "full", in tests.
    #[cfg(test)]
    room: Option<usize>,
}

/// How much a log holds in memory while the disk won't take it: past this the oldest waiting records go.
const PENDING_MAX: usize = 8 * 1024 * 1024;

impl Log {
    /// The log in `dir` (made if new), appended to from where it ends. A last record torn by a crash is ended
    /// first, so the next record is a line of its own.
    pub fn open(dir: &Path, limit: u64) -> std::io::Result<Log> {
        std::fs::create_dir_all(dir)?;
        let path = dir.join("log.jsonl");
        let mut size = OpenOptions::new().create(true).append(true).open(&path)?.metadata()?.len();
        if size > 0 && !ends_with_newline(&path)? {
            append_to(&path, b"\n")?;
            size += 1;
        }
        let (old, current) = (read_file(&dir.join("log.1.jsonl")), read_file(&path));
        let first_current = current.first().map(|r| r.seq);
        let first = old.first().map(|r| r.seq).or(first_current);
        let last = current.last().or(old.last()).map(|r| r.seq);
        Ok(Log {
            dir: dir.to_path_buf(),
            size,
            limit,
            first,
            first_current,
            last,
            pending: VecDeque::new(),
            pending_bytes: 0,
            torn: false,
            #[cfg(test)]
            room: None,
        })
    }

    /// The first record it still has, and the last.
    pub fn first(&self) -> Option<u64> {
        self.first
    }

    pub fn last(&self) -> Option<u64> {
        self.last
    }

    /// One more record. Kept whole: written as one line, then the log rolls over if it's past its limit. If the disk
    /// won't take it (full), it's kept in memory and written, after any earlier ones still waiting, with the next
    /// record; the error is still returned. Records waiting are read back with the rest.
    pub fn append(&mut self, r: &Record) -> std::io::Result<()> {
        let mut line = serde_json::to_string(r).unwrap_or_default();
        line.push('\n');
        self.first = self.first.or(Some(r.seq));
        self.last = Some(r.seq);
        self.pending_bytes += line.len();
        self.pending.push_back((r.clone(), line));
        while self.pending_bytes > PENDING_MAX && self.pending.len() > 1 {
            if let Some((old, l)) = self.pending.pop_front() {
                self.pending_bytes -= l.len();
                crate::note!("cue-host: dropped record {} of {}: the disk took none for too long", old.seq, self.dir.display());
            }
        }
        self.flush()
    }

    /// Every record waiting, oldest first, onto the end of the file; a torn last line is ended first. Stops at the
    /// first that fails, which then waits with the rest.
    fn flush(&mut self) -> std::io::Result<()> {
        let mut f = OpenOptions::new().create(true).append(true).open(self.dir.join("log.jsonl"))?;
        if self.torn {
            let (n, done) = self.write(&mut f, b"\n");
            self.size += n as u64;
            done?;
            self.torn = false;
        }
        while let Some((r, line)) = self.pending.front() {
            let (seq, bytes) = (r.seq, line.clone().into_bytes());
            let (n, done) = self.write(&mut f, &bytes);
            if n > 0 && self.size == 0 {
                self.first_current = Some(seq);
            }
            self.size += n as u64;
            if let Err(e) = done {
                // Part of the line may be in the file: it's written whole again, on a line of its own.
                self.torn = n > 0;
                return Err(e);
            }
            self.pending_bytes -= bytes.len();
            self.pending.pop_front();
        }
        drop(f);
        if self.size > self.limit {
            self.roll()?;
        }
        Ok(())
    }

    /// `bytes` onto `f`, and how many of them made it there, even when it failed partway.
    fn write(&mut self, f: &mut File, bytes: &[u8]) -> (usize, std::io::Result<()>) {
        let mut done = 0;
        while done < bytes.len() {
            #[cfg(test)]
            let wanted = match self.room {
                Some(0) => return (done, Err(std::io::Error::from(std::io::ErrorKind::StorageFull))),
                Some(room) => (bytes.len() - done).min(room),
                None => bytes.len() - done,
            };
            #[cfg(not(test))]
            let wanted = bytes.len() - done;
            match f.write(&bytes[done..done + wanted]) {
                Ok(0) => return (done, Err(std::io::Error::from(std::io::ErrorKind::WriteZero))),
                Ok(n) => {
                    done += n;
                    #[cfg(test)]
                    if let Some(room) = self.room.as_mut() {
                        *room -= n;
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => return (done, Err(e)),
            }
        }
        (done, Ok(()))
    }

    fn roll(&mut self) -> std::io::Result<()> {
        std::fs::rename(self.dir.join("log.jsonl"), self.dir.join("log.1.jsonl"))?;
        self.size = 0;
        // What was current is now the older file: the oldest kept starts there.
        self.first = self.first_current.take();
        Ok(())
    }

    /// Every record it still has, oldest first, those still waiting for the disk too.
    pub fn records(&self) -> Vec<Record> {
        let mut out = read_all(&self.dir);
        out.extend(self.pending.iter().map(|(r, _)| r.clone()));
        out
    }
}

/// `bytes` at the end of `path` (made if new), the file closed again after.
fn append_to(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    OpenOptions::new().create(true).append(true).open(path)?.write_all(bytes)
}

fn ends_with_newline(path: &Path) -> std::io::Result<bool> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = File::open(path)?;
    f.seek(SeekFrom::End(-1))?;
    let mut last = [0u8; 1];
    f.read_exact(&mut last)?;
    Ok(last[0] == b'\n')
}

/// The records kept in `dir`, oldest first (the rolled-over file, then the current one), torn ones left out.
pub fn read_all(dir: &Path) -> Vec<Record> {
    ["log.1.jsonl", "log.jsonl"].iter().flat_map(|name| read_file(&dir.join(name))).collect()
}

fn read_file(path: &Path) -> Vec<Record> {
    let Ok(f) = File::open(path) else { return vec![] };
    let mut out = vec![];
    let mut reader = BufReader::new(f);
    let mut buf = Vec::new();
    while reader.read_until(b'\n', &mut buf).is_ok_and(|n| n > 0) {
        if let Ok(r) = serde_json::from_slice::<Record>(&buf) {
            out.push(r);
        }
        buf.clear();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proto::What;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cue-host-log-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn out(seq: u64, s: &str) -> Record {
        Record { seq, what: What::Out(s.into()) }
    }

    #[test]
    fn records_read_back_in_order_and_a_torn_last_one_is_skipped() {
        let d = dir("torn");
        let mut log = Log::open(&d, LIMIT).unwrap();
        log.append(&out(1, "a")).unwrap();
        log.append(&Record { seq: 2, what: What::In("b".into()) }).unwrap();
        log.append(&Record { seq: 3, what: What::Exited(Some(0)) }).unwrap();
        drop(log);
        OpenOptions::new().append(true).open(d.join("log.jsonl")).unwrap().write_all(br#"{"seq":4,"out":"hal"#).unwrap();
        let seqs: Vec<u64> = read_all(&d).iter().map(|r| r.seq).collect();
        assert_eq!(seqs, [1, 2, 3]);
        // Opened again (the host started anew): the next record is a line of its own, not glued to the torn one.
        let mut log = Log::open(&d, LIMIT).unwrap();
        log.append(&out(4, "again")).unwrap();
        assert_eq!(log.records().iter().map(|r| r.seq).collect::<Vec<_>>(), [1, 2, 3, 4]);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A full disk: a write fails partway through a turn's last records. They're kept, read back with the rest, and
    /// written once the disk takes them again; the torn piece doesn't swallow the record after it.
    #[test]
    fn records_the_disk_wont_take_are_kept_and_written_later() {
        let d = dir("full");
        let mut log = Log::open(&d, LIMIT).unwrap();
        log.append(&out(1, "before")).unwrap();
        log.room = Some(10);
        assert!(log.append(&out(2, "the disk fills partway through this one")).is_err());
        assert!(log.append(&Record { seq: 3, what: What::Exited(Some(0)) }).is_err());
        assert_eq!(read_all(&d).iter().map(|r| r.seq).collect::<Vec<_>>(), [1], "on disk: only what fit whole");
        assert_eq!(log.records().iter().map(|r| r.seq).collect::<Vec<_>>(), [1, 2, 3], "but none is lost");
        log.room = None;
        log.append(&out(4, "after")).unwrap();
        let kept = read_all(&d);
        assert_eq!(kept.iter().map(|r| r.seq).collect::<Vec<_>>(), [1, 2, 3, 4], "written in order once there's room");
        assert_eq!(kept[2].what, What::Exited(Some(0)));
        assert_eq!(log.records(), kept, "nothing left waiting");
        // Opened again (the host started anew), it carries on from there.
        let mut log = Log::open(&d, LIMIT).unwrap();
        assert_eq!(log.last(), Some(4));
        log.append(&out(5, "again")).unwrap();
        assert_eq!(read_all(&d).iter().map(|r| r.seq).collect::<Vec<_>>(), [1, 2, 3, 4, 5]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn past_its_limit_it_keeps_the_last_two_files_worth() {
        let d = dir("roll");
        let mut log = Log::open(&d, 100).unwrap();
        for n in 1..=20 {
            log.append(&out(n, "0123456789")).unwrap();
        }
        let seqs: Vec<u64> = log.records().iter().map(|r| r.seq).collect();
        assert_eq!(seqs.last(), Some(&20));
        assert_eq!((log.first(), log.last()), (seqs.first().copied(), Some(20)), "it knows its ends without reading");
        let again = Log::open(&d, 100).unwrap();
        assert_eq!((again.first(), again.last()), (log.first(), log.last()), "and finds them again when opened");
        assert!(seqs.first() > Some(&1), "the oldest went: {seqs:?}");
        assert!(seqs.windows(2).all(|w| w[1] == w[0] + 1), "what's kept has no holes: {seqs:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Files this process has open in `dir`.
    fn open_in(dir: &Path) -> usize {
        let dir = dir.canonicalize().unwrap();
        (0..1024).filter_map(|fd| path_of(fd)).filter(|p| p.starts_with(&dir)).count()
    }

    #[cfg(target_os = "macos")]
    fn path_of(fd: i32) -> Option<PathBuf> {
        let mut buf = vec![0u8; libc::PATH_MAX as usize];
        // SAFETY: F_GETPATH writes at most PATH_MAX bytes into `buf`; a closed fd fails and is skipped.
        let ok = unsafe { libc::fcntl(fd, libc::F_GETPATH, buf.as_mut_ptr()) } == 0;
        ok.then(|| PathBuf::from(String::from_utf8_lossy(&buf[..buf.iter().position(|b| *b == 0).unwrap_or(0)]).into_owned()))
    }

    #[cfg(not(target_os = "macos"))]
    fn path_of(fd: i32) -> Option<PathBuf> {
        std::fs::read_link(format!("/proc/self/fd/{fd}")).ok()
    }

    /// Many sessions' logs, written to and kept, hold no file open (#287: one each ran the host out of files).
    #[test]
    fn a_log_holds_no_file_open_between_records() {
        let d = dir("closed");
        let logs: Vec<Log> = (0..50)
            .map(|n| {
                let mut log = Log::open(&d.join(n.to_string()), 100).unwrap();
                for seq in 1..=12 {
                    log.append(&out(seq, "0123456789")).unwrap();
                }
                log
            })
            .collect();
        assert_eq!(open_in(&d), 0, "no log keeps its file open");
        assert_eq!(logs[7].records().last().map(|r| r.seq), Some(12), "and each still has its records, rolled over too");
        let _ = std::fs::remove_dir_all(&d);
    }
}
