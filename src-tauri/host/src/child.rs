//! A session's child: started in a process group of its own (so ending it reaches everything it started), its
//! output and error output read line by line on threads of their own, and its exit waited for. Each goes to the
//! function it was started with; the child's input is written on a thread of its own too, so a child that stops
//! reading (its input pipe full) holds up only its own lines, never the caller: the host once answered every
//! session's requests on one thread per client, and a blocked write there made all of them time out (each session's
//! requests have a lane of their own now: server.rs `in_lane`).
//!
//! Closing it closes its input (an agent finishes and exits), then, if it's still there after a grace, ends its
//! group. When it exits by itself while something it started still holds its output open (a background command),
//! that group is ended too: the session is over when the child is, not when its last child lets go.
//!
//! On macOS the child is started as its own "responsible" process (as Terminal does for what runs in it), so what
//! it starts is checked against its own permissions, not Cue's: a test run opening many browsers would otherwise
//! have macOS re-check Cue's signature for each, and that can stall the window server.

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long the child gets to exit on its own once its input is closed, then once asked to end.
pub const CLOSE_GRACE: Duration = Duration::from_secs(3);
pub const END_GRACE: Duration = Duration::from_secs(2);
/// How long its output may stay open after the child exited (its last lines on their way) before whatever of its
/// group holds it is ended.
const DRAIN_GRACE: Duration = Duration::from_secs(1);
/// A line to the child's input not all in after this long is said (`Said::Slow`): the child isn't reading its input.
pub const WRITE_WAIT: Duration = Duration::from_millis(500);

/// How writing a line went, once all of it (with its newline) is in the child's input or it failed: with how long that
/// took from when it was handed over.
pub type Done = Box<dyn FnOnce(std::io::Result<()>, Duration) + Send>;

/// A line for the child's input, when it was handed over, and where to say how writing it went.
type Line = (String, Instant, Done);

/// What a child says: a line of output or of error output, a line to its input still not all in after `WRITE_WAIT`
/// (`bytes` long), then (once, last) its exit.
pub enum Said {
    Out(String),
    Err(String),
    Slow { bytes: usize },
    Exited(Option<i32>),
}

pub struct Child {
    pub pid: i32,
    /// To the thread writing its input; None once closed. Only cloned or taken under the lock, never written under
    /// it, so `close` can't wait behind a stuck line.
    input: Mutex<Option<Sender<Line>>>,
    /// Lines handed to that thread and not yet written.
    queued: Arc<AtomicUsize>,
    gone: Arc<AtomicBool>,
}

