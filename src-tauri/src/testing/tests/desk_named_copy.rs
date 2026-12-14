//! An item at work in the add-on's own repository, on a branch the lead names (#557, desk/hub/landing/named_copy.rs):
//! `COPY: #<id> | in: add-on | branch: loops-d` gives it a copy of that repository on that branch as it starts; its
//! holder's edits there pass; at its DONE its work is committed on that branch, which stays. In the add-on's
//! repository (#565) the branch is then merged into the add-on's main line and Cue installed with it, to check once
//! the running Cue has that add-on commit; in a repository named by its folder nothing goes to a main line.

use super::desk_commit::{ends, item, tick};
use super::desk_finish::{as_this_cue, sent_to, Fake};
use super::team::{git, lead, main_repo};
use crate::desk::parse::{lines, Line};
use crate::hosted::HostedEvent;
use crate::testing::World;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// An add-on repository beside the World's (its main line `main`, one commit), linked from `src-tauri/ext` as Cue's
/// add-on is: its main checkout.
fn add_on(dir: &Path) -> PathBuf {
    let repo = dir.join("addon-repo");
    std::fs::create_dir_all(repo.join("mac")).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["config", "user.email", "t@example.com"]);
    git(&repo, &["config", "user.name", "T"]);
    std::fs::write(repo.join("mac/lib.rs"), "fn a() {}\n").unwrap();
    git(&repo, &["add", "mac/lib.rs"]);
    git(&repo, &["commit", "-q", "-m", "start"]);
    std::fs::create_dir_all(dir.join("src-tauri")).unwrap();
    std::os::unix::fs::symlink(repo.join("mac"), dir.join("src-tauri/ext")).unwrap();
    std::fs::canonicalize(&repo).unwrap()
}

/// How the lead's COPY line names the repository: "add-on", the add-on's folder, another repository's folder (one
/// beside it, not linked), or no COPY line at all.
#[derive(Clone, Copy, PartialEq)]
enum Named {
    AddOn,
    AddOnFolder,
    Other,
    /// The Desk's own repository (Cue's, as #1676's was): kept off its main line all the same.
    Own,
    NoCopy,
}

/// A Desk whose lead adds "Loops band", gives it a copy of the add-on on `loops-d` and routes it: (cue's repository,
/// the add-on's, project, item id, holder, the lead). `before` runs on the add-on before the lead's turn.
fn routed(w: &World, before: impl Fn(&Path)) -> (PathBuf, PathBuf, String, String, String, String) {
    routed_in(w, Named::AddOn, before)
}

/// `routed`, the COPY line naming its repository as `named` says. With `Named::Other` the second is that repository.
fn routed_in(w: &World, named: Named, before: impl Fn(&Path)) -> (PathBuf, PathBuf, String, String, String, String) {
    let dir = main_repo(w);
    let addon = add_on(&dir);
    let addon = match named {
        Named::Other => other_repo(&dir),
        Named::Own => std::fs::canonicalize(&dir).unwrap(),
        _ => addon,
    };
    before(&addon);
    let copy = match named {
        Named::AddOn => "COPY: #new | in: add-on | branch: loops-d | why: it's add-on work\n".to_string(),
        Named::AddOnFolder | Named::Other | Named::Own => format!("COPY: #new | in: {} | branch: loops-d | why: it's add-on work\n", addon.display()),
        Named::NoCopy => String::new(),
    };
    let h = lead(w, "hello");
    ends(w, &h, "Hi.");
    let project = w.snapshot().session(&h)["project"].as_str().unwrap().to_string();
    w.hub().desk_set_member(&project, &h, true).unwrap();
    let r = crate::ipc::desk_set_lead_with(w.hub(), &project, None, true).unwrap();
    let d = r["sid"].as_str().unwrap().to_string();
    w.hosted_says(&d, HostedEvent::Taken { text: "hello".into() });
    ends(w, &d, "I run the Desk now.");
    w.advance(1000);
    ends(w, &d, &format!("ITEM: task | Loops band | done when: it shows\n{copy}ROUTE: #new -> cue-teams | why: it knows Loops"));
    w.advance(1000);
    let id = item(w, &project, "Loops band")["id"].as_str().unwrap().to_string();
    (dir, addon, project, id, h, d)
}

/// A repository beside the World's that isn't Cue's add-on (its main line `main`, one commit): its main checkout.
fn other_repo(dir: &Path) -> PathBuf {
    let repo = dir.join("other-repo");
    std::fs::create_dir_all(repo.join("mac")).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["config", "user.email", "t@example.com"]);
    git(&repo, &["config", "user.name", "T"]);
    std::fs::write(repo.join("mac/lib.rs"), "fn a() {}\n").unwrap();
    git(&repo, &["add", "mac/lib.rs"]);
    git(&repo, &["commit", "-q", "-m", "start"]);
    std::fs::canonicalize(&repo).unwrap()
}

fn copy_of(it: &Value) -> PathBuf {
    PathBuf::from(it["tree"]["path"].as_str().unwrap_or_else(|| panic!("no copy: {it}")))
}

#[test]
fn the_copy_line_is_read() {
    let got = lines("COPY: #12 | in: add-on | branch: loops-d | why: Loops lives there");
    assert_eq!(got, [Line::Copy { id: "12".into(), repo: "add-on".into(), branch: "loops-d".into(), why: "Loops lives there".into() }]);
    assert!(lines("COPY: #12 | in: add-on | branch: -x").is_empty(), "not a branch name");
    assert!(lines("COPY: #12 | in: add-on | branch: a b").is_empty(), "not a branch name");
    assert!(lines("COPY: #12 | branch: loops-d").is_empty(), "no repository");
}

