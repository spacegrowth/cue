//! Hosted sessions run by cue-host (host/): the agents keep running when Cue quits, restarts or is updated, and
//! a Cue that comes back picks each one up where it left off. Behind the same `Hosted` port as `Running` (the
//! agents as Cue's own children), which is what's used while the host can't be reached (tried again before each
//! start, at most every 30 s). Those end if Cue quits (`in_cue`): Cue asks first (hub/quitting.rs).
//!
//! Each session's records from the host (its lines, Cue's lines to it, its exit) are handled in order on a thread
//! of the session's own, never on the connection's: what they set off can write to the session again, and that
//! write's answer comes over the connection.
//!
//! Cue keeps, per session, the last record it handled (`seen/`). Started again, it reads the current run's records
//! up to there with nothing reported (`Driver::catch_up`: the protocol as it was, and each ask still waiting
//! reported again, its card having gone with the Cue that had it), then attaches for what came after.
//!
//! New sessions always go to the host of Cue's own build (`home`); hosts of other builds still running agents are
//! let finish them, then stopped (older_builds.rs). Restart cue-host ends them all at once (`restart_host`).

use super::driver::Driver;
use super::host_link::{Failed, HostLink};
use super::older_builds::{self, OldHost, Standing};
use super::on_machines::OnMachines;
use super::remote::{host_key, logged, sink, Cursor, Mark, Remote, UNREACHABLE};
use super::running::{Hosted, Reattached, Report, Running, Started};
use super::session::wait_open;
use super::{launch, Answer, Spec};
use cue_host::proto::{Event, Record, SessionInfo};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

/// How often a host that couldn't be reached is tried again (before a session starts).
const RETRY_EVERY: Duration = Duration::from_secs(30);
/// How often older hosts are looked at, to stop each once it runs nothing.
const DRAIN_EVERY: Duration = Duration::from_secs(15);
/// How often each session is checked against its host (`check_all`), for an exit Cue missed (#1206).
const CHECK_EVERY: Duration = Duration::from_secs(60);

pub(super) type Remotes = Arc<Mutex<HashMap<String, Arc<Remote>>>>;
type Olds = Arc<Mutex<Vec<OldHost>>>;

/// Session `.1` being started or picked up, until dropped: by one thread at a time (#2122). Your message can wake a session
/// on a machine just back as Cue picks it up: both at once, all it said would be reported twice.
struct Taking(Arc<Mutex<HashSet<String>>>, String);

impl Taking {
    fn turn(all: &Arc<Mutex<HashSet<String>>>, sid: &str) -> Taking {
        while !crate::locking::lock(all, "hosts: being taken").insert(sid.to_string()) {
            std::thread::sleep(Duration::from_millis(20));
        }
        Taking(all.clone(), sid.to_string())
    }
}

impl Drop for Taking {
    fn drop(&mut self) {
        crate::locking::lock(&self.0, "hosts: being taken").remove(&self.1);
    }
}

pub struct Hosts {
    /// Where the host of Cue's own build lives, and how to start it there.
    home: PathBuf,
    serve: Vec<String>,
    /// None while the host can't be reached: sessions started meanwhile run as Cue's own children (`in_cue`).
    link: Mutex<Option<Arc<HostLink>>>,
    /// When reaching it was last tried and failed.
    failed_at: Mutex<Option<Instant>>,
    /// Hosts of other builds, finishing what they run.
    old: Olds,
    direct: Running,
    /// The sessions run by a host, by the conversation's id.
    remotes: Remotes,
    /// Where each session's last handled record is kept.
    seen: PathBuf,
    /// The hosts on other machines.
    machines: OnMachines,
    /// Sessions on a machine being started or picked up now (`Taking`).
    taking: Arc<Mutex<HashSet<String>>>,
}

impl Hosts {
    /// Through the host of Cue's own build in `home` (started with `serve` if it isn't running), with hosts of other
    /// builds under `root` let finish; what's been read kept in `seen`. While it can't be reached, sessions run as
    /// Cue's own children, as before the host, and it's tried again.
    pub fn new(root: PathBuf, home: PathBuf, serve: Vec<String>, seen: PathBuf) -> Hosts {
        Cursor::prune(&seen);
        let old: Olds = Arc::new(Mutex::new(older_builds::find(&root, &home)));
        let hosts = Hosts { home, serve, link: Mutex::new(None), failed_at: Mutex::new(None), old, direct: Running::default(), remotes: Arc::default(), seen, machines: OnMachines::default(), taking: Arc::default() };
        hosts.link();
        check_every(&hosts.remotes);
        hosts
    }

    /// The connection to the host: the one there is, or a new one (tried at most every RETRY_EVERY once it failed).
    fn link(&self) -> Option<Arc<HostLink>> {
        if let Some(l) = crate::locking::lock(&self.link, "hosts: link").clone() {
            return Some(l);
        }
        let recently = crate::locking::lock(&self.failed_at, "hosts: link tried").is_some_and(|t| t.elapsed() < RETRY_EVERY);
        if recently {
            return None;
        }
        match HostLink::connect(self.home.clone(), self.serve.clone()) {
            Ok(l) => {
                rejoin_when_back(&l, &self.remotes);
                *crate::locking::lock(&self.link, "hosts: link") = Some(l.clone());
                Some(l)
            }
            Err(e) => {
                eprintln!("cue: {e}; hosted sessions run inside Cue until it can be reached");
                *crate::locking::lock(&self.failed_at, "hosts: link tried") = Some(Instant::now());
                None
            }
        }
    }

