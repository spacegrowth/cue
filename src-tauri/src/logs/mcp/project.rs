//! The project whose MCP settings a session shares in Claude Code's config, and what that project has off (#2070): its
//! `/mcp` screen's switch is kept for the whole project, every subfolder and Desk copy of it with it.

use super::*;

/// The folder Claude Code keys `projects[…]` by for a session in `cwd`: the nearest folder holding
/// `.git` (the repo's top; for a worktree, a Desk's copy, the main folder it's a copy of: checked on 2.1.358),
/// else `cwd` itself.
pub(super) fn project_key(cwd: &str) -> String {
    let Some(top) = Path::new(cwd).ancestors().find(|d| d.join(".git").exists()) else { return cwd.to_string() };
    main_folder(top).unwrap_or_else(|| top.to_path_buf()).to_string_lossy().to_string()
}

/// The main folder worktree `top` is a copy of (its `.git` is a file naming `<main>/.git/worktrees/<name>`); None for
/// a repo's own top.
fn main_folder(top: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(top.join(".git")).ok()?;
    let (main, _) = text.trim().strip_prefix("gitdir:")?.trim().split_once("/.git/worktrees/")?;
    Some(PathBuf::from(main)).filter(|m| m.is_absolute())
}

/// The project whose switches a session in `cwd` on `machine` ("": this Mac) shares. A machine's folders are never
/// looked up from here: there, a Desk's copy is known by its path.
pub fn shared_folder(machine: &str, cwd: &str) -> String {
    if machine.is_empty() {
        return project_key(cwd);
    }
    cwd.split_once("/.claude/worktrees/").map_or(cwd, |(main, _)| main).trim_end_matches('/').to_string()
}

/// The servers turned off for the project of `cwd` in Claude Code itself (its own list's switch): kept by name,
/// whatever scope they're from.
pub fn off_in_project(cwd: &str) -> Vec<String> {
    off_in(read_json(&claude_json_path()).pointer(&format!("/projects/{}", escape(&project_key(cwd)))))
}

pub(super) fn off_in(proj: Option<&Value>) -> Vec<String> {
    proj.and_then(|p| p.get(DISABLED_KEY)).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect()
}

/// `names`, picked for a session in a terminal, no longer off for its project: Claude Code leaves out one that is, even
/// passed to it with `--mcp-config`. The ones that were.
pub fn turn_on_picked(cwd: &str, names: &[String]) -> Result<Vec<String>, String> {
    turn_on_picked_in(&claude_json_path(), cwd, names)
}

fn turn_on_picked_in(cfg_path: &Path, cwd: &str, names: &[String]) -> Result<Vec<String>, String> {
    let mut cfg = read_json(cfg_path);
    let key = format!("/projects/{}", escape(&project_key(cwd)));
    let were: Vec<String> = off_in(cfg.pointer(&key)).into_iter().filter(|n| names.contains(n)).collect();
    if let Some(proj) = cfg.pointer_mut(&key).and_then(Value::as_object_mut).filter(|_| !were.is_empty()) {
        were.iter().for_each(|n| list_remove(proj, DISABLED_KEY, n));
        write_config(cfg_path, &cfg)?;
    }
    Ok(were)
}

/// The servers a session started in `cwd` from + New would have. Cue runs it itself, headless, where Claude Code loads
/// a `.mcp.json` server nobody has approved too (it can't ask): only a refused one is off (checked on 2.1.358).
pub fn for_new_session(cwd: &str) -> Value {
    for_new_session_in(&claude_json_path(), cwd)
}

fn for_new_session_in(cfg_path: &Path, cwd: &str) -> Value {
    let mut v = for_session_in(cfg_path, cwd, "");
    let cfg = read_json(cfg_path);
    let key = project_key(cwd);
    let proj = cfg.pointer(&format!("/projects/{}", escape(&key)));
    let (approved, off) = (approvals(cfg_path, proj, &key), off_in(proj));
    for r in v["servers"].as_array_mut().into_iter().flatten().filter(|r| r["scope"] == "project" && r.get("blocked").is_none()) {
        let name = r["name"].as_str().unwrap_or_default().to_string();
        let on = !approved.off.contains(&name) && !off.contains(&name);
        r["enabled"] = json!(on);
        r["selected"] = json!(on);
    }
    v
}

/// The servers in `rows` that are `off` for the project, marked so.
pub(super) fn mark_off(rows: &mut [Value], off: &[String]) {
    for r in rows.iter_mut().filter(|r| off.iter().any(|n| r["name"] == n.as_str())) {
        r["enabled"] = json!(false);
        r["selected"] = json!(false);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{dir, find, setup};
    use super::*;

    /// #2070: a server turned off for the project in Claude Code itself is off, whatever scope it's from; a Desk copy
    /// (a worktree) shares the main folder's; picked for a terminal session, it's no longer off.
    #[test]
    fn a_server_off_in_claude_code_is_off_for_the_project_and_its_copies() {
        let d = dir();
        let (main, copy) = (d.join("main"), d.join("main/.claude/worktrees/w1"));
        std::fs::create_dir_all(main.join(".git/worktrees/w1")).unwrap();
        std::fs::create_dir_all(&copy).unwrap();
        std::fs::write(copy.join(".git"), format!("gitdir: {}\n", main.join(".git/worktrees/w1").display())).unwrap();
        let (main_s, copy_s) = (main.to_string_lossy().to_string(), copy.to_string_lossy().to_string());
        let cfg = d.join("claude.json");
        std::fs::write(&cfg, json!({ "mcpServers": { "docs": { "command": "d" }, "web": { "command": "w" } }, "projects": { &main_s: { "disabledMcpServers": ["docs"], "mcpServers": { "here": { "command": "h" } } } } }).to_string()).unwrap();
        for cwd in [&main_s, &copy_s] {
            let v = for_session_in(&cfg, cwd, "");
            assert_eq!((find(&v, "docs")["enabled"].as_bool(), find(&v, "web")["enabled"].as_bool()), (Some(false), Some(true)), "{cwd}");
            assert_eq!(find(&v, "here")["scope"], "local", "the project's own, in {cwd}");
        }
        assert_eq!(shared_folder("", &copy_s), main_s);
        assert_eq!(shared_folder("box", "/home/dev/app/.claude/worktrees/w1/sub"), "/home/dev/app");
        assert_eq!(turn_on_picked_in(&cfg, &copy_s, &["docs".into(), "web".into()]).unwrap(), ["docs"]);
        assert_eq!(find(&for_session_in(&cfg, &main_s, ""), "docs")["enabled"], true);
    }

    /// Cue runs a new session headless, where Claude Code loads a .mcp.json server nobody has approved or refused.
    #[test]
    fn a_new_session_has_every_mcp_json_server_that_isnt_refused_or_off() {
        let (cfg, _, cwd, _) = setup();
        let v = for_new_session_in(&cfg, &cwd);
        let on = |n: &str| find(&v, n)["selected"].as_bool().unwrap();
        assert_eq!((on("proj-on"), on("proj-pending"), on("proj-off")), (true, true, false));
    }
}
