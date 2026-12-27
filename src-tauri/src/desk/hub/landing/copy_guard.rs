//! Sessions stay in their own copy (#483). An item's holder was told to work only in the copy Cue gave it, and still
//! edited the main checkout (#456's merge then stopped on those edits), or made a worktree and a branch of its own
//! (#455). Being told wasn't enough, so the agent's PreToolUse hook (hook.rs `guard`) asks Cue before each edit and
//! each git command, and Cue stops one that leaves the copy, saying where to work instead:
//! - an edit (Edit, Write, MultiEdit, NotebookEdit) in the item's repository outside its copy: the main checkout,
//!   another item's copy, or a worktree it made itself;
//! - git's writing commands (commit, merge, checkout, add, …) run in such a folder (its `cd`, `git -C`, or the
//!   session's own folder);
//! - a worktree or a branch of its own, whether or not Cue gave it a copy.
//!
//! Only a session holding an item at work here on this Mac; everything else passes as before. A file changed from the
//! shell (a redirect, `sed -i`) isn't read: its edits are named at the landing instead (desk/hub/lead/stop_lead.rs).

use crate::desk::hub::landing::main_line::{main_checkout, same_dir};
use crate::desk::hub::prelude::*;
use crate::desk::ItemTree;

/// git verbs that change a checkout's files or its branch.
pub(crate) const WRITES: &[&str] = &["commit", "merge", "rebase", "cherry-pick", "revert", "reset", "checkout", "switch", "restore", "add", "rm", "mv", "stash", "apply", "am", "pull"];

/// The file an edit tool changes.
fn edited_path(tool: &str, input: &Value) -> Option<String> {
    let key = match tool {
        "Edit" | "Write" | "MultiEdit" => "file_path",
        "NotebookEdit" => "notebook_path",
        _ => return None,
    };
    input[key].as_str().filter(|p| !p.is_empty()).map(str::to_string)
}

/// `p` where it really is: the part of it that exists (up to its first part not made yet) read through its links
/// once, as the system reads it, so a `..` after a link goes up from where the link points (`copy/link/../f`, `link`
/// to a folder outside the copy, is outside it); the rest added by its words, a `..` there going up a part
/// (`copy/../elsewhere/f` is in `elsewhere`, never in `copy`, #1713). A file not made yet keeps its name. A `..` at
/// the root stays there, and the root is "/".
fn canon(p: &str) -> String {
    use std::path::{Component, Path, PathBuf};
    let parts: Vec<Component> = Path::new(p).components().collect();
    let mut there = PathBuf::new();
    let mut made = 0;
    for c in &parts {
        let next = there.join(c.as_os_str());
        if !next.exists() {
            break;
        }
        there = next;
        made += 1;
    }
    let mut out = if made > 0 { std::fs::canonicalize(&there).unwrap_or(there) } else { PathBuf::new() };
    for c in &parts[made..] {
        match c {
            Component::CurDir => {}
            // What's before it is real (read through its links) or not made yet: its parent is the real one.
            Component::ParentDir => {
                if !out.pop() && !out.has_root() {
                    out.push("..");
                }
            }
            c => out.push(c.as_os_str()),
        }
    }
    let s = out.to_string_lossy();
    if s == "/" { s.to_string() } else { s.trim_end_matches('/').to_string() }
}

/// Whether `path` is `dir` or in it.
pub(crate) fn inside(path: &str, dir: &str) -> bool {
    let (p, d) = (canon(path), canon(dir));
    !d.is_empty() && (p == d || p.starts_with(&format!("{}/", d.trim_end_matches('/'))))
}

/// The nearest folder of `path` that exists.
fn existing(path: &str) -> Option<String> {
    std::path::Path::new(path).ancestors().find(|a| a.is_dir()).map(|a| a.to_string_lossy().to_string())
}

/// Whether `path` is in repository `repo` (its main checkout, or any worktree of it) but in none of `copies`.
fn outside(path: &str, repo: &str, copies: &[ItemTree]) -> bool {
    if copies.iter().any(|t| inside(path, &t.path)) {
        return false;
    }
    if inside(path, repo) {
        return true;
    }
    existing(path).and_then(|d| main_checkout(&d)).is_some_and(|(m, _)| same_dir(&m, repo))
}

