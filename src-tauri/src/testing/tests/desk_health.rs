//! A machine that can't take work is skipped, and the Desk says why (#1398, desk/hub/landing/health.rs): one whose
//! disk is nearly full, that doesn't answer, or whose last new session failed to start gets no new session; its Desk
//! and lead are told once when it goes off and once when it's back, and it comes back by itself once it answers with
//! room. Nothing is ever deleted to make room.

use super::desk_commit::{ends, item};
use super::desk_remote::routed_there;
use crate::desk::hub::landing::health;
use crate::testing::World;

/// Box as a machine whose free space (KB) is what its home's `free` file says: its `df` reads it, first on the PATH
/// its login shell sets (named in the environment file Cue keeps there too); everything else runs as before.
/// Its `df` and login shell are links to the one program the stand-ins share (fake_claude::runner), each running the
/// `steps` beside it: a new program in each test's home is one macOS checks first, one at a time, and with the tests'
/// programs side by side that wait ran Cue's 20-second ask of box out (#1689: "it didn't answer (it took too long)").
pub(super) fn set_disk() -> String {
    let runner = crate::machines::shq(&crate::testing::fake_claude::runner().to_string_lossy());
    format!(
        r#"mkdir -p "$FAKE_HOME/bin" "$FAKE_HOME/shell" "$FAKE_HOME/.cue"
printf 'echo "Filesystem 1024-blocks Used Available Capacity Mounted on"\necho "/dev/disk1 480000000 1 $(cat %s/free) 1%%%% /"\n' "$FAKE_HOME" > "$FAKE_HOME/bin/steps"
printf 'PATH="%s/bin:$PATH"; export PATH\nshift\nexec /bin/sh -c "$1"\n' "$FAKE_HOME" > "$FAKE_HOME/shell/steps"
ln -sf {runner} "$FAKE_HOME/bin/df"
ln -sf {runner} "$FAKE_HOME/shell/login-shell"
grep -q login-shell "$FAKE_HOME/.cue/env.sh" 2>/dev/null || echo "SHELL=\"$FAKE_HOME/shell/login-shell\"; export SHELL" >> "$FAKE_HOME/.cue/env.sh"
HOME="$FAKE_HOME" SHELL="$FAKE_HOME/shell/login-shell" exec /bin/sh -c "$1""#
    )
}

/// Box's free space, as its `df` says it (`set_disk`).
pub(super) fn free_on_box(ssh: &crate::testing::FakeSsh, kb: u64) {
    std::fs::create_dir_all(ssh.home("box")).unwrap();
    std::fs::write(ssh.home("box").join("free"), kb.to_string()).unwrap();
}

/// What Desk `project` and its lead `lead` were told about machines taking work or not, in order: the lead's messages
/// that said it, then the rows of the Desk's feed not sent yet (each said once whichever way).
fn health_rows(w: &World, project: &str, lead: &str) -> Vec<String> {
    // The machine's own rows, not an item's "won't start on box" (#1021) that gives the same reason.
    let says = |t: &str| (t.contains("isn't taking work") || t.contains("is taking work again")) && !t.contains("won't start on");
    let sent: Vec<String> = w.hosted.sent().into_iter().filter(|(s, t)| s == lead && says(t)).map(|(_, t)| t).collect();
    let rows: Vec<String> = w.hub().read(|st| st.desk.feed.get(project).map(|f| f.rows.iter().filter(|r| r.key.starts_with("health:")).map(|r| r.words.clone()).collect()).unwrap_or_default());
    let mut out: Vec<String> = Vec::new();
    for t in &sent {
        // One message may carry several rows.
        out.extend(t.lines().filter(|l| says(l)).map(str::to_string));
    }
    out.extend(rows.into_iter().filter(|r| !sent.iter().any(|t| t.contains(r.as_str()))));
    out
}

