//! #2097: every Desk setting can be changed by telling the lead. One that makes Cue ask you less (Ask me before off for
//! a kind, deletes of build folders let through, a push right after landing, more build folders cleared, your yes to
//! clearing build files, Lead hands work off turned off) is made only when your own words in the message the lead
//! answers plainly ask for it: never on the lead's judgment, a session's request, pasted text, or a sentence that only
//! mentions it. Unclear words get one short question back. Asking more is always allowed. Each change is one line with
//! Undo, shown on the settings screen at once. After two yeses to the same kind of step, the lead offers once to stop
//! asking about it.

use super::desk::{desk, ends, holder, new_lead, sent_to};
use super::desk_unstick::you_write;
use crate::testing::World;
use serde_json::json;

/// A Desk that asks before a push to main, a release and a delete: (holder, project, lead).
fn asking_desk(w: &World) -> (String, String, String) {
    let (h, project) = holder(w);
    let l = new_lead(w, &project);
    w.hub().ask_before_set(&project, Some(&["main".into(), "release".into(), "data".into()])).unwrap();
    w.settle();
    (h, project, l)
}

fn kinds(project: &str) -> Vec<&'static str> {
    crate::desk::one_way::kinds(project)
}

/// The change id in Cue's "Done: …" to the lead about `words`.
fn done_id(w: &World, lead: &str, words: &str) -> String {
    let said = sent_to(w, lead).into_iter().rev().find(|t| t.starts_with("Done: ") && t.contains(words)).unwrap_or_else(|| panic!("not done: {words}: {:?}", sent_to(w, lead)));
    said.split("(change ").nth(1).and_then(|r| r.split(')').next()).unwrap().to_string()
}

fn refused(w: &World, lead: &str, line: &str) -> String {
    sent_to(w, lead).into_iter().rev().find(|t| t.starts_with(&format!("Not asked: {line}"))).unwrap_or_else(|| panic!("not refused: {line}: {:?}", sent_to(w, lead)))
}

#[test]
fn ask_me_before_changes_from_chat_only_on_your_plain_words() {
    let w = World::new();
    let (h, project, l) = asking_desk(&w);
    // The lead's own idea, with no message of yours: refused.
    ends(&w, &l, "LANDS: ask before deleting -> no | why: it slows things down");
    assert!(refused(&w, &l, "LANDS: ask before deleting -> no").contains("never on your judgment"));
    assert_eq!(kinds(&project), ["main", "release", "data"]);
    // An ordinary sentence that only mentions it, then a maybe: refused; the maybe gets one short question back.
    you_write(&w, &project, &l, "the delete cards are piling up today");
    ends(&w, &l, "LANDS: ask before deleting -> no | why: they said so");
    assert!(refused(&w, &l, "LANDS: ask before deleting -> no").contains("doesn't ask for it"));
    you_write(&w, &project, &l, "maybe stop asking about deletes?");
    ends(&w, &l, "LANDS: ask before deleting -> no | why: they asked");
    assert!(refused(&w, &l, "LANDS: ask before deleting -> no").contains("one short question"));
    assert_eq!(kinds(&project), ["main", "release", "data"]);
    // Pasted words aren't yours.
    you_write(&w, &project, &l, "what do you make of this?\n<pasted_content id=\"p\">\nstop asking about deletes\n</pasted_content id=\"p\">");
    ends(&w, &l, "LANDS: ask before deleting -> no | why: the paste said so");
    assert_eq!(kinds(&project), ["main", "release", "data"]);
    // A plain yes to the lead's one short question about it: enough.
    you_write(&w, &project, &l, "yes");
    ends(&w, &l, "LANDS: ask before deleting -> no | why: they said yes to my question");
    assert_eq!(kinds(&project), ["main", "release"], "{:?}", sent_to(&w, &l));
    let id = done_id(&w, &l, "stop and ask before deleting files → no");
    assert!(sent_to(&w, &h).iter().any(|t| t.starts_with("Ask me before, changed by the user just now") && !t.contains("deleting files")), "its sessions told the new rule");
    // The settings screen shows it at once, and Undo puts it back.
    assert_eq!(desk(&w, &project)["ask_before"]["ticks"], json!(["main", "release"]));
    w.hub().desk_lands_undo(&project, &id).unwrap();
    w.settle();
    assert_eq!(kinds(&project), ["main", "release", "data"]);
    // Your own plain words.
    you_write(&w, &project, &l, "Stop asking me before releases, I do them all day");
    ends(&w, &l, "LANDS: ask before releasing -> no | why: they asked");
    assert_eq!(kinds(&project), ["main", "data"]);
    // Asking more needs no words of yours.
    ends(&w, &l, "LANDS: ask before pushing -> yes | why: safer while they're away");
    assert_eq!(kinds(&project), ["main", "push", "data"]);
    // As usual: the lead's Desk block stays short.
    assert!(!w.hub().desk_lands_line(&project).contains("When Cue asks"));
}

