//! Machines over SSH, stood in for: while a `FakeSsh` lives, every `ssh` Cue runs (machines::ssh_program) is a script
//! that plays the machine it's pointed at. A host is what the test says it is (`host`): a few lines of sh
//! given the command Cue runs there, its input on stdin, and a home of its own ($FAKE_HOME). A host the
//! test didn't name can't be reached: ssh's own refusal, exit 255. Nothing reaches a real machine, and
//! your ~/.ssh is never read. Every call is noted (`calls`).
//!
//! Make the World first: one FakeSsh at a time, after the World's own turns.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

/// A machine that runs what Cue sends it, for real, in its own home on this Mac: your login shell there is
/// /bin/sh. What Cue's scripts do there (a file written, a watcher's events) happens in $FAKE_HOME.
pub const RUNS_IT: &str = r#"mkdir -p "$FAKE_HOME" && HOME="$FAKE_HOME" SHELL=/bin/sh exec /bin/sh -c "$1""#;

/// The ssh every call runs: the host is the word after -T (or -tt, the built-in terminal's), the command the
/// one after it. A port asked to be carried (`-L`) is in $FAKE_L for the host's script, a control word (`-O`) in
/// $FAKE_O (desk/preview.rs; `CARRIES_PORTS`). What it runs leads a process group of its own (`perl`'s setpgrp).
///
/// As with a real machine, the command isn't the ssh process: ssh (`-T`) stays here and runs it beside itself, its
/// input a copy of ssh's own, as sshd gives it the connection's. So when Cue ends an ssh (`kill`), the command
/// isn't killed with it, as a machine's never is; the watcher beside them then ends the command's group, by its
/// exact id, as a machine's sshd hanging up would, and so do this FakeSsh going (its folder removed) and the run
/// that started the call going. A machine's copy of a log (machines/log_mirror.rs) ends its `tail -F` then, its own
/// way; a command killed in ssh's place never could, and its `tail` was left to launchd, one per test run. A call
/// that ends by itself leaves its watcher nothing to do. The built-in terminal's (`-tt`) runs in place of ssh
/// instead, in the terminal it was given (its group is already its own).
const SHIM: &str = r#"#!/bin/sh
fake="$(dirname "$0")"
while [ $# -gt 0 ] && [ "$1" != -T ] && [ "$1" != -tt ]; do
  case "$1" in -L) FAKE_L=$2; export FAKE_L ;; -O) FAKE_O=$2; export FAKE_O ;; esac
  shift
done
mode=$1
host=$2
cmd=$3
printf '%s\t%s\n' "$host" "$(printf '%s' "$cmd" | tr '\n\t' '  ' | cut -c1-2000)" >>"$fake/calls.log"
if [ ! -f "$fake/hosts/$host" ]; then
  echo "ssh: connect to host $host port 22: Connection refused" >&2
  exit 255
fi
FAKE_HOME="$fake/home/$host"
export FAKE_HOME
if ! command -v perl >/dev/null 2>&1; then
  exec /bin/sh "$fake/hosts/$host" "$cmd"
fi
if [ "$mode" = -tt ]; then
  perl -e "$WATCH" "$$" "$PPID" "$fake" "$$" </dev/null >/dev/null 2>&1 &
  exec perl -e 'setpgrp(0, 0); exec @ARGV or exit 127' /bin/sh "$fake/hosts/$host" "$cmd"
fi
exec 3<&0
perl -e 'setpgrp(0, 0); exec @ARGV or exit 127' /bin/sh "$fake/hosts/$host" "$cmd" <&3 3<&- &
run=$!
exec 3<&-
perl -e "$WATCH" "$$" "$PPID" "$fake" "$run" </dev/null >/dev/null 2>&1 &
wait "$run"
"#;

/// The watcher: (ssh's pid, the run that started it, the FakeSsh's folder, the command's pid, which leads its group).
/// It waits while all three are there; once the command has ended by itself it's done, else it ends the command's group.
const WATCH: &str = r#"my ($me, $up, $dir, $run) = @ARGV;
select(undef, undef, undef, 0.25) while kill(0, $me) && kill(0, $up) && -d $dir;
kill("TERM", -$run) if kill(0, $run);
"#;

