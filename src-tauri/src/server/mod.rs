//! Unix-socket listener at <Cue's data folder>/cue.sock. Newline-delimited JSON, one connection per message
//! (an Ask connection stays open until it's answered). See PROTOCOL.md.

pub mod inbound;

use crate::hub::{Hub, Reply};
use crate::model::ClientMsg;
use crate::logs::transcript;
use inbound::{Outcome, Prompt};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};

/// Where Cue keeps everything: the standard place for a Mac app's data,
/// ~/Library/Application Support/dev.spacegrowth.cue. CUE_HOME overrides it (tests use that).
pub fn cue_dir() -> std::path::PathBuf {
    match std::env::var("CUE_HOME") {
        Ok(dir) => own_folder_kept_out(dir.into()),
        Err(_) => unset_home(),
    }
}

/// Where Cue keeps its data on this Mac, under the home folder `home`, when CUE_HOME doesn't say otherwise.
fn installed_dir_in(home: &std::path::Path) -> std::path::PathBuf {
    home.join("Library/Application Support/dev.spacegrowth.cue")
}

#[cfg(not(test))]
fn unset_home() -> std::path::PathBuf {
    installed_dir_in(std::path::Path::new(&std::env::var("HOME").unwrap_or_default()))
}

/// Tests: never your Cue's folder. CUE_HOME is process-wide and many tests set and unset it, so a test can find it
/// unset; it then gets a folder of this test process's own, not the one your running Cue listens and saves in.
#[cfg(test)]
fn unset_home() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("cue-test-home-{}", std::process::id()))
}

#[cfg(not(test))]
fn own_folder_kept_out(dir: std::path::PathBuf) -> std::path::PathBuf {
    dir
}

/// Tests: a CUE_HOME that is your Cue's own folder (by any path to it) is refused outright.
#[cfg(test)]
fn own_folder_kept_out(dir: std::path::PathBuf) -> std::path::PathBuf {
    let real = |p: &std::path::Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let home = crate::testing::sandbox::real_home();
    for own in [installed_dir_in(home), home.join(".cue")] {
        assert!(real(&dir) != real(&own), "a test's CUE_HOME is your own Cue's folder ({}): tests never use it", own.display());
    }
    dir
}

/// Before it moved to Application Support, Cue kept everything in ~/.cue. The first launch of a
/// newer Cue moves it all over (same disk, so it's renames, nothing copied). What stays behind in
/// ~/.cue: bin/ (the installer keeps forwarders there for sessions started before the move) and
/// cue.sock, now a link to the new socket so already-running Pi sessions still reach Cue.
/// Returns the old folder's path when it moved something, so saved image paths can be rewritten.
pub fn move_from_old_folder(old: &std::path::Path, new: &std::path::Path) -> Option<String> {
    if !old.is_dir() || new.join("cue.db").exists() {
        return None;
    }
    std::fs::create_dir_all(new).ok()?;
    let mut moved = false;
    for entry in std::fs::read_dir(old).ok()?.flatten() {
        let name = entry.file_name();
        if name == "bin" || name == "cue.sock" {
            continue;
        }
        let to = new.join(&name);
        if to.is_dir() {
            continue; // never merge folders blindly; leave it for a person to look at
        }
        moved |= std::fs::rename(entry.path(), &to).is_ok();
    }
    let sock = old.join("cue.sock");
    let _ = std::fs::remove_file(&sock);
    let _ = std::os::unix::fs::symlink(new.join("cue.sock"), &sock);
    moved.then(|| old.to_string_lossy().into_owned())
}

pub fn socket_path() -> std::path::PathBuf {
    cue_dir().join("cue.sock")
}

/// Whether a Cue answers on the socket at `path` (a socket file left by one that's gone answers nothing).
pub fn served_at(path: &std::path::Path) -> bool {
    std::os::unix::net::UnixStream::connect(path).is_ok()
}

