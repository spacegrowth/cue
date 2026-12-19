//! How work lands, per project (lands.rs): the Desk shows the setting with its defaults, refuses what it can't do
//! yet, and works as it says: the shared folder (no copy), items at once (the pool), you commit (the Desk commits
//! nothing) and no check (landed, not checked).

use super::desk::desk;
use super::desk_commit::{commits, ends, item, log_edit, routed_with};
use super::team::git;
use crate::desk::{InstallStatus, Installer};
use crate::testing::World;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

/// An installer whose check passes, and that keeps what it was asked to check.
#[derive(Default)]
pub(super) struct Checker {
    pub(super) checked: Mutex<Vec<String>>,
}

impl Installer for Checker {
    fn has(&self, _repo: &str, _commit: &str) -> bool {
        false
    }

    fn start(&self, _repo: &str, _commit: &str, _tag: &str) -> Result<(), String> {
        Ok(())
    }

    fn status(&self) -> Option<InstallStatus> {
        None
    }

    fn contains(&self, repo: &str, commit: &str, of: &str) -> bool {
        crate::install::self_install::is_ancestor(repo, commit, of)
    }

    fn check(&self, _repo: &str, commit: &str) -> Option<Result<(), String>> {
        crate::locking::lock(&self.checked, "checker checked").push(commit.to_string());
        Some(Ok(()))
    }
}

/// Session `h`'s project set to `lands`, as the Desk's setting saves it.
pub(super) fn set(w: &World, h: &str, lands: Value) {
    let project = w.snapshot().session(h)["project"].as_str().unwrap().to_string();
    crate::desk::lands::save(&project, crate::desk::lands::Place::Repo, &lands).unwrap();
}

/// The repository's main checkout (where its copies are made from).
fn top(w: &World) -> String {
    let out = String::from_utf8(std::process::Command::new(crate::safe_git::git_bin()).arg("-C").arg(w.home()).args(["worktree", "list", "--porcelain"]).output().unwrap().stdout).unwrap();
    out.lines().next().and_then(|l| l.strip_prefix("worktree ")).unwrap().to_string()
}

/// The holder edits a.txt in the folder it works in.
fn edits(w: &World, h: &str, dir: &std::path::Path) {
    std::fs::write(dir.join("a.txt"), "its work\n").unwrap();
    log_edit(w, h, &dir.join("a.txt"));
}

#[test]
fn a_new_project_shows_the_defaults_and_what_cant_be_picked_says_why() {
    let w = World::new();
    let (_, project, _, _) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let l = &desk(&w, &project)["lands"];
    assert_eq!(l["set"], json!({ "where": "copy", "how": "squash", "check": "none", "after": "nothing", "after_when": "each", "push": "ask", "tests": "all", "waits": "landed", "at_once": 3, "install_wait": 5, "install": "now", "crew_split": "auto", "crew_at_once": 3, "crew_back": "auto", "crew_review": "code", "crew_rounds": 1, "check_steps": [], "after_steps": [], "after_names": {}, "ways": [{ "name": "Standard", "when": "", "check_steps": [], "after_steps": [], "check_first": false, "base": true }], "way_default": "Standard", "check_first": "finished", "onto": "",
        // Its limits at today's values (#1551).
        "new_session_disk_gb": 10, "queue_wait_min": 20, "cold_max_k": 200, "idle_max": 12, "stuck_after_min": 20, "landing_stuck_min": 15, "step_cap_min": 15, "steps_cap_min": 30, "full_run_quiet_min": 30, "full_run_limit_min": 90, "copies_cap_gb": 30, "copies_low_gb": 20 }), "{l}");
    assert_eq!(l["summary"], "own copy, not checked, one commit");
    let choice = |part: &str, key: &str| l["parts"].as_array().unwrap().iter().find(|p| p["key"] == part).unwrap()["choices"].as_array().unwrap().iter().find(|c| c["key"] == key).cloned().unwrap();
    assert_eq!(choice("how", "merge")["ok"], true, "merge can be picked in a repository");
    assert_eq!(choice("where", "branch")["ok"], true, "a branch can be picked in a repository");
    assert!(choice("where", "branch")["hint"].as_str().is_some_and(|h| h.contains("one item at a time")), "{}", choice("where", "branch"));
    assert!(l["parts"].as_array().unwrap().iter().all(|p| p["choices"].as_array().unwrap().iter().all(|c| c["key"] != "cue")), "no choice of the app's own (#902)");
    for (part, key) in [("how", "pr"), ("push", "after"), ("push", "never"), ("check", "command"), ("after", "command")] {
        assert_eq!(choice(part, key)["ok"], true, "{part} {key} can be picked");
    }
    let err = w.hub().desk_lands_set(&project, &json!({ "where": "shared", "how": "merge" })).unwrap_err();
    assert!(err.contains("Merge needs"), "{err}");
    let saved = w.hub().desk_lands_set(&project, &json!({ "where": "shared", "at_once": 2 })).unwrap();
    assert_eq!((saved["set"]["where"].as_str(), saved["set"]["at_once"].as_u64(), saved["summary"].as_str()), (Some("shared"), Some(2), Some("shared folder, not checked, one commit")));
    assert_eq!(desk(&w, &project)["lands"]["set"]["where"], "shared", "kept in Cue's settings");
}

/// Sending to GitHub changes only when push itself was chosen (#1273): a Desk set to Never kept pushing off through
/// a save of other settings, a screen showing an old push, or one of Settings' plain questions answered.
#[test]
fn push_changes_only_when_push_itself_was_chosen() {
    let w = World::new();
    let (_, project, _, _) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let push = |w: &World| desk(w, &project)["lands"]["set"]["push"].clone();
    w.hub().desk_lands_set(&project, &json!({ "push": "never", "chosen": ["push"] })).unwrap();
    assert_eq!(push(&w), "never", "chosen: saved");
    // Opened and saved with nothing changed: the screen's own values sent back.
    let shown = desk(&w, &project)["lands"]["set"].clone();
    w.hub().desk_lands_set(&project, &json!({ "where": shown["where"], "how": shown["how"], "push": shown["push"], "chosen": [] })).unwrap();
    assert_eq!(push(&w), "never", "opened and saved");
    // A plain question answered (items at the same time) from a screen that shows push as Right away.
    w.hub().desk_lands_set(&project, &json!({ "where": "copy", "how": "squash", "at_once": 2, "push": "after", "chosen": ["at_once"] })).unwrap();
    assert_eq!((push(&w), desk(&w, &project)["lands"]["set"]["at_once"].clone()), (json!("never"), json!(2)), "the answer saved, push kept");
    // A save that doesn't say what changed (an older screen), with push, or without it (no default slips in).
    w.hub().desk_lands_set(&project, &json!({ "where": "copy", "push": "after" })).unwrap();
    assert_eq!(push(&w), "never", "not named: kept");
    w.hub().desk_lands_set(&project, &json!({ "where": "copy", "at_once": 3 })).unwrap();
    assert_eq!(push(&w), "never", "left out: kept, not the default");
    // Machines or where it lands alone leave how work lands as it is.
    w.hub().desk_lands_set(&project, &json!({ "lands_on": "" })).unwrap();
    assert_eq!(push(&w), "never");
    // Push chosen: it changes, either way.
    w.hub().desk_lands_set(&project, &json!({ "where": "copy", "push": "ask", "chosen": ["push"] })).unwrap();
    assert_eq!(push(&w), "ask", "chosen: changed");
    w.hub().desk_lands_set(&project, &json!({ "where": "copy", "push": "never", "chosen": ["where", "push"] })).unwrap();
    assert_eq!(push(&w), "never");
}

