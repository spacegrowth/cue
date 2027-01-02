//! An item's work lands from the commit its session named last (#2206). Cue reads a turn from the session's log, and for
//! a session on another machine that log here is a copy, which can fall behind: each later reply was then read together
//! with an old one, whose DONE named the commit from before a clash was settled. Cue took that commit each time, and
//! asked its session again and again for the one it had just named.

use super::desk::desk;
use super::desk_commit::{item, log, tick};
use super::desk_remote::{done_there, works_there};
use super::team::git;
use crate::hosted::HostedEvent;
use crate::testing::{FakeSsh, World};
use std::path::{Path, PathBuf};

/// `desk_remote::routed_there`, the holder's log read from its copy here, where Cue keeps another machine's: (repo, clone
/// there, project, id, holder), and the machine.
fn routed_there(w: &World) -> ((PathBuf, PathBuf, String, String, String), FakeSsh) {
    let ((dir, _, there, project, id, h), ssh) = super::desk_remote::routed_there(w);
    let copy = w.home().join(format!("machines/box/{h}.jsonl")).to_string_lossy().to_string();
    w.hub().write(|st| st.sessions.get_mut(&h).unwrap().origin.transcript_path = copy);
    // A log opens with lines of Claude Code's own.
    log(w, &h).last_prompt("hello").prompt("hello").final_reply("Hi.").turn_end();
    assert!(!w.hub().turn_key(&h).is_empty(), "its turn is known by its log's copy here");
    ((dir, there, project, id, h), ssh)
}

/// Session `sid` is sent `prompt` and its turn ends on `reply`. `logged`: its log here has them (false: the copy of it
/// here has stopped growing).
fn turn(w: &World, sid: &str, prompt: &str, reply: &str, logged: bool) {
    w.advance(1000);
    if logged {
        log(w, sid).prompt(prompt).final_reply(reply).turn_end();
    }
    w.hosted_says(sid, HostedEvent::Taken { text: prompt.into() });
    super::desk_commit::ends(w, sid, reply);
    w.advance(1000);
}

/// What `sid` was told with `words` in it.
fn told(w: &World, sid: &str, words: &str) -> Vec<String> {
    w.hosted.sent().into_iter().filter(|(s, t)| s == sid && t.contains(words)).map(|(_, t)| t).collect()
}

/// Main here moved on in a.txt, as `text`.
fn main_moves(dir: &Path, text: &str) {
    std::fs::write(dir.join("a.txt"), text).unwrap();
    git(dir, &["add", "a.txt"]);
    git(dir, &["commit", "-q", "-m", "here meanwhile"]);
}

/// Its holder settles the clash there, keeping its own side.
fn settles(there: &Path) {
    git(there, &["merge", "-q", "-X", "ours", "-m", "settled", "refs/cue/landed/main"]);
}

fn minutes(w: &World, n: usize) {
    for _ in 0..n {
        w.advance(61_000);
        tick(w);
    }
}

fn landed(w: &World, project: &str, dir: &Path, id: &str) {
    let it = item(w, project, "Header jumps");
    assert_eq!(it["state"].as_str(), Some("to_check"), "{it}");
    assert_eq!(git(dir, &["log", "-1", "--format=%s"]).trim(), format!("Header jumps (#{id})"));
}

/// As on #2195: its first DONE clashes, its log here stops growing, and the DONE after the clash names the merge. And
/// once more: a second clash, settled and said the same way, Cue restarted in between.
#[test]
fn a_done_after_each_clash_lands_the_commit_it_names_though_its_log_here_fell_behind() {
    let mut w = World::new();
    let ((dir, there, project, id, h), _ssh) = routed_there(&w);
    main_moves(&dir, "here\n");
    works_there(&there, &id, "a.txt", "there\n", "first go");
    turn(&w, &h, "Fix it", &done_there(&there, &id), true);
    assert_eq!(told(&w, &h, "clashes").len(), 1, "sent back to settle it");
    settles(&there);
    main_moves(&dir, "here again\n");
    turn(&w, &h, "Settle the clash", &done_there(&there, &id), false);
    assert_eq!(told(&w, &h, "clashes").len(), 2, "the newest commit was fetched, and clashes with what landed since: {}", item(&w, &project, "Header jumps"));
    w.hosted.under_host(&h);
    w.relaunch();
    settles(&there);
    turn(&w, &h, "Settle it again", &done_there(&there, &id), false);
    landed(&w, &project, &dir, &id);
    assert!(told(&w, &h, "waits for its branch").is_empty(), "never asked for a commit it had named: {:?}", told(&w, &h, "waits for its branch"));
}

