//! Hosts of another build than Cue's own (docs/dev/cue-agent-host.md §12): each build of cue-host lives in a folder
//! of its own under the hosts' root (`b-<build>`; the root itself for the first host, from before builds were told),
//! so a Cue with fixed host code never sends a new session to an older host. An older one is let finish what it runs,
//! then stopped by a signal (nothing is asked of its code, so a broken one can't stay) and its folder cleared.

use super::host_link::HostLink;
use cue_host::proto::Hello;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long a host asked to end (SIGTERM) gets before it's ended (SIGKILL).
const END_GRACE: Duration = Duration::from_secs(2);

/// An older host Cue is connected to while it finishes what it runs.
#[derive(Clone)]
pub(super) struct OldHost {
    pub link: Arc<HostLink>,
    pub pid: i32,
    /// The first host's, in the root itself (its files sit beside the newer hosts' folders).
    pub legacy: bool,
    /// On another machine: its ssh host and the build it is (its folder and program there are named by it).
    pub machine: Option<(String, String)>,
}

impl OldHost {
    /// Whether it's on the machine reached as `host`.
    pub fn on(&self, host: &str) -> bool {
        self.machine.as_ref().is_some_and(|(h, _)| h == host)
    }
}

/// Hosts under `root` other than the one in `current` that still answer; any that don't are gone (their agents went
/// with them), and their folders are cleared.
pub(super) fn find(root: &Path, current: &Path) -> Vec<OldHost> {
    let mut homes: Vec<(PathBuf, bool)> = vec![(root.to_path_buf(), true)];
    if let Ok(dirs) = std::fs::read_dir(root) {
        homes.extend(dirs.flatten().map(|d| d.path()).filter(|p| p.is_dir() && p != current && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("b-"))).map(|p| (p, false)));
    }
    let mut found = vec![];
    for (home, legacy) in homes {
        if !cue_host::daemon::socket(&home).exists() && legacy {
            continue;
        }
        match HostLink::existing(home.clone()).and_then(|link| hello(&link).map(|h| (link, h))) {
            Ok((link, h)) => found.push(OldHost { link, pid: h.pid, legacy, machine: None }),
            Err(_) => clear(&home, legacy),
        }
    }
    found
}

pub(super) fn hello(link: &HostLink) -> Result<Hello, String> {
    serde_json::from_value(link.request(json!({ "op": "hello", "version": cue_host::proto::VERSION }))?).map_err(|e| e.to_string())
}

/// Where an older host stands, for `drain` (hosts.rs).
#[derive(Debug, PartialEq)]
pub(super) enum Standing {
    /// It still runs an agent: kept.
    Busy,
    /// It runs nothing: stopped, its sessions let go.
    Idle,
    /// It's gone, its agents with it: its sessions said to have stopped.
    Gone,
    /// Its connection is down and being made again, and the host may still run (#2046): its sessions are kept,
    /// showing as reconnecting, with what's held for them, so nothing starts a second agent beside one still at work.
    Away,
}

/// Where older host `o` stands now. A host on this Mac whose connection dropped is gone (its socket only goes with
/// it). One on a machine whose connection dropped may only be out of reach: only the machine says it's gone.
pub(super) fn standing(o: &OldHost) -> Standing {
    let link = &o.link;
    if link.connected() {
        match hello(link) {
            Ok(h) if h.sessions.iter().any(|s| s.running) => return Standing::Busy,
            Ok(_) => return Standing::Idle,
            Err(_) if !link.comes_back() => return Standing::Idle,
            Err(_) => {}
        }
    } else if !link.comes_back() {
        return Standing::Gone;
    }
    match still_runs(o) {
        Some(false) => Standing::Gone,
        _ => Standing::Away,
    }
}

/// Whether older host `o` on a machine still runs, as the machine says; None when it can't be asked (out of reach).
fn still_runs(o: &OldHost) -> Option<bool> {
    let (host, build) = o.machine.as_ref()?;
    let b = build.chars().filter(char::is_ascii_hexdigit).collect::<String>();
    let pid = o.pid;
    let ask = format!("if [ \"$(cat \"$HOME/.cue/host/b-{b}/host.pid\" 2>/dev/null)\" = {pid} ] && kill -0 {pid} 2>/dev/null; then echo host-runs; else echo host-gone; fi");
    let said = crate::machines::run(host, &ask).ok()?;
    Some(said.contains("host-runs"))
}

/// The host ended by a signal, then its folder cleared (on a machine, its program too).
pub(super) fn stop(h: &OldHost) {
    h.link.shut();
    match &h.machine {
        None => {
            end_process(h.pid);
            clear(h.link.home(), h.legacy);
        }
        Some((host, build)) => {
            if let Err(e) = crate::machines::run(host, &stop_there(h.pid, build)) {
                eprintln!("cue: couldn't stop the older cue-host on {host}: {e}");
            }
        }
    }
}