#[test]
fn a_folder_that_isnt_a_git_repository_works_in_place_and_says_why() {
    let _w = World::new();
    let dir = std::env::temp_dir().join(format!("cue-lands-plain-{}-{}", std::process::id(), crate::clock::now_ms()));
    std::fs::create_dir_all(&dir).unwrap();
    let folder = dir.to_string_lossy().to_string();
    crate::logs::repos::known_now(&folder);
    let v = crate::desk::lands::desk_view("plain", &folder, "plain", ", here on this Mac");
    assert_eq!((v["place"].as_str(), v["summary"].as_str()), (Some("folder"), Some("shared folder, not checked, I commit it")), "{v}");
    assert!(v["why"].as_str().unwrap().contains("isn't a git repository"), "{v}");
    let err = crate::desk::lands::save("plain", crate::desk::lands::place_of(&folder), &json!({ "where": "copy" })).unwrap_err();
    assert!(err.contains("needs a git repository"), "{err}");
    // The settings screen's save never takes steps that push: a push always asks first.
    let err = crate::desk::lands::save("plain", crate::desk::lands::place_of(&folder), &json!({ "after": "command", "after_steps": ["npm run build", "git push"] })).unwrap_err();
    assert!(err.ends_with("Steps can't push; a push always asks you first"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn with_the_shared_folder_an_item_gets_no_copy() {
    let w = World::new();
    let (dir, project, id, h) = routed_with(&w, |w, h, _| set(w, h, json!({ "where": "shared" })), edits);
    let it = item(&w, &project, "Header jumps");
    assert!(it["tree"].is_null(), "no copy: {it}");
    assert!(!w.hosted.sent().iter().any(|(s, t)| *s == h && t.contains(".claude/worktrees/desk-")), "its holder isn't sent to a copy");
    let before = commits(&dir);
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["state"], "to_check", "{it}");
    assert_ne!(commits(&dir), before, "the Desk committed its files in the shared folder");
}

#[test]
fn items_at_once_is_the_pool_of_copies() {
    let w = World::new();
    let (_, project, id, _) = routed_with(
        &w,
        |w, h, _| {
            set(w, h, json!({ "at_once": 1 }));
            w.hub().desk_hold_copies(&top(w), &[1]);
        },
        |_, _, _| {},
    );
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["tree"].is_null()), (Some("queued"), true), "one copy, held: {it}");
    let summary = w.hub().desk_summary(&project, "", false).0;
    let line = summary.lines().find(|l| l.starts_with(&format!("- #{id} "))).unwrap_or_else(|| panic!("{summary}"));
    assert!(line.contains("(1 of 1 held, by #held1)"), "{line}");
    w.hub().desk_let_go_copy_quietly(1);
    w.hub().desk_tick_now();
    w.settle();
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["tree"]["slot"].as_u64()), (Some("working"), Some(1)), "{it}");
}

#[test]
fn no_check_lands_without_running_one_and_says_not_checked() {
    let w = World::new();
    let checker = Arc::new(Checker::default());
    w.hub().desk_set_installer(checker.clone());
    let (dir, project, id, h) = routed_with(&w, |w, h, _| set(w, h, json!({ "check": "none" })), |_, _, _| {});
    let path = item(&w, &project, "Header jumps")["tree"]["path"].as_str().unwrap().to_string();
    std::fs::write(std::path::Path::new(&path).join("a.txt"), "a\n").unwrap();
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), format!("Header jumps (#{id})"), "landed");
    assert!(crate::locking::lock(&checker.checked, "checker checked").is_empty(), "no check run");
    assert_eq!(item(&w, &project, "Header jumps")["finish"]["unchecked"], true, "landed, not checked");
}

#[test]
fn you_commit_means_the_desk_commits_nothing() {
    let w = World::new();
    let (dir, project, id, h) = routed_with(&w, |w, h, _| set(w, h, json!({ "where": "shared", "how": "owner" })), edits);
    assert!(item(&w, &project, "Header jumps")["tree"].is_null(), "works in the shared folder");
    let before = commits(&dir);
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["finish"].is_null()), (Some("to_check"), true), "{it}");
    w.hub().desk_looks_right(&id).unwrap();
    w.settle();
    assert_eq!(commits(&dir), before, "nothing committed");
    assert_eq!(item(&w, &project, "Header jumps")["state"], "done");
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "its work\n", "its work left for you");
}

/// Where you commit (or on another machine) an item goes to check with nothing landed (#1242): one queued after it
/// starts then when it changed nothing (a check, mocks, a plan), as it never lands; one that changed files waits for
/// your Looks right, which lands them.
#[test]
fn you_commit_an_item_waiting_on_one_that_changed_nothing_starts_once_that_one_is_to_check() {
    for changed in [false, true] {
        let w = World::new();
        let (_, project, id, h) = routed_with(&w, |w, h, _| set(w, h, json!({ "where": "shared", "how": "owner" })), |w, h, dir| if changed { edits(w, h, dir) });
        let d = w.hub().read(|st| st.desk.lead.get(&project).map(|l| l.sid.clone())).unwrap();
        let two = super::desk::second(&w, "cue-two");
        ends(&w, &d, &format!("ITEM: Footer\nROUTE: #new -> cue-two | after: #{id} | why: after its check"));
        assert_eq!(item(&w, &project, "Footer")["state"], "queued", "changed {changed}");
        ends(&w, &h, &format!("Checked it.\nDONE: #{id}"));
        let it = item(&w, &project, "Header jumps");
        assert_eq!((it["state"].as_str(), it["finish"].is_null()), (Some("to_check"), true), "changed {changed}: {it}");
        let f = item(&w, &project, "Footer");
        if changed {
            assert_eq!(f["state"], "queued", "its files aren't landed till Looks right: {f}");
            w.hub().desk_looks_right(&id).unwrap();
            w.settle();
        }
        let f = item(&w, &project, "Footer");
        assert_eq!((f["state"].as_str(), f["holder"]["sid"].as_str()), (Some("working"), Some(two.as_str())), "changed {changed}: {f}");
    }
}