/// Sent back, it answers with no DONE: the one it said before, read again, doesn't finish the item.
#[test]
fn an_old_done_read_again_with_a_new_reply_finishes_nothing() {
    let w = World::new();
    let ((dir, there, project, id, h), _ssh) = routed_there(&w);
    main_moves(&dir, "here\n");
    works_there(&there, &id, "a.txt", "there\n", "first go");
    turn(&w, &h, "Fix it", &done_there(&there, &id), true);
    turn(&w, &h, "Settle the clash", "Both sides changed the same line. I'm merging them next.", false);
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"].as_str(), Some("working"), "{it}");
    assert_eq!(told(&w, &h, "clashes").len(), 1, "told of the clash once: {:#?}", told(&w, &h, ""));
    settles(&there);
    turn(&w, &h, "Go on", &done_there(&there, &id), false);
    landed(&w, &project, &dir, &id);
}

/// A turn that goes on with no new prompt (a test run of its own ended) says DONE again with a newer commit.
#[test]
fn of_two_dones_in_one_turn_the_last_one_names_the_commit() {
    let w = World::new();
    let ((dir, there, project, id, h), _ssh) = routed_there(&w);
    works_there(&there, &id, "a.txt", "a\n", "first go");
    let first = done_there(&there, &id);
    works_there(&there, &id, "b.txt", "b\n", "second go");
    log(&w, &h).prompt("Fix it").assistant(&first);
    turn(&w, &h, "<task-notification>done</task-notification>", &done_there(&there, &id), true);
    landed(&w, &project, &dir, &id);
    assert_eq!(git(&dir, &["show", "--name-only", "--format=", "HEAD"]).trim(), "a.txt\nb.txt");
    assert!(told(&w, &h, "waits for its branch").is_empty());
}

/// A DONE naming a commit that isn't its branch's last: asked for the right one once, however long it waits, however
/// often it says the same, and across a restart. The right one lands.
#[test]
fn its_session_is_asked_once_for_a_commit_its_branch_isnt_at() {
    let mut w = World::new();
    let ((dir, there, project, id, h), _ssh) = routed_there(&w);
    works_there(&there, &id, "a.txt", "a\n", "first go");
    let old = done_there(&there, &id);
    works_there(&there, &id, "b.txt", "b\n", "second go");
    turn(&w, &h, "Fix it", &old, true);
    minutes(&w, 5);
    turn(&w, &h, "Is it done?", &old, true);
    minutes(&w, 5);
    w.hosted.under_host(&h);
    w.relaunch();
    minutes(&w, 5);
    assert_eq!(told(&w, &h, "waits for its branch").len(), 1, "{:?}", told(&w, &h, "waits for its branch"));
    turn(&w, &h, "Name the last commit", &done_there(&there, &id), true);
    landed(&w, &project, &dir, &id);
}

/// The lead's LAND on work on another machine: its branch's last commit there, read then, lands. A commit in its why
/// is only words. Both for an item whose session stopped with no DONE, and for one waiting on an old commit.
#[test]
fn the_leads_land_takes_the_last_commit_there_never_one_in_its_why() {
    for waiting in [false, true] {
        let w = World::new();
        let ((dir, there, project, id, h), _ssh) = routed_there(&w);
        works_there(&there, &id, "a.txt", "a\n", "first go");
        let (old, said) = (git(&there, &["rev-parse", &format!("desk/{id}")]).trim().to_string(), done_there(&there, &id));
        works_there(&there, &id, "b.txt", "b\n", "second go");
        turn(&w, &h, "Fix it", if waiting { &said } else { "It's finished and committed." }, true);
        let lead = desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
        super::desk_commit::ends(&w, &lead, &format!("LAND: #{id} | why: its work is commit {old} on desk/{id}"));
        w.advance(1000);
        w.settle();
        landed(&w, &project, &dir, &id);
        assert_eq!(git(&dir, &["show", "--name-only", "--format=", "HEAD"]).trim(), "a.txt\nb.txt", "waiting: {waiting}");
    }
}

/// On this Mac the same: an old DONE read again with a new reply doesn't finish an item sent back.
#[test]
fn on_this_mac_an_old_done_read_again_doesnt_finish_an_item_sent_back() {
    let w = World::new();
    let (_, project, id, h) = super::desk_commit::routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let copy = item(&w, &project, "Header jumps")["tree"]["path"].as_str().unwrap().to_string();
    std::fs::write(Path::new(&copy).join("a.txt"), "a\n").unwrap();
    turn(&w, &h, "Fix it", &format!("Fixed.\nDONE: #{id}"), true);
    assert_eq!(item(&w, &project, "Header jumps")["state"].as_str(), Some("to_check"));
    w.hub().desk_item_act(&id, "send_back", "It still jumps").unwrap();
    w.settle();
    turn(&w, &h, "It still jumps", "I see it too. Looking at why.", false);
    assert_eq!(item(&w, &project, "Header jumps")["state"].as_str(), Some("working"));
    std::fs::write(Path::new(&copy).join("a.txt"), "b\n").unwrap();
    turn(&w, &h, "Go on", &format!("Fixed now.\nDONE: #{id}"), false);
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"].as_str(), Some("to_check"), "the same words said anew count: {it} {:#?}", told(&w, &h, ""));
}
