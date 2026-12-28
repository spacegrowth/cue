//! The main line, for a finishing item (split from desk/hub/landing/finish.rs): which branch is main and where its checkout is,
//! a crew's branch merged into it, and later commits on it that take a finished item's work back out (#213).

use crate::desk::hub::landing::git::{git, git_said, word_in};
use crate::desk::hub::prelude::*;
use crate::desk::DeskItem;
use crate::desk::hub::landing::finish::never_in;

/// The branch that is main in `top`'s repository: the first of the main line's names it has (`lands::MAIN_NAMES`), else
/// the branch its main checkout is on. None when there's none of those (a detached main checkout in a repository with
/// neither).
pub(crate) fn main_ref(top: &str) -> Option<String> {
    for b in crate::desk::lands::MAIN_NAMES {
        if git("", top, &[], &["rev-parse", "--verify", "-q", &format!("refs/heads/{b}")]).is_some() {
            return Some(b.to_string());
        }
    }
    main_checkout(top).map(|(_, b)| b).filter(|b| !b.is_empty())
}

/// Commit `sha` of `top` is on `main`: in its history, or its change there under another commit (main's history
/// rewritten since, or the change picked onto it: #578). A commit git doesn't have any more holds nothing back.
pub(crate) fn on_main(top: &str, sha: &str, main: &str) -> bool {
    if matches!(crate::safe_git::run("", top, &[], &["merge-base", "--is-ancestor", sha, main]), Ok((_, 0))) {
        return true;
    }
    if git("", top, &[], &["cat-file", "-e", &format!("{sha}^{{commit}}")]).is_none() {
        return true;
    }
    // Each of its changes main already has, as git cherry marks them ("-").
    let said = git("", top, &[], &["cherry", main, sha, &format!("{sha}^")]).unwrap_or_default();
    let marks: Vec<&str> = said.lines().filter(|l| !l.trim().is_empty()).collect();
    !marks.is_empty() && marks.iter().all(|l| l.starts_with('-'))
}

/// `folder`'s repository's main checkout (its first worktree) and its main line: the branch it's on ("" for a
/// detached HEAD), or, while an item works on a branch of its own there ("A branch", desk/hub/landing/in_place.rs),
/// the main line it was switched from.
pub(crate) fn main_checkout(folder: &str) -> Option<(String, String)> {
    let list = git("", folder, &[], &["worktree", "list", "--porcelain"])?;
    let mut lines = list.lines();
    let top = lines.next()?.strip_prefix("worktree ")?.to_string();
    let branch = lines.take_while(|l| !l.is_empty()).find_map(|l| l.strip_prefix("branch refs/heads/")).unwrap_or("").to_string();
    let branch = crate::desk::hub::landing::in_place::main_line_of(&top, &branch).unwrap_or(branch);
    Some((top, branch))
}

/// `folder`'s work merged into its repository's main checkout, when it's another worktree on a branch with commits
/// the main checkout's branch doesn't have: tried first without touching any file (`git merge-tree`), its added
/// lines word-checked, then merged there (`--no-ff`). The main checkout, when merged; None when there was nothing
/// to merge; else the step and question to stop on ("clash": its work clashes with the main line, back to its
/// session; a word, or git refusing: nothing merged).
pub(crate) fn merge_to_main(project: &str, folder: &str, title: &str) -> Result<Option<String>, (&'static str, String)> {
    let Some(top) = git("", folder, &[], &["rev-parse", "--show-toplevel"]).map(|t| t.trim().to_string()) else { return Ok(None) };
    let Some((main, onto)) = main_checkout(folder) else { return Ok(None) };
    if same_dir(&top, &main) || onto.is_empty() {
        return Ok(None);
    }
    let Some(sha) = git("", &top, &[], &["rev-parse", "HEAD"]).map(|s| s.trim().to_string()) else { return Ok(None) };
    let branch = git("", &top, &[], &["symbolic-ref", "--short", "-q", "HEAD"]).map(|b| b.trim().to_string()).filter(|b| !b.is_empty() && *b != onto).unwrap_or_else(|| sha[..sha.len().min(8)].to_string());
    merge_into(project, &main, &onto, &sha, &branch, &format!("in {top}"), title)
}

/// One merge an item's landing makes: a worktree's work, or a branch no worktree has (#481).
pub(crate) enum Merge {
    Folder(String),
    Ref { main: String, branch: String, sha: String },
}

