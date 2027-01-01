//! Where a Desk's project is: a repository with no remote, one with no commit yet, a folder that isn't one or becomes
//! one midway, a folder inside one, a main line called master; and where its items work: a copy each (every other
//! file here), the shared folder with Cue committing or with you, a branch in the project's own folder.

use super::super::team::git;
use super::day::{away, clash, evening, lands, lead_asks_you, low_disk, question, sent_back_then_right, setting_midday, whole_day};
use super::rig::{Day, Road, Setup, CHECK, DEPLOY};
use serde_json::{json, Value};
use std::path::Path;

/// Settings where Cue checks each item and deploys it.
fn checked_and_deployed() -> Value {
    json!({ "check": "command", "check_steps": [CHECK], "after": "command", "after_steps": [DEPLOY] })
}

#[test]
fn no_remote_and_sending_to_github_right_away() {
    // Set to send each item to GitHub at once, with nowhere to send it: it lands all the same.
    whole_day(Setup { lands: json!({ "push": "after" }), ..Setup::alone("No remote") });
}

#[test]
fn a_folder_that_isnt_a_repository() {
    whole_day(Setup { git: false, road: Road::You, ..Setup::alone("Not a repository") });
}

#[test]
fn a_repository_where_you_commit() {
    whole_day(Setup { road: Road::You, lands: json!({ "where": "shared", "how": "owner" }), ..Setup::alone("I commit it") });
}

#[test]
fn everyone_in_the_shared_folder_and_cue_commits() {
    whole_day(Setup { lands: json!({ "where": "shared" }), ..Setup::alone("Shared folder") });
}

#[test]
fn everyone_in_the_shared_folder_with_a_check_and_a_deploy() {
    let mut lands = checked_and_deployed();
    lands["where"] = json!("shared");
    whole_day(Setup { lands, ..Setup::alone("Shared folder, checked") });
}

#[test]
fn a_main_line_called_master() {
    whole_day(Setup { main: "master", lands: checked_and_deployed(), ..Setup::alone("Main is master") });
}

#[test]
fn a_desk_on_a_folder_inside_a_repository() {
    let files = |d: &Path| {
        std::fs::create_dir_all(d.join("app")).unwrap();
        std::fs::write(d.join("app/page.txt"), "top\nmiddle\nend\n").unwrap();
        std::fs::write(d.join("readme.txt"), "all of it\n").unwrap();
    };
    whole_day(Setup { files, inside: "app", shared: "app/page.txt", lands: checked_and_deployed(), ..Setup::alone("A folder inside") });
}

#[test]
fn your_own_changes_not_committed_stay_as_they_are() {
    let files = |d: &Path| {
        std::fs::write(d.join("page.txt"), "top\nmiddle\nend\n").unwrap();
        std::fs::write(d.join("notes.txt"), "old notes\n").unwrap();
    };
    whole_day(Setup { files, yours: &[("notes.txt", "my notes, half written\n"), ("draft.txt", "a new page of mine\n")], ..Setup::alone("Your changes in the folder") });
}

/// You're halfway through the very file an item changes: your words are never written over or committed as the
/// item's (`look`), and the item says which file it waits for unless it landed around them.
#[test]
fn your_own_changes_in_the_file_an_item_changes() {
    let mut d = Day::start(Setup { yours: &[("page.txt", "top\nmiddle\nend, mine\n")], ..Setup::alone("You're in the same file") });
    let id = d.files("Header jumps", None);
    d.writes(&id, "page.txt", "top, fixed\nmiddle\nend\n");
    d.done(&id);
    // Another line of it than yours: main has the item's, the folder has both, yours still not committed.
    lands(&d, &id, "Header jumps");
    d.s.yours = &[("page.txt", "top, fixed\nmiddle\nend, mine\n")];
    d.look("landed around your own change");
    // The same line as yours: it waits, says which file, and lands once yours is out of the way.
    let two = d.files("Footer is cut off", None);
    d.writes(&two, "page.txt", "top, fixed\nmiddle\nend, theirs\n");
    d.done(&two);
    let it = d.it(&two);
    assert!(it["state"] != "to_check" && [&it["finish"]["wait"], &it["finish"]["question"], &it["latest"]].iter().any(|s| s.as_str().is_some_and(|s| s.contains("page.txt"))), "it says which file it waits for: {it}");
    d.look("the same line as yours");
    git(&d.dir, &["checkout", "-q", "--", "page.txt"]);
    d.s.yours = &[];
    d.ticks(6);
    lands(&d, &two, "Footer is cut off");
    d.look("landed once you'd put yours aside");
    evening(&d, &[&id, &two]);
}