#[test]
fn a_machine_with_a_nearly_full_disk_gets_no_new_session_says_why_once_and_comes_back_by_itself() {
    let w = World::new();
    let ((_, _, there, project, _, _), ssh) = routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    // New items start on box only, and box's disk is nearly full.
    free_on_box(&ssh, 100 * 1024);
    ssh.host("box", &set_disk());
    w.hub().desk_lands_set(&project, &serde_json::json!({ "machines": ["box"], "machine_folders": { "box": there.to_string_lossy() } })).unwrap();
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> new | why: next");
    w.advance(1000);
    let it = item(&w, &project, "Footer jumps");
    assert!(it["holder"].is_null(), "no session on a full machine: {it}");
    let off = it["machine_off"].as_str().unwrap_or("");
    assert!(off.starts_with("box isn't taking work: only 0.1 GB free"), "its row says why: {it}");
    let rows = health_rows(&w, &project, &lead);
    assert_eq!(rows.len(), 1, "told once: {rows:?}");
    assert!(rows[0].contains("box isn't taking work") && rows[0].contains("takes work again by itself"), "{rows:?}");
    // One message in your Inbox, from Cue, for the machine (#1855): its lead is told so, and not to send its own.
    assert!(rows[0].contains(crate::desk::hub::landing::machine_inbox::LEAD_WORDS), "{rows:?}");
    let machine_msgs = || w.hub().inbox_list().into_iter().filter(|m| m.id.starts_with(crate::db::MACHINE_MSG)).collect::<Vec<_>>();
    let got = machine_msgs();
    assert_eq!(got.iter().map(|m| (m.id.as_str(), m.title.as_str(), m.done_ms.is_none())).collect::<Vec<_>>(), [("cue:machine:box", "box is nearly out of disk space", true)]);
    // A second item, and Cue asking box again while it's still full: nothing said again.
    ends(&w, &lead, "ITEM: bug | Menu jumps | done when: it stays put\nROUTE: #new -> new | why: next");
    w.advance(61_000);
    w.hub().desk_finish_tick();
    w.advance(1000);
    assert!(item(&w, &project, "Menu jumps")["holder"].is_null());
    assert_eq!(health_rows(&w, &project, &lead).len(), 1, "still told once: {:?}", health_rows(&w, &project, &lead));
    assert_eq!(machine_msgs().iter().map(|m| (m.at_ms, m.done_ms)).collect::<Vec<_>>(), [(got[0].at_ms, None)], "still the one message, not again");
    // Room again on box: asked again a minute on, it's back, said once, and the waiting items start there by themselves.
    free_on_box(&ssh, 50 * 1024 * 1024);
    w.advance(61_000);
    w.hub().desk_finish_tick();
    w.advance(1000);
    w.hub().desk_finish_tick();
    w.advance(1000);
    let rows = health_rows(&w, &project, &lead);
    assert_eq!(rows.len(), 2, "back, said once: {rows:?}");
    assert!(rows[1].contains("box is taking work again") && rows[1].contains("Cue archives its message"), "{rows:?}");
    let gone = machine_msgs();
    assert!(gone.len() == 1 && gone[0].done_ms.is_some() && gone[0].read_ms.is_some(), "archived by Cue once it has room: {gone:?}");
    assert!(w.hub().read(|st| health::off(st, "box").is_none()));
    let it = item(&w, &project, "Footer jumps");
    assert_eq!(it["machine"].as_str(), Some("box"), "started there by itself: {it}");
    assert!(it["machine_off"].is_null(), "{it}");
}

#[test]
fn a_machine_that_doesnt_answer_is_skipped_for_the_next_one_allowed_and_the_lead_hears_why() {
    let w = World::new();
    let ((_, _, there, project, _, _), ssh) = routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    // New items spread over box, then this Mac; box doesn't answer.
    w.hub().desk_lands_set(&project, &serde_json::json!({ "machines": ["box", ""], "machine_folders": { "box": there.to_string_lossy() } })).unwrap();
    ssh.unplug("box");
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> new | why: next");
    w.advance(1000);
    let it = item(&w, &project, "Footer jumps");
    assert!(it["holder"]["sid"].as_str().is_some(), "started: {it}");
    assert_eq!(it["machine"].as_str(), Some("This Mac"), "on this Mac, the next place allowed: {it}");
    let rows = health_rows(&w, &project, &lead);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].starts_with("box isn't taking work: it didn't answer"), "{rows:?}");
    // The item's own note says where it went instead, with the same reason.
    let id = it["id"].as_str().unwrap();
    let note = w.hub().read(|st| st.desk.item(id).and_then(|i| i.fed.get("machine").cloned())).unwrap_or_default();
    assert!(note.contains("box isn't taking work"), "{note}");
}