    /// Every host on this Mac Cue is connected to: its own build's first, then older ones.
    fn links(&self) -> Vec<Arc<HostLink>> {
        let current = crate::locking::lock(&self.link, "hosts: link").clone();
        current.into_iter().chain(crate::locking::lock(&self.old, "hosts: older hosts").iter().filter(|o| o.machine.is_none()).map(|o| o.link.clone())).collect()
    }

    fn remote(&self, session_id: &str) -> Option<Arc<Remote>> {
        crate::locking::lock(&self.remotes, "hosts: sessions").get(session_id).cloned()
    }

    /// The session's records go to its own thread, handled in order, and come from the host from now on.
    fn listen(&self, r: &Arc<Remote>, link: &HostLink) {
        let (tx, rx) = channel::<Event>();
        let handler = r.clone();
        std::thread::spawn(move || {
            for e in rx {
                handler.handle(e);
            }
        });
        *crate::locking::lock(&r.queue, "hosts: a session's queue") = Some(tx.clone());
        link.route(&r.host_id, Arc::new(move |e| {
            let _ = tx.send(e);
        }));
    }

    /// The session under `session_id` taken out: the host stops sending its records here.
    fn drop_remote(&self, session_id: &str) -> Option<Arc<Remote>> {
        take_remote(&self.remotes, session_id)
    }