#[test]
fn an_item_given_a_copy_of_the_add_on_works_there_on_its_branch_and_isnt_stopped() {
    let w = World::new();
    let (dir, addon, project, id, h, _) = routed(&w, |_| {});
    let it = item(&w, &project, "Loops band");
    let copy = copy_of(&it);
    assert!(copy.starts_with(&addon), "a copy of the add-on's repository: {}", copy.display());
    assert_eq!(git(&copy, &["branch", "--show-current"]).trim(), "loops-d");
    assert_eq!(git(&copy, &["rev-parse", "HEAD"]), git(&addon, &["rev-parse", "main"]), "a new branch, from its main line");
    let told: Vec<String> = w.hosted.sent().into_iter().filter(|(s, t)| *s == h && t.contains(&format!("Desk item #{id}"))).map(|(_, t)| t).collect();
    assert!(told.iter().any(|t| t.contains(&copy.to_string_lossy().to_string()) && t.contains("on loops-d as one commit")), "{told:?}");
    let s = w.session(&h).in_folder(&dir);
    let c = copy.to_string_lossy().to_string();
    assert!(s.guard_tool("Edit", json!({ "file_path": format!("{c}/mac/lib.rs") })).is_none(), "an edit in its copy passes");
    assert!(s.guard_tool("Bash", json!({ "command": format!("cd {c} && git add -A && git commit -m wip") })).is_none(), "and git there");
    let told: Value = s.guard_tool("Edit", json!({ "file_path": addon.join("mac/lib.rs") })).expect("stopped").told().unwrap();
    assert_eq!(told["behavior"], "deny", "the add-on's main checkout isn't its copy: {told}");
    assert!(told["message"].as_str().unwrap().contains("commits it on its branch"), "{told}");
}

#[test]
fn done_in_a_repository_named_by_its_folder_commits_its_work_on_the_named_branch_and_nothing_on_main() {
    let w = World::new();
    let (dir, addon, project, id, h, _) = routed_in(&w, Named::Other, |_| {});
    let copy = copy_of(&item(&w, &project, "Loops band"));
    let cue_main = git(&dir, &["rev-parse", "HEAD"]);
    let addon_main = git(&addon, &["rev-parse", "main"]);
    std::fs::write(copy.join("mac/a.rs"), "a\n").unwrap();
    git(&copy, &["add", "mac/a.rs"]);
    git(&copy, &["commit", "-q", "-m", "wip"]);
    std::fs::write(copy.join("mac/b.rs"), "b\n").unwrap();
    ends(&w, &h, &format!("Built.\nDONE: #{id}"));
    assert_eq!(git(&dir, &["rev-parse", "HEAD"]), cue_main, "nothing on Cue's main line");
    assert_eq!(git(&addon, &["rev-parse", "main"]), addon_main, "nor the add-on's");
    assert_eq!(git(&addon, &["log", "-1", "--format=%s", "loops-d"]).trim(), format!("Loops band (#{id})"));
    assert_eq!(git(&addon, &["diff", "--name-only", "main", "loops-d"]).trim(), "mac/a.rs\nmac/b.rs");
    let it = item(&w, &project, "Loops band");
    assert_eq!(it["state"], "to_check", "{it}");
    assert!(it["tree"].is_null() && !copy.exists(), "the copy is gone");
    assert!(!git(&addon, &["branch", "--list", "loops-d"]).trim().is_empty(), "its branch stays");
    let commits: Vec<&str> = it["commit"].as_str().unwrap().split_whitespace().collect();
    assert_eq!(commits.len(), 2, "its own commit and the one for what wasn't committed: {it}");
    let diff = w.hub().desk_item_diff(&id).unwrap();
    let diff = diff["diff"].as_str().unwrap();
    assert!(diff.contains("mac/a.rs") && diff.contains("mac/b.rs"), "its Files changed show it: {diff}");
}

/// #1676/#1687: an item given a copy of the Desk's own repository on a named branch, sent back after its first DONE,
/// got a plain copy on desk/<id> its second round (its first DONE had dropped what the lead asked), so that DONE
/// landed on main and was pushed. Every round now works on the named branch, and main never gets it.
#[test]
fn an_item_kept_on_its_branch_stays_there_when_sent_back_and_done_again() {
    let w = World::new();
    let (dir, own, project, id, h, d) = routed_in(&w, Named::Own, |_| {});
    let main = git(&dir, &["rev-parse", "HEAD"]);
    // Files the World's repository doesn't ignore: a.txt the first round, b.txt the second.
    let round = |n: &str| {
        let it = item(&w, &project, "Loops band");
        assert_eq!(it["tree"]["branch"], "loops-d", "round {n}: its copy is on the branch the lead named: {it}");
        let copy = copy_of(&it);
        std::fs::write(copy.join(format!("{n}.txt")), format!("{n}\n")).unwrap();
        w.advance(1000);
        ends(&w, &h, &format!("Round {n}.\nDONE: #{id}\nCHECK: #{id} | Nothing to try: a test shows it"));
        let it = item(&w, &project, "Loops band");
        assert_eq!(it["state"], "to_check", "round {n}: {it}");
        assert_eq!(git(&dir, &["rev-parse", "HEAD"]), main, "round {n}: nothing on main");
        assert_eq!(git(&own, &["rev-parse", "main"]), main, "round {n}: nor on the main line's branch");
    };
    round("a");
    // The lead's Desk says it stays there.
    crate::ipc::desk_send_with(w.hub(), &project, "how is it").unwrap();
    w.settle();
    let to_lead = sent_to(&w, &d);
    assert!(to_lead.iter().any(|m| m.contains(&format!("- #{id} ")) && m.contains("stays on branch loops-d, never main")), "{to_lead:?}");
    ends(&w, &d, "Noted.");
    w.hub().desk_item_act(&id, "send_back", "It still flickers").unwrap();
    w.settle();
    let back = sent_to(&w, &h).into_iter().rev().find(|t| t.contains(&format!("Desk item #{id}"))).expect("sent back");
    assert!(back.contains("branch loops-d") && back.contains("nothing goes to a main line"), "told it stays on its branch: {back}");
    w.advance(1000);
    w.hosted_says(&h, HostedEvent::Taken { text: back });
    w.settle();
    round("b");
    assert_eq!(git(&own, &["diff", "--name-only", "main", "loops-d"]).trim(), "a.txt\nb.txt", "both rounds on its branch");
}

