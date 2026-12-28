//! Install: Right away (#1731, desk/lands.rs `installs_right_away`): an item is installed as soon as it lands, so a
//! full run that then fails on an item's commit (full_run.rs) takes that change back off main instead of closing main
//! for hours: a commit that undoes it, made without touching any file (`git merge-tree`, a clash only in files the
//! project rebuilds settled as a landing settles it, settle.rs), moved onto main as a landing is, others' unsaved edits
//! in the main checkout kept (land_keep.rs). The item is opened again with its holder, told how to put its change back
//! in its copy, and the app is put back on the last commit that passed while it runs the broken one (`app_put_back`).
//! Main closes (main_closed.rs) only when the change can't be taken back cleanly: later work changed the same lines
//! (or the same screenshot, which is never settled to the item's old copy, #1908), main kept moving, or git refused.

use crate::desk::hub::landing::full_run_kit::FullRunState;
use crate::desk::hub::landing::git::{because, git};
use crate::desk::hub::landing::in_place::{main_head, on_item_branch};
use crate::desk::hub::landing::main_line::{in_progress, main_checkout};
use crate::desk::hub::landing::tree_files::rev;
use crate::desk::hub::prelude::*;

/// The first line of the commit that takes `subject`'s change back off main.
pub(crate) fn back_message(subject: &str) -> String {
    format!("Take back \"{subject}\": the full test run failed on it")
}

/// Commit `commit` of `repo` (its subject `subject`) taken back off its main line, or off `on` (its Desk's own branch for
/// finished work, #1746; "" for the main line): the commit that did it, or why it couldn't be done cleanly (nothing
/// moved then). Tried again when main moved meanwhile, three times at most.
pub(crate) fn take_back(repo: &str, on: &str, commit: &str, subject: &str) -> Result<String, String> {
    let (top, line) = main_checkout(repo).ok_or("Cue can't read the main checkout")?;
    if !on.is_empty() && on != line {
        return take_back_on(&top, on, commit, subject);
    }
    if line.is_empty() {
        return Err("the main checkout isn't on a branch".into());
    }
    for _ in 0..3 {
        let tip = main_head(&top).ok_or("Cue can't read the main line")?;
        let back = back_commit(&top, commit, &tip, subject)?;
        if on_item_branch(&top).is_none() {
            if let Some(what) = in_progress(&top) {
                return Err(format!("the main checkout is in the middle of {what}"));
            }
        }
        match crate::desk::hub::landing::land_keep::fast_forward_keeping_edits(&top, &tip, &back) {
            Ok(()) => return Ok(back),
            // A landing moved main meanwhile: made again on top of it.
            Err(_) if main_head(&top).as_deref() != Some(tip.as_str()) => continue,
            Err(why) => return Err(because(format!("git wouldn't move {line} in the main checkout"), &why)),
        }
    }
    Err("main kept moving while Cue took it back".into())
}

/// `take_back` on branch `on` of `top`, a branch no folder has open: the branch moved to the commit that takes it
/// back (only if still where it was), no file touched.
fn take_back_on(top: &str, on: &str, commit: &str, subject: &str) -> Result<String, String> {
    if let Some(at) = crate::desk::hub::landing::item_branch::open_in(top, on) {
        return Err(format!("{on} is open in {at}, so Cue won't move it"));
    }
    for _ in 0..3 {
        let tip = rev(top, &format!("refs/heads/{on}")).ok_or_else(|| format!("Cue can't read {on}"))?;
        let back = back_commit(top, commit, &tip, subject)?;
        match crate::desk::hub::landing::git::git_said("", top, &[], &["update-ref", "-m", "cue: take back", &format!("refs/heads/{on}"), &back, &tip]) {
            Ok(_) => return Ok(back),
            Err(_) if rev(top, &format!("refs/heads/{on}")).as_deref() != Some(tip.as_str()) => continue,
            Err(why) => return Err(because(format!("git wouldn't move {on}"), &why)),
        }
    }
    Err(format!("{on} kept moving while Cue took it back"))
}

