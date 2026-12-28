//! How Cue runs the programs that reach a terminal (tmux, osascript, kitten, wezterm, ps): found where an app
//! opened from Finder can't see them (`bin`), and each given at most a few seconds (`capped`).

use std::process::Command;

/// Find a CLI tool. An app opened from Finder gets a bare PATH (/usr/bin:/bin:…), so Homebrew's
/// tmux and friends must be looked up explicitly. In tests, tmux only ever on the tests' own server, or
/// the stand-in a test put on its thread for any program (terminal::test_tmux).
pub(super) fn bin(name: &str) -> String {
    #[cfg(test)]
    {
        if let Some(stand_in) = crate::terminal::test_tmux::standing_in(name) {
            return stand_in;
        }
        if name == "tmux" {
            crate::terminal::test_tmux::check();
        }
    }
    find_bin(name)
}

pub(crate) fn find_bin(name: &str) -> String {
    let candidates = [
        format!("/opt/homebrew/bin/{name}"),
        format!("/usr/local/bin/{name}"),
        format!("/Applications/WezTerm.app/Contents/MacOS/{name}"),
        format!("/Applications/kitty.app/Contents/MacOS/{name}"),
    ];
    candidates.into_iter().find(|p| std::path::Path::new(p).exists()).unwrap_or_else(|| name.to_string())
}

/// A command's output, given at most `cap`: past that it's killed and this is an error. What Cue runs
/// to type into a terminal or read it (osascript, tmux, kitten, wezterm) answers in well under a second;
/// one that doesn't (iTerm busy, a tmux server not answering) would otherwise hold a send for good.
pub(crate) fn capped(cmd: &mut Command, cap: std::time::Duration) -> std::io::Result<std::process::Output> {
    capped_in(cmd, cap, false)
}

/// `capped` for a command that may start others (a shell running your steps): it runs in a process group of its own,
/// is done only when it and all it started that still hold its output are, and past `cap` the whole group is killed.
pub(crate) fn capped_group(cmd: &mut Command, cap: std::time::Duration) -> std::io::Result<std::process::Output> {
    use std::os::unix::process::CommandExt;
    cmd.process_group(0);
    capped_in(cmd, cap, true)
}

