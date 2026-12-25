//! Build files kept from filling the disk (desk/hub/landing/disk.rs, #1426): as an item lands, its copy's own build
//! output is cleared, once you've said yes on this Mac; before that, the lead asks you, and nothing is cleared.

use super::desk::desk;
use super::desk_commit::{ends, item, routed_with};
use super::team::git;
use crate::testing::World;
use serde_json::json;
use std::path::{Path, PathBuf};

/// A build folder as cargo leaves one: a profile with its lock and what it built.
fn build_folder(t: &Path) {
    let p = t.join("debug");
    std::fs::create_dir_all(p.join("deps")).unwrap();
    std::fs::write(p.join(".cargo-lock"), "").unwrap();
    std::fs::write(p.join("deps/cue_lib-1.rlib"), vec![0u8; 64 * 1024]).unwrap();
}

/// A routed item whose copy builds into a folder of its own under desk-targets (its `src-tauri/target` a link to it,
/// git told to ignore it as the project does): the item, its copy, that folder, the lead.
fn with_build(w: &World) -> (String, String, PathBuf, PathBuf, String) {
    let (dir, project, id, h) = routed_with(w, |_, _, _| {}, |_, _, _| {});
    let path = PathBuf::from(item(w, &project, "Header jumps")["tree"]["path"].as_str().unwrap());
    let common = PathBuf::from(git(&dir, &["rev-parse", "--path-format=absolute", "--git-common-dir"]).trim());
    std::fs::create_dir_all(common.join("info")).unwrap();
    std::fs::write(common.join("info/exclude"), "src-tauri/target\n").unwrap();
    let own = dir.join(".claude/worktrees/desk-targets").join(path.file_name().unwrap());
    build_folder(&own);
    std::fs::create_dir_all(path.join("src-tauri")).unwrap();
    let _ = std::fs::remove_file(path.join("src-tauri/target"));
    std::os::unix::fs::symlink(&own, path.join("src-tauri/target")).unwrap();
    std::fs::write(path.join("a.txt"), "a\n").unwrap();
    // The Desk's setting names that folder, keyed to the copy that landed (Cue's own Desk sets the same).
    let b = crate::desk::build_files::BuildFiles { clear: vec!["{repo}/.claude/worktrees/desk-targets/{copy}".into()], trim: vec![] };
    crate::desk::build_files::set(&project, Some(&b)).unwrap();
    let lead = desk(w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    (project, id, path, own, format!("{h}\n{lead}"))
}

fn disk_card(w: &World, lead: &str) -> Option<serde_json::Value> {
    w.snapshot().cards_of(lead).into_iter().find(|c| c["tool_input"]["desk_disk"].is_string()).cloned()
}

fn settle(w: &World) {
    for _ in 0..3 {
        w.settle();
        w.advance(1000);
    }
    w.settle();
}

#[test]
fn with_your_yes_a_landed_items_copy_build_output_is_cleared_at_once() {
    let w = World::new();
    crate::desk::hub::landing::disk::allow("");
    let (_, id, path, own, hl) = with_build(&w);
    let (h, lead) = hl.split_once('\n').unwrap();
    ends(&w, h, &format!("Fixed.\nDONE: #{id}"));
    settle(&w);
    assert!(!path.exists(), "the copy is gone");
    assert!(!own.join("debug/deps").exists(), "its build output is cleared");
    assert!(own.join("debug/.cargo-lock").exists(), "cargo's lock stays");
    assert!(disk_card(&w, lead).is_none(), "nothing asked: you said yes");
}

/// Item `id` worked in `folder` (its own session's folder, as on another machine): as it lands there (#1487).
fn landed_from(w: &World, id: &str, folder: &Path) {
    let folder = folder.to_string_lossy().to_string();
    w.hub().write(|st| st.desk.item_mut(id).unwrap().remote = Some(crate::desk::RemoteWork { folder, branch: format!("desk/{id}"), ..Default::default() }));
    w.hub().desk_disk_landed_there(id);
    settle(w);
}

#[test]
fn a_finished_item_worked_in_a_folder_of_its_own_has_that_folders_build_output_cleared_and_never_the_projects() {
    let w = World::new();
    crate::desk::hub::landing::disk::allow("");
    let (dir, project, id, _) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let common = PathBuf::from(git(&dir, &["rev-parse", "--path-format=absolute", "--git-common-dir"]).trim());
    std::fs::create_dir_all(common.join("info")).unwrap();
    std::fs::write(common.join("info/exclude"), "src-tauri/target\n").unwrap();
    let b = crate::desk::build_files::BuildFiles { clear: vec!["src-tauri/target".into()], trim: vec![] };
    crate::desk::build_files::set(&project, Some(&b)).unwrap();
    // Its holder's own copy, made by hand there, not by Cue.
    let there = dir.join(format!("own-{id}"));
    git(&dir, &["worktree", "add", "-q", "--detach", &there.to_string_lossy()]);
    build_folder(&there.join("src-tauri/target"));
    build_folder(&dir.join("src-tauri/target"));
    landed_from(&w, &id, &there);
    assert!(!there.join("src-tauri/target/debug/deps").exists(), "its folder's build output is cleared");
    assert!(there.join("src-tauri/target/debug/.cargo-lock").exists(), "cargo's lock stays");
    // Worked in the project's folder itself: never cleared.
    landed_from(&w, &id, &dir);
    assert!(dir.join("src-tauri/target/debug/deps/cue_lib-1.rlib").exists(), "the project's own build folder stays");
}

/// #1503: worked in a folder of its own (as on another machine), with no list set by hand, it got an empty list
/// (nothing was suggested without the project's folder) and nothing was ever cleared there: a machine filled up.
/// Its lists are suggested from the Desk's folder on this Mac, as for a copy here, and its teammates' copies too.
#[test]
fn a_finished_item_worked_elsewhere_is_cleared_by_the_projects_own_folders_without_a_list_set_by_hand() {
    let w = World::new();
    crate::desk::hub::landing::disk::allow("");
    let (dir, project, id, _) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let common = PathBuf::from(git(&dir, &["rev-parse", "--path-format=absolute", "--git-common-dir"]).trim());
    std::fs::create_dir_all(common.join("info")).unwrap();
    std::fs::write(common.join("info/exclude"), "src-tauri/target\n.claude/worktrees\nsrc-tauri/Cargo.toml\n").unwrap();
    // A Rust project: what it builds is suggested from its folder here. No list set by hand.
    std::fs::create_dir_all(dir.join("src-tauri")).unwrap();
    std::fs::write(dir.join("src-tauri/Cargo.toml"), "[package]\n").unwrap();
    assert!(crate::desk::build_files::of(&project).is_none(), "nothing set by hand");
    let there = dir.join(format!("own-{id}"));
    git(&dir, &["worktree", "add", "-q", "--detach", &there.to_string_lossy()]);
    build_folder(&there.join("src-tauri/target"));
    // A teammate's copy in it, its work not committed.
    let mate = there.join(".claude/worktrees/agent-1");
    git(&dir, &["worktree", "add", "-q", "--detach", &mate.to_string_lossy()]);
    build_folder(&mate.join("src-tauri/target"));
    std::fs::write(mate.join("mate.txt"), "x\n").unwrap();
    landed_from(&w, &id, &there);
    assert!(!there.join("src-tauri/target/debug/deps").exists(), "its folder's build output is cleared");
    assert!(!mate.join("src-tauri/target/debug/deps").exists(), "its teammate's too");
    assert!(mate.join("mate.txt").exists(), "the teammate's work stays");
}

/// #1503: where Cue can't clear build files on a machine, the Desk says so, instead of nothing at all.
#[test]
fn a_machine_cue_cant_clear_is_said_on_the_desk() {
    let w = World::new();
    let (dir, project, id, _) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    // Nothing to clear: set so by hand, and nothing the project's folder suggests.
    crate::desk::build_files::set(&project, Some(&crate::desk::build_files::BuildFiles::default())).unwrap();
    let folder = dir.join(format!("own-{id}")).to_string_lossy().to_string();
    w.hub().write(|st| st.desk.item_mut(&id).unwrap().remote = Some(crate::desk::RemoteWork { machine: "box".into(), folder, branch: format!("desk/{id}"), ..Default::default() }));
    w.hub().desk_disk_landed_there(&id);
    settle(&w);
    let lead = desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    let said = cant_said(&w, &project, &lead);
    assert_eq!(said.len(), 1, "the Desk is told: {said:?}");
    assert!(said[0].contains("Cue can't clear build files on box: this Desk has no build folders to clear"), "{said:?}");
    assert!(said[0].contains("Disk space"), "where to set them: {said:?}");
    // Once, not each time.
    w.hub().desk_disk_landed_there(&id);
    settle(&w);
    assert_eq!(cant_said(&w, &project, &lead).len(), 1);
}

/// Each "can't clear" line Desk `project` was told: in its lead's (`lead`) messages, or in its feed not sent yet.
fn cant_said(w: &World, project: &str, lead: &str) -> Vec<String> {
    let says = |t: &str| t.contains("Cue can't clear build files on");
    let sent: Vec<String> = w.hosted.sent().into_iter().filter(|(s, t)| s == lead && says(t)).flat_map(|(_, t)| t.lines().filter(|l| says(l)).map(str::to_string).collect::<Vec<_>>()).collect();
    let rows: Vec<String> = w.hub().read(|st| st.desk.feed.get(project).map(|f| f.rows.iter().filter(|r| says(&r.words)).map(|r| r.words.clone()).collect()).unwrap_or_default());
    let mut out = sent.clone();
    out.extend(rows.into_iter().filter(|r| !sent.iter().any(|t| t.contains(r.as_str()))));
    out
}

#[test]
fn before_your_yes_nothing_is_cleared_and_the_lead_asks_you_once() {
    let w = World::new();
    let (project, id, _, own, hl) = with_build(&w);
    let (h, lead) = hl.split_once('\n').unwrap();
    ends(&w, h, &format!("Fixed.\nDONE: #{id}"));
    settle(&w);
    assert!(own.join("debug/deps/cue_lib-1.rlib").exists(), "nothing cleared before you say so");
    let card = disk_card(&w, lead).expect("the lead asks");
    let q = card["tool_input"]["questions"][0]["question"].as_str().unwrap().to_string();
    assert!(q.starts_with("Clear build files on this Mac? It removes {repo}/.claude/worktrees/desk-targets/{copy} in each finished item's copy ("), "{q}");
    assert!(q.contains(&format!(" KB in #{id}'s now) as it lands;")), "{q}");
    assert!(q.contains("never in a copy with work not committed, never while it's building"), "{q}");
    let choices: Vec<&str> = card["tool_input"]["questions"][0]["options"].as_array().unwrap().iter().map(|o| o["label"].as_str().unwrap()).collect();
    assert_eq!(choices, ["Yes", "Not now"]);
    assert!(!crate::desk::hub::landing::disk::allowed(""));
    assert!(w.hub().respond(card["id"].as_str().unwrap(), crate::model::Decision { behavior: "allow".into(), answers: Some(json!({ q: "Yes" })), ..Default::default() }));
    settle(&w);
    assert!(crate::desk::hub::landing::disk::allowed(""), "your yes is kept");
    // The Desk shows this Mac's free space, and that build files are cleared there now.
    let disk = desk(&w, &project)["disk"].clone();
    let mac = disk.as_array().and_then(|a| a.iter().find(|m| m["name"] == "")).cloned().expect("this Mac is listed");
    assert_eq!(mac["label"], "this Mac");
    assert_eq!(mac["ok"], true, "{mac}");
    assert!(mac["free_kb"].as_u64().is_some_and(|k| k > 0), "seen as it landed: {mac}");
}

/// A machine that runs what Cue sends it, its disk all but full: 1000 KB free, whatever `df` is asked (its `df` first
/// on the PATH its login sets up, as Cue's scripts there run through your login shell).
const LOW_DISK: &str = r#"mkdir -p "$FAKE_HOME/bin"
printf '#!/bin/sh\necho "Filesystem 1024-blocks Used Available Capacity Mounted"\necho "/dev/disk1 1000000 999000 1000 99%% /"\n' >"$FAKE_HOME/bin/df"
chmod +x "$FAKE_HOME/bin/df"
printf 'PATH="$HOME/bin:$PATH"; export PATH\n' >"$FAKE_HOME/.profile"
cp "$FAKE_HOME/.profile" "$FAKE_HOME/.env.sh"
PATH="$FAKE_HOME/bin:$PATH" HOME="$FAKE_HOME" ENV="$FAKE_HOME/.env.sh" SHELL=/bin/sh exec /bin/sh -c "$1""#;

/// #1979: another Mac under its free mark had its disk filled by item copies whose build output was never cleared
/// (only this Mac's caches were). Its look clears the build folders in copies of items that landed, never in one
/// whose item hasn't, and none of the copy's own files.
#[test]
fn a_machine_under_its_free_mark_has_landed_items_copies_build_output_cleared_and_never_an_unlanded_ones() {
    let w = World::new();
    let ssh = crate::testing::FakeSsh::new();
    ssh.host("box", LOW_DISK);
    crate::machines::add("box", "").unwrap();
    let (dir, project, id, _) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let common = PathBuf::from(git(&dir, &["rev-parse", "--path-format=absolute", "--git-common-dir"]).trim());
    std::fs::create_dir_all(common.join("info")).unwrap();
    std::fs::write(common.join("info/exclude"), ".build\n").unwrap();
    let b = crate::desk::build_files::BuildFiles { clear: vec![".build".into()], trim: vec![] };
    crate::desk::build_files::set(&project, Some(&b)).unwrap();
    crate::desk::hub::landing::disk::allow("box");
    // Its copy on box (played here), on its own branch, a build folder in it.
    let there = dir.join(format!("box-{id}"));
    git(&dir, &["worktree", "add", "-q", "-b", &format!("box/desk-{id}"), &there.to_string_lossy()]);
    build_folder(&there.join(".build"));
    let folder = there.to_string_lossy().to_string();
    w.hub().write(|st| st.desk.item_mut(&id).unwrap().remote = Some(crate::desk::RemoteWork { machine: "box".into(), folder, branch: format!("box/desk-{id}"), ..Default::default() }));
    let look = |w: &World| {
        let p = w.hub().read(|st| crate::desk::hub::landing::disk::places(st).into_iter().find(|p| p.machine == "box")).expect("box is looked at: an item was worked there");
        w.hub().desk_disk_place(&crate::desk::hub::landing::disk::resolved(p));
    };
    // Not landed yet: left as it is.
    look(&w);
    assert!(there.join(".build/debug/deps/cue_lib-1.rlib").exists(), "an item not landed keeps its build output");
    let seen = w.hub().read(|st| st.desk.run.disk.get("box").cloned()).unwrap();
    assert_eq!(seen.free_kb, Some(1000), "box's free space as it said: {seen:?}");
    // Landed: its build output goes, cargo's lock and the copy's own files stay.
    w.hub().write(|st| st.desk.item_mut(&id).unwrap().finish = Some(crate::desk::Finish { step: "checked".into(), ran: vec![crate::desk::Ran { step: "commit".into(), ok: true, ..Default::default() }], ..Default::default() }));
    look(&w);
    assert!(!there.join(".build/debug/deps").exists(), "the landed copy's build output is cleared");
    assert!(there.join(".build/debug/.cargo-lock").exists(), "cargo's lock stays");
    assert!(there.join(".git").exists(), "the copy itself stays");
    let seen = w.hub().read(|st| st.desk.run.disk.get("box").cloned()).unwrap();
    assert!(seen.cleared_kb > 0, "what was cleared there is shown: {seen:?}");
}

/// #1983: finished items' copies on another machine stayed for good (their build folders kept them) and filled its
/// disk. Its look finds them, the lead asks you once, and with your yes a landed one goes, though its item's record
/// has lost it; one with work not committed, and an open item's, stay.
#[test]
fn finished_items_copies_on_another_machine_go_once_you_say_yes_and_ones_with_work_stay() {
    let w = World::new();
    let ssh = crate::testing::FakeSsh::new();
    ssh.host("box", r#"HOME="$FAKE_HOME" SHELL=/bin/sh exec /bin/sh -c "$1""#);
    crate::machines::add("box", "").unwrap();
    let (dir, project, id, _) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let common = PathBuf::from(git(&dir, &["rev-parse", "--path-format=absolute", "--git-common-dir"]).trim());
    std::fs::create_dir_all(common.join("info")).unwrap();
    std::fs::write(common.join("info/exclude"), ".build\n/.claude/\n").unwrap();
    git(&dir, &["update-ref", "refs/cue/landed/main", "HEAD"]);
    // The clone on box (played here): two closed items' copies, both built in, one with an edit never committed; and
    // the open item's.
    let copy = |n: &str| {
        let at = dir.join(format!(".claude/worktrees/desk-{n}"));
        git(&dir, &["worktree", "add", "-q", "-b", &format!("desk/{n}"), &at.to_string_lossy()]);
        build_folder(&at.join(".build"));
        at
    };
    let (landed, half) = (copy("9001"), copy("9002"));
    std::fs::write(half.join("README"), "half done\n").unwrap();
    let open = dir.join(format!("box-{id}"));
    git(&dir, &["worktree", "add", "-q", "-b", &format!("desk/{id}-box"), &open.to_string_lossy()]);
    w.hub().write(|st| {
        let it = st.desk.item(&id).unwrap().clone();
        // Done long ago: only in Cue's database, not in its store (which holds two days' done items).
        for n in ["9001", "9002"] {
            crate::db::desk_put_item(&crate::desk::DeskItem { id: n.into(), state: "done".into(), updated: 1, holder: None, tree: None, remote: None, ..it.clone() });
        }
        st.desk.item_mut(&id).unwrap().remote = Some(crate::desk::RemoteWork { machine: "box".into(), folder: dir.to_string_lossy().to_string(), branch: format!("desk/{id}"), ..Default::default() });
    });
    let lead = desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    w.hub().desk_copies_there_look();
    settle(&w);
    assert!(landed.exists(), "nothing goes before you say so");
    let card = disk_card(&w, &lead).expect("the lead asks");
    let q = card["tool_input"]["questions"][0]["question"].as_str().unwrap().to_string();
    assert!(q.starts_with("Remove 1 finished item's working copy on box ("), "{q}");
    assert!(w.hub().respond(card["id"].as_str().unwrap(), crate::model::Decision { behavior: "allow".into(), answers: Some(json!({ q: "Yes" })), ..Default::default() }));
    settle(&w);
    assert!(!landed.exists(), "the landed one is gone");
    assert_eq!(std::fs::read_to_string(half.join("README")).unwrap(), "half done\n", "one with work not committed stays");
    assert!(open.exists(), "an open item's stays");
    assert!(!crate::desk::hub::landing::disk::allowed("box"), "a yes to copies isn't one to clearing build files");
    assert!(disk_card(&w, &lead).is_none(), "asked once");
}