#[test]
fn a_folder_that_isnt_a_git_repository_with_nothing_saved_gets_no_copy_and_you_commit() {
    // As routed_with, with no repository: the session works in a plain folder.
    let w = World::new();
    let dir = w.home().to_path_buf();
    assert!(std::process::Command::new(crate::safe_git::git_bin()).arg("-C").arg(&dir).args(["rev-parse", "--show-toplevel"]).output().is_ok_and(|o| !o.status.success()), "a plain folder");
    crate::logs::repos::known_now(&dir.to_string_lossy());
    let h = super::team::lead(&w, "hello");
    ends(&w, &h, "Hi.");
    let project = w.snapshot().session(&h)["project"].as_str().unwrap().to_string();
    w.hub().desk_set_member(&project, &h, true).unwrap();
    let r = crate::ipc::desk_set_lead_with(w.hub(), &project, None, true).unwrap();
    let d = r["sid"].as_str().unwrap().to_string();
    w.hosted_says(&d, crate::hosted::HostedEvent::Taken { text: "hello".into() });
    ends(&w, &d, "I run the Desk now.");
    w.advance(1000);
    ends(&w, &d, "ITEM: bug | Header jumps | done when: it stays put\nROUTE: #new -> cue-teams | why: it made the header");
    w.advance(1000);
    edits(&w, &h, &dir);
    let id = item(&w, &project, "Header jumps")["id"].as_str().unwrap().to_string();
    assert!(item(&w, &project, "Header jumps")["tree"].is_null(), "no copy");
    assert_eq!(desk(&w, &project)["lands"]["summary"], "shared folder, not checked, I commit it");
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["finish"].is_null()), (Some("to_check"), true), "yours to commit: {it}");
    let r = w.hub().desk_looks_right(&id).unwrap();
    w.settle();
    assert_eq!((r["files"].as_u64(), r["commit"].as_str()), (Some(0), Some("")), "nothing committed: {r}");
    assert_eq!(item(&w, &project, "Header jumps")["state"], "done");
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "its work\n", "its work left for you");
}

/// A check of your own (#381): its steps run in order on main plus the item and stop at the first that fails; the
/// installer's check isn't run, and nothing reaches main.
#[test]
fn a_check_of_your_own_runs_in_order_and_stops_at_the_first_failure() {
    let w = World::new();
    let checker = Arc::new(Checker::default());
    w.hub().desk_set_installer(checker.clone());
    let ran = w.home().join("ran-steps").to_string_lossy().to_string();
    let steps = json!([format!("echo one >> {ran}"), format!("echo two >> {ran}; exit 1"), format!("echo three >> {ran}")]);
    let (dir, project, id, h) = routed_with(&w, |w, h, _| set(w, h, json!({ "check": "command", "check_steps": steps })), |_, _, _| {});
    let path = item(&w, &project, "Header jumps")["tree"]["path"].as_str().unwrap().to_string();
    std::fs::write(std::path::Path::new(&path).join("a.txt"), "a\n").unwrap();
    let before = git(&dir, &["rev-parse", "HEAD"]);
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    assert_eq!(std::fs::read_to_string(&ran).unwrap_or_default(), "one\ntwo\n", "in order, stopped at the second");
    assert!(crate::locking::lock(&checker.checked, "checker checked").is_empty(), "not the installer's check");
    assert_eq!(git(&dir, &["rev-parse", "HEAD"]), before, "nothing reached main");
    let it = item(&w, &project, "Header jumps");
    assert!(it.to_string().contains("echo two"), "it says which step failed: {it}");
}

/// A check of your own reads main plus the item (#381): main moved after the item started, and the steps
/// see main's change with the item's.
#[test]
fn a_check_of_your_own_sees_main_moved_since_the_item_started() {
    let w = World::new();
    let checker = Arc::new(Checker::default());
    w.hub().desk_set_installer(checker.clone());
    let seen = w.home().join("seen").to_string_lossy().to_string();
    let steps = json!([format!("cat main.txt a.txt > {seen}")]);
    let (dir, project, id, h) = routed_with(&w, |w, h, _| set(w, h, json!({ "check": "command", "check_steps": steps })), |_, _, _| {});
    let path = item(&w, &project, "Header jumps")["tree"]["path"].as_str().unwrap().to_string();
    std::fs::write(std::path::Path::new(&path).join("a.txt"), "the item's\n").unwrap();
    // Main moves on after the item's copy was made.
    std::fs::write(dir.join("main.txt"), "main's\n").unwrap();
    git(&dir, &["add", "-f", "main.txt"]);
    git(&dir, &["commit", "-q", "-m", "main moved"]);
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    assert_eq!(std::fs::read_to_string(&seen).unwrap_or_default(), "main's\nthe item's\n", "main plus the item");
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), format!("Header jumps (#{id})"), "landed");
    // #1585: its copy is kept, warm, for the project's next check: one, its project's own.
    let list = git(&dir, &["worktree", "list"]);
    let warm = crate::desk::hub::landing::warm_check::warm_dir(&crate::server::cue_dir().join("checks"), &dir.to_string_lossy());
    let name = warm.file_name().unwrap().to_string_lossy().to_string();
    assert_eq!(list.matches("/checks/").count(), 1, "one check copy kept: {list}");
    assert!(list.contains(&format!("/checks/{name} ")), "the project's warm one: {list}");
    // Its lead's block says where its checks build; a Desk with no check isn't told (desk_lead.rs).
    assert!(w.hub().desk_lands_line(&project).contains(crate::desk::hub::lead::lands::CHECKS_BUILD), "the lead is told where checks build");
}

/// The id of the last change the lead saved at once (#1258), from Cue's "Done: …" to it: its Undo's.
fn done_id(w: &World, lead: &str, words: &str) -> String {
    let said = super::desk::sent_to(w, lead).into_iter().rev().find(|t| t.starts_with(&format!("Done: {words}"))).unwrap_or_else(|| panic!("not done: {words}: {:?}", super::desk::sent_to(w, lead)));
    said.split("(change ").nth(1).and_then(|r| r.split(')').next()).unwrap().to_string()
}