    fn start_hosted(&self, link: &Arc<HostLink>, spec: &Spec, report: Report) -> Result<Started, String> {
        let host_id = spec.start.session_id().to_string();
        // What it read before this start, its host must know first: it hands the rest to the new process (#2039).
        if self.remote(&host_id).is_some_and(|old| !old.told_what_it_read()) {
            return Err(UNREACHABLE.into());
        }
        if let Some(old) = self.drop_remote(&host_id) {
            old.close();
        }
        // On a machine, the agent runs with your environment there, which only the machine knows.
        let there = !spec.machine.is_empty();
        let launch::HostCommand { argv, env, cwd } = if there { launch::for_machine(spec)? } else { launch::for_host(spec)? };
        let meta = json!({ "agent": spec.agent.program(), "cwd": spec.cwd, "session": host_id, "machine": spec.machine });
        let r = Arc::new(Remote::new(&host_id, Driver::new(spec, sink(report)), link.clone(), &self.seen));
        let started = link.request(json!({ "op": "start", "session": host_id, "argv": argv, "env": env, "cwd": cwd, "meta": meta, "inherit": there }))?;
        let pid = started["pid"].as_i64().unwrap_or(0) as i32;
        r.pid.store(pid, Ordering::SeqCst);
        r.running.store(true, Ordering::SeqCst);
        r.set_cursor(started["after"].as_u64().unwrap_or(0));
        self.listen(&r, link);
        let opened = r.attach().map_err(|e| e.to_string()).and_then(|()| r.write_lines(&r.driver.opening())).and_then(|()| wait_open(&r.driver, || !r.running.load(Ordering::SeqCst)));
        if let Err(e) = opened {
            // One that exited at once says why on its error output (a folder that isn't there, a program that
            // isn't): its last words, once its records are in (its exit comes after them).
            let until = Instant::now() + Duration::from_millis(1500);
            while r.running.load(Ordering::SeqCst) && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(25));
            }
            let words = r.driver.last_words();
            r.close();
            r.link.unroute(&host_id);
            return Err(match words.lines().map(str::trim).filter(|l| !l.is_empty()).last() {
                Some(why) if !r.running.load(Ordering::SeqCst) => format!("{} exited: {why}", r.driver.name),
                _ => e,
            });
        }
        let session_id = r.driver.session_id();
        r.named(&session_id);
        crate::locking::lock(&self.remotes, "hosts: sessions").insert(session_id.clone(), r.clone());
        Ok(Started { pid, session_id, transcript: r.driver.transcript(), in_turn: false })
    }

    /// Session `info` on `link`, as Cue last read it (its cursor), picked up: its current run's records up to there
    /// read again with nothing reported; then (`go`) each ask it still waits on reported again, and what came after.
    /// None when there's nothing to pick up (it ended, and Cue read all of it). Err when its records can't be read now:
    /// nothing was picked up.
    fn pick_up(&self, link: &Arc<HostLink>, info: SessionInfo, spec: &Spec, report: Report) -> Result<Option<Reattached>, String> {
        let sid = spec.start.session_id().to_string();
        let host_id = info.session.clone();
        // Where Cue read this run to: only a mark kept for this run on this host. Another host numbers its records on
        // its own, so a mark read there is no measure here (#1383): an older host's ended run under the same id, read
        // from another host's place, had every old turn after it (its NOTE and TO LEAD lines) sent again.
        let cursor = match Cursor::find(&self.seen, &sid).filter(|m| m.host_id == host_id && self.fits(m, link, &info)) {
            // Never past what the host has (an older Cue's place, counted on another host): what comes next still does.
            Some(m) => m.seq.min(info.last_seq),
            // None for this host: an ended run is nothing to pick up; a running one is taken as read up to now, so
            // nothing from before comes again (what it says from here on is reported).
            None if info.running => info.last_seq,
            None => return Ok(None),
        };
        if !info.running && cursor >= info.last_seq {
            return Ok(None);
        }
        let r = Arc::new(Remote::new(&host_id, Driver::new(spec, sink(report)), link.clone(), &self.seen));
        let from = info.run_first.saturating_sub(1);
        let upto = cursor.max(from);
        // Its place is kept as it was before anything is written for it (#761): kept as 0 while its records were read
        // back (a long run's take a while), a Cue quit then (an install) left it there, and the next one reported
        // the whole run again as new: every old turn's TO LEAD lines went to the lead a second time.
        r.read_to(upto);
        r.named(&sid);
        let mut waiting = vec![];
        if upto > from {
            let read: Vec<Record> = link.request(json!({ "op": "read", "session": host_id, "after": from, "upto": upto })).or_else(|e| if spec.machine.is_empty() { Ok(Value::Null) } else { Err(e) }).map(|v| serde_json::from_value(v).unwrap_or_default())?;
            waiting = r.driver.catch_up(read.into_iter().filter_map(|rec| logged(rec.what)));
        }
        r.running.store(info.running, Ordering::SeqCst);
        r.pid.store(info.pid.unwrap_or(0), Ordering::SeqCst);
        self.listen(&r, link);
        crate::locking::lock(&self.remotes, "hosts: sessions").insert(sid.clone(), r.clone());
        let started = info.running.then(|| Started { pid: info.pid.unwrap_or(0), session_id: r.driver.session_id(), transcript: r.driver.transcript(), in_turn: r.driver.in_turn() || mid_turn_here(spec, &r) });
        let go = Box::new(move || {
            r.driver.ask_again(waiting);
            if let Err(e) = r.attach() {
                eprintln!("cue: couldn't attach {}: {e}", r.host_id);
            }
        });
        Ok(Some(Reattached { started, go }))
    }

    /// Whether mark `m` is for session `info` on `link`: read on that host. A mark kept before marks said their host
    /// counts for this build's host here, or for a run still going (one conversation runs once, and its latest run
    /// is the one its mark was kept for); never for an older host's ended run.
    fn fits(&self, m: &Mark, link: &HostLink, info: &SessionInfo) -> bool {
        match &m.host {
            Some(_) => m.on(&host_key(link)),
            None => info.running || link.home() == self.home,
        }
    }

    /// The hosts on machine `name` that may run a session of Cue's: its host of Cue's build, then any older builds'
    /// found there (kept, let finish what they run, like this Mac's). Err when it can't be reached now.
    fn links_on(&self, name: &str) -> Result<Vec<Arc<HostLink>>, String> {
        let current = self.machines.link(name, &self.remotes)?;
        self.keep_older(self.machines.older(name)?);
        let host = crate::machines::get(name).map(|m| m.host).unwrap_or_default();
        let older = crate::locking::lock(&self.old, "hosts: older hosts").iter().filter(|o| o.on(&host)).map(|o| o.link.clone()).collect::<Vec<_>>();
        Ok(std::iter::once(current).chain(older).collect())
    }

    /// Session `id` on a machine as it runs here already: nothing to start or pick up.
    fn running_here(&self, id: &str) -> Option<Started> {
        let r = self.remote(id).filter(|r| r.link.connected() && r.running.load(Ordering::SeqCst))?;
        Some(Started { pid: r.pid.load(Ordering::SeqCst), session_id: r.driver.session_id(), transcript: r.driver.transcript(), in_turn: r.driver.in_turn() })
    }

    /// Older hosts found on a machine, kept and let finish what they run. A connection to one that drops is made again,
    /// and its sessions then attach again and get what was held for them, as on this build's host (#2046).
    pub(super) fn keep_older(&self, older: Vec<OldHost>) {
        if older.is_empty() {
            return;
        }
        for o in &older {
            rejoin_when_back(&o.link, &self.remotes);
        }
        crate::locking::lock(&self.old, "hosts: older hosts").extend(older);
        self.watch_old();
    }

    /// A session started on the host `link` reaches (an older one, say), as Cue starts one on its own build's.
    #[cfg(test)]
    pub(super) fn start_on(&self, link: &Arc<HostLink>, spec: &Spec, report: Report) -> Result<Started, String> {
        self.start_hosted(link, spec, report)
    }

    /// The older hosts looked at now, as every DRAIN_EVERY.
    #[cfg(test)]
    pub(super) fn drain_now(&self) -> usize {
        drain(&self.old, &self.remotes)
    }

    /// The connection to its own build's host dropped, as the network would drop it (it's made again).
    #[cfg(test)]
    pub(super) fn drop_connection(&self) {
        if let Some(l) = crate::locking::lock(&self.link, "hosts: link").clone() {
            l.drop_connection();
        }
    }

    /// What Cue has read of session `sid` set `ahead` records past where it is, as if its host had lost that many
    /// records Cue saw (its next ones are then numbered where Cue has read: #1206).
    #[cfg(test)]
    pub(super) fn read_ahead(&self, sid: &str, ahead: u64) {
        let r = self.remote(sid).unwrap();
        // Only once Cue has handled every record the host has (#1248): one still being handled sets Cue's place to its
        // own number when it's done, after this, and the exit that follows is then read after all.
        let end = Instant::now() + Duration::from_secs(10);
        loop {
            let last = older_builds::hello(&r.link).ok().and_then(|h| h.sessions.into_iter().find(|s| s.session == r.host_id)).map(|s| s.last_seq);
            if last == Some(r.seq()) {
                break;
            }
            assert!(Instant::now() < end, "Cue read {} of {sid}'s records, the host has {last:?}", r.seq());
            std::thread::sleep(Duration::from_millis(10));
        }
        r.set_cursor(r.seq() + ahead);
    }

    /// Session `sid` closed in its host by something other than Cue: its exit comes as a record, as any exit's does.
    #[cfg(test)]
    pub(super) fn close_in_host(&self, sid: &str) {
        let r = self.remote(sid).unwrap();
        r.link.request(json!({ "op": "close", "session": r.host_id })).unwrap();
    }

    /// How many messages wait in session `sid`'s inbox on its host for its next start, emptied by asking.
    #[cfg(test)]
    pub(super) fn empty_inbox(&self, sid: &str) -> u64 {
        let r = self.remote(sid).unwrap();
        r.link.request(json!({ "op": "took", "session": r.host_id, "text": null })).unwrap()["read"].as_u64().unwrap()
    }

    /// The check that runs every CHECK_EVERY, now.
    #[cfg(test)]
    pub(super) fn check_now(&self) {
        check_all(&self.remotes);
    }

    /// Whether it's connected to its own build's host now.
    #[cfg(test)]
    pub(super) fn connected(&self) -> bool {
        crate::locking::lock(&self.link, "hosts: link").as_ref().is_some_and(|l| l.connected())
    }

    /// Looking at the older hosts every DRAIN_EVERY until none is left (each stopped once it runs nothing).
    fn watch_old(&self) {
        let (old, remotes): (Weak<Mutex<Vec<OldHost>>>, Weak<Mutex<HashMap<String, Arc<Remote>>>>) = (Arc::downgrade(&self.old), Arc::downgrade(&self.remotes));
        std::thread::spawn(move || loop {
            std::thread::sleep(DRAIN_EVERY);
            let (Some(old), Some(remotes)) = (old.upgrade(), remotes.upgrade()) else { return };
            if drain(&old, &remotes) == 0 {
                return;
            }
        });
    }
}