impl Child {
    /// `argv` in `cwd` with exactly `env`; everything it says goes to `said`, from threads of its own, ending with
    /// `Exited` once its output is read to the end.
    pub fn start(argv: &[String], env: &[(String, String)], cwd: &str, said: impl Fn(Said) + Send + Sync + 'static) -> std::io::Result<Child> {
        if argv.is_empty() {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "nothing to run"));
        }
        let Spawned { pid, input, output, errors } = spawn(argv, env, cwd)?;
        let (output, errors) = (Some(output), Some(errors));
        let queued = Arc::new(AtomicUsize::new(0));
        let said = Arc::new(said);
        let order = Arc::new(Mutex::new(()));
        let input = {
            let (to, lines) = channel::<Line>();
            let queued = queued.clone();
            let (said, order) = (said.clone(), order.clone());
            std::thread::spawn(move || write_lines(input, lines, &queued, &order, move |bytes| said(Said::Slow { bytes })));
            Some(to)
        };
        let gone = Arc::new(AtomicBool::new(false));
        let ended = Arc::new(AtomicBool::new(false));
        let errors = errors.map(|mut e| {
            let (said, order) = (said.clone(), order.clone());
            std::thread::spawn(move || {
                if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| lines(&mut e, |l| in_order(&order, || said(Said::Err(l)))))).is_err() {
                    let _ = std::io::copy(&mut e, &mut std::io::sink());
                }
            })
        });
        let exit = {
            let ended = ended.clone();
            std::thread::spawn(move || {
                let code = wait(pid);
                // Its output still open a moment after it exited: something it started holds it. That group is ended
                // so the session can end (only while the output is open: an empty group could be another's by now).
                if !wait_for(&ended, DRAIN_GRACE) {
                    signal(pid, libc::SIGTERM);
                    if !wait_for(&ended, END_GRACE) {
                        signal(pid, libc::SIGKILL);
                    }
                }
                code
            })
        };
        {
            let (said, gone) = (said.clone(), gone.clone());
            std::thread::spawn(move || {
                // A line that fails to be handled (a panic) must not cost the session its exit: without `Exited`
                // the host keeps it running for good. Its output is drained to the end either way.
                if let Some(mut o) = output {
                    let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| lines(&mut o, |l| in_order(&order, || said(Said::Out(l))))));
                    if read.is_err() {
                        let _ = std::io::copy(&mut o, &mut std::io::sink());
                    }
                }
                ended.store(true, Ordering::SeqCst);
                let code = exit.join().ok().flatten();
                if let Some(e) = errors {
                    let _ = e.join();
                }
                gone.store(true, Ordering::SeqCst);
                said(Said::Exited(code));
            });
        }
        Ok(Child { pid, input: Mutex::new(input), queued, gone })
    }

    /// A line to its input, queued behind any the child hasn't read yet (each goes in order, as the child reads).
    /// Returns at once: Err only when its input is closed. `done` hears how it went once all of the line is in the
    /// child's input (#1349: not before, so "written" is never said of a line still sitting in a full pipe), or that it
    /// failed (the child gone, or closed with it still queued).
    pub fn write(&self, line: &str, done: Done) -> std::io::Result<()> {
        let closed = || std::io::Error::new(std::io::ErrorKind::BrokenPipe, "its input is closed");
        let Some(to) = self.input.lock().unwrap_or_else(|e| e.into_inner()).clone() else { return Err(closed()) };
        self.queued.fetch_add(1, Ordering::SeqCst);
        if let Err(std::sync::mpsc::SendError((_, _, done))) = to.send((line.to_string(), Instant::now(), done)) {
            self.queued.fetch_sub(1, Ordering::SeqCst);
            done(Err(closed()), Duration::ZERO);
            return Err(closed());
        }
        Ok(())
    }

    pub fn gone(&self) -> bool {
        self.gone.load(Ordering::SeqCst)
    }

    /// Close its input so it finishes and exits; if it hasn't after a grace, end its group. Returns once it's gone
    /// (or was ended). Closing twice does nothing more.
    /// A line still stuck in its full input doesn't hold this up: the writer then ends with the child.
    pub fn close(&self) {
        self.input.lock().unwrap_or_else(|e| e.into_inner()).take();
        if wait_for(&self.gone, CLOSE_GRACE) {
            return;
        }
        signal(self.pid, libc::SIGTERM);
        if !wait_for(&self.gone, END_GRACE) {
            signal(self.pid, libc::SIGKILL);
            wait_for(&self.gone, END_GRACE);
        }
    }
}

/// A started child: its pid and its input, output and error output.
struct Spawned {
    pid: i32,
    input: File,
    output: File,
    errors: File,
}

/// `argv` in `cwd` with exactly `env`, in a process group of its own, its three streams piped.
#[cfg(not(target_os = "macos"))]
fn spawn(argv: &[String], env: &[(String, String)], cwd: &str) -> std::io::Result<Spawned> {
    use std::os::fd::OwnedFd;
    use std::os::unix::process::CommandExt;
    use std::process::Command;
    let mut c = Command::new(&argv[0]);
    c.args(&argv[1..]).current_dir(cwd).env_clear().envs(env.iter().map(|(k, v)| (k, v))).process_group(0);
    let mut child = spawn_piped(&mut c)?;
    let piped = |o: Option<OwnedFd>| o.map(File::from).ok_or_else(|| std::io::Error::other("a stream wasn't piped"));
    Ok(Spawned {
        pid: child.id() as i32,
        input: piped(child.stdin.take().map(OwnedFd::from))?,
        output: piped(child.stdout.take().map(OwnedFd::from))?,
        errors: piped(child.stderr.take().map(OwnedFd::from))?,
    })
    // `child` is dropped without waiting: `wait` reaps it by its pid.
}

