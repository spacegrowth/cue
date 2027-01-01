//! The free disk a new session needs (Desk settings, Limits) holds wherever a Desk's items start (#2117): on its only
//! place as on one of several, this Mac or another, and as the disk is at that start. What can't start waits, says why
//! and starts by itself once there's room; a disk that can't be read holds nothing up; work going on carries on.

use super::desk_commit::{ends, item};
use super::desk_health::{free_on_box, set_disk};
use super::desk_remote::routed_there;
use crate::testing::World;
use serde_json::json;

const FULL: u64 = 100 * 1024;
const ROOM: u64 = 50 * 1024 * 1024;

/// This Mac's free space as Cue's ask reads it: a `df` first on the PATH its login shell sets, which says `says`.
/// The login shell is put back as it goes.
struct Here<'a> {
    w: &'a World,
    was: Option<std::ffi::OsString>,
}

impl<'a> Here<'a> {
    fn new(w: &'a World, kb: u64) -> Self {
        let h = Here { w, was: std::env::var_os("SHELL") };
        let (df, shell) = (w.home().join("disk/bin"), w.home().join("disk/shell"));
        for (dir, name) in [(&df, "df"), (&shell, "login-shell")] {
            std::fs::create_dir_all(dir).unwrap();
            std::os::unix::fs::symlink(crate::testing::fake_claude::runner(), dir.join(name)).unwrap();
        }
        std::fs::write(shell.join("steps"), format!("PATH='{}':\"$PATH\"; export PATH\nshift\nexec /bin/sh -c \"$1\"\n", df.to_string_lossy())).unwrap();
        h.free(kb);
        std::env::set_var("SHELL", shell.join("login-shell"));
        h
    }

    fn free(&self, kb: u64) {
        self.says(&format!("echo 'Filesystem 1024-blocks Used Available Capacity Mounted on'\necho '/dev/disk1 480000000 1 {kb} 1% /'\n"));
    }

    fn says(&self, steps: &str) {
        std::fs::write(self.w.home().join("disk/bin/steps"), steps).unwrap();
    }
}

impl Drop for Here<'_> {
    fn drop(&mut self) {
        match self.was.take() {
            Some(s) => std::env::set_var("SHELL", s),
            None => std::env::remove_var("SHELL"),
        }
    }
}

/// A Desk that uses only this Mac: (its project, its lead).
fn on_this_mac(w: &World) -> (String, String) {
    let dir = super::team::main_repo(w);
    let r = crate::ipc::desk_start_named(w.hub(), &dir.to_string_lossy(), true, Some("Shop")).unwrap();
    w.settle();
    (r["id"].as_str().unwrap().into(), r["sid"].as_str().unwrap().into())
}

fn files(w: &World, project: &str, lead: &str, title: &str, route: &str) -> serde_json::Value {
    ends(w, lead, &format!("ITEM: bug | {title} | done when: it stays put\nROUTE: #new -> new{route} | why: next"));
    w.advance(1000);
    item(w, project, title)
}

/// A minute and a bit on, with Cue's ticks: a place taking no work is asked again, then what waits for it starts.
fn a_minute_on(w: &World) {
    w.advance(61_000);
    for _ in 0..2 {
        w.hub().desk_finish_tick();
        w.advance(1000);
    }
}

fn started(it: &serde_json::Value) -> bool {
    it["holder"]["sid"].is_string()
}

#[test]
fn a_desk_on_this_mac_alone_waits_on_a_full_disk_says_why_and_starts_by_itself() {
    let w = World::new();
    let (project, lead) = on_this_mac(&w);
    let here = Here::new(&w, ROOM);
    let at_work = files(&w, &project, &lead, "Header jumps", "");
    assert!(started(&at_work), "{at_work}");
    // The disk fills up a moment later.
    here.free(FULL);
    let it = files(&w, &project, &lead, "Footer jumps", "");
    assert!(!started(&it) && it["state"] == "queued", "no session on a full disk: {it}");
    assert!(it["machine_off"].as_str().unwrap_or("").starts_with("this Mac isn't taking work: only 0.1 GB free on its disk"), "its row says why: {it}");
    assert!(it["start_full"].is_null(), "not said to have too many items at work: {it}");
    a_minute_on(&w);
    assert!(!started(&item(&w, &project, "Footer jumps")), "still full");
    let same = item(&w, &project, "Header jumps");
    assert!(same["state"] == "working" && same["holder"]["sid"] == at_work["holder"]["sid"], "what's at work carries on: {same}");
    here.free(ROOM);
    a_minute_on(&w);
    let it = item(&w, &project, "Footer jumps");
    assert!(started(&it) && it["machine_off"].is_null(), "started by itself: {it}");
}