/// Mid-turn by its own log, for a session on this Mac: what the host replayed may be short of where it is (a host out
/// of open files reads nothing back, #291), and one at work must not come back looking stopped. A machine's log is
/// never read from here.
fn mid_turn_here(spec: &Spec, r: &Remote) -> bool {
    spec.machine.is_empty() && r.driver.transcript().is_some_and(|t| crate::transcript::mid_turn(&t))
}

/// The sessions on `link`.
fn on_link(remotes: &Remotes, link: &Arc<HostLink>) -> Vec<Arc<Remote>> {
    crate::locking::lock(remotes, "hosts: sessions").values().filter(|r| Arc::ptr_eq(&r.link, link)).cloned().collect()
}

/// Once `link`'s dropped connection is back, its sessions attach again after what they've read, what was held for
/// them goes (`back`), and the files copied over it go on (tails.rs).
pub(super) fn rejoin_when_back(link: &Arc<HostLink>, remotes: &Remotes) {
    let (all, me) = (Arc::downgrade(remotes), Arc::downgrade(link));
    link.on_back(move || {
        let (Some(all), Some(me)) = (all.upgrade(), me.upgrade()) else { return };
        for r in on_link(&all, &me) {
            back(&all, &r);
        }
        super::tails::resume(&me);
    });
}

/// Session `r`, its connection made again: attached after what it's read, then what was held for it sent. A host
/// that no longer has it (it died, and this is a fresh one) took its agent with it: it's let go, said to have exited
/// (it shows paused, and a message starts it again), and what was held for it said not taken.
/// Before it attaches, it's set right by what that host says of it (`Remote::match_host`): a fresh host in the same
/// place has it ended, and may number that exit where Cue had already read, so attaching alone would never bring it.
fn back(remotes: &Remotes, r: &Arc<Remote>) {
    let info = older_builds::hello(&r.link).ok().and_then(|h| h.sessions.into_iter().find(|s| s.session == r.host_id));
    if info.is_some_and(|i| r.match_host(&i)) {
        r.drop_pending("its agent had stopped; send it again to start it");
    }
    match r.attach() {
        Ok(()) => r.flush(),
        Err(Failed::Refused(e)) => {
            eprintln!("cue: cue-host no longer has {} ({e}): its agent went with the host it ran on", r.host_id);
            gone(remotes, r, "its agent stopped when cue-host did; send it again to start it");
        }
        // Dropped again already: this is done again once it's back.
        Err(Failed::Unreachable(e)) => eprintln!("cue: couldn't attach {} again: {e}", r.host_id),
    }
}