fn capped_in(cmd: &mut Command, cap: std::time::Duration, group: bool) -> std::io::Result<std::process::Output> {
    use std::io::Read;
    if cmd.get_program().to_string_lossy().ends_with("tmux") {
        crate::chaos::pause(crate::chaos::Knob::TmuxDelayMs);
    }
    let mut child = cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn()?;
    // Read as it runs: a full pipe would stop it before it could exit.
    let drain = |p: Option<Box<dyn Read + Send>>| std::thread::spawn(move || { let mut b = vec![]; if let Some(mut p) = p { let _ = p.read_to_end(&mut b); } b });
    let out = drain(child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let err = drain(child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let until = std::time::Instant::now() + cap;
    let mut done = None;
    let status = loop {
        if done.is_none() {
            done = child.try_wait()?;
        }
        if let Some(st) = done {
            if !group || (out.is_finished() && err.is_finished()) {
                break st;
            }
        }
        if std::time::Instant::now() >= until {
            end_gently(child.id() as libc::pid_t, group, Some(&mut child));
            let _ = child.wait();
            return Err(timed_out(cmd, cap));
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    Ok(std::process::Output { status, stdout: out.join().unwrap_or_default(), stderr: err.join().unwrap_or_default() })
}

/// How long a command cut off is given to end once asked (SIGTERM) before it's killed (SIGKILL), #2055: a git it ran
/// takes its lock file away when asked, never when killed, and a lock left behind stops every landing after it.
const END_GRACE: std::time::Duration = std::time::Duration::from_millis(500);

/// Process `pid`, or the process group it leads (`group`), asked to end, then killed if still there after END_GRACE.
/// `leader`, the process itself when it's Cue's child, is reaped as it ends; one process alone is never signalled
/// again once it has been (its id may be another's by then).
pub(crate) fn end_gently(pid: libc::pid_t, group: bool, mut leader: Option<&mut std::process::Child>) {
    // SAFETY: plain signals to this one process or the group it leads; signal 0 only asks whether any is there.
    let send = |sig: i32| unsafe { if group { libc::killpg(pid, sig) } else { libc::kill(pid, sig) } };
    if send(libc::SIGTERM) != 0 {
        return;
    }
    let until = std::time::Instant::now() + END_GRACE;
    while std::time::Instant::now() < until {
        let reaped = leader.as_deref_mut().is_some_and(|c| matches!(c.try_wait(), Ok(Some(_))));
        if (reaped && !group) || send(0) != 0 {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    send(libc::SIGKILL);
}

/// "tmux didn't answer in 10s": what `capped` says of a command it cut off.
fn timed_out(cmd: &Command, cap: std::time::Duration) -> std::io::Error {
    let name = cmd.get_program().to_string_lossy().rsplit('/').next().unwrap_or("").to_string();
    let took = if cap.subsec_millis() == 0 { format!("{}s", cap.as_secs()) } else { format!("{}ms", cap.as_millis()) };
    std::io::Error::new(std::io::ErrorKind::TimedOut, format!("{name} didn't answer in {took}"))
}

/// Whether program `cmd` ran and succeeded, within its cap.
pub(super) fn run(cmd: &str, args: &[&str]) -> bool {
    let cap = if cmd == "tmux" { tmux_cap() } else { CAP };
    capped(Command::new(bin(cmd)).args(args), cap).map(|o| o.status.success()).unwrap_or(false)
}

/// How long a command Cue runs to type into a terminal or read it may take before it's cut off.
pub(super) const CAP: std::time::Duration = std::time::Duration::from_secs(10);

/// tmux's cap: CAP, or in a test the one it put on its thread (test_tmux::cap_tmux).
pub(super) fn tmux_cap() -> std::time::Duration {
    #[cfg(test)]
    if let Some(cap) = crate::terminal::test_tmux::tmux_cap() {
        return cap;
    }
    CAP
}

/// `s` inside an AppleScript string literal.
pub(super) fn osa(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\r', "")
}

pub(super) fn run_osascript(script: &str) -> Result<String, String> {
    let out = capped(Command::new(bin("osascript")).arg("-e").arg(script), 2 * CAP).map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub(super) fn app_running(name: &str) -> bool {
    Command::new(bin("pgrep")).arg("-xq").arg(name).status().map(|s| s.success()).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_that_hangs_is_cut_off() {
        let t = std::time::Instant::now();
        let e = capped(Command::new("/bin/sleep").arg("30"), std::time::Duration::from_secs(1)).unwrap_err();
        assert!(t.elapsed() < std::time::Duration::from_secs(3), "{:?}", t.elapsed());
        assert_eq!(e.kind(), std::io::ErrorKind::TimedOut);
        assert!(e.to_string().contains("sleep didn't answer in 1s"), "{e}");
        // One that answers: all of its output, more than a pipe holds, and its status.
        let o = capped(Command::new("/bin/sh").args(["-c", "head -c 200000 /dev/zero | tr '\\0' x; exit 3"]), CAP).unwrap();
        assert_eq!(o.stdout.len(), 200_000);
        assert_eq!(o.status.code(), Some(3));
    }

    #[test]
    fn a_group_that_hangs_is_cut_off_with_all_it_started() {
        let t = std::time::Instant::now();
        // The shell waits on a sleep it started: the sleep is killed with it, and nothing holds the output after.
        let e = capped_group(Command::new("/bin/sh").args(["-c", "sleep 30; echo late"]), std::time::Duration::from_secs(1)).unwrap_err();
        assert!(t.elapsed() < std::time::Duration::from_secs(3), "{:?}", t.elapsed());
        assert_eq!(e.kind(), std::io::ErrorKind::TimedOut);
        let o = capped_group(Command::new("/bin/sh").args(["-c", "echo hi; exit 2"]), CAP).unwrap();
        assert_eq!((String::from_utf8_lossy(&o.stdout).trim(), o.status.code()), ("hi", Some(2)));
    }

    /// #2055: a command cut off is asked to end before it's killed, so one holding a lock file (as git does) takes it
    /// away; one that won't end is still killed.
    #[test]
    fn a_command_cut_off_is_asked_first_and_can_take_its_lock_away() {
        let dir = std::env::temp_dir().join(format!("cue-cut-off-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let lock = dir.join("index.lock");
        let script = format!("trap 'rm -f \"{0}\"; exit 1' TERM; : > \"{0}\"; while :; do sleep 0.1; done", lock.display());
        for group in [false, true] {
            let mut cmd = Command::new("/bin/sh");
            cmd.args(["-c", &script]);
            let e = if group { capped_group(&mut cmd, std::time::Duration::from_secs(1)) } else { capped(&mut cmd, std::time::Duration::from_secs(1)) };
            assert_eq!(e.unwrap_err().kind(), std::io::ErrorKind::TimedOut);
            assert!(!lock.exists(), "group {group}: its lock is gone");
        }
        let t = std::time::Instant::now();
        let stubborn = capped(Command::new("/bin/sh").args(["-c", "trap '' TERM; exec sleep 30"]), std::time::Duration::from_secs(1));
        assert_eq!(stubborn.unwrap_err().kind(), std::io::ErrorKind::TimedOut);
        assert!(t.elapsed() < std::time::Duration::from_secs(4), "still killed: {:?}", t.elapsed());
        let _ = std::fs::remove_dir(&dir);
    }
}
