//! Files a loop's lead or its teammates write outside the loop's folder (an edit tool's path, a shell command's
//! target as sessions/shell_writes reads it): kept on the run as they're seen, so the round's gate stops it ("outside"),
//! What changed lists them, and Discard says it can't put them back (it only resets the folder). Its writes inside the
//! folder go on the run too, as its own files (`Run.own`): Commit and Discard work on those, never on what another
//! session in the same folder changed (#986).

use crate::db;
use crate::hosted::HostedEvent;
use crate::hub::*;

/// The edit tools and the input that names their file.
const EDITS: [(&str, &str); 4] = [("Edit", "file_path"), ("MultiEdit", "file_path"), ("Write", "file_path"), ("NotebookEdit", "notebook_path")];

impl Hub {
    /// One event of hosted session `sid`'s stream: a write it (or a teammate of it) makes outside the folder of the
    /// loop it leads goes on that run, once; one inside that folder goes on it as one of its own files.
    pub(super) fn loop_sees(&self, sid: &str, e: &HostedEvent) {
        let HostedEvent::ToolCall { name, input, .. } = e else { return };
        let paths = written(name, input);
        if paths.is_empty() {
            return;
        }
        let Some(run) = db::runs().into_iter().find(|r| r.session_id == sid && r.live()) else { return };
        let home = std::env::var("HOME").unwrap_or_default();
        let out: Vec<String> = paths.iter().filter_map(|p| outside(p, &run.cwd, &home)).filter(|p| !run.outside.contains(p)).collect();
        let root = run.base.clone().and_then(|b| serde_json::from_value::<crate::changes::Base>(b).ok()).map(|b| b.root().to_string()).unwrap_or_default();
        let own: Vec<String> = paths.iter().filter_map(|p| inside(p, &run.cwd, &root)).filter(|p| !run.own.contains(p)).collect();
        if out.is_empty() && own.is_empty() {
            return;
        }
        db::update_run(&run.id, |r| {
            for p in out {
                if !r.outside.contains(&p) {
                    r.outside.push(p);
                }
            }
            for p in own {
                if !r.own.contains(&p) {
                    r.own.push(p);
                }
            }
        });
        // Once per file new to it: its Discard says how many files it puts back.
        self.loops_changed();
    }
}

/// `path` (absolute, or relative to the folder `cwd`) from the repository's top `root`, as git names it in a diff,
/// when it's inside the folder `cwd`; None outside it, in git's own folder, or with no repository.
pub(super) fn inside(path: &str, cwd: &str, root: &str) -> Option<String> {
    if root.is_empty() {
        return None;
    }
    let abs = tidy(&if path.starts_with('/') { path.to_string() } else { format!("{}/{path}", cwd.trim_end_matches('/')) });
    // A Mac's /tmp and /var are /private/tmp and /private/var: compared without it.
    let plain = |p: &str| p.strip_prefix("/private").filter(|r| r.starts_with("/tmp/") || r.starts_with("/var/")).map(str::to_string).unwrap_or_else(|| p.to_string());
    let (p, dir, top) = (plain(&abs), plain(&tidy(cwd)), plain(&tidy(root)));
    let under = |d: &str| p.starts_with(&format!("{}/", d.trim_end_matches('/')));
    if !under(&dir) || !under(&top) {
        return None;
    }
    let rel = p[top.trim_end_matches('/').len() + 1..].to_string();
    (rel != ".git" && !rel.starts_with(".git/")).then_some(rel)
}

/// The paths a tool call writes: an edit tool's file, or what a shell command's words write (relative to where it
/// started, or absolute). Pi's `edit` and `write` (its `path`) and `bash`, and Codex's `apply_patch` (each file it
/// names), as Claude Code's are.
pub(super) fn written(name: &str, input: &serde_json::Value) -> Vec<String> {
    if let Some((_, key)) = EDITS.iter().find(|(tool, _)| *tool == name) {
        return input.get(*key).and_then(|v| v.as_str()).filter(|p| !p.is_empty()).map(|p| vec![p.to_string()]).unwrap_or_default();
    }
    if matches!(name, "edit" | "write") {
        return input.get("path").and_then(|v| v.as_str()).filter(|p| !p.is_empty()).map(|p| vec![p.to_string()]).unwrap_or_default();
    }
    if name == "apply_patch" {
        return crate::hub::guard::patch_paths(input);
    }
    if matches!(name, "Bash" | "bash") {
        return input.get("command").and_then(|v| v.as_str()).map(crate::sessions::shell_writes::writes).unwrap_or_default();
    }
    vec![]
}