/// Session `r` let go, its host having lost it: what was held for it said not taken (`why`), and, if it ran, said to
/// have exited (it shows paused, and a message starts it again).
fn gone(remotes: &Remotes, r: &Arc<Remote>, why: &str) {
    take_remote(remotes, &r.driver.session_id());
    r.drop_pending(why);
    if r.running.swap(false, Ordering::SeqCst) {
        r.driver.exited(None);
    }
}

/// Every CHECK_EVERY, each session checked against its host (`check_all`), while Cue has sessions to check.
fn check_every(remotes: &Remotes) {
    let all = Arc::downgrade(remotes);
    std::thread::spawn(move || loop {
        std::thread::sleep(CHECK_EVERY);
        let Some(all) = all.upgrade() else { return };
        check_all(&all);
    });
}

/// Each session Cue has running set right by what its host says now (#1206): one the host has ended, whose exit
/// never reached Cue, said to have exited; one the host no longer has at all, let go. A host whose connection is
/// down is left out (its sessions are set right once it's back: `back`), and each host is asked once.
pub(super) fn check_all(remotes: &Remotes) {
    let running: Vec<Arc<Remote>> = crate::locking::lock(remotes, "hosts: sessions").values().filter(|r| r.running.load(Ordering::SeqCst)).cloned().collect();
    let mut links: Vec<Arc<HostLink>> = vec![];
    for r in &running {
        if r.link.connected() && !links.iter().any(|l| Arc::ptr_eq(l, &r.link)) {
            links.push(r.link.clone());
        }
    }
    for link in links {
        // Asked with no lock held: a question to a host.
        let Ok(hello) = older_builds::hello(&link) else { continue };
        for r in running.iter().filter(|r| Arc::ptr_eq(&r.link, &link)) {
            match hello.sessions.iter().find(|s| s.session == r.host_id) {
                Some(info) => {
                    if r.match_host(info) {
                        r.drop_pending("its agent had stopped; send it again to start it");
                    }
                    // Not answered in time on a connection that then went on: given again (the host takes it once).
                    if r.waiting() {
                        r.flush();
                    }
                }
                None => {
                    eprintln!("cue: cue-host no longer has {}: its agent went with the host it ran on", r.host_id);
                    gone(remotes, r, "its agent stopped when cue-host did; send it again to start it");
                }
            }
        }
    }
}

/// Which of `links`' hosts runs the session `start` is for, if any. Err when one that may run it can't be asked now
/// (#2203): taken for not running there, a session in the middle of its work was started again beside itself. A new
/// session runs nowhere yet, and a host Cue is done with is never asked again: neither waits for an answer.
fn find_running(links: Vec<Arc<HostLink>>, start: &super::Start) -> Result<Option<(Arc<HostLink>, SessionInfo)>, String> {
    for l in links {
        match older_builds::hello(&l) {
            Ok(h) => {
                if let Some(info) = h.sessions.into_iter().find(|s| s.session == start.session_id() && s.running) {
                    return Ok(Some((l, info)));
                }
            }
            Err(e) if matches!(start, super::Start::Resume(_)) && l.comes_back() => return Err(e),
            Err(_) => {}
        }
    }
    Ok(None)
}

fn take_remote(remotes: &Remotes, session_id: &str) -> Option<Arc<Remote>> {
    let r = crate::locking::lock(remotes, "hosts: sessions").remove(session_id)?;
    r.link.unroute(&r.host_id);
    crate::locking::lock(&r.queue, "hosts: a session's queue").take();
    Some(r)
}

/// Every session on `link` let go. `gone`: its host went with them (it died): each still running is said to have
/// exited, so it shows paused and a message starts it on the current host.
fn let_go(remotes: &Remotes, link: &Arc<HostLink>, gone: bool) {
    let all: Vec<(String, Arc<Remote>)> = crate::locking::lock(remotes, "hosts: sessions").iter().filter(|(_, r)| Arc::ptr_eq(&r.link, link)).map(|(k, r)| (k.clone(), r.clone())).collect();
    for (id, r) in all {
        take_remote(remotes, &id);
        if gone {
            r.drop_pending("its agent stopped with the older cue-host it ran on; send it again to start it");
            if r.running.swap(false, Ordering::SeqCst) {
                r.driver.exited(None);
            }
        }
    }
}

/// Whether the host on `link` has records of its sessions here that Cue hasn't read.
fn unread(remotes: &Remotes, link: &Arc<HostLink>) -> bool {
    let all = on_link(remotes, link);
    older_builds::hello(link).is_ok_and(|h| h.sessions.iter().any(|s| all.iter().any(|r| r.host_id == s.session && r.seq() < s.last_seq)))
}