/// The lead changes how work lands for you (#381, #1258): a change that keeps work on this Mac is saved at once, the
/// lead told it's done, and Undo puts back exactly what was there (once, and not after it changed again); one that
/// sends work off it (a deploy) is a Yes / No card naming it, with how finished work goes now and after, nothing saved
/// before your yes; and the lead can never turn off the push ask.
#[test]
fn the_leads_change_applies_at_once_unless_it_sends_work_off_this_mac() {
    let w = World::new();
    crate::logs::repos::known_now(&w.home().to_string_lossy());
    let (_h, project) = super::desk::holder(&w);
    let l = super::desk::new_lead(&w, &project);
    let now = |w: &World| super::desk::desk(w, &project)["lands"]["set"].clone();
    let block = w.hub().desk_summary(&project, &l, false).0;
    assert!(block.contains("How work lands now (LANDS: to propose a change): where: shared folder · how: I commit it"), "the lead reads it in its Desk block: {block}");
    let card = |w: &World| {
        let snap = w.snapshot();
        snap.cards_of(&l).into_iter().find(|c| !c["tool_input"]["desk_lands"].is_null()).cloned()
    };
    let answer = |w: &World, id: &str, a: &str| {
        w.hub().respond(id, crate::model::Decision { behavior: "allow".into(), answers: Some(json!({ "q": a })), ..Default::default() });
        w.settle();
        w.advance(1000);
    };
    // A deploy after landing waits: asked, with how finished work goes now and after. No: nothing changes.
    ends(&w, &l, "Sure.\nLANDS: after -> command | steps: make deploy | why: the user asked");
    let ask = card(&w).expect("asked");
    assert!(ask.to_string().contains(&format!("Change how work lands on {project}: once it's on main → run my steps: make deploy?")), "{ask}");
    let lands = &ask["tool_input"]["desk_lands"];
    assert_eq!(lands["now"], "Then it waits for you to commit it. Nothing goes to GitHub.", "{lands}");
    assert_eq!(lands["after"], "Then it waits for you to commit it, then deploys. Nothing goes to GitHub.", "{lands}");
    assert_eq!(now(&w)["after"], "nothing", "nothing saved before your answer");
    answer(&w, ask["id"].as_str().unwrap(), "No");
    assert_eq!(now(&w)["after"], "nothing");
    assert!(super::desk::sent_to(&w, &l).iter().any(|t| t.contains("The user said no")));
    // A check of your own keeps work here: saved at once, nothing asked, the lead told it's done.
    ends(&w, &l, "LANDS: check -> command | steps: npm test | tail -5 ;; cd web; npm run lint | why: the user asked");
    assert!(card(&w).is_none(), "not asked");
    assert_eq!((now(&w)["check"].clone(), now(&w)["check_steps"].clone()), (json!("command"), json!(["npm test | tail -5", "cd web; npm run lint"])));
    let id = done_id(&w, &l, "check before it lands → yes, run my checks");
    // Undo: back as it was, the lead told; a second Undo is refused.
    w.hub().desk_lands_undo(&project, &id).unwrap();
    assert_eq!((now(&w)["check"].clone(), now(&w)["check_steps"].clone()), (json!("none"), json!([])));
    assert!(super::desk::sent_to(&w, &l).iter().any(|t| t.starts_with("The user undid: check before it lands → yes, run my checks") && t.contains(&id)));
    assert!(w.hub().desk_lands_undo(&project, &id).is_err(), "undone once");
    // Changed again since on the settings screen: its Undo is refused, the newer setting kept.
    ends(&w, &l, "LANDS: at once -> 2 | why: the user asked");
    assert_eq!(now(&w)["at_once"], 2);
    let id = done_id(&w, &l, "items at once → 2");
    let live = |w: &World| super::desk::desk(w, &project)["lands_undo"].clone();
    assert_eq!(live(&w), json!([id.clone()]), "the window offers its Undo");
    w.hub().desk_lands_set(&project, &json!({ "at_once": 4 })).unwrap();
    assert_eq!(live(&w), json!([]), "no Undo offered once it changed since");
    assert!(w.hub().desk_lands_undo(&project, &id).is_err());
    assert_eq!(now(&w)["at_once"], 4);

    // Steps that push are never saved: a push always asks first.
    ends(&w, &l, "LANDS: after -> command | steps: npm run build ;; git push origin main | why: faster");
    assert!(card(&w).is_none(), "not asked");
    assert_eq!(now(&w)["after"], "nothing");
    assert!(super::desk::sent_to(&w, &l).iter().any(|t| t.starts_with("Not asked: LANDS: after -> command") && t.contains("Steps can't push; a push always asks you first")));
    // A push after each landing is never the lead's: it's told why.
    ends(&w, &l, "LANDS: push -> after | why: faster");
    assert!(card(&w).is_none(), "not asked");
    assert_eq!(now(&w)["push"], "ask");
    assert!(super::desk::sent_to(&w, &l).iter().any(|t| t.starts_with("Not asked: LANDS: push -> after") && t.contains("keeps asking")));
}

