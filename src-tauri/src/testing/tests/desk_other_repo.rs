//! An item whose code lives in another repository on this Mac (#635, desk/hub/landing/other_repo.rs):
//! `ROUTE: #<id> -> new | repo: <folder> | why: …` starts its session in that repository, gives it a copy of that
//! repository, and at its DONE lands its work on that repository's main line, the Desk's own left as it was. When that
//! repository is the add-on of the Cue the Desk builds (#1063), the item then waits for an install of that Cue.

use super::desk_commit::{ends, item, tick};
use super::desk_finish::{as_this_cue, Fake};
use super::team::{git, lead, main_repo};
use crate::desk::parse::{lines, Line};
use crate::hosted::HostedEvent;
use crate::testing::World;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A second repository beside the Desk's (its main line `main`, one commit): its main checkout.
pub(super) fn second_repo(dir: &Path) -> PathBuf {
    let repo = dir.join("second-repo");
    std::fs::create_dir_all(repo.join("app")).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["config", "user.email", "t@example.com"]);
    git(&repo, &["config", "user.name", "T"]);
    std::fs::write(repo.join("app/lib.rs"), "fn a() {}\n").unwrap();
    git(&repo, &["add", "app/lib.rs"]);
    git(&repo, &["commit", "-q", "-m", "start"]);
    std::fs::canonicalize(&repo).unwrap()
}

/// A Desk (its repository the World's) whose lead adds "Login screen" and routes it with `route` (its `{repo}` the
/// second repository's folder): (the Desk's repository, the second, project, the Desk's first session, the lead).
fn desk_routing(w: &World, route: &str) -> (PathBuf, PathBuf, String, String, String) {
    let dir = main_repo(w);
    let second = second_repo(&dir);
    desk_routing_in(w, &dir, &second, route)
}

/// `desk_routing`, its repositories made already.
pub(super) fn desk_routing_in(w: &World, dir: &Path, second: &Path, route: &str) -> (PathBuf, PathBuf, String, String, String) {
    let (dir, second) = (dir.to_path_buf(), second.to_path_buf());
    let h = lead(w, "hello");
    ends(w, &h, "Hi.");
    let project = w.snapshot().session(&h)["project"].as_str().unwrap().to_string();
    w.hub().desk_set_member(&project, &h, true).unwrap();
    let r = crate::ipc::desk_set_lead_with(w.hub(), &project, None, true).unwrap();
    let d = r["sid"].as_str().unwrap().to_string();
    w.hosted_says(&d, HostedEvent::Taken { text: "hello".into() });
    ends(w, &d, "I run the Desk now.");
    w.advance(1000);
    let route = route.replace("{repo}", &second.to_string_lossy());
    ends(w, &d, &format!("ITEM: feature | Login screen | done when: it shows\n{route}"));
    w.advance(1000);
    w.settle();
    (dir, second, project, h, d)
}

fn copy_of(it: &Value) -> PathBuf {
    PathBuf::from(it["tree"]["path"].as_str().unwrap_or_else(|| panic!("no copy: {it}")))
}

fn told(w: &World, sid: &str) -> Vec<String> {
    w.hosted.sent().into_iter().filter(|(s, _)| s == sid).map(|(_, t)| t).collect()
}

#[test]
fn the_routes_repo_is_read() {
    let got = lines("ROUTE: #12 -> new | repo: /src/app | why: its code is there");
    assert!(matches!(&got[..], [Line::Route { repo: Some(r), .. }] if r == "/src/app"), "{got:?}");
    let got = lines("ROUTE: #12 -> new | why: report the bug");
    assert!(matches!(&got[..], [Line::Route { repo: None, .. }]), "\"report\" isn't repo: {got:?}");
}

