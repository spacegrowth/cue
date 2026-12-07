//! Open preview on an item (#1484, desk/preview.rs): its session's PREVIEW: line names the port its app answers on;
//! Cue says whether something answers there and where to open it, on this Mac as it is, from another machine
//! carried over that machine's link; Preview stopped once nothing answers; let go when the item is done.

use super::desk::{desk, ends, holder, item, new_lead, sent_to};
use crate::desk::parse::{lines, Line};
use crate::testing::World;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// An app on this Mac answering every page with "hi" on a port of its own, until `stop` is set: (port, stop).
pub(super) fn app() -> (u16, Arc<AtomicBool>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    l.set_nonblocking(true).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let until = stop.clone();
    std::thread::spawn(move || {
        while !until.load(Ordering::SeqCst) {
            match l.accept() {
                Ok((mut c, _)) => {
                    let _ = c.set_nonblocking(false);
                    let mut b = [0u8; 512];
                    let _ = c.read(&mut b);
                    let _ = c.write_all(b"HTTP/1.0 200 OK\r\nContent-Length: 2\r\n\r\nhi");
                }
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(10)),
            }
        }
    });
    (port, stop)
}

/// What `url` (http://localhost:<port>/) says back, read whole.
pub(super) fn page(url: &str) -> String {
    let port: u16 = url.trim_start_matches("http://localhost:").trim_end_matches('/').parse().unwrap();
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.write_all(b"GET / HTTP/1.0\r\n\r\n").unwrap();
    let mut out = String::new();
    let _ = s.read_to_string(&mut out);
    out
}

#[test]
fn a_preview_line_says_where_the_items_app_answers_and_whether_it_still_does() {
    let w = World::new();
    let (h, project) = holder(&w);
    let l = new_lead(&w, &project);
    ends(&w, &l, "ITEM: feature | New board | done when: it shows\nROUTE: #new -> cue-teams | why: it made the board");
    let id = item(&desk(&w, &project), "New board")["id"].as_str().unwrap().to_string();
    // Its brief says how to name the port.
    assert!(sent_to(&w, &h).iter().any(|t| t.contains(&format!("say PREVIEW: #{id} <port>"))), "{:?}", sent_to(&w, &h));
    assert_eq!(w.hub().desk_preview(&id).unwrap()["ports"], serde_json::json!([]), "nothing named yet");
    let (port, stop) = app();
    ends(&w, &h, &format!("It runs.\nPREVIEW: #{id} http://localhost:{port}/"));
    assert_eq!(item(&desk(&w, &project), "New board")["preview"], serde_json::json!([port]));
    let r = w.hub().desk_preview(&id).unwrap();
    assert_eq!((r["answering"].as_bool(), r["url"].as_str(), r["moved"].as_str()), (Some(true), Some(format!("http://localhost:{port}/").as_str()), Some("")), "{r}");
    assert!(page(r["url"].as_str().unwrap()).ends_with("hi"));
    // Only its holder names its ports.
    ends(&w, &l, &format!("PREVIEW: #{id} 9"));
    assert_eq!(item(&desk(&w, &project), "New board")["preview"], serde_json::json!([port]));
    // The app stopped: nothing answers, the page says so.
    stop.store(true, Ordering::SeqCst);
    crate::testing::until("the app's port let go", || TcpStream::connect(("127.0.0.1", port)).is_err());
    assert_eq!(w.hub().desk_preview(&id).unwrap()["answering"].as_bool(), Some(false));
    // Its session says it stopped: no preview on the item.
    ends(&w, &h, &format!("PREVIEW: #{id} stopped"));
    assert!(item(&desk(&w, &project), "New board").get("preview").is_none());
}

#[test]
fn a_preview_line_reads_ports_in_the_ways_sessions_write_them() {
    let p = |t: &str| lines(t).into_iter().find_map(|l| if let Line::Preview { id, ports } = l { Some((id, ports)) } else { None });
    assert_eq!(p("PREVIEW: #a1 5173"), Some(("a1".into(), vec![5173])));
    assert_eq!(p("**PREVIEW:** #a1 http://127.0.0.1:5173/app and port 8080"), Some(("a1".into(), vec![5173, 8080])));
    assert_eq!(p("PREVIEW: #a1 1, 2, 3, 4"), Some(("a1".into(), vec![1, 2, 3])), "three at most");
    assert_eq!(p("PREVIEW: #a1 stopped."), Some(("a1".into(), vec![])));
    assert_eq!(p("PREVIEW: #a1 soon"), None);
    assert_eq!(p("PREVIEW: #a1 <port>"), None);
    assert_eq!(p("PREVIEW: 5173"), None, "no item");
}

/// On another machine the port is carried to this Mac over that machine's link: the same number when it's free here,
/// else another, said. The machine's app stopping reads as Preview stopped; the item done, the port is let go.
#[test]
fn a_preview_on_another_machine_is_carried_here_and_let_go_when_the_item_is_done() {
    let w = World::new();
    let ((_, _, _, project, id, h), ssh) = super::desk_remote::routed_there(&w);
    ssh.host("box", crate::testing::CARRIES_PORTS);
    // "box"'s app is played by one on this Mac, so its port is taken here: it opens on another.
    let (port, stop) = app();
    ends(&w, &h, &format!("PREVIEW: #{id} {port}"));
    assert_eq!(item(&desk(&w, &project), "Header jumps")["preview"], serde_json::json!([port]));
    let r = w.hub().desk_preview(&id).unwrap();
    let url = r["url"].as_str().unwrap().to_string();
    assert_ne!(url, format!("http://localhost:{port}/"), "{r}");
    assert_eq!((r["answering"].as_bool(), r["moved"].as_str().map(|m| m.starts_with(&format!("Port {port} was taken on this Mac")))), (Some(true), Some(true)), "{r}");
    assert!(page(&url).ends_with("hi"), "through the machine's link");
    // Asked again, the same carried port.
    assert_eq!(w.hub().desk_preview(&id).unwrap()["url"].as_str(), Some(url.as_str()));
    stop.store(true, Ordering::SeqCst);
    crate::testing::until("the app's port let go", || TcpStream::connect(("127.0.0.1", port)).is_err());
    assert_eq!(w.hub().desk_preview(&id).unwrap()["answering"].as_bool(), Some(false), "carried, but nothing answers there");
    // Done: the carried port goes at the next tick.
    w.hub().write(|st| st.desk.item_mut(&id).unwrap().state = "done".into());
    w.hub().desk_preview_tick();
    let here: u16 = url.trim_start_matches("http://localhost:").trim_end_matches('/').parse().unwrap();
    crate::testing::until("the carried port let go", || TcpStream::connect(("127.0.0.1", here)).is_err());
    assert_eq!(w.hub().desk_preview(&id).unwrap()["ports"], serde_json::json!([]));
}
