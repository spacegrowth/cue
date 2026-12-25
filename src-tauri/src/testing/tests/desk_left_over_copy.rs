//! A copy record left on an item that's done and off every Desk, its folder gone, never holds one of its repository's
//! copies, and the tick clears it (#1414: #760's and #763's held two of a Mac's three for good, so queued items waited
//! on a copy nobody used). An item closed without landing (your pick) lets its copy go, so it leaves no such record.

use super::desk_commit::{item, routed_with};
use crate::testing::World;

fn top(w: &World) -> String {
    super::desk_unstick::top(w)
}

#[test]
fn a_copy_record_whose_item_is_done_and_whose_folder_is_gone_holds_no_copy_and_is_cleared() {
    let w = World::new();
    // One copy at work, two held by records of items done and gone, their folders never there.
    let (_, project, id, _) = routed_with(
        &w,
        |w, _, _| {
            let repo = top(w);
            w.hub().desk_hold_copies(&repo, &[1]);
            w.hub().desk_hold_left_over_copy(&repo, 2, "760");
            w.hub().desk_hold_left_over_copy(&repo, 3, "763");
        },
        |_, _, _| {},
    );
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["tree"]["slot"].as_u64()), (Some("working"), Some(2)), "a free copy, not queued behind #760 and #763: {it}");
    let summary = w.hub().desk_summary(&project, "", false).0;
    assert!(!summary.contains("#760") && !summary.contains("#763"), "{summary}");

    // The tick clears the records themselves, saved so: a restart doesn't bring them back.
    w.hub().desk_tick_now();
    w.settle();
    for gone in ["760", "763"] {
        assert!(w.hub().read(|st| st.desk.item(gone).is_some_and(|i| i.tree.is_none())), "#{gone}'s record cleared");
        assert!(crate::db::desk_get_item(gone).is_some_and(|i| i.tree.is_none()), "#{gone} saved without it");
    }
    // Its own copy is untouched.
    let it = item(&w, &project, "Header jumps");
    assert_eq!(it["tree"]["slot"].as_u64(), Some(2), "{it}");
    assert!(std::path::Path::new(it["tree"]["path"].as_str().unwrap()).is_dir(), "{it}");
    assert_eq!(it["id"].as_str(), Some(id.as_str()));
}

#[test]
fn a_done_items_copy_whose_folder_is_still_there_still_counts() {
    // Only a record with nothing behind it is cleared: one whose folder is there (work may be in it) stays as it is.
    let w = World::new();
    let (_, project, _, _) = routed_with(&w, |w, _, _| w.hub().desk_hold_copies(&top(w), &[2, 3]), |_, _, _| {});
    let it = item(&w, &project, "Header jumps");
    let id = it["id"].as_str().unwrap().to_string();
    w.hub().write(|st| st.desk.item_mut(&id).unwrap().state = "done".into());
    w.hub().desk_tick_now();
    w.settle();
    assert!(w.hub().read(|st| st.desk.item(&id).is_some_and(|i| i.tree.is_some())), "kept: its folder is there");
}