/// The lead changes any Desk setting for you (#1227, #1258): the model for new sessions, where they start, how many at
/// once on a machine, the branch finished work goes on, and Away, each saved at once where the settings screen saves
/// it, with Undo; two in one reply are both saved. Work going to GitHub where it didn't still waits for your yes.
#[test]
fn the_leads_change_to_any_desk_setting_applies_at_once() {
    let w = World::new();
    // A git project: items working in copies of their own (the branch change below) need one.
    super::team::main_repo(&w);
    crate::logs::repos::known_now(&w.home().to_string_lossy());
    let (_h, project) = super::desk::holder(&w);
    let l = super::desk::new_lead(&w, &project);
    crate::machines::add("box", "").unwrap();
    crate::desk::machine_pref::save(&project, "box", Some("~/code/cue")).unwrap();
    crate::desk::machine_pref::save(&project, "", None).unwrap();
    let cards = |w: &World| -> Vec<Value> { w.snapshot().cards_of(&l).into_iter().filter(|c| !c["tool_input"]["desk_lands"].is_null()).cloned().collect() };
    let view = |w: &World| super::desk::desk(w, &project);
    let pref = || crate::desk::machine_pref::of(&project);

    // Model and machines in one reply: both saved, nothing asked.
    ends(&w, &l, "On it.\nLANDS: model -> opus | why: the user asked\nLANDS: machines -> this Mac, box | why: the user asked");
    assert!(cards(&w).is_empty(), "nothing asked: {:?}", cards(&w));
    assert_eq!(view(&w)["model"], "opus", "shown on the settings screen");
    assert_eq!(pref().machines, vec![String::new(), "box".to_string()]);
    let model = done_id(&w, &l, "model for new sessions → Opus");
    let machines = done_id(&w, &l, "new sessions start on → this Mac, box");
    w.hub().desk_lands_undo(&project, &model).unwrap();
    assert_eq!(view(&w)["model"], "", "undone: Claude Code's pick again");
    w.hub().desk_lands_undo(&project, &machines).unwrap();
    assert!(pref().machines.is_empty(), "undone: as it was");

    // How many at once on a machine.
    ends(&w, &l, "LANDS: at once on box -> 5 | why: the user asked");
    assert_eq!(pref().at_once("box"), 5);

    // The branch finished work goes on: refused while items work in the shared folder, saved once they have copies.
    w.hub().desk_lands_set(&project, &json!({ "where": "shared" })).unwrap();
    ends(&w, &l, "LANDS: branch -> web | why: the user asked");
    assert!(super::desk::sent_to(&w, &l).iter().any(|t| t.starts_with("Not asked: LANDS: branch -> web") && t.contains("its own copy")));
    w.hub().desk_lands_set(&project, &json!({ "where": "copy", "how": "squash", "push": "never", "chosen": ["push"] })).unwrap();
    ends(&w, &l, "LANDS: branch -> web | why: the user asked");
    assert_eq!(view(&w)["lands"]["set"]["onto"], "web");
    assert_eq!(view(&w)["lands"]["set"]["where"], "copy", "the rest of how work lands kept");

    // Away, with a spending limit; its Undo turns it off again.
    ends(&w, &l, "LANDS: away -> on $20 | why: the user is going out");
    assert_eq!((view(&w)["away"]["on"].clone(), view(&w)["away"]["budget"].clone()), (json!(true), json!(20.0)));
    w.hub().desk_lands_undo(&project, &done_id(&w, &l, "Away → on")).unwrap();
    assert_eq!(view(&w)["away"]["on"], false);

    // Sending finished work to GitHub where nothing went: a Yes / No card, now and after in plain words.
    ends(&w, &l, "LANDS: push -> ask | why: the user asked");
    let card = cards(&w).into_iter().next().expect("asked");
    assert!(card.to_string().contains(&format!("Change how work lands on {project}: send it to GitHub → ask me?")), "{card}");
    assert_eq!(card["tool_input"]["desk_lands"]["now"], "Then into the project's web branch. Nothing goes to GitHub.");
    // On the Desk's own branch that branch is what's sent (#1457).
    assert_eq!(card["tool_input"]["desk_lands"]["after"], "Then into the project's web branch, and to GitHub once you say yes.");
    assert_eq!(view(&w)["lands"]["set"]["push"], "never", "not before your yes");
    // A change saved at once while it waits is kept by its yes: only the part asked changes.
    ends(&w, &l, "LANDS: at once -> 2 | why: the user asked");
    assert_eq!(view(&w)["lands"]["set"]["at_once"], 2);
    w.hub().respond(card["id"].as_str().unwrap(), crate::model::Decision { behavior: "allow".into(), answers: Some(json!({ "q": "Yes" })), ..Default::default() });
    w.settle();
    assert_eq!(view(&w)["lands"]["set"]["push"], "ask");
    assert_eq!(view(&w)["lands"]["set"]["at_once"], 2, "the change saved meanwhile kept");

    // A machine Cue doesn't have is never saved: the lead is told why.
    ends(&w, &l, "LANDS: machines -> nowhere | why: x");
    assert!(super::desk::sent_to(&w, &l).iter().any(|t| t.starts_with("Not asked: LANDS: machines -> nowhere") && t.contains("no machine called nowhere")));
}

/// The lead's change for a machine whose name has dashes and dots (#1419) is saved for it, never refused as a machine
/// with spaces for its dashes.
#[test]
fn the_leads_change_for_a_machine_named_with_dashes_is_saved() {
    let w = World::new();
    let (_h, project) = super::desk::holder(&w);
    let l = super::desk::new_lead(&w, &project);
    for name in ["build-box", "lab-2.example.net"] {
        crate::machines::add(name, "").unwrap();
    }
    ends(&w, &l, "LANDS: at once on build-box -> 5 | why: the user asked");
    ends(&w, &l, "LANDS: at once on lab-2.example.net -> 3 | why: the user asked");
    let sent = super::desk::sent_to(&w, &l);
    assert!(!sent.iter().any(|t| t.contains("no machine called")), "{sent:?}");
    let pref = crate::desk::machine_pref::of(&project);
    assert_eq!((pref.at_once("build-box"), pref.at_once("lab-2.example.net")), (5, 3));
}

