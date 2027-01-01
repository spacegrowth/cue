//! What is down when an agent can't get through (#2126): the internet where it runs (this Mac, or the machine its
//! session is on), or only the agent's service. Asked only while a session there can't connect (hub/no_link.rs), with
//! one short web request each to the agent's service and, when that fails, to two sites that are always up. Nothing of
//! yours is in them.
//!
//! Also when this Mac's network changed or it woke (`changed`): whatever waits to try a connection again then tries it
//! at once, rather than sit out a pause that had grown while the connection was down.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// What a look found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// It couldn't be looked at (no curl there, the machine itself out of reach).
    Unknown,
    /// No internet there.
    Offline,
    /// The internet is there, the agent's service isn't.
    NoService,
    Up,
}

/// Looks at the network, and says where this Mac is on it. A test's stands in for it: no test reaches the network.
pub trait Net: Send + Sync {
    /// What agent `who` ("Claude", "Codex", "Pi") can reach from `machine` ("": this Mac). Slow: off the hub's threads.
    fn look(&self, machine: &str, who: &str) -> Reach;
    /// This Mac's own address on its network, "" with none. Nothing is sent: asked every second.
    fn here(&self) -> String;
}

/// The network itself.
pub struct Real;

impl Net for Real {
    fn look(&self, machine: &str, who: &str) -> Reach {
        let script = script(who);
        let said = match machine {
            "" => std::process::Command::new("/bin/sh").args(["-c", &script]).stdin(std::process::Stdio::null()).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).to_string()),
            m => crate::machines::run(m, &script).ok(),
        };
        found(&said.unwrap_or_default())
    }

    fn here(&self) -> String {
        // "Connecting" a UDP socket only asks the system which way it would go.
        let at = std::net::UdpSocket::bind("0.0.0.0:0").and_then(|s| s.connect("1.1.1.1:443").and_then(|()| s.local_addr()));
        at.map(|a| a.ip().to_string()).unwrap_or_default()
    }
}

/// Where agent `who`'s service answers. Pi's is whichever provider it's set to: none is asked, so only the internet is.
fn service(who: &str) -> Option<&'static str> {
    match who {
        "Claude" => Some("api.anthropic.com"),
        "Codex" => Some("chatgpt.com"),
        _ => None,
    }
}

/// The look, as a shell runs it here or on a machine: one word. Any answer at all counts as reached; only curl's own
/// "couldn't find, connect to or hear from it" (5, 6, 7, 28, 35, 52, 56) doesn't. With no curl, whether bash can open
/// a connection there.
fn script(who: &str) -> String {
    let asks = match service(who) {
        Some(host) => format!("if up {host}; then echo up; elif net; then echo no-service; else echo offline; fi"),
        None => "if net; then echo up; else echo offline; fi".to_string(),
    };
    format!(
        "if command -v curl >/dev/null 2>&1; then\n\
         up() {{ curl -s -o /dev/null -m 8 --connect-timeout 5 \"https://$1/\"; case $? in 5|6|7|28|35|52|56) return 1;; esac; return 0; }}\n\
         elif command -v bash >/dev/null 2>&1 && command -v timeout >/dev/null 2>&1; then\n\
         up() {{ timeout 6 bash -c \"exec 3<>/dev/tcp/$1/443\" 2>/dev/null; }}\n\
         else echo unknown; exit 0; fi\n\
         net() {{ up github.com || up www.apple.com; }}\n\
         {asks}"
    )
}

/// What the look said.
fn found(said: &str) -> Reach {
    match said.lines().last().map(str::trim).unwrap_or_default() {
        "up" => Reach::Up,
        "no-service" => Reach::NoService,
        "offline" => Reach::Offline,
        _ => Reach::Unknown,
    }
}

/// How many times this Mac's network has changed, or it woke, since Cue started.
static CHANGES: AtomicU64 = AtomicU64::new(0);

/// This Mac's network changed, or it woke.
pub fn note_change() {
    CHANGES.fetch_add(1, Ordering::SeqCst);
}

pub fn changes() -> u64 {
    CHANGES.load(Ordering::SeqCst)
}