/// A Desk made for the wrong folder, moved to the right one by telling the lead: its items are worked on and land
/// there, and the first folder is left as it was.
#[test]
fn a_desk_moved_to_the_right_folder_by_telling_the_lead() {
    let mut d = Day::start(Setup::alone("The wrong folder"));
    let (wrong, right) = (d.dir.clone(), d.w.home().join("work/store"));
    git(d.w.home(), &["clone", "-q", &wrong.to_string_lossy(), &right.to_string_lossy()]);
    for (k, v) in [("user.email", "t@example.com"), ("user.name", "T")] {
        git(&right, &["config", k, v]);
    }
    git(&right, &["remote", "remove", "origin"]);
    d.you_tell_lead("This Desk is for the store", &format!("LANDS: project folder -> {} | why: you asked", right.to_string_lossy()));
    assert_eq!(d.desk()["folder"], right.canonicalize().unwrap().to_string_lossy().as_ref(), "{:?}", d.sent(&d.lead()).last());
    d.dir = right;
    d.look("moved to the right folder");
    let id = d.files("Header jumps", None);
    assert!(d.place(&id).starts_with(d.dir.canonicalize().unwrap()) || d.place(&id).starts_with(&d.dir), "its copy is the store's: {}", d.it(&id));
    d.writes(&id, "page.txt", "top, fixed\nmiddle\nend\n");
    d.done(&id);
    lands(&d, &id, "Header jumps");
    d.look("landed in the store");
    assert_eq!(git(&wrong, &["log", "--format=%s", "main"]).trim(), "start", "the first folder is as it was");
    evening(&d, &[&id]);
}

// ---------- a branch each, in the project's folder

fn on(d: &Day) -> String {
    git(&d.dir, &["branch", "--show-current"]).trim().to_string()
}

/// "A branch": the folder is switched onto each item's branch in turn, one at a time, and back on main in between.
#[test]
fn each_item_on_a_branch_in_the_projects_folder() {
    let mut d = Day::start(Setup { lands: json!({ "where": "branch", "check": "command", "check_steps": [CHECK] }), ..Setup::alone("A branch each") });
    let header = d.files("Header jumps", None);
    d.is(&header, "working", "a new session took it");
    assert_eq!(on(&d), format!("desk/{header}"), "the folder is on its branch");
    let footer = d.files("Footer is cut off", None);
    d.is(&footer, "queued", "the folder holds one branch at a time");
    d.look("the second waits for the folder");
    question(&d, &header);
    d.writes(&header, "page.txt", "BROKEN\n");
    d.done(&header);
    assert_ne!(d.state(&header), "to_check", "its check failed");
    d.look("its check failed");
    d.writes(&header, "page.txt", "top, fixed\nmiddle\nend\n");
    d.done(&header);
    lands(&d, &header, "Header jumps");
    d.is(&footer, "working", "the folder was free: the second started");
    assert_eq!(on(&d), format!("desk/{footer}"));
    d.look("the first landed, the second started");
    d.restart();
    d.look("Cue restarted");
    // It starts from main with the first one's work in it: nothing to clash with. It improves the first one's line.
    assert_eq!(std::fs::read_to_string(d.dir.join("page.txt")).unwrap(), "top, fixed\nmiddle\nend\n");
    d.writes(&footer, "page.txt", "top, fixed and higher\nmiddle\nend\n");
    d.done(&footer);
    lands(&d, &footer, "Footer is cut off");
    assert_eq!(on(&d), "main", "nobody waits: the folder is back on main");
    d.is(&header, "to_check", "the second built on its line: it stays where you check it");
    d.look("the second landed");
    sent_back_then_right(&d, &header);
    lead_asks_you(&d);
    setting_midday(&d);
    away(&d);
    let cart = low_disk(&d);
    evening(&d, &[&header, &footer, &cart]);
    assert_eq!(on(&d), "main");
    let left = git(&d.dir, &["branch", "--list", "desk/*"]);
    assert!(left.trim().is_empty(), "branches left behind: {left}");
}

/// One sent back while another item holds the folder waits for it, says so, and starts when the folder is free.
#[test]
fn an_item_sent_back_while_another_has_the_folder_waits_its_turn() {
    let d = Day::start(Setup { lands: json!({ "where": "branch" }), ..Setup::alone("A branch, sent back") });
    let header = d.files("Header jumps", None);
    let footer = d.files("Footer is cut off", None);
    d.writes(&header, "a.txt", "one\n");
    d.done(&header);
    lands(&d, &header, "Header jumps");
    d.is(&footer, "working", "the second has the folder");
    d.writes(&footer, "b.txt", "two\n");
    d.act(&header, "send_back", "It still jumps");
    d.look("sent back while the folder is taken");
    assert_eq!(on(&d), format!("desk/{footer}"), "the folder stays with the second");
    d.done(&footer);
    lands(&d, &footer, "Footer is cut off");
    d.ticks(2);
    d.is(&header, "working", "its turn");
    assert_eq!(on(&d), format!("desk/{header}"));
    d.look("its turn");
    d.writes(&header, "a.txt", "one, steady\n");
    d.done(&header);
    lands(&d, &header, "Header jumps");
    evening(&d, &[&header, &footer]);
}

