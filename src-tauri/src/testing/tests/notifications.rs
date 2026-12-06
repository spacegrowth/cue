//! Notifications (stability plan §4, Notifications), on the World's Notification Center (`FakeNotes`): the Mac
//! notifies you only when a session waits on a permission prompt (#1436); a finished turn, a reply, a question, a
//! heads-up or a loop's news posts nothing. A permission's notification is posted once and taken back once its
//! card goes, however it goes, and never while you're reading its chat.

use crate::testing::World;
use serde_json::json;

/// Sessions quieted (notify::quiet) for as long as this lives; none after.
struct Quiet;

impl Quiet {
    fn sessions(ids: &[&str]) -> Self {
        crate::notify::quiet(ids.iter().map(|s| s.to_string()).collect());
        Quiet
    }
}

impl Drop for Quiet {
    fn drop(&mut self) {
        crate::notify::quiet(Vec::new());
    }
}

fn count(ids: &[String], id: &str) -> usize {
    ids.iter().filter(|n| *n == id).count()
}

/// Only a permission prompt notifies (#1436): one through Cue's hook, and one in a session's own terminal. A
/// finished turn, a reply after your message, a question, a usage limit and a loop's news post nothing.
#[test]
fn the_mac_notifies_only_a_session_waiting_on_a_permission_prompt() {
    let w = World::new();
    w.session("done").prompt("fix it").stop("Fixed.");
    let turn = w.snapshot().card("done")["id"].as_str().unwrap().to_string();
    w.reply(&turn, "now the tests");
    w.session("done").stop("Tests pass.");
    w.session("q").prompt("plan it").ask_question("Which database?", &["Postgres", "SQLite"]);
    w.session("lim").prompt("go").failed("rate_limit", "You've hit your session limit · resets 4:10am (America/Los_Angeles)");
    assert!(w.notes.shown().is_empty(), "nothing but a permission prompt: {:?}", w.notes.shown());
    let ask = w.session("p").prompt("clean").ask_bash("rm -rf build");
    w.session("t").prompt("fetch").terminal_ask("Claude needs your permission to use Bash");
    let terminal = w.snapshot().card("t")["id"].as_str().unwrap().to_string();
    assert_eq!(w.notes.shown(), [ask.id.clone(), terminal], "each permission prompt, once");
}

/// The Desk's moves (an item started, sent back to its session) post nothing on the Mac (#1436): they're on the Desk.
#[test]
fn a_desk_move_posts_no_notification() {
    use super::desk_commit::{ends, routed_with};
    let w = World::new();
    let (_, project, id, _) = routed_with(&w, |w, _, _| w.hub().desk_hold_copies(&super::desk_unstick::top(w), &[1, 2, 3]), |_, _, _| {});
    let lead = super::desk::desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    ends(&w, &lead, &format!("START: #{id} | why: it's needed now"));
    w.advance(2000);
    w.settle();
    ends(&w, &lead, &format!("ROUTE: #{id} -> cue-teams | why: the header still jumps"));
    w.advance(2000);
    w.settle();
    assert_eq!(w.hub().desk_moves_page(&project, None, 10).len(), 2, "both moves made");
    assert!(w.notes.shown().is_empty(), "{:?}", w.notes.shown());
}

/// A permission's card: posted once, taken back once you answer, and never again by the draws after.
#[test]
fn a_cards_notification_is_posted_once_and_taken_back_once() {
    let w = World::new();
    let ask = w.session("a").prompt("fix it").ask_bash("make");
    assert_eq!(count(&w.notes.shown(), &ask.id), 1);
    w.answer(&ask.id, json!({"behavior": "allow"}));
    w.session("b").prompt("more").stop("More done.");
    w.session("b").prompt("again");
    assert_eq!(count(&w.notes.taken_back(), &ask.id), 1, "taken back once, the draws after notwithstanding");
}