/// The older hosts looked at once: each that's gone, or runs nothing any more, let go (and stopped, and its folder
/// cleared). One out of reach is kept, its sessions with it (#2046). How many are left.
fn drain(old: &Olds, remotes: &Remotes) -> usize {
    // Asked outside the list's lock: each is a question to a host.
    let olds: Vec<OldHost> = crate::locking::lock(old, "hosts: older hosts").clone();
    for o in olds {
        let gone = match older_builds::standing(&o) {
            Standing::Busy | Standing::Away => continue,
            // What its sessions said last is still on its way here.
            Standing::Idle if unread(remotes, &o.link) => continue,
            Standing::Idle => false,
            Standing::Gone => true,
        };
        let link = o.link;
        let_go(remotes, &link, gone);
        let mut all = crate::locking::lock(old, "hosts: older hosts");
        if let Some(i) = all.iter().position(|o| Arc::ptr_eq(&o.link, &link)) {
            let o = all.remove(i);
            drop(all);
            eprintln!("cue: an older cue-host (pid {}) runs nothing any more: stopped", o.pid);
            older_builds::stop(&o);
        }
    }
    crate::locking::lock(old, "hosts: older hosts").len()
}

impl Hosted for Hosts {
    /// On this Mac through its host, or as Cue's own child while that can't be reached. On a machine through the
    /// host there, never anything else (why not, when it can't be reached); one the host there already runs under
    /// this id (Cue lost sight of it: the machine couldn't be reached when Cue started) is picked up, not started.
    fn start(&self, spec: &Spec, report: Report) -> Result<Started, String> {
        if !spec.machine.is_empty() {
            let link = self.machines.link(&spec.machine, &self.remotes)?;
            let _taking = Taking::turn(&self.taking, spec.start.session_id());
            // Cue picked it up just now, as this was on its way.
            if let Some(here) = self.running_here(spec.start.session_id()) {
                return Ok(here);
            }
            // On an older build's host too: Cue may have been updated while the machine was away (#2122).
            if let Some((l, info)) = find_running(self.links_on(&spec.machine)?, &spec.start)? {
                let back = self.pick_up(&l, info, spec, report)?.ok_or("it runs there, but Cue couldn't pick it up")?;
                (back.go)();
                return back.started.ok_or_else(|| "it ended as Cue picked it up".to_string());
            }
            // Its agent there takes what Cue starts it with, or Cue says what's wrong (agent_check.rs). The tests'
            // stand-in (`Program::At`) is no agent to ask about.
            if matches!(spec.program, super::Program::Agent) {
                super::agent_check::on_machine(&spec.machine, spec.agent)?;
            }
            return self.start_hosted(&link, spec, report);
        }
        let Some(link) = self.link() else { return launch::folder_there(spec).and_then(|()| self.direct.start(spec, report)) };
        // A host here already runs it (Cue lost sight of it: picked up from the wrong place at launch): picked up,
        // as on a machine, not refused as already running.
        if let Some((l, info)) = find_running(self.links(), &spec.start)? {
            let back = self.pick_up(&l, info, spec, report)?.ok_or("it runs here, but Cue couldn't pick it up")?;
            (back.go)();
            return back.started.ok_or_else(|| "it ended as Cue picked it up".to_string());
        }
        launch::folder_there(spec)?;
        self.start_hosted(&link, spec, report)
    }

    fn send(&self, session_id: &str, text: &str) -> Result<(), String> {
        match self.remote(session_id) {
            Some(r) => r.send_message(text),
            None => self.direct.send(session_id, text),
        }
    }

    fn answer(&self, session_id: &str, request_id: &str, answer: &Answer) -> Result<(), String> {
        match self.remote(session_id) {
            Some(r) => r.write_lines(&r.driver.answer(request_id, answer)?),
            None => self.direct.answer(session_id, request_id, answer),
        }
    }

    fn send_with_model(&self, session_id: &str, text: &str, model: &str) -> Result<(), String> {
        match self.remote(session_id) {
            Some(r) => r.send_with_model(text, model),
            None => self.direct.send_with_model(session_id, text, model),
        }
    }

    fn send_marked(&self, session_id: &str, text: &str, id: &str) -> Result<bool, String> {
        match self.remote(session_id) {
            Some(r) => r.send_marked(text, id),
            None => self.direct.send_marked(session_id, text, id),
        }
    }

    fn compact_overdue(&self, session_id: &str) -> Result<(), String> {
        match self.remote(session_id) {
            Some(r) => r.compact_overdue(),
            None => self.direct.compact_overdue(session_id),
        }
    }

    fn send_with_images(&self, session_id: &str, text: &str, images: &[super::Image], model: Option<&str>) -> Result<(), String> {
        match self.remote(session_id) {
            Some(r) => r.send_with_images(text, images, model),
            None => self.direct.send_with_images(session_id, text, images, model),
        }
    }

    fn interrupt(&self, session_id: &str) -> Result<(), String> {
        match self.remote(session_id) {
            Some(r) => r.write_lines(&r.driver.interrupt()),
            None => self.direct.interrupt(session_id),
        }
    }