/// One git command: its folder (`-C`), its verb and its words after it.
pub(crate) struct GitCall {
    pub(crate) dir: Option<String>,
    pub(crate) verb: String,
    pub(crate) args: Vec<String>,
}

/// The git commands in shell `command` run from `cwd`, each with the folder it runs in (after any `cd`).
pub(crate) fn git_calls(command: &str, cwd: &str) -> Vec<(String, GitCall)> {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut at = cwd.to_string();
    let mut out = Vec::new();
    for part in command.split(['\n', ';', '|', '&', '(', ')']) {
        let words: Vec<String> = part.split_whitespace().map(|w| w.trim_matches(|c| c == '"' || c == '\'').to_string()).collect();
        let words: Vec<String> = words.into_iter().skip_while(|w| w.contains('=') && !w.starts_with('-')).collect();
        let resolve = |d: &str, from: &str| match d {
            d if d.starts_with('/') => d.to_string(),
            "~" => home.clone(),
            d if d.starts_with("~/") => format!("{home}/{}", &d[2..]),
            d => format!("{}/{d}", from.trim_end_matches('/')),
        };
        match words.first().map(String::as_str) {
            Some("cd") => {
                if let Some(d) = words.get(1) {
                    at = resolve(d, &at);
                }
            }
            Some("git") => {
                let mut dir = None;
                let mut i = 1;
                while i < words.len() && words[i].starts_with('-') {
                    if words[i] == "-C" {
                        dir = words.get(i + 1).map(|d| resolve(d, &at));
                        i += 1;
                    } else if words[i] == "-c" {
                        i += 1;
                    }
                    i += 1;
                }
                let Some(verb) = words.get(i).cloned() else { continue };
                out.push((at.clone(), GitCall { dir, verb, args: words[i + 1..].to_vec() }));
            }
            _ => {}
        }
    }
    out
}

/// Whether a git command makes a worktree, or a branch it then works on. A branch made and not switched to (`git
/// branch <name>`) passes (#1224): the copy stays on its own branch, which is what lands.
fn makes_own(g: &GitCall) -> Option<&'static str> {
    let has = |f: &[&str]| g.args.iter().any(|a| f.contains(&a.as_str()));
    match g.verb.as_str() {
        "worktree" if g.args.first().is_some_and(|a| a == "add") => Some("a worktree of your own"),
        "checkout" if has(&["-b", "-B", "--orphan"]) => Some("a branch of your own"),
        "switch" if has(&["-c", "-C", "--create", "--force-create", "--orphan"]) => Some("a branch of your own"),
        _ => None,
    }
}

/// Whether a git command run in `dir` moves the folder onto another branch or commit (`git switch`, `git checkout
/// <branch>`): never for an item on its own branch in the project's own folder (desk/hub/landing/in_place.rs).
fn switches(g: &GitCall, dir: &str) -> bool {
    match g.verb.as_str() {
        "switch" => true,
        "checkout" => {
            let Some(first) = g.args.iter().find(|a| !a.starts_with('-') || a.as_str() == "-" || a.as_str() == "--") else { return false };
            match first.as_str() {
                "--" => false,
                "-" => true,
                name => {
                    // A path after it, or a name that's no commit: files restored, not a switch.
                    !g.args.iter().any(|a| a == "--")
                        && crate::desk::hub::landing::git::git("", dir, &[], &["rev-parse", "-q", "--verify", &format!("{name}^{{commit}}")]).is_some_and(|s| !s.trim().is_empty())
                }
            }
        }
        _ => false,
    }
}

