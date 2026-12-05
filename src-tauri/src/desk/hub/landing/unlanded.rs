//! An item is done only once every commit on its own branch is on main (#448). An item's own branch is
//! `desk/<item>` (its copy's, desk/hub/landing/trees.rs) or `desk/<item>-again` (its copy made again after the first was taken
//! back). Cue removes a copy's branch as it lands, so one still there with work main doesn't have is work that never
//! landed.
//!
//! How #417's rounds 2 and 3 were left on its branch: its first round landed from its copy. Reopened, every copy was
//! in use, so the lead started it "without waiting for a copy" (it works where its holder is, the main checkout). Its
//! holder made a worktree of its own on `desk/417` and committed there. At its DONE Cue only looked at the main
//! checkout: nothing new there, its first round's commit on main, so it went to check and was closed. Now a worktree
//! on the item's own branch is merged as its crew's is (desk/hub/landing/finish.rs `item_folders`), and anything still left
//! on its branch keeps it to check: "2 changes not landed yet", and Looks right says so instead of closing it.
//!
//! And a reopened item (sent back from your check) is done again only once something new of it landed on main since
//! (#448): #418, reopened, was said DONE as "already on main" with no new commit. With nothing new, its DONE sends it
//! back to its session, never to you.

use crate::desk::hub::landing::git::git;
use crate::desk::hub::landing::main_line::{main_checkout, main_ref, same_dir};
use crate::desk::hub::prelude::*;
use crate::desk::DeskItem;

/// Item `id`'s own branches.
pub(crate) fn own_branches(id: &str) -> [String; 2] {
    [format!("desk/{id}"), format!("desk/{id}-again")]
}

/// The worktrees of `top`'s repository on item `id`'s own branches, but `skip` (its own copy, landed as one): a
/// worktree its holder made itself.
pub(crate) fn branch_trees(top: &str, id: &str, skip: Option<&str>) -> Vec<String> {
    let Some(list) = git("", top, &[], &["worktree", "list", "--porcelain"]) else { return Vec::new() };
    let own = own_branches(id);
    let mut out = Vec::new();
    let mut path = "";
    for line in list.lines() {
        if let Some(p) = line.strip_prefix("worktree ") {
            path = p;
        } else if let Some(b) = line.strip_prefix("branch refs/heads/") {
            if own.iter().any(|o| o == b) && !skip.is_some_and(|s| same_dir(s, path)) && std::path::Path::new(path).is_dir() {
                out.push(path.to_string());
            }
        }
    }
    out
}

/// The branches besides main that work of a Desk counts as landed on (#1190, #1223, #1329): `lines` (its Desk's branch
/// for finished work, the one a copy was set to land on, the one an item says it was committed on), each once,
/// none empty. Every "is it landed?" check takes these, so a Desk that puts finished work on a branch sees it landed.
pub(crate) fn lines_of<'a>(lines: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for l in lines.into_iter().map(str::trim).filter(|l| !l.is_empty()) {
        if !out.iter().any(|o| o == l) {
            out.push(l.to_string());
        }
    }
    out
}

/// Item `it`'s lines besides main (`lines_of`): its Desk's branch for finished work as set now, the one its answer at
/// DONE named (#1333), the one its copy lands on, and the one it says it was committed on.
pub(crate) fn item_lines(it: &DeskItem) -> Vec<String> {
    let desk = crate::desk::lands::onto_of(crate::desk::hub::landing::other_repo::lands_project(it));
    let answer = it.landing.as_ref().map_or("", |a| a.onto.as_str());
    lines_of([desk.as_str(), answer, it.tree.as_ref().map_or("", |t| t.onto.as_str()), it.committed_on.as_str()])
}