/// The commit undoing `commit` on top of `tip` (main's head) in `top`: main as it is, less what `commit` changed
/// against its first parent.
fn back_commit(top: &str, commit: &str, tip: &str, subject: &str) -> Result<String, String> {
    let short = commit.get(..7).unwrap_or(commit);
    if !crate::install::self_install::is_ancestor(top, commit, tip) {
        return Err(format!("commit {short} is no longer on main"));
    }
    let parent = rev(top, &format!("{commit}^1")).ok_or(format!("commit {short} has nothing before it to go back to"))?;
    let filters = crate::safe_git::no_repo_filters("", top);
    let (out, code) = crate::safe_git::run("", top, &filters, &["merge-tree", "--write-tree", "--name-only", "--merge-base", commit, tip, &parent]).map_err(|e| format!("git couldn't work out how to take it back: {e}"))?;
    let tree = out.lines().next().unwrap_or("").trim().to_string();
    let tree = if code == 0 {
        tree
    } else {
        let files: Vec<&str> = out.lines().skip(1).take_while(|l| !l.is_empty()).collect();
        settled_back(top, &tree, tip, &parent, &files)?
    };
    if tree.is_empty() {
        return Err("git couldn't work out how to take it back".into());
    }
    let tree = crate::desk::hub::landing::inventory::fresh_tree(top, &tree).unwrap_or(tree);
    git("", top, &[], &["commit-tree", &tree, "-p", tip, "-m", &back_message(subject)]).map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).ok_or("git couldn't make the commit that takes it back".into())
}

/// A take-back's clash in `files` (merge `tree` of main's head `tip` and `parent`, what was there before the item)
/// settled only where main's copy is the right one: files the landing rebuilds. A clash in any other file, a screenshot
/// baseline too, means work that landed after the item changed that file: taking `parent`'s copy (#1908, what
/// `cue-settle=item` would do, as landing an item) would undo that later work, so nothing is taken back then.
fn settled_back(top: &str, tree: &str, tip: &str, parent: &str, files: &[&str]) -> Result<String, String> {
    use crate::desk::hub::landing::settle::{settled, sides, Side};
    let later = || format!("work landed after it changed the same files, so taking it back would undo that work too, in {}", files.join(", "));
    match sides(top, tip, files) {
        Some(s) if s.iter().all(|(_, side)| *side == Side::Rebuilt) => settled(top, tree, tip, parent, files).map(|(t, _)| t).ok_or_else(later),
        _ => Err(later()),
    }
}

/// What came of taking a failed run's item commits back off main (Install: Right away).
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Back {
    /// Whether it was tried at all (the Desk installs right away, and an item was to blame).
    pub tried: bool,
    /// Each item taken back: (its id, its commit, the commit that took it back).
    pub done: Vec<(String, String, String)>,
    /// Those of its commits that are merges (a helper's branch, #2037).
    pub merges: Vec<String>,
    /// Why one couldn't be taken back ("": all were): main then closes as before.
    pub failed: String,
}

impl Back {
    /// Every breaking item commit is off main: main needn't close.
    pub(crate) fn all(&self) -> bool {
        self.tried && self.failed.is_empty() && !self.done.is_empty()
    }

    /// What the holder of item `id` reads more of, when its change was taken back.
    pub(crate) fn words_for(&self, id: &str) -> String {
        // Taken back newest first: put back oldest first.
        let mine: Vec<(&str, &str)> = self.done.iter().rev().filter(|(i, ..)| i == id).map(|(_, c, b)| (c.as_str(), b.as_str())).collect();
        if mine.is_empty() { String::new() } else { holder_words(&mine, mine.iter().any(|(c, _)| self.merges.iter().any(|m| m == c))) }
    }

    /// The sentence the lead's line on the failed run carries of it.
    pub(crate) fn lead_words(&self) -> String {
        if !self.tried {
            return String::new();
        }
        let mut ids: Vec<String> = self.done.iter().map(|(i, ..)| format!("#{i}")).collect();
        ids.dedup();
        match (self.all(), ids.is_empty()) {
            (true, _) => format!(" Its change ({}) was taken back off main, so main stays open; the app goes back to the last version that passed.", ids.join(", ")),
            (false, true) => format!(" It couldn't be taken back off main: {}.", self.failed),
            (false, false) => format!(" {} was taken back off main, but not all of it: {}.", ids.join(", "), self.failed),
        }
    }
}

/// Item commits `items` ((id, commit, subject), oldest first) taken back off `repo`'s main line, newest first so each
/// undoes cleanly over the ones after it. The first that can't be stops the rest.
pub(crate) fn take_back_all(repo: &str, on: &str, items: &[(String, String, String)]) -> Back {
    let mut back = Back { tried: true, ..Default::default() };
    for (id, commit, subject) in items.iter().rev() {
        match take_back(repo, on, commit, subject) {
            Ok(b) => {
                if rev(repo, &format!("{commit}^2")).is_some() {
                    back.merges.push(commit.clone());
                }
                back.done.push((id.clone(), commit.clone(), b))
            }
            Err(why) => {
                back.failed = format!("#{id}: {why}");
                break;
            }
        }
    }
    back
}