/// What ends an older build's host on a machine (by its pid, asked first, then ended) and clears its folder and its
/// program there. Never a pid that isn't a process of yours, nor one past an ordinary pid's range.
fn stop_there(pid: i32, build: &str) -> String {
    let b = build.chars().filter(char::is_ascii_hexdigit).collect::<String>();
    let kill = if pid > 1 { format!("kill {pid} 2>/dev/null; i=0; while kill -0 {pid} 2>/dev/null && [ $i -lt 20 ]; do sleep 0.1; i=$((i+1)); done; kill -9 {pid} 2>/dev/null; ") } else { String::new() };
    format!("{kill}rm -rf \"$HOME/.cue/host/b-{b}\" \"$HOME/.cue/bin/b-{b}\"; true")
}

/// The hosts of other builds on machine `host` (`m_name`, for saying so) that still run: each reached through its own
/// program there (`connect --only-running`, never starting one). A build's folder whose host doesn't answer is
/// cleared with its program; so is a program whose build has no folder. Err when the machine doesn't answer, or one that
/// still runs there doesn't: none found, to be looked for again.
pub(super) fn find_there(host: &str, m_name: &str, current: &str) -> Result<Vec<OldHost>, String> {
    let listed = crate::machines::run(host, "cd \"$HOME/.cue\" 2>/dev/null || exit 0; ls -d host/b-* bin/b-* 2>/dev/null; true")?;
    let builds_of = |prefix: &str| -> Vec<String> { listed.lines().filter_map(|l| l.trim().strip_prefix(prefix)).filter(|b| !b.is_empty() && b.chars().all(|c| c.is_ascii_hexdigit()) && *b != current).map(str::to_string).collect() };
    let (homes, programs) = (builds_of("host/b-"), builds_of("bin/b-"));
    let mut found: Vec<OldHost> = vec![];
    for b in programs.iter().filter(|b| !homes.contains(b)) {
        let _ = crate::machines::run(host, &format!("rm -rf \"$HOME/.cue/bin/b-{b}\""));
    }
    for b in homes {
        let script = format!("exec \"$HOME/.cue/bin/b-{b}/cue-host\" connect --only-running --home \"$HOME/.cue/host/b-{b}\"");
        let ssh = host.to_string();
        // Made again when it drops, as the current build's is (#2046): `--only-running` never starts a host there, and
        // a drop on the way to a machine says nothing of whether its host still runs.
        let dial = super::conn::Dial::Machine { home: PathBuf::from(format!("{m_name}:~/.cue/host/b-{b}")), command: Box::new(move || crate::machines::direct_command(&ssh, &script)), once: false };
        match HostLink::over(dial).and_then(|link| hello(&link).map(|h| (link, h))) {
            Ok((link, h)) => found.push(OldHost { link, pid: h.pid, legacy: false, machine: Some((host.to_string(), b)) }),
            // Not reached: cleared, unless its host still runs (the connection may have failed, not the host).
            Err(e) => {
                let clear = format!("p=$(cat \"$HOME/.cue/host/b-{b}/host.pid\" 2>/dev/null); if [ -n \"$p\" ] && kill -0 \"$p\" 2>/dev/null; then echo \"still running\"; else {}; fi", stop_there(0, &b));
                let runs = crate::machines::run(host, &clear).map_or(true, |o| o.contains("still running"));
                eprintln!("cue: an older cue-host on {m_name} ({b}) didn't answer ({e}): {}", if runs { "left alone" } else { "cleared" });
                if runs {
                    found.iter().for_each(|o| o.link.shut());
                    return Err(format!("an older cue-host on {m_name} didn't answer ({e})"));
                }
            }
        }
    }
    Ok(found)
}

/// Process `pid` asked to end, then ended. Never this process (a host can run inside it: the tests'), nor nothing.
pub(super) fn end_process(pid: i32) {
    if pid <= 0 || pid == std::process::id() as i32 {
        return;
    }
    // SAFETY: plain signals to one process id; signal 0 only asks whether it's still there.
    unsafe {
        libc::kill(pid, libc::SIGTERM);
        let until = Instant::now() + END_GRACE;
        while libc::kill(pid, 0) == 0 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(50));
        }
        if libc::kill(pid, 0) == 0 {
            libc::kill(pid, libc::SIGKILL);
        }
    }
}

/// What a host kept, dropped: a build's folder whole; for the first host, its own files in the root (the newer hosts'
/// folders beside them stay).
fn clear(home: &Path, legacy: bool) {
    if !legacy {
        let _ = std::fs::remove_dir_all(home);
        return;
    }
    let _ = std::fs::remove_dir_all(home.join("sessions"));
    for f in ["host.sock", "host.pid", "host.lock", "host.log"] {
        let _ = std::fs::remove_file(home.join(f));
    }
}