// ---------- not a repository yet

/// Your commit of everything in the folder, its first; and Cue looks at the folders it knows again, as it does every
/// 3 seconds.
fn first_commit(d: &Day) {
    git(&d.dir, &["config", "user.email", "t@example.com"]);
    git(&d.dir, &["config", "user.name", "T"]);
    git(&d.dir, &["add", "-A", "--", ".", ":!.claude"]);
    git(&d.dir, &["commit", "-q", "--allow-empty", "-m", "start"]);
    crate::logs::repos::refresh();
    d.ticks(2);
}

/// Two items on one file, one sent back, the lead's question, Away, all done: `before` are done at the end too.
fn rest_of_the_day(d: &Day, before: &[&str]) {
    let header = d.files("Header jumps", None);
    assert!(!d.in_the_folder(&header), "each item has a copy of its own now: {}", d.it(&header));
    let footer = d.files("Footer is cut off", None);
    d.writes(&header, "page.txt", "top, fixed\nmiddle\nend\n");
    d.done(&header);
    lands(d, &header, "Header jumps");
    d.look("the first one landed by Cue");
    clash(d, &footer, "page.txt");
    sent_back_then_right(d, &header);
    lead_asks_you(d);
    away(d);
    evening(d, &[before, &[&header, &footer]].concat());
}

/// A new project: a folder with nothing in it. New Desk takes it, its first item is worked on right there; a session
/// makes it a repository, and from then on each item works in a copy and Cue lands it.
#[test]
fn a_new_empty_folder_that_becomes_a_repository() {
    let mut d = Day::start(Setup { git: false, road: Road::You, files: |_| {}, lands: json!({ "push": "never" }), ..Setup::alone("A new empty folder") });
    let said = super::projects::new_desk_says(&d.dir);
    assert_eq!((said["place"].as_str(), said["lands"]["check"].as_str()), (Some("folder"), Some("none")), "{said}");
    let first = d.files("Start the page", None);
    d.is(&first, "working", "a new session took it");
    question(&d, &first);
    d.writes(&first, "page.txt", "top\nmiddle\nend\n");
    d.done(&first);
    lands(&d, &first, "Start the page");
    d.look("the first item is with you");
    let repo = d.files("Put it in git", None);
    git(&d.dir, &["init", "-q", "-b", "main"]);
    first_commit(&d);
    (d.s.git, d.s.road) = (true, Road::Cue);
    d.landed.borrow_mut().clear();
    d.look("it's a repository now");
    d.holder_says(&repo, &format!("It's in git now.\nDONE: #{repo}"));
    d.ticks(4);
    // Its own commit doesn't name it, so it's asked once whether that's all; it says so.
    d.is(&repo, "working", "asked once");
    assert!(d.sent(&d.holder(&repo)).last().unwrap().contains("say DONE again"), "{:?}", d.sent(&d.holder(&repo)).last());
    d.look("asked whether that's all");
    d.done(&repo);
    d.is(&repo, "to_check", "nothing more to land");
    d.look("the one that made it a repository is done");
    d.restart();
    rest_of_the_day(&d, &[&first, &repo]);
}

/// `git init` and nothing more: files there, no commit. The first item works in the folder; what it did is committed
/// or waits with a reason, your files that were there are still there, and after a first commit the day is any day.
#[test]
fn a_repository_with_no_commit_yet() {
    let mut d = Day::start(Setup { commits: false, yours: &[("page.txt", "top\nmiddle\nend\n")], ..Setup::alone("No commit yet") });
    let first = d.files("Header jumps", None);
    d.is(&first, "working", "a new session took it");
    d.writes(&first, "menu.txt", "steady\n");
    d.done(&first);
    d.is(&first, "to_check", "its work is in, the first commit there is");
    d.landed_as(&first, "Header jumps");
    d.look("the first item, with no commit to start from");
    assert_eq!(git(&d.dir, &["ls-tree", "--name-only", "main"]).trim(), "menu.txt", "its own file alone: yours aren't taken in");
    d.restart();
    d.look("Cue restarted");
    first_commit(&d);
    d.landed.borrow_mut().push("start".into());
    d.s.yours = &[];
    rest_of_the_day(&d, &[&first]);
}

/// A later item improves the very line an earlier one changed: the earlier one stays done with, its work built on.
#[test]
fn a_line_changed_again_by_the_next_item_isnt_taken_out() {
    let d = Day::start(Setup::alone("The same line twice"));
    let header = d.files("Header jumps", None);
    d.writes(&header, "page.txt", "top, fixed\nmiddle\nend\n");
    d.done(&header);
    lands(&d, &header, "Header jumps");
    let footer = d.files("Footer is cut off", None);
    d.writes(&footer, "page.txt", "top, fixed and higher\nmiddle\nend\n");
    d.done(&footer);
    lands(&d, &footer, "Footer is cut off");
    d.is(&header, "to_check", "its line was improved, not taken out");
}