/// However a card goes, its notification goes with it: answered in its own terminal, or its session ended.
#[test]
fn a_card_answered_elsewhere_or_whose_session_ended_is_taken_back() {
    let w = World::new();
    let ask = w.session("t").prompt("clean").ask_permission("Bash", json!({"command": "rm -rf build"}));
    ask.resolved_elsewhere(&w, "terminal", "allow");
    let gone = w.session("e").prompt("go").ask_bash("ls");
    w.session("e").ended();
    let back = w.notes.taken_back();
    assert_eq!((count(&back, &ask.id), count(&back, &gone.id)), (1, 1), "{back:?}");
}

/// A session something else reads its answers out for: what needs you (a permission) still notifies; a turn you
/// asked to be told about ("Tell me") does too, quiet or not.
#[test]
fn a_quieted_sessions_permission_still_notifies() {
    let w = World::new();
    let _quiet = Quiet::sessions(&["v"]);
    w.session("v").prompt("read it to me").stop("Here it is.");
    let turn = w.snapshot().card("v")["id"].as_str().unwrap().to_string();
    let ask = w.session("v").prompt("now delete").ask_permission("Bash", json!({"command": "rm -rf tmp"}));
    let shown = w.notes.shown();
    assert_eq!((count(&shown, &turn), count(&shown, &ask.id)), (0, 1), "{shown:?}");
}

/// The chats open in Cue's window for as long as this lives (#799); none, and Cue not in front, after. One at a
/// time: the window's chats and whether it's in front are Cue's, not a World's.
struct Chats(#[allow(dead_code)] std::sync::MutexGuard<'static, ()>);

impl Chats {
    fn open(w: &World, chats: &[(&str, bool)], front: bool) -> Self {
        static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let guard = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let seen = crate::notify::open_chats("main", chats.iter().map(|(s, e)| (s.to_string(), *e)).collect(), Some(front));
        w.hub().chats_seen(&seen);
        Chats(guard)
    }
}

impl Drop for Chats {
    fn drop(&mut self) {
        crate::notify::open_chats("main", Vec::new(), Some(false));
    }
}

/// A permission you're reading as it comes (its chat open at its newest, Cue in front): never notified; another
/// session's still is.
#[test]
fn a_permission_seen_before_its_notification_is_never_notified() {
    let w = World::new();
    let _open = Chats::open(&w, &[("seen-799", true)], true);
    let seen = w.session("seen-799").prompt("fix it").ask_bash("make");
    let other = w.session("else-799").prompt("go").ask_bash("ls");
    let shown = w.notes.shown();
    assert_eq!((count(&shown, &seen.id), count(&shown, &other.id)), (0, 1), "{shown:?}");
}

/// A chat opened after its permission was notified: that notification, waiting out its minute or up already, is
/// taken back; another session's stays.
#[test]
fn opening_a_chat_takes_back_its_notifications() {
    let w = World::new();
    let ask = w.session("late-799").prompt("fix it").ask_bash("make");
    let other = w.session("other-799").prompt("go").ask_bash("ls");
    assert_eq!(count(&w.notes.shown(), &ask.id), 1);
    let _open = Chats::open(&w, &[("late-799", false)], true);
    assert_eq!(count(&w.notes.taken_back(), &ask.id), 0, "open but scrolled up: not read yet");
    let seen = crate::notify::open_chats("main", vec![("late-799".into(), true)], None);
    w.hub().chats_seen(&seen);
    let back = w.notes.taken_back();
    assert_eq!((count(&back, &ask.id), count(&back, &other.id)), (1, 0), "{back:?}");
}

/// Not seen, so notified: its chat open but scrolled up, or open at its newest with Cue behind another app.
#[test]
fn a_permission_not_seen_is_still_notified() {
    let w = World::new();
    let open = Chats::open(&w, &[("up-799", false)], true);
    let up = w.session("up-799").prompt("fix it").ask_bash("make");
    drop(open);
    let _open = Chats::open(&w, &[("behind-799", true)], false);
    let behind = w.session("behind-799").prompt("fix it").ask_bash("make");
    let shown = w.notes.shown();
    assert_eq!((count(&shown, &up.id), count(&shown, &behind.id)), (1, 1), "{shown:?}");
}