/// A git repository beside the test's home, named `name`; `cue` makes it Cue's own (its tauri.conf.json).
fn repo_beside(w: &World, name: &str, cue: bool) -> String {
    let home = w.home();
    let dir = home.with_file_name(format!("{}-{name}", home.file_name().unwrap().to_string_lossy()));
    std::fs::create_dir_all(dir.join("src-tauri")).unwrap();
    if cue {
        std::fs::write(dir.join("src-tauri/tauri.conf.json"), r#"{ "identifier": "dev.spacegrowth.cue" }"#).unwrap();
    }
    git(&dir, &["init", "-q", "-b", "main"]);
    dir.to_string_lossy().into_owned()
}

#[test]
fn every_desk_offers_the_same_choices_and_each_keeps_its_own() {
    // #460: two Desks in one workspace, one on Cue's own folder, one on another repository.
    let w = World::new();
    let (_h, project) = super::desk::holder(&w);
    let space = |id: &str, name: &str, folder: String| crate::desk::model::DeskSpace { id: id.into(), name: name.into(), project: project.clone(), folder, machine_folders: Default::default(), machine: String::new(), ..Default::default() };
    let (cue, web) = (repo_beside(&w, "cue", true), repo_beside(&w, "web", false));
    // What each Desk offers once its folder is known (a busy Mac can take longer than the view's first short wait).
    crate::logs::repos::known_now(&cue);
    crate::logs::repos::known_now(&web);
    w.hub().desk_put_space(space("desk-cue", "Cue work", cue)).unwrap();
    w.hub().desk_put_space(space("desk-web", "Web app", web)).unwrap();
    let shown = |desk: &str, part: &str| -> Vec<String> {
        let d = desk_of(&w, desk);
        let p = d["lands"]["parts"].as_array().unwrap().iter().find(|p| p["key"] == part).cloned().unwrap();
        p["choices"].as_array().unwrap().iter().filter(|c| c["ok"] == true).map(|c| c["key"].as_str().unwrap().to_string()).collect()
    };
    assert_eq!(shown("desk-web", "check"), ["none", "command"], "another project: None or your own steps");
    assert_eq!(shown("desk-web", "after"), ["nothing", "command"], "another project: Nothing or your own steps");
    assert_eq!(shown("desk-cue", "check"), ["none", "command"], "the app's own Desk too: its check is a step of its own (#902)");
    assert_eq!(shown("desk-cue", "after"), ["nothing", "command"], "its build, install and restart are steps of its own (#796)");
    assert_eq!(desk_of(&w, "desk-cue")["lands"]["set"]["check"], "command");
    assert_eq!(desk_of(&w, "desk-cue")["lands"]["set"]["check_steps"], json!(["[Window loads] test ! -e scripts/check-window.mjs || node scripts/check-window.mjs ."]));
    assert_eq!(desk_of(&w, "desk-cue")["lands"]["set"]["after"], "command");
    assert_eq!(desk_of(&w, "desk-cue")["lands"]["set"]["after_steps"], json!(["[Build] app:build", "[Install] app:install", "[Restart] app:restart"]));
    // The old choice and the app's own steps can't be saved on the other Desk.
    assert!(w.hub().desk_lands_set("desk-web", &json!({ "check": "cue" })).is_err());
    assert!(w.hub().desk_lands_set("desk-cue", &json!({ "check": "cue" })).is_err(), "not a choice anywhere now");
    assert!(w.hub().desk_lands_set("desk-web", &json!({ "after": "install" })).is_err());
    assert!(w.hub().desk_lands_set("desk-web", &json!({ "after": "command", "after_steps": ["[Build] app:build", "[Install] app:install", "[Restart] app:restart"] })).is_err(), "the app's own steps, on its own source only");
    // Each keeps its own: a change on one leaves the other as it was.
    w.hub().desk_lands_set("desk-web", &json!({ "check": "command", "check_steps": ["npm test"], "after": "command", "after_steps": ["npm run build"] })).unwrap();
    w.hub().desk_lands_set("desk-cue", &json!({ "check": "none" })).unwrap();
    let web = desk_of(&w, "desk-web")["lands"]["set"].clone();
    assert_eq!((web["check"].clone(), web["check_steps"].clone(), web["after"].clone()), (json!("command"), json!(["npm test"]), json!("command")));
    let cue = desk_of(&w, "desk-cue")["lands"]["set"].clone();
    assert_eq!((cue["check"].clone(), cue["after"].clone(), cue["after_names"]["building"].clone()), (json!("none"), json!("command"), json!("Build")), "Cue's Desk keeps its build, install and restart");
    // What its items land by is what its screen shows.
    let folder = desk_of(&w, "desk-web")["folder"].as_str().unwrap().to_string();
    assert_eq!(crate::desk::lands::lands_of("desk-web", &folder).check, "command");
    assert_eq!(crate::desk::lands::lands_of("desk-web", &folder).after, "command");
    // The workspace project's own setting (the legacy Desk) is untouched by either.
    assert_ne!(crate::desk::lands::lands_of(&project, &w.home().to_string_lossy()).check_steps, ["npm test"]);
    for dir in ["cue", "web"] {
        let home = w.home();
        let _ = std::fs::remove_dir_all(home.with_file_name(format!("{}-{dir}", home.file_name().unwrap().to_string_lossy())));
    }
}

fn desk_of(w: &World, id: &str) -> Value {
    let snap = w.snapshot();
    snap.0["desk"]["projects"].as_array().unwrap().iter().find(|p| p["id"] == id).cloned().unwrap_or_else(|| panic!("no Desk {id}"))
}

/// The holder's commits in its copy, each changing a.txt: (title, contents).
fn commit_in(path: &std::path::Path, commits: &[(&str, &str)]) {
    for (title, text) in commits {
        std::fs::write(path.join("a.txt"), text).unwrap();
        git(path, &["add", "a.txt"]);
        git(path, &["commit", "-q", "-m", title]);
    }
}

/// Merge (#693): the item lands as a merge commit named after it, its own commits kept under it, and what its holder
/// left uncommitted is a commit of its own there, so nothing in its copy is left out.
#[test]
fn merge_lands_a_merge_commit_with_the_items_own_commits_under_it() {
    let w = World::new();
    let (dir, project, id, h) = routed_with(&w, |w, h, _| set(w, h, json!({ "how": "merge" })), |_, _, _| {});
    assert_eq!(desk(&w, &project)["lands"]["summary"], "own copy, not checked, a merge");
    let path = std::path::PathBuf::from(item(&w, &project, "Header jumps")["tree"]["path"].as_str().unwrap());
    let main = git(&dir, &["rev-parse", "HEAD"]).trim().to_string();
    commit_in(&path, &[("First step", "one\n"), ("Second step", "two\n")]);
    std::fs::write(path.join("b.txt"), "left uncommitted\n").unwrap();
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    assert_eq!(git(&dir, &["log", "-1", "--format=%s"]).trim(), format!("Header jumps (#{id})"), "{}", item(&w, &project, "Header jumps"));
    let parents: Vec<String> = git(&dir, &["log", "-1", "--format=%P"]).split_whitespace().map(str::to_string).collect();
    assert_eq!((parents.len(), parents[0].as_str()), (2, main.as_str()), "a merge commit on top of main");
    let under = git(&dir, &["log", "--format=%s", &format!("{main}..HEAD^2")]);
    assert_eq!(under.lines().collect::<Vec<_>>(), [format!("Header jumps (#{id}): the rest of its work").as_str(), "Second step", "First step"], "its own commits kept");
    assert_eq!(git(&dir, &["show", "HEAD:a.txt"]), "two\n");
    assert_eq!(git(&dir, &["show", "HEAD:b.txt"]), "left uncommitted\n");
    assert_eq!(git(&dir, &["diff", "HEAD", "HEAD^2"]).trim(), "", "the merge has its work as it was");
    assert!(git(&dir, &["status", "--porcelain"]).trim().is_empty(), "the main checkout is clean");
}

/// Merge with main moved since the item started, and nothing committed in its copy: its work is one commit of its
/// own under the merge, and what landed meanwhile stays.
#[test]
fn merge_on_a_moved_main_with_nothing_committed_makes_one_commit_of_its_own() {
    let w = World::new();
    let (dir, project, id, h) = routed_with(&w, |w, h, _| set(w, h, json!({ "how": "merge" })), |_, _, _| {});
    let path = std::path::PathBuf::from(item(&w, &project, "Header jumps")["tree"]["path"].as_str().unwrap());
    let started = git(&dir, &["rev-parse", "HEAD"]).trim().to_string();
    std::fs::write(dir.join("shared.txt"), "meanwhile\n").unwrap();
    git(&dir, &["add", "shared.txt"]);
    git(&dir, &["commit", "-q", "-m", "Landed meanwhile"]);
    let meanwhile = git(&dir, &["rev-parse", "HEAD"]).trim().to_string();
    std::fs::write(path.join("a.txt"), "its work\n").unwrap();
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    assert_eq!(git(&dir, &["rev-parse", "HEAD^1"]).trim(), meanwhile, "{}", item(&w, &project, "Header jumps"));
    assert_eq!(git(&dir, &["rev-parse", "HEAD^2^"]).trim(), started, "its commit starts where it was cut");
    assert_eq!(git(&dir, &["log", "-1", "--format=%s", "HEAD^2"]).trim(), format!("Header jumps (#{id})"));
    assert_eq!(git(&dir, &["show", "HEAD:a.txt"]), "its work\n");
    assert_eq!(git(&dir, &["show", "HEAD:shared.txt"]), "meanwhile\n");
}

/// Its own commits land with a merge, so your names are kept out of their messages too (#650): nothing lands.
#[test]
fn merge_stops_on_your_name_in_one_of_its_commits() {
    let w = World::new();
    let (dir, project, id, h) = routed_with(&w, |w, h, _| set(w, h, json!({ "how": "merge" })), |_, _, _| {});
    w.hub().set_setting("owner.names", json!(["Zorvan"])).unwrap();
    let path = std::path::PathBuf::from(item(&w, &project, "Header jumps")["tree"]["path"].as_str().unwrap());
    let main = git(&dir, &["rev-parse", "HEAD"]);
    commit_in(&path, &[("Asked by Zorvan", "one\n")]);
    ends(&w, &h, &format!("Fixed.\nDONE: #{id}"));
    assert_eq!(git(&dir, &["rev-parse", "HEAD"]), main, "nothing landed");
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["finish"]["step"], "word", "{it}");
    assert!(it["latest"].as_str().unwrap_or_default().contains("\"Zorvan\""), "{it}");
}