/// The same through posix_spawn, with the child made responsible for itself (what Rust's Command can't ask for).
#[cfg(target_os = "macos")]
fn spawn(argv: &[String], env: &[(String, String)], cwd: &str) -> std::io::Result<Spawned> {
    use std::ffi::CString;
    extern "C" {
        // libSystem (macOS 10.14+): the child is its own responsible process, not charged to whoever started it.
        fn responsibility_spawnattrs_setdisclaim(attr: *mut libc::posix_spawnattr_t, disclaim: libc::c_int) -> libc::c_int;
    }
    let cstr = |s: &str| CString::new(s).map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "a NUL in what to run"));
    let check = |r: libc::c_int| if r == 0 { Ok(()) } else { Err(std::io::Error::from_raw_os_error(r)) };
    let program = cstr(&find(&argv[0], env, cwd))?;
    let args = argv.iter().map(|a| cstr(a)).collect::<std::io::Result<Vec<_>>>()?;
    let vars = env.iter().map(|(k, v)| cstr(&format!("{k}={v}"))).collect::<std::io::Result<Vec<_>>>()?;
    let dir = cstr(cwd)?;
    let mut arg_ptrs: Vec<*mut libc::c_char> = args.iter().map(|a| a.as_ptr() as *mut _).collect();
    arg_ptrs.push(std::ptr::null_mut());
    let mut var_ptrs: Vec<*mut libc::c_char> = vars.iter().map(|a| a.as_ptr() as *mut _).collect();
    var_ptrs.push(std::ptr::null_mut());
    // The child's end of each is dup2'd onto 0, 1 or 2. Its input is an ordinary pipe, not `pipe`'s FIFO: a line
    // bigger than a FIFO holds (8 KB) written to Claude while it runs never drained, and the session sat at
    // "Sending…" (#1372); a pipe takes a line many times its size. No other child can keep a copy of it: every
    // session starts through here with POSIX_SPAWN_CLOEXEC_DEFAULT, so it inherits only its three streams.
    let (in_r, in_w) = plain_pipe()?;
    let (out_r, out_w) = pipe()?;
    let (err_r, err_w) = pipe()?;
    use std::os::fd::AsRawFd;
    let mut pid: libc::pid_t = 0;
    // SAFETY: the attributes and file actions are initialised before use and destroyed after; every pointer handed
    // to posix_spawn points into a CString or Vec alive until it returns.
    unsafe {
        let mut attr: libc::posix_spawnattr_t = std::mem::zeroed();
        let mut acts: libc::posix_spawn_file_actions_t = std::mem::zeroed();
        check(libc::posix_spawnattr_init(&mut attr))?;
        if let Err(e) = check(libc::posix_spawn_file_actions_init(&mut acts)) {
            libc::posix_spawnattr_destroy(&mut attr);
            return Err(e);
        }
        let r = (|| {
            // A group of its own; nothing open but its three streams; signals as a fresh process has them
            // (SIGPIPE back to default, as Rust's Command does).
            let flags = libc::POSIX_SPAWN_SETPGROUP | libc::POSIX_SPAWN_CLOEXEC_DEFAULT | libc::POSIX_SPAWN_SETSIGDEF | libc::POSIX_SPAWN_SETSIGMASK;
            check(libc::posix_spawnattr_setflags(&mut attr, flags as libc::c_short))?;
            check(libc::posix_spawnattr_setpgroup(&mut attr, 0))?;
            let mut sigs: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut sigs);
            check(libc::posix_spawnattr_setsigmask(&mut attr, &sigs))?;
            libc::sigaddset(&mut sigs, libc::SIGPIPE);
            check(libc::posix_spawnattr_setsigdefault(&mut attr, &sigs))?;
            // Best effort: on a macOS that refuses it, the child is simply charged to us as before.
            let _ = responsibility_spawnattrs_setdisclaim(&mut attr, 1);
            check(libc::posix_spawn_file_actions_adddup2(&mut acts, in_r.as_raw_fd(), 0))?;
            check(libc::posix_spawn_file_actions_adddup2(&mut acts, out_w.as_raw_fd(), 1))?;
            check(libc::posix_spawn_file_actions_adddup2(&mut acts, err_w.as_raw_fd(), 2))?;
            check(libc::posix_spawn_file_actions_addchdir_np(&mut acts, dir.as_ptr()))?;
            check(libc::posix_spawn(&mut pid, program.as_ptr(), &acts, &attr, arg_ptrs.as_ptr(), var_ptrs.as_ptr()))
        })();
        libc::posix_spawn_file_actions_destroy(&mut acts);
        libc::posix_spawnattr_destroy(&mut attr);
        r?;
    }
    drop((in_r, out_w, err_w));
    Ok(Spawned { pid, input: File::from(in_w), output: File::from(out_r), errors: File::from(err_r) })
}

