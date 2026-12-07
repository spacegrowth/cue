//! Open preview (#1484) with Try first (#1483), walked together (#1499): an item waiting to try on its copy opens from
//! its page, on this Mac as it is or carried from another machine; once your Looks right lands it and it's done, its
//! preview is gone and a carried port let go.

use super::desk_check_first::{begin, lands, turns};
use super::desk_commit::{ends, item};
use super::desk_preview::{app, page};
use super::team::git;
use crate::testing::World;
use serde_json::json;
use std::net::TcpStream;
use std::sync::atomic::Ordering;

/// 9. On this Mac: its holder names the port its app runs on from its copy while it waits to try; the page opens it
/// as it is. Looks right lands it; done, it offers no preview.
#[test]
fn open_preview_on_this_mac_while_it_waits_to_try_and_none_once_it_landed() {
    let t = begin();
    t.waits("");
    let (port, stop) = app();
    ends(&t.w, &t.h, &format!("It runs on my copy for you to try.\nPREVIEW: #{} {port}", t.id));
    t.ticks();
    t.waits("");
    assert_eq!(t.it()["preview"], json!([port]), "{}", t.it());
    let r = t.w.hub().desk_preview(&t.id).unwrap();
    let url = format!("http://localhost:{port}/");
    assert_eq!((r["answering"].as_bool(), r["url"].as_str(), r["moved"].as_str()), (Some(true), Some(url.as_str()), Some("")), "{r}");
    assert!(page(&url).ends_with("hi"));
    t.looks_right();
    t.landed_done("a.txt", "its work\n");
    assert_eq!(t.w.hub().desk_preview(&t.id).unwrap()["ports"], json!([]), "done: no preview");
    stop.store(true, Ordering::SeqCst);
}

/// 9. On another machine: an item worked there, its way checking first, waits on its copy here; its holder's app
/// there is carried to this Mac and opens; Looks right lands it, and once it's done the carried port is let go.
#[test]
fn open_preview_from_another_machine_while_it_waits_to_try_then_let_go_once_it_landed() {
    let w = World::new();
    let home = w.home().to_path_buf();
    let (checked, after) = (home.join("checked").to_string_lossy().to_string(), home.join("after").to_string_lossy().to_string());
    let l = lands(&checked, &after, "own", "[Deploy] echo a >> {after}");
    let save = |_: &World, project: &str, _: &std::path::Path| { crate::desk::lands::save(project, crate::desk::lands::Place::Repo, &l).unwrap(); };
    let ((dir, _, there, project, id, h), ssh) = super::desk_remote::routed_there_with(&w, save);
    ssh.host("box", crate::testing::CARRIES_PORTS);
    super::desk_remote::works_there(&there, &id, "a.txt", "its work\n", "first go");
    // "box"'s app is played by one on this Mac: its port is taken here, so it opens on another.
    let (port, stop) = app();
    ends(&w, &h, &format!("It runs.\nPREVIEW: #{id} {port}\n{}", super::desk_remote::done_there(&there, &id)));
    turns(&w);
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["finish"]["step"].as_str()), (Some("finishing"), Some("try")), "waits to try: {it}");
    assert!(!git(&dir, &["log", "--format=%s", "main"]).contains(&format!("(#{id})")), "not on main");
    assert_eq!(it["preview"], json!([port]), "{it}");
    let r = w.hub().desk_preview(&id).unwrap();
    let url = r["url"].as_str().unwrap_or("").to_string();
    assert_ne!(url, format!("http://localhost:{port}/"), "{r}");
    assert_eq!((r["answering"].as_bool(), r["machine"].as_str()), (Some(true), Some("box")), "{r}");
    assert!(page(&url).ends_with("hi"), "through the machine's link");
    w.hub().desk_looks_right(&id).unwrap();
    turns(&w);
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "done", "{it}");
    assert_eq!(git(&dir, &["log", "-1", "--format=%s", "main"]).trim(), format!("Header jumps (#{id})"));
    w.hub().desk_preview_tick();
    let here: u16 = url.trim_start_matches("http://localhost:").trim_end_matches('/').parse().unwrap();
    crate::testing::until("the carried port let go", || TcpStream::connect(("127.0.0.1", here)).is_err());
    assert_eq!(w.hub().desk_preview(&id).unwrap()["ports"], json!([]));
    stop.store(true, Ordering::SeqCst);
}