/// Why `tool` (with `input`, run in `cwd`) leaves the copies `copies` of `repo` (none: Cue gave it none), if it does.
/// An item on its own branch in the project's own folder ("A branch") has the whole folder as its copy: it stays
/// on that branch, and out of the copies Cue keeps in it (`.claude/worktrees`).
fn leaves(tool: &str, input: &Value, cwd: &str, repo: &str, copies: &[ItemTree]) -> Option<String> {
    let trees = copies.iter().find(|t| t.in_place).map(|t| format!("{}/{}", t.repo.trim_end_matches('/'), crate::desk::hub::landing::trees::TREES));
    if let Some(p) = edited_path(tool, input) {
        // A path with no folder to read it from (a patch's relative path, its session's folder unknown): never read
        // against Cue's own folder, it's taken as outside the copy.
        if !p.starts_with('/') {
            return (!copies.is_empty()).then(|| format!("{p} is outside it (a path with no folder to read it from)"));
        }
        if trees.as_deref().is_some_and(|d| inside(&p, d)) {
            return Some(format!("{p} is in another copy of the project, outside it"));
        }
        return (!copies.is_empty() && outside(&p, repo, copies)).then(|| format!("{p} is outside it"));
    }
    let command = input["command"].as_str()?;
    for (at, g) in git_calls(command, cwd) {
        if let Some(what) = makes_own(&g) {
            return Some(format!("\"git {} {}\" makes {what}", g.verb, g.args.join(" ")).replace("  ", " "));
        }
        let dir = g.dir.clone().unwrap_or(at);
        if trees.is_some() && switches(&g, &dir) {
            return Some(format!("\"git {} {}\" would move the folder off its branch", g.verb, g.args.join(" ")).replace("  ", " "));
        }
        if trees.as_deref().is_some_and(|d| WRITES.contains(&g.verb.as_str()) && inside(&dir, d)) {
            return Some(format!("\"git {}\" would run in {dir}, outside it", g.verb));
        }
        if !copies.is_empty() && WRITES.contains(&g.verb.as_str()) && outside(&dir, repo, copies) {
            return Some(format!("\"git {}\" would run in {dir}, outside it", g.verb));
        }
    }
    None
}

/// Why `tool` (with `input`, run in `cwd`) changes repository `repo` while its item waits for a free copy of it
/// (#1510), if it does: any edit in it (main checkout or a copy), git's writing commands there, a worktree or branch.
fn changes_waiting(tool: &str, input: &Value, cwd: &str, repo: &str) -> Option<String> {
    if let Some(p) = edited_path(tool, input) {
        // No folder to read it from: it may be in it.
        return (!p.starts_with('/') || outside(&p, repo, &[])).then(|| format!("{p} is in its repository"));
    }
    let command = input["command"].as_str()?;
    for (at, g) in git_calls(command, cwd) {
        if let Some(what) = makes_own(&g) {
            return Some(format!("\"git {} {}\" makes {what}", g.verb, g.args.join(" ")).replace("  ", " "));
        }
        let dir = g.dir.clone().unwrap_or(at);
        if WRITES.contains(&g.verb.as_str()) && outside(&dir, repo, &[]) {
            return Some(format!("\"git {}\" would run in {dir}, in its repository", g.verb));
        }
    }
    None
}

/// Whether a shell command puts files back (git restore, checkout, reset, stash): what an item's session tries on
/// edits it left in the shared folder (#2016).
fn puts_back(tool: &str, input: &Value, cwd: &str) -> bool {
    tool == "Bash" && git_calls(input["command"].as_str().unwrap_or(""), cwd).iter().any(|(_, g)| matches!(g.verb.as_str(), "restore" | "checkout" | "reset" | "stash"))
}

/// What item `id`'s session is told to do instead of putting files back in the shared folder itself (#2016).
pub(crate) fn put_back_words(id: &str) -> String {
    format!(
        " To put back files this item changed in the shared folder, ask the user, naming them (your question, or TO LEAD: #{id} | …); on their yes the Desk lead writes PUT BACK: #{id} | <files>, and Cue puts just those back to main's version. Lines in them that aren't in your copy go only if the user says to drop them."
    )
}