#[test]
fn a_new_session_for_an_item_in_another_repo_starts_there_and_its_done_lands_on_that_repos_main_line() {
    let w = World::new();
    let (dir, second, project, _, _) = desk_routing(&w, "ROUTE: #new -> new | repo: {repo} | why: its code is there");
    let it = item(&w, &project, "Login screen");
    let id = it["id"].as_str().unwrap().to_string();
    assert_eq!(it["in_repo"]["repo"], second.to_string_lossy().as_ref(), "{it}");
    let by = it["holder"]["sid"].as_str().unwrap_or_else(|| panic!("nobody took it: {it}")).to_string();
    let cwd = w.snapshot().session(&by)["cwd"].as_str().unwrap().to_string();
    assert_eq!(PathBuf::from(&cwd).canonicalize().unwrap(), second, "its session starts in the second repository");
    // Its copy is of the second repository, on a branch of its own from that repository's main line.
    let copy = copy_of(&it);
    assert!(copy.starts_with(&second), "a copy of the second repository: {}", copy.display());
    assert_eq!(git(&copy, &["branch", "--show-current"]).trim(), format!("desk/{id}"));
    assert!(told(&w, &by).iter().any(|t| t.contains(&copy.to_string_lossy().to_string())), "its session is told where its copy is");
    let desk_main = git(&dir, &["rev-parse", "HEAD"]);
    let second_main = git(&second, &["rev-parse", "main"]);
    std::fs::write(copy.join("app/login.rs"), "fn login() {}\n").unwrap();
    ends(&w, &by, &format!("Built.\nDONE: #{id}"));
    w.advance(1000);
    w.settle();
    // Landed on the second repository's main line, as one commit on what it was; the Desk's own untouched.
    assert_eq!(git(&dir, &["rev-parse", "HEAD"]), desk_main, "nothing on the Desk's own main line");
    assert_eq!(git(&second, &["rev-parse", "main^"]), second_main, "one commit on the second's main line");
    assert_eq!(git(&second, &["log", "-1", "--format=%s", "main"]).trim(), format!("Login screen (#{id})"));
    assert_eq!(std::fs::read_to_string(second.join("app/login.rs")).unwrap(), "fn login() {}\n", "its main checkout has it");
    let it = item(&w, &project, "Login screen");
    assert!(it["tree"].is_null() && !copy.exists(), "the copy is gone: {it}");
    assert_eq!(it["state"], "to_check", "{it}");
}

#[test]
fn a_session_given_an_item_in_another_repo_gets_a_copy_of_that_repo() {
    let w = World::new();
    let (_, second, project, h, _) = desk_routing(&w, "ROUTE: #new -> cue-teams | repo: {repo} | why: it knows logins");
    let it = item(&w, &project, "Login screen");
    assert_eq!(it["holder"]["sid"], h.as_str(), "{it}");
    let copy = copy_of(&it);
    assert!(copy.starts_with(&second), "a copy of the second repository, not the Desk's: {}", copy.display());
}

/// #1134: a stray folder where Cue would put the copy (one git reads as the main checkout, no `.git` of its own) is
/// left as it is, and the item gets its copy in the next free folder.
#[test]
fn a_stray_folder_where_the_copy_would_go_is_left_alone_and_the_copy_goes_beside_it() {
    let w = World::new();
    let dir = main_repo(&w);
    let second = second_repo(&dir);
    let stray = second.join(".claude/worktrees/desk-1");
    std::fs::create_dir_all(&stray).unwrap();
    assert_eq!(git(&stray, &["rev-parse", "--show-toplevel"]).trim(), second.to_string_lossy(), "git reads it as the main checkout");
    let (_, _, project, _, _) = desk_routing_in(&w, &dir, &second, "ROUTE: #new -> new | repo: {repo} | why: its code is there");
    let it = item(&w, &project, "Login screen");
    let id = it["id"].as_str().unwrap().to_string();
    let copy = copy_of(&it);
    assert_eq!(copy, second.join(format!(".claude/worktrees/desk-1-{id}")), "{it}");
    assert_eq!(git(&copy, &["branch", "--show-current"]).trim(), format!("desk/{id}"));
    assert!(copy.join("app/lib.rs").is_file(), "a whole copy of the second repository");
    assert!(stray.is_dir() && std::fs::read_dir(&stray).unwrap().next().is_none(), "the stray folder is left as it was");
}