/// Where landed work of `repo` can be: its main line (as `main_ref` names it: a main checkout switched to a side
/// branch doesn't make that branch landed), then each branch of `lines` here and as its remote has it, as (name shown, tip). A branch
/// that's the main line already is looked at once.
pub(crate) fn line_tips(repo: &str, lines: &[String]) -> Vec<(String, String)> {
    let rev = |what: &str| git("", repo, &[], &["rev-parse", "-q", "--verify", &format!("{what}^{{commit}}")]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let mains: Vec<String> = main_ref(repo).into_iter().collect();
    let mut tips = Vec::new();
    for m in &mains {
        tips.extend(rev(&format!("refs/heads/{m}")).map(|t| (m.clone(), t)));
    }
    for line in lines.iter().filter(|l| !mains.contains(l)) {
        tips.extend(rev(&format!("refs/heads/{line}")).map(|t| (line.clone(), t)));
        tips.extend(crate::desk::hub::landing::item_branch::remote_tip(repo, line).map(|t| (line.clone(), t)));
    }
    tips
}

/// The line of `repo` (main, or one of `lines`) whose history holds commit `full`, as (name shown, tip).
pub(crate) fn landed_on(repo: &str, full: &str, lines: &[String]) -> Option<(String, String)> {
    line_tips(repo, lines).into_iter().find(|(_, tip)| crate::install::self_install::is_ancestor(repo, full, tip))
}

/// How many of item `id`'s changes on its own branches in `top`'s repository aren't landed (on main or one of
/// `lines`), branches in `keep` (a dropped copy's work you kept) left out.
pub(crate) fn unlanded_in(top: &str, id: &str, keep: &[String], lines: &[String]) -> usize {
    own_branches(id).iter().filter(|b| !keep.contains(b)).map(|b| left_on(top, b, lines)).sum()
}

/// How many changes on branch `b` of `top`'s repository aren't landed, as `rev_left`: none when there's no such branch.
pub(crate) fn left_on(top: &str, b: &str, lines: &[String]) -> usize {
    rev_left(top, &format!("refs/heads/{b}"), lines)
}

/// How many changes up to `rev` (a branch, a commit) of `top`'s repository aren't landed: none when main or one of
/// `lines` (#1329) has all of it (in its history, merged, or landed as one squash); else the fewest any of them lacks,
/// one with only merges lacking counting one.
pub(crate) fn rev_left(top: &str, rev_of: &str, lines: &[String]) -> usize {
    let rev = |what: String| git("", top, &[], &["rev-parse", "-q", "--verify", &what]).map(|s| s.trim().to_string());
    let Some(tip) = rev(format!("{rev_of}^{{commit}}")) else { return 0 };
    let tips = line_tips(top, lines);
    if tips.is_empty() {
        return 0;
    }
    let filters = crate::safe_git::no_repo_filters("", top);
    let mut fewest = usize::MAX;
    for (_, line) in &tips {
        if matches!(crate::safe_git::run("", top, &[], &["merge-base", "--is-ancestor", &tip, line]), Ok((_, 0))) {
            return 0;
        }
        // The line with it merged in is the line as it is: all its changes are there already.
        let Some(line_tree) = rev(format!("{line}^{{tree}}")) else { continue };
        if let Ok((out, 0)) = crate::safe_git::run("", top, &filters, &["merge-tree", "--write-tree", line, &tip]) {
            if out.lines().next().map(str::trim) == Some(line_tree.as_str()) {
                return 0;
            }
        }
        let cherry = git("", top, &[], &["cherry", line, &tip]).unwrap_or_default();
        fewest = fewest.min(cherry.lines().filter(|l| l.starts_with('+')).count().max(1));
    }
    if fewest == usize::MAX { 0 } else { fewest }
}

/// git's `--since` for commits made after `at` (ms): from the next whole second. git dates a commit to the second, so
/// a commit made before the reopen in the same second (the one that landed it, or any other there: #721) would
/// otherwise count as made since; nothing made in answer to a reopen lands within the second it was sent.
fn since_after(at: u64) -> String {
    format!("--since=@{}", at / 1000 + 1)
}

/// Whether a commit landed in `top` (on main or one of `lines`) since `at` (ms) changed one of `paths`, other than the
/// item's own commits Cue already knew of when it was reopened (`known`, full or short).
fn committed_since(top: &str, at: u64, paths: &[String], known: &[String], lines: &[String]) -> bool {
    if paths.is_empty() {
        return false;
    }
    let since = since_after(at);
    let old = |c: &str| known.iter().any(|k| !k.is_empty() && (c.starts_with(k.as_str()) || k.starts_with(c)));
    line_tips(top, lines).iter().any(|(_, tip)| {
        let mut args = vec!["log", "--max-count=50", "--format=%H", since.as_str(), tip.as_str(), "--"];
        args.extend(paths.iter().map(String::as_str));
        git("", top, &[], &args).is_some_and(|o| o.lines().map(str::trim).any(|c| !c.is_empty() && !old(c)))
    })
}

/// Whether a commit on main since `at` (ms) changed one of `files` (absolute, outside the item's folder) in its own
/// repository: work landed in a repository beside the project's (#465: a private one linked into it, whose commits
/// the project's main never shows). A file whose folder is gone is left out.
fn landed_elsewhere(files: &[String], at: u64, known: &[String], lines: &[String]) -> bool {
    let mut tops: Vec<(String, Option<String>)> = Vec::new();
    let mut by_main: Vec<(String, Vec<String>)> = Vec::new();
    for f in files {
        let path = std::path::Path::new(f);
        let (Some(dir), Some(name)) = (path.parent().and_then(|d| std::fs::canonicalize(d).ok()), path.file_name()) else { continue };
        let dir = dir.to_string_lossy().to_string();
        let top = match tops.iter().find(|(d, _)| *d == dir) {
            Some((_, t)) => t.clone(),
            None => {
                let t = git("", &dir, &[], &["rev-parse", "--show-toplevel"]).map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
                tops.push((dir.clone(), t.clone()));
                t
            }
        };
        let Some(top) = top else { continue };
        let Some(rel) = std::path::Path::new(&dir).join(name).strip_prefix(&top).ok().map(|r| r.to_string_lossy().to_string()) else { continue };
        let Some((main, _)) = main_checkout(&top) else { continue };
        match by_main.iter_mut().find(|(m, _)| same_dir(m, &main)) {
            Some((_, paths)) => paths.push(rel),
            None => by_main.push((main, vec![rel])),
        }
    }
    by_main.iter().any(|(main, paths)| committed_since(main, at, paths, known, lines))
}

/// Whether a commit on one of item `id`'s own branches in `top`'s repository made since `at` (ms) is landed now (on
/// main or one of `lines`).
fn branch_landed_since(top: &str, id: &str, at: u64, lines: &[String]) -> bool {
    let since = since_after(at);
    own_branches(id).iter().any(|b| {
        let made = git("", top, &[], &["rev-list", "--max-count=50", &since, &format!("refs/heads/{b}"), "--"]).unwrap_or_default();
        made.lines().map(str::trim).filter(|c| !c.is_empty()).any(|c| landed_on(top, c, lines).is_some())
    })
}

/// Whether an item's "done when" says it won't change the repository: "no code changes", "no commit", "nothing in
/// the repo changes". The lead says so for mocks, docs and plans, and for work done elsewhere (another machine, a
/// service): none of it takes or waits for a copy, and its DONE with no commit goes to you to check.
pub(crate) fn rules_out_code(done_when: &str) -> bool {
    // Clause by clause, so "no code" means no code there, not "no code path panics".
    done_when.split([';', ',', '.', ':', '\n']).any(|clause| {
        let w: String = clause.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
        let w = format!(" {} ", w.split_whitespace().map(|x| if x == "repository" { "repo" } else { x }).collect::<Vec<_>>().join(" "));
        w.ends_with(" no code ") || w.ends_with(" no commit ") || w.ends_with(" no commits ") || KEEPS_THE_REPO.iter().any(|p| w.contains(p))
    })
}

/// Words in a "done when" that say the repository won't change, wherever they sit in a clause.
const KEEPS_THE_REPO: [&str; 15] = [
    " no code at all ",
    " no code needed ",
    " no code change ",
    " no code changes ",
    " nothing in the repo changes ",
    " nothing in the repo is changed ",
    " no repo changes ",
    " no changes to the repo ",
    " no change to the repo ",
    " repo is unchanged ",
    " repo stays unchanged ",
    " repo unchanged ",
    " doesn t change the repo ",
    " does not change the repo ",
    " nothing is committed ",
];

/// What a reopened item's DONE with nothing new landed says, back to its session.
pub(crate) const NOTHING_NEW: &str = "Nothing of it landed on main since it was reopened, so it isn't done: what it was sent back for still needs a change. Make it, then say DONE. If you've looked again and it truly needs no change (its work is all on main already), say DONE again with its CHECK line: it goes to check as it is";

/// `NOTHING_NEW`, saying so when `n` of its changes sit on its own branch, not main.
pub(crate) fn nothing_new_words(id: &str, n: usize) -> String {
    if n == 0 {
        return NOTHING_NEW.to_string();
    }
    format!("Nothing of it landed on main since it was reopened: {} on its branch (desk/{id}). Land them on main, then say DONE", unlanded_words(n))
}

/// "1 change not landed yet", "3 changes not landed yet".
pub(crate) fn unlanded_words(n: usize) -> String {
    format!("{n} change{} not landed yet", if n == 1 { "" } else { "s" })
}

impl Hub {
    /// The main checkouts item `it` worked in on this Mac: where it landed, its commits', its copy's and its holder's.
    pub(crate) fn item_repos(&self, it: &DeskItem) -> Vec<String> {
        let holder = self.read(|st| it.holder.as_ref().and_then(|h| st.sessions.get(h.to())).filter(|s| s.origin.machine.is_empty()).map(|s| s.origin.cwd.clone()));
        let folders = it.finish.iter().map(|f| f.repo.clone()).chain(it.commit_in.iter().map(|(f, _)| f.clone())).chain(it.tree.iter().map(|t| t.repo.clone())).chain(holder);
        let mut out: Vec<String> = Vec::new();
        for f in folders.filter(|f| !f.is_empty()) {
            if let Some((m, _)) = main_checkout(&f) {
                if !out.iter().any(|o| same_dir(o, &m)) {
                    out.push(m);
                }
            }
        }
        out
    }

    /// Whether reopened item `id` landed nothing new on main (in its repositories) since it was reopened: no new commit Cue made
    /// or merged for it, none on main since then changing a file its holder edited (its Edit and Write calls, and what
    /// its shell commands write), none made on its own branch since then on main, and none its holder committed itself
    /// since then on main. Something new: no longer reopened.
    pub(crate) fn desk_nothing_new(&self, id: &str) -> bool {
        let Ok((it, _, sources)) = self.desk_change_sources(id) else { return false };
        let Some((at, had)) = it.reopened else { return false };
        // Sent back before its install ran (#646): its work is on main already, you just hadn't had it in the app. Its
        // DONE goes on to that install, or to check once the app has it.
        if it.reopened_unseen {
            self.finish_set(id, |i| (i.reopened, i.reopened_unseen) = (None, false));
            return false;
        }
        // Mocks, a doc, a plan: nothing of it was ever for main, so nothing new there is asked of it (#549).
        if self.desk_no_code(&it) {
            self.finish_set(id, |i| i.reopened = None);
            return false;
        }
        // Sent back once as nothing new, and said DONE again with what you check (#811): its holder looked again and
        // what it was reopened for needed no change (#790: reopened by a note, its work all on main). To check as it is.
        if it.told_nothing_new && it.check.is_some() {
            self.finish_set(id, |i| (i.reopened, i.told_nothing_new) = (None, false));
            return false;
        }
        let merged = it.finish.as_ref().is_some_and(|f| !f.merges.is_empty());
        let own = |top: &String| -> Vec<String> {
            let here = |folder: &str| main_checkout(folder).is_some_and(|(m, _)| same_dir(&m, top));
            sources.iter().filter(|(f, _)| here(f)).flat_map(|(_, paths)| paths.iter().cloned()).collect()
        };
        // Its commits Cue knew of when it was reopened: none of them is something new.
        let known: Vec<String> =
            it.commit_in.iter().take(had).map(|(_, c)| c.clone()).chain(std::iter::once(it.commit.clone())).chain(it.finish.iter().map(|f| f.commit.clone())).collect();
        let lines = item_lines(&it);
        if it.commit_in.len() > had
            || merged
            || self.item_repos(&it).iter().any(|top| committed_since(top, at, &own(top), &known, &lines) || branch_landed_since(top, id, at, &lines))
            || landed_elsewhere(&self.desk_edits_elsewhere(id), at, &known, &lines)
            || self.holder_landed_since(&it, at, &known, &lines)
        {
            self.finish_set(id, |i| (i.reopened, i.told_nothing_new) = (None, false));
            return false;
        }
        true
    }

    /// Whether item `it`'s holder made a commit itself since it was reopened at `at` (ms), as its log says (git's
    /// "[main 1a2b3c4] …" line for a shell `git commit`), that's on main now: merged, or main has all its changes
    /// (#654: a fix made with terminal commands, which its log can't always tell file by file, and committed by its
    /// holder straight on main). Its commits Cue knew of (`known`) aren't new.
    fn holder_landed_since(&self, it: &DeskItem, at: u64, known: &[String], lines: &[String]) -> bool {
        let Some(own) = self.read(|st| crate::desk::hub::landing::commit::own_log(st, it)) else { return false };
        let worked = crate::logs::steps::worked_between(&own.log, own.from.max(at), own.until);
        let old = |c: &str| known.iter().any(|k| !k.is_empty() && (c.starts_with(k.as_str()) || k.starts_with(c)));
        worked.commits.iter().any(|(cwd, _, sha)| {
            let folder = if std::path::Path::new(cwd).is_dir() { cwd.as_str() } else { own.folder.as_str() };
            let Some((top, _)) = main_checkout(folder) else { return false };
            let Some(full) = git("", &top, &[], &["rev-parse", "-q", "--verify", &format!("{sha}^{{commit}}")]).map(|s| s.trim().to_string()) else { return false };
            if old(&full) {
                return false;
            }
            rev_left(&top, &full, lines) == 0
        })
    }

    /// Whether item `it` has no code to land (#549): nothing ever committed or merged for it, nothing on its own
    /// branches, and its work is mocks, notes, plans or a decision: it went to check as such (`mocks_only`), its "done
    /// when" says no code, or its result is somewhere else (a canvas its DESIGNS: line names, options with what
    /// follows each: #543). Such an item is done once its holder says so and you (or the lead's CLOSE) agree; main never
    /// shows it.
    pub(crate) fn desk_no_code(&self, it: &DeskItem) -> bool {
        let merged = it.finish.as_ref().is_some_and(|f| !f.merges.is_empty());
        let had = it.reopened.map_or(0, |(_, n)| n);
        if !it.commit.is_empty() || !it.commit_in.is_empty() || had > 0 || merged {
            return false;
        }
        let result_elsewhere = !it.designs.trim().is_empty() || !it.next.is_empty();
        (it.mocks_only || rules_out_code(&it.done_when) || result_elsewhere) && self.desk_unlanded(&it.id) == 0
    }

    /// How many of item `id`'s changes on its own branch aren't on main (none for a project that lands by pull
    /// request: its branch is GitHub's to merge), kept on its `finish` so its line says so.
    pub(crate) fn desk_unlanded(&self, id: &str) -> usize {
        let Some(it) = self.read(|st| st.desk.item(id).cloned()) else { return 0 };
        let keep: Vec<String> = self.read(|st| st.desk.kept.iter().filter(|k| k.id == id).map(|k| k.branch.clone()).collect());
        let lines = item_lines(&it);
        let n: usize = self.item_repos(&it).iter().filter(|r| crate::desk::lands::lands_of(&it.project, r).how != "pr").map(|r| unlanded_in(r, id, &keep, &lines)).sum();
        let was = it.finish.as_ref().map(|f| f.unlanded);
        if was.is_some_and(|w| w != n) {
            let saved = self.desk_saving(|| {
                let it = self.write(|st| {
                    let i = st.desk.item_mut(id)?;
                    i.finish.as_mut()?.unlanded = n;
                    Some(i.clone())
                });
                it.inspect(crate::db::desk_put_item)
            });
            if saved.is_some() {
                self.changed();
            }
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A commit in `top` touching a.txt, dated `secs` (git's whole seconds).
    fn commit_at(top: &std::path::Path, n: &str, secs: u64) {
        std::fs::write(top.join("a.txt"), n).unwrap();
        let when = format!("@{secs} +0000");
        let o = std::process::Command::new(crate::safe_git::git_bin())
            .arg("-C")
            .arg(top)
            .args(["-c", "user.email=t@example.com", "-c", "user.name=T", "commit", "-qam", n])
            .env("GIT_COMMITTER_DATE", &when)
            .env("GIT_AUTHOR_DATE", &when)
            .output()
            .unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    }

    #[test]
    fn a_commit_in_the_second_it_was_reopened_isnt_one_made_since() {
        // #721: the commit before the reopen fell in its second, so a reopened item's DONE with nothing new went to check.
        let dir = std::env::temp_dir().join(format!("cue-since-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let run = |args: &[&str]| assert!(std::process::Command::new(crate::safe_git::git_bin()).arg("-C").arg(&dir).args(args).status().unwrap().success());
        run(&["init", "-q", "-b", "main"]);
        std::fs::write(dir.join("a.txt"), "0").unwrap();
        run(&["add", "a.txt"]);
        let top = dir.to_string_lossy().to_string();
        let paths = vec!["a.txt".to_string()];
        let reopened = 1_790_000_000_500;
        commit_at(&dir, "before", reopened / 1000);
        assert!(!committed_since(&top, reopened, &paths, &[], &[]), "made in the second it was reopened, before it");
        commit_at(&dir, "after", reopened / 1000 + 1);
        let new = committed_since(&top, reopened, &paths, &[], &[]);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(new, "made the next second");
    }
}