fn git(dir: &str, args: &[&str]) -> String {
    let o = std::process::Command::new(crate::safe_git::git_bin()).arg("-C").arg(dir).args(args).output().unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

/// As the Mac had it (#1414): copy 1 held; on another Desk #760 at work in copy 3 (a branch the lead named), and #763
/// queued after #760 still in copy 2 (its own named branch, work in it, not committed), `also` done to that copy; then
/// Header jumps routed: (its project, the repository).
fn queued_in_its_copy(w: &World, also: impl Fn(&str, &str)) -> (String, String) {
    let (_, project, _, _) = routed_with(
        w,
        |w, _, _| {
            let repo = top(w);
            w.hub().desk_hold_copies(&repo, &[1]);
            w.hub().desk_hold_item_copy(&repo, "another-desk", "760", "working", None, 3, "named-first", true);
            let two = format!("{repo}/.claude/worktrees/desk-2");
            git(&repo, &["worktree", "add", "-q", "-b", "named-second", &two]);
            std::fs::write(format!("{two}/shot.txt"), "work in progress").unwrap();
            std::fs::write(format!("{two}/README"), "half edited\n").unwrap();
            w.hub().desk_hold_item_copy(&repo, "another-desk", "763", "queued", Some("760"), 2, "named-second", true);
            also(&repo, &two);
        },
        |_, _, _| {},
    );
    (project, top(w))
}

/// #760 dropped, so #763, for a session of its own, starts.
fn second_starts(w: &World) {
    let two = super::desk::second(w, "cue-two");
    w.hub().write(|st| st.desk.item_mut("763").unwrap().holder = Some(crate::desk::Holder { sid: two, name: "cue-two".into(), ..Default::default() }));
    w.hub().desk_item_act("760", "drop", "").unwrap();
    w.settle();
    assert_eq!(w.hub().read(|st| st.desk.item("763").map(|i| i.state.clone())).as_deref(), Some("working"), "#763 started");
}

#[test]
fn an_item_queued_after_another_sets_its_copy_aside_and_its_slot_goes_to_an_item_at_work() {
    // An item routed now waited "3 of 3 held, by #1398, #760, #763" though #763 wasn't working in its copy.
    let w = World::new();
    let (project, repo) = queued_in_its_copy(&w, |_, _| {});
    let it = item(&w, &project, "Header jumps");
    assert_eq!((it["state"].as_str(), it["tree"]["slot"].as_u64()), (Some("working"), Some(2)), "#763's slot, as it waits: {it}");

    // #763's copy is set aside, nothing of it lost: its folder moved with its work, its branch let go of (#1989)
    // but still there, at the copy's commit.
    let waits = w.hub().read(|st| st.desk.item("763").cloned()).unwrap();
    assert!(waits.tree.is_none(), "it holds no copy while it waits: {waits:?}");
    assert_eq!(waits.state, "queued");
    let k = waits.kept_copy.clone().expect("its copy kept for it");
    assert!(k.path.ends_with("kept-763"), "{k:?}");
    assert_eq!(std::fs::read_to_string(format!("{}/shot.txt", k.path)).unwrap(), "work in progress");
    assert_eq!(k.branch, "named-second");
    assert_eq!(git(&k.path, &["branch", "--show-current"]), "", "its branch let go of");
    assert_eq!(git(&k.path, &["rev-parse", "HEAD"]), git(&repo, &["rev-parse", "refs/heads/named-second"]), "at its branch's tip");
    assert!(w.hub().read(|st| st.desk.kept.iter().all(|x| x.id != "763")), "not listed among Kept copies: it's still its own");
    // #760, at work, keeps its own.
    assert!(w.hub().read(|st| st.desk.item("760").is_some_and(|i| i.tree.as_ref().is_some_and(|t| t.slot == 3))));
    let summary = w.hub().desk_summary(&project, "", false).0;
    assert!(!summary.contains("#763"), "{summary}");

    // #763 starts: its copy is back on its branch, with its work still not committed.
    second_starts(&w);
    let t = w.hub().read(|st| st.desk.item("763").and_then(|i| i.tree.clone())).expect("a copy again");
    assert_eq!(git(&t.path, &["branch", "--show-current"]), "named-second");
    assert_eq!(std::fs::read_to_string(format!("{}/shot.txt", t.path)).unwrap(), "work in progress");
    assert_eq!(std::fs::read_to_string(format!("{}/README", t.path)).unwrap(), "half edited\n");
    assert_eq!(git(&t.path, &["status", "--porcelain"]), "M README", "still not committed");
    assert!(!std::path::Path::new(&k.path).exists(), "moved, not copied");
    assert!(w.hub().read(|st| st.desk.item("763").is_some_and(|i| i.kept_copy.is_none())));
}

#[test]
fn a_waiting_items_copy_git_wont_move_stays_its_copy_on_its_branch() {
    // #1990: its branch was let go of though the copy stayed in its slot, so the item would start in a new copy
    // without its work.
    let w = World::new();
    let (_, repo) = queued_in_its_copy(&w, |repo, two| { git(repo, &["worktree", "lock", two]); });
    let t = w.hub().read(|st| st.desk.item("763").and_then(|i| i.tree.clone())).expect("still its copy");
    assert_eq!(t.path, format!("{repo}/.claude/worktrees/desk-2"));
    assert_eq!(git(&t.path, &["branch", "--show-current"]), "named-second");
    assert_eq!(std::fs::read_to_string(format!("{}/shot.txt", t.path)).unwrap(), "work in progress");
}

#[test]
fn a_set_aside_copy_that_cant_go_back_on_its_branch_stays_where_the_item_says_it_is() {
    // #1990: its branch went on elsewhere while it waited, and it has work not committed: both are left as they are,
    // and the copy isn't left in a slot nothing names.
    let w = World::new();
    let (_, repo) = queued_in_its_copy(&w, |_, _| {});
    let tree = git(&repo, &["rev-parse", "named-second^{tree}"]);
    let on = git(&repo, &["commit-tree", &tree, "-p", "named-second", "-m", "went on"]);
    git(&repo, &["update-ref", "refs/heads/named-second", &on]);
    second_starts(&w);
    let i = w.hub().read(|st| st.desk.item("763").cloned()).unwrap();
    assert!(i.tree.is_none() && i.copy_failed, "{i:?}");
    let k = i.kept_copy.expect("its kept copy still named");
    assert_eq!(std::fs::read_to_string(format!("{}/shot.txt", k.path)).unwrap(), "work in progress");
    assert_eq!(std::fs::read_to_string(format!("{}/README", k.path)).unwrap(), "half edited\n");
    assert_eq!(git(&repo, &["rev-parse", "refs/heads/named-second"]), on, "its branch as it went on");
}

#[test]
fn a_set_aside_copy_moving_up_to_its_branch_never_writes_over_an_ignored_file() {
    // #1990: with only an ignored file of its own, a copy counts as clean; its branch has that file now.
    let w = World::new();
    let (_, repo) = queued_in_its_copy(&w, |_, two| { git(two, &["checkout", "-q", "README"]); });
    std::fs::write(format!("{repo}/shot.txt"), "another's").unwrap();
    git(&repo, &["add", "-f", "shot.txt"]);
    git(&repo, &["commit", "-q", "-m", "shot"]);
    git(&repo, &["update-ref", "refs/heads/named-second", "HEAD"]);
    second_starts(&w);
    let k = w.hub().read(|st| st.desk.item("763").and_then(|i| i.kept_copy.clone())).expect("its kept copy still named");
    assert_eq!(std::fs::read_to_string(format!("{}/shot.txt", k.path)).unwrap(), "work in progress");
}

#[test]
fn an_item_routed_after_another_while_in_its_copy_gets_the_same_work_back_when_it_starts() {
    // The way #763 got there: at work in its copy, the lead routed it after another item. It waits with no copy,
    // and its work comes back with it when that one is done.
    let w = World::new();
    let (_, project, a, _) = routed_with(&w, |_, _, _| {}, |_, _, _| {});
    let lead = super::desk::desk(&w, &project)["lead"]["sid"].as_str().unwrap().to_string();
    let two = super::desk::second(&w, "cue-two");
    super::desk::ends(&w, &lead, "ITEM: Footer\nROUTE: #new -> cue-two | why: footer");
    let f = item(&w, &project, "Footer");
    let b = f["id"].as_str().unwrap().to_string();
    let path = f["tree"]["path"].as_str().unwrap_or_else(|| panic!("Footer at work in a copy: {f}")).to_string();
    std::fs::write(format!("{path}/footer.txt"), "half done").unwrap();

    super::desk::ends(&w, &lead, &format!("ROUTE: #{b} -> cue-two | after: #{a} | why: same file"));
    w.hub().desk_tick_now();
    w.settle();
    let f = item(&w, &project, "Footer");
    assert_eq!((f["state"].as_str(), f["after"].as_str()), (Some("queued"), Some(a.as_str())), "{f}");
    assert!(f["tree"].is_null(), "no copy while it waits: {f}");
    let k = w.hub().read(|st| st.desk.item(&b).and_then(|i| i.kept_copy.clone())).expect("its copy set aside");
    assert_eq!(std::fs::read_to_string(format!("{}/footer.txt", k.path)).unwrap(), "half done");

    // Header jumps done: Footer starts, its work back in its copy.
    w.hub().desk_item_act(&a, "drop", "").unwrap();
    w.settle();
    let f = item(&w, &project, "Footer");
    assert_eq!(f["state"], "working", "{f}");
    let now = f["tree"]["path"].as_str().unwrap_or_else(|| panic!("a copy again: {f}")).to_string();
    assert_eq!(std::fs::read_to_string(format!("{now}/footer.txt")).unwrap(), "half done", "{f}");
    assert!(w.hosted.sent().iter().any(|(s, t)| *s == two && t.contains(&format!("Desk item #{b}")) && t.contains(&now)), "told where");
}

#[test]
fn a_pick_on_an_item_at_work_in_its_copy_lets_the_copy_go_for_the_next_item() {
    // The cause: a pick closed the item without landing it and left its copy record on it, so the copy stayed held
    // by an item done and soon off every Desk.
    let w = World::new();
    let (_, project, id, h) = routed_with(&w, |w, _, _| w.hub().desk_hold_copies(&top(w), &[2, 3]), |_, _, _| {});
    assert_eq!(item(&w, &project, "Header jumps")["tree"]["slot"].as_u64(), Some(1));
    super::desk::ends(&w, &h, &format!("Two ways: A or B.\nIF PICKED: #{id} | A | task | Keep the header | by: new\nIF PICKED: #{id} | B | task | Pin the header | by: new"));
    w.hub().desk_queue_for(&top(&w));

    let done = w.hub().desk_item_act(&id, "pick", "B").unwrap();
    assert_eq!(done.state, "done");
    w.settle();
    assert!(w.hub().read(|st| st.desk.item(&id).is_some_and(|i| i.tree.is_none())), "its copy let go with it");
    assert_eq!(w.hub().read(|st| st.desk.item("waits-elsewhere").map(|i| i.state.clone())).as_deref(), Some("working"), "the item waiting for a copy got it");
}