    fn control(&self, session_id: &str, body: serde_json::Value) -> Result<serde_json::Value, String> {
        match self.remote(session_id) {
            Some(r) => {
                let limit = super::running::control_wait(&body);
                let asked = r.driver.control(body)?;
                r.write_now(&asked.lines)?;
                asked.answer(limit)
            }
            None => self.direct.control(session_id, body),
        }
    }

    fn connectors(&self, machine: &str) -> Result<Vec<(String, bool)>, String> {
        super::connectors::now(machine)
    }

    fn ask_reading(&self, session_id: &str) -> Result<super::running::Answers, String> {
        let r = self.remote(session_id).ok_or("no host runs it")?;
        let asked = r.driver.control(serde_json::json!({ "subtype": "mcp_status" }))?;
        r.write_now(&asked.lines)?;
        Ok(asked.to_come())
    }

    fn connected(&self, session_id: &str) -> bool {
        self.remote(session_id).is_none_or(|r| r.link.connected())
    }

    fn close(&self, session_id: &str) {
        self.close_dropping(session_id);
    }

    fn close_dropping(&self, session_id: &str) -> Vec<String> {
        match self.drop_remote(session_id) {
            Some(r) => r.close(),
            None => {
                self.direct.close(session_id);
                vec![]
            }
        }
    }

    /// A session a host runs keeps what's sent to it in the host's inbox until it's read; Cue's own children don't.
    fn keeps_inbox(&self, session_id: &str) -> bool {
        self.remote(session_id).is_some()
    }

    fn took(&self, session_id: &str, text: Option<&str>) {
        if let Some(r) = self.remote(session_id) {
            r.took(text);
        }
    }

    fn drop_message(&self, session_id: &str, id: &str) -> super::Dropped {
        self.remote(session_id).map_or(super::Dropped::NotThere, |r| r.drop_message(id))
    }

    /// Only one a host runs: Cue's own child keeps no inbox, so it's never looked at for not reading.
    fn up(&self, session_id: &str) -> super::Up {
        self.remote(session_id).map_or(super::Up::Unknown, |r| r.driver.up())
    }

    fn doing_was(&self, session_id: &str) -> String {
        self.remote(session_id).map_or_else(|| "no host runs it".into(), |r| r.driver.doing_was())
    }

    fn in_turn(&self, session_id: &str) -> bool {
        match self.remote(session_id) {
            Some(r) => r.running.load(Ordering::SeqCst) && r.driver.in_turn(),
            None => self.direct.in_turn(session_id),
        }
    }

    fn holding(&self, session_id: &str) -> bool {
        self.remote(session_id).is_some_and(|r| r.holding())
    }

    fn cancel_held(&self, session_id: &str, text: &str, id: &str) -> bool {
        self.remote(session_id).is_some_and(|r| r.cancel(text, id))
    }

    /// Whether its agent runs. While the host can't be reached that isn't known: it's taken as running, so
    /// nothing starts a second one beside it (a message to it is refused, saying why, until the host is back).
    fn running(&self, session_id: &str) -> bool {
        match self.remote(session_id) {
            Some(r) => !r.link.connected() || r.running.load(Ordering::SeqCst),
            None => self.direct.running(session_id),
        }
    }

    /// Cue quitting: the agents the hosts run go on (that's what they're for); only those run as Cue's own end.
    fn close_all(&self) {
        let all: Vec<String> = crate::locking::lock(&self.remotes, "hosts: sessions").keys().cloned().collect();
        for id in all {
            self.drop_remote(&id);
        }
        self.machines.shut_all();
        self.direct.close_all();
    }

    /// Only those run as Cue's own children: the hosts' go on without it.
    fn in_cue(&self) -> Vec<String> {
        self.direct.in_cue()
    }

    /// Those processes, of a Cue that's gone, still running on their own: not any host's (they're meant to run on).
    fn end_left(&self, pids: &[i32]) {
        let hosts: Vec<i32> = self.links().iter().filter_map(|l| older_builds::hello(l).ok()).flat_map(|h| h.sessions.into_iter().filter_map(|s| s.pid)).collect();
        let left: Vec<i32> = pids.iter().copied().filter(|p| !hosts.contains(p)).collect();
        self.direct.end_left(&left);
    }

    /// A session a host ran for an earlier Cue (this build's host or an older one), picked up: its current run's
    /// records up to where that Cue had read, read again with nothing reported. Then (`go`) each ask it still waits
    /// on reported again, and what came after, as it comes. None when no host has anything for it.
    /// Which host: the one Cue last read it on (its mark says), else one where it runs. Never an older host's ended
    /// run that the mark isn't for (#1383).
    fn reattach(&self, spec: &Spec, report: Report) -> Result<Option<Reattached>, String> {
        let Some(mark) = Cursor::find(&self.seen, spec.start.session_id()) else { return Ok(None) };
        let links = if spec.machine.is_empty() {
            self.link();
            self.links()
        } else {
            self.links_on(&spec.machine)?
        };
        let _taking = Taking::turn(&self.taking, spec.start.session_id());
        if !spec.machine.is_empty() && self.running_here(spec.start.session_id()).is_some() {
            return Ok(None);
        }
        let mut found: Vec<(Arc<HostLink>, SessionInfo)> = vec![];
        for l in links {
            let all = match older_builds::hello(&l) {
                Ok(h) => h.sessions,
                // Its machine dropped away again.
                Err(e) if !spec.machine.is_empty() => return Err(e),
                Err(_) => continue,
            };
            found.extend(all.into_iter().find(|s| s.session == mark.host_id).map(|info| (l, info)));
        }
        let at = found
            .iter()
            .position(|(l, _)| mark.on(&host_key(l)))
            .or_else(|| found.iter().position(|(l, i)| self.fits(&mark, l, i)))
            .or_else(|| found.iter().position(|(_, i)| i.running));
        let Some(at) = at else { return Ok(None) };
        let (link, info) = found.swap_remove(at);
        self.pick_up(&link, info, spec, report)
    }