#[test]
fn a_repo_that_isnt_one_is_refused_and_the_lead_told_why() {
    let w = World::new();
    let (_, _, project, _, d) = desk_routing(&w, "ROUTE: #new -> new | repo: /no/such/folder | why: there");
    let it = item(&w, &project, "Login screen");
    assert!(it["holder"].is_null() && it["in_repo"].is_null(), "not routed: {it}");
    assert!(told(&w, &d).iter().any(|t| t.contains("Refused: repo: /no/such/folder") && t.contains("isn't a folder")), "{:?}", told(&w, &d));
}

#[test]
fn a_repo_named_by_a_project_cue_doesnt_know_is_refused() {
    let w = World::new();
    let (_, _, project, _, d) = desk_routing(&w, "ROUTE: #new -> new | repo: nothing-by-that-name | why: there");
    assert!(item(&w, &project, "Login screen")["holder"].is_null(), "not routed");
    assert!(told(&w, &d).iter().any(|t| t.contains("Cue knows no repository called nothing-by-that-name")), "{:?}", told(&w, &d));
}

/// The Desk's repository made this Cue's source with a fake installer, its add-on link (`src-tauri/ext`) pointing at
/// the second repository's `app` folder, and "Login screen" routed there and done with `file` written in its copy:
/// (fake, the Desk's repository, the second, project, id).
pub(super) fn done_in_add_on(w: &World, file: &str) -> (Arc<Fake>, PathBuf, PathBuf, String, String) {
    let fake = Arc::new(Fake::default());
    w.hub().desk_set_installer(fake.clone());
    let (dir, second, project, _, _) = desk_routing(w, "ROUTE: #new -> new | repo: {repo} | why: its code is there");
    as_this_cue(&dir);
    std::os::unix::fs::symlink(second.join("app"), dir.join("src-tauri/ext")).unwrap();
    let it = item(w, &project, "Login screen");
    let id = it["id"].as_str().unwrap().to_string();
    let by = it["holder"]["sid"].as_str().unwrap().to_string();
    let copy = copy_of(&it);
    std::fs::create_dir_all(copy.join(file).parent().unwrap()).unwrap();
    std::fs::write(copy.join(file), "fn login() {}\n").unwrap();
    ends(w, &by, &format!("Built.\nDONE: #{id}"));
    w.advance(1000);
    w.settle();
    (fake, dir, second, project, id)
}

#[test]
fn an_item_landed_in_the_add_on_waits_for_an_install_of_cue_with_it_then_goes_to_check() {
    let w = World::new();
    let (fake, dir, second, project, id) = done_in_add_on(&w, "app/login.rs");
    assert_eq!(git(&second, &["log", "-1", "--format=%s", "main"]).trim(), format!("Login screen (#{id})"), "landed on the add-on's main line");
    let it = item(&w, &project, "Login screen");
    assert_eq!(it["state"], "finishing", "not to check before an install: {it}");
    assert_eq!(it["finish"]["step"], "queued", "{it}");
    assert_eq!(PathBuf::from(it["finish"]["repo"].as_str().unwrap()).canonicalize().unwrap(), dir.canonicalize().unwrap(), "Cue is what's installed");
    let addon_head = git(&second, &["rev-parse", "main"]).trim().to_string();
    assert_eq!(it["finish"]["addon"], addon_head, "the install has to have the add-on's new tip");
    w.hub().desk_item_act(&id, "install_now", "").unwrap();
    w.settle();
    let started = fake.started();
    assert_eq!(started.len(), 1, "{started:?}");
    assert_eq!(PathBuf::from(&started[0].0).canonicalize().unwrap(), dir.canonicalize().unwrap());
    fake.runs(git(&dir, &["rev-parse", "HEAD"]).trim());
    fake.goes("installed", "");
    tick(&w);
    assert_ne!(item(&w, &project, "Login screen")["state"], "to_check", "not until the running Cue has the add-on's commit");
    fake.runs(&addon_head);
    tick(&w);
    assert_eq!(item(&w, &project, "Login screen")["state"], "to_check");
}

