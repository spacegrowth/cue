//! A Desk lead hands work off (#1864). A lead that edits, commits, merges, pushes, releases, installs, builds or runs
//! tests itself is busy when you write to it, and does what an item (with its copy, its check and its landing) is for.
//! So the agent's PreToolUse hook (hook.rs `guard`, hub/guard.rs `stopped_call`) asks Cue first, and Cue refuses the
//! lead's own changing calls, its own subagents' (they run under its session) and its crew members' (sessions of their
//! own, crew_members.rs), saying to hand it to its crew or route it. Reads keep working: searches, git log, status,
//! diff and show, read-only database queries, and writes outside the project: its memory under ~/.claude, its scratch
//! folder, its hand-off note.
//!
//! Refused by place, not every edit: an edit only inside a project folder (a git work tree, or a folder Cue knows as the
//! Desk's or an item's copy), or of Cue's own settings and database. A shell command by what it does (lead_shell.rs),
//! and by the same place test for the files its words say it writes (redirects, tee, in-place edits, a copy's
//! destination); a script's own writes aren't read.
//! The lead's Agent tool too: its crew starts with a CREW: line and runs on its own.
//!
//! "Lead hands work off" in the Desk's settings, on unless you turn it off (an emergency fix): only yours, saved per
//! Desk (`project.lead_hands_off`, only an off stored); a LANDS: line naming it is refused (desk/lands_lead.rs), and so
//! is the lead's edit of Cue's settings file.

use crate::desk::hub::prelude::*;
use super::lead_shell::{claude_settings, shell_change_in};
pub(crate) use super::lead_shell::sent_to_cue;

/// The settings key: Desk id → false for a Desk whose lead may change things itself.
const KEY: &str = "project.lead_hands_off";

/// Whose call it is, for this check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Who {
    /// The Desk's lead, or a subagent of its own.
    Lead,
    /// A member of the lead's crew (a session of its own).
    Crew,
}

/// Whether Desk `desk`'s lead hands work off (`c`: the settings): yes unless turned off.
pub(crate) fn hands_off_in(c: &Value, desk: &str) -> bool {
    c.pointer("/project/lead_hands_off").and_then(|m| m.get(desk)).and_then(Value::as_bool) != Some(false)
}

/// `hands_off_in` with the settings as saved.
pub(crate) fn hands_off(desk: &str) -> bool {
    hands_off_in(&crate::config::load(), desk)
}

/// "Lead hands work off" set for Desk `desk`, by you in the window: only an off is stored.
pub(crate) fn set_hands_off(desk: &str, on: bool) -> Result<(), String> {
    if desk.trim().is_empty() {
        return Err("no Desk".into());
    }
    crate::config::update_yours(KEY, |c| {
        let mut map = c.pointer("/project/lead_hands_off").cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
        if on {
            map.as_object_mut().map(|m| m.remove(desk));
        } else {
            map[desk] = json!(false);
        }
        Ok((Some(map), ()))
    })
}

/// What Cue tells a lead or crew member whose call it refused, `what` naming the call.
pub(crate) fn refusal(who: Who, what: &str) -> String {
    match who {
        Who::Lead => format!("Cue stopped this: you lead this Desk, so you don't change things yourself ({what}). hand it to your crew or route it: a lookup or check to a crew member with CREW: <name> | <task>; a change, merge, push or release to an item with ROUTE, or Cue's own landing. Reads, searches, git log/status/diff and your own memory still work."),
        Who::Crew => format!("Cue stopped this: you're the Desk lead's crew and only read and report ({what}). Say in your report what should change; the lead files it (the Desk's rule for changes: hand it to your crew or route it)."),
    }
}

/// Whether `name` is a hand-off note's file name (hub/hand_off_note.rs: HANDOFF.md or HANDOFF-<id>.md).
fn hand_off_note(name: &str) -> bool {
    name == "HANDOFF.md" || name.strip_prefix("HANDOFF-").and_then(|r| r.strip_suffix(".md")).is_some_and(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric()))
}

/// Whether `path` is `dir` or in it, by its words.
fn under(path: &str, dir: &str) -> bool {
    let d = dir.trim_end_matches('/');
    !d.is_empty() && (path == d || path.starts_with(&format!("{d}/")))
}

/// `path` with its `.` and `..` read by their words (`/a/b/../c` is `/a/c`); a `..` at the root stays there.
fn normal(path: &str) -> String {
    let mut out: Vec<&str> = vec![];
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => drop(out.pop()),
            p => out.push(p),
        }
    }
    format!("{}{}", if path.starts_with('/') { "/" } else { "" }, out.join("/"))
}