/// Branch `branch` (at `sha`) merged into the branch of `main` (a main checkout), as `merge_to_main` merges a
/// worktree's.
pub(crate) fn merge_ref(project: &str, main: &str, branch: &str, sha: &str, title: &str) -> Result<Option<String>, (&'static str, String)> {
    let Some((main, onto)) = main_checkout(main) else { return Ok(None) };
    if onto.is_empty() || onto == branch {
        return Ok(None);
    }
    merge_into(project, &main, &onto, sha, branch, &format!("in a worktree of {main} on {branch}"), title)
}

/// `sha` (from `branch`, settled `where_`) merged into `onto`, checked out in the main checkout `main`.
fn merge_into(project: &str, main: &str, onto: &str, sha: &str, branch: &str, where_: &str, title: &str) -> Result<Option<String>, (&'static str, String)> {
    let (main, onto) = (main.to_string(), onto.to_string());
    let ahead = git("", &main, &[], &["rev-list", "--count", &format!("{onto}..{sha}")]).and_then(|n| n.trim().parse::<u64>().ok()).unwrap_or(0);
    if ahead == 0 {
        return Ok(None);
    }
    let filters = crate::safe_git::no_repo_filters("", &main);
    let tried = crate::safe_git::run_env("", &main, &filters, &[], &["merge-tree", "--write-tree", "--name-only", &onto, &sha]);
    let (out, code) = tried.map_err(|e| ("conflict", format!("Not merged: git couldn't try the merge of {branch} into {onto}: {e}")))?;
    if code != 0 {
        let files: Vec<&str> = out.lines().skip(1).take_while(|l| !l.is_empty()).collect();
        return Err(("clash", format!("Its work clashes with {onto} in {}: {where_}, merge {onto} into {branch}, settle the clash there, and say DONE again", files.join(", "))));
    }
    let tree = out.lines().next().unwrap_or("").trim().to_string();
    let diff = crate::desk::hub::landing::push_scan::diff_whole(&main, &onto, &tree).map_err(|e| ("conflict", format!("Not merged: git couldn't read the merge of {branch}: {e}")))?;
    let words = crate::desk::hub::landing::push_check::words_for(project);
    if let Some((w, at)) = word_in(&diff, &words) {
        return Err(("word", format!("Not merged: \"{w}\" is in {at}")));
    }
    let message = format!("Merge {branch}: {title}");
    if let Some(w) = words.iter().find(|w| message.to_lowercase().contains(&w.to_lowercase())) {
        return Err(("word", format!("Not merged: \"{w}\" is in the merge's message")));
    }
    // The main checkout is on an item's own branch (its files that item's): the merge is made beside it, and only
    // the main line's ref moves.
    if crate::desk::hub::landing::in_place::on_item_branch(&main).is_some() {
        let old = git("", &main, &[], &["rev-parse", &format!("refs/heads/{onto}")]).map(|s| s.trim().to_string()).unwrap_or_default();
        let made = git("", &main, &[], &["commit-tree", &tree, "-p", &old, "-p", sha, "-m", &message]).map(|c| c.trim().to_string());
        let Some(made) = made else { return Err(("conflict", format!("Not merged: git couldn't make the merge of {branch}"))) };
        crate::desk::hub::landing::in_place::move_main(&main, &onto, &old, &made).map_err(|why| ("conflict", crate::desk::hub::landing::git::because(format!("Not merged: git wouldn't move {onto}"), &why)))?;
        return Ok(Some(main));
    }
    if let Some(what) = in_progress(&main) {
        return Err(("conflict", format!("Not merged: the main checkout is in the middle of {what}; finish it there first")));
    }
    if let Err(why) = git_said("", &main, &[], &["merge", "--no-ff", "--no-edit", "-q", "-m", &message, &sha]) {
        // Refused before it began (a file there with changes of its own, a hook), or stopped: left as it was. Only
        // this merge is undone (none was in progress before it). git's own words say which.
        if in_progress(&main).is_some() {
            git("", &main, &[], &["merge", "--abort"]);
        }
        let way = crate::desk::hub::lead::stop_lead::in_the_way(&main, &onto, &tree);
        let what = if way.is_empty() { format!("Not merged: git wouldn't merge {branch} into {onto} in the main checkout") } else { crate::desk::hub::lead::stop_lead::edits_line(&way, &[]) };
        return Err(("conflict", crate::desk::hub::lead::stop_lead::because_plain(what, &why)));
    }
    Ok(Some(main))
}

