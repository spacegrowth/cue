//! A loop's folder on this Mac, found before Start gives up on it. In order: the folder Start was handed, the
//! loop's own (saved by an earlier Start), the folder of any session Cue knows in the loop's project (live, parked,
//! ended; this Mac's only), and Claude Code's own history for the project (the `cwd` its newest transcript in each
//! ~/.claude/projects folder records). Only a folder that is there on this Mac counts; a session on another machine
//! is never looked up here (a remote path can stall the Mac: /home is autofs). Whatever is found is saved on the
//! loop, so the next Start is instant. Nothing found: the window offers Choose folder… (`pick_folder`).

use crate::hub::Hub;
use std::io::BufRead;
use std::path::Path;
use std::sync::Arc;

/// What Start says when no folder could be found: the window turns it into Choose folder… on the loop's row.
pub(crate) const NO_FOLDER: &str = "no folder: ";

/// A folder some session ran in: where (and on which machine), its project as Cue keeps it, and when it was last seen.
pub(crate) struct Seen {
    pub cwd: String,
    pub machine: String,
    pub project: String,
    pub at_ms: u64,
}

/// The first folder that answers, and where it came from ("given", "saved", "a session", "Claude Code's history").
/// `in_project(cwd)`: the folder belongs to the loop's project. `is_dir`: it's a folder on this Mac.
pub(crate) fn resolve(
    project: &str,
    given: &str,
    saved: &str,
    sessions: &[Seen],
    history: &[(String, u64)],
    in_project: &dyn Fn(&str) -> bool,
    is_dir: &dyn Fn(&str) -> bool,
) -> Option<(String, &'static str)> {
    let ok = |d: &str| !d.trim().is_empty() && local(d) && is_dir(d.trim());
    if ok(given) {
        return Some((given.trim().to_string(), "given"));
    }
    if ok(saved) {
        return Some((saved.trim().to_string(), "saved"));
    }
    if project.is_empty() {
        // No project: no session or history can be said to be its.
        return None;
    }
    let mut mine: Vec<&Seen> = sessions.iter().filter(|s| s.machine.is_empty() && (s.project == project || in_project(&s.cwd))).collect();
    mine.sort_by(|a, b| b.at_ms.cmp(&a.at_ms));
    if let Some(s) = mine.into_iter().find(|s| ok(&s.cwd)) {
        return Some((s.cwd.clone(), "a session"));
    }
    let mut past: Vec<&(String, u64)> = history.iter().filter(|(cwd, _)| local(cwd) && in_project(cwd)).collect();
    past.sort_by(|a, b| b.1.cmp(&a.1));
    past.into_iter().find(|(cwd, _)| ok(cwd)).map(|(cwd, _)| (cwd.clone(), "Claude Code's history"))
}

/// A path that could be this Mac's own: absolute, and not under the automount roots (where another machine's
/// home folders appear, and a lookup can hang).
fn local(p: &str) -> bool {
    let p = p.trim();
    p.starts_with('/') && !p.starts_with("/home/") && !p.starts_with("/net/") && p != "/home"
}

/// Claude Code's history: for each folder under `root` (~/.claude/projects), the `cwd` its newest transcript
/// records, with that transcript's time. Read from the transcript, never decoded from the folder's name.
pub(crate) fn history_in(root: &Path) -> Vec<(String, u64)> {
    let mut out = vec![];
    for dir in std::fs::read_dir(root).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
        let newest = std::fs::read_dir(&dir).into_iter().flatten().flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "jsonl"))
            .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
            .max_by_key(|(t, _)| *t);
        let Some((at, path)) = newest else { continue };
        let ms = at.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
        if let Some(cwd) = cwd_in(&path) {
            out.push((cwd, ms));
        }
    }
    out
}

/// The `cwd` a transcript's first lines record (its summary lines come first and carry none).
fn cwd_in(path: &Path) -> Option<String> {
    let f = std::fs::File::open(path).ok()?;
    std::io::BufReader::new(f).lines().take(40).map_while(Result::ok).find_map(|l| {
        if !l.contains("\"cwd\"") {
            return None;
        }
        let v: serde_json::Value = serde_json::from_str(&l).ok()?;
        v.get("cwd").and_then(|c| c.as_str()).filter(|c| !c.is_empty()).map(String::from)
    })
}

/// Loop `l`'s folder on this Mac, from what Cue knows and Claude Code's history (`resolve`), or None.
pub(crate) fn folder_for(h: &Arc<Hub>, l: &crate::db::Loop, given: &str) -> Option<String> {
    let mut seen: Vec<Seen> = h.loop_known_folders();
    seen.extend(crate::db::closed(0, 500).into_iter().map(|(at, s)| Seen { cwd: s.origin.cwd, machine: s.origin.machine, project: s.project, at_ms: at }));
    let put = crate::config::folders_put();
    let in_project = |cwd: &str| crate::model::project_said(cwd, "", &put).unwrap_or_else(|| crate::model::own_project(cwd, "")) == l.project;
    let is_dir = |d: &str| Path::new(d).is_dir();
    // Claude Code's history is read only when nothing Cue knows answers.
    let quick = resolve(&l.project, given, &l.more.cwd, &seen, &[], &in_project, &is_dir);
    if quick.is_some() || l.project.is_empty() {
        return quick.map(|(d, _)| d);
    }
    let claude = std::env::var_os("CLAUDE_CONFIG_DIR").map(std::path::PathBuf::from).unwrap_or_else(|| Path::new(&std::env::var("HOME").unwrap_or_default()).join(".claude"));
    let history = history_in(&claude.join("projects"));
    resolve(&l.project, "", "", &[], &history, &in_project, &is_dir).map(|(d, _)| d)
}