/// Another Cue runs on this Cue's folder, and still does after up to `wait_ms` (one quitting, as for an install,
/// lets go of its socket by then). A second Cue there shares its database and its hosted sessions: it hears their
/// replies too, keeps its own copy of their chats, and its saves delete the messages the first one kept (#812).
pub fn another_cue_runs(wait_ms: u64) -> bool {
    let path = socket_path();
    let until = std::time::Instant::now() + Duration::from_millis(wait_ms);
    while served_at(&path) {
        if std::time::Instant::now() >= until {
            return true;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    false
}

pub async fn serve(hub: Arc<Hub>) -> std::io::Result<()> {
    let dir = cue_dir();
    crate::db::private_dir(&dir)?;
    let path = socket_path();
    // A second Cue would steal the socket from the first; refuse instead.
    if UnixStream::connect(&path).await.is_ok() {
        return Err(std::io::Error::new(std::io::ErrorKind::AddrInUse, "another Cue is already running"));
    }
    let _ = std::fs::remove_file(&path);
    let listener = bound_privately(&path)?;
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    }
    static SAID_FULL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    loop {
        let (stream, _) = listener.accept().await?;
        // Past the most at once, a connection is closed as it comes, nothing read or served: whatever opens
        // them by the hundred can't hold up the rest of Cue. Said once each time it fills.
        let Some(slot) = admit(&OPEN_CONNECTIONS, MAX_CONNECTIONS) else {
            if !SAID_FULL.swap(true, std::sync::atomic::Ordering::Relaxed) {
                eprintln!("cue: {MAX_CONNECTIONS} connections open at once: closing new ones until some end");
            }
            drop(stream);
            continue;
        };
        SAID_FULL.store(false, std::sync::atomic::Ordering::Relaxed);
        let hub = hub.clone();
        tokio::spawn(async move {
            let _slot = slot;
            let _ = handle(hub, stream).await;
        });
    }
}

/// The socket at `path`, bound with the umask at 077: the file is yours alone from the moment it's there,
/// never for an instant open to everyone on the Mac. The umask is the process's, so it's put back at once.
fn bound_privately(path: &std::path::Path) -> std::io::Result<UnixListener> {
    // SAFETY: umask only swaps the process's file-creation mask; it can't fail.
    let old = unsafe { libc::umask(0o077) };
    let bound = UnixListener::bind(path);
    unsafe { libc::umask(old) };
    bound
}

/// The most connections served at once. Each Ask waiting on you and each window's subscription holds one,
/// so it's well past what a busy day opens; it's there so a runaway client can't open them without end.
const MAX_CONNECTIONS: usize = 128;

/// Connections being served now (`admit`).
static OPEN_CONNECTIONS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// A connection's place among the `MAX_CONNECTIONS`: given back when it's dropped, however the connection ends.
struct Slot(&'static std::sync::atomic::AtomicUsize);

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, std::sync::atomic::Ordering::AcqRel);
    }
}

/// A place for one more connection, counted in `open`; None when `max` are open already.
fn admit(open: &'static std::sync::atomic::AtomicUsize, max: usize) -> Option<Slot> {
    if open.fetch_add(1, std::sync::atomic::Ordering::AcqRel) >= max {
        open.fetch_sub(1, std::sync::atomic::Ordering::AcqRel);
        return None;
    }
    Some(Slot(open))
}

async fn send(w: &mut tokio::net::unix::OwnedWriteHalf, v: Value) -> std::io::Result<()> {
    let mut s = v.to_string();
    s.push('\n');
    w.write_all(s.as_bytes()).await
}

/// `f` with the hub, on the blocking pool (ipc::with_hub): hub calls take the store's lock and read files,
/// and here, in a connection's task, they'd hold up every other connection served by the same worker.
async fn on_hub<R: Send + 'static>(hub: &Arc<Hub>, f: impl FnOnce(&Arc<Hub>) -> R + Send + 'static) -> std::io::Result<R> {
    crate::ipc::with_hub(hub, f).await.map_err(std::io::Error::other)
}

