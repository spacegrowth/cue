//! Transcript copies over a machine's cue-host connection (host/src/tail.rs), for machines/log_mirror.rs: a machine Cue is
//! connected to (it hosts a session there) copies each log over that one connection instead of a `tail -F` SSH
//! session each. A copy goes on where the local file ends after the connection is made again (`resume`).
//!
//! A piece that can't be written whole (a full disk), or one that would leave a gap, cuts the local file back to its last
//! whole line and asks the host for the rest again from there, so a copy is never left torn or with lines missing.

use super::host_link::HostLink;
use cue_host::proto::Event;
use serde_json::json;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};

/// The connections to machines' hosts, by machine name (on_machines.rs keeps them; this only looks).
fn links() -> &'static Mutex<HashMap<String, Weak<HostLink>>> {
    static L: OnceLock<Mutex<HashMap<String, Weak<HostLink>>>> = OnceLock::new();
    L.get_or_init(Mutex::default)
}

struct Tail {
    link: Weak<HostLink>,
    remote: String,
    local: PathBuf,
    expect: Expect,
}

/// Where the next piece of a copy should start once it has been asked for (again): pieces from before that ask (the
/// host's earlier send, still on its way) start past it and are left out until the asked-for one comes.
type Expect = Arc<Mutex<Option<u64>>>;

/// How long a copy waits before asking again after a piece it couldn't write, so a full disk isn't asked of in a loop.
const ASK_AGAIN_AFTER: std::time::Duration = std::time::Duration::from_secs(2);

/// The copies running over a connection, by Cue's name for each.
fn tails() -> &'static Mutex<HashMap<String, Tail>> {
    static T: OnceLock<Mutex<HashMap<String, Tail>>> = OnceLock::new();
    T.get_or_init(Mutex::default)
}

/// Machine `name`'s host is reached over `link` from now on.
pub(super) fn known(name: &str, link: &Arc<HostLink>) {
    crate::locking::lock(links(), "machine tails: links").insert(name.to_string(), Arc::downgrade(link));
}

/// Whether Cue's connection to machine `name`'s host is down just now; None when it has none to it.
pub fn link_down(name: &str) -> Option<bool> {
    let link = crate::locking::lock(links(), "machine tails: links").get(name).and_then(Weak::upgrade)?;
    Some(!link.connected())
}

/// `remote` on machine `machine` copied into `local` over the machine's cue-host connection, from where `local` ends
/// (`local` emptied first unless `keep`). Cue's name for the copy; None when there's no connection to that machine's
/// host (the caller copies another way). Never waits on the machine: the request goes on a thread of its own (callers
/// hold their own locks), and one the host refuses ends the copy (`tail_running` then says so).
pub fn tail_start(machine: &str, remote: &str, local: &Path, keep: bool) -> Option<String> {
    let link = crate::locking::lock(links(), "machine tails: links").get(machine).and_then(Weak::upgrade).filter(|l| l.connected())?;
    if !keep {
        std::fs::File::create(local).ok()?;
    }
    static N: AtomicU64 = AtomicU64::new(1);
    let id = format!("tail-{}", N.fetch_add(1, Ordering::SeqCst));
    let expect: Expect = Arc::default();
    crate::locking::lock(tails(), "machine tails").insert(id.clone(), Tail { link: Arc::downgrade(&link), remote: remote.to_string(), local: local.to_path_buf(), expect: expect.clone() });
    let (tail, remote, to) = (id.clone(), remote.to_string(), local.to_path_buf());
    std::thread::spawn(move || {
        let (into, again, weak, from_remote, ex) = (to.clone(), tail.clone(), Arc::downgrade(&link), remote.clone(), expect.clone());
        link.route(&tail, Arc::new(move |e| {
            if let Event::Tail { at, data } = e {
                if let Some(from) = piece(&ex, &into, at, &data) {
                    ask_again(weak.clone(), again.clone(), from_remote.clone(), into.clone(), ex.clone(), from);
                }
            }
        }));
        if let Err(e) = request(&link, &tail, &remote, &to, &expect) {
            eprintln!("cue: couldn't copy {remote} over cue-host: {e}");
            link.unroute(&tail);
            crate::locking::lock(tails(), "machine tails").remove(&tail);
        }
    });
    Some(id)
}