    fn reach(&self, machine: &str) -> Result<(), String> {
        let link = self.machines.link(machine, &self.remotes)?;
        older_builds::hello(&link).map(|_| ())
    }

    /// Every session Cue knows has been picked up: what an older host still runs that no session of Cue's is (Cue
    /// forgot it) is closed, so the host can go; older hosts running nothing are stopped now, and the rest watched.
    fn settled(&self, left: &[String]) {
        // What a machine still to be heard from runs may be a session of Cue's.
        let left: Vec<String> = left.iter().filter_map(|m| crate::machines::get(m)).map(|m| m.host).collect();
        let olds: Vec<Arc<HostLink>> = crate::locking::lock(&self.old, "hosts: older hosts").iter().filter(|o| !left.iter().any(|h| o.on(h))).map(|o| o.link.clone()).collect();
        for link in olds {
            let ours: Vec<String> = on_link(&self.remotes, &link).iter().map(|r| r.host_id.clone()).collect();
            let theirs = older_builds::hello(&link).map(|h| h.sessions).unwrap_or_default();
            for s in theirs.into_iter().filter(|s| s.running && !ours.contains(&s.session)) {
                eprintln!("cue: closing {} on an older cue-host: no session of Cue's is it", s.session);
                let _ = link.request(json!({ "op": "close", "session": s.session }));
            }
        }
        if drain(&self.old, &self.remotes) > 0 {
            self.watch_old();
        }
    }

    /// Every agent on every host ended (each session shows it exited and comes back paused; your next message
    /// starts it on a fresh host), then the hosts themselves, by signal. For a host that misbehaves.
    fn restart_host(&self) -> Result<String, String> {
        let links = self.links();
        let mut ended = 0;
        for link in &links {
            let hello = older_builds::hello(link).ok();
            let running: Vec<String> = hello.iter().flat_map(|h| h.sessions.iter()).filter(|s| s.running).map(|s| s.session.clone()).collect();
            ended += running.len();
            // All at once: each takes a few seconds to end. Their exits are reported (not closed on purpose).
            let closing: Vec<_> = running.into_iter().map(|id| { let l = link.clone(); std::thread::spawn(move || l.request(json!({ "op": "close", "session": id }))) }).collect();
            for c in closing {
                let _ = c.join();
            }
            // Their exits handled before the host goes.
            let until = Instant::now() + Duration::from_secs(3);
            while on_link(&self.remotes, link).iter().any(|r| r.running.load(Ordering::SeqCst)) && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(50));
            }
            let_go(&self.remotes, link, true);
            link.shut();
            if let Some(h) = hello {
                older_builds::end_process(h.pid);
            }
        }
        crate::locking::lock(&self.old, "hosts: older hosts").retain(|o| o.machine.is_some());
        *crate::locking::lock(&self.link, "hosts: link") = None;
        *crate::locking::lock(&self.failed_at, "hosts: link tried") = None;
        Ok(match (links.len(), ended) {
            (0, _) => "cue-host wasn't running".into(),
            (_, 0) => "Restarted cue-host (nothing was running)".into(),
            (_, 1) => "Restarted cue-host: 1 session ended, and resumes with your next message".into(),
            (_, n) => format!("Restarted cue-host: {n} sessions ended, and each resumes with your next message"),
        })
    }

    /// The hosts, for Settings: reachable, how many sessions each runs, and how many run inside Cue.
    fn host_status(&self) -> Value {
        let count = |l: &HostLink| older_builds::hello(l).map(|h| h.sessions.iter().filter(|s| s.running).count()).unwrap_or(0);
        let current = crate::locking::lock(&self.link, "hosts: link").clone();
        let olds: Vec<(i32, Arc<HostLink>)> = crate::locking::lock(&self.old, "hosts: older hosts").iter().map(|o| (o.pid, o.link.clone())).collect();
        let older: Vec<Value> = olds.iter().map(|(pid, l)| json!({ "pid": pid, "running": count(l) })).collect();
        json!({
            "reachable": current.as_ref().is_some_and(|l| l.connected()),
            "build": cue_host::proto::BUILD,
            "running": current.as_deref().map_or(0, count),
            "older": older,
            "inside_cue": self.direct.in_cue().len(),
            "machines": self.machines.status(),
        })
    }
}