#[test]
fn a_branch_that_has_work_already_is_where_its_copy_starts() {
    let w = World::new();
    let (_, addon, project, _, _, _) = routed(&w, |addon| {
        git(addon, &["switch", "-q", "-c", "loops-d"]);
        std::fs::write(addon.join("mac/loops.rs"), "earlier\n").unwrap();
        git(addon, &["add", "mac/loops.rs"]);
        git(addon, &["commit", "-q", "-m", "earlier Loops work"]);
        git(addon, &["switch", "-q", "main"]);
    });
    let copy = copy_of(&item(&w, &project, "Loops band"));
    assert_eq!(git(&copy, &["rev-parse", "HEAD"]), git(&addon, &["rev-parse", "loops-d"]));
    assert_eq!(std::fs::read_to_string(copy.join("mac/loops.rs")).unwrap(), "earlier\n");
}

#[test]
fn an_item_that_has_a_copy_of_cue_already_is_told_to_give_it_back_first() {
    let w = World::new();
    let (_, _, project, id, _, d) = routed(&w, |_| {});
    // Its copy of the add-on asked again, the same: nothing changes.
    ends(&w, &d, &format!("COPY: #{id} | in: add-on | branch: loops-d | why: again"));
    w.advance(2000);
    w.settle();
    assert_eq!(item(&w, &project, "Loops band")["tree"]["branch"], "loops-d");
    // Another branch: refused, with what to do.
    ends(&w, &d, &format!("COPY: #{id} | in: add-on | branch: loops-e | why: other"));
    w.advance(2000);
    w.settle();
    let to_lead: Vec<String> = w.hosted.sent().into_iter().filter(|(s, _)| *s == d).map(|(_, t)| t).collect();
    assert!(to_lead.iter().any(|t| t.contains(&format!("#{id} got no copy: it has one already")) && t.contains("TAKE COPY")), "{to_lead:?}");
}

/// The World as Cue's own source with a fake installer, and the add-on item routed: `routed`'s, and the installer.
fn routed_in_cue(w: &World) -> (Arc<Fake>, PathBuf, PathBuf, String, String, String) {
    routed_in_cue_as(w, Named::AddOn)
}

/// `routed_in_cue`, the COPY line as `named` says.
fn routed_in_cue_as(w: &World, named: Named) -> (Arc<Fake>, PathBuf, PathBuf, String, String, String) {
    let fake = Arc::new(Fake::default());
    w.hub().desk_set_installer(fake.clone());
    let (dir, addon, project, id, h, _) = routed_in(w, named, |_| {});
    as_this_cue(&dir);
    (fake, dir, addon, project, id, h)
}

#[test]
fn done_on_the_add_on_merges_its_branch_into_the_add_ons_main_line_and_installs_cue_with_it() {
    let w = World::new();
    let (fake, dir, addon, project, id, h) = routed_in_cue(&w);
    let copy = copy_of(&item(&w, &project, "Loops band"));
    let addon_main = git(&addon, &["rev-parse", "main"]);
    std::fs::write(copy.join("mac/loops.rs"), "band\n").unwrap();
    ends(&w, &h, &format!("Built.\nDONE: #{id}"));
    // On the add-on's main line, as a merge of its branch; its branch and its commit kept.
    assert_eq!(std::fs::read_to_string(addon.join("mac/loops.rs")).unwrap(), "band\n", "the add-on's main checkout has it");
    assert_eq!(git(&addon, &["rev-parse", "main^1"]), addon_main, "a merge onto the main line as it was");
    assert_eq!(git(&addon, &["rev-parse", "main^2"]), git(&addon, &["rev-parse", "loops-d"]));
    assert_eq!(git(&addon, &["log", "-1", "--format=%s", "loops-d"]).trim(), format!("Loops band (#{id})"));
    let it = item(&w, &project, "Loops band");
    assert!(it["tree"].is_null() && !copy.exists(), "the copy is gone: {it}");
    for c in it["commit"].as_str().unwrap().split_whitespace() {
        assert!(git(&addon, &["branch", "--contains", c, "--format=%(refname:short)"]).lines().any(|b| b.trim() == "main"), "{c} is on the add-on's main line");
    }
    // The landing check counts it as landed: nothing left off a main line.
    assert_eq!(w.hub().desk_unlanded(&id), 0);
    // Queued for an install of the Cue it's built into, the add-on's new tip what that install has to have.
    assert_eq!(it["state"], "finishing", "{it}");
    assert_eq!(it["finish"]["step"], "queued", "{it}");
    assert_eq!(PathBuf::from(it["finish"]["repo"].as_str().unwrap()).canonicalize().unwrap(), dir.canonicalize().unwrap());
    let addon_head = git(&addon, &["rev-parse", "main"]).trim().to_string();
    assert_eq!(it["finish"]["addon"], addon_head);
    w.hub().desk_item_act(&id, "install_now", "").unwrap();
    w.settle();
    let started = fake.started();
    assert_eq!(started.len(), 1, "{started:?}");
    assert_eq!(PathBuf::from(&started[0].0).canonicalize().unwrap(), dir.canonicalize().unwrap(), "Cue is what's built, the add-on in it");
    // Cue's commit alone isn't enough: the running Cue must have the add-on's too.
    fake.runs(git(&dir, &["rev-parse", "HEAD"]).trim());
    fake.goes("installed", "");
    tick(&w);
    assert_ne!(item(&w, &project, "Loops band")["state"], "to_check", "not until the running Cue has the add-on's commit");
    fake.runs(&addon_head);
    tick(&w);
    assert_eq!(item(&w, &project, "Loops band")["state"], "to_check");
}