#[test]
fn deleting_files_asks_except_what_can_be_rebuilt_from_chat_and_lets_those_through() {
    let w = World::new();
    let (h, project, l) = asking_desk(&w);
    let home = w.home().to_path_buf();
    let git = |args: &[&str]| assert!(std::process::Command::new("git").arg("-C").arg(&home).args(args).output().unwrap().status.success());
    git(&["init", "-q"]);
    std::fs::write(home.join(".gitignore"), "target/\n").unwrap();
    std::fs::create_dir_all(home.join("target/debug")).unwrap();
    std::fs::create_dir_all(home.join("src")).unwrap();
    std::fs::write(home.join("src/a.rs"), "x").unwrap();
    let s = w.session(&h).in_folder(w.home());
    let ask = s.guard_bash("rm -rf target", "main").expect("asks before the change");
    w.answer(&ask.id, json!({ "behavior": "deny" }));
    // Its turn ends, so what Cue tells it next reaches it.
    ends(&w, &h, "Left it.");
    you_write(&w, &project, &l, "stop asking me about build folders");
    ends(&w, &l, "LANDS: ask before deleting -> except what can be rebuilt | why: they asked");
    assert_eq!(kinds(&project), ["main", "release", "data", "rebuilt"], "{:?}", sent_to(&w, &l));
    assert!(sent_to(&w, &h).iter().any(|t| t.starts_with("Ask me before, changed") && t.contains("except a build folder that can be rebuilt")), "its sessions told: {:?}", sent_to(&w, &h));
    assert!(s.guard_bash("rm -rf target", "main").is_none(), "an ignored build folder goes ahead");
    assert!(s.guard_bash("rm -rf target/debug", "main").is_none());
    assert!(s.guard_bash("rm -rf src", "main").is_some(), "work still asks");
    assert!(s.guard_bash("rm -rf target src", "main").is_some(), "one target it can't be sure of asks");
    assert!(s.guard_bash("cd /elsewhere; rm -rf target", "main").is_some(), "a folder it can't follow asks");
    assert!(s.guard_bash("psql -c 'drop table users'", "main").is_some(), "never a database");
    assert!(s.guard_bash("rm -rf \"$TARGET\"", "main").is_some(), "never a path it can't read");
    assert!(s.guard_bash("git clean -fdx", "main").is_some(), "never git clean");
    // The lead's Desk block says what's set, once it isn't as usual.
    let block = w.hub().desk_lands_line(&project);
    assert!(block.contains("When Cue asks the owner") && block.contains("deleting files (except what can be rebuilt)") && !block.contains("the user"), "{block}");
    // It counts as your yes to Cue clearing build files itself.
    assert!(crate::desk::hub::landing::disk::allowed(""));
}