#[test]
fn a_raised_setting_holds_from_the_next_start() {
    let w = World::new();
    let (project, lead) = on_this_mac(&w);
    let _here = Here::new(&w, ROOM);
    assert!(started(&files(&w, &project, &lead, "Header jumps", "")));
    w.hub().desk_lands_set(&project, &json!({ "new_session_disk_gb": 100 })).unwrap();
    let it = files(&w, &project, &lead, "Footer jumps", "");
    assert!(!started(&it) && it["machine_off"].as_str().unwrap_or("").contains("needs 100 GB"), "{it}");
}

#[test]
fn a_disk_that_cant_be_read_holds_nothing_up() {
    let w = World::new();
    let (project, lead) = on_this_mac(&w);
    let here = Here::new(&w, FULL);
    here.says("exit 1\n");
    assert!(started(&files(&w, &project, &lead, "Header jumps", "")), "not known: it starts");
    // Full, then not readable any more: what waited starts.
    here.free(FULL);
    assert!(!started(&files(&w, &project, &lead, "Footer jumps", "")));
    here.says("exit 1\n");
    a_minute_on(&w);
    let it = item(&w, &project, "Footer jumps");
    assert!(started(&it), "{it}");
}

#[test]
fn another_machine_is_asked_at_each_start_alone_or_among_several() {
    let w = World::new();
    let ((_, _, there, project, _, _), ssh) = routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    let here = Here::new(&w, ROOM);
    free_on_box(&ssh, ROOM);
    ssh.host("box", &set_disk());
    let on = |machines: serde_json::Value| w.hub().desk_lands_set(&project, &json!({ "machines": machines, "machine_folders": { "box": there.to_string_lossy() } })).unwrap();
    on(json!(["box"]));
    assert_eq!(files(&w, &project, &lead, "Menu jumps", "")["machine"], "box");
    // Box fills up within the minutes what it has is trusted for.
    free_on_box(&ssh, FULL);
    let it = files(&w, &project, &lead, "Footer jumps", "");
    assert!(!started(&it) && it["machine_off"].as_str().unwrap_or("").starts_with("box isn't taking work: only 0.1 GB"), "{it}");
    // This Mac ticked too: it goes here; with this Mac full as well, the next waits for either.
    on(json!(["box", ""]));
    a_minute_on(&w);
    assert_eq!(item(&w, &project, "Footer jumps")["machine"], "This Mac");
    here.free(FULL);
    let it = files(&w, &project, &lead, "Sidebar jumps", "");
    let why = it["machine_off"].as_str().unwrap_or("");
    assert!(!started(&it) && why.contains("box isn't taking work") && why.contains("this Mac isn't taking work"), "{it}");
}

#[test]
fn an_item_for_a_repository_here_waits_for_this_macs_disk_though_its_desk_starts_work_elsewhere() {
    let w = World::new();
    let ((dir, _, there, project, _, _), _ssh) = routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    let second = super::desk_other_repo::second_repo(&dir);
    w.hub().desk_lands_set(&project, &json!({ "machines": ["box"], "machine_folders": { "box": there.to_string_lossy() } })).unwrap();
    let here = Here::new(&w, FULL);
    let it = files(&w, &project, &lead, "Login screen", &format!(" | repo: {}", second.to_string_lossy()));
    assert!(!started(&it) && it["machine_off"].as_str().unwrap_or("").starts_with("this Mac isn't taking work"), "{it}");
    here.free(ROOM);
    a_minute_on(&w);
    assert!(started(&item(&w, &project, "Login screen")), "{}", item(&w, &project, "Login screen"));
}