impl Hub {
    /// The item at work session `sid` holds whose copy is due and not made yet (#2016), with the repository it's of:
    /// one Cue didn't make as it went to work (its session not yet known here, say), so it worked in the shared folder
    /// unguarded until the copy came. Not one whose copy couldn't be made, one with no code, or one on another machine.
    fn copy_due(&self, sid: &str, cwd: &str) -> Option<(String, String)> {
        let held: Vec<(String, String, String, bool)> = self.read(|st| {
            st.desk
                .items
                .iter()
                .filter(|i| i.state == "working" && i.tree.is_none() && !i.tree_wait && !i.copy_failed && i.remote.is_none())
                .filter(|i| i.holder.as_ref().is_some_and(|h| h.sid == sid))
                .filter(|i| i.copy_on.is_some() || i.in_repo.is_some() || !crate::desk::hub::landing::unlanded::rules_out_code(&i.done_when))
                .map(|i| match (&i.copy_on, &i.in_repo) {
                    (Some(c), _) => (i.id.clone(), i.project.clone(), c.repo.clone(), true),
                    (None, Some(r)) => (i.id.clone(), r.project.clone(), r.repo.clone(), true),
                    (None, None) => (i.id.clone(), i.project.clone(), cwd.to_string(), false),
                })
                .collect()
        });
        held.into_iter().find_map(|(id, project, folder, given)| {
            let due = given || matches!(crate::desk::hub::answer::desk_lands_known(&project, &folder).at, "copy" | "branch");
            let repo = main_checkout(&folder).map(|(m, _)| m)?;
            due.then_some((id, repo))
        })
    }

    /// The item session `sid` holds that waits for a free copy (#1510), queued or at work without one, with the
    /// repository it waits on; None when it also holds an item at work that works where it is (no copy, not waiting).
    fn waiting_for_copy(&self, sid: &str) -> Option<(String, String)> {
        self.read(|st| {
            let mine: Vec<&crate::desk::DeskItem> = st
                .desk
                .items
                .iter()
                .filter(|i| i.holder.as_ref().is_some_and(|h| h.sid == sid || crate::desk::hub::core::desk::crew_parts(h).is_some_and(|(lead, _)| lead == sid)))
                .collect();
            if mine.iter().any(|i| i.state == "working" && !crate::desk::hub::landing::trees::in_line(i)) {
                return None;
            }
            mine.iter().find(|i| crate::desk::hub::landing::trees::in_line(i) && !i.tree_wait_repo.is_empty()).map(|i| (i.id.clone(), i.tree_wait_repo.clone()))
        })
    }

    /// The items at work session `sid` holds (itself, or as the lead of their crew), each with its copy if it has one.
    fn held_trees(&self, sid: &str) -> Vec<(String, Option<ItemTree>)> {
        self.read(|st| {
            st.desk
                .items
                .iter()
                .filter(|i| i.state == "working" && i.holder.as_ref().is_some_and(|h| h.sid == sid || crate::desk::hub::core::desk::crew_parts(h).is_some_and(|(lead, _)| lead == sid)))
                .map(|i| (i.id.clone(), i.tree.clone()))
                .collect()
        })
    }

    /// Whether session `origin`'s shell command only makes folders or a branch in its item's own copy (or its scratch
    /// folder), so it runs without a prompt (#1224, hook/own_copy.rs). Its own copy: the one Cue gave it; on a branch
    /// in the project's own folder, that folder (not the copies Cue keeps in it); none given, the folder it works in.
    /// Only a holder of an item at work, on this Mac; asked after Cue's other checks, so a step Ask me before asks
    /// about never gets here.
    pub(crate) fn own_copy_allows(&self, origin: &Origin, tool: &str, input: &Value) -> bool {
        if !origin.machine.is_empty() || tool != "Bash" {
            return false;
        }
        let Some(command) = input["command"].as_str() else { return false };
        let held = self.held_trees(&origin.session_id);
        if held.is_empty() {
            return false;
        }
        let trees: Vec<ItemTree> = held.into_iter().filter_map(|(_, t)| t).collect();
        let (copies, not_in): (Vec<String>, Vec<String>) = if trees.is_empty() {
            let cwd = origin.cwd.trim_end_matches('/').to_string();
            let kept = format!("{cwd}/{}", crate::desk::hub::landing::trees::TREES);
            (vec![cwd], vec![kept])
        } else {
            let kept = trees.iter().filter(|t| t.in_place).map(|t| format!("{}/{}", t.repo.trim_end_matches('/'), crate::desk::hub::landing::trees::TREES)).collect();
            (trees.iter().map(|t| t.path.clone()).collect(), kept)
        };
        // Each as named and read through links (the temp folder on a Mac is under one), as a command may name either.
        let both = |l: Vec<String>| l.into_iter().flat_map(|d| [canon(&d), d]).collect::<Vec<String>>();
        crate::hook::scratch::own_copy::only_makes_in_copy(command, &origin.cwd, &origin.session_id, &both(copies), &both(not_in))
    }

