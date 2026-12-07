//! Open preview on an item (#1484, docs/reviews/own-flows-check-before-land-preview.md step 3). A session whose work
//! can be opened in a browser runs it on its copy and says `PREVIEW: #<id> <port>` (desk/hub/turn/heard.rs
//! `preview_said`); the item's page and row then offer Open preview.
//!
//! On this Mac the port is opened as it is. On another machine Cue carries it here over the machine's own link (the
//! shared ssh connection, machines::shared: no new sign-in, nothing opened to the network, only this Mac can reach it),
//! on the same port number when that's free here, else on another, said on the page. Before the button shows, and on
//! each click, Cue checks something answers there; else the page says Preview stopped. A carried port is let go once
//! its item is done or dropped, or its session names other ports (`desk_preview_tick`, each of the watcher's ticks).

use crate::hub::Hub;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// What a session is told about previews, in its item's brief (desk/mod.rs).
pub fn preview_words(id: &str) -> String {
    format!(
        "If what you build opens in a browser, run it on your copy on a free port (another session may use the usual one), \
         keep it running, and say PREVIEW: #{id} <port> on a line of its own (up to three ports, the page first); say \
         PREVIEW: #{id} stopped once it isn't running. It opens from the item's page."
    )
}

/// A port of an item's app on another machine, carried to this Mac: `port` there answers on `here`. `child` is the ssh
/// that asked for it; when the machine's shared connection holds the forward, that ssh has ended by itself.
struct Carried {
    item: String,
    host: String,
    port: u16,
    here: u16,
    child: Child,
}

static CARRIED: Mutex<Vec<Carried>> = Mutex::new(Vec::new());

/// How long Cue waits for a carried port to be there before it says the machine can't be reached.
const CARRY_WAIT: Duration = Duration::from_secs(10);

impl Hub {
    /// Item `id`'s preview as its page shows it: the ports its session named (`ports`), the address to open (`url`,
    /// on this Mac), whether something answers there (`answering`), and `moved`, a sentence when a port opens here
    /// on another number. With no ports, or the item done or dropped, nothing is carried and `ports` is empty. Err:
    /// no such item, or its machine can't be reached.
    pub(crate) fn desk_preview(&self, id: &str) -> Result<Value, String> {
        let (ports, machine) = self
            .read(|st| {
                let it = st.desk.item(id)?;
                let open = !matches!(it.state.as_str(), "done" | "dropped");
                let sid = it.holder.as_ref().map(|h| h.sid.clone()).unwrap_or_default();
                let machine = st.sessions.get(&sid).map_or_else(|| it.machine.clone(), |s| s.origin.machine.clone());
                Some((if open { it.preview.clone() } else { vec![] }, machine))
            })
            .ok_or_else(|| format!("No item #{id}."))?;
        if ports.is_empty() {
            let_go(|k| k.item == id);
            return Ok(json!({ "ports": [], "url": "", "answering": false, "moved": "" }));
        }
        let host = if machine.is_empty() { String::new() } else { crate::machines::get(&machine).map(|m| m.host).ok_or_else(|| format!("{} isn't one of your machines any more.", crate::machines::display_name(&machine)))? };
        let mut here = Vec::new();
        for &p in &ports {
            here.push(if host.is_empty() { p } else { carry(id, &host, p).map_err(|e| format!("Can't reach {}: {e}", crate::machines::display_name(&machine)))? });
        }
        let moved: Vec<String> = ports.iter().zip(&here).filter(|(p, h)| p != h).map(|(p, h)| format!("Port {p} was taken on this Mac, so it opens on {h}.")).collect();
        let moved = moved.join(" ");
        Ok(json!({ "ports": ports, "url": format!("http://localhost:{}/", here[0]), "answering": answers(here[0]), "moved": moved, "machine": machine }))
    }

    /// Carried ports whose item is done or dropped, gone, or no longer names them: let go. Nothing to do (no store
    /// read) while none is carried.
    pub(crate) fn desk_preview_tick(&self) {
        let carried: Vec<(String, u16)> = {
            let c = crate::locking::lock(&CARRIED, "preview");
            c.iter().map(|k| (k.item.clone(), k.port)).collect()
        };
        if carried.is_empty() {
            return;
        }
        let wanted: Vec<(String, u16)> = self.read(|st| {
            carried.iter().filter(|(id, p)| st.desk.item(id).is_some_and(|it| !matches!(it.state.as_str(), "done" | "dropped") && it.preview.contains(p))).cloned().collect()
        });
        let_go(|k| !wanted.iter().any(|(id, p)| *id == k.item && *p == k.port));
    }
}