/// What the holder of an item whose change was taken back reads when it's opened again (`mine`: its commits, oldest
/// first, each with the commit that took it back): its copy starts from main without the change, so it puts it back
/// first. `merges`: one of them is a merge, put back as what it brought onto main.
pub(crate) fn holder_words(mine: &[(&str, &str)], merges: bool) -> String {
    let short = |s: &str| s.get(..10).unwrap_or(s).to_string();
    let commits: Vec<String> = mine.iter().map(|(c, _)| short(c)).collect();
    let backs: Vec<String> = mine.iter().map(|(_, b)| short(b)).collect();
    let how = if merges { "-m 1 " } else { "" };
    format!("\nIts change was taken back off main ({}) so main and the app keep working. Start by putting it back in your copy (git cherry-pick {how}{}), then fix what failed and say DONE again.", backs.join(", "), commits.join(" "))
}

impl Hub {
    /// The app put back on the last commit that passed (#1731), when `s` says to (`back_to`) and it still runs the
    /// change the full run failed on (`back_from`): started once no install is going, then not asked again. One
    /// that won't start is tried at the next look.
    pub(crate) fn app_put_back(&self, desk: &str, repo: &str, s: &mut FullRunState, now: u64) {
        if s.back_to.is_empty() {
            return;
        }
        let inst = self.installer();
        // It doesn't run that change: never had it, or has it taken back already (a later install).
        if !inst.has(repo, &s.back_from) || (!s.back_after.is_empty() && inst.has(repo, &s.back_after)) {
            (s.back_to, s.back_from, s.back_after) = (String::new(), String::new(), String::new());
            return;
        }
        if inst.status().is_some_and(|st| crate::desk::hub::landing::install::installing(&st.step)) {
            return;
        }
        let at = s.back_to.get(..7).unwrap_or(&s.back_to).to_string();
        match inst.start(repo, &s.back_to, &format!("desk-back-{now}")) {
            Ok(()) => {
                (s.back_to, s.back_from, s.back_after) = (String::new(), String::new(), String::new());
                // At the window's bottom at once (#1752): no item goes with it, so nothing else shows it.
                self.desk_install_watch();
                let words = format!("Cue is being put back on main at {at}, the last version the full test run passed, so the app doesn't run the change that broke it.");
                self.desk_feed_line(desk, crate::desk::feed::ChangeKind::Installed, &words, &format!("put back on {at}"));
            }
            Err(e) => eprintln!("cue: desk: the app couldn't be put back on {at}: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(dir: &std::path::Path, args: &[&str]) -> String {
        let out = std::process::Command::new("git").arg("-C").arg(dir).args(args).env("GIT_CONFIG_GLOBAL", "/dev/null").output().unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// A fresh repository on main, its folder removed again when the test is over.
    struct Repo(std::path::PathBuf);

    impl Drop for Repo {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn repo(name: &str) -> (Repo, std::path::PathBuf) {
        let p = std::env::temp_dir().join(format!("cue-take-back-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        let p = std::fs::canonicalize(&p).unwrap();
        g(&p, &["init", "-q", "-b", "main"]);
        g(&p, &["config", "user.email", "t@example.com"]);
        g(&p, &["config", "user.name", "T"]);
        (Repo(p.clone()), p)
    }

    fn commit(p: &std::path::Path, file: &str, text: &str, msg: &str) -> String {
        std::fs::write(p.join(file), text).unwrap();
        g(p, &["add", file]);
        g(p, &["commit", "-q", "-m", msg]);
        g(p, &["rev-parse", "HEAD"])
    }

    #[test]
    fn a_breaking_change_is_taken_back_and_what_landed_after_it_stays() {
        let (_d, p) = repo("clean");
        commit(&p, "a.txt", "one\n", "start");
        let bad = commit(&p, "a.txt", "broken\n", "Footer (#12)");
        commit(&p, "b.txt", "later\n", "Header (#13)");
        // Someone's unsaved edit in the main checkout stays.
        std::fs::write(p.join("c.txt"), "theirs\n").unwrap();
        let repo = p.to_string_lossy().to_string();
        let back = take_back(&repo, "", &bad, "Footer (#12)").expect("taken back");
        assert_eq!(g(&p, &["rev-parse", "HEAD"]), back, "main moved to it");
        assert_eq!(std::fs::read_to_string(p.join("a.txt")).unwrap(), "one\n", "the change is gone");
        assert_eq!(std::fs::read_to_string(p.join("b.txt")).unwrap(), "later\n", "later work stays");
        assert_eq!(std::fs::read_to_string(p.join("c.txt")).unwrap(), "theirs\n");
        assert_eq!(g(&p, &["log", "-1", "--format=%s"]), back_message("Footer (#12)"));
    }

    #[test]
    fn a_change_later_work_built_on_isnt_taken_back_and_main_stays_as_it_was() {
        let (_d, p) = repo("clash");
        commit(&p, "a.txt", "one\n", "start");
        let bad = commit(&p, "a.txt", "broken\n", "Footer (#12)");
        let head = commit(&p, "a.txt", "broken, then more\n", "Header (#13)");
        let repo = p.to_string_lossy().to_string();
        let why = take_back(&repo, "", &bad, "Footer (#12)").expect_err("clashes");
        assert!(why.contains("same files") && why.contains("a.txt"), "{why}");
        assert_eq!(g(&p, &["rev-parse", "HEAD"]), head, "nothing moved");
        // A commit main no longer has isn't taken back either.
        assert!(take_back(&repo, "", "0123456789012345678901234567890123456789", "x").is_err());
    }

    #[test]
    fn a_baseline_a_later_item_rerecorded_stops_the_take_back_and_its_work_stays() {
        // #1908: #1895 and then #1898 both re-recorded the same screenshot; taking #1895 back put the screenshot from
        // before #1895 back, undoing #1898's. Baselines settle as the item's copy when an item lands, never here.
        let (_d, p) = repo("baseline");
        commit(&p, ".gitattributes", "baseline/** cue-settle=item\ninventory.md cue-settle=rebuilt\n", "attrs");
        std::fs::create_dir_all(p.join("baseline")).unwrap();
        commit(&p, "baseline/x.png", "\0png before\0", "start");
        let bad = commit(&p, "baseline/x.png", "\0png first item\0", "Strip (#1895)");
        let head = commit(&p, "baseline/x.png", "\0png later item\0", "Box (#1898)");
        let why = take_back(&p.to_string_lossy(), "", &bad, "Strip (#1895)").expect_err("a later item changed the same file");
        assert!(why.contains("same files") && why.contains("baseline/x.png"), "{why}");
        assert_eq!(g(&p, &["rev-parse", "HEAD"]), head, "nothing moved");
        assert_eq!(std::fs::read(p.join("baseline/x.png")).unwrap(), b"\0png later item\0", "the later item's screenshot stays");
        // A file the landing rebuilds still settles as main has it: the take-back goes through.
        let (_e, q) = repo("rebuilt");
        commit(&q, ".gitattributes", "inventory.md cue-settle=rebuilt\n", "attrs");
        commit(&q, "inventory.md", "v0\n", "start");
        std::fs::write(q.join("a.txt"), "broken\n").unwrap();
        g(&q, &["add", "a.txt"]);
        let bad = commit(&q, "inventory.md", "v1\n", "Footer (#12)");
        commit(&q, "inventory.md", "v2\n", "Header (#13)");
        let back = take_back(&q.to_string_lossy(), "", &bad, "Footer (#12)").expect("taken back");
        assert!(!g(&q, &["ls-tree", "--name-only", &back]).lines().any(|l| l == "a.txt"), "the item's own change is gone");
        assert_eq!(g(&q, &["show", &format!("{back}:inventory.md")]), "v2", "main's copy of what the landing rebuilds");
    }

    #[test]
    fn on_the_desks_own_branch_the_change_is_taken_back_there_and_main_and_the_folder_stay() {
        // #1746: a Desk that sends finished work to `ship`: its broken change comes off ship, main never touched.
        let (_d, p) = repo("line");
        let main = commit(&p, "a.txt", "one\n", "start");
        g(&p, &["switch", "-q", "-c", "ship"]);
        let bad = commit(&p, "a.txt", "broken\n", "Footer (#12)");
        commit(&p, "b.txt", "later\n", "Header (#13)");
        g(&p, &["switch", "-q", "main"]);
        let repo = p.to_string_lossy().to_string();
        let back = take_back(&repo, "ship", &bad, "Footer (#12)").expect("taken back");
        assert_eq!(g(&p, &["rev-parse", "ship"]), back, "ship moved to it");
        assert_eq!(g(&p, &["show", "ship:a.txt"]), "one");
        assert_eq!(g(&p, &["show", "ship:b.txt"]), "later", "later work stays");
        assert_eq!((g(&p, &["rev-parse", "HEAD"]), g(&p, &["branch", "--show-current"])), (main, "main".to_string()), "main and the folder untouched");
    }
}