/// Lines worth matching in a diff: with a letter or digit, four characters or more once trimmed (not a lone brace).
fn counts(line: &str) -> bool {
    let t = line.trim();
    t.chars().count() >= 4 && t.chars().any(char::is_alphanumeric)
}

/// `line` with each version number in it ("0.2.10": three or more dot-separated runs of digits) put as `#`, and the
/// numbers found, in order.
fn versions_in(line: &str) -> (String, Vec<Vec<u64>>) {
    let (mut shape, mut found, mut run) = (String::new(), Vec::new(), String::new());
    let flush = |run: &mut String, shape: &mut String, found: &mut Vec<Vec<u64>>| {
        let parts: Vec<&str> = run.split('.').collect();
        if parts.len() >= 3 && parts.iter().all(|p| !p.is_empty() && p.len() <= 18 && p.bytes().all(|b| b.is_ascii_digit())) {
            found.push(parts.iter().map(|p| p.parse().unwrap_or(0)).collect());
            shape.push('#');
        } else {
            shape.push_str(run);
        }
        run.clear();
    };
    for c in line.chars() {
        if c.is_ascii_digit() || c == '.' {
            run.push(c);
        } else {
            flush(&mut run, &mut shape, &mut found);
            shape.push(c);
        }
    }
    flush(&mut run, &mut shape, &mut found);
    (shape, found)
}

/// Whether `new` is `old` with its version numbers moved forward (none back, one at least on): a later release's
/// version line, as `"version": "0.2.9",` to `"version": "0.2.10",`. Putting an older version back is not.
fn newer_version_of(old: &str, new: &str) -> bool {
    let ((so, vo), (sn, vn)) = (versions_in(old), versions_in(new));
    !vo.is_empty() && so == sn && vo.len() == vn.len() && vo.iter().zip(&vn).all(|(o, n)| n >= o) && vo != vn
}

/// Commit `sha`'s added ('+') or removed ('-') lines, by file (its path after the change), trimmed; a merge's are what it
/// brought onto the line.
fn lines_of(top: &str, sha: &str, sign: char) -> Vec<(String, String)> {
    let diff = git("", top, &[], &["show", "-m", "--first-parent", "-U0", "--format=", "--no-color", "--no-ext-diff", "--no-textconv", "--no-renames", sha]).unwrap_or_default();
    let mut file = String::new();
    let mut out: Vec<(String, String)> = Vec::new();
    for l in diff.lines() {
        if let Some(rest) = l.strip_prefix("diff --git ") {
            file = rest.rsplit_once(" b/").map(|(_, b)| b.to_string()).unwrap_or_default();
        } else if l.starts_with("+++ ") || l.starts_with("--- ") {
            continue;
        } else if let Some(body) = l.strip_prefix(sign) {
            if counts(body) {
                out.push((file.clone(), body.trim().to_string()));
            }
        }
    }
    out
}