/// A machine that runs what Cue sends it (RUNS_IT) and carries a port to this Mac when asked (`-L here:host:there`):
/// "there" is played by this Mac too, so a test's own server on a port stands in for the machine's app on it. A
/// connection to a port nothing answers on there is closed unanswered, as ssh does. A control word (`-O cancel`)
/// does nothing.
pub const CARRIES_PORTS: &str = r#"[ -n "$FAKE_O" ] && exit 0
if [ -n "$FAKE_L" ]; then
  exec perl -MIO::Socket::INET -e 'my ($lp, $rp) = (split /:/, $ARGV[0])[1, 3];
    my $s = IO::Socket::INET->new(LocalAddr => "127.0.0.1", LocalPort => $lp, Listen => 5, ReuseAddr => 1) or die "bind: $!";
    $SIG{CHLD} = "IGNORE";
    while (my $c = $s->accept) {
      if (!fork) {
        close $s;
        my $u = IO::Socket::INET->new(PeerAddr => "127.0.0.1", PeerPort => $rp) or exit 0;
        if (!fork) { while (sysread($c, my $b, 4096)) { syswrite($u, $b) } shutdown($u, 1); exit 0 }
        while (sysread($u, my $b, 4096)) { syswrite($c, $b) }
        shutdown($c, 2);
        exit 0;
      }
      close $c;
    }' "$FAKE_L"
fi
mkdir -p "$FAKE_HOME" && HOME="$FAKE_HOME" SHELL=/bin/sh exec /bin/sh -c "$1""#;

static PROGRAM: Mutex<Option<PathBuf>> = Mutex::new(None);
static TURN: Mutex<()> = Mutex::new(());

pub struct FakeSsh {
    dir: PathBuf,
    _turn: MutexGuard<'static, ()>,
}

impl FakeSsh {
    pub fn new() -> Self {
        let turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("cue-ssh-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("hosts")).unwrap();
        // Not a new program of its own: macOS checks each program it hasn't run before, one at a time, and with the
        // tests in several programs side by side (#1421) a fresh one could wait seconds before its first line ran, a
        // wait that landed on whichever call started it first (#1432: the quick machine's, in a test that times it).
        // So it's a link to the one program the stand-ins share, checked once, that runs the `steps` beside it.
        std::fs::write(dir.join("steps"), SHIM.replacen("#!/bin/sh\n", &format!("#!/bin/sh\nWATCH={}\n", crate::machines::shq(WATCH)), 1)).unwrap();
        let program = dir.join("ssh");
        std::os::unix::fs::symlink(super::fake_claude::runner(), &program).unwrap();
        *PROGRAM.lock().unwrap_or_else(|e| e.into_inner()) = Some(program);
        FakeSsh { dir, _turn: turn }
    }

    /// The ssh Cue runs instead of the system's, while a FakeSsh lives.
    pub fn program() -> Option<PathBuf> {
        PROGRAM.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// `host` plays `script` from now on: sh, given the command Cue runs there as $1.
    pub fn host(&self, host: &str, script: &str) -> &Self {
        std::fs::write(self.dir.join("hosts").join(host), script).unwrap();
        self
    }

    /// Every ssh Cue runs is `program` instead (a script, run by /bin/sh), until this FakeSsh goes: real ssh with a
    /// config of the test's own, say, to reach a test's container (hosted/machine_tests.rs).
    pub fn through(&self, program: &str) -> &Self {
        std::fs::write(self.dir.join("steps"), program).unwrap();
        self
    }

    /// `host` can't be reached any more.
    pub fn unplug(&self, host: &str) {
        let _ = std::fs::remove_file(self.dir.join("hosts").join(host));
    }

    /// `host`'s home, where what ran there left its files.
    pub fn home(&self, host: &str) -> PathBuf {
        self.dir.join("home").join(host)
    }

    /// A folder of the test's beside the machines, for a host's script to leave things in or wait on.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Every call so far, as (host, the command run there, its newlines as spaces).
    pub fn calls(&self) -> Vec<(String, String)> {
        let log = std::fs::read_to_string(self.dir.join("calls.log")).unwrap_or_default();
        log.lines().filter_map(|l| l.split_once('\t')).map(|(h, c)| (h.to_string(), c.to_string())).collect()
    }

    /// How many calls to `host` ran a command with `part` in it.
    pub fn calls_with(&self, host: &str, part: &str) -> usize {
        self.calls().iter().filter(|(h, c)| h == host && c.contains(part)).count()
    }
}

impl Drop for FakeSsh {
    fn drop(&mut self) {
        *PROGRAM.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The pids of the `tail`s on this Mac following `file` (a machine's copy of a log runs one there, played here).
pub fn tails_following(file: &Path) -> Vec<i32> {
    let Ok(out) = std::process::Command::new("/bin/ps").args(["-axo", "pid=,ppid=,command="]).output() else { return Vec::new() };
    let f = file.to_string_lossy();
    String::from_utf8_lossy(&out.stdout).lines().filter_map(crate::machines::ps_line).filter(|(_, _, c)| c.starts_with("tail ") && c.contains(&*f)).map(|(p, _, _)| p).collect()
}

/// Wait for `what` to come true: the work behind it runs on threads and processes of its own. A panic
/// naming `what` after 10 s.
#[track_caller]
pub fn until(what: &str, mut done: impl FnMut() -> bool) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !done() {
        assert!(std::time::Instant::now() < end, "waited 10 s for: {what}");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}