/// Waits `pause` before a connection is tried again, or until this Mac's network changes or it wakes: whether it did.
pub fn pause(pause: Duration) -> bool {
    let (was, until) = (changes(), Instant::now() + pause);
    loop {
        if changes() != was {
            return true;
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return false;
        }
        std::thread::sleep(left.min(Duration::from_millis(250)));
    }
}

/// Whether `said` (an agent's, git's or GitHub's own words for a failure) is about not getting through at all: no such
/// host, no route, nothing answering, the connection dropped. Never a refusal (not signed in, no such repository).
pub fn no_connection(said: &str) -> bool {
    let s = said.to_ascii_lowercase();
    const NOT_THERE: [&str; 36] = [
        "econnrefused", "econnreset", "enotfound", "etimedout", "enetunreach", "enetdown", "ehostunreach", "ehostdown", "eai_again", "epipe",
        "connectionrefused", "failedtoopensocket", "unable to connect", "connection error", "connection refused", "connection reset",
        "connection closed", "connection timed out", "connection lost", "could not resolve", "couldn't resolve", "couldn't connect",
        "failed to connect", "network is unreachable", "network is down", "no route to host", "operation timed out", "temporary failure in name resolution",
        "nodename nor servname", "no such host", "error connecting to", "fetch failed", "stream disconnected", "socket connection was closed",
        "the remote end hung up", "request timed out",
    ];
    NOT_THERE.iter().any(|w| s.contains(w))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_looks_word_says_what_is_down_and_anything_else_is_not_known() {
        for (said, r) in [("up\n", Reach::Up), ("motd\nno-service\n", Reach::NoService), ("offline", Reach::Offline), ("unknown", Reach::Unknown), ("", Reach::Unknown)] {
            assert_eq!(found(said), r, "{said:?}");
        }
    }

    /// The look itself, run with a stand-in curl that fails as told: nothing leaves the machine.
    #[test]
    fn the_look_tells_this_machine_offline_from_the_service_down() {
        let dir = std::env::temp_dir().join(format!("cue-reach-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let run = |who: &str, curl: &str| {
            let fake = dir.join("curl");
            std::fs::write(&fake, format!("#!/bin/sh\n{curl}\n")).unwrap();
            std::fs::set_permissions(&fake, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
            let out = std::process::Command::new("/bin/sh").args(["-c", &script(who)]).env("PATH", format!("{}:/usr/bin:/bin", dir.display())).output().unwrap();
            found(&String::from_utf8_lossy(&out.stdout))
        };
        assert_eq!(run("Claude", "exit 0"), Reach::Up);
        assert_eq!(run("Claude", "exit 60"), Reach::Up, "it answered, if not as curl likes");
        assert_eq!(run("Claude", "exit 6"), Reach::Offline);
        assert_eq!(run("Claude", "case \"$*\" in *anthropic*) exit 7;; esac"), Reach::NoService);
        assert_eq!(run("Codex", "case \"$*\" in *chatgpt*) exit 28;; esac"), Reach::NoService);
        assert_eq!(run("Pi", "exit 7"), Reach::Offline);
        assert_eq!(run("Pi", "case \"$*\" in *github*) exit 7;; esac"), Reach::Up);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn not_getting_through_is_told_from_being_refused() {
        for s in [
            "API Error: Unable to connect to API (ConnectionRefused)",
            "API Error: Connection error.",
            "fatal: unable to access 'https://github.com/a/b.git/': Could not resolve host: github.com",
            "ssh: connect to host github.com port 22: Network is unreachable",
            "error connecting to api.github.com",
            "fetch failed",
            "stream disconnected before completion",
        ] {
            assert!(no_connection(s), "{s}");
        }
        for s in ["remote: Permission to a/b.git denied", "! [rejected] main -> main (non-fast-forward)", "API Error: 400 invalid request", "gh: Not Found (HTTP 404)", "Please run gh auth login", ""] {
            assert!(!no_connection(s), "{s}");
        }
    }

    #[test]
    fn a_pause_ends_at_once_when_the_network_changes() {
        let t0 = Instant::now();
        let waits = std::thread::spawn(|| pause(Duration::from_secs(30)));
        while !waits.is_finished() {
            note_change();
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(waits.join().unwrap() && t0.elapsed() < Duration::from_secs(10));
        // Others' tests may note a change meanwhile: only that it comes back is sure.
        pause(Duration::from_millis(1));
    }
}