#[test]
fn add_on_work_that_clashes_with_its_main_line_goes_back_to_its_holder_with_its_copy_kept() {
    let w = World::new();
    let (_fake, _dir, addon, project, id, h) = routed_in_cue(&w);
    let copy = copy_of(&item(&w, &project, "Loops band"));
    std::fs::write(addon.join("mac/lib.rs"), "fn main_line() {}\n").unwrap();
    git(&addon, &["commit", "-q", "-am", "main moved on"]);
    let addon_main = git(&addon, &["rev-parse", "main"]);
    std::fs::write(copy.join("mac/lib.rs"), "fn mine() {}\n").unwrap();
    ends(&w, &h, &format!("Built.\nDONE: #{id}"));
    assert_eq!(git(&addon, &["rev-parse", "main"]), addon_main, "nothing merged");
    let it = item(&w, &project, "Loops band");
    assert_eq!(it["state"], "working", "back to its holder: {it}");
    assert!(copy.exists() && !it["tree"].is_null(), "its copy stays to settle it in: {it}");
    let told = sent_to(&w, &h);
    assert!(told.iter().any(|t| t.contains(&format!("Desk item #{id}")) && t.contains("clashes") && t.contains("mac/lib.rs")), "{told:?}");
    // Settled in its copy and DONE again: it lands.
    git(&copy, &["merge", "-q", "-X", "ours", "main", "-m", "settled"]);
    ends(&w, &h, &format!("Settled.\nDONE: #{id}"));
    assert_eq!(item(&w, &project, "Loops band")["finish"]["step"], "queued");
    assert!(!copy.exists());
    assert_eq!(std::fs::read_to_string(addon.join("mac/lib.rs")).unwrap(), "fn mine() {}\n", "its settled work on the add-on's main line");
}

#[test]
fn add_on_work_outside_what_cue_builds_goes_to_check_with_no_install() {
    let w = World::new();
    let (fake, _dir, addon, project, id, h) = routed_in_cue(&w);
    let copy = copy_of(&item(&w, &project, "Loops band"));
    std::fs::create_dir_all(copy.join("mocks")).unwrap();
    std::fs::write(copy.join("mocks/band.html"), "<p>band</p>\n").unwrap();
    ends(&w, &h, &format!("Mocks.\nDONE: #{id}"));
    assert!(addon.join("mocks/band.html").exists(), "on the add-on's main line");
    assert_eq!(item(&w, &project, "Loops band")["state"], "to_check");
    assert!(fake.started().is_empty());
}

/// Its add-on work landed: merged into the add-on's main line, nothing left off it, and Cue queued to install with
/// the add-on's new tip.
fn landed_on_add_on(w: &World, addon: &Path, project: &str, id: &str, file: &str) {
    assert!(addon.join(file).exists(), "the add-on's main checkout has {file}");
    assert_eq!(w.hub().desk_unlanded(id), 0, "nothing left off a main line");
    let it = item(w, project, "Loops band");
    assert_eq!(it["finish"]["step"], "queued", "{it}");
    assert_eq!(it["finish"]["addon"], git(addon, &["rev-parse", "main"]).trim(), "{it}");
}

#[test]
fn the_add_on_named_by_its_folder_lands_as_the_add_on() {
    let w = World::new();
    let (_fake, _dir, addon, project, id, h) = routed_in_cue_as(&w, Named::AddOnFolder);
    let copy = copy_of(&item(&w, &project, "Loops band"));
    std::fs::write(copy.join("mac/loops.rs"), "band\n").unwrap();
    ends(&w, &h, &format!("Built.\nDONE: #{id}"));
    landed_on_add_on(&w, &addon, &project, &id, "mac/loops.rs");
}

#[test]
fn a_copy_of_the_add_on_made_by_a_cue_from_before_565_still_lands_on_its_main_line() {
    let w = World::new();
    let (_fake, _dir, addon, project, id, h) = routed_in_cue(&w);
    w.hub().desk_copy_unnoted(&id);
    let copy = copy_of(&item(&w, &project, "Loops band"));
    std::fs::write(copy.join("mac/loops.rs"), "band\n").unwrap();
    ends(&w, &h, &format!("Built.\nDONE: #{id}"));
    landed_on_add_on(&w, &addon, &project, &id, "mac/loops.rs");
}