/// #1258: a new Desk is ready at once. New Desk's setting is saved before its lead starts, nothing going to GitHub
/// unless it says so, and the lead is told to open with Cue's hello on how it runs, word for word; the window shows
/// that hello in the lead's chat at once (#1263).
#[test]
fn a_new_desk_saves_its_setting_first_and_its_lead_opens_with_how_it_runs() {
    let w = World::new();
    super::team::main_repo(&w);
    crate::logs::repos::known_now(&w.home().to_string_lossy());
    let home = w.home().to_string_lossy().to_string();
    let r = crate::desk::hub::lead::desk_start_on_lands(w.hub(), "", &home, true, Some("Fresh"), crate::hosted::Agent::Claude, None, Some(&json!({ "check": "command", "check_steps": ["[build] make"] }))).unwrap();
    let id = r["id"].as_str().unwrap().to_string();
    let set = desk_of(&w, &id)["lands"]["set"].clone();
    assert_eq!((set["push"].clone(), set["check"].clone()), (json!("never"), json!("command")), "{set}");
    let first = "Hi, I'm setting up Fresh's Desk. This is how it runs; it changes as you tell me. You can talk to me now.";
    let sent: Vec<String> = w.hosted.sent().into_iter().map(|(_, t)| t).collect();
    assert!(sent.iter().any(|t| t.contains(first) && t.contains("word for word")), "{sent:?}");
    // Its first reply is those words alone: no setting named as the settings screen or a LANDS: line names it, and
    // it's told to add nothing about them.
    let told = sent.iter().find(|t| t.contains(first)).unwrap();
    let said = told.split("nothing before or after them:\n\n").nth(1).and_then(|r| r.split("\n\nCue shows a card").next()).unwrap();
    assert_eq!(said, first, "{told}");
    // The window has those words at once, as the lead's hello, before the lead says anything.
    assert_eq!(desk_of(&w, &id)["hello"].as_str(), Some(said), "the new Desk's hello isn't in its view");
    // Under it, the settings card (#1314): its rows from the Desk's real settings.
    let card: Vec<(String, String)> = desk_of(&w, &id)["card"]["rows"].as_array().unwrap().iter().map(|r| (r["k"].as_str().unwrap().to_string(), r["v"].as_str().unwrap().to_string())).collect();
    assert_eq!(card[2], ("Checks before done".to_string(), "Your build".to_string()), "{card:?}");
    assert_eq!(card[4], ("GitHub".to_string(), "Never".to_string()), "{card:?}");
    assert_eq!(card.len(), 7, "{card:?}");
    // Its Settings: five rows, each a subject and a full-sentence answer.
    let qa: Vec<String> = desk_of(&w, &id)["lands"]["qa"].as_array().unwrap().iter().map(|r| r["q"].as_str().unwrap().to_string()).collect();
    assert_eq!(qa, ["Before an item counts as done", "When an item is done", "Sent to GitHub", "Asks you first before", "Items at the same time"]);
    assert_eq!(desk_of(&w, &id)["lands"]["qa"][0]["a"], "Cue runs your build. If it fails, the item goes back to be fixed.");
    for raw in ["push", "never", "at once", "at_once", "check_steps", "after_steps", "command", "where", "LANDS", "->", "copy"] {
        assert!(!said.to_lowercase().contains(&raw.to_lowercase()), "the new lead's first reply names {raw:?}: {said}");
    }
    assert!(told.contains("add nothing about its settings: never name them"), "{told}");
    // Ask me before is the folder's project's, not the new Desk's (#1258): New Desk saves it there.
    assert_eq!(r["workspace_project"], desk_of(&w, &id)["ask_before"]["project"], "{r}");
    // Deleted, its changes kept for Undo go with it.
    let lead = r["sid"].as_str().unwrap().to_string();
    ends(&w, &lead, "LANDS: at once -> 2 | why: the user asked");
    let undo = done_id(&w, &lead, "items at once → 2");
    assert_eq!(crate::desk::hub::lead::lands::undo_ids(&id), vec![undo.clone()]);
    // The card's row changes at once, and only it says it was yours, with that change's Undo (#1314).
    let rows = desk_of(&w, &id)["card"]["rows"].as_array().unwrap().clone();
    let at_once = rows.iter().find(|r| r["key"] == "at_once").unwrap();
    assert_eq!((at_once["v"].as_str(), at_once["said"].as_str()), (Some("2 items"), Some(undo.as_str())), "{rows:?}");
    assert!(rows.iter().filter(|r| r["key"] != "at_once").all(|r| r["said"].is_null()), "{rows:?}");
    // It keeps when and how (#1320): said to the lead. The rows its buttons set say their choices.
    assert_eq!(at_once["how"], "said", "{rows:?}");
    assert!(at_once["at"].as_u64().is_some_and(|t| t > 0), "{rows:?}");
    // And what it said before (#1734): the chat's Settings row strikes it through.
    assert_eq!(at_once["was"], "3 items", "{rows:?}");
    assert_eq!(at_once["pick"]["on"], "2", "{rows:?}");
    assert!(rows.iter().find(|r| r["key"] == "check").unwrap()["pick"].is_null(), "{rows:?}");
    // A button on the card (#1320): set at once, "you set", the lead told you changed it.
    w.hub().desk_card_set(&id, "model", "sonnet").unwrap();
    let rows = desk_of(&w, &id)["card"]["rows"].as_array().unwrap().clone();
    let model = rows.iter().find(|r| r["key"] == "model").unwrap();
    assert_eq!((model["v"].as_str(), model["how"].as_str(), model["pick"]["on"].as_str()), (Some("Sonnet"), Some("set"), Some("sonnet")), "{rows:?}");
    assert!(super::desk::sent_to(&w, &lead).iter().any(|t| t.contains("changed it themselves, in the Desk's Settings")), "the lead isn't told of your tap");
    // One that sends work off this Mac waits on its row for your yes, as when you tell the lead.
    w.hub().desk_card_set(&id, "push", "ask").unwrap();
    assert_eq!(desk_of(&w, &id)["card"]["rows"].as_array().unwrap().iter().find(|r| r["key"] == "push").unwrap()["v"], "Never");
    assert!(w.hub().desk_card_set(&id, "check", "x").is_err());
    w.hub().desk_delete(&id).unwrap();
    assert!(crate::desk::hub::lead::lands::undo_ids(&id).is_empty());
    // Given a push, it's kept.
    let r = crate::desk::hub::lead::desk_start_on_lands(w.hub(), "", &home, true, Some("Pushes"), crate::hosted::Agent::Claude, None, Some(&json!({ "push": "ask" }))).unwrap();
    assert_eq!(desk_of(&w, r["id"].as_str().unwrap())["lands"]["set"]["push"], "ask");
    // A deploy the look found isn't saved at once: the lead sets it in its first turn, on your yes (#1258).
    let r = crate::desk::hub::lead::desk_start_on_lands(w.hub(), "", &home, true, Some("Deploys"), crate::hosted::Agent::Claude, None, Some(&json!({ "after": "command", "after_steps": ["fly deploy"] }))).unwrap();
    assert_eq!(desk_of(&w, r["id"].as_str().unwrap())["lands"]["set"]["after"], "nothing");
    let sent: Vec<String> = w.hosted.sent().into_iter().map(|(_, t)| t).collect();
    assert!(sent.iter().any(|t| t.contains("LANDS: after -> command | steps: fly deploy")), "{sent:?}");
    // A setting that can't be saved: no Desk is left behind without a lead.
    assert!(crate::desk::hub::lead::desk_start_on_lands(w.hub(), "", &home, true, Some("Refused"), crate::hosted::Agent::Claude, None, Some(&json!({ "at_once": 99 }))).is_err());
    assert!(!w.hub().read(|st| st.desk.spaces.values().any(|d| d.name == "Refused")), "taken back out");
}

