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
        let (stream, _) = accepted(|| listener.accept()).await;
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

/// The next connection `accept` gives. A failed accept (too many files open, say) doesn't end the server, which
/// would leave every hook and `cue` command unanswered until Cue restarts: it's said once, then tried again
/// after a short pause until one comes, as the host's own loop does.
async fn accepted<S, Fut>(mut accept: impl FnMut() -> Fut) -> S
where
    Fut: std::future::Future<Output = std::io::Result<S>>,
{
    let mut said = false;
    loop {
        match accept().await {
            Ok(s) => return s,
            Err(e) => {
                if !std::mem::replace(&mut said, true) {
                    eprintln!("cue: accepting a connection failed: {e}; trying again");
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }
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

/// Who stands behind a process that sent a message, from its parent walk.
#[derive(Debug, PartialEq)]
enum Behind {
    /// Cue itself: its own code talking to its own socket (a machine's events, handed over as the Mac's hook would).
    Cue,
    /// It, or one of its ancestors, is the process of the agent session `0`.
    Agent(String),
    /// Something Cue started (a check, a step, a run): it runs what a project's files say, which its items' agents
    /// write, so it's never taken as you.
    CueRun,
    /// Its walk passed a terminal app you opened (by its signed program, not by any name a process can give itself),
    /// and no agent: you.
    You,
    /// Its walk ends at launchd (pid 1) without either: a process cut loose from whatever started it (`nohup … &`,
    /// `setsid`, a tmux server, a launchd job). An agent can start one and quit, so it isn't taken as you.
    Detached,
}

/// `peer`'s walk up through `parent` to launchd. Cue itself is Cue; an agent anywhere on the walk wins; Cue above it
/// makes it something Cue runs; else a terminal app (`terminal`) on it makes it yours; else detached. A peer gone
/// already, or a walk that breaks off, counts as detached.
fn judge(peer: i32, me: i32, agents: &std::collections::HashMap<i32, String>, parent: &dyn Fn(i32) -> Option<i32>, terminal: &dyn Fn(i32) -> bool) -> Behind {
    if peer == me {
        return Behind::Cue;
    }
    let mut yours = false;
    let mut pid = peer;
    for _ in 0..128 {
        if let Some(sid) = agents.get(&pid) {
            return Behind::Agent(sid.clone());
        }
        if pid == me {
            return Behind::CueRun;
        }
        if pid <= 1 {
            break;
        }
        let Some(ppid) = parent(pid) else { break };
        yours |= terminal(pid);
        pid = ppid;
    }
    if yours { Behind::You } else { Behind::Detached }
}

/// `peer` and its ancestors up to launchd, through `parent`.
fn walk(peer: i32, parent: &dyn Fn(i32) -> Option<i32>) -> Vec<i32> {
    let mut chain = vec![peer];
    let mut pid = peer;
    while pid > 1 && chain.len() < 128 {
        let Some(p) = parent(pid) else { break };
        chain.push(p);
        pid = p;
    }
    chain
}

/// A process's parent, from the kernel (never a name or a table a process could write to).
#[cfg(target_os = "macos")]
fn parent_of(pid: i32) -> Option<i32> {
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as i32;
    // SAFETY: proc_pidinfo fills at most `size` bytes of `info`, a local of that size.
    let n = unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, &mut info as *mut _ as *mut libc::c_void, size) };
    (n == size).then_some(info.pbi_ppid as i32)
}

#[cfg(not(target_os = "macos"))]
fn parent_of(pid: i32) -> Option<i32> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    stat.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse().ok()
}

/// The program a process runs, from the kernel (a process sets its own argv[0], never this).
#[cfg(target_os = "macos")]
fn program_of(pid: i32) -> Option<String> {
    let mut buf = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: proc_pidpath writes at most the buffer's size into it.
    let n = unsafe { libc::proc_pidpath(pid, buf.as_mut_ptr() as *mut libc::c_void, buf.len() as u32) };
    (n > 0).then(|| String::from_utf8_lossy(&buf[..n as usize]).into_owned())
}

/// The terminal apps whose windows count as you: each program's path, and what its code signature must say (Apple's
/// own Terminal; iTerm2 signed by its developer). A copy elsewhere, or one re-signed by anyone else, isn't one.
#[cfg(target_os = "macos")]
const TERMINALS: [(&str, &str); 2] = [
    ("/Terminal.app/Contents/MacOS/Terminal", "identifier \"com.apple.Terminal\" and anchor apple"),
    ("/iTerm.app/Contents/MacOS/iTerm2", "identifier \"com.googlecode.iterm2\" and anchor apple generic and certificate leaf[subject.OU] = H7V7XYVQ7D"),
];

/// Whether process `pid` is a terminal app you opened: one of TERMINALS, its running code checked against its signature.
#[cfg(target_os = "macos")]
fn terminal_app(pid: i32) -> bool {
    use security_framework::os::macos::code_signing::{Flags, GuestAttributes, SecCode, SecRequirement};
    let Some(program) = program_of(pid) else { return false };
    let Some((_, req)) = TERMINALS.iter().find(|(end, _)| program.ends_with(end)) else { return false };
    let mut attrs = GuestAttributes::new();
    attrs.set_pid(pid);
    let (Ok(code), Ok(req)) = (SecCode::copy_guest_with_attribues(None, &attrs, Flags::NONE), req.parse::<SecRequirement>()) else { return false };
    code.check_validity(Flags::NONE, &req).is_ok()
}

#[cfg(not(target_os = "macos"))]
fn terminal_app(_pid: i32) -> bool {
    false
}

/// Who is behind the connecting process (see Behind). Hooks and `cue-ctl` run as the agent's children;
/// Pi's extension is the agent itself. Unknown peer: detached, never yours.
fn behind(hub: &Hub, peer: Option<i32>) -> Behind {
    let Some(peer) = peer else { return Behind::Detached };
    let agents: std::collections::HashMap<i32, String> = hub.agent_pids().into_iter().map(|(sid, pid)| (pid, sid)).collect();
    judge(peer, std::process::id() as i32, &agents, &parent_of, &terminal_app)
}

/// Deciding, replying, sending to a session, stopping one, going to one: yours, never an agent's.
/// Any process of this user can reach the socket, and the agents Cue gates are such processes: one
/// that was talked into it (a page it read, a repo it opened) could otherwise allow its own command
/// or type into another session's terminal, itself, through a check or step Cue runs from its project's
/// files, or through a process it left running detached. A Desk card (a landing, a push, old copies, a
/// lead's question) is answered in Cue's window only, never here.
/// Why such a message is refused, if it is. (The private test Cue, CUE_QUIET, takes the rest from anyone: its tests
/// answer their own asks, and run under an agent when an agent runs them. Never a Desk card, even there (#1294).)
async fn refused_control(hub: &Arc<Hub>, msg: &ClientMsg, peer: Option<i32>) -> Option<String> {
    let control = matches!(msg, ClientMsg::Respond { .. } | ClientMsg::Reply { .. } | ClientMsg::SendTo { .. } | ClientMsg::Interrupt { .. } | ClientMsg::Focus { .. });
    if !control {
        return None;
    }
    if let ClientMsg::Respond { id, .. } = msg {
        let id = id.clone();
        if on_hub(hub, move |h| h.get(&id).is_some_and(|i| i.desk)).await.unwrap_or(true) {
            return Some("a Desk card is answered in Cue's window".to_string());
        }
    }
    if std::env::var_os("CUE_QUIET").is_some() {
        return None;
    }
    match on_hub(hub, move |h| behind(h, peer)).await.unwrap_or(Behind::Detached) {
        Behind::You | Behind::Cue => None,
        Behind::Agent(sid) => Some(format!("sent from inside agent session {sid}")),
        Behind::CueRun => Some("sent by something Cue runs (a check or a step)".to_string()),
        Behind::Detached => Some("sent by a process detached from any terminal or Cue".to_string()),
    }
}

/// Why an Ask, Event or Guard is refused, if it is: it must come from the session it names. Its agent's pid, when it
/// says one, is on the sender's walk; a session Cue knows with a live agent is spoken for by that agent only; a
/// machine's session only through Cue itself (it hands those over). So a process can't post a card under another
/// session's name for you to approve. (Not by the private test Cue, CUE_QUIET, whose tests speak for made-up sessions.)
async fn refused_origin(hub: &Arc<Hub>, msg: &ClientMsg, peer: Option<i32>) -> Option<String> {
    let (ClientMsg::Ask { origin, .. } | ClientMsg::Event { origin, .. } | ClientMsg::Guard { origin, .. }) = msg else { return None };
    let peer = peer?;
    if std::env::var_os("CUE_QUIET").is_some() || peer == std::process::id() as i32 {
        return None;
    }
    if !origin.machine.is_empty() {
        return Some("a machine's session is heard only through Cue".to_string());
    }
    let (sid, claimed) = (origin.session_id.clone(), origin.agent_pid.filter(|p| *p > 1));
    let known = on_hub(hub, move |h| h.agent_pids().into_iter().filter(|(s, _)| *s == sid).map(|(_, p)| p).collect::<Vec<_>>()).await.unwrap_or_default();
    let chain = crate::ipc::blocking(move || walk(peer, &parent_of)).await.unwrap_or_default();
    origin_mismatch(&chain, claimed, &known, &alive)
}

/// `refused_origin`'s test, on the sender's walk `chain`: the pid it `claimed` for its agent, and the agent pids Cue
/// `known`s for the session it named (`live`: still running).
fn origin_mismatch(chain: &[i32], claimed: Option<i32>, known: &[i32], live: &dyn Fn(i32) -> bool) -> Option<String> {
    if let Some(p) = claimed.filter(|p| !chain.contains(p)) {
        return Some(format!("its agent ({p}) isn't the process that sent it"));
    }
    if !known.is_empty() && !known.iter().any(|p| chain.contains(p)) && known.iter().any(|p| *p > 1 && live(*p)) {
        return Some("it names a session whose agent didn't send it".to_string());
    }
    None
}

/// What `List` gives a sender: everything for you or Cue; for an agent only its own session's cards, and for anything
/// else (something Cue runs, a detached process) none, so one session can't read what the others are doing.
fn listed_for(state: Value, behind: &Behind) -> Value {
    let own = match behind {
        Behind::You | Behind::Cue => return state,
        Behind::Agent(sid) => Some(sid.as_str()),
        _ => None,
    };
    let mine = |key: &str| -> Value {
        state[key].as_array().map(|xs| xs.iter().filter(|i| own.is_some_and(|s| i["origin"]["session_id"].as_str() == Some(s))).cloned().collect::<Vec<_>>()).unwrap_or_default().into()
    };
    json!({"items": mine("items"), "history": mine("history"), "trimmed": true})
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
    if let Some(why) = refused_origin(&hub, &msg, peer).await {
        eprintln!("cue: refused a {}, {why} (pid {})", first.split('"').nth(3).unwrap_or("message"), peer.unwrap_or(0));
        return send(&mut w, json!({"ok": false, "error": format!("refused: {why}")})).await;
    }
    // The state, trimmed for a sender other than you (listed_for). As last built it needs no store and no file:
    // answered here, not behind the blocking pool.
    if let ClientMsg::List = msg {
        let quiet = std::env::var_os("CUE_QUIET").is_some() || peer == Some(std::process::id() as i32);
        let who = if quiet { Behind::Cue } else { on_hub(&hub, move |h| behind(h, peer)).await.unwrap_or(Behind::Detached) };
        let state = match hub.kept_state() {
            Some(s) => s,
            None => on_hub(&hub, |h| h.state()).await?,
        };
        return send(&mut w, listed_for(state, &who)).await;
    }
    // So is the probe: counters only.
    if let ClientMsg::Probe = msg {
        return send(&mut w, inbound::probe()).await;
    }
    // A control message is told why its hub call never ran; anything else just ends.
    let tells = matches!(msg, ClientMsg::Focus { .. } | ClientMsg::Reply { .. } | ClientMsg::SendTo { .. } | ClientMsg::Interrupt { .. });
    let question = QuestionLog::of(&msg);
    let outcome = match on_hub(&hub, move |h| inbound::apply(h, msg, peer)).await {
        Ok(o) => o,
        Err(e) if tells => return send(&mut w, inbound::told(Err(e))).await,
        Err(e) => return Err(e),
    };
    match outcome {
        Outcome::Quiet => Ok(()),
        Outcome::Say(v) => {
            question.said(if v["type"] == "pass" { "nothing to ask: it goes on" } else { "refused" });
            send(&mut w, v).await
        }
        Outcome::Asked { id, answer } => await_answer(hub, id, answer, &mut w, &mut lines, question).await,
        Outcome::Settle(p) => {
            tokio::spawn(settle_prompt(hub, p));
            Ok(())
        }
        Outcome::Subscribed { session_id, n, messages } => serve_subscription(hub, session_id, n, messages, &mut w, &mut lines).await,
    }
}

/// asks.log's lines about one question (a permission, a step Ask me before checks), from here or another machine: when
/// it came and each thing that became of it, so one that seems lost can be traced (#2079). Never the command: it can
/// hold a secret. The answer's way back to a machine is in machines.log (machines/hooks/answers.rs).
struct QuestionLog {
    /// "" for a message that's no question: nothing is written.
    who: String,
    came_ms: u64,
}

impl QuestionLog {
    fn of(msg: &ClientMsg) -> QuestionLog {
        let who = match msg {
            ClientMsg::Ask { origin, kind, tool_name, .. } => question_line(origin, kind, tool_name),
            ClientMsg::Guard { origin, tool_name, .. } => question_line(origin, "guard", tool_name),
            _ => String::new(),
        };
        QuestionLog { who, came_ms: crate::model::now_ms() }
    }

    fn said(&self, what: &str) {
        if self.who.is_empty() {
            return;
        }
        let now = crate::model::now_ms();
        crate::send_timing::write_in("asks.log", &format!("{} {} {what}, {} ms after it came", crate::send_timing::stamp(now), self.who, now.saturating_sub(self.came_ms)));
    }
}

fn question_line(origin: &crate::model::Origin, kind: &str, tool: &str) -> String {
    let at = if origin.machine.is_empty() { "here" } else { &origin.machine };
    format!("{at} {} {kind} {tool}:", origin.session_id.get(..8).unwrap_or(&origin.session_id))
}

/// An Ask, queued as `id`: its answer to the client, or the request finished when the client gives up or
/// got its answer somewhere else.
async fn await_answer(hub: Arc<Hub>, id: String, rx: tokio::sync::oneshot::Receiver<Reply>, w: &mut Writer, lines: &mut Lines, question: QuestionLog) -> std::io::Result<()> {
    question.said(&format!("waits as {id}"));
    // The agent can give up before it even hears back: then the request is gone, not pending forever.
    if send(w, json!({"type": "queued", "id": id})).await.is_err() {
        return on_hub(&hub, move |h| inbound::gone(h, &id)).await;
    }
    tokio::select! {
        reply = rx => match reply {
            Ok(Reply::Decision(d)) => {
                let mut v = serde_json::to_value(&d).unwrap_or_default();
                v["type"] = json!("decision");
                question.said(&format!("{id} answered: {}", v["behavior"].as_str().unwrap_or("?")));
                send(w, v).await?;
            }
            Ok(Reply::Cancel(reason)) => {
                question.said(&format!("{id} closed: {reason}"));
                send(w, json!({"type": "cancel", "reason": reason})).await?
            }
            Err(_) => {}
        },
        line = lines.next_line() => {
            // The client spoke again (it got answered in its own terminal) or hung up.
            question.said(&format!("{id}: its hook left (answered in its terminal, or gone)"));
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
    let exists = unsafe { libc::kill(pid, 0) == 0 };
    exists || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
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
    // A machine that slept (slept.rs): found first, so nothing below takes its sleep for silence.
    let woke = crate::slept::note();
    if woke {
        h.changed();
    }
    // No way through to an agent's service, or back (hub/no_link.rs); this Mac's network, and its waking.
    h.no_link_tick(woke);
    h.refresh_activity();
    settle_the_gone(h);
    // Sessions on a machine that was away as Cue started (hub/out_of_reach.rs): picked up once it answers.
    h.out_of_reach_tick();
    // Teammates gone quiet (hub/team.rs): seen to once a quiet stretch.
    h.team_quiet_tick();
    // Desk items whose holder is stuck mid-turn (desk/hub/stall/stuck.rs): its lead told once a stuck spell.
    h.desk_stuck_tick();
    // Desk items whose work was merged before their session said DONE (desk/hub/stall/merged_early.rs): moved on.
    h.desk_merged_tick();
    // Carried preview ports whose item is done (desk/preview.rs).
    h.desk_preview_tick();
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

    /// Accepts that fail don't end the server: it waits a little and takes the next connection that comes.
    #[test]
    fn a_failed_accept_is_tried_again_not_the_end() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
        let mut tries = 0;
        let started = std::time::Instant::now();
        let got = rt.block_on(accepted(|| {
            tries += 1;
            let now = tries;
            async move {
                if now <= 2 {
                    Err(std::io::Error::from_raw_os_error(libc::EMFILE))
                } else {
                    Ok(now)
                }
            }
        }));
        assert_eq!(got, 3, "the third accept's connection is served");
        assert_eq!(tries, 3, "after two failed ones");
        assert!(started.elapsed() >= Duration::from_millis(200), "with a pause after each failure");
    }

    /// No more than the most are let in at once; one ending lets the next in.
    #[test]
    fn connections_past_the_most_are_turned_away_until_one_ends() {
        static OPEN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let mut held: Vec<Slot> = (0..3).map(|_| admit(&OPEN, 3).expect("room for three")).collect();
        assert!(admit(&OPEN, 3).is_none(), "a fourth is turned away");
        assert_eq!(OPEN.load(std::sync::atomic::Ordering::Relaxed), 3, "and isn't counted");
        drop(held.remove(0));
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

    /// A parent table for `judge`: (pid, parent).
    fn parents(rows: &[(i32, i32)]) -> impl Fn(i32) -> Option<i32> {
        let t: std::collections::HashMap<i32, i32> = rows.iter().copied().collect();
        move |pid| t.get(&pid).copied()
    }

    /// A control message's sender, by its parent walk (#1041, #1165): an agent anywhere above it is refused, even
    /// past a terminal app; a terminal app with no agent is you; whatever Cue runs (a check, a step) is never you;
    /// a walk to launchd past neither is a detached process and refused, as is one already gone. Cue itself is Cue.
    #[test]
    fn a_control_sender_is_you_only_through_a_terminal_app_outside_any_agent_and_never_through_cue() {
        let parent = parents(&[
            (100, 1),   // Cue
            (110, 100), // a check Cue runs
            (111, 110), // what the check started
            (200, 1),   // Terminal
            (205, 200), // login
            (210, 205), // your shell
            (220, 210), // cue-ctl
            (300, 210), // an agent in that terminal
            (310, 300), // a shell inside it
            (320, 310), // cue-ctl inside the agent
            (400, 1),   // re-parented to launchd
            (410, 1),   // a detached shell
            (420, 410), // its child
        ]);
        let terminal = |pid: i32| pid == 200;
        let agents: std::collections::HashMap<i32, String> = [(300, "s1".to_string())].into();
        let j = |peer| judge(peer, 100, &agents, &parent, &terminal);
        assert_eq!(j(100), Behind::Cue, "Cue itself");
        assert_eq!(j(110), Behind::CueRun, "a check Cue runs is not you");
        assert_eq!(j(111), Behind::CueRun, "nor anything it started");
        assert_eq!(j(220), Behind::You, "a terminal you opened");
        assert_eq!(j(320), Behind::Agent("s1".into()), "a shell inside an agent is the agent's");
        assert_eq!(j(300), Behind::Agent("s1".into()), "the agent itself");
        assert_eq!(j(400), Behind::Detached, "re-parented to launchd");
        assert_eq!(j(420), Behind::Detached, "a detached shell's child");
        assert_eq!(j(999), Behind::Detached, "gone before the walk");
    }

    /// A process's own name never makes it you (#1165): this test's child, started under a login shell's name and
    /// with its parent's chain ending at launchd, is judged by the kernel's parent and program, and nothing on its
    /// walk is a terminal app.
    #[test]
    #[cfg(target_os = "macos")]
    fn a_login_shell_name_is_not_a_terminal() {
        use std::os::unix::process::CommandExt;
        let mut child = std::process::Command::new("/bin/sleep").arg0("-zsh").arg("5").spawn().unwrap();
        let pid = child.id() as i32;
        assert_eq!(parent_of(pid), Some(std::process::id() as i32), "its parent, from the kernel");
        assert_eq!(program_of(pid).as_deref(), Some("/bin/sleep"), "its program, not the name it gave itself");
        assert!(!terminal_app(pid), "a process named like a login shell isn't a terminal");
        assert!(!terminal_app(std::process::id() as i32), "nor is this test");
        let none = std::collections::HashMap::new();
        let behind = judge(pid, -5, &none, &parent_of, &|p| p == pid && terminal_app(p));
        assert_ne!(behind, Behind::You);
        let _ = child.kill();
        let _ = child.wait();
    }

    /// An Ask, Event or Guard comes from the session it names (#1165): the agent pid it claims is on the sender's walk,
    /// and a known session's live agent is on it too.
    #[test]
    fn an_origin_must_be_the_senders_own() {
        let live = |p: i32| p != 77;
        let chain = [500, 400, 300, 1];
        assert_eq!(origin_mismatch(&chain, Some(300), &[300], &live), None, "its own agent");
        assert_eq!(origin_mismatch(&chain, None, &[], &live), None, "a session Cue doesn't know yet, no pid claimed");
        assert!(origin_mismatch(&chain, Some(900), &[], &live).is_some(), "claims an agent that isn't above it");
        assert!(origin_mismatch(&chain, Some(300), &[900], &live).is_some(), "names a session whose live agent is another process");
        assert!(origin_mismatch(&chain, None, &[900], &live).is_some(), "even without claiming a pid");
        assert_eq!(origin_mismatch(&chain, None, &[77], &live), None, "the session's agent has exited (resumed elsewhere)");
    }

    /// `List` gives an agent only its own session's cards, and anything else that isn't you nothing (#1165).
    #[test]
    fn list_is_trimmed_for_anyone_but_you() {
        let state = json!({"items": [{"id": "a", "origin": {"session_id": "s1"}}, {"id": "b", "origin": {"session_id": "s2"}}], "history": [{"id": "c", "origin": {"session_id": "s2"}}], "sessions": [{"x": 1}]});
        assert_eq!(listed_for(state.clone(), &Behind::You), state);
        assert_eq!(listed_for(state.clone(), &Behind::Cue), state);
        let mine = listed_for(state.clone(), &Behind::Agent("s1".into()));
        assert_eq!(mine["items"], json!([{"id": "a", "origin": {"session_id": "s1"}}]));
        assert_eq!(mine["history"], json!([]));
        assert!(mine.get("sessions").is_none(), "nothing else of Cue's state");
        let none = listed_for(state, &Behind::Detached);
        assert_eq!(none["items"], json!([]));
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

    /// A Desk card (here a lead's question) is answered in Cue's window only: even Cue's own process is refused it on
    /// the socket, while an ordinary ask from the same sender is answered (#1165).
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_desk_card_is_never_answered_through_the_socket() {
        let dir = std::env::temp_dir().join(format!("cue-serve-desk-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _g = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("CUE_HOME", &dir);
        crate::db::reset();
        let hub = Arc::new(Hub::new(None));
        let origin = crate::model::Origin { harness: "claude".into(), session_id: "lead1".into(), cwd: dir.to_string_lossy().into_owned(), ..Default::default() };
        hub.event(origin.clone(), "stopped", String::new(), vec![], "");
        let card = hub.desk_ask("lead1", &dir.to_string_lossy(), "Push?", &["Yes".to_string(), "No".to_string()], None, None).expect("a Desk card");
        let ask = crate::hub::NewAsk { kind: "permission".into(), tool_name: "Bash".into(), tool_input: json!({"command": "ls"}), suggestions: Value::Null, context: vec![], agent_id: String::new() };
        let (plain, _answer) = hub.add_ask(origin, ask);
        let respond = |id: &str| format!("{}\n", json!({"type": "respond", "id": id, "decision": {"behavior": "allow"}}));
        let mut c = connect(&hub);
        c.write_all(respond(&card).as_bytes()).await.unwrap();
        let said_card = said(c, 3000).await.unwrap_or_default();
        assert!(said_card.contains("refused") && said_card.contains("Desk card"), "{said_card}");
        assert!(hub.get(&card).is_some_and(|i| i.status == "pending"), "the card still waits on you");
        let mut c = connect(&hub);
        c.write_all(respond(&plain).as_bytes()).await.unwrap();
        let said_plain = said(c, 3000).await.unwrap_or_default();
        assert!(said_plain.contains("\"ok\":true"), "{said_plain}");
    }
}