/// #582: its add-on work committed on desk/<id> by an earlier DONE and its copy gone, it works on in Cue (a copy of
/// Cue, or its holder's folder) and says DONE: its add-on branch is merged then, not refused as "not landed".
#[test]
fn add_on_work_left_on_its_branch_by_an_earlier_done_is_merged_at_its_next_done_in_cue() {
    let w = World::new();
    let fake = Arc::new(Fake::default());
    w.hub().desk_set_installer(fake.clone());
    let (dir, addon, project, id, h, _) = routed_in(&w, Named::NoCopy, |_| {});
    as_this_cue(&dir);
    let branch = format!("desk/{id}");
    git(&addon, &["switch", "-q", "-c", &branch]);
    std::fs::write(addon.join("mac/loops.rs"), "from local main\n").unwrap();
    git(&addon, &["add", "mac/loops.rs"]);
    git(&addon, &["commit", "-q", "-m", "Loops band"]);
    let short = git(&addon, &["rev-parse", "--short", "HEAD"]).trim().to_string();
    git(&addon, &["switch", "-q", "main"]);
    w.hub().desk_add_commit_in(&id, &addon.to_string_lossy(), &short);
    assert_eq!(w.hub().desk_unlanded(&id), 1, "left on desk/{id}, as #582's was");
    ends(&w, &h, &format!("Done again.\nDONE: #{id}"));
    landed_on_add_on(&w, &addon, &project, &id, "mac/loops.rs");
    let told = sent_to(&w, &h);
    assert!(!told.iter().any(|t| t.contains("not landed yet")), "not sent back: {told:?}");
}

/// A Desk whose finished work goes on another branch (#1190, desk/hub/landing/item_branch.rs): its items' copies are
/// cut from that branch (made from main when new), and a DONE lands the work there as one commit, main untouched; the
/// item says the branch it was committed on.
#[test]
fn a_desk_set_to_another_branch_lands_its_items_there_and_never_on_main() {
    let w = World::new();
    let (dir, project, h) = desk_on_branch(&w, "my-work");
    let it = item(&w, &project, "Loops band");
    let id = it["id"].as_str().unwrap().to_string();
    let copy = copy_of(&it);
    let main = git(&dir, &["rev-parse", "HEAD"]);
    assert_eq!(git(&dir, &["rev-parse", "my-work"]), main, "the branch made from main");
    assert_eq!(git(&copy, &["rev-parse", "HEAD"]), main, "its copy cut from it");
    std::fs::write(copy.join("a.txt"), "on a branch\n").unwrap();
    ends(&w, &h, &format!("Built.\nDONE: #{id}"));
    for _ in 0..5 {
        w.advance(2000);
        tick(&w);
    }
    let it = item(&w, &project, "Loops band");
    assert_eq!(git(&dir, &["rev-parse", "HEAD"]), main, "nothing on main: {it}");
    assert_eq!(git(&dir, &["log", "-1", "--format=%s", "my-work"]).trim(), format!("Loops band (#{id})"), "{it}");
    assert_eq!(git(&dir, &["diff", "--name-only", "HEAD", "my-work"]).trim(), "a.txt");
    assert_eq!(it["state"], "to_check", "{it}");
    assert_eq!(it["committed_on"], "my-work", "{it}");
    assert!(it["tree"].is_null() && !copy.exists(), "its copy is gone: {it}");
}

/// #1329: on a Desk whose finished work goes on another branch, Looks right on an item landed there closes it, as the
/// lead's CLOSE and DONE do (#1223): its work is on its Desk's branch, not main, and that counts as landed. Its holder
/// committed in its copy, and was sent back once, so its own branches hold commits main never has.
#[test]
fn looks_right_closes_an_item_landed_on_the_desks_branch() {
    let w = World::new();
    let (dir, project, h) = desk_on_branch(&w, "my-work");
    let it = item(&w, &project, "Loops band");
    let id = it["id"].as_str().unwrap().to_string();
    let copy = copy_of(&it);
    let main = git(&dir, &["rev-parse", "main"]);
    std::fs::write(copy.join("a.txt"), "on a branch\n").unwrap();
    git(&copy, &["add", "-f", "a.txt"]);
    git(&copy, &["-c", "user.email=t@example.com", "-c", "user.name=T", "commit", "-q", "-m", "wip"]);
    // Its own branch left as its holder's worktree would leave it: a commit of its work main doesn't have.
    let branch = git(&copy, &["rev-parse", "HEAD"]).trim().to_string();
    ends(&w, &h, &format!("Built.\nDONE: #{id}"));
    for _ in 0..5 {
        w.advance(2000);
        tick(&w);
    }
    let it = item(&w, &project, "Loops band");
    assert_eq!(it["state"], "to_check", "{it}");
    assert_eq!(it["committed_on"], "my-work", "{it}");
    git(&dir, &["branch", "-f", &format!("desk/{id}"), &branch]);
    let (repo, own) = (dir.to_string_lossy().to_string(), format!("desk/{id}"));
    assert_eq!(crate::desk::hub::landing::unlanded::left_on(&repo, &own, &[]), 1, "main hasn't it");
    assert_eq!(crate::desk::hub::landing::unlanded::left_on(&repo, &own, &["my-work".to_string()]), 0, "my-work has it");
    w.hub().desk_looks_right(&id).unwrap_or_else(|e| panic!("Looks right refused: {e}"));
    w.settle();
    let it = item(&w, &project, "Loops band");
    assert_eq!(it["state"], "done", "{it}");
    assert_eq!(git(&dir, &["rev-parse", "main"]), main, "main untouched");
}

/// A Desk landing on `onto` (#1190) with one item, "Loops band", routed and in its copy: the main checkout, the
/// project, and the session holding it.
fn desk_on_branch(w: &World, onto: &str) -> (PathBuf, String, String) {
    // A test may have made the repository first (its branches as it wants them).
    let dir = if w.home().join(".git").exists() { w.home().to_path_buf() } else { main_repo(w) };
    let h = lead(w, "hello");
    ends(w, &h, "Hi.");
    let project = w.snapshot().session(&h)["project"].as_str().unwrap().to_string();
    crate::desk::lands::save(&project, crate::desk::lands::Place::Repo, &json!({ "where": "copy", "how": "squash", "onto": onto })).unwrap();
    assert_eq!(crate::desk::lands::onto_of(&project), onto);
    w.hub().desk_set_member(&project, &h, true).unwrap();
    let r = crate::ipc::desk_set_lead_with(w.hub(), &project, None, true).unwrap();
    let d = r["sid"].as_str().unwrap().to_string();
    w.hosted_says(&d, HostedEvent::Taken { text: "hello".into() });
    ends(w, &d, "I run the Desk now.");
    w.advance(1000);
    ends(w, &d, "ITEM: task | Loops band | done when: it shows\nROUTE: #new -> cue-teams | why: it knows Loops");
    w.advance(1000);
    (dir, project, h)
}