#[test]
fn a_failed_start_takes_a_machine_off_until_a_start_there_works_each_said_once() {
    let w = World::new();
    let ((_, _, there, project, _, _), _ssh) = routed_there(&w);
    // The Desk sends new items to box, so it's told about box.
    w.hub().desk_lands_set(&project, &serde_json::json!({ "machines": ["box"], "machine_folders": { "box": there.to_string_lossy() } })).unwrap();
    let said = |f: &dyn Fn(&mut crate::hub::Store) -> bool| w.hub().write(|st| f(st));
    assert!(said(&|st| health::started(st, "box", Some("ssh: connection reset"), 1)), "said when it goes off");
    assert!(!said(&|st| health::started(st, "box", Some("ssh: timed out"), 2)), "not again while it stays off");
    let o = w.hub().read(|st| health::off(st, "box").cloned()).unwrap();
    assert_eq!((o.kind, o.since), (health::START, 1));
    assert!(o.why.contains("timed out"), "its latest words: {o:?}");
    assert!(w.hub().read(|st| !crate::desk::hub::landing::remote_item::has_room(st, &project, "box")), "no room on it");
    assert!(said(&|st| health::started(st, "box", None, 3)), "said when it's back");
    assert!(!said(&|st| health::started(st, "box", None, 4)));
    // This Mac is never taken off for a start or an answer; a full disk there is said like any machine's.
    assert!(!said(&|st| health::started(st, "", Some("no"), 5)));
    assert!(!said(&|st| health::no_answer(st, "", "no", 5)));
    assert_eq!(health::disk_why(20 * 1024 * 1024, health::DISK_LIMIT_GB), None);
    assert!(health::disk_why(512 * 1024, health::DISK_LIMIT_GB).is_some_and(|w| w.starts_with("only 0.5 GB free")));
    // Asking a machine what it has never deletes anything there.
    let ask = crate::desk::hub::landing::fit::ask_script(Some("~/code/app"), &["cargo".into()]);
    assert!(!ask.contains("rm ") && !ask.contains("clean"), "{ask}");
}

#[test]
fn a_machine_without_pi_is_skipped_only_for_pi_items_and_still_takes_claude_ones() {
    use crate::hosted::Agent;
    let w = World::new();
    let ((_, _, there, project, _, _), _ssh) = routed_there(&w);
    let lead = w.hub().desk_lead_sid(&project).unwrap();
    // New items start on box; Pi isn't installed there.
    let on = |machines: serde_json::Value| w.hub().desk_lands_set(&project, &serde_json::json!({ "machines": machines, "machine_folders": { "box": there.to_string_lossy() } })).unwrap();
    on(serde_json::json!(["box"]));
    w.hosted.not_on(Agent::Pi, "box", "zsh: command not found: pi");
    ends(&w, &lead, "ITEM: bug | Footer jumps | done when: it stays put\nROUTE: #new -> new | agent: pi | why: next");
    w.advance(1000);
    // The Pi item didn't start there and waits, its row saying why; box itself still takes work.
    let it = item(&w, &project, "Footer jumps");
    assert!(it["holder"].is_null(), "no Pi session on box: {it}");
    assert!(it["machine_off"].as_str().unwrap_or("").starts_with("Pi isn't installed on box"), "{it}");
    assert!(w.hub().read(|st| health::off(st, "box").is_none()), "a missing Pi doesn't take box off");
    assert!(health_rows(&w, &project, &lead).is_empty(), "{:?}", health_rows(&w, &project, &lead));
    // The lead hears why, and how to put Pi there.
    let told: Vec<String> = w.hosted.sent().into_iter().filter(|(s, _)| *s == lead).map(|(_, t)| t).collect();
    let feed: Vec<String> = w.hub().read(|st| st.desk.feed.get(&project).map(|f| f.rows.iter().map(|r| r.words.clone()).collect()).unwrap_or_default());
    let said = told.iter().chain(feed.iter()).find(|t| t.contains("Pi isn't installed on box")).cloned().unwrap_or_default();
    assert!(said.contains("Machines window") && said.contains("Install Pi"), "says how to install it: told {told:?}, feed {feed:?}");
    // A Claude item still starts on box.
    ends(&w, &lead, "ITEM: bug | Menu jumps | done when: it stays put\nROUTE: #new -> new | why: next");
    w.advance(1000);
    let it = item(&w, &project, "Menu jumps");
    assert!(it["holder"]["sid"].as_str().is_some(), "the Claude item started: {it}");
    assert_eq!(it["machine"].as_str(), Some("box"), "{it}");
    // This Mac allowed too: the waiting Pi item starts here by itself, not on box.
    on(serde_json::json!(["box", ""]));
    w.hub().desk_finish_tick();
    w.advance(1000);
    let it = item(&w, &project, "Footer jumps");
    assert!(it["holder"]["sid"].as_str().is_some(), "the Pi item started: {it}");
    assert_eq!(it["machine"].as_str(), Some("This Mac"), "{it}");
    let pi = w.hosted.launched().into_iter().rfind(|l| l.agent == Agent::Pi).unwrap();
    assert_eq!(pi.machine, "");
    // Machines finds Pi on box: Pi items go there again.
    w.hub().write(|st| crate::desk::hub::landing::no_pi::seen(st, "box", Agent::Pi, true, 0));
    assert!(w.hub().read(|st| !crate::desk::hub::landing::no_pi::lacks(st, Agent::Pi, "box", 0)));
}