/// The Mac's own folder picker (Choose folder…): the folder chosen, or None when it was cancelled.
#[tauri::command]
pub(crate) async fn pick_folder(prompt: Option<String>) -> Result<Option<String>, String> {
    crate::ipc::blocking(move || {
        let prompt = prompt.unwrap_or_else(|| "Choose the folder".into()).replace(['"', '\\'], "");
        let script = format!("POSIX path of (choose folder with prompt \"{prompt}\")");
        let out = std::process::Command::new("/usr/bin/osascript").args(["-e", &script]).output().map_err(|e| format!("couldn't open the folder picker: {e}"))?;
        let path = String::from_utf8_lossy(&out.stdout).trim().trim_end_matches('/').to_string();
        Ok((out.status.success() && !path.is_empty()).then_some(path))
    })
    .await?
}

/// The Mac's own file picker (Read's Open file…): the file chosen, or None when it was cancelled.
#[tauri::command]
pub(crate) async fn pick_file(prompt: Option<String>) -> Result<Option<String>, String> {
    crate::ipc::blocking(move || {
        let prompt = prompt.unwrap_or_else(|| "Choose a file".into()).replace(['"', '\\'], "");
        let script = format!("POSIX path of (choose file with prompt \"{prompt}\")");
        let out = std::process::Command::new("/usr/bin/osascript").args(["-e", &script]).output().map_err(|e| format!("couldn't open the file picker: {e}"))?;
        let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let ok = out.status.success() && !path.is_empty();
        if ok {
            super::settings::picked(&path);
        }
        Ok(ok.then_some(path))
    })
    .await?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn seen(cwd: &str, machine: &str, project: &str, at_ms: u64) -> Seen {
        Seen { cwd: cwd.into(), machine: machine.into(), project: project.into(), at_ms }
    }

    /// `resolve` with folders that exist (`dirs`), every folder looked up noted.
    fn run(given: &str, saved: &str, sessions: &[Seen], history: &[(String, u64)], dirs: &[&str]) -> (Option<(String, &'static str)>, Vec<String>) {
        let probed = RefCell::new(vec![]);
        let is_dir = |d: &str| {
            probed.borrow_mut().push(d.to_string());
            dirs.contains(&d)
        };
        let in_project = |cwd: &str| cwd.ends_with("/widget");
        let got = resolve("widget", given, saved, sessions, history, &in_project, &is_dir);
        (got, probed.into_inner())
    }

    #[test]
    fn each_source_answers_in_order_given_saved_a_session_then_history() {
        let s = [seen("/work/widget", "", "widget", 5)];
        let h = [("/old/widget".to_string(), 9)];
        let all = ["/given", "/saved", "/work/widget", "/old/widget"];
        assert_eq!(run("/given", "/saved", &s, &h, &all).0, Some(("/given".into(), "given")));
        assert_eq!(run("", "/saved", &s, &h, &all).0, Some(("/saved".into(), "saved")));
        assert_eq!(run("", "", &s, &h, &all).0, Some(("/work/widget".into(), "a session")));
        assert_eq!(run("", "", &[], &h, &all).0, Some(("/old/widget".into(), "Claude Code's history")));
        assert_eq!(run("", "", &[], &[], &all).0, None);
        // A loop with no project takes only what it was given or kept.
        let anyone = [seen("/work/widget", "", "", 5)];
        assert_eq!(resolve("", "", "", &anyone, &h, &|_| true, &|_| true), None);
    }

    #[test]
    fn a_folder_that_isnt_there_is_passed_over() {
        let s = [seen("/gone/widget", "", "widget", 9), seen("/here/widget", "", "widget", 1)];
        assert_eq!(run("/gone", "/gone2", &s, &[], &["/here/widget"]).0, Some(("/here/widget".into(), "a session")));
        let h = [("/gone/widget".to_string(), 9), ("/here/widget".to_string(), 1)];
        assert_eq!(run("", "", &[], &h, &["/here/widget"]).0, Some(("/here/widget".into(), "Claude Code's history")));
    }

    #[test]
    fn the_newest_session_of_the_project_wins_and_other_projects_dont_count() {
        let s = [seen("/a/widget", "", "widget", 1), seen("/b/widget", "", "widget", 7), seen("/c/gadget", "", "gadget", 9)];
        assert_eq!(run("", "", &s, &[], &["/a/widget", "/b/widget", "/c/gadget"]).0, Some(("/b/widget".into(), "a session")));
    }

    #[test]
    fn another_machines_folder_is_never_looked_up() {
        let s = [seen("/srv/widget", "build-box", "widget", 9), seen("/home/me/widget", "", "widget", 8)];
        let h = [("/home/other/widget".to_string(), 9)];
        let (got, probed) = run("", "", &s, &h, &["/srv/widget", "/home/me/widget"]);
        assert_eq!(got, None);
        assert!(probed.is_empty(), "looked up {probed:?}");
    }

    #[test]
    fn history_is_each_project_folders_newest_transcripts_recorded_cwd() {
        let root = std::env::temp_dir().join(format!("cue-loop-folder-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let d = root.join("-any-name-at-all");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("old.jsonl"), "{\"type\":\"user\",\"cwd\":\"/first/widget\"}\n").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(d.join("new.jsonl"), "{\"type\":\"summary\",\"summary\":\"x\"}\n{\"type\":\"user\",\"cwd\":\"/moved/widget\"}\n").unwrap();
        std::fs::create_dir_all(root.join("-empty")).unwrap();
        let got = history_in(&root);
        assert_eq!(got.iter().map(|(c, _)| c.as_str()).collect::<Vec<_>>(), ["/moved/widget"]);
        let _ = std::fs::remove_dir_all(&root);
    }
}