#[test]
fn an_item_landed_in_the_add_ons_repo_outside_what_the_app_builds_goes_to_check_with_no_install() {
    let w = World::new();
    let (fake, _, _, project, _) = done_in_add_on(&w, "docs/login.md");
    assert_eq!(item(&w, &project, "Login screen")["state"], "to_check");
    assert!(fake.started().is_empty(), "nothing installed: {:?}", fake.started());
}

/// What a stopped call's hook was told: why.
fn denied(ask: Option<crate::testing::Ask>) -> String {
    let told: Value = ask.expect("stopped").told().expect("answered at once");
    assert_eq!(told["behavior"], "deny", "{told}");
    told["message"].as_str().unwrap().to_string()
}

/// "Login screen" routed first to a new session in the Desk's own repository, which took it (a copy of that
/// repository its own) and had its first turn: (the Desk's repository, the second, project, lead, item, its holder).
fn at_work_in_the_desks_repo(w: &World) -> (PathBuf, PathBuf, String, String, String, String) {
    let (dir, second, project, _, d) = desk_routing(w, "ROUTE: #new -> new | why: its code is here");
    let it = item(w, &project, "Login screen");
    let id = it["id"].as_str().unwrap().to_string();
    let by = it["holder"]["sid"].as_str().unwrap_or_else(|| panic!("nobody took it: {it}")).to_string();
    assert!(copy_of(&it).starts_with(dir.canonicalize().unwrap()) && !copy_of(&it).starts_with(&second), "a copy of the Desk's repository: {it}");
    ends(w, &by, "On it.");
    w.advance(1000);
    (dir, second, project, d, id, by)
}

/// The item's new holder after a reroute: its folder, where its copy is, and whether it was told to work there.
fn rerouted_to(w: &World, project: &str, was: &str) -> (String, PathBuf, PathBuf) {
    let it = item(w, project, "Login screen");
    let by = it["holder"]["sid"].as_str().unwrap_or_else(|| panic!("nobody took it: {it}")).to_string();
    assert_ne!(by, was, "a new session took it: {it}");
    let cwd = PathBuf::from(w.snapshot().session(&by)["cwd"].as_str().unwrap()).canonicalize().unwrap();
    let copy = copy_of(&it);
    assert!(told(w, &by).iter().any(|t| t.contains(&copy.to_string_lossy().to_string())), "its session is told where its copy is: {:?}", told(w, &by));
    (by, cwd, copy)
}

#[test]
fn an_item_with_an_empty_copy_routed_to_another_repo_lets_it_go_and_starts_with_a_copy_of_that_repo() {
    let w = World::new();
    let (_, second, project, d, id, by) = at_work_in_the_desks_repo(&w);
    let old = copy_of(&item(&w, &project, "Login screen"));
    ends(&w, &d, &format!("ROUTE: #{id} -> new | repo: {} | why: its code is there", second.display()));
    w.advance(1000);
    w.settle();
    let (h, cwd, copy) = rerouted_to(&w, &project, &by);
    // Where it starts, its copy and where it may edit are all the second repository.
    assert_eq!(cwd, second, "it starts in the second repository");
    assert!(copy.starts_with(&second), "its copy is of the second repository: {}", copy.display());
    assert_eq!(git(&copy, &["branch", "--show-current"]).trim(), format!("desk/{id}"));
    assert!(!old.exists(), "its empty copy of the Desk's repository is gone: {}", old.display());
    let s = w.session(&h).in_folder(&second);
    assert!(s.guard_tool("Edit", json!({ "file_path": copy.join("app/lib.rs") })).is_none(), "it edits in its copy");
    let why = denied(s.guard_tool("Edit", json!({ "file_path": second.join("app/lib.rs") })));
    assert!(why.contains(&copy.to_string_lossy().to_string()), "not in the second's main checkout: {why}");
    assert!(told(&w, &d).iter().any(|t| t.contains(&format!("#{id}'s copy of")) && t.contains("was let go")), "the lead is told: {:?}", told(&w, &d));
    let it = item(&w, &project, "Login screen");
    assert_eq!(it["in_repo"]["repo"], second.to_string_lossy().as_ref(), "{it}");
    assert_eq!(it["on_machine"]["machine"], "", "it starts on this Mac: {it}");
}