/// Port `port` on `host`, carried to this Mac for item `item`: the port it answers on here. One already carried and
/// still there is used again; one that went (the machine's link dropped, Cue restarted) is carried again.
fn carry(item: &str, host: &str, port: u16) -> Result<u16, String> {
    let was = {
        let mut c = crate::locking::lock(&CARRIED, "preview");
        let at = c.iter().position(|k| k.item == item && k.host == host && k.port == port);
        at.map(|i| c.remove(i))
    };
    if let Some(mut k) = was {
        if still_there(&mut k) {
            let here = k.here;
            crate::locking::lock(&CARRIED, "preview").push(k);
            return Ok(here);
        }
        end(k);
    }
    let here = if free(port) { port } else { any_free()? };
    let spec = format!("127.0.0.1:{here}:localhost:{port}");
    let mut child = Command::new(crate::machines::ssh_program())
        .args(crate::machines::shared())
        .args(["-o", "BatchMode=yes", "-o", "ConnectTimeout=8", "-o", "ExitOnForwardFailure=yes", "-N", "-L", &spec, "-T", host])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let end_by = Instant::now() + CARRY_WAIT;
    loop {
        if listening(here) {
            break;
        }
        // Ended by itself: the shared connection holds the forward (fine once it's there), or it was refused.
        if let Ok(Some(status)) = child.try_wait() {
            if status.success() && listening(here) {
                break;
            }
            let mut why = String::new();
            if let Some(mut e) = child.stderr.take() {
                let _ = e.read_to_string(&mut why);
            }
            return Err(why.lines().last().map(str::trim).filter(|l| !l.is_empty()).unwrap_or("its link refused the port").to_string());
        }
        if Instant::now() > end_by {
            let _ = child.kill();
            let _ = child.wait();
            return Err("it didn't answer in time".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    crate::locking::lock(&CARRIED, "preview").push(Carried { item: item.into(), host: host.into(), port, here, child });
    Ok(here)
}

/// Whether carried port `k` is still there: its ssh runs, or ended well and the port still listens here.
fn still_there(k: &mut Carried) -> bool {
    match k.child.try_wait() {
        Ok(None) => listening(k.here),
        Ok(Some(s)) => s.success() && listening(k.here),
        Err(_) => false,
    }
}

/// Every carried port `which` picks, let go (off the lock: ending one may run ssh).
fn let_go(which: impl Fn(&Carried) -> bool) {
    let gone: Vec<Carried> = {
        let mut c = crate::locking::lock(&CARRIED, "preview");
        let (gone, kept): (Vec<Carried>, Vec<Carried>) = c.drain(..).partition(|k| which(k));
        *c = kept;
        gone
    };
    gone.into_iter().for_each(end);
}

/// Carried port `k` let go: its ssh ended; when the shared connection held it, that connection is asked to drop it.
fn end(mut k: Carried) {
    if let Ok(None) = k.child.try_wait() {
        let _ = k.child.kill();
        let _ = k.child.wait();
        return;
    }
    let spec = format!("127.0.0.1:{}:localhost:{}", k.here, k.port);
    let _ = Command::new(crate::machines::ssh_program())
        .args(crate::machines::shared())
        .args(["-o", "BatchMode=yes", "-O", "cancel", "-L", &spec, "-T", &k.host])
        .stdin(Stdio::null())
        .output();
}

/// Whether nothing on this Mac holds `port` (on its loopback address, where a carried port listens).
fn free(port: u16) -> bool {
    TcpListener::bind(("127.0.0.1", port)).is_ok()
}

/// A port nothing on this Mac holds now, as the system gives one out.
fn any_free() -> Result<u16, String> {
    TcpListener::bind(("127.0.0.1", 0)).and_then(|l| l.local_addr()).map(|a| a.port()).map_err(|e| e.to_string())
}

/// Whether something takes a connection on `port` here.
fn listening(port: u16) -> bool {
    TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port)), Duration::from_millis(300)).is_ok()
}

/// Whether an app answers on `port` here: asked for its first page, it says anything back within 3 s. A carried port
/// takes the connection even when nothing runs there, then closes it unanswered, so taking it isn't enough. An app
/// that listens only on IPv6's loopback (as some dev servers do for "localhost") is tried there too.
pub(crate) fn answers(port: u16) -> bool {
    let ask = |addr: SocketAddr| -> bool {
        let Ok(mut s) = TcpStream::connect_timeout(&addr, Duration::from_secs(1)) else { return false };
        let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
        let _ = s.set_write_timeout(Some(Duration::from_secs(1)));
        if s.write_all(b"HEAD / HTTP/1.0\r\nHost: localhost\r\n\r\n").is_err() {
            return false;
        }
        let mut b = [0u8; 1];
        matches!(s.read(&mut b), Ok(n) if n > 0)
    };
    ask(SocketAddr::from(([127, 0, 0, 1], port))) || ask(SocketAddr::from((std::net::Ipv6Addr::LOCALHOST, port)))
}