/// An ordinary pipe, (read end, write end), both closed on exec. macOS has no `pipe2`, so the flag is set just after;
/// only for a child started with POSIX_SPAWN_CLOEXEC_DEFAULT, which can't inherit it even in that moment.
#[cfg(target_os = "macos")]
fn plain_pipe() -> std::io::Result<(std::os::fd::OwnedFd, std::os::fd::OwnedFd)> {
    use std::os::fd::{FromRawFd, OwnedFd};
    let mut fds = [0; 2];
    // SAFETY: pipe fills two descriptors we then own at once; fcntl only sets a flag on one of them.
    unsafe {
        if libc::pipe(fds.as_mut_ptr()) != 0 {
            return Err(std::io::Error::last_os_error());
        }
        let (r, w) = (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1]));
        for fd in fds {
            if libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) < 0 {
                return Err(std::io::Error::last_os_error());
            }
        }
        Ok((r, w))
    }
}

/// A pipe, (read end, write end), closed on exec from the moment it exists, so no child another thread starts can
/// keep an end. macOS has no `pipe2`: Rust makes a pipe and only then sets the flag, and a
/// child started in between kept a copy for its whole life, so an agent's input never read as closed (Cue waited its
/// grace and ended it) or its output never ended. On macOS it's a FIFO opened with `O_CLOEXEC`, its name removed at
/// once (only this user can open it meanwhile); it reads and writes as a pipe does.
pub fn pipe() -> std::io::Result<(std::os::fd::OwnedFd, std::os::fd::OwnedFd)> {
    use std::os::fd::{FromRawFd, OwnedFd};
    #[cfg(target_os = "macos")]
    {
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;
        static N: AtomicUsize = AtomicUsize::new(0);
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
        let mut tries = 0;
        let path = loop {
            let path = std::env::temp_dir().join(format!("cue-pipe-{}-{}-{stamp}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
            let c = CString::new(path.as_os_str().as_bytes()).map_err(|_| std::io::Error::other("a NUL in the temp folder"))?;
            // SAFETY: mkfifo takes a NUL-terminated path alive for the call.
            if unsafe { libc::mkfifo(c.as_ptr(), 0o600) } == 0 {
                break c;
            }
            let e = std::io::Error::last_os_error();
            tries += 1;
            if e.raw_os_error() != Some(libc::EEXIST) || tries > 8 {
                return Err(e);
            }
        };
        // SAFETY: open/unlink take a NUL-terminated path alive for the call; each descriptor open returns is ours
        // alone and owned at once; fcntl only reads or changes flags on one of them.
        unsafe {
            // The read end first, not waiting for a writer (a FIFO's open would); then the write end, which finds it.
            let r = libc::open(path.as_ptr(), libc::O_RDONLY | libc::O_NONBLOCK | libc::O_CLOEXEC);
            let w = if r >= 0 { libc::open(path.as_ptr(), libc::O_WRONLY | libc::O_NONBLOCK | libc::O_CLOEXEC) } else { -1 };
            let e = std::io::Error::last_os_error();
            libc::unlink(path.as_ptr());
            let r = (r >= 0).then(|| OwnedFd::from_raw_fd(r));
            let w = (w >= 0).then(|| OwnedFd::from_raw_fd(w));
            let (Some(r), Some(w)) = (r, w) else { return Err(e) };
            // Blocking from here on, as a pipe is.
            use std::os::fd::AsRawFd;
            for fd in [r.as_raw_fd(), w.as_raw_fd()] {
                let flags = libc::fcntl(fd, libc::F_GETFL);
                if flags < 0 || libc::fcntl(fd, libc::F_SETFL, flags & !libc::O_NONBLOCK) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
            }
            Ok((r, w))
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let mut fds = [0; 2];
        // SAFETY: pipe2 fills two descriptors we then own.
        unsafe {
            if libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok((OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])))
        }
    }
}

/// `c` started with its input, output and error output on pipes from `pipe` (closed on exec from the start), in the
/// returned Child's `stdin`, `stdout` and `stderr` as `Stdio::piped()` would leave them. The child's own ends are let
/// go here (`c`'s streams are null after), so only the child holds them.
pub fn spawn_piped(c: &mut std::process::Command) -> std::io::Result<std::process::Child> {
    use std::process::{ChildStderr, ChildStdin, ChildStdout, Stdio};
    let ((in_r, in_w), (out_r, out_w), (err_r, err_w)) = (pipe()?, pipe()?, pipe()?);
    c.stdin(Stdio::from(in_r)).stdout(Stdio::from(out_w)).stderr(Stdio::from(err_w));
    let spawned = c.spawn();
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut child = spawned?;
    child.stdin = Some(ChildStdin::from(in_w));
    child.stdout = Some(ChildStdout::from(out_r));
    child.stderr = Some(ChildStderr::from(err_r));
    Ok(child)
}

/// Run `c` once with `input` as all it reads, and give back what it wrote (stdout, stderr), its status, and whether
/// it was ended for taking longer than `limit`. For a one-shot `claude -p`. No pipes: its input, output and error
/// output are files, opened closed-on-exec with their names removed at once. A `pipe` FIFO's end isn't seen by a
/// reader that polls (macOS): Claude Code read the question and waited for more, and Rust's `wait_with_output` never
/// returned after the child had answered and gone, so a side question "thought" forever.
pub fn run_fed(c: &mut std::process::Command, input: &[u8], limit: std::time::Duration) -> std::io::Result<Fed> {
    use std::io::Seek;
    use std::process::Stdio;
    let mut stdin = scratch_file()?;
    stdin.write_all(input)?;
    stdin.rewind()?;
    let (mut out, mut err) = (scratch_file()?, scratch_file()?);
    c.stdin(Stdio::from(stdin)).stdout(Stdio::from(out.try_clone()?)).stderr(Stdio::from(err.try_clone()?));
    let spawned = c.spawn();
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut child = spawned?;
    let start = std::time::Instant::now();
    let mut timed_out = false;
    let status = loop {
        if let Some(s) = child.try_wait()? {
            break s;
        }
        if !timed_out && start.elapsed() >= limit {
            timed_out = true;
            let _ = child.kill();
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    let read = |f: &mut File| -> std::io::Result<Vec<u8>> {
        let mut b = Vec::new();
        f.rewind()?;
        f.read_to_end(&mut b)?;
        Ok(b)
    };
    Ok(Fed { output: std::process::Output { status, stdout: read(&mut out)?, stderr: read(&mut err)? }, timed_out })
}

/// What `run_fed` gives back.
pub struct Fed {
    pub output: std::process::Output,
    /// Ended for taking longer than its limit.
    pub timed_out: bool,
}

/// A new empty file in the temp folder, read and write, closed on exec, its name already removed.
fn scratch_file() -> std::io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    static N: AtomicUsize = AtomicUsize::new(0);
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
    let path = std::env::temp_dir().join(format!("cue-fed-{}-{}-{stamp}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let file = std::fs::OpenOptions::new().read(true).write(true).create_new(true).mode(0o600).custom_flags(libc::O_CLOEXEC).open(&path)?;
    let _ = std::fs::remove_file(&path);
    Ok(file)
}

/// Where `program` is: as given when it has a `/` (a relative one taken from `cwd`), else the first executable of
/// that name on the child's own PATH (or ours when it has none), as Command looks it up.
#[cfg(target_os = "macos")]
fn find(program: &str, env: &[(String, String)], cwd: &str) -> String {
    use std::os::unix::fs::PermissionsExt;
    if program.contains('/') {
        return if program.starts_with('/') { program.to_string() } else { format!("{cwd}/{program}") };
    }
    let path = env.iter().find(|(k, _)| k == "PATH").map(|(_, v)| v.clone()).or_else(|| std::env::var("PATH").ok()).unwrap_or_default();
    path.split(':')
        .filter(|d| !d.is_empty())
        .map(|d| std::path::Path::new(d).join(program))
        .find(|p| std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0))
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| program.to_string())
}

/// Wait for `pid` to exit: its exit code, or None when a signal ended it.
fn wait(pid: i32) -> Option<i32> {
    let mut status = 0;
    loop {
        // SAFETY: waitpid only writes the status.
        let r = unsafe { libc::waitpid(pid, &mut status, 0) };
        if r == pid {
            return libc::WIFEXITED(status).then(|| libc::WEXITSTATUS(status));
        }
        if r < 0 && std::io::Error::last_os_error().raw_os_error() != Some(libc::EINTR) {
            return None;
        }
    }
}

/// What the child said, handed on under `order` (#1664): never between a line to its input going all in and that
/// line's `done`, so the records of a line the child read (`In`, `Delivered`) always come before what it answered.
fn in_order(order: &Mutex<()>, said: impl FnOnce()) {
    let _held = order.lock().unwrap_or_else(|e| e.into_inner());
    said();
}

/// Each line from `lines` to `input`, in order, until the first that fails (the child gone) or the sender is dropped
/// (closed): `input` is dropped then, which closes the child's input. Lines after a failure aren't written, and each
/// one's `done` hears so. A line still not all in after `WRITE_WAIT` is told to `slow` (its length), once.
///
/// A child acts on a line once its newline is in, and may answer at once: its answer used to reach the log before
/// the line's own records, so a message read and answered was said delivered only after the turn it started ended
/// (#1664). The newline goes in under `order`, with `done` run before letting go, so what the child says waits for
/// those records. Only once the input has room for it (`room`): the child's output is never held behind a full pipe.
fn write_lines(mut input: File, lines: Receiver<Line>, queued: &AtomicUsize, order: &Mutex<()>, slow: impl Fn(usize) + Send + Sync + 'static) {
    let slow: Arc<dyn Fn(usize) + Send + Sync> = Arc::new(slow);
    let mut failed = false;
    for (line, handed, done) in lines {
        queued.fetch_sub(1, Ordering::SeqCst);
        if failed {
            done(Err(std::io::Error::new(std::io::ErrorKind::BrokenPipe, "an earlier line didn't go in")), handed.elapsed());
            continue;
        }
        // Watched while it goes in: still going after WRITE_WAIT (from when it was handed over), it's said.
        let going = Arc::new(AtomicBool::new(true));
        {
            let (going, slow, bytes) = (going.clone(), slow.clone(), line.len() + 1);
            let wait = WRITE_WAIT.saturating_sub(handed.elapsed());
            std::thread::spawn(move || {
                std::thread::sleep(wait);
                if going.load(Ordering::SeqCst) {
                    slow(bytes);
                }
            });
        }
        let r = input.write_all(line.as_bytes()).and_then(|_| room(&input));
        let _held = order.lock().unwrap_or_else(|e| e.into_inner());
        let r = r.and_then(|_| input.write_all(b"\n")).and_then(|_| input.flush());
        going.store(false, Ordering::SeqCst);
        failed = r.is_err();
        done(r, handed.elapsed());
    }
}

/// Waits until `input` has room for at least a byte (or the child has closed it: the write that follows says so).
fn room(input: &File) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;
    let mut p = libc::pollfd { fd: input.as_raw_fd(), events: libc::POLLOUT, revents: 0 };
    loop {
        // SAFETY: poll on one descriptor this process holds, with no time limit.
        if unsafe { libc::poll(&mut p, 1, -1) } >= 0 {
            return Ok(());
        }
        let e = std::io::Error::last_os_error();
        if e.kind() != std::io::ErrorKind::Interrupted {
            return Err(e);
        }
    }
}

/// Each line of `r`, as text (anything that isn't UTF-8 made so), to `each`, until it ends.
fn lines(r: impl Read, mut each: impl FnMut(String)) {
    let mut reader = BufReader::new(r);
    let mut buf = Vec::new();
    while reader.read_until(b'\n', &mut buf).is_ok_and(|n| n > 0) {
        while buf.last().is_some_and(|b| *b == b'\n' || *b == b'\r') {
            buf.pop();
        }
        each(String::from_utf8_lossy(&buf).into_owned());
        buf.clear();
    }
}

/// `sig` to the process group `pgid` leads.
fn signal(pgid: i32, sig: i32) {
    // SAFETY: killpg only sends a signal.
    unsafe {
        libc::killpg(pgid, sig);
    }
}

/// Wait (on the wall clock: a bound on a real process) up to `limit` for `flag`.
fn wait_for(flag: &AtomicBool, limit: Duration) -> bool {
    let end = Instant::now() + limit;
    while !flag.load(Ordering::SeqCst) {
        if Instant::now() >= end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    extern "C" {
        fn responsibility_get_pid_responsible_for_pid(pid: libc::pid_t) -> libc::pid_t;
    }

    /// A child is responsible for itself, not charged to the host that started it.
    #[test]
    fn a_child_is_its_own_responsible_process() {
        let child = Child::start(&["sleep".into(), "5".into()], &[("PATH".into(), "/bin:/usr/bin".into())], "/", |_| {}).unwrap();
        // SAFETY: only asks about a pid.
        let responsible = unsafe { responsibility_get_pid_responsible_for_pid(child.pid) };
        child.close();
        assert_eq!(responsible, child.pid);
    }
}

#[cfg(test)]
mod exit_tests {
    use super::*;
    use std::sync::mpsc::channel;

    /// A line whose handling panics (a full disk once did that, through `eprintln!`) still lets the session's
    /// exit through: without it the host kept a dead agent "running", and it could never be started again.
    #[test]
    fn a_panic_on_a_line_still_reports_the_exit() {
        let (to, from) = channel();
        let to = Mutex::new(to);
        let argv = ["sh".into(), "-c".into(), "echo one; echo two; echo oops >&2; exit 3".into()];
        let _child = Child::start(&argv, &[("PATH".into(), "/bin:/usr/bin".into())], "/", move |said| {
            if matches!(said, Said::Out(_) | Said::Err(_)) {
                panic!("couldn't handle a line");
            }
            let _ = to.lock().unwrap_or_else(|e| e.into_inner()).send(said);
        })
        .unwrap();
        match from.recv_timeout(Duration::from_secs(10)) {
            Ok(Said::Exited(code)) => assert_eq!(code, Some(3)),
            Ok(_) => panic!("only its exit gets this far"),
            Err(_) => panic!("its exit never came"),
        }
    }
}

#[cfg(test)]
mod input_tests {
    use super::*;

    /// An agent that never reads its input: once its pipe is full, writing to it still returns at once (the lines
    /// wait their turn), and it can still be closed. Before, the write blocked the host's thread for Cue for good,
    /// every later request timed out, and close waited behind the same write.
    #[test]
    fn a_child_that_never_reads_holds_up_neither_writes_nor_close() {
        let child = Arc::new(Child::start(&["sh".into(), "-c".into(), "exec sleep 60".into()], &[("PATH".into(), "/bin:/usr/bin".into())], "/", |_| {}).unwrap());
        let (to, from) = channel();
        {
            let child = child.clone();
            std::thread::spawn(move || {
                // About 400 KB: several times what a pipe holds.
                let line = "x".repeat(4096);
                let started = Instant::now();
                let wrote = (0..100).all(|_| child.write(&line, Box::new(|_, _| {})).is_ok());
                let _ = to.send((wrote, started.elapsed()));
            });
        }
        let (wrote, took) = from.recv_timeout(Duration::from_secs(20)).expect("writing to a child that doesn't read blocked");
        assert!(wrote, "a line to a child still running was refused");
        assert!(took < Duration::from_secs(5), "writing took {took:?}");

        let (to, from) = channel();
        {
            let child = child.clone();
            std::thread::spawn(move || {
                child.close();
                let _ = to.send(());
            });
        }
        from.recv_timeout(CLOSE_GRACE + END_GRACE * 2 + Duration::from_secs(5)).expect("close waited behind a stuck write");
        assert!(child.gone());
        assert!(child.write("after", Box::new(|_, _| {})).is_err(), "a closed child took more input");
    }

    /// A line is said to have gone in only once all of it is in the child's input (#1349), and one still waiting after
    /// WRITE_WAIT is said as slow: a child that doesn't read leaves a long line half in its pipe, never "written".
    #[test]
    fn a_line_is_done_only_once_all_of_it_is_in_and_a_slow_one_is_said() {
        // Reads nothing for a second, then everything.
        let (slow_to, slow_from) = channel();
        let slow_to = Mutex::new(slow_to);
        let argv = ["sh".into(), "-c".into(), "sleep 1; exec cat >/dev/null".into()];
        let child = Child::start(&argv, &[("PATH".into(), "/bin:/usr/bin".into())], "/", move |said| {
            if let Said::Slow { bytes } = said {
                let _ = slow_to.lock().unwrap_or_else(|e| e.into_inner()).send(bytes);
            }
        })
        .unwrap();
        let (done_to, done_from) = channel();
        // Several times what a pipe holds: it can't all go in until the child reads.
        let line = "y".repeat(256 * 1024);
        let handed = Instant::now();
        child.write(&line, Box::new(move |r, took| {
            let _ = done_to.send((r.is_ok(), took));
        }))
        .unwrap();
        assert!(handed.elapsed() < Duration::from_millis(200), "write waited for the child");
        assert!(done_from.recv_timeout(Duration::from_millis(700)).is_err(), "said done while it still sat in the pipe");
        assert_eq!(slow_from.recv_timeout(Duration::from_secs(2)).ok(), Some(line.len() + 1), "a slow line is said");
        let (ok, took) = done_from.recv_timeout(Duration::from_secs(10)).expect("it went in once the child read");
        assert!(ok && took >= Duration::from_millis(800), "{ok} {took:?}");
        child.close();
    }

    /// A line many times bigger than 8 KB, to a child already running and reading, goes in at once and whole (#1372):
    /// through the macOS FIFO such a line never drained into Claude, and the session sat at "Sending…".
    #[test]
    fn a_big_line_to_a_child_already_reading_goes_in() {
        let (to, from) = channel();
        let to = Mutex::new(to);
        let argv = ["awk".into(), "{ print length($0); fflush() }".into()];
        let child = Child::start(&argv, &[("PATH".into(), "/bin:/usr/bin".into())], "/", move |said| {
            if let Said::Out(line) = said {
                let _ = to.lock().unwrap_or_else(|e| e.into_inner()).send(line);
            }
        })
        .unwrap();
        // It's running and reading: a small line comes back first.
        child.write("hi", Box::new(|_, _| {})).unwrap();
        assert_eq!(from.recv_timeout(Duration::from_secs(5)).ok().as_deref(), Some("2"));
        let (done_to, done_from) = channel();
        let line = "z".repeat(150 * 1024);
        child.write(&line, Box::new(move |r, took| {
            let _ = done_to.send((r.is_ok(), took));
        }))
        .unwrap();
        let (ok, took) = done_from.recv_timeout(Duration::from_secs(5)).expect("a 150 KB line never all went in");
        assert!(ok && took < WRITE_WAIT, "{ok} {took:?}");
        assert_eq!(from.recv_timeout(Duration::from_secs(5)).ok(), Some(line.len().to_string()), "the child didn't get all of it");
        child.close();
    }

    /// A session's input holds an ordinary pipe's worth (64 KB on macOS) before the child reads any of it, not a
    /// FIFO's 8 KB (#1372). Claude (a Bun program) never drained a line bigger than the FIFO held; awk and Node do, so
    /// the test above can't see the FIFO, but this one can.
    #[test]
    fn a_session_input_holds_more_than_a_fifo() {
        let child = Child::start(&["sh".into(), "-c".into(), "exec sleep 60".into()], &[("PATH".into(), "/bin:/usr/bin".into())], "/", |_| {}).unwrap();
        let (done_to, done_from) = channel();
        let line = "w".repeat(40 * 1024);
        child.write(&line, Box::new(move |r, _| {
            let _ = done_to.send(r.is_ok());
        }))
        .unwrap();
        assert_eq!(done_from.recv_timeout(Duration::from_secs(2)).ok(), Some(true), "a 40 KB line didn't fit in the input of a child not reading yet");
        child.close();
    }

    /// A one-shot child reads its whole input from a plain file, not a FIFO (Claude Code never saw a FIFO's end and
    /// waited for more), and what it wrote comes back as soon as it's gone: nothing waits for a pipe's end.
    #[test]
    fn a_fed_child_reads_its_input_to_the_end_and_its_output_comes_back_at_once() {
        let mut c = std::process::Command::new("/bin/sh");
        // A grandchild keeping the output open must not hold the answer back.
        c.args(["-c", "if test -f /dev/stdin; then cat; else echo not-a-file; fi; echo oops >&2; sleep 30 &"]);
        let start = std::time::Instant::now();
        let fed = run_fed(&mut c, "the question\nin two lines".as_bytes(), Duration::from_secs(20)).unwrap();
        assert!(start.elapsed() < Duration::from_secs(10), "{:?}", start.elapsed());
        assert!(!fed.timed_out && fed.output.status.success());
        assert_eq!(String::from_utf8_lossy(&fed.output.stdout), "the question\nin two lines");
        assert_eq!(String::from_utf8_lossy(&fed.output.stderr), "oops\n");
    }

    /// One that takes too long is ended at its limit, and what it wrote so far still comes back.
    #[test]
    fn a_fed_child_past_its_limit_is_ended() {
        let mut c = std::process::Command::new("/bin/sh");
        c.args(["-c", "echo started; exec sleep 30"]);
        let start = std::time::Instant::now();
        let fed = run_fed(&mut c, b"", Duration::from_millis(500)).unwrap();
        assert!(start.elapsed() < Duration::from_secs(10), "{:?}", start.elapsed());
        assert!(fed.timed_out && !fed.output.status.success());
        assert_eq!(String::from_utf8_lossy(&fed.output.stdout), "started\n");
    }

    /// A line taken at once is done with no slow word.
    #[test]
    fn a_line_read_at_once_is_done_and_not_slow() {
        let (slow_to, slow_from) = channel::<usize>();
        let slow_to = Mutex::new(slow_to);
        let child = Child::start(&["cat".into()], &[("PATH".into(), "/bin:/usr/bin".into())], "/", move |said| {
            if let Said::Slow { bytes } = said {
                let _ = slow_to.lock().unwrap_or_else(|e| e.into_inner()).send(bytes);
            }
        })
        .unwrap();
        let (done_to, done_from) = channel();
        child.write("hello", Box::new(move |r, _| {
            let _ = done_to.send(r.is_ok());
        }))
        .unwrap();
        assert_eq!(done_from.recv_timeout(Duration::from_secs(5)).ok(), Some(true));
        assert!(slow_from.recv_timeout(WRITE_WAIT + Duration::from_millis(300)).is_err(), "not slow");
        child.close();
    }
}