#[test]
fn an_item_whose_copy_has_work_isnt_routed_to_another_repo() {
    let w = World::new();
    let (_, second, project, d, id, by) = at_work_in_the_desks_repo(&w);
    let old = copy_of(&item(&w, &project, "Login screen"));
    std::fs::write(old.join("README"), "changed\n").unwrap();
    ends(&w, &d, &format!("ROUTE: #{id} -> new | repo: {} | why: its code is there", second.display()));
    w.advance(1000);
    w.settle();
    let it = item(&w, &project, "Login screen");
    assert_eq!(it["holder"]["sid"], by.as_str(), "it stays with its holder: {it}");
    assert!(it["in_repo"].is_null() && copy_of(&it) == old && old.join("README").exists(), "and in its copy, its work there: {it}");
    assert!(told(&w, &d).iter().any(|t| t.contains("Refused:") && t.contains("has work in it") && t.contains("TAKE COPY")), "the lead is told why: {:?}", told(&w, &d));
}

#[test]
fn a_repo_named_by_its_project_is_found_and_its_session_starts_there() {
    let w = World::new();
    let dir = main_repo(&w);
    let second = second_repo(&dir);
    // A session of the second repository's project, so Cue knows a folder of it.
    let opts = crate::ipc::StartOpts { hosted: true, perm: "auto".into(), ..Default::default() };
    let r = crate::ipc::start_session_with(w.hub(), "claude", &second.to_string_lossy(), "hi", "other", &opts).unwrap();
    let other = r["session_id"].as_str().unwrap().to_string();
    ends(&w, &other, "Hi.");
    let name = w.snapshot().session(&other)["project"].as_str().unwrap().to_string();
    let (_, _, project, _, d) = desk_routing_in(&w, &dir, &second, &format!("ROUTE: #new -> new | repo: {name} | why: its code is there"));
    let it = item(&w, &project, "Login screen");
    assert_eq!(it["in_repo"]["repo"], second.to_string_lossy().as_ref(), "{it} / {:?}", told(&w, &d));
    let by = it["holder"]["sid"].as_str().unwrap_or_else(|| panic!("nobody took it: {it}")).to_string();
    assert_eq!(PathBuf::from(w.snapshot().session(&by)["cwd"].as_str().unwrap()).canonicalize().unwrap(), second);
    assert!(copy_of(&it).starts_with(&second), "{it}");
}

#[test]
fn a_new_session_for_an_item_routed_to_another_repo_doesnt_start_when_that_checkout_cant_be_used() {
    let w = World::new();
    let (dir, second, project, _, id, _) = at_work_in_the_desks_repo(&w);
    let second_s = second.to_string_lossy().to_string();
    // It holds a copy of the Desk's repository: a session in the second would edit one and start in the other.
    let why = w.hub().in_repo_start_dir(&id, &second_s).unwrap_err();
    assert!(why.contains("holds a copy of") && why.contains(&second_s), "{why}");
    let it = item(&w, &project, "Login screen");
    assert!(copy_of(&it).starts_with(dir.canonicalize().unwrap()));
    // A folder that's a worktree, not a repository's main checkout.
    let worktree = second.join(".claude/worktrees/other");
    git(&second, &["worktree", "add", "-q", "-b", "other", &worktree.to_string_lossy()]);
    assert!(w.hub().in_repo_start_dir("nothing", &worktree.to_string_lossy()).unwrap_err().contains("isn't its repository's main checkout"));
    assert!(w.hub().in_repo_start_dir("nothing", &second_s).is_ok());
}