/// The first of `new` (commits on `top`'s main line, oldest first; `head` the newest) that takes item `it`'s work
/// back out: made after it, not its own, removing at least half its added lines, which `head` no longer has.
/// "<short> (<subject>)", when one does.
fn taken_out_by(top: &str, head: &str, it: &DeskItem, new: &[&str]) -> Option<String> {
    let shas: Vec<&str> = it.commit_in.iter().map(|(_, s)| s.as_str()).collect();
    let is_ancestor = |a: &str, b: &str| matches!(crate::safe_git::run("", top, &[], &["merge-base", "--is-ancestor", a, b]), Ok((_, 0)));
    // Its commits on this main line (a commit taken back by Undo, or in another repository, isn't).
    let on: Vec<&str> = shas.iter().copied().filter(|s| is_ancestor(s, head)).collect();
    if on.is_empty() {
        return None;
    }
    let added: Vec<(String, String)> = on.iter().flat_map(|s| lines_of(top, s, '+')).collect();
    if added.is_empty() {
        return None;
    }
    for c in new {
        if shas.iter().any(|s| c.starts_with(s)) || !on.iter().all(|s| is_ancestor(s, c)) {
            continue;
        }
        let removed = lines_of(top, c, '-');
        if removed.is_empty() {
            continue;
        }
        // A line it removes and adds again elsewhere was moved (a file renamed or split, #475), not taken out.
        let put_back = lines_of(top, c, '+');
        let mut now_in: Vec<(String, Vec<String>)> = Vec::new();
        let mut gone = 0;
        for (file, line) in &added {
            if !removed.iter().any(|(f, l)| f == file && l == line) || put_back.iter().any(|(_, l)| l == line) {
                continue;
            }
            // A version line it moves on to a newer version is a later release, not this work taken out (#2063).
            if put_back.iter().any(|(f, l)| f == file && newer_version_of(line, l)) {
                continue;
            }
            if !now_in.iter().any(|(f, _)| f == file) {
                let text = git("", top, &[], &["show", &format!("{head}:{file}")]).unwrap_or_default();
                now_in.push((file.clone(), text.lines().map(|l| l.trim().to_string()).collect()));
            }
            if now_in.iter().find(|(f, _)| f == file).is_some_and(|(_, ls)| !ls.contains(line)) {
                gone += 1;
            }
        }
        if gone > 0 && gone * 2 >= added.len() {
            let short = git("", top, &[], &["log", "-1", "--format=%h (%s)", c]).map(|l| l.trim().to_string()).unwrap_or_else(|| c[..c.len().min(8)].to_string());
            return Some(short);
        }
    }
    None
}

/// What `main`'s checkout is in the middle of, when it is: a merge, a rebase, a cherry-pick or a revert.
pub(crate) fn in_progress(main: &str) -> Option<&'static str> {
    let path = |p: &str| -> Option<std::path::PathBuf> {
        let at = git("", main, &[], &["rev-parse", "--git-path", p])?.trim().to_string();
        let at = std::path::PathBuf::from(at);
        Some(if at.is_absolute() { at } else { std::path::Path::new(main).join(at) })
    };
    let marks = [("MERGE_HEAD", "a merge"), ("rebase-merge", "a rebase"), ("rebase-apply", "a rebase"), ("CHERRY_PICK_HEAD", "a cherry-pick"), ("REVERT_HEAD", "a revert")];
    marks.into_iter().find(|(p, _)| path(p).is_some_and(|f| f.exists())).map(|(_, what)| what)
}

/// Whether two folders are the same, once their links are followed.
pub(crate) fn same_dir(a: &str, b: &str) -> bool {
    let canon = |p: &str| std::fs::canonicalize(p).map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|_| p.trim_end_matches('/').to_string());
    canon(a) == canon(b)
}

impl Hub {
    /// Commits new on a main line since Cue last looked, each checked against the finished items whose commits are
    /// on it (to check, finishing, or done this week): one that takes most of an item's added lines back out (a
    /// revert, a file put back as it was) sends the item back to its holder, saying which commit did (#213).
    pub(crate) fn taken_out_tick(&self) {
        let now = now_ms();
        let week_ago = crate::desk::hub::core::desk::secs(now).saturating_sub(7 * 24 * 3600);
        // Only items finished here at a DONE (`finish`): their commits are in this Mac's folders.
        let items: Vec<DeskItem> = self.read(|st| {
            let open = |i: &DeskItem| matches!(i.state.as_str(), "to_check" | "finishing") || (i.state == "done" && i.done_at.is_some_and(|d| d >= week_ago));
            st.desk.items.iter().filter(|i| i.finish.is_some() && !i.commit_in.is_empty() && open(i)).cloned().collect()
        });
        if items.is_empty() {
            return;
        }
        // Each item's main checkouts, and each main checkout's HEAD now.
        let mut tops: Vec<(String, String)> = Vec::new();
        let mut of_folder: Vec<(String, Option<String>)> = Vec::new();
        let mut of_item: Vec<(&DeskItem, Vec<String>)> = Vec::new();
        for it in &items {
            let mut mine: Vec<String> = Vec::new();
            for (folder, _) in &it.commit_in {
                if !of_folder.iter().any(|(f, _)| f == folder) {
                    of_folder.push((folder.clone(), main_checkout(folder).map(|(t, _)| t)));
                }
                let Some(top) = of_folder.iter().find(|(f, _)| f == folder).and_then(|(_, t)| t.clone()) else { continue };
                if !tops.iter().any(|(t, _)| *t == top) {
                    // The main line's tip, not a commit on an item's own branch there (in_place.rs).
                    let Some(head) = crate::desk::hub::landing::in_place::main_head(&top) else { continue };
                    tops.push((top.clone(), head));
                }
                if !mine.contains(&top) {
                    mine.push(top);
                }
            }
            of_item.push((it, mine));
        }
        let seen: Vec<(String, String, Option<String>)> = self.write(|st| {
            tops.iter().map(|(top, head)| (top.clone(), head.clone(), st.desk.run.seen_heads.insert(top.clone(), head.clone()))).collect()
        });
        let mut taken: Vec<(String, String)> = Vec::new();
        for (top, head, before) in seen {
            let Some(before) = before.filter(|b| *b != head) else { continue };
            let list = git("", &top, &[], &["rev-list", "--no-merges", "--reverse", "--max-count=50", &format!("{before}..{head}")]).unwrap_or_default();
            let new: Vec<&str> = list.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
            if new.is_empty() {
                continue;
            }
            for (it, _) in of_item.iter().filter(|(_, m)| m.contains(&top)) {
                if taken.iter().any(|(id, _)| *id == it.id) {
                    continue;
                }
                if let Some(by) = taken_out_by(&top, &head, it, &new) {
                    taken.push((it.id.clone(), by));
                }
            }
        }
        for (id, by) in taken {
            self.desk_taken_out(&id, &by);
        }
    }