/// The hook fires before Claude writes the prompt to its transcript, and only the transcript says
/// who sent it, so look for up to ~3s: every 200 ms (each look a file read, on the blocking pool), 15
/// times at most. Not found (or Codex, which sends no id): count it as yours.
async fn settle_prompt(hub: Arc<Hub>, p: Prompt) {
    let mut said = None;
    for _ in 0..15 {
        let look = p.clone();
        said = crate::ipc::blocking(move || inbound::sender(&look)).await.ok().flatten();
        if said.is_some() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    let _ = on_hub(&hub, move |h| inbound::settle(h, p, said)).await;
}

/// The most one connection may send, in all: a message is a few KB, a reply with images a few MB.
/// Past it the connection just ends, so a client that never sends a newline can't grow Cue's memory.
const MAX_CONNECTION_BYTES: u64 = 64 << 20;

/// Who stands behind a process that sent a control message, from its parent walk.
#[derive(Debug, PartialEq)]
enum Behind {
    /// It, or one of its ancestors, is the process of the agent session `0`.
    Agent(String),
    /// Its walk passed Cue or a login shell (a terminal you opened), and no agent: you.
    You,
    /// Its walk ends at launchd (pid 1) without either: a process cut loose from whatever started it
    /// (`nohup … &`, `setsid`, a launchd job). An agent can start one and quit, so it isn't taken as you.
    Detached,
}

/// A process table row: its parent, and its name as `ps -o comm` gives it (a login shell's starts with "-").
type Procs = std::collections::HashMap<i32, (i32, String)>;

fn procs() -> Option<Procs> {
    let out = std::process::Command::new("/bin/ps").args(["-axo", "pid=,ppid=,comm="]).output().ok()?;
    out.status.success().then_some(())?;
    Some(String::from_utf8_lossy(&out.stdout).lines()
        .filter_map(|l| {
            let (pid, rest) = l.trim_start().split_once(char::is_whitespace)?;
            let (ppid, comm) = rest.trim_start().split_once(char::is_whitespace).unwrap_or((rest.trim(), ""));
            Some((pid.parse().ok()?, (ppid.parse().ok()?, comm.trim().to_string())))
        })
        .collect())
}

/// `peer`'s walk up `procs` to launchd: an agent anywhere on it wins (a login shell inside an agent's
/// terminal is still the agent's); else Cue (`me`) or a login shell on it makes it yours; else detached.
/// A peer not in the table (gone already) or a walk that breaks off counts as detached.
fn judge(peer: i32, me: i32, agents: &std::collections::HashMap<i32, String>, procs: &Procs) -> Behind {
    let mut yours = false;
    let mut pid = peer;
    for _ in 0..128 {
        if let Some(sid) = agents.get(&pid) {
            return Behind::Agent(sid.clone());
        }
        if pid <= 1 {
            break;
        }
        let Some((ppid, comm)) = procs.get(&pid) else { break };
        yours |= pid == me || comm.starts_with('-');
        pid = *ppid;
    }
    if yours { Behind::You } else { Behind::Detached }
}

/// Who is behind the connecting process (see Behind). Hooks and `cue-ctl` run as the agent's children;
/// Pi's extension is the agent itself. Unknown peer or no process table: detached, never yours.
fn behind(hub: &Hub, peer: Option<i32>) -> Behind {
    let Some(peer) = peer else { return Behind::Detached };
    let agents: std::collections::HashMap<i32, String> = hub.agent_pids().into_iter().map(|(sid, pid)| (pid, sid)).collect();
    match procs() {
        Some(p) => judge(peer, std::process::id() as i32, &agents, &p),
        None => Behind::Detached,
    }
}

/// Deciding, replying, sending to a session, stopping one, going to one: yours, never an agent's.
/// Any process of this user can reach the socket, and the agents Cue gates are such processes: one
/// that was talked into it (a page it read, a repo it opened) could otherwise allow its own command
/// or type into another session's terminal, itself or through a process it left running detached.
/// Why such a message is refused, if it is. (Not by the private test Cue, CUE_QUIET: its tests answer
/// their own asks, and run under an agent when an agent runs them.)
async fn refused_control(hub: &Arc<Hub>, msg: &ClientMsg, peer: Option<i32>) -> Option<String> {
    let control = matches!(msg, ClientMsg::Respond { .. } | ClientMsg::Reply { .. } | ClientMsg::SendTo { .. } | ClientMsg::Interrupt { .. } | ClientMsg::Focus { .. });
    if !control || std::env::var_os("CUE_QUIET").is_some() {
        return None;
    }
    match on_hub(hub, move |h| behind(h, peer)).await.unwrap_or(Behind::Detached) {
        Behind::You => None,
        Behind::Agent(sid) => Some(format!("sent from inside agent session {sid}")),
        Behind::Detached => Some("sent by a process detached from any terminal or Cue".to_string()),
    }
}

type Lines = tokio::io::Lines<BufReader<tokio::io::Take<tokio::net::unix::OwnedReadHalf>>>;
type Writer = tokio::net::unix::OwnedWriteHalf;

/// One connection: its first line parsed and applied (inbound.rs), then whatever that leaves it to do.
async fn handle(hub: Arc<Hub>, stream: UnixStream) -> std::io::Result<()> {
    let peer = stream.peer_cred().ok().and_then(|c| c.pid());
    let (r, mut w) = stream.into_split();
    let mut lines = BufReader::new(tokio::io::AsyncReadExt::take(r, MAX_CONNECTION_BYTES)).lines();
    let Some(first) = lines.next_line().await? else { return Ok(()) };
    let msg: ClientMsg = match serde_json::from_str(&first) {
        Ok(m) => m,
        Err(e) => return send(&mut w, json!({"type": "error", "error": e.to_string()})).await,
    };
    if let Some(why) = refused_control(&hub, &msg, peer).await {
        eprintln!("cue: refused a {}, {why} (pid {})", first.split('"').nth(3).unwrap_or("control message"), peer.unwrap_or(0));
        return send(&mut w, json!({"ok": false, "error": format!("refused: {why}; Cue takes this only from you")})).await;
    }
    // The state as last built needs no store and no file: answered here, not behind the blocking pool.
    if let (ClientMsg::List, Some(state)) = (&msg, hub.kept_state()) {
        return send(&mut w, state).await;
    }
    // So is the probe: counters only.
    if let ClientMsg::Probe = msg {
        return send(&mut w, inbound::probe()).await;
    }
    // A control message is told why its hub call never ran; anything else just ends.
    let tells = matches!(msg, ClientMsg::Focus { .. } | ClientMsg::Reply { .. } | ClientMsg::SendTo { .. } | ClientMsg::Interrupt { .. });
    let outcome = match on_hub(&hub, move |h| inbound::apply(h, msg, peer)).await {
        Ok(o) => o,
        Err(e) if tells => return send(&mut w, inbound::told(Err(e))).await,
        Err(e) => return Err(e),
    };
    match outcome {
        Outcome::Quiet => Ok(()),
        Outcome::Say(v) => send(&mut w, v).await,
        Outcome::Asked { id, answer } => await_answer(hub, id, answer, &mut w, &mut lines).await,
        Outcome::Settle(p) => {
            tokio::spawn(settle_prompt(hub, p));
            Ok(())
        }
        Outcome::Subscribed { session_id, n, messages } => serve_subscription(hub, session_id, n, messages, &mut w, &mut lines).await,
    }
}

/// An Ask, queued as `id`: its answer to the client, or the request finished when the client gives up or
/// got its answer somewhere else.
async fn await_answer(hub: Arc<Hub>, id: String, rx: tokio::sync::oneshot::Receiver<Reply>, w: &mut Writer, lines: &mut Lines) -> std::io::Result<()> {
    // The agent can give up before it even hears back: then the request is gone, not pending forever.
    if send(w, json!({"type": "queued", "id": id})).await.is_err() {
        return on_hub(&hub, move |h| inbound::gone(h, &id)).await;
    }
    tokio::select! {
        reply = rx => match reply {
            Ok(Reply::Decision(d)) => {
                let mut v = serde_json::to_value(&d).unwrap_or_default();
                v["type"] = json!("decision");
                send(w, v).await?;
            }
            Ok(Reply::Cancel(reason)) => send(w, json!({"type": "cancel", "reason": reason})).await?,
            Err(_) => {}
        },
        line = lines.next_line() => {
            // The client spoke again (it got answered in its own terminal) or hung up.
            let said = line.ok().flatten().and_then(|l| serde_json::from_str::<ClientMsg>(&l).ok());
            on_hub(&hub, move |h| inbound::ask_ended(h, &id, said)).await?;
        }
    }
    Ok(())
}

/// A session that takes replies directly (Pi): Cue's messages for it go down this connection until either
/// side hangs up; its commands, sent again on it, are kept.
async fn serve_subscription(hub: Arc<Hub>, sid: String, n: u64, mut rx: tokio::sync::mpsc::UnboundedReceiver<Value>, w: &mut Writer, lines: &mut Lines) -> std::io::Result<()> {
    loop {
        tokio::select! {
            msg = rx.recv() => match msg {
                Some(msg) => send(w, msg).await?,
                None => break,
            },
            line = lines.next_line() => match line {
                // The session's commands again (Refresh asked for them); anything else said here is ignored.
                Ok(Some(l)) => if let Ok(ClientMsg::Commands { commands }) = serde_json::from_str::<ClientMsg>(&l) {
                    let sid = sid.clone();
                    on_hub(&hub, move |h| inbound::set_commands(h, &sid, &commands)).await?;
                },
                _ => break,
            },
        }
    }
    on_hub(&hub, move |h| h.unsubscribe(&sid, n)).await
}

pub(crate) fn alive(pid: i32) -> bool {
    // Signal 0: existence check only. EPERM still means the process exists.
    unsafe { libc::kill(pid, 0) == 0 || *libc::__error() == libc::EPERM }
}

/// Once a second: clear Claude requests answered in the terminal, and anything whose agent died. Each tick's
/// work (the hub's store, transcripts, `kill -0`) on the blocking pool.
pub async fn watch(hub: Arc<Hub>) {
    let mut every = tokio::time::interval(Duration::from_millis(1000));
    let mut n: u64 = 0;
    loop {
        every.tick().await;
        n += 1;
        let usage = n % 10 == 0;
        let _ = on_hub(&hub, move |h| tick(h, usage)).await;
    }
}

/// One of the watcher's ticks: what each working session is doing, the gone and the answered cleared,
/// and (`usage`, every tenth) the usage and the turns that ended without a word.
pub(crate) fn tick(h: &Hub, usage: bool) {
    h.refresh_activity();
    settle_the_gone(h);
    // Teammates gone quiet (hub/team.rs): seen to once a quiet stretch.
    h.team_quiet_tick();
    // Desk items whose holder is stuck mid-turn (desk/hub/stall/stuck.rs): its lead told once a stuck spell.
    h.desk_stuck_tick();
    // Loops' clocks and schedules (hub/loops/).
    h.loops_each_second();
    if usage {
        h.usage_tick();
    }
}

/// Sessions and requests whose agent exited, gone; Claude requests its transcript shows answered, finished.
fn settle_the_gone(hub: &Hub) {
    for (sid, pid) in hub.session_pids() {
        if pid > 0 && !alive(pid) {
            hub.drop_session(&sid);
        }
    }
    // A hosted session's asks: its session finishes them when Claude exits, and only Cue answers them (it has
    // no terminal), so neither a dead process nor its transcript is theirs to settle here.
    for it in hub.pending().into_iter().filter(|i| !i.origin.hosted) {
        if let Some(pid) = it.origin.agent_pid {
            if pid > 0 && !alive(pid) {
                if it.kind == "waiting" {
                    hub.remove_waiting(&it.id);
                } else {
                    hub.finish(&it.id, "gone", "session ended");
                }
                continue;
            }
        }
        if it.kind == "waiting" || it.origin.harness != "claude" || it.origin.transcript_path.is_empty() {
            continue;
        }
        let path = &it.origin.transcript_path;
        let tool_use_id = match &it.tool_use_id {
            Some(t) => t.clone(),
            None => match transcript::find_tool_use_id(path, it.scan_from, &it.tool_name, &it.tool_input) {
                Some(t) => {
                    hub.set_tool_use_id(&it.id, t.clone());
                    t
                }
                None => continue,
            },
        };
        if transcript::has_result(path, it.scan_from, &tool_use_id) {
            hub.finish(&it.id, "answered_elsewhere", "answered in the terminal");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncReadExt;

    /// No more than the most are let in at once; one ending lets the next in.
    #[test]
    fn connections_past_the_most_are_turned_away_until_one_ends() {
        static OPEN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let held: Vec<Slot> = (0..3).map(|_| admit(&OPEN, 3).expect("room for three")).collect();
        assert!(admit(&OPEN, 3).is_none(), "a fourth is turned away");
        assert_eq!(OPEN.load(std::sync::atomic::Ordering::Relaxed), 3, "and isn't counted");
        drop(held.into_iter().next());
        assert!(admit(&OPEN, 3).is_some(), "one ended: room again");
        assert_eq!(OPEN.load(std::sync::atomic::Ordering::Relaxed), 2, "the new one, dropped already, gave its place back");
    }

    /// The socket is yours alone, and binding it leaves the process's umask as it was.
    #[test]
    fn the_socket_is_bound_yours_alone() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("cue-sock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("s.sock");
        let before = unsafe { libc::umask(0o022) };
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let _listener = rt.block_on(async { bound_privately(&path).unwrap() });
        let after = unsafe { libc::umask(before) };
        assert_eq!(after, 0o022, "umask put back");
        let mode = std::fs::symlink_metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode & 0o077, 0, "nobody else can reach it: {mode:o}");
        std::fs::remove_dir_all(&dir).ok();
    }

    fn table(rows: &[(i32, i32, &str)]) -> Procs {
        rows.iter().map(|&(pid, ppid, comm)| (pid, (ppid, comm.to_string()))).collect()
    }

    /// A control message's sender, by its parent walk (#1041): an agent anywhere above it is refused, even
    /// past a login shell; Cue or a login shell with no agent is you; a walk to launchd past neither is a
    /// detached process and refused, as is one already gone.
    #[test]
    fn a_control_sender_is_you_only_through_cue_or_a_login_shell_outside_any_agent() {
        let procs = table(&[
            (1, 0, "/sbin/launchd"),
            (100, 1, "/Applications/Cue.app/Contents/MacOS/cue"),
            (110, 100, "/bin/sh"),
            (200, 1, "/usr/bin/login"),
            (210, 200, "-zsh"),
            (220, 210, "/usr/local/bin/cue-ctl"),
            (300, 210, "claude"),
            (310, 300, "-zsh"),
            (320, 310, "cue-ctl"),
            (400, 1, "cue-ctl"),
            (410, 1, "/bin/sh"),
            (420, 410, "cue-ctl"),
        ]);
        let agents: std::collections::HashMap<i32, String> = [(300, "s1".to_string())].into();
        assert_eq!(judge(110, 100, &agents, &procs), Behind::You, "Cue's own child");
        assert_eq!(judge(220, 100, &agents, &procs), Behind::You, "a terminal you opened");
        assert_eq!(judge(320, 100, &agents, &procs), Behind::Agent("s1".into()), "a login shell inside an agent is the agent's");
        assert_eq!(judge(300, 100, &agents, &procs), Behind::Agent("s1".into()), "the agent itself");
        assert_eq!(judge(400, 100, &agents, &procs), Behind::Detached, "re-parented to launchd");
        assert_eq!(judge(420, 100, &agents, &procs), Behind::Detached, "a detached shell's child");
        assert_eq!(judge(999, 100, &agents, &procs), Behind::Detached, "gone before the walk");
    }

    /// A real process cut loose from its parent (the shell that started it in the background quit, so
    /// launchd took it over) is detached, with no agent known at all (#1041).
    #[test]
    fn a_re_parented_process_is_detached() {
        let out = std::process::Command::new("/bin/sh").args(["-c", "sleep 30 >/dev/null 2>&1 & echo $!"]).output().unwrap();
        let pid: i32 = String::from_utf8_lossy(&out.stdout).trim().parse().unwrap();
        let mut seen = None;
        for _ in 0..50 {
            let p = procs().expect("the process table");
            if p.get(&pid).map(|r| r.0) == Some(1) {
                seen = Some(judge(pid, std::process::id() as i32, &Default::default(), &p));
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        unsafe { libc::kill(pid, libc::SIGTERM) };
        assert_eq!(seen, Some(Behind::Detached), "launchd took it over and nothing above it is Cue or a login shell");
    }

    /// A Cue listening on a folder's socket is seen there; the socket file it left once gone is not (#812).
    #[test]
    fn a_cue_on_the_folder_is_seen_by_its_socket_and_a_left_socket_file_is_not() {
        let dir = std::env::temp_dir().join(format!("cue-served-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cue.sock");
        let _ = std::fs::remove_file(&path);
        assert!(!served_at(&path), "no socket: nobody runs there");
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        assert!(served_at(&path), "a Cue listening there is seen");
        drop(listener);
        assert!(path.exists(), "its socket file stays behind");
        assert!(!served_at(&path), "a socket file nobody listens on isn't a running Cue");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// One connection served (as `serve` does), and its client end.
    fn connect(hub: &Arc<Hub>) -> UnixStream {
        let (server, client) = UnixStream::pair().unwrap();
        tokio::spawn(handle(hub.clone(), server));
        client
    }

    /// Everything the connection says until it closes, if it closes within `ms`.
    async fn said(mut c: UnixStream, ms: u64) -> Option<String> {
        let mut out = String::new();
        tokio::time::timeout(Duration::from_millis(ms), c.read_to_string(&mut out)).await.ok()?.ok()?;
        Some(out)
    }

    /// One async worker, as a busy Cue's pool can be: a connection whose hub call waits on the store (another
    /// thread holds it) waits off that worker, so another client is still answered meanwhile.
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn a_client_is_answered_while_another_clients_hub_call_waits_on_the_store() {
        let dir = std::env::temp_dir().join(format!("cue-serve-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _g = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("CUE_HOME", &dir);
        crate::db::reset();
        let hub = Arc::new(Hub::new(None));
        let _ = hub.state();
        let (held_tx, held) = std::sync::mpsc::channel();
        let (go, release) = std::sync::mpsc::channel::<()>();
        let h = hub.clone();
        let holder = std::thread::spawn(move || h.hold_store(held_tx, release));
        held.recv().unwrap();
        // A session's cost: a hub call, waiting on the store.
        let mut slow = connect(&hub);
        slow.write_all(b"{\"type\":\"usage\",\"session_id\":\"s1\",\"cost\":1.5}\n").await.unwrap();
        // Another client asks for the state meanwhile. Timed by the wall clock, not the runtime's: with its one
        // worker stuck, the runtime's own timers wouldn't fire either.
        let mut other = connect(&hub);
        other.write_all(b"{\"type\":\"list\"}\n").await.unwrap();
        let t0 = std::time::Instant::now();
        let answer = said(other, 4000).await;
        let took = t0.elapsed();
        go.send(()).unwrap();
        holder.join().unwrap();
        let slow_done = said(slow, 3000).await;
        let answer = answer.expect("answered");
        assert!(took < Duration::from_secs(1), "answered while the other connection's hub call waits, not after: {took:?}");
        let v: Value = serde_json::from_str(answer.trim()).unwrap();
        assert!(v["items"].is_array(), "{answer}");
        assert_eq!(slow_done.as_deref(), Some(""), "the slow one finishes once the store is free");
    }
}