#[test]
fn copy_says_its_pending_then_ready_or_why_not() {
    let w = World::new();
    let (_, second, project, d, id, by) = at_work_in_the_desks_repo(&w);
    // Its copy of the Desk's repository taken back: it's new again, nobody has it.
    ends(&w, &d, &format!("TAKE COPY: #{id} | why: its work goes in the second repository"));
    w.advance(1000);
    let it = item(&w, &project, "Login screen");
    assert!(it["tree"].is_null() && it["holder"].is_null(), "{it}");
    ends(&w, &d, &format!("COPY: #{id} | in: {} | branch: login | why: its code is there", second.display()));
    w.advance(1000);
    assert!(told(&w, &d).iter().any(|t| t.contains(&format!("#{id} gets its copy of")) && t.contains("nobody has it yet")), "pending, and what starts it: {:?}", told(&w, &d));
    ends(&w, &d, &format!("ROUTE: #{id} -> {} | why: carry on", w.snapshot().session(&by)["name"].as_str().unwrap_or("cue-teams")));
    w.advance(1000);
    w.settle();
    let it = item(&w, &project, "Login screen");
    let copy = copy_of(&it);
    assert!(copy.starts_with(&second) && git(&copy, &["branch", "--show-current"]).trim() == "login", "{it}");
    assert!(told(&w, &d).iter().any(|t| t.contains(&format!("Desk item #{id}: its copy of")) && t.contains("is ready at") && t.contains(&copy.to_string_lossy().to_string())), "made: {:?}", told(&w, &d));
}

#[test]
fn a_copy_that_cant_be_made_is_said_to_the_lead() {
    let w = World::new();
    let (_, second, project, d, id, _) = at_work_in_the_desks_repo(&w);
    ends(&w, &d, &format!("TAKE COPY: #{id} | why: its work goes in the second repository"));
    w.advance(1000);
    // Its branch is out in another folder already, so git can't make a copy on it.
    git(&second, &["branch", "busy"]);
    git(&second, &["worktree", "add", "-q", &second.join("../busy-out").to_string_lossy(), "busy"]);
    ends(&w, &d, &format!("COPY: #{id} | in: {} | branch: busy | why: its code is there\nROUTE: #{id} -> new | why: carry on", second.display()));
    w.advance(1000);
    w.settle();
    let it = item(&w, &project, "Login screen");
    assert!(it["tree"].is_null(), "{it}");
    assert!(told(&w, &d).iter().any(|t| t.contains(&format!("Desk item #{id}: Cue couldn't make its copy of"))), "failed, said: {:?}", told(&w, &d));
}

// On another machine (#1182): `| on: <machine> | in: <the repository's clone there>` starts the item there, in a copy
// of its own of that clone, and its DONE lands on the repository's main line here. The folder is kept for the
// repository, not the Desk, and a later route of the item to the machine needs no `repo:` again.

/// Machine "box" (its git run in place) with a clone of `second` in it: the clone.
pub(super) fn second_on_box(w: &World, second: &Path) -> (PathBuf, crate::testing::FakeSsh) {
    let ssh = crate::testing::FakeSsh::new();
    ssh.host("box", crate::testing::RUNS_IT);
    crate::machines::add("box", "").unwrap();
    let there = second.parent().unwrap().join("second-there");
    git(second, &["clone", "-q", &second.to_string_lossy(), &there.to_string_lossy()]);
    git(&there, &["config", "user.email", "t@example.com"]);
    git(&there, &["config", "user.name", "T"]);
    (std::fs::canonicalize(&there).unwrap(), ssh)
}

/// Item `id`'s holder and the folder it works in.
pub(super) fn holder_in(w: &World, project: &str, title: &str) -> (String, String, PathBuf) {
    let it = item(w, project, title);
    let id = it["id"].as_str().unwrap().to_string();
    let h = it["holder"]["sid"].as_str().unwrap_or_else(|| panic!("nobody took it: {it}")).to_string();
    let (m, cwd) = w.hub().read(|st| st.sessions.get(&h).map(|s| (s.origin.machine.clone(), s.origin.cwd.clone()))).unwrap_or_default();
    assert_eq!(m, "box", "started on box: {it}");
    (id, h, std::fs::canonicalize(cwd).unwrap())
}