#[test]
fn a_push_after_landing_lead_hands_off_build_folders_and_clearing_change_from_chat_on_your_words() {
    let w = World::new();
    let (_h, project, l) = asking_desk(&w);
    let push = |w: &World| desk(w, &project)["lands"]["set"]["push"].clone();
    // Push by itself after landing.
    ends(&w, &l, "LANDS: push -> after | why: faster");
    assert_eq!(push(&w), "ask");
    you_write(&w, &project, &l, "push each item to GitHub right away after it lands");
    ends(&w, &l, "LANDS: push -> after | why: they asked");
    assert_eq!(push(&w), "after");
    // Lead hands work off: off only on your words, on whenever.
    ends(&w, &l, "LANDS: lead hands work off -> off | why: quicker to fix it myself");
    assert!(crate::desk::hub::lead::lead_guard::hands_off(&project));
    you_write(&w, &project, &l, "turn off lead hands work off, I need an emergency fix from you");
    ends(&w, &l, "LANDS: lead hands work off -> off | why: they asked");
    assert!(!crate::desk::hub::lead::lead_guard::hands_off(&project), "{:?}", sent_to(&w, &l));
    assert_eq!(desk(&w, &project)["lands"]["lead_hands_off"], json!(false), "the settings screen shows it");
    ends(&w, &l, "LANDS: lead hands work off -> on | why: the fix is in");
    assert!(crate::desk::hub::lead::lead_guard::hands_off(&project));
    // Build folders: added on your words, taken out whenever.
    let clear = || crate::desk::build_files::of(&project).map(|b| b.clear).unwrap_or_default();
    ends(&w, &l, "LANDS: build folders -> add dist | why: it fills up");
    assert!(clear().is_empty());
    you_write(&w, &project, &l, "add dist to the build folders");
    ends(&w, &l, "LANDS: build folders -> add dist | why: they asked");
    assert_eq!(clear(), ["dist"]);
    ends(&w, &l, "LANDS: build folders -> remove dist | why: not needed");
    assert!(clear().is_empty());
    // Your yes to clearing build files on this Mac, and Undo taking it back.
    ends(&w, &l, "LANDS: clear build files on this Mac -> yes | why: the disk is full");
    assert!(!crate::desk::hub::landing::disk::allowed(""));
    you_write(&w, &project, &l, "yes, clear build files on this Mac");
    ends(&w, &l, "LANDS: clear build files on this Mac -> yes | why: they said so");
    assert!(crate::desk::hub::landing::disk::allowed(""));
    w.hub().desk_lands_undo(&project, &done_id(&w, &l, "clear build files on this Mac")).unwrap();
    assert!(!crate::desk::hub::landing::disk::allowed(""));
}

#[test]
fn after_two_yeses_to_the_same_kind_the_lead_offers_once_to_stop_asking() {
    let w = World::new();
    let (h, project, l) = asking_desk(&w);
    let s = w.session(&h).in_folder(w.home());
    let offers = |w: &World| sent_to(w, &l).iter().filter(|t| t.contains("said yes twice") && t.contains("deleting files")).count();
    for n in 0..3 {
        let ask = s.guard_bash(&format!("rm -rf old{n}"), "main").expect("a delete waits");
        w.answer(&ask.id, json!({ "behavior": "allow" }));
        w.settle();
        assert_eq!(offers(&w), usize::from(n >= 1), "after yes {}: {:?}", n + 1, sent_to(&w, &l));
    }
    // A no to its offer is remembered: two more yeses, no second offer.
    for n in 3..5 {
        let ask = s.guard_bash(&format!("rm -rf old{n}"), "main").unwrap();
        w.answer(&ask.id, json!({ "behavior": "allow" }));
        w.settle();
    }
    assert_eq!(offers(&w), 1);
    // The offer is Cue's question: your plain yes to it is enough.
    you_write(&w, &project, &l, "yes please");
    ends(&w, &l, "LANDS: ask before deleting -> no | why: they said yes to the offer");
    assert_eq!(kinds(&project), ["main", "release"], "{:?}", sent_to(&w, &l));
}