/// #1220: the word check of an item landing on its Desk's branch reads only the item's own change. An older file on
/// that branch with a word that must not go public (never on main) isn't held against a clean item: it lands there.
#[test]
fn an_old_file_with_a_flagged_word_on_the_desks_branch_doesnt_stop_a_clean_item_landing_there() {
    let w = World::new();
    let dir = main_repo(&w);
    let main = git(&dir, &["rev-parse", "HEAD"]);
    git(&dir, &["switch", "-q", "-c", "web"]);
    std::fs::write(dir.join("plan.md"), "the zorblax plan\n").unwrap();
    git(&dir, &["add", "-f", "plan.md"]);
    git(&dir, &["commit", "-q", "-m", "an old plan"]);
    let old = git(&dir, &["rev-parse", "HEAD"]);
    git(&dir, &["switch", "-q", "main"]);
    let (_, project, h) = desk_on_branch(&w, "web");
    w.hub().set_setting("project.never", json!({ project.clone(): ["zorblax"] })).unwrap();
    let it = item(&w, &project, "Loops band");
    let id = it["id"].as_str().unwrap().to_string();
    let copy = copy_of(&it);
    assert_eq!(git(&copy, &["rev-parse", "HEAD"]), old, "its copy cut from the branch, old plan and all");
    std::fs::write(copy.join("a.txt"), "a clean change\n").unwrap();
    ends(&w, &h, &format!("Built.\nDONE: #{id}"));
    for _ in 0..5 {
        w.advance(2000);
        tick(&w);
    }
    let it = item(&w, &project, "Loops band");
    assert_eq!(it["state"], "to_check", "landed, not stopped on the old plan's word: {it}");
    assert_eq!(it["committed_on"], "web", "{it}");
    assert_eq!(git(&dir, &["rev-parse", "web~1"]), old, "one commit on top of the branch: {it}");
    assert_eq!(git(&dir, &["diff", "--name-only", "web~1", "web"]).trim(), "a.txt");
    assert_eq!(git(&dir, &["rev-parse", "main"]), main, "nothing on main");
}

/// #1221: a Desk switched from main to another branch while an item works in a copy cut from main: at its DONE that
/// item lands on the branch too, as one commit of only its own change (main's later work isn't carried over), and
/// main is left as it was.
#[test]
fn an_item_already_at_work_lands_on_the_branch_its_desk_was_switched_to() {
    let w = World::new();
    let dir = main_repo(&w);
    git(&dir, &["switch", "-q", "-c", "my-work"]);
    std::fs::write(dir.join("plan.md"), "the branch's own plan\n").unwrap();
    git(&dir, &["add", "-f", "plan.md"]);
    git(&dir, &["commit", "-q", "-m", "a plan on the branch"]);
    let old = git(&dir, &["rev-parse", "HEAD"]);
    git(&dir, &["switch", "-q", "main"]);
    std::fs::write(dir.join("b.txt"), "main moved on\n").unwrap();
    git(&dir, &["add", "-f", "b.txt"]);
    git(&dir, &["commit", "-q", "-m", "main's own later work"]);
    let main = git(&dir, &["rev-parse", "HEAD"]);
    let (_, project, h) = desk_on_branch(&w, "");
    let it = item(&w, &project, "Loops band");
    let id = it["id"].as_str().unwrap().to_string();
    let copy = copy_of(&it);
    assert_eq!(git(&copy, &["rev-parse", "HEAD"]), main, "its copy cut from main, the Desk's line then");
    std::fs::write(copy.join("a.txt"), "mid-work\n").unwrap();
    crate::desk::lands::save(&project, crate::desk::lands::Place::Repo, &json!({ "where": "copy", "how": "squash", "onto": "my-work" })).unwrap();
    ends(&w, &h, &format!("Built.\nDONE: #{id}"));
    for _ in 0..5 {
        w.advance(2000);
        tick(&w);
    }
    let it = item(&w, &project, "Loops band");
    assert_eq!(it["state"], "to_check", "{it}");
    assert_eq!(it["committed_on"], "my-work", "landed on the branch set now: {it}");
    assert_eq!(git(&dir, &["rev-parse", "main"]), main, "nothing on main: {it}");
    assert_eq!(git(&dir, &["rev-parse", "my-work~1"]), old, "one commit on top of the branch: {it}");
    assert_eq!(git(&dir, &["diff", "--name-only", "my-work~1", "my-work"]).trim(), "a.txt", "only its own change, not main's: {it}");
    assert!(it["tree"].is_null() && !copy.exists(), "its copy is gone: {it}");
}