#[test]
fn an_item_in_another_repo_routed_to_a_machine_starts_in_that_repos_clone_there_and_lands_on_its_main_here() {
    let w = World::new();
    let dir = main_repo(&w);
    let second = second_repo(&dir);
    let (there, _ssh) = second_on_box(&w, &second);
    let route = format!("ROUTE: #new -> new | repo: {{repo}} | on: box | in: {} | why: its code is there", there.display());
    let (dir, second, project, _, _) = desk_routing_in(&w, &dir, &second, &route);
    let (id, h, cwd) = holder_in(&w, &project, "Login screen");
    assert_eq!(cwd, there.join(format!(".claude/worktrees/desk-{id}")), "a copy of its own in the second repository's clone there");
    assert_eq!(git(&cwd, &["symbolic-ref", "--short", "HEAD"]).trim(), format!("desk/{id}"));
    assert!(cwd.join("app/lib.rs").exists(), "the second repository's files, not the Desk's");
    // Kept for the repository there, not as the Desk's clone.
    let it = item(&w, &project, "Login screen");
    let repo_project = it["in_repo"]["project"].as_str().unwrap().to_string();
    assert_eq!(crate::desk::machine_pref::of(&repo_project).folder("box"), Some(there.to_string_lossy().as_ref()), "{it}");
    assert_eq!(crate::desk::machine_pref::of(&project).folder("box"), None, "the Desk's own folder there is left unset");
    let (desk_main, second_main) = (git(&dir, &["rev-parse", "HEAD"]), git(&second, &["rev-parse", "main"]));
    std::fs::write(cwd.join("app/login.rs"), "fn login() {}\n").unwrap();
    git(&cwd, &["add", "app/login.rs"]);
    git(&cwd, &["commit", "-q", "-m", "login"]);
    let sha = git(&cwd, &["rev-parse", "HEAD"]).trim().to_string();
    ends(&w, &h, &format!("Built.\nDONE: #{id} | branch: desk/{id} | commit: {sha}"));
    w.advance(1000);
    w.settle();
    assert_eq!(git(&dir, &["rev-parse", "HEAD"]), desk_main, "nothing on the Desk's own main line");
    assert_eq!(git(&second, &["rev-parse", "main^"]), second_main, "one commit on the second's main line");
    assert_eq!(std::fs::read_to_string(second.join("app/login.rs")).unwrap(), "fn login() {}\n", "its main checkout has it");
    assert_eq!(item(&w, &project, "Login screen")["state"], "to_check");
}

#[test]
fn an_item_already_in_another_repo_routed_to_a_machine_starts_in_that_repos_clone_not_the_desks() {
    let w = World::new();
    let dir = main_repo(&w);
    let second = second_repo(&dir);
    let (there, _ssh) = second_on_box(&w, &second);
    // Filed, not routed yet; an earlier route tied it to the second repository on this Mac (as #1180 was).
    let (_, second, project, _, d) = desk_routing_in(&w, &dir, &second, "");
    let id = item(&w, &project, "Login screen")["id"].as_str().unwrap().to_string();
    let r = crate::desk::InRepo { repo: second.to_string_lossy().to_string(), project: crate::model::project_at(&second.to_string_lossy(), "") };
    w.hub().write(|st| st.desk.item_mut(&id).unwrap().in_repo = Some(r.clone()));
    // The Desk's own clone on box is another folder: never where this item starts.
    crate::desk::machine_pref::remember(&project, "box", "/elsewhere");
    ends(&w, &d, &format!("ROUTE: #{id} -> new | on: box | in: {} | why: room there", there.display()));
    w.advance(1000);
    w.settle();
    let it = item(&w, &project, "Login screen");
    assert!(it["start_failed"].as_str().unwrap_or("").is_empty(), "it starts: {it}");
    let (_, _, cwd) = holder_in(&w, &project, "Login screen");
    assert_eq!(cwd, there.join(format!(".claude/worktrees/desk-{id}")), "in the second repository's clone there");
    assert_eq!(crate::desk::machine_pref::of(&project).folder("box"), Some("/elsewhere"), "the Desk's folder there stays");
}