/// #1282: a lead on another machine goes on answering while its Yes / No card waits for you. Its replies reach its
/// chat, it's back at its prompt each time (not left "working"), and your next message goes straight to it; the card
/// stays open until you answer it.
#[test]
fn a_leads_replies_come_in_and_your_messages_go_straight_while_its_yes_no_card_waits() {
    use crate::hosted::HostedEvent;
    let w = World::new();
    super::team::main_repo(&w);
    crate::logs::repos::known_now(&w.home().to_string_lossy());
    let ssh = crate::testing::FakeSsh::new();
    ssh.host("box", crate::testing::RUNS_IT);
    crate::machines::add("box", "").unwrap();
    let home = w.home().to_string_lossy().to_string();
    let r = crate::desk::hub::lead::desk_start_on_lands(w.hub(), "", &home, true, Some("Away"), crate::hosted::Agent::Claude, None, Some(&json!({ "after": "command", "after_steps": ["fly deploy"] }))).unwrap();
    let (project, lead) = (r["id"].as_str().unwrap().to_string(), r["sid"].as_str().unwrap().to_string());
    // The lead runs on "box".
    w.hub().write(|st| {
        if let Some(s) = st.sessions.get_mut(&lead) {
            s.origin.machine = "box".into();
        }
    });
    let card = |w: &World| w.snapshot().cards_of(&lead).into_iter().find(|c| !c["tool_input"]["desk_lands"].is_null()).cloned();
    let replies = |w: &World| -> Vec<String> { w.snapshot().thread(&lead).into_iter().filter(|(role, _)| role == "agent").map(|(_, t)| t).collect() };
    let sent = |w: &World| -> Vec<String> { w.hosted.sent().into_iter().filter(|(s, _)| s == &lead).map(|(_, t)| t).collect() };
    let turn = |w: &World, text: &str, reply: &str| {
        w.hosted_says(&lead, HostedEvent::TurnStarted);
        w.hosted_says(&lead, HostedEvent::Taken { text: text.into() });
        ends(w, &lead, reply);
        w.advance(1000);
    };
    // Its first turn sets the deploy New Desk found: a Yes / No card for you.
    w.hosted_says(&lead, HostedEvent::TurnStarted);
    ends(&w, &lead, "Hi, I run this Desk.\nLANDS: after -> command | steps: fly deploy | why: New Desk found it");
    w.advance(1000);
    let ask = card(&w).expect("the deploy asked");
    // The settings card's row it changes shows it, was and to, for its Yes and No (#1314).
    let row = &ask["tool_input"]["desk_lands"]["card"];
    assert_eq!(row, &json!([{ "key": "done", "was": "Added to your project here", "to": "Added to your project here, then deployed" }]), "{ask}");
    // You write while it's open: it goes to the lead at once, and its reply comes in.
    crate::ipc::desk_send_with(w.hub(), &project, "What are these").unwrap();
    w.settle();
    assert!(sent(&w).iter().any(|t| t.contains("What are these")), "held while the card is open: {:?}", sent(&w));
    turn(&w, "What are these", "They are how this Desk runs.");
    assert!(replies(&w).iter().any(|t| t.contains("They are how this Desk runs.")), "its reply isn't in its chat: {:?}", w.snapshot().thread(&lead));
    assert_ne!(w.snapshot().state(&lead), "working", "left working after its turn ended");
    assert_eq!(card(&w).map(|c| c["id"].clone()), Some(ask["id"].clone()), "the Yes / No card closed by the reply");
    // And the next one too.
    crate::ipc::desk_send_with(w.hub(), &project, "Run two at once").unwrap();
    w.settle();
    assert!(sent(&w).iter().any(|t| t.contains("Run two at once")), "the next message held: {:?}\nstate: {}", sent(&w), w.snapshot().state(&lead));
    turn(&w, "Run two at once", "Done.");
    assert!(replies(&w).iter().any(|t| t == "Done."), "{:?}", w.snapshot().thread(&lead));
    assert_ne!(w.snapshot().state(&lead), "working");
    // Your yes still applies the deploy, and the lead's at its prompt.
    w.hub().respond(ask["id"].as_str().unwrap(), crate::model::Decision { behavior: "allow".into(), answers: Some(json!({ "q": "Yes" })), ..Default::default() });
    w.settle();
    assert_eq!(super::desk::desk(&w, &project)["lands"]["set"]["after"], "command");
    assert!(card(&w).is_none());
}