/// Whether copy `id` goes on: its connection is there, or is being made again.
pub fn tail_running(id: &str) -> bool {
    crate::locking::lock(tails(), "machine tails").get(id).and_then(|t| t.link.upgrade()).is_some_and(|l| l.comes_back())
}

/// Copy `id` stopped.
pub fn tail_stop(id: &str) {
    let Some(t) = crate::locking::lock(tails(), "machine tails").remove(id) else { return };
    let Some(l) = t.link.upgrade() else { return };
    let id = id.to_string();
    // On a thread of its own, as a start's request is: whoever stops it may hold locks of its own.
    std::thread::spawn(move || {
        l.unroute(&id);
        let _ = l.request(json!({ "op": "untail", "tail": id }));
    });
}

/// `link`'s connection is back: each copy over it asked for again from where its file ends.
pub(super) fn resume(link: &Arc<HostLink>) {
    let mine: Vec<(String, String, PathBuf, Expect)> = crate::locking::lock(tails(), "machine tails").iter().filter(|(_, t)| t.link.upgrade().is_some_and(|l| Arc::ptr_eq(&l, link))).map(|(id, t)| (id.clone(), t.remote.clone(), t.local.clone(), t.expect.clone())).collect();
    for (id, remote, local, expect) in mine {
        if let Err(e) = request(link, &id, &remote, &local, &expect) {
            eprintln!("cue: couldn't copy {remote} again: {e}");
        }
    }
}

/// Asks the host for `remote` from where `local` ends (the host's earlier send for `id` stops).
fn request(link: &HostLink, id: &str, remote: &str, local: &Path, expect: &Expect) -> Result<(), String> {
    let from = std::fs::metadata(local).map_or(0, |m| m.len());
    *crate::locking::lock(expect, "machine tails: expect") = Some(from);
    link.request(json!({ "op": "tail", "tail": id, "path": remote, "from": from })).map(|_| ())
}

/// Copy `id` asked for again from `from` (where its file was cut back to), after a short wait, on a thread of its own
/// (this runs on the connection's reading thread, which the answer comes back on). A copy stopped meanwhile isn't asked
/// for; one whose connection is gone is asked for again by `resume` when it's back.
fn ask_again(link: Weak<HostLink>, id: String, remote: String, local: PathBuf, expect: Expect, from: u64) {
    *crate::locking::lock(&expect, "machine tails: expect") = Some(from);
    std::thread::spawn(move || {
        std::thread::sleep(ASK_AGAIN_AFTER);
        if !crate::locking::lock(tails(), "machine tails").contains_key(&id) {
            return;
        }
        let Some(link) = link.upgrade() else { return };
        if let Err(e) = request(&link, &id, &remote, &local, &expect) {
            eprintln!("cue: couldn't copy {remote} again after a failed write: {e}");
        }
    });
}

/// A piece of a copy arrived: left out while an ask is pending and it starts past where that ask starts (an earlier
/// send's), otherwise written. Where to ask again from when it couldn't be written whole.
fn piece(expect: &Expect, to: &Path, at: u64, data: &str) -> Option<u64> {
    {
        let mut ex = crate::locking::lock(expect, "machine tails: expect");
        match *ex {
            Some(from) if at > from => return None,
            Some(_) => *ex = None,
            None => {}
        }
    }
    let to_disk = |f: &mut std::fs::File, b: &[u8]| f.write_all(b);
    let again = write_at(to, at, data, to_disk);
    if let Some(from) = again {
        eprintln!("cue: a copied log couldn't be written whole at byte {at}; cut back to byte {from} and asked for again");
    }
    again
}

/// `data`, from byte `at` of the machine's file, into `to` (through `write`). Pieces come in order, and after a
/// reconnect from where `to` ends; one starting before that (the file written over: from 0) cuts what `to` has past it
/// first, so nothing is doubled. One starting past the end (a piece before it lost), or one not written whole (a full
/// disk), cuts `to` back to its last whole line instead: where to ask for the rest from.
fn write_at(to: &Path, at: u64, data: &str, write: impl FnOnce(&mut std::fs::File, &[u8]) -> std::io::Result<()>) -> Option<u64> {
    let Ok(mut f) = std::fs::OpenOptions::new().read(true).append(true).create(true).open(to) else {
        return Some(cut_to_whole_line(to));
    };
    let len = f.metadata().map_or(0, |m| m.len());
    if at > len {
        return Some(cut_to_whole_line(to));
    }
    if at < len && f.set_len(at).is_err() {
        return Some(cut_to_whole_line(to));
    }
    if write(&mut f, data.as_bytes()).and_then(|_| f.flush()).is_err() {
        drop(f);
        return Some(cut_to_whole_line(to));
    }
    None
}