/// A repository whose branch `my-work` is on its remote (a bare repository beside it) two commits on from the branch
/// here, which has another session's unpushed commit on it when `unpushed`: the main checkout (on main), the remote's
/// tip, and the branch here. Cue hasn't read the remote yet.
fn branch_on_remote(w: &World, unpushed: bool) -> (PathBuf, String, String) {
    let dir = main_repo(w);
    let origin = dir.join("origin.git");
    git(&dir, &["init", "-q", "--bare", "-b", "main", origin.to_str().unwrap()]);
    git(&dir, &["remote", "add", "origin", origin.to_str().unwrap()]);
    git(&dir, &["branch", "my-work"]);
    git(&dir, &["switch", "-q", "-c", "pushed"]);
    for f in ["b.txt", "shared.txt"] {
        std::fs::write(dir.join(f), "pushed from elsewhere\n").unwrap();
        git(&dir, &["add", "-f", f]);
        git(&dir, &["commit", "-q", "-m", &format!("pushed {f}")]);
    }
    let theirs = git(&dir, &["rev-parse", "HEAD"]);
    git(&dir, &["push", "-q", "origin", "pushed:my-work"]);
    git(&dir, &["switch", "-q", "main"]);
    git(&dir, &["branch", "-q", "-D", "pushed"]);
    git(&dir, &["update-ref", "-d", "refs/remotes/origin/my-work"]);
    if unpushed {
        git(&dir, &["switch", "-q", "my-work"]);
        std::fs::write(dir.join("plan.md"), "another session's docs\n").unwrap();
        git(&dir, &["add", "-f", "plan.md"]);
        git(&dir, &["commit", "-q", "-m", "another session's unpushed docs"]);
        git(&dir, &["switch", "-q", "main"]);
    }
    let ours = git(&dir, &["rev-parse", "my-work"]);
    (dir, theirs, ours)
}

/// #1222: a Desk's branch here is behind its remote and has another session's unpushed commit: an item's copy starts
/// from the branch as the remote has it, without that commit, and the branch here is left as it is. Its work lands
/// there as one commit of only its own change.
#[test]
fn an_items_copy_starts_from_the_desks_branch_as_its_remote_has_it() {
    let w = World::new();
    let (dir, theirs, ours) = branch_on_remote(&w, true);
    let main = git(&dir, &["rev-parse", "main"]);
    let (_, project, h) = desk_on_branch(&w, "my-work");
    let it = item(&w, &project, "Loops band");
    let id = it["id"].as_str().unwrap().to_string();
    let copy = copy_of(&it);
    assert_eq!(git(&copy, &["rev-parse", "HEAD"]), theirs, "cut from the remote's branch: {it}");
    assert!(!copy.join("plan.md").exists(), "another session's unpushed work isn't in it");
    assert_eq!(git(&dir, &["rev-parse", "my-work"]), ours, "the branch here left as it is");
    std::fs::write(copy.join("a.txt"), "its own change\n").unwrap();
    ends(&w, &h, &format!("Built.\nDONE: #{id}"));
    for _ in 0..5 {
        w.advance(2000);
        tick(&w);
    }
    let it = item(&w, &project, "Loops band");
    assert_eq!(it["state"], "to_check", "{it}");
    assert_eq!(it["committed_on"], "my-work", "{it}");
    assert_eq!(git(&dir, &["rev-parse", "my-work~1"]), ours, "one commit on the branch here: {it}");
    assert_eq!(git(&dir, &["diff", "--name-only", "my-work~1", "my-work"]).trim(), "a.txt", "only its own change: {it}");
    assert_eq!(git(&dir, &["rev-parse", "main"]), main, "nothing on main: {it}");
}

/// #1222: a Desk's branch here only behind its remote is brought up to it, and an item's copy starts from there.
#[test]
fn a_desks_branch_behind_its_remote_is_brought_up_to_it_before_a_copy_is_cut() {
    let w = World::new();
    let (dir, theirs, _) = branch_on_remote(&w, false);
    let (_, project, _) = desk_on_branch(&w, "my-work");
    let it = item(&w, &project, "Loops band");
    assert_eq!(git(&dir, &["rev-parse", "my-work"]), theirs, "brought up to the remote's: {it}");
    assert_eq!(git(&copy_of(&it), &["rev-parse", "HEAD"]), theirs, "{it}");
    assert!(it["tree"]["from_remote"].is_null(), "the branch here, up to date, is where it starts: {it}");
}

/// #1245: an item whose copy was cut from its Desk's branch as the remote had it (#1222), whose holder then brought its
/// copy up to the branch as it is now (a later pushed change to a file it also changes, merged in here), and changed
/// that file on top: it's one clean commit on top of the branch, so it lands as that, measured from the branch tip its
/// work now sits on, not from the old starting point (where the later change reads as its own and clashes).
#[test]
fn an_item_brought_up_to_its_desks_branch_lands_from_where_it_now_sits() {
    let w = World::new();
    let (dir, theirs, ours) = branch_on_remote(&w, true);
    let (_, project, h) = desk_on_branch(&w, "my-work");
    let it = item(&w, &project, "Loops band");
    let id = it["id"].as_str().unwrap().to_string();
    let copy = copy_of(&it);
    assert_eq!(git(&copy, &["rev-parse", "HEAD"]), theirs, "cut from the remote's branch: {it}");
    assert_eq!(it["tree"]["from_remote"], true, "{it}");
    // Later: a change to shared.txt pushed, and merged into the branch here alongside its unpushed commit.
    let side = dir.join("side");
    git(&dir, &["worktree", "add", "-q", "--detach", side.to_str().unwrap(), theirs.trim()]);
    std::fs::write(side.join("shared.txt"), "a newer line\n").unwrap();
    git(&side, &["add", "-f", "shared.txt"]);
    git(&side, &["commit", "-q", "-m", "a later pushed change"]);
    git(&side, &["push", "-q", "origin", "HEAD:my-work"]);
    git(&side, &["merge", "-q", "--no-edit", ours.trim()]);
    let tip = git(&side, &["rev-parse", "HEAD"]);
    git(&dir, &["worktree", "remove", "--force", side.to_str().unwrap()]);
    git(&dir, &["branch", "-f", "my-work", tip.trim()]);
    // Its holder brings its copy up to the branch, then changes the same file on top.
    git(&copy, &["merge", "-q", "--ff-only", "my-work"]);
    std::fs::write(copy.join("shared.txt"), "a newer line\nand its own\n").unwrap();
    ends(&w, &h, &format!("Built.\nDONE: #{id}"));
    for _ in 0..5 {
        w.advance(2000);
        tick(&w);
    }
    let it = item(&w, &project, "Loops band");
    assert_eq!(it["state"], "to_check", "landed, no clash with the change it already has: {it}");
    assert_eq!(it["committed_on"], "my-work", "{it}");
    assert_eq!(git(&dir, &["rev-parse", "my-work~1"]), tip, "one commit on top of the branch: {it}");
    assert_eq!(git(&dir, &["diff", "--name-only", "my-work~1", "my-work"]).trim(), "shared.txt", "only its own change: {it}");
    assert_eq!(git(&dir, &["show", "my-work:shared.txt"]), "a newer line\nand its own\n");
}