    /// Item `id`'s work was taken back out by commit `by` ("<short> (<its subject>)"): sent back to its holder, as
    /// Send back does, saying so on its page and to its holder.
    fn desk_taken_out(&self, id: &str, by: &str) {
        self.desk_open_again(id, &format!("Commit {by} took its work back out"), "Put it back", "");
    }

    /// Landed item `id` is open again because of `what`: sent back to its holder, as Send back does, saying so on its
    /// page and to its holder, who is to `then` (`more`: what else its holder reads, the end of a failed run).
    pub(crate) fn desk_open_again(&self, id: &str, what: &str, then: &str, more: &str) {
        let now = now_ms();
        let fx = self.write(|st| {
            let mut fx = crate::desk::hub::core::desk::Effects::default();
            let Some(i) = st.desk.item_mut(id) else { return fx };
            let h = i.holder.clone();
            let what = what.to_string();
            (i.state, i.done_at, i.finish, i.updated) = (if h.is_some() { "working" } else { "new" }.into(), None, None, crate::desk::hub::core::desk::secs(now));
            i.check = None;
            if h.is_some() {
                needs_copy_now(i);
            }
            if let Some(c) = i.checks.last_mut() {
                (c.back, c.back_by) = (what.clone(), "Cue".into());
            }
            let (title, project) = (i.title.clone(), i.project.clone());
            let whom = match &h {
                Some(h) => {
                    let crew = if h.kind == "crew" { format!("For your teammate {}: ", h.name) } else { String::new() };
                    let message = format!("{crew}Desk item #{id} ({title}) is open again: {what}. {then}, then say DONE: #{id}.\nIts fixes stay in #{id}; don't add new items for them.{more}");
                    // Kept on it should it still wait for a copy (a branch in the project's own folder that's busy),
                    // as a Send back's is: it goes with the copy, never dropped.
                    fx.backs.push((id.to_string(), message.clone()));
                    fx.sends.push(crate::desk::hub::core::desk::kinded((h.to().to_string(), message), crate::sessions::Kind::Route));
                    format!("sent back to {}", h.name)
                }
                None => "open again".to_string(),
            };
            crate::desk::hub::core::desk::decide(st, &project, Some(id.to_string()), "Cue", "", &what, &whom, now, &mut fx);
            if let Some(d) = st.desk.decisions.last_mut() {
                d.undo = "none".into();
            }
            fx.items.push(id.to_string());
            fx
        });
        self.desk_done(fx);
    }
}

/// Landed item `i`, at work again with its holder (a failed full run, its work taken back out): its copy went as it
/// landed, the slot most likely to the next item in line (#1957: #1953's desk-3 went to #1945, and with every copy in
/// use the reopen put #1953 back in the queue, its message dropped, behind an old `after` nothing would clear). It gets
/// a fresh copy now, past its Desk's count when every copy is in use, as Start now does (#653): main is broken till it's
/// fixed. A kept copy of its (one it went on in past what landed) moves in as that copy. One that still has its copy keeps it.
fn needs_copy_now(i: &mut crate::desk::DeskItem) {
    if i.tree.is_some() {
        return;
    }
    (i.after, i.tree_wait, i.no_copy_wait, i.copy_failed) = (None, false, true, false);
    i.tree_wait_repo.clear();
}