    /// Why session `origin`'s tool call is stopped for leaving its item's copy (said to it), or None: it passes.
    pub(crate) fn copy_guard(&self, origin: &Origin, tool: &str, input: &Value) -> Option<String> {
        if !origin.machine.is_empty() || !matches!(tool, "Edit" | "Write" | "MultiEdit" | "NotebookEdit" | "Bash") {
            return None;
        }
        // Any session's commit from a git index older than HEAD, which would undo the commits since (#807).
        if tool == "Bash" {
            if let Some(why) = crate::desk::hub::landing::stale_index::stopped(input["command"].as_str().unwrap_or(""), &origin.cwd) {
                return Some(why);
            }
        }
        // Its item waits for a free copy (#1510): nothing in its repository changes until Cue sends where its copy is.
        if let Some((id, repo)) = self.waiting_for_copy(&origin.session_id) {
            let what = changes_waiting(tool, input, &origin.cwd, &repo)?;
            return Some(format!("Cue stopped this: Desk item #{id} waits for a free copy of {repo} (every copy is in use), and {what}. Don't change any files in it until Cue sends you where its copy is; reading, planning and answering now are fine."));
        }
        // Its copy not made yet (#2016): nothing in its repository changes before it is, as while it waits for one.
        if let Some((id, repo)) = self.copy_due(&origin.session_id, &origin.cwd) {
            let what = changes_waiting(tool, input, &origin.cwd, &repo)?;
            let fx = crate::desk::hub::core::desk::Effects { items: vec![id.clone()], ..Default::default() };
            self.later(0, move |h| h.desk_done(fx));
            return Some(format!("Cue stopped this: Desk item #{id} works in a copy of its own, which isn't ready yet, and {what}. Don't change any files in {repo} until Cue sends you where its copy is (it's being made now); reading, planning and answering are fine."));
        }
        let held = self.held_trees(&origin.session_id);
        let (id, tree) = held.iter().find(|(_, t)| t.is_some()).or(held.first())?.clone();
        let copies: Vec<ItemTree> = held.iter().filter_map(|(_, t)| t.clone()).collect();
        let repo = copies.first().map(|t| t.repo.clone()).unwrap_or_default();
        let what = leaves(tool, input, &origin.cwd, &repo, &copies)?;
        let place = match tree {
            Some(t) if t.in_place => format!("Desk item #{id} works only on its own branch {} in the project's own folder, {}", t.branch, t.path),
            Some(t) => format!("Desk item #{id} works only in its own copy, {} (branch {})", t.path, t.branch),
            None => format!("Desk item #{id} works where you are, on the branch that's there"),
        };
        let lands = if copies.iter().any(|t| t.keep) { "commits it on its branch" } else { "lands it on main" };
        let keep = if what.contains("a branch of your own") { " (git branch <name> makes a branch and stays where you are)" } else { "" };
        let back = if puts_back(tool, input, &origin.cwd) { put_back_words(&id) } else { String::new() };
        Some(format!("Cue stopped this: {place}, and {what}. Change files only there, with no worktree of your own and on the branch that's there{keep}; at your DONE Cue {lands}.{back}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_commands_are_read_with_their_folders() {
        let calls = git_calls("cd /r && git -C sub commit -m 'x'; git worktree add ../mine -b mine", "/home");
        assert_eq!(calls.len(), 2);
        assert_eq!((calls[0].0.as_str(), calls[0].1.dir.as_deref(), calls[0].1.verb.as_str()), ("/r", Some("/r/sub"), "commit"));
        assert_eq!(makes_own(&calls[1].1), Some("a worktree of your own"));
        let reads = git_calls("git status && git branch --show-current && git log -1", "/r");
        assert!(reads.iter().all(|(_, g)| makes_own(g).is_none() && !WRITES.contains(&g.verb.as_str())));
        assert_eq!(makes_own(&git_calls("git switch -c fix", "/r")[0].1), Some("a branch of your own"));
        assert_eq!(makes_own(&git_calls("git checkout -b fix", "/r")[0].1), Some("a branch of your own"));
        assert_eq!(makes_own(&git_calls("git branch fix-grip", "/r")[0].1), None, "made, not switched to (#1224)");
    }

    #[test]
    fn a_path_climbing_out_of_a_copy_with_dots_is_outside_it() {
        assert_eq!(canon("/no-such-cue-dir/copy/../elsewhere/f"), "/no-such-cue-dir/elsewhere/f");
        assert_eq!(canon("/no-such-cue-dir/copy/./src/../a.rs"), "/no-such-cue-dir/copy/a.rs");
        assert_eq!(canon("/../no-such-cue-dir/x"), "/no-such-cue-dir/x");
        // The root stays the root: everything is inside it.
        assert_eq!(canon("/"), "/");
        assert_eq!(canon("/.."), "/");
        assert!(inside("/no-such-cue-dir/f", "/"));
        assert!(inside("/", "/"));
        assert!(!inside("/no-such-cue-dir/copy/../elsewhere/f", "/no-such-cue-dir/copy"), "never made: read from its words");
        assert!(inside("/no-such-cue-dir/copy/src/../a.rs", "/no-such-cue-dir/copy"));
        let dir = std::env::temp_dir().join(format!("cue-dots-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("copy")).unwrap();
        let d = dir.to_string_lossy();
        assert!(!inside(&format!("{d}/copy/../elsewhere/f"), &format!("{d}/copy")), "the copy there, the rest not");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A relative path with no session folder to read it from is never read against Cue's own folder: outside.
    #[test]
    fn a_relative_path_with_no_folder_is_outside_the_copy() {
        let copy = ItemTree { repo: "/no-such-cue-dir/r".into(), path: "/no-such-cue-dir/r-copy".into(), branch: "desk/1".into(), ..Default::default() };
        let why = leaves("Write", &serde_json::json!({ "file_path": "a.txt" }), "", &copy.repo, std::slice::from_ref(&copy));
        assert!(why.is_some_and(|w| w.contains("a.txt is outside it")));
        assert!(leaves("Write", &serde_json::json!({ "file_path": "/no-such-cue-dir/r-copy/a.txt" }), "", &copy.repo, std::slice::from_ref(&copy)).is_none());
        assert!(changes_waiting("Write", &serde_json::json!({ "file_path": "a.txt" }), "", "/no-such-cue-dir/r").is_some(), "waiting for a copy: it may be in its repository");
    }

    /// A link in the copy to a folder outside it: `..` after the link goes up from where it points, as the system
    /// reads it, so `copy/link/../f` is outside the copy; and anything through the link is outside too.
    #[test]
    fn a_dot_dot_after_a_link_goes_up_from_where_the_link_points() {
        let dir = std::env::temp_dir().join(format!("cue-link-dots-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("copy/src")).unwrap();
        std::fs::create_dir_all(dir.join("outside/deep")).unwrap();
        std::os::unix::fs::symlink(dir.join("outside/deep"), dir.join("copy/link")).unwrap();
        let (d, copy) = (dir.to_string_lossy().to_string(), format!("{}/copy", dir.to_string_lossy()));
        assert!(!inside(&format!("{copy}/link/../f.txt"), &copy), "lands in outside/, not in the copy");
        assert!(inside(&format!("{copy}/link/../f.txt"), &format!("{d}/outside")));
        assert!(!inside(&format!("{copy}/link/new.txt"), &copy), "through the link: outside");
        assert!(inside(&format!("{copy}/src/../new.txt"), &copy), "no link: `..` stays in it");
        assert!(!inside(&format!("{copy}/link/../not-made/../../copy-sibling/f"), &copy));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