/// The branch is checked as git checks a branch name, and isn't main or one of Cue's own; "" is main.
#[test]
fn the_desks_branch_name_is_checked() {
    for bad in ["a b", "main", "desk/9", "-x", "x..y", "x~1"] {
        assert!(crate::desk::lands::onto_ok(bad).is_err(), "{bad} refused");
    }
    assert_eq!(crate::desk::lands::onto_ok(" feature/one ").unwrap(), "feature/one");
    assert_eq!(crate::desk::lands::onto_ok("").unwrap(), "");
}

/// Item `id`'s work landed by hand on branch `onto` (#1223): committed in its copy, naming the item, a minute after it
/// went to work, and the branch moved to it. The commit.
fn landed_by_hand(w: &World, dir: &Path, copy: &Path, id: &str, onto: &str) -> String {
    let created = w.hub().read(|st| st.desk.item(id).unwrap().created);
    std::fs::write(copy.join("a.txt"), "landed by hand\n").unwrap();
    git(copy, &["add", "-f", "a.txt"]);
    let o = std::process::Command::new(crate::safe_git::git_bin())
        .arg("-C")
        .arg(copy)
        .args(["commit", "-q", "-m", &format!("Loops band, by hand (#{id})")])
        .env("GIT_COMMITTER_DATE", format!("@{} +0000", created + 60))
        .env("GIT_AUTHOR_DATE", format!("@{} +0000", created + 60))
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let sha = git(copy, &["rev-parse", "HEAD"]).trim().to_string();
    git(dir, &["update-ref", &format!("refs/heads/{onto}"), &sha]);
    sha
}

/// #1223: the lead's CLOSE with a commit on its Desk's branch for finished work (not main) closes the item: Cue looks
/// on that branch as well as on main, and its copy, with nothing more of its own, goes.
#[test]
fn the_leads_close_finds_the_commit_on_the_desks_branch_not_only_main() {
    let w = World::new();
    let (dir, project, _) = desk_on_branch(&w, "my-work");
    let it = item(&w, &project, "Loops band");
    let id = it["id"].as_str().unwrap().to_string();
    let copy = copy_of(&it);
    let main = git(&dir, &["rev-parse", "main"]);
    let sha = landed_by_hand(&w, &dir, &copy, &id, "my-work");
    let d = super::desk::desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    ends(&w, &d, &format!("CLOSE: #{id} | commit: {} | why: landed by hand", &sha[..9]));
    w.advance(1000);
    w.settle();
    let it = item(&w, &project, "Loops band");
    assert_eq!(it["state"], "done", "{it}");
    assert!(it["tree"].is_null() && !copy.exists(), "its copy is gone: {it}");
    let steps = super::desk::desk(&w, &project)["decisions"].as_array().unwrap().clone();
    assert!(steps.iter().any(|s| s["item_id"] == id.as_str() && s["text"] == format!("Closed #{id}: its work is on my-work ({})", &sha[..7])), "{steps:?}");
    assert_eq!(git(&dir, &["rev-parse", "main"]), main, "main untouched");
}

/// #1223: the lead's DONE on an item stopped as it lands, whose work is already on its Desk's branch (landed by hand,
/// a commit naming it): closed, not its landing run again (the branch stays where the hand landing put it).
#[test]
fn the_leads_done_closes_an_item_stuck_landing_whose_work_is_on_the_desks_branch() {
    let w = World::new();
    let (dir, project, _) = desk_on_branch(&w, "my-work");
    let it = item(&w, &project, "Loops band");
    let id = it["id"].as_str().unwrap().to_string();
    let copy = copy_of(&it);
    let sha = landed_by_hand(&w, &dir, &copy, &id, "my-work");
    let repo = dir.to_string_lossy().to_string();
    w.hub().write(|st| {
        let it = st.desk.item_mut(&id).unwrap();
        it.state = "finishing".into();
        it.finish = Some(crate::desk::Finish { step: "conflict".into(), question: "Its work clashes with my-work".into(), lead: true, repo, ..Default::default() });
    });
    let d = super::desk::desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    ends(&w, &d, &format!("It's on my-work already.\nDONE: #{id}"));
    w.advance(1000);
    w.settle();
    let it = item(&w, &project, "Loops band");
    assert_eq!(it["state"], "done", "closed, not landed again: {it}");
    assert_eq!(git(&dir, &["rev-parse", "my-work"]).trim(), sha, "no second landing on the branch: {it}");
    assert!(it["tree"].is_null(), "{it}");
}