/// Whether an item's work is on the main line, as it finishes (split from finish.rs).
impl Hub {
    /// Whether item `id`'s own commits on `top`'s main line (those Cue made for it, its crew's merges) changed nothing
    /// that goes into the app (live_ui::outside_app), and its files in that repository say the same: each outside the
    /// app or never in it (a mocks item's scratch files, read as the repository's, #432). The files count even when Cue
    /// made a commit for it: work its holder committed itself is in no commit Cue knows (#919: #913's session
    /// committed its window's files, Cue's commit for it held only a test, and it went to check with no install). False
    /// when git can't say, or it has a file in the app: it's installed as before.
    pub(crate) fn runs_nothing(&self, id: &str, top: &str) -> bool {
        let Some(it) = self.read(|st| st.desk.item(id).cloned()) else { return false };
        let merges = it.finish.as_ref().map(|f| f.merges.clone()).unwrap_or_default();
        let here = |folder: &str| main_checkout(folder).is_some_and(|(m, _)| same_dir(&m, top));
        let own: Vec<String> = it.commit_in.iter().chain(&merges).filter(|(folder, _)| here(folder)).map(|(_, sha)| sha.clone()).collect();
        if !own.iter().all(|sha| crate::install::live_ui::changed_in(top, sha).is_some_and(|paths| paths.iter().all(|p| crate::install::live_ui::outside_app(p)))) {
            return false;
        }
        let Ok((_, machine, sources)) = self.desk_own_sources(id) else { return false };
        let files: Vec<(String, String)> = sources.into_iter().filter(|(folder, _)| machine.is_empty() && here(folder)).flat_map(|(folder, paths)| paths.into_iter().map(move |p| (folder.clone(), p))).collect();
        (!own.is_empty() || !files.is_empty()) && files.iter().all(|(folder, p)| crate::install::live_ui::outside_app(p) || never_in(folder, p))
    }

    /// Where item `id`'s work is, when it isn't all on `top`'s main yet ("on fix-header, not main"): the main line's
    /// `head`, each commit Cue made for it in that repository, and the HEAD of each other worktree of it the item
    /// worked in (merged into the main checkout as it finished). None once all are on main, or when the repository
    /// has no main to look at (no main or master branch, and its main checkout on none).
    pub(crate) fn not_on_main(&self, id: &str, top: &str, head: &str) -> Option<String> {
        let main = main_ref(top)?;
        let Ok((it, _, sources)) = self.desk_change_sources(id) else { return None };
        let mut shas: Vec<String> = Vec::new();
        for (folder, sha) in &it.commit_in {
            if main_checkout(folder).is_some_and(|(m, _)| same_dir(&m, top)) {
                shas.push(sha.clone());
            }
        }
        for folder in self.item_folders(&it, &sources) {
            let Some((m, _)) = main_checkout(&folder).filter(|(m, _)| same_dir(m, top)) else { continue };
            let own = git("", &folder, &[], &["rev-parse", "--show-toplevel"]).map(|t| t.trim().to_string()).unwrap_or_default();
            if own.is_empty() || same_dir(&own, &m) {
                continue;
            }
            if let Some(h) = git("", &own, &[], &["rev-parse", "HEAD"]).map(|h| h.trim().to_string()) {
                shas.push(h);
            }
        }
        if !head.is_empty() {
            shas.push(head.to_string());
        }
        // On its Desk's branch for finished work (#1329) is landed too.
        let lines = crate::desk::hub::landing::unlanded::item_lines(&it);
        let off = shas.iter().find(|s| !on_main(top, s, &main) && crate::desk::hub::landing::unlanded::landed_on(top, s, &lines).is_none())?;
        let on = git("", top, &[], &["branch", "--contains", off, "--format=%(refname:short)"]).unwrap_or_default();
        let branch = on.lines().map(str::trim).find(|b| !b.is_empty() && *b != main).map(str::to_string);
        Some(match branch {
            Some(b) => format!("on {b}, not {main}"),
            None => format!("not on {main} or any branch"),
        })
    }
}