/// Where a session's own notes live, never refused: in a home's `.claude` folder, its memory
/// (`projects/<project>/memory/…`) and its plans (`plans/…`). Not the rest: its settings hold Cue's hooks.
fn own_claude(path: &str, home: Option<&str>) -> bool {
    let p: Vec<&str> = path.split('/').collect();
    let rest: &[&str] = match home.filter(|h| !h.is_empty()) {
        Some(h) => match path.strip_prefix(&format!("{}/.claude/", h.trim_end_matches('/'))) {
            Some(_) => &p[h.trim_end_matches('/').split('/').count() + 1..],
            None => return false,
        },
        // Another machine's home isn't known here: any /Users/<you>, /home/<you> or /root.
        None => match p.as_slice() {
            ["", "Users" | "home", user, ".claude", rest @ ..] if !user.is_empty() => rest,
            ["", "root", ".claude", rest @ ..] => rest,
            _ => return false,
        },
    };
    let notes = matches!(rest, ["projects", project, "memory", _, ..] if !project.is_empty()) || matches!(rest, ["plans", _, ..]);
    notes && !path.contains("/.claude/worktrees/")
}

/// Whether `path` is in a git work tree on this Mac: a `.git` (folder or file) beside it or above it, below the home
/// folder `home` (a home kept in git isn't every file's project).
fn in_work_tree(path: &str, home: &str) -> bool {
    let home = std::path::Path::new(home);
    std::path::Path::new(path).ancestors().skip(1).take_while(|a| home.as_os_str().is_empty() || *a != home).any(|a| a.join(".git").exists())
}

/// Whether `path` (whole, its dots read) is Cue's own settings or database, in its data folder `cue_dir`.
fn cue_own(path: &str, cue_dir: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or("");
    under(path, cue_dir) && (name == "config.json" || name.starts_with("cue.db"))
}

/// Why an edit of `path` by session `sid` (in `cwd`) is refused, or None: it passes. Refused in a project folder: in
/// `known` (the Desk's folders and its items' copies) or, here, in a git work tree; on another machine (`remote`),
/// whose disk Cue can't look at, in the session's folder or a known one by its words. And here, Cue's own settings and
/// database; anywhere, Claude Code's settings (`.claude/settings*.json`: Cue's hooks). Never its memory or plans, its
/// scratch folder or its hand-off note, unless named through a `..`.
pub(crate) fn edit_refused(path: &str, cwd: &str, sid: &str, known: &[String], remote: bool) -> Option<String> {
    let what = format!("an edit of {path}");
    if !path.starts_with('/') && cwd.is_empty() {
        // No folder to read it from: it may be in the project.
        return Some(what);
    }
    let joined = if path.starts_with('/') { path.to_string() } else { format!("{}/{path}", cwd.trim_end_matches('/')) };
    let dotted = joined.split('/').any(|p| p == "..");
    let whole = normal(&joined);
    let home = std::env::var("HOME").unwrap_or_default();
    let name = whole.rsplit('/').next().unwrap_or("");
    if claude_settings(&whole) {
        return Some(format!("an edit of {path}, Claude Code's settings, which hold Cue's hooks and are only the user's"));
    }
    let own = hand_off_note(name) || crate::hook::scratch::in_scratch(&joined, sid) || own_claude(&joined, if remote { None } else { Some(&home) });
    if own && !dotted {
        return None;
    }
    if remote {
        return (under(&whole, &normal(cwd)) || known.iter().any(|k| under(&whole, k))).then_some(what);
    }
    if cue_own(&whole, &crate::server::cue_dir().to_string_lossy()) {
        return Some(format!("an edit of {path}, Cue's own settings or database, which are only the user's"));
    }
    let project = known.iter().any(|k| under(&whole, k) || crate::desk::hub::landing::copy_guard::inside(&joined, k)) || in_work_tree(&whole, &home);
    project.then_some(what)
}

/// The files an edit tool changes (Claude's names: hub/guard.rs `claude_names`).
fn edited(tool: &str, input: &Value) -> Option<String> {
    let key = match tool {
        "Edit" | "Write" | "MultiEdit" => "file_path",
        "NotebookEdit" => "notebook_path",
        _ => return None,
    };
    Some(input[key].as_str().unwrap_or("").to_string())
}

impl Hub {
    /// Whose call session `sid`'s is for this check, with its Desk: its lead (a subagent of its own runs under its
    /// session), or a member of a lead's crew. None: neither, or the Desk's lead doesn't hand work off.
    pub(crate) fn lead_or_crew(&self, sid: &str) -> Option<(Who, String)> {
        let found = self.read(|st| {
            st.desk.lead_of(sid).map(|d| (Who::Lead, d)).or_else(|| {
                let (lead, _) = st.sessions.crew_lead_of(sid)?;
                st.desk.lead_of(&lead).map(|d| (Who::Crew, d))
            })
        })?;
        hands_off(&found.1).then_some(found)
    }