/// `to` cut back to the end of its last whole line (nothing, when it has none); how long it is now.
fn cut_to_whole_line(to: &Path) -> u64 {
    let Ok(mut f) = std::fs::OpenOptions::new().read(true).write(true).open(to) else { return 0 };
    let len = f.metadata().map_or(0, |m| m.len());
    let mut end = len;
    let mut buf = vec![0u8; 64 * 1024];
    let keep = loop {
        if end == 0 {
            break 0;
        }
        let start = end.saturating_sub(buf.len() as u64);
        let n = (end - start) as usize;
        if f.seek(SeekFrom::Start(start)).is_err() || f.read_exact(&mut buf[..n]).is_err() {
            break 0;
        }
        if let Some(i) = buf[..n].iter().rposition(|b| *b == b'\n') {
            break start + i as u64 + 1;
        }
        end = start;
    };
    if keep < len && f.set_len(keep).is_err() {
        return f.metadata().map_or(0, |m| m.len());
    }
    keep
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str, body: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cue-tails-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("log.jsonl");
        std::fs::write(&p, body).unwrap();
        p
    }

    /// The disk fills mid-piece: half of it lands, then the write fails.
    fn half_then_full(f: &mut std::fs::File, b: &[u8]) -> std::io::Result<()> {
        f.write_all(&b[..b.len() / 2])?;
        Err(std::io::Error::other("No space left on device"))
    }

    #[test]
    fn a_piece_written_only_in_part_is_cut_back_to_the_last_whole_line_and_asked_for_again_from_there() {
        let p = scratch("partial", "{\"a\":1}\n");
        // Half of this piece is its first line, whole: that is kept, and the rest asked for from after it.
        let again = write_at(&p, 8, "{\"b\":2}\n{\"c\":3}\n", half_then_full);
        assert_eq!(again, Some(16));
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "{\"a\":1}\n{\"b\":2}\n");
        // Half of this one ends inside its second line: that torn line is cut off.
        let again = write_at(&p, 16, "{\"c\":3}\n{\"d\":4}\n{\"e\":5}\n", half_then_full);
        assert_eq!(again, Some(24));
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "{\"a\":1}\n{\"b\":2}\n{\"c\":3}\n");
        // The piece asked for again lands where the copy now ends, whole.
        assert_eq!(write_at(&p, 24, "{\"d\":4}\n{\"e\":5}\n", |f, b| f.write_all(b)), None);
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "{\"a\":1}\n{\"b\":2}\n{\"c\":3}\n{\"d\":4}\n{\"e\":5}\n");
    }

    #[test]
    fn a_piece_past_the_end_leaves_no_gap_a_torn_last_line_is_cut_and_the_rest_is_asked_for() {
        let p = scratch("gap", "{\"a\":1}\n{\"b\"");
        let again = write_at(&p, 40, "{\"z\":9}\n", |f, b| f.write_all(b));
        assert_eq!(again, Some(8));
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "{\"a\":1}\n");
    }

    #[test]
    fn while_asked_for_again_pieces_from_the_earlier_send_are_left_out_until_the_asked_for_one_comes() {
        let p = scratch("expect", "{\"a\":1}\n{\"b\"");
        let expect: Expect = Arc::default();
        // The torn copy: a later piece (an earlier one lost to a full disk) cuts it back and asks again from byte 8.
        assert_eq!(piece(&expect, &p, 20, "{\"c\":3}\n"), Some(8));
        *crate::locking::lock(&expect, "test") = Some(8);
        // Still on its way from the earlier send: left out, and not asked for once more.
        assert_eq!(piece(&expect, &p, 28, "{\"d\":4}\n"), None);
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "{\"a\":1}\n");
        // The send asked for, from byte 8, fills the copy in whole.
        assert_eq!(piece(&expect, &p, 8, "{\"b\":2}\n{\"c\":3}\n{\"d\":4}\n"), None);
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "{\"a\":1}\n{\"b\":2}\n{\"c\":3}\n{\"d\":4}\n");
        assert_eq!(*crate::locking::lock(&expect, "test"), None);
    }
}
