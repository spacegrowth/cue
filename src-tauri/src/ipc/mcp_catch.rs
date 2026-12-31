//! Signing in to an MCP server of a session on another machine from this Mac's browser, without pasting anything (#2070).
//! The agent there waits for the browser on a page of its own at `localhost:<port>`, which is the machine's: this Mac's
//! browser finds nothing at that address. So while the sign-in is under way Cue answers at that address on this Mac,
//! once, and hands what the browser brought to the agent there, as pasting the address did. The sign-in it gets is the
//! machine's own: nothing of this Mac's is copied. Only this sign-in's own answer is taken (its `state`), and only from
//! this Mac. Where the port is taken, the address is pasted as before.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

/// How long the browser is waited for (the window's MCPL_SIGN_WAIT).
const WAIT: Duration = Duration::from_secs(180);

/// Where a sign-in link brings the browser back to, on the agent's own machine.
#[derive(Debug, PartialEq)]
struct Back {
    /// `http://localhost:<port>`.
    origin: String,
    port: u16,
    path: String,
    state: String,
}

/// `link`'s way back, when it's a page on the agent's own machine and the link names its sign-in (`state`).
fn back_of(link: &str) -> Option<Back> {
    let query = link.split_once('?')?.1;
    let of = |k: &str| query.split('&').find_map(|p| p.strip_prefix(k)?.strip_prefix('=')).map(|v| super::settings::percent_decoded(&v.replace('+', " ")));
    let (uri, state) = (of("redirect_uri")?, of("state").filter(|s| !s.is_empty())?);
    let rest = uri.strip_prefix("http://")?;
    let (host, path) = rest.split_once('/')?;
    let (name, port) = host.rsplit_once(':')?;
    let port: u16 = port.parse().ok().filter(|p| *p >= 1024)?;
    matches!(name, "localhost" | "127.0.0.1").then(|| Back { origin: format!("http://{host}"), port, path: format!("/{path}"), state })
}

/// Answer `link`'s way back on this Mac until the browser comes to it, then `done` with the whole address it came to
/// (its error is shown on the page). False when it can't: nothing listens, and the address is to be pasted.
pub(super) fn catch(link: &str, done: impl FnOnce(&str) -> Result<(), String> + Send + 'static) -> bool {
    let Some(back) = back_of(link) else { return false };
    let Ok(v4) = TcpListener::bind(("127.0.0.1", back.port)) else { return false };
    // `localhost` can be the other kind of address: the browser tries both.
    let all: Vec<TcpListener> = std::iter::once(v4).chain(TcpListener::bind(("::1", back.port)).ok()).collect();
    if all.iter().any(|l| l.set_nonblocking(true).is_err()) {
        return false;
    }
    std::thread::spawn(move || {
        let end = Instant::now() + WAIT;
        let mut done = Some(done);
        while Instant::now() < end {
            for mut c in all.iter().filter_map(|l| l.accept().ok()).map(|(c, _)| c) {
                let Some(target) = asked(&mut c) else { continue };
                if !is_answer(&back, &target) {
                    say(&mut c, "404 Not Found", "Nothing here.");
                    continue;
                }
                let Some(done) = done.take() else { return };
                match done(&format!("{}{target}", back.origin)) {
                    Ok(()) => say(&mut c, "200 OK", "Signed in. You can close this page and go back to Cue."),
                    Err(e) => say(&mut c, "200 OK", &format!("That didn't finish: {e}. Go back to Cue and Sign in again.")),
                }
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    });
    true
}

/// Whether `target` is this sign-in's answer: its path, with its own `state`.
fn is_answer(back: &Back, target: &str) -> bool {
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    path == back.path && query.split('&').filter_map(|p| p.strip_prefix("state=")).any(|v| super::settings::percent_decoded(&v.replace('+', " ")) == back.state)
}

/// What the browser asks for: its first line's address.
fn asked(c: &mut TcpStream) -> Option<String> {
    c.set_nonblocking(false).ok()?;
    c.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    let (mut got, mut buf) = (Vec::new(), [0u8; 4096]);
    while !got.windows(2).any(|w| w == b"\r\n") && got.len() < 64 * 1024 {
        match c.read(&mut buf) {
            Ok(n) if n > 0 => got.extend_from_slice(&buf[..n]),
            _ => return None,
        }
    }
    let line = String::from_utf8_lossy(&got).lines().next()?.to_string();
    line.strip_prefix("GET ")?.split(' ').next().map(str::to_string)
}

fn say(c: &mut TcpStream, status: &str, words: &str) {
    let words = words.replace('&', "&amp;").replace('<', "&lt;");
    let page = format!("<!doctype html><meta charset=\"utf-8\"><title>Cue</title><body style=\"font:16px -apple-system;margin:15vh auto;max-width:32em;text-align:center\">{words}");
    let _ = write!(c, "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}", page.len());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn free_port() -> u16 {
        TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
    }

    fn get(port: u16, target: &str) -> String {
        let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(c, "GET {target} HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
        let mut s = String::new();
        c.read_to_string(&mut s).unwrap();
        s
    }

    #[test]
    fn the_browser_coming_back_on_this_mac_is_handed_over_once_and_only_with_this_sign_ins_own_state() {
        let port = free_port();
        let (tx, rx) = std::sync::mpsc::channel();
        assert!(catch(&format!("https://auth.example/authorize?client_id=c&redirect_uri=http%3A%2F%2Flocalhost%3A{port}%2Fcallback&state=s%201"), move |u| { tx.send(u.to_string()).unwrap(); Ok(()) }));
        assert!(get(port, "/favicon.ico").starts_with("HTTP/1.1 404"));
        assert!(get(port, "/callback?code=x&state=other").starts_with("HTTP/1.1 404"), "another's answer isn't taken");
        assert!(rx.try_recv().is_err());
        assert!(get(port, "/callback?code=abc&state=s+1").contains("Signed in"));
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), format!("http://localhost:{port}/callback?code=abc&state=s+1"));
    }

    #[test]
    fn a_way_back_that_isnt_the_agents_own_page_or_whose_port_is_taken_is_left_to_pasting() {
        assert_eq!(back_of("https://claude.ai/api/organizations/1?product_surface=x"), None, "a connector's");
        assert_eq!(back_of("https://a.example/x?redirect_uri=https%3A%2F%2Fevil.example%2Fcb&state=s"), None);
        assert_eq!(back_of("https://a.example/x?redirect_uri=http%3A%2F%2Flocalhost%3A5000%2Fcb"), None, "no state to know it by");
        let taken = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = taken.local_addr().unwrap().port();
        assert!(!catch(&format!("https://a.example/x?redirect_uri=http%3A%2F%2F127.0.0.1%3A{port}%2Fcb&state=s"), |_| Ok(())));
    }
}