    /// The folders Desk `desk` knows as its project: its folder, its items' copies, and (for a session on another
    /// machine, `remote`) its clones on machines, never looked for on this Mac's disk.
    fn desk_known_folders(&self, desk: &str, remote: bool) -> Vec<String> {
        self.read(|st| {
            let mut out: Vec<String> = vec![];
            if let Some(d) = st.desk.spaces.get(desk) {
                out.push(d.folder.clone());
                if remote {
                    out.extend(d.machine_folders.values().cloned());
                }
            }
            for t in st.desk.items.iter().filter_map(|i| i.tree.as_ref()) {
                out.push(t.path.clone());
                out.push(t.repo.clone());
            }
            out.retain(|f| f.starts_with('/'));
            out.sort();
            out.dedup();
            out
        })
    }

    /// Why session `origin`'s call (Claude's tool names; `paths`, a patch's files, whole) is refused because it's a
    /// Desk lead's or its crew's and changes the project (said to it), or None: it passes.
    pub(crate) fn lead_guard(&self, origin: &Origin, tool: &str, input: &Value, paths: &[String]) -> Option<String> {
        let (who, desk) = self.lead_or_crew(&origin.session_id)?;
        let remote = !origin.machine.is_empty();
        let sid = origin.session_id.as_str();
        let what = if matches!(tool, "Agent" | "Task") {
            // Its crew starts with a CREW: line: it never runs in the lead's own turn.
            (who == Who::Lead).then(|| "a subagent of your own: start crew with a CREW: line instead; it runs on its own and reports back".to_string())
        } else if tool == "apply_patch" && paths.is_empty() {
            Some("an edit whose files couldn't be read".to_string())
        } else if let Some(p) = edited(tool, input).or_else(|| (tool == "apply_patch").then(String::new)) {
            let known = self.desk_known_folders(&desk, remote);
            let all: Vec<String> = if tool == "apply_patch" { paths.to_vec() } else { vec![p] };
            all.iter().find_map(|p| if p.is_empty() { Some("an edit".to_string()) } else { edit_refused(p, &origin.cwd, sid, &known, remote) })
        } else {
            let command = crate::desk::test_runs::command_of(input)?;
            let known = self.desk_known_folders(&desk, remote);
            shell_change_in(&command, &origin.cwd, sid, &|f| edit_refused(f, &origin.cwd, sid, &known, remote).is_some())
        }?;
        Some(refusal(who, &what))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused(p: &str, cwd: &str, known: &[&str], remote: bool) -> bool {
        edit_refused(p, cwd, "s1", &known.iter().map(|k| k.to_string()).collect::<Vec<_>>(), remote).is_some()
    }

    #[test]
    fn edits_are_refused_by_place() {
        let home = std::env::var("HOME").unwrap();
        let repo = std::env::temp_dir().join(format!("cue-lead-guard-{}", std::process::id()));
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        let repo = repo.to_string_lossy().to_string();
        assert!(refused(&format!("{repo}/src/a.rs"), "/", &[], false), "in a git work tree");
        assert!(refused("src/a.rs", &repo, &[], false), "relative, joined onto its folder");
        assert!(refused("/far/away/copy/a.rs", "/", &["/far/away/copy"], false), "a known copy");
        assert!(!refused(&format!("{home}/.claude/projects/x/memory/a.md"), "/", &[], false), "its memory");
        assert!(!refused(&format!("{home}/.claude/plans/p.md"), "/", &[], false), "its plans");
        assert!(refused(&format!("{home}/.claude/settings.json"), "/", &[], false), "Claude Code's settings: Cue's hooks");
        assert!(refused(&format!("{home}/.claude/settings.local.json"), "/", &[], false));
        assert!(refused("/nowhere/plain/.claude/settings.json", "/", &[], false), "a project's Claude settings");
        assert!(!refused(&format!("{home}/.claude/keybindings.json"), "/", &[], false), "elsewhere in .claude: outside any project");
        assert!(refused("/home/me/.claude/settings.json", "/home/me/app", &[], true), "another machine's too");
        let ups = "../".repeat(home.split('/').filter(|s| !s.is_empty()).count() + 1);
        assert!(refused(&format!("{home}/.claude/{ups}{}/src/a.rs", repo.trim_start_matches('/')), "/", &[], false), "a .. out of its memory");
        let uid = unsafe { libc::getuid() };
        assert!(!refused(&format!("/private/tmp/claude-{uid}/p/s1/scratchpad/notes.md"), "/", &[], false), "its scratch folder");
        assert!(!refused(&format!("{repo}/HANDOFF-ab12cd34.md"), "/", &[], false), "its hand-off note");
        assert!(refused(&format!("{repo}/HANDOFF-x.rs"), "/", &[], false));
        assert!(!refused("/nowhere/plain/notes.md", "/", &[], false), "outside any project");
        let cue = crate::server::cue_dir().to_string_lossy().to_string();
        assert!(refused(&format!("{cue}/config.json"), "/", &[], false), "Cue's own settings");
        assert!(refused(&format!("{cue}/cue.db-wal"), "/", &[], false), "Cue's own database");
        // Another machine: by words, its folder or a known one.
        assert!(refused("/home/me/app/src/a.rs", "/home/me/app", &[], true));
        assert!(refused("src/../src/a.rs", "/home/me/app", &[], true));
        assert!(!refused("/home/me/.claude/projects/x/memory/a.md", "/home/me/app", &[], true));
        assert!(refused("/home/me/app/.claude/worktrees/desk-3/a.rs", "/home/me/app", &[], true), "a copy inside the project");
        assert!(!refused("/home/me/notes.md", "/home/me/app", &[], true));
        std::fs::remove_dir_all(&repo).ok();
    }

    #[test]
    fn a_home_kept_in_git_isnt_every_files_project() {
        let home = std::env::temp_dir().join(format!("cue-lead-home-{}", std::process::id()));
        std::fs::create_dir_all(home.join(".git")).unwrap();
        std::fs::create_dir_all(home.join("notes")).unwrap();
        let h = home.to_string_lossy().to_string();
        assert!(!in_work_tree(&format!("{h}/notes/a.md"), &h));
        assert!(in_work_tree(&format!("{h}/notes/a.md"), ""));
        std::fs::remove_dir_all(&home).ok();
    }

    #[test]
    fn the_switch_is_on_unless_turned_off_and_says_the_phrase() {
        assert!(hands_off_in(&json!({}), "d1"));
        assert!(hands_off_in(&json!({ "project": { "lead_hands_off": { "d2": false } } }), "d1"));
        assert!(!hands_off_in(&json!({ "project": { "lead_hands_off": { "d1": false } } }), "d1"));
        for who in [Who::Lead, Who::Crew] {
            assert!(refusal(who, "git merge").contains("hand it to your crew or route it"));
        }
        assert_eq!(normal("/a/b/../c/./d"), "/a/c/d");
    }

    /// The lead's memory takes a write however it's made (#1864: `cd …/memory && sed -i '' … MEMORY.md` was refused,
    /// its file placed in the session's folder, not the cd's), while the same after a cd into a project is refused.
    #[test]
    fn a_shell_write_lands_where_the_commands_own_cd_put_it() {
        let home = std::env::var("HOME").unwrap();
        let repo = std::env::temp_dir().join(format!("cue-lead-cd-{}", std::process::id()));
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        let repo = repo.to_string_lossy().to_string();
        let mem = format!("{home}/.claude/projects/p/memory");
        let at = |c: &str| shell_change_in(c, &repo, "s1", &|f| edit_refused(f, &repo, "s1", &[], false).is_some());
        for c in [
            format!("cd {mem} && sed -i '' 's/a/b/' MEMORY.md"),
            "cd ~/.claude/projects/p/memory && sed -i '' 's/a/b/' MEMORY.md".to_string(),
            "cd ~/.claude/projects/p && echo x > memory/a.md".to_string(),
            "cd ~/.claude/projects/p/memory\ncat > note.md <<EOF\nnpm install x\ngit push\nEOF".to_string(),
            "cd ~/.claude/projects/p/memory; printf 'x' >> MEMORY.md".to_string(),
            format!("sed -i '' 's/a/b/' {mem}/MEMORY.md"),
            "echo x | tee -a ~/.claude/projects/p/memory/MEMORY.md".to_string(),
            "cat > ~/.claude/projects/p/memory/a.md <<'EOF'\nnotes\nEOF".to_string(),
        ] {
            assert_eq!(at(&c), None, "{c}");
        }
        for c in [format!("cd {repo}/src && echo x > a.rs"), format!("cd {mem} && cd {repo} && sed -i '' 's/a/b/' a.rs"), "sed -i '' 's/a/b/' MEMORY.md".to_string()] {
            assert!(at(&c).is_some_and(|w| w.starts_with("a write into the project")), "{c}");
        }
        let _ = std::fs::remove_dir_all(&repo);
    }
}