#[test]
fn an_item_in_another_repo_routed_to_a_machine_with_no_clone_known_there_is_refused_with_how_to_name_it() {
    let w = World::new();
    let dir = main_repo(&w);
    let second = second_repo(&dir);
    let (_there, _ssh) = second_on_box(&w, &second);
    let (_, _, project, _, d) = desk_routing_in(&w, &dir, &second, "");
    crate::desk::machine_pref::remember(&project, "box", "/elsewhere");
    let id = item(&w, &project, "Login screen")["id"].as_str().unwrap().to_string();
    ends(&w, &d, &format!("ROUTE: #{id} -> new | repo: {} | on: box | why: room there", second.display()));
    w.advance(1000);
    w.settle();
    let it = item(&w, &project, "Login screen");
    assert!(it["holder"].is_null() && it["in_repo"].is_null(), "not routed: {it}");
    let said = told(&w, &d).join("\n");
    assert!(said.contains("Cue doesn't know where its clone is on box") && said.contains("| in: <the folder of"), "{said}");
}

/// #1270: a session on a machine working an item routed to another repository is checked by its Desk's Ask me before,
/// as its instructions say, not by that repository's own (which asked about every file deleted there). A session in
/// that repository on no Desk item still goes by the repository's.
#[test]
fn an_item_in_another_repo_on_a_machine_is_checked_by_its_desks_ask_me_before_not_that_repos() {
    let w = World::new();
    let dir = main_repo(&w);
    let second = second_repo(&dir);
    // Its clone on box named as it is here, as a machine's usually is: the folder's name there is that repository's.
    let ssh = crate::testing::FakeSsh::new();
    ssh.host("box", crate::testing::RUNS_IT);
    crate::machines::add("box", "").unwrap();
    let there = dir.join("box").join(second.file_name().unwrap());
    std::fs::create_dir_all(there.parent().unwrap()).unwrap();
    git(&second, &["clone", "-q", &second.to_string_lossy(), &there.to_string_lossy()]);
    let route = format!("ROUTE: #new -> new | repo: {{repo}} | on: box | in: {} | why: its code is there", there.display());
    let (_, second, project, _, _) = desk_routing_in(&w, &dir, &second, &route);
    let (id, h, cwd) = holder_in(&w, &project, "Login screen");
    // The second repository has a Desk of its own that asks before deleting files; the item's Desk doesn't.
    let other = crate::model::project_at(&second.to_string_lossy(), "");
    assert_ne!(other, project);
    w.hub().write(|st| st.desk.lead.insert(other.clone(), crate::desk::Lead { sid: "other-lead".into(), name: "other".into(), ..Default::default() }));
    w.hub().ask_before_set(&project, Some(&["main".into(), "release".into()])).unwrap();
    w.hub().ask_before_set(&other, Some(&["main".into(), "release".into(), "data".into()])).unwrap();
    w.settle();
    let s = w.session(&h).on_machine("box").in_folder(&cwd);
    let branch = format!("desk/{id}");
    for plain in ["rm -rf ./build ./.last_build", "npm ci >| .npmci.log 2>&1; tail -3 .npmci.log; rm .npmci.log"] {
        assert!(s.guard_bash(plain, &branch).is_none(), "its Desk doesn't ask before deleting: {plain}");
    }
    assert!(s.guard_bash("git push origin main", &branch).is_some(), "a push to main still waits");
    assert!(s.guard_bash("scripts/release.sh 1.0 \"notes\"", &branch).is_some(), "a release still waits");
    // A session of the second repository's own, holding nothing: that repository's setting.
    let own = w.session("own-session").in_folder(&second);
    assert!(own.guard_bash("rm -rf ./app", "main").is_some(), "the repository's own Desk asks before deleting");
}