/// `path` (absolute, or relative to the folder `cwd`) when it's outside `cwd`, absolute and tidied; None inside it,
/// and for what's never the loop's work: /dev, the system's temp folder (/tmp), and Claude Code's own ~/.claude.
/// SHORTCUT: /tmp, /dev and ~/.claude are skipped by path, fine while a loop's real work lives in its folder and its
/// scratch goes to /tmp; a loop whose folder is under /tmp still sees files outside it there as its own. Upgrade: skip
/// a write only when its path is the agent's own scratch (Claude Code names it), not by where it is.
pub(super) fn outside(path: &str, cwd: &str, home: &str) -> Option<String> {
    let abs = tidy(&if path.starts_with('/') { path.to_string() } else { format!("{}/{path}", cwd.trim_end_matches('/')) });
    // A Mac's /tmp and /var are /private/tmp and /private/var: compared without it.
    let plain = |p: &str| p.strip_prefix("/private").filter(|r| r.starts_with("/tmp/") || r.starts_with("/var/") || *r == "/tmp" || *r == "/var").map(str::to_string).unwrap_or_else(|| p.to_string());
    let (p, dir) = (plain(&abs), plain(&tidy(cwd)));
    let under = |d: &str| !d.is_empty() && (p == d || p.starts_with(&format!("{}/", d.trim_end_matches('/'))));
    let claude = format!("{}/.claude", home.trim_end_matches('/'));
    if under(&dir) || p.starts_with("/dev/") || under("/tmp") || (!home.is_empty() && under(&claude)) {
        return None;
    }
    Some(abs)
}

/// An absolute path with its `.` and `..` worked out.
fn tidy(p: &str) -> String {
    let mut parts: Vec<&str> = vec![];
    for c in p.split('/') {
        match c {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            c => parts.push(c),
        }
    }
    format!("/{}", parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_path_outside_the_folder_is_kept_whole_and_one_inside_it_or_scratch_is_not() {
        let (cwd, home) = ("/work/proj", "/home/me");
        assert_eq!(outside("/home/me/.config/tool/sync.sh", cwd, home).as_deref(), Some("/home/me/.config/tool/sync.sh"));
        assert_eq!(outside("../other/a.txt", cwd, home).as_deref(), Some("/work/other/a.txt"), "relative, out through ..");
        assert_eq!(outside("/work/projx/a.txt", cwd, home).as_deref(), Some("/work/projx/a.txt"), "a folder beside it isn't inside it");
        for inside in ["/work/proj/src/a.rs", "src/a.rs", "./b/../c.txt", "/work/proj"] {
            assert_eq!(outside(inside, cwd, home), None, "{inside}");
        }
        for scratch in ["/dev/null", "/tmp/x.log", "/private/tmp/x.log", "/home/me/.claude/plans/p.md"] {
            assert_eq!(outside(scratch, cwd, home), None, "{scratch}");
        }
        // The folder under /var, as the agent may name it with /private in front.
        assert_eq!(outside("/private/var/folders/x/proj/a.txt", "/var/folders/x/proj", home), None);
    }

    #[test]
    fn a_write_inside_the_folder_is_named_from_the_repositorys_top_and_one_outside_it_is_not() {
        // The loop's folder is a subfolder of its repository: git names its files from the top.
        let (cwd, root) = ("/work/repo/app", "/work/repo");
        assert_eq!(inside("/work/repo/app/src/a.rs", cwd, root).as_deref(), Some("app/src/a.rs"));
        assert_eq!(inside("src/./b.rs", cwd, root).as_deref(), Some("app/src/b.rs"), "relative to its folder");
        assert_eq!(inside("/work/repo/app", "/work/repo/app", "/work/repo/app"), None, "the folder itself is no file");
        assert_eq!(inside("../lib/c.rs", cwd, root), None, "beside its folder: outside it");
        assert_eq!(inside("/work/repo/app/.git/index", "/work/repo/app", "/work/repo/app"), None, "git's own");
        assert_eq!(inside("a.rs", cwd, ""), None, "no repository: nothing for git to commit or put back");
        assert_eq!(inside("/private/var/folders/x/p/a.rs", "/var/folders/x/p", "/var/folders/x/p").as_deref(), Some("a.rs"));
    }

    #[test]
    fn edit_tools_and_shell_commands_say_what_they_write() {
        assert_eq!(written("Edit", &json!({ "file_path": "/a/b.sh", "old_string": "x" })), ["/a/b.sh"]);
        assert_eq!(written("NotebookEdit", &json!({ "notebook_path": "/a/n.ipynb" })), ["/a/n.ipynb"]);
        assert_eq!(written("Bash", &json!({ "command": "printf 'x' > /etc/thing.conf && echo ok" })), ["/etc/thing.conf"]);
        assert!(written("Read", &json!({ "file_path": "/a/b.sh" })).is_empty());
    }
}
